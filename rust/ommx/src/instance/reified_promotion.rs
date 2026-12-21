//! Shared outcomes and zero-clone read-only propagation planner for reified
//! special-constraint promotion against fixed decision-variable values.

use super::{
    evaluate::{
        canonicalize_state_value, normalize_dependencies, partial_evaluate_inactive_metadata,
        values_are_consistent, PlannedIndicatorUpdates,
    },
    Instance,
};
use crate::{
    constraint_collection::ConstraintCollection, v1, ATol, AcyclicAssignments, Bounds, Constraint,
    ConstraintContext, ConstraintID, ConstraintType, DecisionVariable, Evaluate, Function,
    InactiveConstraintMetadata, InfeasibleDetected, OneHotConstraint, OneHotConstraintID,
    Propagate, PropagateOutcome, Sos1Constraint, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::{borrow::Cow, collections::BTreeMap};

/// Outcome of reifying and promoting one candidate against fixed values.
///
/// Returned per requested constraint ID by [`Instance::reify_and_promote_one_hot`]
/// and [`Instance::reify_and_promote_sos1_big_m`].
#[derive(Debug)]
pub enum ReifiedPromotionOutcome<ID> {
    /// The request was verified and promoted.
    ///
    /// When unfixed degrees of freedom remain, the allocated `ID` is active in
    /// the corresponding special-constraint collection. When fixed values
    /// already satisfy or unit-propagate the constraint to completion, `ID` is
    /// retained in the inactive collection with `"ommx.Instance.partial_evaluate"`
    /// metadata so provenance from deactivated regular rows remains intact.
    Promoted(ID),
    /// The claimed formulation rows are valid on the current instance and
    /// contradict each other under the stored fixed values and [`ATol`].
    ///
    /// The source regular rows already express that contradiction and remain
    /// active in the [`Instance`].
    Infeasible(InfeasibleDetected),
    /// The request does not match a valid formulation on the current instance,
    /// or conflicts on consumed regular rows with another valid request.
    Rejected(crate::Error),
}

impl<ID: Copy> ReifiedPromotionOutcome<ID> {
    /// Allocated target ID when the request was promoted.
    pub fn promoted_id(&self) -> Option<ID> {
        match self {
            Self::Promoted(id) => Some(*id),
            Self::Infeasible(_) | Self::Rejected(_) => None,
        }
    }
}

impl<ID> ReifiedPromotionOutcome<ID> {
    /// Detected infeasibility signal when the reified formulation is contradictory.
    pub fn infeasible(&self) -> Option<&InfeasibleDetected> {
        match self {
            Self::Infeasible(infeasible) => Some(infeasible),
            Self::Promoted(_) | Self::Rejected(_) => None,
        }
    }

    /// Validation or batch-conflict error when the request was rejected.
    pub fn rejected(&self) -> Option<&crate::Error> {
        match self {
            Self::Rejected(error) => Some(error),
            Self::Promoted(_) | Self::Infeasible(_) => None,
        }
    }

    /// Return whether the request was promoted.
    pub fn is_promoted(&self) -> bool {
        matches!(self, Self::Promoted(_))
    }

    /// Return whether the reified formulation was proven infeasible.
    pub fn is_infeasible(&self) -> bool {
        matches!(self, Self::Infeasible(_))
    }

    /// Return whether the request was rejected as invalid or conflicting.
    pub fn is_rejected(&self) -> bool {
        matches!(self, Self::Rejected(_))
    }

    /// Convert into [`crate::Result`], lifting [`Self::Infeasible`] into [`crate::Error`].
    pub fn into_result(self) -> crate::Result<ID> {
        match self {
            Self::Promoted(id) => Ok(id),
            Self::Infeasible(infeasible) => Err(infeasible.into()),
            Self::Rejected(error) => Err(error),
        }
    }
}

/// Newly promoted special constraint before batch unit propagation.
#[derive(Debug)]
pub enum BatchSpecialInsert<C> {
    Active {
        constraint: C,
        context: ConstraintContext,
    },
    Consumed {
        inactive_constraint: C,
        context: ConstraintContext,
    },
}

impl<C> BatchSpecialInsert<C> {
    fn as_active(&self) -> Option<&C> {
        match self {
            Self::Active { constraint, .. } => Some(constraint),
            Self::Consumed { .. } => None,
        }
    }

    fn into_context(self) -> ConstraintContext {
        match self {
            Self::Active { context, .. } | Self::Consumed { context, .. } => context,
        }
    }
}

#[derive(Debug)]
enum SpecialRowState<C> {
    ModifiedActive(C),
    Consumed(C),
}

#[derive(Debug)]
enum DependencyCommitPlan {
    Unchanged,
    /// Validated `selector -> member` pairs to chain via `std::mem::take`
    /// during `commit` without cloning existing dependency functions.
    AppendFreshSelectors(BTreeMap<VariableID, VariableID>),
    Replace(AcyclicAssignments),
}

/// Complete, validated storage diff for a reified promotion batch.
///
/// Computed from `&Instance` before any field of `Instance` is mutated so that
/// errors leave `&mut Instance` untouched without cloning the whole instance
/// or copying its fixed-value table.
#[derive(Debug)]
pub struct PreparedReifiedCommit {
    tightened_bounds: Bounds,
    regular_deactivations: BTreeMap<ConstraintID, InactiveConstraintMetadata>,
    batch_one_hots: BTreeMap<OneHotConstraintID, BatchSpecialInsert<OneHotConstraint>>,
    batch_sos1s: BTreeMap<Sos1ConstraintID, BatchSpecialInsert<Sos1Constraint>>,
    merged_new_fixed_values: BTreeMap<VariableID, f64>,
    new_objective: Option<Function>,
    active_constraint_replacements: BTreeMap<ConstraintID, Constraint>,
    existing_one_hot_replacements: BTreeMap<OneHotConstraintID, OneHotConstraint>,
    existing_one_hot_deactivations: BTreeMap<OneHotConstraintID, InactiveConstraintMetadata>,
    existing_sos1_replacements: BTreeMap<Sos1ConstraintID, Sos1Constraint>,
    existing_sos1_deactivations: BTreeMap<Sos1ConstraintID, InactiveConstraintMetadata>,
    indicator_updates: PlannedIndicatorUpdates,
    dependency_plan: DependencyCommitPlan,
}

/// Inputs describing a validated batch of promotions before propagation.
pub struct BatchPromotionEffects {
    pub first_allocated_id: Option<u64>,
    pub allocated_count: usize,
    pub tightened_bounds: Bounds,
    pub regular_deactivations: BTreeMap<ConstraintID, InactiveConstraintMetadata>,
    pub batch_one_hots: BTreeMap<OneHotConstraintID, BatchSpecialInsert<OneHotConstraint>>,
    pub batch_sos1s: BTreeMap<Sos1ConstraintID, BatchSpecialInsert<Sos1Constraint>>,
    /// Isolated fresh selector assignments keyed by `selector -> member`.
    pub batch_fresh_selectors: BTreeMap<VariableID, VariableID>,
    pub isolated_fixed_selectors: BTreeMap<VariableID, f64>,
    pub derived_member_fixings: Vec<(VariableID, f64)>,
}

pub(super) fn fresh_selector_assignment(member: VariableID) -> Function {
    Function::from(crate::linear!(member.into_inner()))
        .signum()
        .abs()
}

fn tightened_variable<'a>(
    instance: &'a Instance,
    tightened_bounds: &Bounds,
    id: VariableID,
) -> crate::Result<Cow<'a, DecisionVariable>> {
    let Some(dv) = instance.decision_variables.get(&id) else {
        crate::bail!(
            { ?id },
            "promotion propagation produced an unknown decision variable {id:?}"
        );
    };
    if let Some(&bound) = tightened_bounds.get(&id) {
        let mut updated = dv.clone();
        updated.clip_bound_exact(id, bound)?;
        Ok(Cow::Owned(updated))
    } else {
        Ok(Cow::Borrowed(dv))
    }
}

trait UnitPropagateConstraint:
    Clone + PartialEq + Propagate<Transformed = std::convert::Infallible>
{
    const FAMILY_LABEL: &'static str;
    fn variables(&self) -> &VariableIDSet;
    fn validate_propagation_atol(atol: ATol) -> crate::Result<()>;
}

impl UnitPropagateConstraint for OneHotConstraint {
    const FAMILY_LABEL: &'static str = "one-hot";

    fn variables(&self) -> &VariableIDSet {
        &self.variables
    }

    fn validate_propagation_atol(atol: ATol) -> crate::Result<()> {
        crate::one_hot_constraint::validate_atol(atol)
    }
}

impl UnitPropagateConstraint for Sos1Constraint {
    const FAMILY_LABEL: &'static str = "SOS1";

    fn variables(&self) -> &VariableIDSet {
        &self.variables
    }

    fn validate_propagation_atol(_atol: ATol) -> crate::Result<()> {
        Ok(())
    }
}

struct PropagationContext<'a> {
    instance: &'a Instance,
    tightened_bounds: &'a Bounds,
    batch_fresh_selectors: &'a BTreeMap<VariableID, VariableID>,
    atol: ATol,
    new_fixed: v1::State,
    dependent_assertions: BTreeMap<VariableID, f64>,
    changed: bool,
}

impl<'a> PropagationContext<'a> {
    fn new(
        instance: &'a Instance,
        tightened_bounds: &'a Bounds,
        batch_fresh_selectors: &'a BTreeMap<VariableID, VariableID>,
        atol: ATol,
    ) -> Self {
        Self {
            instance,
            tightened_bounds,
            batch_fresh_selectors,
            atol,
            new_fixed: v1::State::default(),
            dependent_assertions: BTreeMap::new(),
            changed: false,
        }
    }

    fn merge_fixing(&mut self, var_id: VariableID, raw_value: f64) -> crate::Result<()> {
        if !raw_value.is_finite() {
            crate::bail!(
                { ?var_id, value = raw_value },
                "propagated value for variable {var_id:?} must be finite (value={raw_value})"
            );
        }
        let dv = tightened_variable(self.instance, self.tightened_bounds, var_id)?;
        if let Err(error) = dv.check_value_consistency(var_id, raw_value, self.atol) {
            return Err(InfeasibleDetected::promotion_propagation(format!(
                "propagated value {raw_value} for {var_id:?} violates its domain: {error}"
            ))
            .into());
        }

        let is_dependent = self
            .instance
            .decision_variable_dependency
            .get(&var_id)
            .is_some()
            || self.batch_fresh_selectors.contains_key(&var_id);
        if is_dependent {
            if let Some(&existing) = self.dependent_assertions.get(&var_id) {
                if !values_are_consistent(existing, raw_value, self.atol) {
                    return Err(InfeasibleDetected::promotion_propagation(format!(
                        "conflicting propagated values for dependent variable {var_id:?}: existing={existing}, new={raw_value}"
                    ))
                    .into());
                }
            } else {
                self.dependent_assertions.insert(var_id, raw_value);
            }
            return Ok(());
        }

        if let Some(existing) = self.instance.decision_variables.fixed_value(var_id) {
            if !values_are_consistent(existing, raw_value, self.atol) {
                return Err(InfeasibleDetected::promotion_propagation(format!(
                    "conflicting fixed values for {var_id:?}: existing={existing}, propagated={raw_value}"
                ))
                .into());
            }
            return Ok(());
        }

        let canonical = canonicalize_state_value(&dv, raw_value, self.atol);
        if let Some(&existing) = self.new_fixed.entries.get(&var_id.into_inner()) {
            if !values_are_consistent(existing, canonical, self.atol) {
                return Err(InfeasibleDetected::promotion_propagation(format!(
                    "conflicting propagated values for {var_id:?}: existing={existing}, new={canonical}"
                ))
                .into());
            }
        } else {
            self.new_fixed
                .entries
                .insert(var_id.into_inner(), canonical);
            self.changed = true;
        }
        Ok(())
    }

    fn propagate_rows<'b, ID, C>(
        &mut self,
        rows: impl IntoIterator<Item = (ID, &'b C)>,
        states: &mut BTreeMap<ID, SpecialRowState<C>>,
    ) -> crate::Result<()>
    where
        ID: Copy + Ord + std::fmt::Debug,
        C: UnitPropagateConstraint + 'b,
    {
        for (id, orig) in rows {
            let current = match states.get(&id) {
                Some(SpecialRowState::Consumed(_)) => continue,
                Some(SpecialRowState::ModifiedActive(c)) => c,
                None => orig,
            };
            if !current
                .variables()
                .iter()
                .any(|v| self.new_fixed.entries.contains_key(&v.into_inner()))
            {
                continue;
            }
            C::validate_propagation_atol(self.atol)?;
            let (outcome, additional) = current
                .clone()
                .propagate(&self.new_fixed, self.atol)
                .map_err(|e| {
                    let family = C::FAMILY_LABEL;
                    crate::Error::from(InfeasibleDetected::promotion_propagation(format!(
                        "{family} constraint {id:?} became infeasible during propagation: {e}"
                    )))
                })?;
            for (raw_id, val) in additional.entries {
                self.merge_fixing(VariableID::from(raw_id), val)?;
            }
            match outcome {
                PropagateOutcome::Active(reduced) => {
                    states.insert(id, SpecialRowState::ModifiedActive(reduced));
                }
                PropagateOutcome::Consumed(consumed) => {
                    states.insert(id, SpecialRowState::Consumed(consumed));
                }
                PropagateOutcome::Transformed { new, .. } => match new {},
            }
        }
        Ok(())
    }
}

fn existing_dependencies_touch_newly_fixed(
    instance: &Instance,
    new_fixed: &v1::State,
    isolated_fixed_selectors: &BTreeMap<VariableID, f64>,
) -> bool {
    if instance.decision_variable_dependency.is_empty()
        || (new_fixed.entries.is_empty() && isolated_fixed_selectors.is_empty())
    {
        return false;
    }
    instance.decision_variable_dependency.iter().any(|(_, f)| {
        f.required_ids().iter().any(|req| {
            new_fixed.entries.contains_key(&req.into_inner())
                || isolated_fixed_selectors.contains_key(req)
        })
    })
}

fn plan_dependency_commit(
    instance: &Instance,
    tightened_bounds: &Bounds,
    batch_fresh_selectors: BTreeMap<VariableID, VariableID>,
    new_fixed: &v1::State,
    isolated_fixed_selectors: &BTreeMap<VariableID, f64>,
    assertions: BTreeMap<VariableID, f64>,
    atol: ATol,
) -> crate::Result<(DependencyCommitPlan, BTreeMap<VariableID, f64>)> {
    if assertions.is_empty()
        && !existing_dependencies_touch_newly_fixed(instance, new_fixed, isolated_fixed_selectors)
    {
        let plan = if batch_fresh_selectors.is_empty() {
            DependencyCommitPlan::Unchanged
        } else {
            DependencyCommitPlan::AppendFreshSelectors(batch_fresh_selectors)
        };
        return Ok((plan, BTreeMap::new()));
    }

    let combined = AcyclicAssignments::new(
        instance
            .decision_variable_dependency
            .iter()
            .map(|(&id, f)| (id, f.clone()))
            .chain(
                batch_fresh_selectors
                    .into_iter()
                    .map(|(selector, member)| (selector, fresh_selector_assignment(member))),
            ),
    )?;
    let mut eval_state = new_fixed.clone();
    for (&sel, &val) in isolated_fixed_selectors {
        eval_state.entries.insert(sel.into_inner(), val);
    }
    let normalized = normalize_dependencies(
        combined,
        eval_state,
        instance.fixed_decision_variable_values(),
        assertions,
        atol,
        |id| tightened_variable(instance, tightened_bounds, id),
    )?;
    Ok((
        DependencyCommitPlan::Replace(normalized.remaining),
        normalized.derived_fixed,
    ))
}

fn fold_batch_states<ID: Ord, C>(
    batch: &mut BTreeMap<ID, BatchSpecialInsert<C>>,
    states: BTreeMap<ID, SpecialRowState<C>>,
) {
    for (id, state) in states {
        let context = batch
            .remove(&id)
            .expect("batch special state refers to a planned batch entry")
            .into_context();
        let updated = match state {
            SpecialRowState::ModifiedActive(constraint) => BatchSpecialInsert::Active {
                constraint,
                context,
            },
            SpecialRowState::Consumed(inactive_constraint) => BatchSpecialInsert::Consumed {
                inactive_constraint,
                context,
            },
        };
        batch.insert(id, updated);
    }
}

fn split_existing_states<ID: Copy + Ord, C: PartialEq>(
    active: &BTreeMap<ID, C>,
    states: BTreeMap<ID, SpecialRowState<C>>,
) -> (BTreeMap<ID, C>, BTreeMap<ID, InactiveConstraintMetadata>) {
    let mut replacements = BTreeMap::new();
    let mut deactivations = BTreeMap::new();
    for (id, state) in states {
        match state {
            SpecialRowState::ModifiedActive(reduced) => {
                replacements.insert(id, reduced);
            }
            SpecialRowState::Consumed(consumed) => {
                if consumed != active[&id] {
                    replacements.insert(id, consumed);
                }
                deactivations.insert(id, partial_evaluate_inactive_metadata());
            }
        }
    }
    (replacements, deactivations)
}

fn commit_special_collection_updates<C>(
    collection: &mut ConstraintCollection<C>,
    replacements: BTreeMap<C::ID, C>,
    deactivations: BTreeMap<C::ID, InactiveConstraintMetadata>,
    batch_inserts: BTreeMap<C::ID, BatchSpecialInsert<C>>,
) where
    C: ConstraintType<Created = C>,
{
    if !replacements.is_empty() {
        collection
            .replace_active_rows(replacements)
            .expect("existing special-constraint replacements target active rows");
    }
    if !deactivations.is_empty() {
        collection
            .move_active_rows_to_inactive_with_reasons(deactivations)
            .expect("existing special-constraint deactivations target active rows");
    }
    for (id, entry) in batch_inserts {
        match entry {
            BatchSpecialInsert::Active {
                constraint,
                context,
            } => {
                collection
                    .insert_active_with_context(id, constraint, context)
                    .expect("fresh special-constraint IDs were validated before commit");
            }
            BatchSpecialInsert::Consumed {
                inactive_constraint,
                context,
            } => {
                collection
                    .insert_inactive_with_context(
                        id,
                        inactive_constraint,
                        partial_evaluate_inactive_metadata(),
                        context,
                    )
                    .expect("fresh special-constraint IDs were validated before commit");
            }
        }
    }
}

impl PreparedReifiedCommit {
    pub fn prepare(
        instance: &Instance,
        effects: BatchPromotionEffects,
        atol: ATol,
    ) -> crate::Result<Self> {
        let BatchPromotionEffects {
            first_allocated_id,
            allocated_count,
            tightened_bounds,
            regular_deactivations,
            mut batch_one_hots,
            mut batch_sos1s,
            batch_fresh_selectors,
            isolated_fixed_selectors,
            derived_member_fixings,
        } = effects;

        // Fast path: no active decision variables were newly fixed. No special
        // constraint cascade or regular-row substitution can trigger.
        if derived_member_fixings.is_empty() {
            let (dependency_plan, dep_fixed) = plan_dependency_commit(
                instance,
                &tightened_bounds,
                batch_fresh_selectors,
                &v1::State::default(),
                &isolated_fixed_selectors,
                BTreeMap::new(),
                atol,
            )?;
            let mut merged_new_fixed_values = isolated_fixed_selectors;
            merged_new_fixed_values.extend(dep_fixed);

            return Ok(Self {
                tightened_bounds,
                regular_deactivations,
                batch_one_hots,
                batch_sos1s,
                merged_new_fixed_values,
                new_objective: None,
                active_constraint_replacements: BTreeMap::new(),
                existing_one_hot_replacements: BTreeMap::new(),
                existing_one_hot_deactivations: BTreeMap::new(),
                existing_sos1_replacements: BTreeMap::new(),
                existing_sos1_deactivations: BTreeMap::new(),
                indicator_updates: PlannedIndicatorUpdates::default(),
                dependency_plan,
            });
        }

        // Full read-only propagation path: compute fixed-point unit propagation
        // across pre-existing and newly promoted active special constraints,
        // normalize dependencies, and prepare objective/row/indicator updates.
        let mut ctx =
            PropagationContext::new(instance, &tightened_bounds, &batch_fresh_selectors, atol);
        for (var_id, raw_value) in derived_member_fixings {
            ctx.merge_fixing(var_id, raw_value)?;
        }

        let mut existing_one_hot_states = BTreeMap::new();
        let mut batch_one_hot_states = BTreeMap::new();
        let mut existing_sos1_states = BTreeMap::new();
        let mut batch_sos1_states = BTreeMap::new();

        while ctx.changed {
            ctx.changed = false;
            ctx.propagate_rows(
                instance
                    .one_hot_constraint_collection
                    .active()
                    .iter()
                    .map(|(&id, c)| (id, c)),
                &mut existing_one_hot_states,
            )?;
            ctx.propagate_rows(
                batch_one_hots
                    .iter()
                    .filter_map(|(&id, ins)| ins.as_active().map(|c| (id, c))),
                &mut batch_one_hot_states,
            )?;
            ctx.propagate_rows(
                instance
                    .sos1_constraint_collection
                    .active()
                    .iter()
                    .map(|(&id, c)| (id, c)),
                &mut existing_sos1_states,
            )?;
            ctx.propagate_rows(
                batch_sos1s
                    .iter()
                    .filter_map(|(&id, ins)| ins.as_active().map(|c| (id, c))),
                &mut batch_sos1_states,
            )?;
        }

        let PropagationContext {
            new_fixed,
            dependent_assertions,
            ..
        } = ctx;

        let indicator_updates = instance.plan_indicator_partial_evaluate(
            &new_fixed,
            atol,
            allocated_count,
            first_allocated_id,
        )?;
        let (dependency_plan, dep_fixed_values) = plan_dependency_commit(
            instance,
            &tightened_bounds,
            batch_fresh_selectors,
            &new_fixed,
            &isolated_fixed_selectors,
            dependent_assertions,
            atol,
        )?;
        let (new_objective, active_constraint_replacements) = instance
            .plan_objective_and_regular_replacements(&new_fixed, atol, |id| {
                regular_deactivations.contains_key(&id)
            })?;

        fold_batch_states(&mut batch_one_hots, batch_one_hot_states);
        fold_batch_states(&mut batch_sos1s, batch_sos1_states);

        let (existing_one_hot_replacements, existing_one_hot_deactivations) = split_existing_states(
            instance.one_hot_constraint_collection.active(),
            existing_one_hot_states,
        );
        let (existing_sos1_replacements, existing_sos1_deactivations) = split_existing_states(
            instance.sos1_constraint_collection.active(),
            existing_sos1_states,
        );

        let mut merged_new_fixed_values = BTreeMap::new();
        for (&raw_id, &val) in &new_fixed.entries {
            merged_new_fixed_values.insert(VariableID::from(raw_id), val);
        }
        merged_new_fixed_values.extend(isolated_fixed_selectors);
        merged_new_fixed_values.extend(dep_fixed_values);

        Ok(Self {
            tightened_bounds,
            regular_deactivations,
            batch_one_hots,
            batch_sos1s,
            merged_new_fixed_values,
            new_objective,
            active_constraint_replacements,
            existing_one_hot_replacements,
            existing_one_hot_deactivations,
            existing_sos1_replacements,
            existing_sos1_deactivations,
            indicator_updates,
            dependency_plan,
        })
    }

    /// Commit every prepared storage effect in place without cloning `instance`.
    ///
    /// Every fallible check completed during [`Self::prepare`].
    pub fn commit(self, instance: &mut Instance, atol: ATol) {
        let Self {
            tightened_bounds,
            regular_deactivations,
            batch_one_hots,
            batch_sos1s,
            merged_new_fixed_values,
            new_objective,
            active_constraint_replacements,
            existing_one_hot_replacements,
            existing_one_hot_deactivations,
            existing_sos1_replacements,
            existing_sos1_deactivations,
            indicator_updates,
            dependency_plan,
        } = self;

        if !tightened_bounds.is_empty() {
            instance
                .clip_bounds_exact(&tightened_bounds)
                .expect("tightened bounds were validated before commit");
        }
        if !merged_new_fixed_values.is_empty() {
            instance
                .decision_variables
                .merge_validated_fixed_values(merged_new_fixed_values, atol);
        }
        if let Some(objective) = new_objective {
            instance.objective = objective;
        }
        if !regular_deactivations.is_empty() {
            instance
                .constraint_collection
                .move_active_rows_to_inactive_with_reasons(regular_deactivations)
                .expect("deactivated regular rows were validated active before commit");
        }
        if !active_constraint_replacements.is_empty() {
            instance
                .constraint_collection
                .replace_active_rows(active_constraint_replacements)
                .expect("regular constraint replacements target surviving active rows");
        }

        commit_special_collection_updates(
            &mut instance.one_hot_constraint_collection,
            existing_one_hot_replacements,
            existing_one_hot_deactivations,
            batch_one_hots,
        );
        commit_special_collection_updates(
            &mut instance.sos1_constraint_collection,
            existing_sos1_replacements,
            existing_sos1_deactivations,
            batch_sos1s,
        );
        instance.commit_indicator_updates(indicator_updates);

        match dependency_plan {
            DependencyCommitPlan::Unchanged => {}
            DependencyCommitPlan::AppendFreshSelectors(batch_fresh_selectors) => {
                let dependencies =
                    std::mem::take(&mut instance.decision_variable_dependency)
                        .into_iter()
                        .chain(batch_fresh_selectors.into_iter().map(|(selector, member)| {
                            (selector, fresh_selector_assignment(member))
                        }));
                instance.decision_variable_dependency = AcyclicAssignments::new(dependencies)
                    .expect("isolated fresh selectors preserve acyclic dependencies");
            }
            DependencyCommitPlan::Replace(dependencies) => {
                instance.decision_variable_dependency = dependencies;
            }
        }

        debug_assert!(instance
            .active_decision_variable_ids()
            .iter()
            .all(|id| instance.decision_variables.fixed_value(*id).is_none()
                && instance.decision_variable_dependency.get(id).is_none()));
    }
}
