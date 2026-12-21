//! Root optimization instance owner, Indicator Big-M lowering, and
//! substitution-aware One-Hot reification/promotion execution.

use crate::{
    is_one_hot_determined, plan_reify_and_promote_one_hot, BatchInfeasibility,
    BatchOperationalError, Coefficient, Constraint, ConstraintID, DecisionVariable, Equality,
    IdKey, IndicatorConstraint, IndicatorConstraintID, IndicatorPropagateOutcome,
    IndicatorTriggerValue, Kind, Linear, LinearError, OneHotConstraint, OneHotConstraintID,
    OneHotPropagateOutcome, OneHotReifyError, OrderedMap, OrderedSet, PlannedOneHot, PromotionView,
    RegularRowLookup, ReifiedPromotion, ReifyBatchError, Scalar, Sense, Tolerance, VariableID,
};

/// Error returned when constructing an [`Instance`] that violates host invariants.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum InstanceError {
    /// An expression, fixed value, or constraint referenced a [`VariableID`]
    /// absent from `decision_variables`.
    MissingVariable(VariableID),
    /// An indicator constraint's trigger variable did not have [`Kind::Binary`].
    IndicatorVariableNotBinary(IndicatorConstraintID, VariableID),
    /// A one-hot constraint member variable did not have [`Kind::Binary`].
    OneHotVariableNotBinary(OneHotConstraintID, VariableID),
    /// A stored fixed value was non-finite.
    NonFiniteFixedValue(VariableID),
    /// A fixed variable remained referenced by an active expression or constraint.
    FixedVariableInActiveFormulation(VariableID),
    /// A numeric constraint ID appeared in more than one constraint family.
    DuplicateConstraintID(u64),
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for InstanceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            InstanceError::MissingVariable(var_id) => {
                write!(f, "referenced decision variable {var_id} is not defined")
            }
            InstanceError::IndicatorVariableNotBinary(ic_id, var_id) => {
                write!(
                    f,
                    "indicator constraint {ic_id} references non-binary variable {var_id}"
                )
            }
            InstanceError::OneHotVariableNotBinary(oh_id, var_id) => {
                write!(
                    f,
                    "one-hot constraint {oh_id} references non-binary variable {var_id}"
                )
            }
            InstanceError::NonFiniteFixedValue(var_id) => {
                write!(f, "fixed value for variable {var_id} must be finite")
            }
            InstanceError::FixedVariableInActiveFormulation(var_id) => {
                write!(
                    f,
                    "fixed variable {var_id} cannot remain referenced in active formulation"
                )
            }
            InstanceError::DuplicateConstraintID(raw) => {
                write!(
                    f,
                    "constraint ID {raw} is used by multiple constraint families"
                )
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for InstanceError {}

/// Error returned by Indicator Big-M planning or conversion.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum IndicatorConversionError {
    /// The requested indicator constraint ID is not active in this instance.
    IndicatorNotFound(IndicatorConstraintID),
    /// A variable referenced by the indicator body is missing from `decision_variables`.
    MissingVariable(VariableID),
    /// The indicator body references a variable kind whose domain is not
    /// supported by interval Big-M lowering (`SemiContinuous`, `SemiInteger`, or `FiniteDomain`).
    UnsupportedVariableKind(VariableID, Kind),
    /// The indicator body has an unbounded upper endpoint (`+∞`), so the upper
    /// Big-M constant cannot be formed.
    NonFiniteUpperBound(IndicatorConstraintID),
    /// An equality indicator body has an unbounded lower endpoint (`-∞`), so
    /// the lower Big-M constant cannot be formed.
    NonFiniteLowerBound(IndicatorConstraintID),
    /// Interval-bound computation or Big-M row construction overflowed to a
    /// non-finite scalar.
    ArithmeticOverflow,
    /// Allocating the required new [`ConstraintID`]s would overflow `u64::MAX`.
    ConstraintIDExhausted,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for IndicatorConversionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            IndicatorConversionError::IndicatorNotFound(ic_id) => {
                write!(f, "indicator constraint {ic_id} not found")
            }
            IndicatorConversionError::MissingVariable(var_id) => {
                write!(f, "decision variable {var_id} not found")
            }
            IndicatorConversionError::UnsupportedVariableKind(var_id, kind) => {
                write!(
                    f,
                    "variable {var_id} has unsupported kind {kind:?} for indicator Big-M lowering"
                )
            }
            IndicatorConversionError::NonFiniteUpperBound(ic_id) => {
                write!(f, "indicator constraint {ic_id} has non-finite upper bound")
            }
            IndicatorConversionError::NonFiniteLowerBound(ic_id) => {
                write!(f, "indicator constraint {ic_id} has non-finite lower bound")
            }
            IndicatorConversionError::ArithmeticOverflow => {
                f.write_str("arithmetic overflow during indicator Big-M lowering")
            }
            IndicatorConversionError::ConstraintIDExhausted => {
                f.write_str("constraint ID space exhausted")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for IndicatorConversionError {}

/// Output of lowering a single indicator constraint: the removed indicator row
/// paired with the newly allocated regular [`ConstraintID`]s in insertion order.
pub type LoweredIndicator<N> = (IndicatorConstraint<N>, Vec<ConstraintID>);

/// Report returned by [`Instance::reify_and_promote_one_hot`].
pub type OneHotReificationReport<N> =
    OrderedMap<ConstraintID, ReifiedPromotion<OneHotConstraintID, OneHotReifyError<N>>>;

type PlannedIndicator<N> = (IndicatorConstraintID, Vec<Constraint<N>>);

/// An affine optimization instance with fixed values, regular constraints,
/// indicator constraints, and one-hot constraints.
///
/// Metadata (names, labels, provenance) and inactive constraint rows are kept
/// outside `ommx-core`. To ensure newly allocated constraint IDs never collide
/// with inactive constraints stored by an outer host (`ommx`), `Instance`
/// maintains a monotonic `next_constraint_id` watermark (`None` once `u64::MAX`
/// has been allocated or reserved).
///
/// # Invariants
/// - Every [`VariableID`] referenced in `objective`, `fixed_values`,
///   `constraints`, `indicator_constraints`, and `one_hot_constraints` exists
///   in `decision_variables`.
/// - Every stored value in `fixed_values` is finite, and no variable in
///   `fixed_values` is referenced by `objective`, `constraints`,
///   `indicator_constraints`, or `one_hot_constraints`.
/// - Every `indicator_constraints` entry has an `indicator_variable` with [`Kind::Binary`].
/// - Every `one_hot_constraints` entry has only [`Kind::Binary`] member variables.
/// - Numeric IDs across `constraints`, `indicator_constraints`, and
///   `one_hot_constraints` are pairwise disjoint.
/// - If `next_constraint_id == Some(next)`, then every numeric ID in
///   `constraints`, `indicator_constraints`, and `one_hot_constraints` is
///   strictly less than `next`.
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Instance<N> {
    sense: Sense,
    objective: Linear<N>,
    decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
    fixed_values: OrderedMap<VariableID, N>,
    constraints: OrderedMap<ConstraintID, Constraint<N>>,
    indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hot_constraints: OrderedMap<OneHotConstraintID, OneHotConstraint>,
    next_constraint_id: Option<u64>,
}

impl<N: Clone> Clone for Instance<N> {
    fn clone(&self) -> Self {
        Self {
            sense: self.sense,
            objective: self.objective.clone(),
            decision_variables: self.decision_variables.clone(),
            fixed_values: self.fixed_values.clone(),
            constraints: self.constraints.clone(),
            indicator_constraints: self.indicator_constraints.clone(),
            one_hot_constraints: self.one_hot_constraints.clone(),
            next_constraint_id: self.next_constraint_id,
        }
    }
}

fn check_linear_variables<N: Scalar>(
    expr: &Linear<N>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = expr.terms().iter();
    while let Some((var_id, _)) = it.next() {
        if !variables.contains_key(var_id) {
            return Err(InstanceError::MissingVariable(var_id));
        }
    }
    Ok(())
}

fn check_fixed_values<N: Scalar>(
    fixed_values: &OrderedMap<VariableID, N>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = fixed_values.iter();
    while let Some((var_id, val)) = it.next() {
        if !variables.contains_key(var_id) {
            return Err(InstanceError::MissingVariable(var_id));
        }
        if !val.is_finite() {
            return Err(InstanceError::NonFiniteFixedValue(var_id));
        }
    }
    Ok(())
}

fn check_constraints_variables<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = constraints.iter();
    while let Some((_, c)) = it.next() {
        check_linear_variables(c.function(), variables)?;
    }
    Ok(())
}

fn check_indicators_variables<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = indicators.iter();
    while let Some((ic_id, ic)) = it.next() {
        let ind_var = ic.indicator_variable();
        match variables.get(ind_var) {
            Some(dv) => {
                if dv.kind() != Kind::Binary {
                    return Err(InstanceError::IndicatorVariableNotBinary(ic_id, ind_var));
                }
            }
            None => return Err(InstanceError::MissingVariable(ind_var)),
        }
        check_linear_variables(ic.function(), variables)?;
    }
    Ok(())
}

fn check_one_hot_members<N: Scalar>(
    oh_id: OneHotConstraintID,
    members: &OrderedSet<VariableID>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        match variables.get(var_id) {
            Some(dv) => {
                if dv.kind() != Kind::Binary {
                    return Err(InstanceError::OneHotVariableNotBinary(oh_id, var_id));
                }
            }
            None => return Err(InstanceError::MissingVariable(var_id)),
        }
    }
    Ok(())
}

fn check_one_hots_variables<N: Scalar>(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = one_hots.iter();
    while let Some((oh_id, oh)) = it.next() {
        check_one_hot_members(oh_id, oh.variables(), variables)?;
    }
    Ok(())
}

fn check_linear_unfixed<N: Scalar>(
    expr: &Linear<N>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = expr.terms().iter();
    while let Some((var_id, _)) = it.next() {
        if fixed.contains_key(var_id) {
            return Err(var_id);
        }
    }
    Ok(())
}

fn check_constraints_unfixed<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = constraints.iter();
    while let Some((_, c)) = it.next() {
        check_linear_unfixed(c.function(), fixed)?;
    }
    Ok(())
}

fn check_indicators_unfixed<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = indicators.iter();
    while let Some((_, ic)) = it.next() {
        let ind_var = ic.indicator_variable();
        if fixed.contains_key(ind_var) {
            return Err(ind_var);
        }
        check_linear_unfixed(ic.function(), fixed)?;
    }
    Ok(())
}

fn check_set_unfixed<N: Scalar>(
    members: &OrderedSet<VariableID>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        if fixed.contains_key(var_id) {
            return Err(var_id);
        }
    }
    Ok(())
}

fn check_one_hots_unfixed<N: Scalar>(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = one_hots.iter();
    while let Some((_, oh)) = it.next() {
        check_set_unfixed(oh.variables(), fixed)?;
    }
    Ok(())
}

fn check_no_fixed_active<N: Scalar>(
    objective: &Linear<N>,
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    check_linear_unfixed(objective, fixed)?;
    check_constraints_unfixed(constraints, fixed)?;
    check_indicators_unfixed(indicators, fixed)?;
    check_one_hots_unfixed(one_hots, fixed)?;
    Ok(())
}

fn check_indicator_body_kinds<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), IndicatorConversionError> {
    let mut it = terms.iter();
    while let Some((var_id, _)) = it.next() {
        let dv = match variables.get(var_id) {
            Some(v) => v,
            None => return Err(IndicatorConversionError::MissingVariable(var_id)),
        };
        let kind = dv.kind();
        if kind == Kind::SemiContinuous || kind == Kind::SemiInteger || kind == Kind::FiniteDomain {
            return Err(IndicatorConversionError::UnsupportedVariableKind(
                var_id, kind,
            ));
        }
    }
    Ok(())
}

fn check_disjoint_constraint_ids<N>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
) -> Result<(), InstanceError> {
    let mut it = indicators.iter();
    while let Some((ic_id, _)) = it.next() {
        let raw = ic_id.raw_id();
        if constraints.contains_key(ConstraintID::new(raw)) {
            return Err(InstanceError::DuplicateConstraintID(raw));
        }
    }
    Ok(())
}

fn check_disjoint_one_hot_ids<N>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
) -> Result<(), InstanceError> {
    let mut it = one_hots.iter();
    while let Some((oh_id, _)) = it.next() {
        let raw = oh_id.raw_id();
        if constraints.contains_key(ConstraintID::new(raw))
            || indicators.contains_key(IndicatorConstraintID::new(raw))
        {
            return Err(InstanceError::DuplicateConstraintID(raw));
        }
    }
    Ok(())
}

fn max_opt_u64(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(x), Some(y)) => {
            if x >= y {
                Some(x)
            } else {
                Some(y)
            }
        }
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

fn advance_next_id(
    mut next: Option<u64>,
    count: usize,
) -> Result<Option<u64>, IndicatorConversionError> {
    let mut i: usize = 0;
    while i < count {
        match next {
            Some(raw) => {
                next = raw.checked_add(1);
            }
            None => return Err(IndicatorConversionError::ConstraintIDExhausted),
        }
        i += 1;
    }
    Ok(next)
}

fn map_linear_err(err: LinearError) -> IndicatorConversionError {
    match err {
        LinearError::MissingVariable(v) => IndicatorConversionError::MissingVariable(v),
        LinearError::NonFinite => IndicatorConversionError::ArithmeticOverflow,
    }
}

fn row_has_sub_tol_coeff<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    tol: &Tolerance<N>,
) -> bool {
    let mut it = terms.iter();
    while let Some((_, coeff)) = it.next() {
        if tol.approx_is_zero(coeff.value()) {
            return true;
        }
    }
    false
}

type CommittedPromotions<N> = (
    OrderedMap<ConstraintID, Constraint<N>>,
    OrderedMap<OneHotConstraintID, OneHotConstraint>,
    Option<u64>,
);

struct PropagationState<N> {
    one_hots: OrderedMap<OneHotConstraintID, OneHotConstraint>,
    indicators: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    constraints: OrderedMap<ConstraintID, Constraint<N>>,
    next_id: Option<u64>,
    expanded: OrderedMap<VariableID, N>,
}

type OneHotPassResult<N> = (
    OrderedMap<OneHotConstraintID, OneHotConstraint>,
    OrderedMap<VariableID, N>,
    bool,
);

type IndicatorPassResult<N> = (
    OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    OrderedMap<ConstraintID, Constraint<N>>,
    Option<u64>,
);

fn plan_has_sub_tol_source<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    promotions: &[PlannedOneHot],
    tol: &Tolerance<N>,
) -> bool {
    let mut i: usize = 0;
    while i < promotions.len() {
        let src_id = promotions[i].source_constraint_id;
        if let Some(row) = constraints.get(src_id) {
            if row_has_sub_tol_coeff(row.function().terms(), tol) {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn step_next_id(next: Option<u64>) -> Option<u64> {
    match next {
        Some(raw) => raw.checked_add(1),
        None => None,
    }
}

fn commit_one_hot_promotions<N: Scalar>(
    mut constraints: OrderedMap<ConstraintID, Constraint<N>>,
    mut one_hots: OrderedMap<OneHotConstraintID, OneHotConstraint>,
    mut next_id: Option<u64>,
    promotions: &[PlannedOneHot],
) -> CommittedPromotions<N> {
    let mut i: usize = 0;
    while i < promotions.len() {
        let planned = &promotions[i];
        constraints.remove(planned.source_constraint_id);
        one_hots.insert(
            planned.one_hot_constraint_id,
            planned.one_hot_constraint.clone(),
        );
        next_id = step_next_id(next_id);
        i += 1;
    }
    (constraints, one_hots, next_id)
}

fn is_variable_value_consistent<N: Scalar>(
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
    var_id: VariableID,
    val: &N,
    tol: &Tolerance<N>,
) -> bool {
    match variables.get(var_id) {
        Some(dv) => dv.check_value_consistency(val, tol),
        None => false,
    }
}

fn validate_incoming_fixes<N: Scalar>(
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
    existing_fixed: &OrderedMap<VariableID, N>,
    incoming: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
) -> Result<(), BatchInfeasibility<N>> {
    let mut it = incoming.iter();
    while let Some((var_id, val)) = it.next() {
        if !is_variable_value_consistent(variables, var_id, val, tol) {
            return Err(BatchInfeasibility::ValueOutsideDomain(var_id, val.clone()));
        }
        if let Some(prev) = existing_fixed.get(var_id) {
            if !tol.approx_eq(prev, val) {
                return Err(BatchInfeasibility::ConflictingFixedValue {
                    variable_id: var_id,
                    existing: prev.clone(),
                    derived: val.clone(),
                });
            }
        }
    }
    Ok(())
}

fn check_existing_expanded<N: Scalar>(
    expanded: &OrderedMap<VariableID, N>,
    var_id: VariableID,
    val: &N,
    tol: &Tolerance<N>,
) -> Result<bool, BatchInfeasibility<N>> {
    if let Some(existing) = expanded.get(var_id) {
        if !tol.approx_eq(existing, val) {
            return Err(BatchInfeasibility::ConflictingDerivedFixes {
                variable_id: var_id,
                first: existing.clone(),
                second: val.clone(),
            });
        }
        return Ok(false);
    }
    Ok(true)
}

fn merge_propagated_fixes<N: Scalar>(
    mut expanded: OrderedMap<VariableID, N>,
    additional: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
    mut changed: bool,
    guarded: bool,
) -> Result<(OrderedMap<VariableID, N>, bool), ReifyBatchError<N>> {
    let mut it = additional.iter();
    while let Some((var_id, val)) = it.next() {
        match check_existing_expanded(&expanded, var_id, val, tol) {
            Ok(is_new) => {
                if is_new {
                    expanded.insert(var_id, val.clone());
                    changed = true;
                }
            }
            Err(conflict) => {
                if guarded {
                    return Err(ReifyBatchError::Operational(
                        BatchOperationalError::Propagation(
                            crate::OneHotPropagateError::AllFixedToZero,
                        ),
                    ));
                }
                return Err(ReifyBatchError::Infeasible(conflict));
            }
        }
    }
    Ok((expanded, changed))
}

fn propagate_one_hot_pass<N: Scalar>(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    mut expanded: OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
    mut changed: bool,
    guarded: bool,
) -> Result<OneHotPassResult<N>, ReifyBatchError<N>> {
    let mut next_one_hots: OrderedMap<OneHotConstraintID, OneHotConstraint> = OrderedMap::new();
    let mut it = one_hots.iter();
    while let Some((oh_id, oh)) = it.next() {
        match oh.clone().propagate(&expanded, tol) {
            Ok((outcome, additional)) => {
                let (next_exp, next_chg) =
                    merge_propagated_fixes(expanded, &additional, tol, changed, guarded)?;
                expanded = next_exp;
                changed = next_chg;
                match outcome {
                    OneHotPropagateOutcome::Active(kept) => {
                        next_one_hots.insert(oh_id, kept);
                    }
                    OneHotPropagateOutcome::Consumed(_) => {}
                }
            }
            Err(err) => {
                if err.is_conflict() && !guarded {
                    return Err(ReifyBatchError::Infeasible(
                        BatchInfeasibility::PropagationConflict(err),
                    ));
                }
                return Err(ReifyBatchError::Operational(
                    BatchOperationalError::Propagation(err),
                ));
            }
        }
    }
    Ok((next_one_hots, expanded, changed))
}

fn propagate_indicators_pass<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    mut constraints: OrderedMap<ConstraintID, Constraint<N>>,
    mut next_id: Option<u64>,
    expanded: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
) -> Result<IndicatorPassResult<N>, ReifyBatchError<N>> {
    let mut next_indicators: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>> =
        OrderedMap::new();
    let mut it = indicators.iter();
    while let Some((ic_id, ic)) = it.next() {
        match ic.propagate(expanded, tol) {
            Ok(IndicatorPropagateOutcome::Active(kept)) => {
                next_indicators.insert(ic_id, kept);
            }
            Ok(IndicatorPropagateOutcome::Deactivated) => {}
            Ok(IndicatorPropagateOutcome::PromotedToRegular(row)) => {
                let raw = match next_id {
                    Some(v) => v,
                    None => {
                        return Err(ReifyBatchError::Operational(
                            BatchOperationalError::ConstraintIDExhausted,
                        ));
                    }
                };
                next_id = raw.checked_add(1);
                constraints.insert(ConstraintID::new(raw), row);
            }
            Err(err) => {
                return Err(ReifyBatchError::Operational(
                    BatchOperationalError::IndicatorPropagation(err),
                ));
            }
        }
    }
    Ok((next_indicators, constraints, next_id))
}

fn propagate_fixed_point<N: Scalar>(
    mut state: PropagationState<N>,
    tol: &Tolerance<N>,
    guarded: bool,
    mut fuel: usize,
) -> Result<PropagationState<N>, ReifyBatchError<N>> {
    while fuel > 0 {
        let (next_oh, next_exp, changed) =
            propagate_one_hot_pass(&state.one_hots, state.expanded, tol, false, guarded)?;
        state.one_hots = next_oh;
        state.expanded = next_exp;
        let (next_ind, next_cons, next_nid) = propagate_indicators_pass(
            &state.indicators,
            state.constraints,
            state.next_id,
            &state.expanded,
            tol,
        )?;
        state.indicators = next_ind;
        state.constraints = next_cons;
        state.next_id = next_nid;
        if !changed {
            return Ok(state);
        }
        fuel -= 1;
    }
    Err(ReifyBatchError::Operational(
        BatchOperationalError::FuelExhausted,
    ))
}

fn commit_expanded_fixed_values<N: Scalar>(
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
    mut fixed_values: OrderedMap<VariableID, N>,
    expanded: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
    guarded: bool,
) -> Result<OrderedMap<VariableID, N>, ReifyBatchError<N>> {
    let mut it = expanded.iter();
    while let Some((var_id, val)) = it.next() {
        let dv = match variables.get(var_id) {
            Some(v) => v,
            None => {
                return Err(ReifyBatchError::Operational(
                    BatchOperationalError::FixedVariableRemainsActive(var_id),
                ));
            }
        };
        if !dv.check_value_consistency(val, tol) {
            if !guarded && (dv.kind() == Kind::Binary || dv.kind() == Kind::Integer) {
                return Err(ReifyBatchError::Infeasible(
                    BatchInfeasibility::ValueOutsideDomain(var_id, val.clone()),
                ));
            }
            return Err(ReifyBatchError::Operational(
                BatchOperationalError::Propagation(crate::OneHotPropagateError::InvalidFixedValue(
                    var_id,
                    val.clone(),
                )),
            ));
        }
        match check_existing_expanded(&fixed_values, var_id, val, tol) {
            Ok(is_new) => {
                if is_new {
                    fixed_values.insert(var_id, val.clone());
                }
            }
            Err(conflict) => {
                if !guarded && (dv.kind() == Kind::Binary || dv.kind() == Kind::Integer) {
                    return Err(ReifyBatchError::Infeasible(conflict));
                }
                return Err(ReifyBatchError::Operational(
                    BatchOperationalError::Propagation(
                        crate::OneHotPropagateError::InvalidFixedValue(var_id, val.clone()),
                    ),
                ));
            }
        }
    }
    Ok(fixed_values)
}

fn partial_evaluate_constraints<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<OrderedMap<ConstraintID, Constraint<N>>, LinearError> {
    let mut updated: OrderedMap<ConstraintID, Constraint<N>> = OrderedMap::new();
    let mut it = constraints.iter();
    while let Some((row_id, c)) = it.next() {
        let next_fn = c.function().partial_evaluate(fixed)?;
        updated.insert(row_id, Constraint::new(c.equality(), next_fn));
    }
    Ok(updated)
}

fn upgrade_determined_outcomes<N: Scalar>(
    inst: &Instance<N>,
    request: &OrderedMap<ConstraintID, OrderedSet<VariableID>>,
    outcomes: &OneHotReificationReport<N>,
) -> OneHotReificationReport<N> {
    let mut final_report: OneHotReificationReport<N> = OrderedMap::new();
    let mut it = outcomes.iter();
    while let Some((row_id, outcome)) = it.next() {
        let upgraded = match outcome {
            ReifiedPromotion::LeftRegular => match request.get(row_id) {
                Some(members) => {
                    if is_one_hot_determined(inst, members) {
                        ReifiedPromotion::Determined
                    } else {
                        ReifiedPromotion::LeftRegular
                    }
                }
                None => ReifiedPromotion::LeftRegular,
            },
            other => other.clone(),
        };
        final_report.insert(row_id, upgraded);
    }
    final_report
}

impl<N: Scalar> PromotionView<N> for Instance<N> {
    #[allow(clippy::manual_map)]
    fn decision_variable(&self, var_id: VariableID) -> Option<DecisionVariable<N>> {
        match self.decision_variables.get(var_id) {
            Some(dv) => Some(dv.clone()),
            None => None,
        }
    }

    #[allow(clippy::manual_map)]
    fn fixed_value(&self, var_id: VariableID) -> Option<N> {
        match self.fixed_values.get(var_id) {
            Some(v) => Some(v.clone()),
            None => None,
        }
    }

    fn regular_row(&self, row_id: ConstraintID) -> RegularRowLookup<N> {
        match self.constraints.get(row_id) {
            Some(c) => RegularRowLookup::Linear(c.clone()),
            None => RegularRowLookup::Missing,
        }
    }

    fn next_constraint_id(&self) -> Option<u64> {
        self.next_constraint_id
    }
}

impl<N: Scalar> Instance<N> {
    /// Validate all host invariants and construct an [`Instance`] with empty
    /// `fixed_values` and `one_hot_constraints`.
    pub fn new(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    ) -> Result<Self, InstanceError> {
        Self::with_reserved_constraint_id(
            sense,
            objective,
            decision_variables,
            constraints,
            indicator_constraints,
            None,
        )
    }

    /// Validate all host invariants and construct an [`Instance`] with empty
    /// `fixed_values` and `one_hot_constraints`, reserving all numeric
    /// constraint IDs up to and including `reserved_max_id`.
    pub fn with_reserved_constraint_id(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
        reserved_max_id: Option<u64>,
    ) -> Result<Self, InstanceError> {
        Self::from_parts(
            sense,
            objective,
            decision_variables,
            OrderedMap::new(),
            constraints,
            indicator_constraints,
            OrderedMap::new(),
            reserved_max_id,
        )
    }

    /// Validate all host invariants and construct an [`Instance`] from all
    /// constituent collections, including pre-existing `fixed_values` and
    /// `one_hot_constraints`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        fixed_values: OrderedMap<VariableID, N>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
        one_hot_constraints: OrderedMap<OneHotConstraintID, OneHotConstraint>,
        reserved_max_id: Option<u64>,
    ) -> Result<Self, InstanceError> {
        check_linear_variables(&objective, &decision_variables)?;
        check_fixed_values(&fixed_values, &decision_variables)?;
        check_constraints_variables(&constraints, &decision_variables)?;
        check_indicators_variables(&indicator_constraints, &decision_variables)?;
        check_one_hots_variables(&one_hot_constraints, &decision_variables)?;
        if let Err(var_id) = check_no_fixed_active(
            &objective,
            &constraints,
            &indicator_constraints,
            &one_hot_constraints,
            &fixed_values,
        ) {
            return Err(InstanceError::FixedVariableInActiveFormulation(var_id));
        }
        check_disjoint_constraint_ids(&constraints, &indicator_constraints)?;
        check_disjoint_one_hot_ids(&constraints, &indicator_constraints, &one_hot_constraints)?;

        #[allow(clippy::manual_map)]
        let max_regular = match constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        #[allow(clippy::manual_map)]
        let max_indicator = match indicator_constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        #[allow(clippy::manual_map)]
        let max_one_hot = match one_hot_constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        let max_used = max_opt_u64(
            max_opt_u64(max_opt_u64(max_regular, max_indicator), max_one_hot),
            reserved_max_id,
        );
        let next_constraint_id = match max_used {
            None => Some(0),
            Some(m) => m.checked_add(1),
        };

        Ok(Self {
            sense,
            objective,
            decision_variables,
            fixed_values,
            constraints,
            indicator_constraints,
            one_hot_constraints,
            next_constraint_id,
        })
    }

    /// Return the optimization sense.
    pub fn sense(&self) -> Sense {
        self.sense
    }

    /// Borrow the objective function.
    pub fn objective(&self) -> &Linear<N> {
        &self.objective
    }

    /// Borrow the map of decision variables.
    pub fn decision_variables(&self) -> &OrderedMap<VariableID, DecisionVariable<N>> {
        &self.decision_variables
    }

    /// Borrow the map of fixed decision variable values.
    pub fn fixed_values(&self) -> &OrderedMap<VariableID, N> {
        &self.fixed_values
    }

    /// Borrow the map of active regular constraints.
    pub fn constraints(&self) -> &OrderedMap<ConstraintID, Constraint<N>> {
        &self.constraints
    }

    /// Borrow the map of active indicator constraints.
    pub fn indicator_constraints(
        &self,
    ) -> &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>> {
        &self.indicator_constraints
    }

    /// Borrow the map of active one-hot constraints.
    pub fn one_hot_constraints(&self) -> &OrderedMap<OneHotConstraintID, OneHotConstraint> {
        &self.one_hot_constraints
    }

    /// Return the next numeric constraint ID that will be allocated, or `None`
    /// if `u64::MAX` has already been used or reserved.
    pub fn next_constraint_id(&self) -> Option<u64> {
        self.next_constraint_id
    }

    /// Apply derived variable fixings via bounded-fuel fixed-point propagation
    /// through active one-hot and indicator constraints, followed by affine
    /// substitution into `objective` and `constraints`.
    pub fn apply_derived_fixes(
        self,
        fixes: &OrderedMap<VariableID, N>,
        tol: &Tolerance<N>,
        has_sub_tol_promoted_source: bool,
    ) -> Result<Self, ReifyBatchError<N>> {
        if let Err(inf) =
            validate_incoming_fixes(&self.decision_variables, &self.fixed_values, fixes, tol)
        {
            return Err(ReifyBatchError::Infeasible(inf));
        }

        let fuel = self.decision_variables.len().saturating_add(1);
        let propagated = propagate_fixed_point(
            PropagationState {
                one_hots: self.one_hot_constraints,
                indicators: self.indicator_constraints,
                constraints: self.constraints,
                next_id: self.next_constraint_id,
                expanded: fixes.clone(),
            },
            tol,
            has_sub_tol_promoted_source,
            fuel,
        )?;
        let one_hots = propagated.one_hots;
        let indicators = propagated.indicators;
        let constraints = propagated.constraints;
        let next_id = propagated.next_id;
        let expanded = propagated.expanded;

        let fixed_values = commit_expanded_fixed_values(
            &self.decision_variables,
            self.fixed_values,
            &expanded,
            tol,
            has_sub_tol_promoted_source,
        )?;

        let objective = match self.objective.partial_evaluate(&fixed_values) {
            Ok(f) => f,
            Err(e) => {
                return Err(ReifyBatchError::Operational(BatchOperationalError::Linear(
                    e,
                )));
            }
        };
        let constraints = match partial_evaluate_constraints(&constraints, &fixed_values) {
            Ok(c) => c,
            Err(e) => {
                return Err(ReifyBatchError::Operational(BatchOperationalError::Linear(
                    e,
                )));
            }
        };

        if let Err(var_id) = check_no_fixed_active(
            &objective,
            &constraints,
            &indicators,
            &one_hots,
            &fixed_values,
        ) {
            return Err(ReifyBatchError::Operational(
                BatchOperationalError::FixedVariableRemainsActive(var_id),
            ));
        }

        Ok(Self {
            sense: self.sense,
            objective,
            decision_variables: self.decision_variables,
            fixed_values,
            constraints,
            indicator_constraints: indicators,
            one_hot_constraints: one_hots,
            next_constraint_id: next_id,
        })
    }

    /// Reify and promote One-Hot equalities using the pre-substitution member
    /// sets in `request`.
    ///
    /// Executes [`plan_reify_and_promote_one_hot`], commits validated native
    /// promotions, runs [`Self::apply_derived_fixes`] if any derived fixings
    /// were staged, and upgrades `LeftRegular` outcomes whose claimed members
    /// are all fixed to `Determined`.
    pub fn reify_and_promote_one_hot(
        mut self,
        request: &OrderedMap<ConstraintID, OrderedSet<VariableID>>,
        tol: &Tolerance<N>,
    ) -> Result<(Self, OneHotReificationReport<N>), ReifyBatchError<N>> {
        let plan = match plan_reify_and_promote_one_hot(&self, request, tol) {
            Ok(p) => p,
            Err(inf) => return Err(ReifyBatchError::Infeasible(inf)),
        };

        let guarded = plan_has_sub_tol_source(&self.constraints, &plan.promotions, tol);

        let (next_cons, next_ohs, next_nid) = commit_one_hot_promotions(
            self.constraints,
            self.one_hot_constraints,
            self.next_constraint_id,
            &plan.promotions,
        );
        self.constraints = next_cons;
        self.one_hot_constraints = next_ohs;
        self.next_constraint_id = next_nid;

        if !plan.derived_fixes.is_empty() {
            self = self.apply_derived_fixes(&plan.derived_fixes, tol, guarded)?;
        }

        let report = upgrade_determined_outcomes(&self, request, &plan.outcomes);
        Ok((self, report))
    }

    /// Validate a single indicator constraint and plan its Big-M regular rows.
    ///
    /// Read-only (`&self`): never mutates the instance. Returns 0, 1, or 2
    /// `LessThanOrEqualToZero` constraints (upper side first if `u > 0`, then
    /// lower side for equality indicators if `l < 0`).
    pub fn plan_indicator_conversion(
        &self,
        indicator_id: IndicatorConstraintID,
    ) -> Result<Vec<Constraint<N>>, IndicatorConversionError> {
        let ic = match self.indicator_constraints.get(indicator_id) {
            Some(c) => c,
            None => return Err(IndicatorConversionError::IndicatorNotFound(indicator_id)),
        };

        // Reject split-domain / finite-domain variables: interval evaluation
        // over [l, u] omits {0} or enumerated gaps and can under-bound Big-M.
        check_indicator_body_kinds(ic.function().terms(), &self.decision_variables)?;

        let fbound = match ic.function().evaluate_bound(&self.decision_variables) {
            Ok(b) => b,
            Err(e) => return Err(map_linear_err(e)),
        };

        let zero = N::zero();

        // Upper side is always considered: require a finite upper bound, emit iff u > 0.
        let upper_val = match fbound.upper() {
            Some(u) => u,
            None => return Err(IndicatorConversionError::NonFiniteUpperBound(indicator_id)),
        };
        let upper_big_m = if zero.lt_ref(upper_val) {
            match Coefficient::try_new(upper_val.clone()) {
                Ok(c) => Some(c),
                Err(_) => return Err(IndicatorConversionError::ArithmeticOverflow),
            }
        } else {
            None
        };

        // Lower side is considered only for equality indicators: require finite lower bound, emit iff l < 0.
        let lower_big_m = match ic.equality() {
            Equality::LessThanOrEqualToZero => None,
            Equality::EqualToZero => {
                let lower_val = match fbound.lower() {
                    Some(l) => l,
                    None => {
                        return Err(IndicatorConversionError::NonFiniteLowerBound(indicator_id))
                    }
                };
                if lower_val.lt_ref(&zero) {
                    match Coefficient::try_new(lower_val.clone()) {
                        Ok(c) => Some(c),
                        Err(_) => return Err(IndicatorConversionError::ArithmeticOverflow),
                    }
                } else {
                    None
                }
            }
        };

        let ind_var = ic.indicator_variable();
        let trigger = ic.trigger_value();
        let mut generated: Vec<Constraint<N>> = Vec::with_capacity(2);

        if let Some(u) = upper_big_m {
            let row = match trigger {
                IndicatorTriggerValue::One => {
                    // f(x) + u * y - u <= 0
                    let y_term = Linear::single_term(ind_var, u.clone());
                    let with_y = match ic.function().add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    let shift = match Linear::constant(u.neg_ref().into_inner()) {
                        Ok(c) => c,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    match with_y.add_ref(&shift) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
                IndicatorTriggerValue::Zero => {
                    // f(x) - u * y <= 0
                    let y_term = Linear::single_term(ind_var, u.neg_ref());
                    match ic.function().add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
            };
            generated.push(Constraint::less_than_or_equal_to_zero(row));
        }

        if let Some(l) = lower_big_m {
            let neg_f = ic.function().neg_ref();
            let row = match trigger {
                IndicatorTriggerValue::One => {
                    // -f(x) - l * y + l <= 0
                    let y_term = Linear::single_term(ind_var, l.neg_ref());
                    let with_y = match neg_f.add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    let shift = match Linear::constant(l.into_inner()) {
                        Ok(c) => c,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    match with_y.add_ref(&shift) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
                IndicatorTriggerValue::Zero => {
                    // -f(x) + l * y <= 0
                    let y_term = Linear::single_term(ind_var, l);
                    match neg_f.add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
            };
            generated.push(Constraint::less_than_or_equal_to_zero(row));
        }

        Ok(generated)
    }

    /// Commit a pre-validated conversion plan assuming ID capacity was already verified.
    fn apply_indicator_plan(
        &mut self,
        indicator_id: IndicatorConstraintID,
        generated: Vec<Constraint<N>>,
    ) -> Result<LoweredIndicator<N>, IndicatorConversionError> {
        let mut new_ids: Vec<ConstraintID> = Vec::with_capacity(generated.len());
        let mut i: usize = 0;
        while i < generated.len() {
            let raw_id = match self.next_constraint_id {
                Some(v) => v,
                None => return Err(IndicatorConversionError::ConstraintIDExhausted),
            };
            self.next_constraint_id = raw_id.checked_add(1);
            let cid = ConstraintID::new(raw_id);
            self.constraints.insert(cid, generated[i].clone());
            new_ids.push(cid);
            i += 1;
        }
        let removed = match self.indicator_constraints.remove(indicator_id) {
            Some(ic) => ic,
            None => return Err(IndicatorConversionError::IndicatorNotFound(indicator_id)),
        };
        Ok((removed, new_ids))
    }

    /// Atomically lower a single indicator constraint to regular Big-M constraints.
    ///
    /// Returns the removed [`IndicatorConstraint`] (so an outer host can archive
    /// it in an inactive collection) and the newly allocated [`ConstraintID`]s
    /// in insertion order (upper side first if emitted, then lower side).
    ///
    /// On any error (missing ID, unsupported semi-continuous/semi-integer/finite-domain
    /// kind, non-finite required bound, arithmetic overflow, or exhausted ID space),
    /// `self` is left completely unchanged.
    pub fn convert_indicator_to_constraint(
        &mut self,
        indicator_id: IndicatorConstraintID,
    ) -> Result<LoweredIndicator<N>, IndicatorConversionError> {
        let generated = self.plan_indicator_conversion(indicator_id)?;
        let _ = advance_next_id(self.next_constraint_id, generated.len())?;
        self.apply_indicator_plan(indicator_id, generated)
    }

    fn plan_all_indicators(&self) -> Result<Vec<PlannedIndicator<N>>, IndicatorConversionError> {
        let mut plans: Vec<PlannedIndicator<N>> =
            Vec::with_capacity(self.indicator_constraints.len());
        let mut sim_next = self.next_constraint_id;
        let mut it = self.indicator_constraints.iter();
        while let Some((ic_id, _)) = it.next() {
            let generated = self.plan_indicator_conversion(ic_id)?;
            sim_next = advance_next_id(sim_next, generated.len())?;
            plans.push((ic_id, generated));
        }
        Ok(plans)
    }

    fn apply_all_indicator_plans(
        &mut self,
        plans: Vec<PlannedIndicator<N>>,
    ) -> Result<OrderedMap<IndicatorConstraintID, LoweredIndicator<N>>, IndicatorConversionError>
    {
        let mut results: OrderedMap<IndicatorConstraintID, LoweredIndicator<N>> = OrderedMap::new();
        let mut j: usize = 0;
        while j < plans.len() {
            let ic_id = plans[j].0;
            let generated = plans[j].1.clone();
            let applied = self.apply_indicator_plan(ic_id, generated)?;
            results.insert(ic_id, applied);
            j += 1;
        }
        Ok(results)
    }

    /// Atomically lower every active indicator constraint to regular Big-M constraints.
    ///
    /// Plans all active indicators and checks total [`ConstraintID`] capacity
    /// before mutating `self`. If any indicator fails validation or total ID
    /// capacity is insufficient, `self` is left completely unchanged.
    pub fn convert_all_indicators_to_constraints(
        &mut self,
    ) -> Result<OrderedMap<IndicatorConstraintID, LoweredIndicator<N>>, IndicatorConversionError>
    {
        let plans = self.plan_all_indicators()?;
        self.apply_all_indicator_plans(plans)
    }
}
