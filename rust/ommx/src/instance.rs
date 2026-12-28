use crate::constraint_collection::traverse::{for_each_constraint_collection, CreatedCollections};
mod analysis;
mod approx;
pub(crate) mod arbitrary;
mod bound_tightening;
mod builder;
mod clip_bounds;
#[cfg(test)]
mod constraint_ids_tests;
mod convert;
mod decision_variable;
mod encoding;
mod evaluate;
#[cfg(test)]
mod fixtures;
mod format_function;
mod indicator;
mod log_encode;
#[cfg(test)]
mod role_tests;
pub use log_encode::LogEncodingUnavailable;
mod logical_memory;
mod named_function;
mod named_state;
pub use named_state::{NamedState, NamedStateError};
mod new;
mod one_hot;
mod one_hot_promotion;
mod parametric_builder;
mod parse;
mod partial_evaluate;
mod pass;
mod penalty;
pub use penalty::{FixedPenaltyWeightIDMismatch, InvalidPenaltyWeight};
mod preparation;
mod promotion_allowing_fixed_variables;
pub use promotion_allowing_fixed_variables::{PromotionOutcome, PromotionReport};
mod propagation;
mod qubo;
mod reduce_binary_power;
mod serialize;
mod setter;
mod slack;
pub use slack::ExactIntegerSlackUnavailable;
mod sos1;
mod sos1_promotion;
mod stats;
mod substitute;
mod unary_encode;
mod v1_hint_export;
mod v1_hint_promotion;
mod variable_reference;
pub use variable_reference::VariableReferenceError;
use variable_reference::{validate_active_ids, validate_defined_ids, validate_structural_ids};

pub use analysis::{DecisionVariableRole, DecisionVariableUsage, DecisionVariableUsageEntry};
pub use arbitrary::{InstanceParameters, InstanceSpace};
pub use builder::*;
pub use one_hot_promotion::{
    OneHotPromotion, OneHotPromotionBatchRejected, OneHotPromotionPlan, OneHotPromotionRequest,
    OneHotPromotionV1Hints,
};
pub use parametric_builder::*;
pub use preparation::{
    BinaryPowerPreparation, FixedPenaltyPreparation, IntegerEncodingPreparation,
    IntegerSlackPreparation, ObjectivePreparation, PreparationPolicy, PreparationTargetNotReached,
    SpecialConstraintPreparation,
};
pub use sos1_promotion::{
    Sos1BigMPromotion, Sos1BigMPromotionBatchRejected, Sos1BigMPromotionPlan,
    Sos1BigMPromotionRequest, Sos1BigMPromotionV1Hints, Sos1BigMSelectorClaim,
};
pub use stats::*;
pub use v1_hint_promotion::{
    V1ConstraintHintPromotionReport, V1OneHotHintPromotionOutcome, V1Sos1HintPromotionOutcome,
};

use crate::{
    constraint::{ConstraintContextStore, InactiveConstraintMetadata},
    constraint_collection::ConstraintCollection,
    decision_variable::{DecisionVariableTable, VariableLabelStore},
    indicator_constraint::IndicatorConstraint,
    named_function::NamedFunctionID,
    one_hot_constraint::OneHotConstraint,
    parameter::ParameterTable,
    sos1_constraint::Sos1Constraint,
    v1, AcyclicAssignments, Constraint, ConstraintContext, ConstraintID, DecisionVariable,
    Evaluate, Function, ModelingLabel, NamedFunction, NamedFunctionTable, VariableID,
    VariableIDSet,
};
use crate::{ConstraintKind, ConstraintKinds};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Signal that a decision-variable ID is already owned by a parameter in a
/// [`ParametricInstance`].
///
/// Callers can choose an ID outside the shared decision-variable / parameter
/// namespace before retrying construction or insertion.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Decision variable id {id:?} collides with an existing parameter id")]
pub struct ParameterIDCollision {
    /// ID claimed by both a decision variable and a parameter.
    pub id: VariableID,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    crate::logical_memory::LogicalMemoryProfile,
)]
pub enum Sense {
    #[default]
    Minimize,
    Maximize,
}

/// Objective semantics used when evaluating solver output.
///
/// # Invariants
///
/// The sense, function, and optimality-transport flag are installed and
/// observed as one value owned by an [`Instance`] or [`ParametricInstance`].
///
/// ```
/// use ommx::{linear, DecisionVariable, Function, Instance, Sense, VariableID};
/// use std::collections::BTreeMap;
///
/// let original = Function::from(linear!(1));
/// let mut instance = Instance::builder()
///     .sense(Sense::Maximize)
///     .objective(original.clone())
///     .decision_variables(BTreeMap::from([(
///         VariableID::from(1),
///         DecisionVariable::binary(),
///     )]))
///     .active_constraints(BTreeMap::new())
///     .build()
///     .unwrap();
///
/// assert!(instance.convert_active_objective(Sense::Minimize));
/// let output = instance.output_objective().unwrap();
/// assert_eq!(output.sense(), Sense::Maximize);
/// assert_eq!(output.function(), &original);
/// assert!(output.preserves_optimality());
/// ```
#[derive(Debug, Clone, PartialEq, crate::logical_memory::LogicalMemoryProfile)]
pub struct OutputObjective {
    sense: Sense,
    function: Function,
    preserves_optimality: bool,
}

impl OutputObjective {
    fn new(sense: Sense, function: Function, preserves_optimality: bool) -> Self {
        Self {
            sense,
            function,
            preserves_optimality,
        }
    }

    /// Optimization sense used for output objective values.
    pub fn sense(&self) -> Sense {
        self.sense
    }

    /// Function evaluated to produce output objective values.
    pub fn function(&self) -> &Function {
        &self.function
    }

    /// Whether active-formulation optimality transports to this output objective.
    ///
    /// This compares the active and output objective orderings over candidate
    /// states of the active formulation after state reconstruction. It does
    /// not assert feasibility or optimality with respect to inactive
    /// constraints.
    ///
    /// A guarantee may come from an operation's contract or an explicit caller
    /// assumption passed to [`Instance::substitute_with_optimality_assumption`]
    /// or [`ParametricInstance::substitute_with_optimality_assumption`]. OMMX
    /// does not independently verify caller assumptions.
    ///
    /// `false` means that no such proof is available. It does not assert that
    /// a reconstructed state is suboptimal. Use
    /// [`Instance::map_active_optimality`] when attaching a solver status to
    /// an evaluated output.
    pub fn preserves_optimality(&self) -> bool {
        self.preserves_optimality
    }
}

/// A unit of OMMX's intermediate representation for optimization problems.
///
/// # Active Formulation and Interpretation Context
///
/// An instance holds both the current problem to solve and the information
/// needed to reconstruct and interpret its results against the user's input:
///
/// - **Active Formulation** is the currently effective optimization problem:
///   the objective and sense, active decision variables and their domains, and
///   all active constraints, including special-constraint families. This is
///   the solver-facing part of the intermediate representation. Acceptance by
///   a particular adapter is a separate question; see [`crate::InstanceClass`].
/// - **Interpretation Context** is the retained information needed to recover
///   variable values and evaluate or explain results in terms of the user's
///   input. It includes fixed values, decision-variable dependencies, inactive
///   constraints, an output objective, named functions, and relevant modeling
///   labels and transformation provenance.
///
/// These are conceptual roles within the intermediate representation, not
/// separate SDK types or disjoint copies of the model. For example, a retained
/// variable definition may serve both roles. Interpretation Context need not
/// contain an independent, complete copy of the original problem.
///
/// **Implementation contract:** [`Self::active_decision_variable_ids`] must be
/// exactly the union of decision-variable IDs referenced by the active
/// objective and every active constraint family, including structural uses
/// such as an Indicator's controlling variable. [`Self::active_decision_variables`]
/// must return the corresponding variable definitions. References occurring
/// only in Interpretation Context must not contribute to this set.
/// Maintaining this correspondence is the responsibility of the `Instance`
/// implementation: construction, successful mutations and transformations,
/// and extensions with new constraint families must preserve it. Solver
/// adapters may rely on this contract when creating backend variables.
///
/// Transformations used to prepare a problem for solving normally rewrite the
/// Active Formulation and retain or update the necessary Interpretation
/// Context on the same instance (or on the returned transformed instance).
/// For example, encoding a variable retains its reconstruction rule, lowering
/// a special constraint retains its source row and provenance, and rewriting
/// the active objective can retain an output objective. An expression being
/// evaluable by OMMX does not by itself make it a target of an Active Formulation
/// rewrite.
/// [`Self::reduce_binary_power`] reduces only Active Formulation expressions
/// and captures the original objective when needed for output evaluation.
/// Partial evaluation preserves named-function and existing inactive-constraint
/// expressions, storing fixed values for evaluation after state population.
///
/// Interpretation Context can require updates. For example,
/// [`ParametricInstance::with_parameters`] specializes parameter-bearing
/// expressions in both roles, including inactive constraints, output objectives,
/// named functions, and dependency expressions. Operations that explicitly
/// change output semantics have a different contract:
/// [`Self::as_minimization_problem`] and [`Self::as_maximization_problem`]
/// convert both the active and output objectives.
///
/// Consult each operation's rewrite scope and preservation guarantees. The
/// principle above does not imply that all current operations leave context
/// expressions unchanged or retain every source detail:
///
/// - [`Self::convert_inequality_to_equality_with_integer_slack`] and
///   [`Self::add_integer_slack_to_inequality`] replace a rewritten source row
///   in place without separately retaining that original row.
/// - [`Self::tighten_bounds_simultaneously_once`] updates retained variable
///   bounds without preserving their previous values as original-domain
///   information.
///
/// Reconstruction, feasibility, and optimality preservation are distinct:
/// retaining Interpretation Context does not establish equivalence between
/// the original and active problems. Use [`Self::populate_state`] to reconstruct
/// values and [`Evaluate::evaluate`] to evaluate the candidate with the
/// transformed instance.
///
/// # Declared and active variables
///
/// An instance can retain a decision variable even when the solver no longer
/// needs to choose its value. For example, partial evaluation fixes a variable
/// and substitutes its value into the active problem, but keeps its definition
/// and fixed value so the result can still include that original variable.
/// Encoding a variable in terms of other variables similarly retains the
/// information needed to reconstruct it.
///
/// [`Self::decision_variables`] returns all retained variable definitions.
/// [`Self::active_decision_variables`] and [`Self::active_decision_variable_ids`]
/// return only those referenced by the current active objective or active
/// constraints, including every special-constraint family. This is a structural
/// property of the current instance, not a solver's presolve result. References
/// only in the output objective, named functions, or inactive constraints do not
/// make a variable active; merely declaring a variable does not either.
///
/// Solver integrations should build their backend variables from the active set,
/// then evaluate the returned state with this same instance through
/// [`Evaluate::evaluate`]. Evaluation supplies stored fixed values and computes
/// dependent values. Omitted irrelevant variables receive defaults, not values
/// recovered from a previous solution or chosen by optimization. Supply their
/// values explicitly when their choice matters for output-only expressions;
/// see [`Self::populate_state`]. The remaining model data is retained for
/// interpreting the result, not sent to the solver as additional free variables.
/// See
/// [`Self::decision_variable_role`] to inspect a variable's role, and the
/// [Instance tutorial](crate::doc::tutorial::instance) for a worked example.
///
/// # Multi-type constraint architecture
///
/// Instance holds multiple [`ConstraintCollection`]s, one per constraint type:
/// - [`Constraint`]: standard constraints (`f(x) = 0` or `f(x) <= 0`)
/// - [`IndicatorConstraint`]: indicator constraints (`binvar = 1 → f(x) <= 0`)
/// - [`OneHotConstraint`]: exactly one member variable is 1
/// - [`Sos1Constraint`]: at most one member variable is nonzero
///
/// Constraint ID types remain family-specific, but their numeric values are unique
/// across all active and inactive constraints in this instance. New constraints
/// receive numbers from the instance-wide space; transformations retain source
/// IDs in inactive constraints and assign fresh numbers to generated constraints.
///
/// [`ConstraintKind`] identifies active special constraint families.
/// [`Instance::active_special_constraint_kinds`] inspects them, and
/// [`Instance::lower_special_constraints`] explicitly lowers selected families.
/// These APIs do not define membership in an [`crate::InstanceClass`]. After
/// any explicit preparation, check the resulting instance independently.
///
/// # Mathematical operations
///
/// `Instance` is the root owner for operations whose meaning depends on more
/// than one table. Algebraically, an instance is an optimization problem over
/// one decision-variable space together with objective, constraint families,
/// named functions, assignment state, modeling labels, and provenance.
///
/// The following operations are therefore `Instance` operations, even when
/// their implementation eventually changes only one row in one internal table:
///
/// - expression-algebra actions such as substitution, partial evaluation, and
///   binary-power reduction;
/// - variable-space extensions such as slack-variable introduction;
/// - constraint-family morphisms such as one-hot, indicator, and SOS1
///   conversion into regular constraints;
/// - lifecycle actions such as deactivate and activate;
/// - unit propagation as a rewrite system over constraints plus assignment
///   state;
/// - modeling-context and provenance pushforward from source rows to generated
///   rows.
///
/// Lower-level tables and collections only apply the table-local row effects
/// requested by these root operations: fresh insertion, lifecycle-preserving
/// replacement, active-to-inactive movement, activation through a host-supplied
/// normalizer, label/context updates for owned IDs, or by-value rewrites. They
/// do not decide whether an expression rewrite, variable-space extension,
/// family morphism, or activation is semantically valid.
///
/// # Invariants
///
/// - [`Self::decision_variables`] owns the
///   [`DecisionVariableTable`]: row IDs, decision-variable modeling
///   labels, and fixed values share one table owner.
/// - The decision-variable table rejects labels or fixed values for unknown
///   variable IDs, and fixed values must satisfy the corresponding row's
///   kind/bound.
/// - The keys of [`Self::active_constraints`] and [`Self::inactive_constraints`] are disjoint sets.
/// - The keys of [`Self::decision_variable_dependency`] must be in [`Self::decision_variables`],
///   but must NOT be used in the active objective or active constraints.
///   These are "dependent variables" whose values are computed from other variables.
/// - Every variable ID in [`Self::output_objective`] belongs to
///   [`Self::decision_variables`]. The output objective does not contribute to
///   the active variable set and is evaluated after state population.
/// - Decision variables are classified into mutually exclusive roles:
///   - **active**: Variable IDs appearing in the active objective or active constraints
///   - **fixed**: Variable IDs present in [`Self::fixed_decision_variable_values`] and not active
///   - **dependent**: Keys of `decision_variable_dependency` that are not active or fixed
///   - **irrelevant**: All other declared variables; these do not affect the active formulation
/// - [`DecisionVariableUsage`] is the reverse-usage index for active decision variables only.
/// - [`Self::inactive_constraints`] may contain fixed or dependent variable IDs.
///   These are substituted when the constraint is activated via [`Self::activate_constraint`].
/// - [`Self::named_functions`] is keyed by the table-owned
///   [`NamedFunctionID`]; named-function rows do not carry IDs.
/// - [`Self::named_functions`] may contain fixed or dependent variable IDs (like `inactive_constraints`).
///   Variable IDs referenced by named functions must be registered in [`Self::decision_variables`],
///   but are NOT included in the "active" set calculation.
/// - Modeling-label and constraint-context sidecars are owned by their
///   corresponding top-level table or collection; every label/context ID must
///   refer to an existing decision variable, named function, or active/inactive
///   constraint in that owner.
/// - Fixed decision-variable values are owned by
///   [`DecisionVariableTable`], not by individual [`DecisionVariable`]
///   values. The root [`Instance`] owns the host-level invariant that fixed
///   IDs are disjoint from active and dependent variables.
///
/// The output objective remains evaluable when one of its variables is removed
/// from the active formulation by partial evaluation:
///
/// ```
/// use ommx::{
///     linear, v1::State, ATol, DecisionVariable, Evaluate, Function, Instance,
///     Sense, VariableID,
/// };
/// use std::collections::{BTreeMap, HashMap};
///
/// let variable = VariableID::from(1);
/// let mut instance = Instance::builder()
///     .sense(Sense::Maximize)
///     .objective(Function::from(linear!(1)))
///     .decision_variables(BTreeMap::from([(variable, DecisionVariable::binary())]))
///     .active_constraints(BTreeMap::new())
///     .build()
///     .unwrap();
/// assert!(instance.convert_active_objective(Sense::Minimize));
///
/// instance
///     .partial_evaluate(&State::from(HashMap::from([(1, 1.0)])), ATol::default())
///     .unwrap();
/// assert!(instance.required_ids().is_empty());
/// assert!(instance
///     .output_objective()
///     .unwrap()
///     .function()
///     .required_ids()
///     .contains(&variable));
///
/// let solution = instance.evaluate(&State::default(), ATol::default()).unwrap();
/// assert_eq!(*solution.sense(), Some(Sense::Maximize));
/// assert_eq!(*solution.objective(), 1.0);
/// ```
///
/// ## Special-constraint invariants
///
/// Active and inactive indicator / one-hot / SOS1 constraints are subject to the
/// same id-resolution rules as regular constraints, and additionally:
///
/// - [`Self::active_indicator_constraints`] and [`Self::inactive_indicator_constraints`]
///   are disjoint sets; same for the one-hot and SOS1 collections (within each
///   kind and across all kinds).
/// - For every active or inactive [`crate::IndicatorConstraint`], the
///   `indicator_variable` is registered in [`Self::decision_variables`] and
///   has [`Kind::Binary`](crate::decision_variable::Kind). The function body
///   may reference any defined variable.
/// - For every active or inactive [`crate::OneHotConstraint`], every member of
///   `variables` is registered in [`Self::decision_variables`] and has
///   [`Kind::Binary`](crate::decision_variable::Kind).
/// - For every active or inactive [`crate::Sos1Constraint`], `variables` is
///   non-empty and every member is registered in [`Self::decision_variables`].
///   SOS1 does not require [`Kind::Binary`](crate::decision_variable::Kind).
///
/// These invariants are enforced at every construction or mutation entry
/// point: [`Instance::builder`] (which accepts active and inactive maps for all four
/// families and validates
/// each), the post-construction setters [`Self::insert_constraint`] /
/// [`Self::add_constraint`] / [`Self::add_indicator_constraint`] /
/// [`Self::add_one_hot_constraint`] / [`Self::add_sos1_constraint`], and the
/// `deactivate_constraint` / `deactivate_indicator_constraint` /
/// `deactivate_one_hot_constraint` / `deactivate_sos1_constraint` /
/// `convert_all_one_hots_to_constraints` / `convert_all_sos1_to_constraints`
/// paths that populate the inactive maps. Constraint-family storage is mutated
/// through operation-level collection primitives so active/inactive
/// disjointness, inactive metadata, and context sidecars remain attached to
/// owned row IDs.
///
#[derive(
    Debug,
    Clone,
    PartialEq,
    getset::Getters,
    getset::CopyGetters,
    Default,
    crate::logical_memory::LogicalMemoryProfile,
)]
pub struct Instance {
    #[getset(get_copy = "pub")]
    sense: Sense,
    #[getset(get = "pub")]
    objective: Function,
    /// Objective semantics presented by Solution and SampleSet evaluation.
    ///
    /// `None` means that evaluation directly uses the active [`Self::sense`] /
    /// [`Self::objective`] pair and active optimality implicitly transports.
    /// A present value remains explicit even when its sense/function pair
    /// equals the active pair; equality is not a canonicalization rule.
    output_objective: Option<OutputObjective>,
    /// Created decision-variable rows, modeling labels, and fixed values.
    decision_variables: DecisionVariableTable,

    /// Regular constraints collection (active + inactive).
    constraint_collection: ConstraintCollection<Constraint>,

    /// Indicator constraints collection (active + inactive).
    indicator_constraint_collection: ConstraintCollection<IndicatorConstraint>,

    /// One-hot constraints collection (active + inactive).
    one_hot_constraint_collection: ConstraintCollection<OneHotConstraint>,

    /// SOS1 constraints collection (active + inactive).
    sos1_constraint_collection: ConstraintCollection<Sos1Constraint>,

    #[getset(get = "pub")]
    decision_variable_dependency: AcyclicAssignments,
    /// Named-function rows plus their modeling labels.
    named_functions: NamedFunctionTable<NamedFunction>,

    // Optional fields for additional metadata.
    // These fields are public since arbitrary values can be set without validation.
    pub parameters: Option<v1::Parameters>,
    pub description: Option<v1::instance::Description>,
    /// User-defined or third-party extension annotations.
    ///
    /// OMMX-reserved metadata is represented by explicit fields such as
    /// [`Self::description`].
    pub annotations: HashMap<String, String>,
}

impl Instance {
    /// Unique names of active constraints across every family.
    ///
    /// Unnamed and inactive constraints are excluded. An explicitly empty name
    /// is included. Names are deduplicated even when subscripts are ambiguous.
    pub fn active_constraint_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for_each_constraint_collection!(created, self, |_, collection| {
            names.extend(
                collection
                    .active()
                    .keys()
                    .filter_map(|id| collection.context().name(*id).map(str::to_owned)),
            );
        });
        names
    }

    /// Return the preserved objective semantics used for solver output.
    ///
    /// [`None`] identifies an instance whose active objective is also its
    /// output objective. [`Some`] returns the complete root-owned output value.
    /// See the [`OutputObjective`] invariants for an executable construction.
    pub fn output_objective(&self) -> Option<&OutputObjective> {
        self.output_objective.as_ref()
    }

    /// Map an optimality status proved for the active formulation to the
    /// status that is valid for the output objective.
    ///
    /// # Postconditions
    ///
    /// Active optimality is retained exactly while its proof transports to the
    /// output objective.
    ///
    /// ```
    /// use ommx::{
    ///     linear, v1::Optimality, ATol, Constraint, ConstraintID,
    ///     DecisionVariable, Function, Instance, Sense, VariableID,
    /// };
    /// use std::collections::BTreeMap;
    ///
    /// let variable = VariableID::from(1);
    /// let mut instance = Instance::builder()
    ///     .sense(Sense::Minimize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(variable, DecisionVariable::binary())]))
    ///     .active_constraints(BTreeMap::from([(
    ///         ConstraintID::from(1),
    ///         Constraint::equal_to_zero(Function::from(linear!(1))),
    ///     )]))
    ///     .build()
    ///     .unwrap();
    /// assert_eq!(
    ///     instance.map_active_optimality(Optimality::Optimal),
    ///     Optimality::Optimal,
    /// );
    ///
    /// instance
    ///     .uniform_penalty_method_with_fixed_weight(1.0, ATol::default())
    ///     .unwrap();
    /// assert_eq!(
    ///     instance.map_active_optimality(Optimality::Optimal),
    ///     Optimality::Unspecified,
    /// );
    /// assert_eq!(
    ///     instance.map_active_optimality(Optimality::NotOptimal),
    ///     Optimality::Unspecified,
    /// );
    /// ```
    pub fn map_active_optimality(&self, active: crate::v1::Optimality) -> crate::v1::Optimality {
        if self
            .output_objective
            .as_ref()
            .is_none_or(|output| output.preserves_optimality)
        {
            active
        } else {
            crate::v1::Optimality::Unspecified
        }
    }

    /// Preserve the current active objective pair when no output pair exists.
    fn capture_output_objective(&mut self) {
        if self.output_objective.is_some() {
            return;
        }
        self.output_objective = Some(OutputObjective::new(
            self.sense,
            self.objective.clone(),
            true,
        ));
    }

    /// Replace the active objective while preserving the previous objective
    /// pair for output reconstruction, without cloning an already planned
    /// replacement or the objective it supersedes.
    fn replace_active_objective_preserving_output(&mut self, replacement: Function) {
        if self.output_objective.is_some() {
            self.objective = replacement;
            return;
        }

        let original = std::mem::replace(&mut self.objective, replacement);
        self.output_objective = Some(OutputObjective::new(self.sense, original, true));
    }

    /// Record that the active formulation no longer provides an optimality
    /// proof for the reconstructed output semantics. Once lost, later rewrites
    /// cannot infer that guarantee again.
    ///
    /// Returns whether the guarantee changed from available to unavailable.
    fn invalidate_output_objective_optimality(&mut self) -> bool {
        let Some(output) = self.output_objective.as_mut() else {
            return false;
        };
        std::mem::replace(&mut output.preserves_optimality, false)
    }

    /// Objective pair that Solution and SampleSet evaluation must expose.
    fn objective_for_output(&self) -> (Sense, &Function) {
        self.output_objective
            .as_ref()
            .map(|output| (output.sense, &output.function))
            .unwrap_or((self.sense, &self.objective))
    }

    /// Access the decision-variable definition table.
    pub fn decision_variable_table(&self) -> &DecisionVariableTable {
        &self.decision_variables
    }

    /// Access decision-variable rows keyed by table-owned IDs.
    pub fn decision_variables(&self) -> &BTreeMap<VariableID, DecisionVariable> {
        self.decision_variables.entries()
    }

    /// Access the per-variable modeling-label store.
    pub fn variable_labels(&self) -> &VariableLabelStore {
        self.decision_variables.labels()
    }

    /// Replace the modeling label for a decision variable owned by this instance.
    pub fn set_variable_label(
        &mut self,
        id: VariableID,
        label: ModelingLabel,
    ) -> crate::Result<()> {
        self.decision_variables.set_label(id, label)
    }

    /// Access table-owned fixed decision-variable values.
    pub fn fixed_decision_variable_values(&self) -> &BTreeMap<VariableID, f64> {
        self.decision_variables.fixed_values()
    }

    /// Return the fixed value for one decision variable, if it is fixed.
    pub fn fixed_decision_variable_value(&self, id: VariableID) -> Option<f64> {
        self.decision_variables.fixed_value(id)
    }

    /// Return one variable's algebraic domain bounds for bound tightening.
    ///
    /// The instance owns the complete domain information: a fixed value takes
    /// precedence over the row's kind and bound. Otherwise, continuous bounds
    /// and finite-domain bounds expand to `[lower - atol, upper + atol]`,
    /// integer kinds use their canonical endpoints, and semi kinds include
    /// the zero alternative. Unbounded sides
    /// remain infinite; they are not replaced by finite evaluation endpoints.
    ///
    /// This does not invert floating-point bound membership or infer ranges
    /// from constraints or dependency expressions.
    /// Returns `None` for an unknown ID. Callers must supply finite `atol < 1`.
    fn decision_variable_domain_bounds(
        &self,
        id: VariableID,
        atol: crate::ATol,
    ) -> Option<(f64, f64)> {
        debug_assert!(atol.into_inner().is_finite() && atol.into_inner() < 1.0);
        let variable = self.decision_variables().get(&id)?;
        if let Some(value) = self.fixed_decision_variable_value(id) {
            return Some((value, value));
        }
        let (mut lower, mut upper) = match variable.kind() {
            crate::Kind::Continuous | crate::Kind::SemiContinuous | crate::Kind::FiniteDomain => {
                let bound = variable.bound();
                (
                    bound.lower() - atol.into_inner(),
                    bound.upper() + atol.into_inner(),
                )
            }
            crate::Kind::Integer | crate::Kind::SemiInteger | crate::Kind::Binary => {
                (variable.bound().lower(), variable.bound().upper())
            }
        };
        if matches!(
            variable.kind(),
            crate::Kind::SemiContinuous | crate::Kind::SemiInteger
        ) {
            lower = lower.min(0.0);
            upper = upper.max(0.0);
        }
        Some((lower, upper))
    }

    /// Access named-function rows plus their modeling labels.
    pub fn named_function_table(&self) -> &NamedFunctionTable<NamedFunction> {
        &self.named_functions
    }

    /// Access named-function row payloads keyed by table-owned IDs.
    pub fn named_functions(&self) -> &BTreeMap<NamedFunctionID, NamedFunction> {
        self.named_functions.entries()
    }

    /// Access the per-named-function modeling-label store.
    pub fn named_function_labels(&self) -> &crate::named_function::NamedFunctionLabelStore {
        self.named_functions.labels()
    }

    /// Replace the modeling label for a named function owned by this instance.
    pub fn set_named_function_label(
        &mut self,
        id: NamedFunctionID,
        label: ModelingLabel,
    ) -> crate::Result<()> {
        self.named_functions.set_label(id, label)
    }

    /// All retained constraints, regardless of role.
    pub fn constraints(&self) -> &ConstraintCollection<Constraint> {
        &self.constraint_collection
    }

    /// Active constraints.
    pub fn active_constraints(&self) -> &BTreeMap<ConstraintID, Constraint> {
        self.constraint_collection.active()
    }

    /// Inactive regular constraints retained as Interpretation Context.
    ///
    /// These are evaluated for result interpretation but are not conditions of
    /// the Active Formulation. See [`Self`] for these roles and the owning
    /// transformation for its preservation guarantees.
    pub fn inactive_constraints(
        &self,
    ) -> &BTreeMap<ConstraintID, (Constraint, InactiveConstraintMetadata)> {
        self.constraint_collection.inactive()
    }

    /// The full constraint collection (active + inactive).
    pub fn constraint_collection(&self) -> &ConstraintCollection<Constraint> {
        &self.constraint_collection
    }

    /// Access the per-constraint context store.
    pub fn constraint_context(&self) -> &ConstraintContextStore<ConstraintID> {
        self.constraint_collection.context()
    }

    /// Replace the context for a regular constraint owned by this instance.
    pub fn set_constraint_context(
        &mut self,
        id: ConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.constraint_collection
            .set_context_for_owner(id, context, "constraint")
    }

    /// All retained indicator constraints, regardless of role.
    pub fn indicator_constraints(&self) -> &ConstraintCollection<IndicatorConstraint> {
        &self.indicator_constraint_collection
    }

    /// Active indicator constraints.
    pub fn active_indicator_constraints(
        &self,
    ) -> &BTreeMap<crate::IndicatorConstraintID, IndicatorConstraint> {
        self.indicator_constraint_collection.active()
    }

    /// Inactive indicator constraints.
    pub fn inactive_indicator_constraints(
        &self,
    ) -> &BTreeMap<crate::IndicatorConstraintID, (IndicatorConstraint, InactiveConstraintMetadata)>
    {
        self.indicator_constraint_collection.inactive()
    }

    /// The full indicator constraint collection (active + inactive).
    pub fn indicator_constraint_collection(&self) -> &ConstraintCollection<IndicatorConstraint> {
        &self.indicator_constraint_collection
    }

    /// Access the per-indicator-constraint context store.
    pub fn indicator_constraint_context(
        &self,
    ) -> &ConstraintContextStore<crate::IndicatorConstraintID> {
        self.indicator_constraint_collection.context()
    }

    /// Replace the context for an indicator constraint owned by this instance.
    pub fn set_indicator_constraint_context(
        &mut self,
        id: crate::IndicatorConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.indicator_constraint_collection.set_context_for_owner(
            id,
            context,
            "indicator constraint",
        )
    }

    /// All retained one hot constraints, regardless of role.
    pub fn one_hot_constraints(&self) -> &ConstraintCollection<crate::OneHotConstraint> {
        &self.one_hot_constraint_collection
    }

    /// Active one-hot constraints.
    pub fn active_one_hot_constraints(
        &self,
    ) -> &BTreeMap<crate::OneHotConstraintID, OneHotConstraint> {
        self.one_hot_constraint_collection.active()
    }

    /// Inactive one-hot constraints.
    pub fn inactive_one_hot_constraints(
        &self,
    ) -> &BTreeMap<crate::OneHotConstraintID, (OneHotConstraint, InactiveConstraintMetadata)> {
        self.one_hot_constraint_collection.inactive()
    }

    /// The full one-hot constraint collection (active + inactive).
    pub fn one_hot_constraint_collection(&self) -> &ConstraintCollection<OneHotConstraint> {
        &self.one_hot_constraint_collection
    }

    /// Access the per-one-hot-constraint context store.
    pub fn one_hot_constraint_context(&self) -> &ConstraintContextStore<crate::OneHotConstraintID> {
        self.one_hot_constraint_collection.context()
    }

    /// Replace the context for a one-hot constraint owned by this instance.
    pub fn set_one_hot_constraint_context(
        &mut self,
        id: crate::OneHotConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.one_hot_constraint_collection
            .set_context_for_owner(id, context, "one-hot constraint")
    }

    /// All retained sos1 constraints, regardless of role.
    pub fn sos1_constraints(&self) -> &ConstraintCollection<crate::Sos1Constraint> {
        &self.sos1_constraint_collection
    }

    /// Active SOS1 constraints.
    pub fn active_sos1_constraints(&self) -> &BTreeMap<crate::Sos1ConstraintID, Sos1Constraint> {
        self.sos1_constraint_collection.active()
    }

    /// Inactive SOS1 constraints.
    pub fn inactive_sos1_constraints(
        &self,
    ) -> &BTreeMap<crate::Sos1ConstraintID, (Sos1Constraint, InactiveConstraintMetadata)> {
        self.sos1_constraint_collection.inactive()
    }

    /// The full SOS1 constraint collection (active + inactive).
    pub fn sos1_constraint_collection(&self) -> &ConstraintCollection<Sos1Constraint> {
        &self.sos1_constraint_collection
    }

    /// Access the per-SOS1-constraint context store.
    pub fn sos1_constraint_context(&self) -> &ConstraintContextStore<crate::Sos1ConstraintID> {
        self.sos1_constraint_collection.context()
    }

    /// Replace the context for an SOS1 constraint owned by this instance.
    pub fn set_sos1_constraint_context(
        &mut self,
        id: crate::Sos1ConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.sos1_constraint_collection
            .set_context_for_owner(id, context, "SOS1 constraint")
    }

    /// Return all active constraint families, including regular constraints.
    /// Inactive rows are excluded; this is not an adapter support declaration.
    pub fn active_constraint_kinds(&self) -> ConstraintKinds {
        let mut kinds = self.active_special_constraint_kinds();
        if !self.constraint_collection.active().is_empty() {
            kinds.insert(ConstraintKind::Regular);
        }
        kinds
    }

    /// Return the special constraint families active in this instance.
    ///
    /// Only active constraints are considered; inactive constraints are
    /// excluded. The result does not describe an [`crate::InstanceClass`] or
    /// establish adapter applicability.
    pub fn active_special_constraint_kinds(&self) -> ConstraintKinds {
        let mut kinds = ConstraintKinds::new();
        for_each_constraint_collection!(created, self, |kind, collection| {
            if kind != ConstraintKind::Regular && !collection.active().is_empty() {
                kinds.insert(kind);
            }
        });
        kinds
    }

    /// Lower selected active special constraint families into regular constraints.
    ///
    /// When writing a solver integration, select the families that the backend
    /// cannot accept natively in `kinds_to_lower`. Unselected families remain
    /// active, and passing an empty set leaves the instance unchanged. The
    /// original constraints are retained in their inactive collections, with
    /// provenance linking generated regular constraints to their sources.
    ///
    /// Lowering alone need not make the instance acceptable to the backend:
    /// generated variables or regular constraints may violate other input
    /// requirements. Check the resulting [`crate::InstanceClass`] membership,
    /// or use [`Self::prepare`] to target a class with a policy.
    ///
    /// # Conversion rules
    ///
    /// See [`Self::convert_all_indicators_to_constraints`],
    /// [`Self::convert_all_one_hots_to_constraints`], and
    /// [`Self::convert_all_sos1_to_constraints`] for each family's formulas,
    /// preconditions, and mutation guarantees. `atol` controls zero-sensitive
    /// interval bounds for Indicator bodies. Lowering assumes exact discrete
    /// values; it does not round approximate solver output near 0 or 1.
    ///
    /// # Returns
    ///
    /// Returns the set of families that were requested and active, and therefore
    /// actually lowered. Families are processed in the deterministic order
    /// `Indicator`, `OneHot`, `Sos1`, matching [`ConstraintKinds`]'s
    /// iteration order. The set is empty when no selected family was active.
    ///
    /// # Errors
    ///
    /// Returns an error from a selected conversion, for example when Big-M
    /// lowering requires a finite bound that is unavailable or the generated
    /// constraint IDs cannot be allocated. Completed
    /// conversions are not rolled back if a later conversion fails, including
    /// a later one-hot conversion within the same family. To preserve the
    /// source instance, lower a clone and discard it on error.
    #[tracing::instrument(skip_all)]
    pub fn lower_special_constraints(
        &mut self,
        kinds_to_lower: &ConstraintKinds,
        atol: crate::ATol,
    ) -> crate::Result<ConstraintKinds> {
        // Validate the complete selector before applying any transformation.
        for kind in kinds_to_lower {
            match kind {
                ConstraintKind::Regular => {
                    crate::bail!("Regular constraints cannot be lowered as special constraints")
                }
                ConstraintKind::Indicator | ConstraintKind::OneHot | ConstraintKind::Sos1 => (),
            }
        }
        let mut lowered = ConstraintKinds::new();

        // Iterate in a fixed order so logs / callers see deterministic output.
        for kind in [
            ConstraintKind::Indicator,
            ConstraintKind::OneHot,
            ConstraintKind::Sos1,
        ] {
            if !kinds_to_lower.contains(&kind) {
                continue;
            }
            let lowered_any = match kind {
                ConstraintKind::Regular => unreachable!("only special families are dispatched"),
                ConstraintKind::Indicator => {
                    if self.indicator_constraint_collection.active().is_empty() {
                        false
                    } else {
                        self.convert_all_indicators_to_constraints(atol)?;
                        true
                    }
                }
                ConstraintKind::OneHot => {
                    if self.one_hot_constraint_collection.active().is_empty() {
                        false
                    } else {
                        self.convert_all_one_hots_to_constraints()?;
                        true
                    }
                }
                ConstraintKind::Sos1 => {
                    if self.sos1_constraint_collection.active().is_empty() {
                        false
                    } else {
                        self.convert_all_sos1_to_constraints()?;
                        true
                    }
                }
            };
            if lowered_any {
                tracing::info!(
                    "lower_special_constraints: lowered {kind:?} to regular constraints"
                );
                lowered.insert(kind);
            }
        }
        Ok(lowered)
    }
}

/// Optimization problem instance with parameters
///
/// # Mathematical operations
///
/// `ParametricInstance` owns the same root operations as [`Instance`] and also
/// owns the parameter-specialization operation. Parameter IDs share the
/// [`VariableID`] namespace with decision variables, so only the enclosing
/// parametric instance can interpret an expression reference as a decision
/// variable or a parameter.
///
/// [`Self::with_parameters`] applies a parameter assignment to produce a
/// concrete [`Instance`]. This is a root operation: it substitutes parameter
/// values out of every expression-bearing component while preserving structural
/// constraint families whose member IDs must already be real decision
/// variables.
///
/// # Invariants
///
/// - Constraint numbers are unique across all active and inactive families,
///   as on [`Instance`]. Constructors and protobuf parsing reject collisions.
///
/// - [`Self::decision_variables`] owns the
///   [`DecisionVariableTable`]: row IDs, decision-variable modeling
///   labels, and fixed values share one table owner.
/// - The decision-variable table rejects labels or fixed values for unknown
///   variable IDs, and fixed values must satisfy the corresponding row's
///   kind/bound.
/// - [`Self::parameters`] owns the parameter ID universe and parameter
///   modeling labels through [`ParameterTable`]. Parameter IDs intentionally
///   use [`VariableID`] rather than a separate `ParameterID`, because
///   algebraic expressions cannot distinguish decision-variable references
///   from parameter references without the enclosing root.
/// - [`Self::decision_variables`] and [`Self::parameters`] together contain
///   every ID that may appear in the objective, output objective,
///   regular/indicator constraint bodies, named functions, and dependency RHS
///   expressions.
/// - The IDs of [`Self::decision_variables`] and [`Self::parameters`] are
///   disjoint sets. This shared-namespace invariant is host-level state and
///   is validated by [`ParametricInstance::builder`] / protobuf parsing, not
///   by [`ParameterTable`] alone.
/// - The keys of [`Self::active_constraints`] and [`Self::inactive_constraints`] are disjoint sets.
/// - The keys of [`Self::decision_variable_dependency`] must be in [`Self::decision_variables`],
///   but must NOT be used in the active objective or active constraints.
///   The RHS expressions of [`Self::decision_variable_dependency`] may
///   reference IDs from [`Self::decision_variables`] or [`Self::parameters`],
///   and may not reference undefined IDs. Parameter IDs in RHS expressions are
///   evaluated by [`Self::with_parameters`].
/// - [`Self::output_objective`] has the same atomic sense/function/optimality
///   semantics as [`Instance::output_objective`]. Its function may reference
///   decision-variable or parameter IDs, including fixed, dependent, or
///   otherwise inactive decision variables. Parameter references are
///   specialized by [`Self::with_parameters`] before the pair is installed on
///   the resulting [`Instance`].
/// - Decision variables are classified into mutually exclusive roles:
///   - **active**: Variable IDs appearing in the active objective or active constraints
///   - **fixed**: Variable IDs present in [`Self::fixed_decision_variable_values`] and not active
///   - **dependent**: Keys of `decision_variable_dependency` that are not active or fixed
///   - **irrelevant**: All other declared variables; these do not affect the active formulation
/// - [`DecisionVariableUsage`] is the reverse-usage index for active decision variables only.
/// - [`Self::named_functions`] is keyed by the table-owned
///   [`NamedFunctionID`]; named-function rows do not carry IDs.
/// - [`Self::named_functions`] may contain fixed or dependent decision-variable
///   IDs (like `inactive_constraints`) and may also reference parameter IDs.
///   Every referenced ID must be registered in either
///   [`Self::decision_variables`] or [`Self::parameters`], but decision-variable
///   IDs appearing only in named functions are NOT included in the "active" set
///   calculation.
/// - Modeling-label and constraint-context sidecars are owned by their
///   corresponding top-level table or collection; every label/context ID must
///   refer to an existing decision variable, parameter, named function, or
///   active/inactive constraint in that owner. Parameter labels are owned by
///   [`ParameterTable`]; parameter IDs are not valid variable-label IDs.
/// - Fixed decision-variable values are owned by
///   [`DecisionVariableTable`]. The root [`ParametricInstance`] owns
///   the host-level invariant that fixed IDs are disjoint from active and
///   dependent variables, and from parameter IDs via the shared namespace rule.
///
/// ## Special-constraint invariants
///
/// The same special-constraint invariants apply as on [`Instance`], with one
/// key difference: function bodies in indicator and regular constraints may
/// reference parameter IDs (which are substituted via
/// [`Self::with_parameters`]), but **structural** variable positions cannot
/// — they must be real decision variables. Specifically:
///
/// - For every active or inactive [`crate::IndicatorConstraint`], the
///   `indicator_variable` is registered in [`Self::decision_variables`]
///   (not [`Self::parameters`]) and has
///   [`Kind::Binary`](crate::decision_variable::Kind). The function body
///   may reference any defined variable or parameter.
/// - For every active or inactive [`crate::OneHotConstraint`], every member of
///   `variables` is registered in [`Self::decision_variables`] and has
///   [`Kind::Binary`](crate::decision_variable::Kind).
/// - For every active or inactive [`crate::Sos1Constraint`], `variables` is
///   non-empty and every member is registered in [`Self::decision_variables`].
/// - The constraint id-disjointness invariants (active vs. inactive, per kind)
///   match [`Instance`].
///
/// These invariants are enforced at every construction or mutation entry
/// point: [`ParametricInstance::builder`] (which mirrors
/// [`Instance::builder`] and accepts active and inactive maps for all four families,
/// validating each),
/// and the post-construction setters [`Self::add_constraint`] /
/// [`Self::add_indicator_constraint`] / [`Self::add_one_hot_constraint`] /
/// [`Self::add_sos1_constraint`].
///
/// [`Self::with_parameters`] partially evaluates parameter IDs out of every
/// expression that could contain one when materializing a parametric
/// instance into an [`Instance`]: the active objective, output objective,
/// active and inactive regular constraint bodies, active and inactive indicator
/// constraint function bodies, named functions, and
/// `decision_variable_dependency` RHS expressions. OneHot/SOS1 collections
/// (active and inactive) pass through unchanged because their variable sets are
/// required to be real decision variables at construction time. The resulting
/// [`Instance`] satisfies its own (stricter) invariants — no parameter IDs
/// survive anywhere.
///
#[derive(Debug, Clone, PartialEq, getset::Getters, Default)]
pub struct ParametricInstance {
    #[getset(get = "pub")]
    sense: Sense,
    #[getset(get = "pub")]
    objective: Function,
    /// Objective semantics presented after parameter specialization and
    /// evaluation.
    ///
    /// `None` means the specialized active [`Self::sense`] /
    /// [`Self::objective`] pair is also the output pair. A present function may
    /// reference both decision-variable and parameter IDs owned by this root,
    /// and the value remains explicit even if specialization makes its pair
    /// equal to the active pair.
    output_objective: Option<OutputObjective>,
    /// Created decision-variable rows, modeling labels, and fixed values.
    decision_variables: DecisionVariableTable,
    #[getset(get = "pub")]
    parameters: ParameterTable,

    /// Regular constraints collection (active + inactive).
    constraint_collection: ConstraintCollection<Constraint>,

    /// Indicator constraints collection (active + inactive).
    indicator_constraint_collection: ConstraintCollection<IndicatorConstraint>,

    /// One-hot constraints collection (active + inactive).
    one_hot_constraint_collection: ConstraintCollection<OneHotConstraint>,

    /// SOS1 constraints collection (active + inactive).
    sos1_constraint_collection: ConstraintCollection<Sos1Constraint>,

    #[getset(get = "pub")]
    decision_variable_dependency: AcyclicAssignments,
    /// Named-function rows plus their modeling labels.
    named_functions: NamedFunctionTable<NamedFunction>,

    // Optional fields for additional metadata.
    // These fields are public since arbitrary values can be set without validation.
    pub description: Option<v1::instance::Description>,
    /// User-defined or third-party extension annotations.
    ///
    /// OMMX-reserved metadata is represented by explicit fields such as
    /// [`Self::description`].
    pub annotations: HashMap<String, String>,
}

impl ParametricInstance {
    /// Unique decision-variable names, excluding unnamed variables and parameters.
    /// An explicitly empty name is included.
    pub fn decision_variable_names(&self) -> BTreeSet<String> {
        self.decision_variables
            .keys()
            .filter_map(|id| self.variable_labels().name(*id).map(str::to_owned))
            .collect()
    }

    /// Unique names of active constraints across every family.
    ///
    /// Unnamed and inactive constraints are excluded. An explicitly empty name
    /// is included. Names are deduplicated even when subscripts are ambiguous.
    pub fn active_constraint_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for_each_constraint_collection!(created, self, |_, collection| {
            names.extend(
                collection
                    .active()
                    .keys()
                    .filter_map(|id| collection.context().name(*id).map(str::to_owned)),
            );
        });
        names
    }

    /// Return the preserved objective semantics used after specialization.
    ///
    /// `None` means the active [`Self::sense`] and [`Self::objective`] define
    /// the output semantics directly.
    pub fn output_objective(&self) -> Option<&OutputObjective> {
        self.output_objective.as_ref()
    }

    /// Access the decision-variable definition table.
    pub fn decision_variable_table(&self) -> &DecisionVariableTable {
        &self.decision_variables
    }

    /// Access decision-variable rows keyed by table-owned IDs.
    pub fn decision_variables(&self) -> &BTreeMap<VariableID, DecisionVariable> {
        self.decision_variables.entries()
    }

    /// Access the per-variable modeling-label store.
    pub fn variable_labels(&self) -> &VariableLabelStore {
        self.decision_variables.labels()
    }

    /// Replace the modeling label for a decision variable owned by this
    /// parametric instance.
    pub fn set_variable_label(
        &mut self,
        id: VariableID,
        label: ModelingLabel,
    ) -> crate::Result<()> {
        self.decision_variables.set_label(id, label)
    }

    /// Access table-owned fixed decision-variable values.
    pub fn fixed_decision_variable_values(&self) -> &BTreeMap<VariableID, f64> {
        self.decision_variables.fixed_values()
    }

    /// Return the fixed value for one decision variable, if it is fixed.
    pub fn fixed_decision_variable_value(&self, id: VariableID) -> Option<f64> {
        self.decision_variables.fixed_value(id)
    }

    /// Access named-function rows plus their modeling labels.
    pub fn named_function_table(&self) -> &NamedFunctionTable<NamedFunction> {
        &self.named_functions
    }

    /// Access named-function row payloads keyed by table-owned IDs.
    pub fn named_functions(&self) -> &BTreeMap<NamedFunctionID, NamedFunction> {
        self.named_functions.entries()
    }

    /// Access the per-named-function modeling-label store.
    pub fn named_function_labels(&self) -> &crate::named_function::NamedFunctionLabelStore {
        self.named_functions.labels()
    }

    /// Replace the modeling label for a named function owned by this parametric
    /// instance.
    pub fn set_named_function_label(
        &mut self,
        id: NamedFunctionID,
        label: ModelingLabel,
    ) -> crate::Result<()> {
        self.named_functions.set_label(id, label)
    }

    /// All retained constraints, regardless of role.
    pub fn constraints(&self) -> &ConstraintCollection<Constraint> {
        &self.constraint_collection
    }

    /// Active constraints.
    pub fn active_constraints(&self) -> &BTreeMap<ConstraintID, Constraint> {
        self.constraint_collection.active()
    }

    /// Inactive constraints.
    pub fn inactive_constraints(
        &self,
    ) -> &BTreeMap<ConstraintID, (Constraint, InactiveConstraintMetadata)> {
        self.constraint_collection.inactive()
    }

    /// The full constraint collection (active + inactive).
    pub fn constraint_collection(&self) -> &ConstraintCollection<Constraint> {
        &self.constraint_collection
    }

    /// Access the per-constraint context store.
    pub fn constraint_context(&self) -> &ConstraintContextStore<ConstraintID> {
        self.constraint_collection.context()
    }

    /// Replace the context for a regular constraint owned by this parametric
    /// instance.
    pub fn set_constraint_context(
        &mut self,
        id: ConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.constraint_collection
            .set_context_for_owner(id, context, "constraint")
    }

    /// All retained indicator constraints, regardless of role.
    pub fn indicator_constraints(&self) -> &ConstraintCollection<IndicatorConstraint> {
        &self.indicator_constraint_collection
    }

    /// Active indicator constraints.
    pub fn active_indicator_constraints(
        &self,
    ) -> &BTreeMap<crate::IndicatorConstraintID, IndicatorConstraint> {
        self.indicator_constraint_collection.active()
    }

    /// Inactive indicator constraints.
    pub fn inactive_indicator_constraints(
        &self,
    ) -> &BTreeMap<crate::IndicatorConstraintID, (IndicatorConstraint, InactiveConstraintMetadata)>
    {
        self.indicator_constraint_collection.inactive()
    }

    /// The full indicator constraint collection.
    pub fn indicator_constraint_collection(&self) -> &ConstraintCollection<IndicatorConstraint> {
        &self.indicator_constraint_collection
    }

    /// Access the per-indicator-constraint context store.
    pub fn indicator_constraint_context(
        &self,
    ) -> &ConstraintContextStore<crate::IndicatorConstraintID> {
        self.indicator_constraint_collection.context()
    }

    /// Replace the context for an indicator constraint owned by this parametric
    /// instance.
    pub fn set_indicator_constraint_context(
        &mut self,
        id: crate::IndicatorConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.indicator_constraint_collection.set_context_for_owner(
            id,
            context,
            "indicator constraint",
        )
    }

    /// All retained one hot constraints, regardless of role.
    pub fn one_hot_constraints(&self) -> &ConstraintCollection<crate::OneHotConstraint> {
        &self.one_hot_constraint_collection
    }

    /// Active one-hot constraints.
    pub fn active_one_hot_constraints(
        &self,
    ) -> &BTreeMap<crate::OneHotConstraintID, OneHotConstraint> {
        self.one_hot_constraint_collection.active()
    }

    /// Inactive one-hot constraints.
    pub fn inactive_one_hot_constraints(
        &self,
    ) -> &BTreeMap<crate::OneHotConstraintID, (OneHotConstraint, InactiveConstraintMetadata)> {
        self.one_hot_constraint_collection.inactive()
    }

    /// The full one-hot constraint collection.
    pub fn one_hot_constraint_collection(&self) -> &ConstraintCollection<OneHotConstraint> {
        &self.one_hot_constraint_collection
    }

    /// Access the per-one-hot-constraint context store.
    pub fn one_hot_constraint_context(&self) -> &ConstraintContextStore<crate::OneHotConstraintID> {
        self.one_hot_constraint_collection.context()
    }

    /// Replace the context for a one-hot constraint owned by this parametric
    /// instance.
    pub fn set_one_hot_constraint_context(
        &mut self,
        id: crate::OneHotConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.one_hot_constraint_collection
            .set_context_for_owner(id, context, "one-hot constraint")
    }

    /// All retained sos1 constraints, regardless of role.
    pub fn sos1_constraints(&self) -> &ConstraintCollection<crate::Sos1Constraint> {
        &self.sos1_constraint_collection
    }

    /// Active SOS1 constraints.
    pub fn active_sos1_constraints(&self) -> &BTreeMap<crate::Sos1ConstraintID, Sos1Constraint> {
        self.sos1_constraint_collection.active()
    }

    /// Inactive SOS1 constraints.
    pub fn inactive_sos1_constraints(
        &self,
    ) -> &BTreeMap<crate::Sos1ConstraintID, (Sos1Constraint, InactiveConstraintMetadata)> {
        self.sos1_constraint_collection.inactive()
    }

    /// The full SOS1 constraint collection.
    pub fn sos1_constraint_collection(&self) -> &ConstraintCollection<Sos1Constraint> {
        &self.sos1_constraint_collection
    }

    /// Access the per-SOS1-constraint context store.
    pub fn sos1_constraint_context(&self) -> &ConstraintContextStore<crate::Sos1ConstraintID> {
        self.sos1_constraint_collection.context()
    }

    /// Replace the context for an SOS1 constraint owned by this parametric
    /// instance.
    pub fn set_sos1_constraint_context(
        &mut self,
        id: crate::Sos1ConstraintID,
        context: ConstraintContext,
    ) -> crate::Result<()> {
        self.sos1_constraint_collection
            .set_context_for_owner(id, context, "SOS1 constraint")
    }
}

fn maximum_number<T: crate::ConstraintType>(collection: &ConstraintCollection<T>) -> Option<u64> {
    collection
        .active()
        .keys()
        .next_back()
        .copied()
        .map(Into::into)
        .max(
            collection
                .inactive()
                .keys()
                .next_back()
                .copied()
                .map(Into::into),
        )
}

// Both model roots own the same collection queries and constraint-number invariant.
// These implementations stay inside the instance module and grant no mutation authority.
macro_rules! constraint_collection_queries {
    ($owner:ty) => {
        impl $owner {
            // Flat annotations need this model-owned aggregate without access to storage.
            pub(crate) fn active_constraint_count(&self) -> usize {
                let mut count = 0;
                for_each_constraint_collection!(created, self, |_, collection| {
                    count += collection.active().len();
                });
                count
            }

            fn validate_constraint_ids(&self) -> crate::Result<()> {
                let mut ids = crate::constraint_ids::ConstraintIds::default();
                for_each_constraint_collection!(created, self, |_, collection| {
                    ids.created(collection)?;
                });
                Ok(())
            }

            fn maximum_constraint_number(&self) -> Option<u64> {
                let mut maximum = None;
                for_each_constraint_collection!(created, self, |_, collection| {
                    maximum = maximum.max(maximum_number(collection));
                });
                maximum
            }

            fn ensure_constraint_id_capacity(&self, count: usize) -> crate::Result<()> {
                if count == 0 {
                    return Ok(());
                }
                let count = u64::try_from(count)
                    .map_err(|_| crate::error!("Constraint ID allocation count exceeds u64"))?;
                if let Some(maximum_id) = self.maximum_constraint_number() {
                    maximum_id.checked_add(count).ok_or_else(|| crate::error!(
                        { maximum_id, count },
                        "Cannot allocate {count} consecutive constraint IDs after maximum ID {maximum_id}"
                    ))?;
                }
                Ok(())
            }

            fn next_constraint_number(&self) -> crate::Result<u64> {
                self.ensure_constraint_id_capacity(1)?;
                Ok(self.maximum_constraint_number().map_or(0, |id| id + 1))
            }
        }
    };
}

constraint_collection_queries!(Instance);
constraint_collection_queries!(ParametricInstance);

impl Instance {
    // Replacement within the regular family keeps its identity. Only ownership
    // by a different family conflicts with explicit regular insertion.
    fn validate_regular_constraint_number(&self, id: crate::ConstraintID) -> crate::Result<()> {
        fn check<T: crate::ConstraintType>(
            number: u64,
            collection: &ConstraintCollection<T>,
        ) -> crate::Result<()> {
            let id = T::ID::from(number);
            let state = if collection.active().contains_key(&id) {
                Some("active")
            } else if collection.inactive().contains_key(&id) {
                Some("inactive")
            } else {
                None
            };
            if let Some(state) = state {
                let family = T::KIND.as_str();
                crate::bail!({ number, family, state }, "Cannot insert regular constraint with number {number}: it is owned by a {state} {family} constraint");
            }
            Ok(())
        }
        let number = id.into_inner();
        for_each_constraint_collection!(created, self, |kind, collection| {
            if kind != crate::ConstraintKind::Regular {
                check(number, collection)?;
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod lower_special_constraints_tests {
    use super::*;
    use crate::{
        indicator_constraint::{IndicatorConstraint, IndicatorConstraintID},
        linear,
        one_hot_constraint::{OneHotConstraint, OneHotConstraintID},
        sos1_constraint::{Sos1Constraint, Sos1ConstraintID},
        ATol, Bound, DecisionVariable, Equality, Function, Kind, VariableID,
    };
    use maplit::btreemap;
    use std::collections::{BTreeMap, BTreeSet};

    /// Build an instance with one of each special constraint type, suitable
    /// for Big-M conversion (binary variables have bound [0, 1]).
    fn instance_with_all_special_constraint_kinds() -> Instance {
        let decision_variables = btreemap! {
            VariableID::from(0) => DecisionVariable::binary(),
            VariableID::from(1) => DecisionVariable::binary(),
            VariableID::from(2) => DecisionVariable::binary(),
            VariableID::from(3) => DecisionVariable::binary(),
        };
        let one_hot = OneHotConstraint::new(
            [VariableID::from(0), VariableID::from(1)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let sos1 = Sos1Constraint::new(
            [VariableID::from(2), VariableID::from(3)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        // Indicator: y=1 => x0 <= 0 (trivially satisfied since x0 in [0,1], upper=1>0 emits upper Big-M)
        let indicator = IndicatorConstraint::new(
            VariableID::from(1),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(0)),
            crate::IndicatorTriggerValue::One,
        );
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(
                IndicatorConstraintID::from(1),
                indicator,
            )]))
            .active_one_hot_constraints(BTreeMap::from([(OneHotConstraintID::from(2), one_hot)]))
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(3), sos1)]))
            .build()
            .unwrap()
    }

    #[test]
    fn noop_when_no_kinds_are_selected() {
        let mut instance = instance_with_all_special_constraint_kinds();
        let kinds_to_lower = ConstraintKinds::new();
        let before_indicators = instance.active_indicator_constraints().clone();
        let before_one_hots = instance.active_one_hot_constraints().clone();
        let before_sos1 = instance.active_sos1_constraints().clone();

        let lowered = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap();

        assert!(lowered.is_empty());
        assert_eq!(instance.active_indicator_constraints(), &before_indicators);
        assert_eq!(instance.active_one_hot_constraints(), &before_one_hots);
        assert_eq!(instance.active_sos1_constraints(), &before_sos1);
    }

    #[test]
    fn lowers_only_selected_kinds() {
        let mut instance = instance_with_all_special_constraint_kinds();
        let kinds_to_lower: ConstraintKinds = [ConstraintKind::Indicator, ConstraintKind::OneHot]
            .into_iter()
            .collect();

        let lowered = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap();

        assert_eq!(lowered, kinds_to_lower);
        assert!(instance.active_indicator_constraints().is_empty());
        assert!(instance.active_one_hot_constraints().is_empty());
        assert!(!instance.active_sos1_constraints().is_empty());
        assert_eq!(
            instance.active_special_constraint_kinds(),
            [ConstraintKind::Sos1].into_iter().collect()
        );
    }

    #[test]
    fn lowers_every_selected_kind() {
        let mut instance = instance_with_all_special_constraint_kinds();
        let kinds_to_lower: ConstraintKinds = [
            ConstraintKind::Indicator,
            ConstraintKind::OneHot,
            ConstraintKind::Sos1,
        ]
        .into_iter()
        .collect();

        let lowered = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap();

        assert_eq!(lowered, kinds_to_lower);
        assert!(instance.active_special_constraint_kinds().is_empty());
    }

    #[test]
    fn skips_selected_kinds_that_are_not_active() {
        let decision_variables = btreemap! {
            VariableID::from(0) => DecisionVariable::binary(),
            VariableID::from(1) => DecisionVariable::binary(),
        };
        let one_hot = OneHotConstraint::new(
            [VariableID::from(0), VariableID::from(1)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_one_hot_constraints(BTreeMap::from([(OneHotConstraintID::from(2), one_hot)]))
            .build()
            .unwrap();
        let kinds_to_lower: ConstraintKinds = [
            ConstraintKind::Indicator,
            ConstraintKind::OneHot,
            ConstraintKind::Sos1,
        ]
        .into_iter()
        .collect();

        let lowered = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap();

        let expected: ConstraintKinds = [ConstraintKind::OneHot].into_iter().collect();
        assert_eq!(lowered, expected);
        assert!(instance.active_one_hot_constraints().is_empty());
    }

    #[test]
    fn lowering_failure_is_propagated() {
        // SOS1 over a continuous variable with infinite bound cannot be Big-M
        // lowered; lower_special_constraints surfaces the underlying error.
        let dv = DecisionVariable::continuous();
        let sos1 = Sos1Constraint::new([VariableID::from(0)].into_iter().collect::<BTreeSet<_>>())
            .unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(3), sos1)]))
            .build()
            .unwrap();
        let kinds_to_lower: ConstraintKinds = [ConstraintKind::Sos1].into_iter().collect();

        let err = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap_err();
        assert!(err.to_string().contains("non-finite"));
    }

    #[test]
    fn earlier_kinds_remain_lowered_when_a_later_kind_fails() {
        // The public contract is deliberately non-atomic across families:
        // OneHot is lowered before this invalid SOS1 conversion fails.
        let one_hot = OneHotConstraint::new(
            [VariableID::from(0), VariableID::from(1)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let sos1 = Sos1Constraint::new([VariableID::from(2)].into_iter().collect()).unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(btreemap! {
                VariableID::from(0) => DecisionVariable::binary(),
                VariableID::from(1) => DecisionVariable::binary(),
                VariableID::from(2) => DecisionVariable::continuous(),
            })
            .active_constraints(BTreeMap::new())
            .active_one_hot_constraints(BTreeMap::from([(OneHotConstraintID::from(2), one_hot)]))
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(3), sos1)]))
            .build()
            .unwrap();
        let kinds_to_lower: ConstraintKinds = [ConstraintKind::OneHot, ConstraintKind::Sos1]
            .into_iter()
            .collect();

        let err = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap_err();

        assert!(err.to_string().contains("non-finite"));
        assert!(instance.active_one_hot_constraints().is_empty());
        assert_eq!(instance.inactive_one_hot_constraints().len(), 1);
        assert_eq!(instance.active_constraints().len(), 1);
        assert_eq!(instance.active_sos1_constraints().len(), 1);
        assert_eq!(
            instance.active_special_constraint_kinds(),
            [ConstraintKind::Sos1].into_iter().collect()
        );
    }

    #[test]
    fn indicator_conversion_remains_when_one_hot_lowering_exhausts_regular_constraint_ids() {
        let mut instance = instance_with_all_special_constraint_kinds();
        instance
            .insert_constraint(
                ConstraintID::from(u64::MAX - 1),
                Constraint::equal_to_zero(Function::Zero),
            )
            .unwrap();
        let mut after_indicator_conversion = instance.clone();
        assert_eq!(
            after_indicator_conversion
                .convert_all_indicators_to_constraints(ATol::default())
                .unwrap(),
            BTreeMap::from([(
                IndicatorConstraintID::from(1),
                vec![ConstraintID::from(u64::MAX)],
            )]),
        );
        let kinds_to_lower: ConstraintKinds = [ConstraintKind::Indicator, ConstraintKind::OneHot]
            .into_iter()
            .collect();

        instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap_err();

        assert_eq!(instance, after_indicator_conversion);
        assert!(instance.active_indicator_constraints().is_empty());
        assert_eq!(instance.active_one_hot_constraints().len(), 1);
    }

    #[test]
    fn integer_sos1_lowers_with_new_indicator() {
        // A single SOS1 over an integer variable with finite bound [-2, 3]:
        // lower_special_constraints should invoke the SOS1 Big-M conversion which
        // allocates a fresh binary indicator.
        let dv = DecisionVariable::new(
            Kind::Integer,
            Bound::new(-2.0, 3.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let sos1 = Sos1Constraint::new([VariableID::from(0)].into_iter().collect::<BTreeSet<_>>())
            .unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(3), sos1)]))
            .build()
            .unwrap();

        let kinds_to_lower: ConstraintKinds = [ConstraintKind::Sos1].into_iter().collect();
        let lowered = instance
            .lower_special_constraints(&kinds_to_lower, ATol::default())
            .unwrap();

        assert_eq!(lowered, kinds_to_lower);
        // Fresh binary indicator was allocated → decision variable count went up.
        assert_eq!(instance.decision_variables.len(), 2);
        assert!(instance.active_sos1_constraints().is_empty());
        assert!(!instance.active_constraints().is_empty());
    }
}
