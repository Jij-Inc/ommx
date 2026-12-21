//! Shared outcomes and zero-clone read-only propagation planner for reified
//! special-constraint promotion against fixed decision-variable values.

use super::{
    evaluate::{
        canonicalize_state_value, dependent_function_evaluation_error,
        normalize_dependency_partial_evaluation_error, partial_evaluate_inactive_metadata,
        promoted_indicator_inactive_metadata, values_are_consistent,
    },
    Instance,
};
use crate::{
    indicator_constraint::IndicatorPartialEvaluateOutcome, v1, ATol, AcyclicAssignments, Bounds,
    Constraint, ConstraintContext, ConstraintID, DecisionVariable, Evaluate, Function,
    InactiveConstraintMetadata, InconsistentDependentValue, IndicatorConstraint,
    IndicatorConstraintID, InfeasibleDetected, OneHotConstraint, OneHotConstraintID, Propagate,
    PropagateOutcome, Sos1Constraint, Sos1ConstraintID, UnverifiableDependentAssertion, VariableID,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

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

#[derive(Debug)]
enum SpecialRowState<C> {
    ModifiedActive(C),
    Consumed(C),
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
    active_indicator_replacements: BTreeMap<IndicatorConstraintID, IndicatorConstraint>,
    indicator_deactivations: BTreeMap<IndicatorConstraintID, InactiveConstraintMetadata>,
    promoted_indicator_constraints: Vec<(IndicatorConstraintID, ConstraintID, Constraint)>,
    updated_dependencies: Option<AcyclicAssignments>,
}

/// Inputs describing a validated batch of promotions before propagation.
pub struct BatchPromotionEffects {
    pub first_allocated_id: Option<u64>,
    pub allocated_count: usize,
    pub tightened_bounds: Bounds,
    pub regular_deactivations: BTreeMap<ConstraintID, InactiveConstraintMetadata>,
    pub batch_one_hots: BTreeMap<OneHotConstraintID, BatchSpecialInsert<OneHotConstraint>>,
    pub batch_sos1s: BTreeMap<Sos1ConstraintID, BatchSpecialInsert<Sos1Constraint>>,
    pub batch_fresh_selectors: BTreeMap<VariableID, VariableID>,
    pub isolated_fixed_selectors: BTreeMap<VariableID, f64>,
    pub derived_member_fixings: Vec<(VariableID, f64)>,
}

fn fresh_selector_assignment(member: VariableID) -> Function {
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

#[allow(clippy::too_many_arguments)]
fn merge_derived_fixing(
    instance: &Instance,
    tightened_bounds: &Bounds,
    batch_fresh_selector_targets: &BTreeSet<VariableID>,
    new_fixed: &mut v1::State,
    dependent_assertions: &mut BTreeMap<VariableID, f64>,
    var_id: VariableID,
    raw_value: f64,
    atol: ATol,
    changed: &mut bool,
) -> crate::Result<()> {
    if !raw_value.is_finite() {
        crate::bail!(
            { ?var_id, value = raw_value },
            "propagated value for variable {var_id:?} must be finite (value={raw_value})"
        );
    }
    let dv = tightened_variable(instance, tightened_bounds, var_id)?;
    if let Err(error) = dv.check_value_consistency(var_id, raw_value, atol) {
        return Err(InfeasibleDetected::promotion_propagation(format!(
            "propagated value {raw_value} for {var_id:?} violates its domain: {error}"
        ))
        .into());
    }

    let is_dependent = instance.decision_variable_dependency.get(&var_id).is_some()
        || batch_fresh_selector_targets.contains(&var_id);
    if is_dependent {
        if let Some(&existing) = dependent_assertions.get(&var_id) {
            if !values_are_consistent(existing, raw_value, atol) {
                return Err(InfeasibleDetected::promotion_propagation(format!(
                    "conflicting propagated values for dependent variable {var_id:?}: existing={existing}, new={raw_value}"
                ))
                .into());
            }
        } else {
            dependent_assertions.insert(var_id, raw_value);
        }
        return Ok(());
    }

    if let Some(existing) = instance.decision_variables.fixed_value(var_id) {
        if !values_are_consistent(existing, raw_value, atol) {
            return Err(InfeasibleDetected::promotion_propagation(format!(
                "conflicting fixed values for {var_id:?}: existing={existing}, propagated={raw_value}"
            ))
            .into());
        }
        return Ok(());
    }

    let canonical = canonicalize_state_value(&dv, raw_value, atol);
    if let Some(&existing) = new_fixed.entries.get(&var_id.into_inner()) {
        if !values_are_consistent(existing, canonical, atol) {
            return Err(InfeasibleDetected::promotion_propagation(format!(
                "conflicting propagated values for {var_id:?}: existing={existing}, new={canonical}"
            ))
            .into());
        }
    } else {
        new_fixed.entries.insert(var_id.into_inner(), canonical);
        *changed = true;
    }
    Ok(())
}

/// Normalize existing and newly added `fresh_selectors` dependencies read-only,
/// looking up only referenced variable IDs in `instance.fixed_decision_variable_values()`.
fn prepare_normalized_dependencies(
    instance: &Instance,
    tightened_bounds: &Bounds,
    batch_fresh_selectors: &BTreeMap<VariableID, VariableID>,
    new_fixed: &v1::State,
    isolated_fixed_selectors: &BTreeMap<VariableID, f64>,
    mut assertions: BTreeMap<VariableID, f64>,
    atol: ATol,
) -> crate::Result<(AcyclicAssignments, BTreeMap<VariableID, f64>)> {
    let combined = AcyclicAssignments::new(
        instance
            .decision_variable_dependency
            .iter()
            .map(|(&id, f)| (id, f.clone()))
            .chain(
                batch_fresh_selectors
                    .iter()
                    .map(|(&member, &selector)| (selector, fresh_selector_assignment(member))),
            ),
    )?;

    let mut eval_state = new_fixed.clone();
    for (&sel, &val) in isolated_fixed_selectors {
        eval_state.entries.insert(sel.into_inner(), val);
    }

    let mut derived_dep_fixed = BTreeMap::new();
    let mut remaining = Vec::new();

    for (id, function) in combined.into_evaluation_order() {
        for req_id in function.required_ids() {
            if let std::collections::hash_map::Entry::Vacant(entry) =
                eval_state.entries.entry(req_id.into_inner())
            {
                if let Some(&val) = instance.fixed_decision_variable_values().get(&req_id) {
                    entry.insert(val);
                }
            }
        }

        let replacement = function
            .partial_evaluate_replacement(&eval_state, atol)
            .map_err(|error| normalize_dependency_partial_evaluation_error(id, error))?;
        let function = replacement.unwrap_or_else(|| function.normalize());
        let required_ids = function.required_ids();

        if required_ids.is_empty() {
            let value = function
                .evaluate(&v1::State::default(), atol)
                .map_err(|error| dependent_function_evaluation_error(id, error))?;
            if !value.is_finite() {
                crate::bail!(
                    { ?id, value },
                    "dependent variable {id:?} evaluated to non-finite value: {value}"
                );
            }
            if let Some(asserted_value) = assertions.remove(&id) {
                if !values_are_consistent(asserted_value, value, atol) {
                    return Err(InconsistentDependentValue {
                        id,
                        state_value: asserted_value,
                        dependency_value: value,
                    }
                    .into());
                }
            }
            let dv = tightened_variable(instance, tightened_bounds, id)?;
            dv.check_value_consistency(id, value, atol)?;
            let canonical = canonicalize_state_value(&dv, value, atol);
            derived_dep_fixed.insert(id, canonical);
            eval_state.entries.insert(id.into_inner(), canonical);
        } else {
            if assertions.remove(&id).is_some() {
                return Err(UnverifiableDependentAssertion { id, required_ids }.into());
            }
            remaining.push((id, function));
        }
    }

    Ok((AcyclicAssignments::new(remaining)?, derived_dep_fixed))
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
            let mut merged_new_fixed_values = isolated_fixed_selectors.clone();
            let updated_dependencies = if batch_fresh_selectors.is_empty()
                && (isolated_fixed_selectors.is_empty()
                    || instance.decision_variable_dependency.is_empty())
            {
                None
            } else if isolated_fixed_selectors.is_empty()
                || instance.decision_variable_dependency.is_empty()
            {
                Some(AcyclicAssignments::new(
                    instance
                        .decision_variable_dependency
                        .iter()
                        .map(|(&id, f)| (id, f.clone()))
                        .chain(batch_fresh_selectors.iter().map(|(&member, &selector)| {
                            (selector, fresh_selector_assignment(member))
                        })),
                )?)
            } else {
                let (deps, dep_fixed) = prepare_normalized_dependencies(
                    instance,
                    &tightened_bounds,
                    &batch_fresh_selectors,
                    &v1::State::default(),
                    &isolated_fixed_selectors,
                    BTreeMap::new(),
                    atol,
                )?;
                merged_new_fixed_values.extend(dep_fixed);
                Some(deps)
            };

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
                active_indicator_replacements: BTreeMap::new(),
                indicator_deactivations: BTreeMap::new(),
                promoted_indicator_constraints: Vec::new(),
                updated_dependencies,
            });
        }

        // Full read-only propagation path: compute fixed-point unit propagation
        // across pre-existing and newly promoted active special constraints,
        // normalize dependencies, and prepare objective/row replacements.
        let batch_fresh_selector_targets: BTreeSet<VariableID> =
            batch_fresh_selectors.values().copied().collect();
        let mut new_fixed = v1::State::default();
        let mut dependent_assertions = BTreeMap::new();
        let mut changed = false;

        for (var_id, raw_value) in derived_member_fixings {
            merge_derived_fixing(
                instance,
                &tightened_bounds,
                &batch_fresh_selector_targets,
                &mut new_fixed,
                &mut dependent_assertions,
                var_id,
                raw_value,
                atol,
                &mut changed,
            )?;
        }

        let mut existing_one_hot_states =
            BTreeMap::<OneHotConstraintID, SpecialRowState<OneHotConstraint>>::new();
        let mut batch_one_hot_states =
            BTreeMap::<OneHotConstraintID, SpecialRowState<OneHotConstraint>>::new();
        let mut existing_sos1_states =
            BTreeMap::<Sos1ConstraintID, SpecialRowState<Sos1Constraint>>::new();
        let mut batch_sos1_states =
            BTreeMap::<Sos1ConstraintID, SpecialRowState<Sos1Constraint>>::new();

        while changed {
            changed = false;

            // 1. Pre-existing active OneHot constraints
            for (&id, orig) in instance.one_hot_constraint_collection.active() {
                if matches!(
                    existing_one_hot_states.get(&id),
                    Some(SpecialRowState::Consumed(_))
                ) {
                    continue;
                }
                let current = match existing_one_hot_states.get(&id) {
                    Some(SpecialRowState::ModifiedActive(c)) => c,
                    Some(SpecialRowState::Consumed(_)) => unreachable!(),
                    None => orig,
                };
                if !current
                    .variables
                    .iter()
                    .any(|v| new_fixed.entries.contains_key(&v.into_inner()))
                {
                    continue;
                }
                crate::one_hot_constraint::validate_atol(atol)?;
                let (outcome, additional) =
                    current.clone().propagate(&new_fixed, atol).map_err(|e| {
                        crate::Error::from(InfeasibleDetected::promotion_propagation(format!(
                            "one-hot constraint {id:?} became infeasible during propagation: {e}"
                        )))
                    })?;
                for (raw_id, val) in additional.entries {
                    merge_derived_fixing(
                        instance,
                        &tightened_bounds,
                        &batch_fresh_selector_targets,
                        &mut new_fixed,
                        &mut dependent_assertions,
                        VariableID::from(raw_id),
                        val,
                        atol,
                        &mut changed,
                    )?;
                }
                match outcome {
                    PropagateOutcome::Active(reduced) => {
                        existing_one_hot_states
                            .insert(id, SpecialRowState::ModifiedActive(reduced));
                    }
                    PropagateOutcome::Consumed(consumed) => {
                        existing_one_hot_states.insert(id, SpecialRowState::Consumed(consumed));
                    }
                    PropagateOutcome::Transformed { new, .. } => match new {},
                }
            }

            // 2. Newly promoted active OneHot constraints in this batch
            let batch_oh_ids: Vec<OneHotConstraintID> = batch_one_hots.keys().copied().collect();
            for id in batch_oh_ids {
                if matches!(
                    batch_one_hot_states.get(&id),
                    Some(SpecialRowState::Consumed(_))
                ) {
                    continue;
                }
                let current = match batch_one_hot_states.get(&id) {
                    Some(SpecialRowState::ModifiedActive(c)) => c,
                    Some(SpecialRowState::Consumed(_)) => unreachable!(),
                    None => match &batch_one_hots[&id] {
                        BatchSpecialInsert::Active { constraint, .. } => constraint,
                        BatchSpecialInsert::Consumed { .. } => continue,
                    },
                };
                if !current
                    .variables
                    .iter()
                    .any(|v| new_fixed.entries.contains_key(&v.into_inner()))
                {
                    continue;
                }
                crate::one_hot_constraint::validate_atol(atol)?;
                let (outcome, additional) =
                    current.clone().propagate(&new_fixed, atol).map_err(|e| {
                        crate::Error::from(InfeasibleDetected::promotion_propagation(format!(
                            "one-hot constraint {id:?} became infeasible during propagation: {e}"
                        )))
                    })?;
                for (raw_id, val) in additional.entries {
                    merge_derived_fixing(
                        instance,
                        &tightened_bounds,
                        &batch_fresh_selector_targets,
                        &mut new_fixed,
                        &mut dependent_assertions,
                        VariableID::from(raw_id),
                        val,
                        atol,
                        &mut changed,
                    )?;
                }
                match outcome {
                    PropagateOutcome::Active(reduced) => {
                        batch_one_hot_states.insert(id, SpecialRowState::ModifiedActive(reduced));
                    }
                    PropagateOutcome::Consumed(consumed) => {
                        batch_one_hot_states.insert(id, SpecialRowState::Consumed(consumed));
                    }
                    PropagateOutcome::Transformed { new, .. } => match new {},
                }
            }

            // 3. Pre-existing active SOS1 constraints
            for (&id, orig) in instance.sos1_constraint_collection.active() {
                if matches!(
                    existing_sos1_states.get(&id),
                    Some(SpecialRowState::Consumed(_))
                ) {
                    continue;
                }
                let current = match existing_sos1_states.get(&id) {
                    Some(SpecialRowState::ModifiedActive(c)) => c,
                    Some(SpecialRowState::Consumed(_)) => unreachable!(),
                    None => orig,
                };
                if !current
                    .variables
                    .iter()
                    .any(|v| new_fixed.entries.contains_key(&v.into_inner()))
                {
                    continue;
                }
                let (outcome, additional) =
                    current.clone().propagate(&new_fixed, atol).map_err(|e| {
                        crate::Error::from(InfeasibleDetected::promotion_propagation(format!(
                            "SOS1 constraint {id:?} became infeasible during propagation: {e}"
                        )))
                    })?;
                for (raw_id, val) in additional.entries {
                    merge_derived_fixing(
                        instance,
                        &tightened_bounds,
                        &batch_fresh_selector_targets,
                        &mut new_fixed,
                        &mut dependent_assertions,
                        VariableID::from(raw_id),
                        val,
                        atol,
                        &mut changed,
                    )?;
                }
                match outcome {
                    PropagateOutcome::Active(reduced) => {
                        existing_sos1_states.insert(id, SpecialRowState::ModifiedActive(reduced));
                    }
                    PropagateOutcome::Consumed(consumed) => {
                        existing_sos1_states.insert(id, SpecialRowState::Consumed(consumed));
                    }
                    PropagateOutcome::Transformed { new, .. } => match new {},
                }
            }

            // 4. Newly promoted active SOS1 constraints in this batch
            let batch_sos1_ids: Vec<Sos1ConstraintID> = batch_sos1s.keys().copied().collect();
            for id in batch_sos1_ids {
                if matches!(
                    batch_sos1_states.get(&id),
                    Some(SpecialRowState::Consumed(_))
                ) {
                    continue;
                }
                let current = match batch_sos1_states.get(&id) {
                    Some(SpecialRowState::ModifiedActive(c)) => c,
                    Some(SpecialRowState::Consumed(_)) => unreachable!(),
                    None => match &batch_sos1s[&id] {
                        BatchSpecialInsert::Active { constraint, .. } => constraint,
                        BatchSpecialInsert::Consumed { .. } => continue,
                    },
                };
                if !current
                    .variables
                    .iter()
                    .any(|v| new_fixed.entries.contains_key(&v.into_inner()))
                {
                    continue;
                }
                let (outcome, additional) =
                    current.clone().propagate(&new_fixed, atol).map_err(|e| {
                        crate::Error::from(InfeasibleDetected::promotion_propagation(format!(
                            "SOS1 constraint {id:?} became infeasible during propagation: {e}"
                        )))
                    })?;
                for (raw_id, val) in additional.entries {
                    merge_derived_fixing(
                        instance,
                        &tightened_bounds,
                        &batch_fresh_selector_targets,
                        &mut new_fixed,
                        &mut dependent_assertions,
                        VariableID::from(raw_id),
                        val,
                        atol,
                        &mut changed,
                    )?;
                }
                match outcome {
                    PropagateOutcome::Active(reduced) => {
                        batch_sos1_states.insert(id, SpecialRowState::ModifiedActive(reduced));
                    }
                    PropagateOutcome::Consumed(consumed) => {
                        batch_sos1_states.insert(id, SpecialRowState::Consumed(consumed));
                    }
                    PropagateOutcome::Transformed { new, .. } => match new {},
                }
            }
        }

        // 5. Active Indicator constraints (single pass; Indicator never emits new variable fixings)
        let mut active_indicator_replacements = BTreeMap::new();
        let mut indicator_deactivations = BTreeMap::new();
        let mut pending_indicator_promotions = Vec::new();
        for (&id, indicator) in instance.indicator_constraint_collection.active() {
            match indicator.plan_partial_evaluate(&new_fixed, atol)? {
                IndicatorPartialEvaluateOutcome::Unchanged => {}
                IndicatorPartialEvaluateOutcome::ReplaceBody(replacement) => {
                    active_indicator_replacements.insert(id, replacement);
                }
                IndicatorPartialEvaluateOutcome::Deactivate => {
                    indicator_deactivations.insert(id, partial_evaluate_inactive_metadata());
                }
                IndicatorPartialEvaluateOutcome::PromoteToRegular(constraint) => {
                    pending_indicator_promotions.push((id, constraint));
                }
            }
        }

        // 6. Validate total ID capacity for batch promotions + indicator-to-regular promotions
        instance
            .ensure_constraint_id_capacity(allocated_count + pending_indicator_promotions.len())?;
        let mut promoted_indicator_constraints =
            Vec::with_capacity(pending_indicator_promotions.len());
        if !pending_indicator_promotions.is_empty() {
            let base_id = match first_allocated_id {
                Some(first) => first + allocated_count as u64,
                None => instance.next_constraint_number()?,
            };
            for (offset, (indicator_id, constraint)) in
                pending_indicator_promotions.into_iter().enumerate()
            {
                let new_id = ConstraintID::from(base_id + offset as u64);
                indicator_deactivations
                    .insert(indicator_id, promoted_indicator_inactive_metadata(new_id));
                promoted_indicator_constraints.push((indicator_id, new_id, constraint));
            }
        }

        // 7. Normalize dependencies read-only without copying the full fixed-values table
        let (updated_dependencies, dep_fixed_values) = prepare_normalized_dependencies(
            instance,
            &tightened_bounds,
            &batch_fresh_selectors,
            &new_fixed,
            &isolated_fixed_selectors,
            dependent_assertions,
            atol,
        )?;

        // 8. Prepare objective and surviving active regular-constraint replacements
        let new_objective = instance
            .objective
            .partial_evaluate_replacement(&new_fixed, atol)?;
        let mut active_constraint_replacements = BTreeMap::new();
        for (&id, constraint) in instance.constraint_collection.active() {
            if regular_deactivations.contains_key(&id) {
                continue;
            }
            if let Some(replacement) = constraint.partial_evaluate_replacement(&new_fixed, atol)? {
                active_constraint_replacements.insert(id, replacement);
            }
        }

        // Fold batch-row state changes into batch_one_hots / batch_sos1s
        for (id, state) in batch_one_hot_states {
            let entry = batch_one_hots
                .remove(&id)
                .expect("batch OneHot state refers to a planned batch entry");
            let context = match entry {
                BatchSpecialInsert::Active { context, .. }
                | BatchSpecialInsert::Consumed { context, .. } => context,
            };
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
            batch_one_hots.insert(id, updated);
        }
        for (id, state) in batch_sos1_states {
            let entry = batch_sos1s
                .remove(&id)
                .expect("batch SOS1 state refers to a planned batch entry");
            let context = match entry {
                BatchSpecialInsert::Active { context, .. }
                | BatchSpecialInsert::Consumed { context, .. } => context,
            };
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
            batch_sos1s.insert(id, updated);
        }

        let mut existing_one_hot_replacements = BTreeMap::new();
        let mut existing_one_hot_deactivations = BTreeMap::new();
        for (id, state) in existing_one_hot_states {
            match state {
                SpecialRowState::ModifiedActive(reduced) => {
                    existing_one_hot_replacements.insert(id, reduced);
                }
                SpecialRowState::Consumed(consumed) => {
                    if consumed != instance.one_hot_constraint_collection.active()[&id] {
                        existing_one_hot_replacements.insert(id, consumed);
                    }
                    existing_one_hot_deactivations.insert(id, partial_evaluate_inactive_metadata());
                }
            }
        }
        let mut existing_sos1_replacements = BTreeMap::new();
        let mut existing_sos1_deactivations = BTreeMap::new();
        for (id, state) in existing_sos1_states {
            match state {
                SpecialRowState::ModifiedActive(reduced) => {
                    existing_sos1_replacements.insert(id, reduced);
                }
                SpecialRowState::Consumed(consumed) => {
                    if consumed != instance.sos1_constraint_collection.active()[&id] {
                        existing_sos1_replacements.insert(id, consumed);
                    }
                    existing_sos1_deactivations.insert(id, partial_evaluate_inactive_metadata());
                }
            }
        }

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
            active_indicator_replacements,
            indicator_deactivations,
            promoted_indicator_constraints,
            updated_dependencies: Some(updated_dependencies),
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
            active_indicator_replacements,
            indicator_deactivations,
            promoted_indicator_constraints,
            updated_dependencies,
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

        if !existing_one_hot_replacements.is_empty() {
            instance
                .one_hot_constraint_collection
                .replace_active_rows(existing_one_hot_replacements)
                .expect("existing OneHot replacements target active rows");
        }
        if !existing_one_hot_deactivations.is_empty() {
            instance
                .one_hot_constraint_collection
                .move_active_rows_to_inactive_with_reasons(existing_one_hot_deactivations)
                .expect("existing OneHot deactivations target active rows");
        }
        for (id, entry) in batch_one_hots {
            match entry {
                BatchSpecialInsert::Active {
                    constraint,
                    context,
                } => {
                    instance
                        .one_hot_constraint_collection
                        .insert_active_with_context(id, constraint, context)
                        .expect("fresh OneHot IDs were validated before commit");
                }
                BatchSpecialInsert::Consumed {
                    inactive_constraint,
                    context,
                } => {
                    instance
                        .one_hot_constraint_collection
                        .insert_inactive_with_context(
                            id,
                            inactive_constraint,
                            partial_evaluate_inactive_metadata(),
                            context,
                        )
                        .expect("fresh OneHot IDs were validated before commit");
                }
            }
        }

        if !existing_sos1_replacements.is_empty() {
            instance
                .sos1_constraint_collection
                .replace_active_rows(existing_sos1_replacements)
                .expect("existing SOS1 replacements target active rows");
        }
        if !existing_sos1_deactivations.is_empty() {
            instance
                .sos1_constraint_collection
                .move_active_rows_to_inactive_with_reasons(existing_sos1_deactivations)
                .expect("existing SOS1 deactivations target active rows");
        }
        for (id, entry) in batch_sos1s {
            match entry {
                BatchSpecialInsert::Active {
                    constraint,
                    context,
                } => {
                    instance
                        .sos1_constraint_collection
                        .insert_active_with_context(id, constraint, context)
                        .expect("fresh SOS1 IDs were validated before commit");
                }
                BatchSpecialInsert::Consumed {
                    inactive_constraint,
                    context,
                } => {
                    instance
                        .sos1_constraint_collection
                        .insert_inactive_with_context(
                            id,
                            inactive_constraint,
                            partial_evaluate_inactive_metadata(),
                            context,
                        )
                        .expect("fresh SOS1 IDs were validated before commit");
                }
            }
        }

        if !active_indicator_replacements.is_empty() {
            instance
                .indicator_constraint_collection
                .replace_active_rows(active_indicator_replacements)
                .expect("indicator replacements target active rows");
        }
        if !indicator_deactivations.is_empty() {
            instance
                .indicator_constraint_collection
                .move_active_rows_to_inactive_with_reasons(indicator_deactivations)
                .expect("indicator deactivations target active rows");
        }
        for (indicator_id, new_id, constraint) in promoted_indicator_constraints {
            let mut context = instance
                .indicator_constraint_collection
                .context()
                .collect_for(indicator_id);
            context
                .provenance
                .push(crate::constraint::Provenance::IndicatorConstraint(
                    indicator_id,
                ));
            instance
                .constraint_collection
                .insert_active_with_context(new_id, constraint, context)
                .expect("promoted indicator regular constraint IDs were pre-allocated");
        }

        if let Some(dependencies) = updated_dependencies {
            instance.decision_variable_dependency = dependencies;
        }

        debug_assert!(instance
            .active_decision_variable_ids()
            .iter()
            .all(|id| instance.decision_variables.fixed_value(*id).is_none()
                && instance.decision_variable_dependency.get(id).is_none()));
    }
}
