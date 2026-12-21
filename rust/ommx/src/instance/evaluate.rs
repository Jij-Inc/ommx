mod collections;
#[cfg(test)]
mod partial_evaluation_tests;
mod propagation_trace;

use super::*;
use crate::Result;
use crate::{
    constraint::InactiveConstraintMetadata, constraint_collection::ActiveRowRewrite,
    indicator_constraint::IndicatorPartialEvaluateOutcome, ATol, DecisionVariableError, Evaluate,
    InconsistentDependentValue, IndicatorConstraint, IndicatorConstraintID, Kind,
    MissingStateEntries, Propagate, PropagateOutcome, PropagatedFixing, PropagationReason,
    UnknownStateEntries, UnverifiableDependentAssertion, VariableIDSet,
};
use std::collections::BTreeMap;

fn ensure_state_value_is_finite(var_id: u64, value: f64) -> Result<()> {
    if !value.is_finite() {
        return Err(DecisionVariableError::NonFiniteValue {
            id: var_id.into(),
            value,
        }
        .into());
    }
    Ok(())
}

fn ensure_internal_state_value_is_finite(var_id: u64, value: f64) -> Result<()> {
    if !value.is_finite() {
        crate::bail!(
            { var_id, value },
            "state value for variable ID={var_id} must be finite (value={value})",
        );
    }
    Ok(())
}

fn invalid_propagated_value(
    id: VariableID,
    value: f64,
    error: impl std::fmt::Display,
) -> crate::Error {
    crate::error!(
        { id = ?id, value, cause = %error },
        "special-constraint propagation produced an invalid value for decision variable {id:?}: {error}",
    )
}

fn normalize_dependency_partial_evaluation_error(
    id: VariableID,
    error: crate::Error,
) -> crate::Error {
    if !error.is::<crate::CoefficientError>() && !error.is::<crate::FunctionEvaluationError>() {
        return error;
    }

    // Direct function and polynomial APIs intentionally expose the
    // coefficient-domain signal. During Instance-owned dependency
    // normalization, the same coefficient arithmetic is an implementation
    // detail, so retaining the signal would expose a false recovery path.
    crate::error!(
        { id = ?id, cause = %error },
        "failed to normalize dependent variable {id:?}: {error:#}",
    )
}

fn dependent_function_evaluation_error(id: VariableID, error: crate::Error) -> crate::Error {
    if error.is::<crate::FunctionEvaluationError>() {
        // A direct Function evaluation exposes FunctionEvaluationError so its
        // caller can change the state or expression. At this Instance-owned
        // boundary the value is internally derived, so exposing that signal
        // would give Python the wrong ValueError recovery contract.
        return crate::error!(
            { id = ?id, cause = %error },
            "failed to evaluate dependent variable {id:?}: {error:#}",
        );
    }
    error.context(format!("failed to evaluate dependent variable {id:?}"))
}

fn ensure_instance_value_is_finite(var_id: VariableID, value: f64) -> Result<()> {
    if !value.is_finite() {
        crate::bail!(
            { var_id = ?var_id, value },
            "instance value for variable {var_id:?} must be finite (value={value})",
        );
    }
    Ok(())
}

fn values_are_consistent(left: f64, right: f64, atol: ATol) -> bool {
    left.is_finite() && right.is_finite() && atol.approx_eq(left, right)
}

/// Canonicalize a finite state value only when it represents the variable's
/// discrete kind under the caller's tolerance.
///
/// Values outside the discrete tolerance remain unchanged so evaluation can
/// return an infeasible [`Solution`](crate::Solution) instead of rejecting
/// solver output. Bound feasibility remains a separate concern. Continuous and
/// semi-continuous values are never rounded.
fn canonicalize_state_value(decision_variable: &DecisionVariable, value: f64, atol: ATol) -> f64 {
    decision_variable
        .kind()
        .canonical_discrete_value(value, atol)
        .unwrap_or(value)
}

fn fixed_values_state(fixed_values: &BTreeMap<VariableID, f64>) -> v1::State {
    v1::State::from(
        fixed_values
            .iter()
            .map(|(id, value)| (id.into_inner(), *value))
            .collect::<std::collections::HashMap<_, _>>(),
    )
}

fn evaluate_decision_variable(
    id: VariableID,
    decision_variable: &DecisionVariable,
    state: &v1::State,
) -> Result<crate::EvaluatedDecisionVariable> {
    let value = state
        .entries
        .get(&id.into_inner())
        .copied()
        .ok_or_else(|| crate::error!("Variable ID {id} not found in state"))?;
    Ok(crate::EvaluatedDecisionVariable::new(
        id,
        decision_variable.clone(),
        value,
    )?)
}

fn evaluate_decision_variable_samples(
    id: VariableID,
    decision_variable: &DecisionVariable,
    samples: &crate::Sampled<v1::State>,
) -> Result<crate::SampledDecisionVariable> {
    let variable_id = id.into_inner();
    let mut grouped_values: BTreeMap<ordered_float::OrderedFloat<f64>, Vec<crate::SampleID>> =
        BTreeMap::new();
    for (sample_id, state) in samples.iter() {
        if let Some(value) = state.entries.get(&variable_id) {
            grouped_values
                .entry(ordered_float::OrderedFloat(*value))
                .or_default()
                .push(*sample_id);
        }
    }

    let (ids, values): (Vec<Vec<crate::SampleID>>, Vec<f64>) = grouped_values
        .into_iter()
        .map(|(value, ids)| (ids, value.into_inner()))
        .unzip();
    let samples = crate::Sampled::new(ids, values)?;
    Ok(crate::SampledDecisionVariable::new(
        id,
        decision_variable.clone(),
        samples,
    )?)
}

/// The expanded state owns the values. Keep only the order and source of new
/// fixings here, and the original IDs of indicators promoted to regular rows.
struct Propagation<'a> {
    // The rollback source still owns the rows as they appeared before any
    // substitution. Only look them up when rendering a contradiction.
    source: Option<&'a Instance>,
    expanded: v1::State,
    promoted: BTreeMap<ConstraintID, IndicatorConstraintID>,
    journal: Vec<(VariableID, PropagationReason)>,
}

impl Propagation<'_> {
    fn merge(
        &mut self,
        additional: v1::State,
        reason: PropagationReason,
        atol: ATol,
    ) -> Result<()> {
        for (var_id, value) in additional.entries {
            ensure_internal_state_value_is_finite(var_id, value)?;
            if let Some(&existing) = self.expanded.entries.get(&var_id) {
                ensure_internal_state_value_is_finite(var_id, existing)?;
                if !values_are_consistent(existing, value, atol) {
                    return Err(crate::error!(
                        "Conflicting variable fixings for ID={var_id}: \
                         existing={existing}, new={value}"
                    ));
                }
            } else {
                self.expanded.entries.insert(var_id, value);
                self.journal.push((var_id.into(), reason));
            }
        }
        Ok(())
    }

    #[cold]
    fn history(&self) -> Option<Vec<PropagatedFixing>> {
        if self.journal.is_empty() {
            return None;
        }
        let mut history: Vec<_> = self
            .journal
            .iter()
            .map(|&(variable_id, reason)| PropagatedFixing {
                variable_id,
                value: self.expanded.entries[&variable_id.into_inner()],
                reason,
            })
            .collect();
        // One application can emit several simultaneous fixings in hash
        // order. Keep application order and stabilize only those ties.
        for group in history.chunk_by_mut(|a, b| a.reason == b.reason) {
            group.sort_unstable_by_key(|fixing| fixing.variable_id);
        }
        Some(history)
    }

    #[cold]
    fn domain_conflict(
        &self,
        id: VariableID,
        value: f64,
        variable: &DecisionVariable,
        atol: ATol,
    ) -> crate::Error {
        let conflict = crate::InfeasibleDetected::VariableDomain {
            id,
            value,
            variable: variable.clone(),
            atol,
        };
        infeasibility_context(conflict.into(), id, Some(self), None)
    }

    #[cold]
    fn constant_conflict(&self, id: ConstraintID, error: crate::Error) -> crate::Error {
        if let Some(source) = self.promoted.get(&id) {
            let original = self
                .source
                .and_then(|s| s.indicator_constraint_collection.active().get(source));
            return infeasibility_context(
                error,
                source,
                Some(self),
                original.map(ToString::to_string),
            );
        }
        let original = self
            .source
            .and_then(|s| s.constraint_collection.active().get(&id));
        infeasibility_context(error, id, Some(self), original.map(ToString::to_string))
    }
}

/// Instance-owned state population prepared for reuse across samples.
///
/// The Instance remains the source of truth for decision variables, fixed
/// values, and dependencies. This type caches only derived data that would
/// otherwise be recomputed for every sample.
struct PreparedStatePopulation<'a> {
    instance: &'a Instance,
    required_ids: VariableIDSet,
    irrelevant_defaults: Vec<(VariableID, f64)>,
}

// A standalone row has no instance-local ID. Attach it to the mathematical
// signal while preserving the original diagnostics for input and SDK errors.
#[cold]
fn infeasibility_context(
    error: crate::Error,
    id: impl std::fmt::Debug,
    propagation: Option<&Propagation<'_>>,
    original: Option<String>,
) -> crate::Error {
    if !error.is::<crate::InfeasibleDetected>() {
        return error;
    }
    let conflict = match original {
        Some(row) => format!("{id:?}  {row}"),
        None => format!("{id:?}"),
    };
    let Some((propagation, history)) = propagation.and_then(|p| p.history().map(|h| (p, h))) else {
        return error.context(format!("Partial evaluation failed at {conflict}"));
    };
    let heading = format!("Partial evaluation failed at {id:?}");
    let (steps, full_steps) = propagation.trace(&history);
    let full_explanation = full_steps
        .map(|full| format!("{heading}: Propagation: {full}\n  Conflict in {conflict}: {error:#}"));
    error
        .context(format!("{steps}\n  Conflict in {conflict}"))
        .context(crate::InfeasibilityDerivation::Propagation {
            history,
            full_explanation,
        })
        .context(heading)
}

fn partial_evaluate_inactive_metadata() -> InactiveConstraintMetadata {
    InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "ommx.Instance.partial_evaluate".to_string(),
        parameters: Default::default(),
    }
}

fn promoted_indicator_inactive_metadata(new_id: ConstraintID) -> InactiveConstraintMetadata {
    let mut metadata = partial_evaluate_inactive_metadata();
    metadata
        .parameters
        .insert("constraint_id".to_string(), new_id.into_inner().to_string());
    metadata
}

enum PartialEvaluatePlan {
    FixedValuesOnly {
        fixed_values: BTreeMap<VariableID, f64>,
    },
    Replacement {
        fixed_values: BTreeMap<VariableID, f64>,
        objective: Option<Function>,
        active_constraint_replacements: BTreeMap<ConstraintID, Constraint>,
        active_indicator_replacements: BTreeMap<IndicatorConstraintID, IndicatorConstraint>,
        indicator_deactivations: BTreeMap<IndicatorConstraintID, InactiveConstraintMetadata>,
        promoted_constraints: Vec<(IndicatorConstraintID, ConstraintID, Constraint)>,
    },
}

impl PartialEvaluatePlan {
    fn prepare(instance: &Instance, state: &v1::State, atol: ATol) -> Result<Option<Self>> {
        if Self::supports_fixed_values_only_fast_path(instance) {
            return Ok(Some(Self::FixedValuesOnly {
                fixed_values: Self::prepare_fixed_values(instance, state, atol)?,
            }));
        }

        if !Self::supports_replacement_shape(instance) {
            return Ok(None);
        }

        let fixed_values = Self::prepare_fixed_values(instance, state, atol)?;
        let evaluation_state = Self::evaluation_state(instance, &fixed_values);

        let objective = instance
            .objective
            .partial_evaluate_replacement(&evaluation_state, atol)?;

        // Finish all substitutions so a later arithmetic error stays visible.
        let mut conflict = None;
        let mut active_constraint_replacements = BTreeMap::new();
        for (&id, constraint) in instance.constraint_collection.active() {
            let replacement = constraint.partial_evaluate_replacement(&evaluation_state, atol)?;
            let row = replacement.as_ref().unwrap_or(constraint);
            if let Some(reason) = row.constant_conflict(atol)? {
                conflict.get_or_insert_with(|| {
                    infeasibility_context(reason.into(), id, None, Some(constraint.to_string()))
                });
            }
            if let Some(replacement) = replacement {
                active_constraint_replacements.insert(id, replacement);
            }
        }

        let mut active_indicator_replacements = BTreeMap::new();
        let mut indicator_deactivations = BTreeMap::new();
        let mut pending_promotions = Vec::new();
        for (&id, indicator) in instance.indicator_constraint_collection.active() {
            match indicator.plan_partial_evaluate(&evaluation_state, atol)? {
                IndicatorPartialEvaluateOutcome::Unchanged => {}
                IndicatorPartialEvaluateOutcome::ReplaceBody(replacement) => {
                    active_indicator_replacements.insert(id, replacement);
                }
                IndicatorPartialEvaluateOutcome::Deactivate => {
                    indicator_deactivations.insert(id, partial_evaluate_inactive_metadata());
                }
                IndicatorPartialEvaluateOutcome::PromoteToRegular(constraint) => {
                    if let Some(reason) = constraint.constant_conflict(atol)? {
                        conflict.get_or_insert_with(|| {
                            infeasibility_context(
                                reason.into(),
                                id,
                                None,
                                Some(indicator.to_string()),
                            )
                        });
                    }
                    pending_promotions.push((id, constraint));
                }
            }
        }

        instance.ensure_constraint_id_capacity(pending_promotions.len())?;
        if let Some(error) = conflict {
            return Err(error);
        }
        let mut promoted_constraints = Vec::with_capacity(pending_promotions.len());
        if !pending_promotions.is_empty() {
            let first_new_id = instance.maximum_constraint_number().map_or(0, |id| id + 1);
            for (offset, (indicator_id, constraint)) in pending_promotions.into_iter().enumerate() {
                let new_id = ConstraintID::from(first_new_id + offset as u64);
                indicator_deactivations
                    .insert(indicator_id, promoted_indicator_inactive_metadata(new_id));
                promoted_constraints.push((indicator_id, new_id, constraint));
            }
        }

        Ok(Some(Self::Replacement {
            fixed_values,
            objective,
            active_constraint_replacements,
            active_indicator_replacements,
            indicator_deactivations,
            promoted_constraints,
        }))
    }

    fn prepare_fixed_values_only(
        instance: &Instance,
        state: &v1::State,
        atol: ATol,
    ) -> Result<Option<Self>> {
        if !Self::supports_fixed_values_only_fast_path(instance) {
            return Ok(None);
        }

        Ok(Some(Self::FixedValuesOnly {
            fixed_values: Self::prepare_fixed_values(instance, state, atol)?,
        }))
    }

    fn has_no_active_special_constraints(instance: &Instance) -> bool {
        instance.active_special_constraint_kinds().is_empty()
    }

    fn supports_fixed_values_only_fast_path(instance: &Instance) -> bool {
        instance.objective.required_ids().is_empty()
            && instance.constraint_collection.active().is_empty()
            && Self::has_no_active_special_constraints(instance)
            && instance.decision_variable_dependency.is_empty()
    }

    fn supports_replacement_shape(instance: &Instance) -> bool {
        instance
            .active_special_constraint_kinds()
            .iter()
            .all(|&kind| kind == ConstraintKind::Indicator)
            && instance.decision_variable_dependency.is_empty()
    }

    fn prepare_fixed_values(
        instance: &Instance,
        state: &v1::State,
        atol: ATol,
    ) -> Result<BTreeMap<VariableID, f64>> {
        Self::validate_state(instance, state, atol)?;
        let mut state = state.clone();
        instance.canonicalize_supplied_state_values(&mut state, atol);
        Ok(state
            .entries
            .iter()
            .map(|(&id, &value)| (VariableID::from(id), value))
            .collect())
    }

    fn validate_state(instance: &Instance, state: &v1::State, atol: ATol) -> Result<()> {
        let unknown_ids: VariableIDSet = state
            .entries
            .keys()
            .map(|&id| VariableID::from(id))
            .filter(|id| instance.decision_variables.get(id).is_none())
            .collect();
        if !unknown_ids.is_empty() {
            return Err(UnknownStateEntries { ids: unknown_ids }.into());
        }

        for (&id, &value) in &state.entries {
            ensure_state_value_is_finite(id, value)?;
            let var_id = VariableID::from(id);
            let dv = instance
                .decision_variables
                .get(&var_id)
                .expect("state variable IDs were validated above");
            dv.check_value_consistency(var_id, value, atol)?;
            if let Some(previous_value) = instance.decision_variables.fixed_value(var_id) {
                if !values_are_consistent(previous_value, value, atol) {
                    return Err(DecisionVariableError::SubstitutedValueOverwrite {
                        id: var_id,
                        previous_value,
                        new_value: value,
                        atol,
                    }
                    .into());
                }
            }
        }
        Ok(())
    }

    fn evaluation_state(
        instance: &Instance,
        fixed_values: &BTreeMap<VariableID, f64>,
    ) -> v1::State {
        let existing = instance.fixed_decision_variable_values();
        let mut entries =
            std::collections::HashMap::with_capacity(existing.len() + fixed_values.len());
        entries.extend(existing.iter().map(|(id, value)| (id.into_inner(), *value)));
        for (&id, &value) in fixed_values {
            entries.entry(id.into_inner()).or_insert(value);
        }
        v1::State { entries }
    }
}

impl<'a> PreparedStatePopulation<'a> {
    fn prepare(instance: &'a Instance) -> Self {
        let required_ids = instance.active_decision_variable_ids();
        let fixed_values = instance.fixed_decision_variable_values();
        let dependency = &instance.decision_variable_dependency;

        let irrelevant_defaults = instance
            .decision_variables
            .iter()
            .filter(|(id, _)| {
                !required_ids.contains(id)
                    && !fixed_values.contains_key(id)
                    && dependency.get(id).is_none()
            })
            .map(|(id, decision_variable)| {
                let value = match decision_variable.kind() {
                    Kind::Binary | Kind::Integer | Kind::Continuous => {
                        decision_variable.bound().nearest_to_zero()
                    }
                    Kind::SemiInteger | Kind::SemiContinuous => 0.0,
                    Kind::FiniteDomain => *decision_variable
                        .finite_domain()
                        .unwrap()
                        .values()
                        .iter()
                        .min_by(|lhs, rhs| lhs.abs().total_cmp(&rhs.abs()))
                        .unwrap(),
                };
                (*id, value)
            })
            .collect();

        Self {
            instance,
            required_ids,
            irrelevant_defaults,
        }
    }

    fn populate(&self, mut state: v1::State, atol: ATol) -> Result<v1::State> {
        let state_ids: VariableIDSet = state.entries.keys().map(|id| (*id).into()).collect();

        let unknown_ids: VariableIDSet = state_ids
            .iter()
            .filter(|id| self.instance.decision_variables.get(id).is_none())
            .copied()
            .collect();
        if !unknown_ids.is_empty() {
            return Err(UnknownStateEntries { ids: unknown_ids }.into());
        }

        let missing_ids: VariableIDSet =
            self.required_ids.difference(&state_ids).copied().collect();
        if !missing_ids.is_empty() {
            return Err(MissingStateEntries { ids: missing_ids }.into());
        }

        for (&id, &value) in &state.entries {
            ensure_state_value_is_finite(id, value)?;
        }

        for (&id, &value) in self.instance.fixed_decision_variable_values() {
            ensure_instance_value_is_finite(id, value)?;
            if let Some(&state_value) = state.entries.get(&id.into_inner()) {
                if !values_are_consistent(state_value, value, atol) {
                    return Err(DecisionVariableError::SubstitutedValueOverwrite {
                        id,
                        previous_value: value,
                        new_value: state_value,
                        atol,
                    }
                    .into());
                }
            }
            state.entries.insert(id.into_inner(), value);
        }

        self.instance
            .canonicalize_supplied_state_values(&mut state, atol);

        for (id, value) in &self.irrelevant_defaults {
            state.entries.entry(id.into_inner()).or_insert(*value);
        }

        for (id, f) in self
            .instance
            .decision_variable_dependency
            .evaluation_order_iter()
        {
            let value = f
                .evaluate(&state, atol)
                .map_err(|error| dependent_function_evaluation_error(id, error))
                .inspect_err(|e| {
                    tracing::error!(?id, error = %e, "failed to evaluate dependent variable");
                })?;
            if !value.is_finite() {
                crate::bail!(
                    { id = ?id, value },
                    "dependent variable {id:?} evaluated to non-finite value: {value}",
                );
            }
            if let Some(&state_value) = state.entries.get(&id.into_inner()) {
                if !values_are_consistent(state_value, value, atol) {
                    return Err(InconsistentDependentValue {
                        id,
                        state_value,
                        dependency_value: value,
                    }
                    .into());
                }
            }
            let decision_variable = self.instance.decision_variables.get(&id).ok_or_else(|| {
                crate::error!("dependent variable {id:?} is not in decision_variables")
            })?;
            let value = canonicalize_state_value(decision_variable, value, atol);
            state.entries.insert(id.into_inner(), value);
        }

        Ok(state)
    }
}

impl Instance {
    /// Select the Instance-owned representation of already-validated supplied
    /// state entries.
    ///
    /// Existing fixed values remain authoritative, dependent values remain raw
    /// consistency assertions, and all other coordinates use their kind-owned
    /// discrete canonicalization rule. Callers must validate state IDs, numeric
    /// values, and fixed-value assertions before invoking this helper.
    fn canonicalize_supplied_state_values(&self, state: &mut v1::State, atol: ATol) {
        for (&raw_id, value) in &mut state.entries {
            let id = VariableID::from(raw_id);
            if let Some(fixed_value) = self.decision_variables.fixed_value(id) {
                *value = fixed_value;
                continue;
            }
            if self.decision_variable_dependency.get(&id).is_some() {
                continue;
            }
            let decision_variable = self
                .decision_variables
                .get(&id)
                .expect("state variable IDs were validated before canonicalization");
            *value = canonicalize_state_value(decision_variable, *value, atol);
        }
    }

    fn prepare_state_population(&self) -> PreparedStatePopulation<'_> {
        PreparedStatePopulation::prepare(self)
    }

    /// Check the state is valid for this instance, canonicalize values that are
    /// consistent with discrete decision-variable kinds, and populate fixed,
    /// irrelevant, and dependent decision variables.
    ///
    /// Uses Interpretation Context to reconstruct values from a candidate for
    /// the Active Formulation; see [`Instance`] for these roles. Filling an
    /// omitted irrelevant value supplies a default, not a reconstructed value.
    ///
    /// Post-condition: the returned state contains exactly this instance's
    /// decision-variable IDs. For supplied coordinates that are neither fixed
    /// nor dependent, Binary values at most `atol` away from zero or one and
    /// Integer or SemiInteger values at most `atol` away from an integer are
    /// represented by that exact discrete value. Derived dependent values use
    /// the same target-kind rule. Continuous and SemiContinuous values are not
    /// rounded. Other finite solver values are preserved so kind and bound
    /// violations remain available to Solution feasibility.
    /// Caller-provided fixed or dependent values are treated as consistency
    /// assertions. The returned state uses the stored Instance-owned fixed value
    /// unchanged, or the canonicalized derived dependent value. Dependencies
    /// consume canonicalized non-fixed, non-dependent inputs. A dependent
    /// assertion is compared with the value derived from those inputs before the
    /// target kind is canonicalized.
    ///
    /// Irrelevant variables are not determined by optimization or reconstruction.
    /// Supplied values follow the same canonicalization rules above. When
    /// omitted, Binary, Integer, and Continuous variables receive the value in
    /// their bound nearest to zero; SemiInteger and SemiContinuous variables
    /// receive zero; FiniteDomain variables receive the enumerated value nearest
    /// to zero. Supply an irrelevant value explicitly when its choice
    /// matters for output objectives, named functions, or inactive constraints.
    pub fn populate_state(&self, state: v1::State, atol: ATol) -> Result<v1::State> {
        self.prepare_state_population().populate(state, atol)
    }

    /// Partially evaluate this instance by consuming it.
    ///
    /// This applies the same mathematical operation as
    /// [`Evaluate::partial_evaluate`], but returns the rewritten instance instead
    /// of mutating a borrowed one. Because the original instance is consumed, an
    /// error does not need to preserve an observable rollback state.
    /// Validated supplied coordinates use the same Instance-owned
    /// canonicalization as [`Self::populate_state`] before propagation and
    /// substitution. This does not change partial evaluation's existing
    /// kind/bound validation and rejection contract.
    ///
    /// As in [`Self::partial_evaluate`], a detected contradiction of an active
    /// row or a propagated fixing outside a variable's domain returns
    /// [`crate::InfeasibleDetected`] in the error chain. SOS1 propagates exact
    /// zeros even for continuous variables. Success does not prove feasibility.
    pub fn into_partial_evaluated(mut self, state: &v1::State, atol: ATol) -> Result<Self> {
        self.partial_evaluate_in_place(state, atol)?;
        Ok(self)
    }

    fn partial_evaluate_in_place(&mut self, state: &v1::State, atol: ATol) -> Result<()> {
        if let Some(plan) = PartialEvaluatePlan::prepare_fixed_values_only(self, state, atol)? {
            self.commit_partial_evaluate_plan(plan, atol);
            return Ok(());
        }

        self.partial_evaluate_fallback_in_place(state, atol, None)
    }

    fn commit_partial_evaluate_plan(&mut self, plan: PartialEvaluatePlan, atol: ATol) {
        match plan {
            PartialEvaluatePlan::FixedValuesOnly { fixed_values } => {
                self.decision_variables
                    .merge_validated_fixed_values(fixed_values, atol);
            }
            PartialEvaluatePlan::Replacement {
                fixed_values,
                objective,
                active_constraint_replacements,
                active_indicator_replacements,
                indicator_deactivations,
                promoted_constraints,
            } => {
                self.decision_variables
                    .merge_validated_fixed_values(fixed_values, atol);
                if let Some(objective) = objective {
                    self.objective = objective;
                }
                self.constraint_collection
                    .replace_active_rows(active_constraint_replacements)
                    .expect(
                        "partial-evaluate plan prepared replacements from active constraint IDs",
                    );
                self.indicator_constraint_collection
                    .replace_active_rows(active_indicator_replacements)
                    .expect(
                        "partial-evaluate plan prepared replacements from active indicator IDs",
                    );
                self.indicator_constraint_collection
                    .move_active_rows_to_inactive_with_reasons(indicator_deactivations)
                    .expect(
                        "partial-evaluate plan prepared deactivations from active indicator IDs",
                    );
                for (indicator_id, new_id, constraint) in promoted_constraints {
                    let mut context = self
                        .indicator_constraint_collection
                        .context()
                        .collect_for(indicator_id);
                    context
                        .provenance
                        .push(crate::constraint::Provenance::IndicatorConstraint(
                            indicator_id,
                        ));
                    self.constraint_collection
                        .insert_active_with_context(new_id, constraint, context)
                        .expect("partial-evaluate plan pre-allocated fresh regular constraint IDs");
                }
            }
        }
    }

    /// Execute the consuming fallback on a discardable instance value.
    ///
    /// Some nested tables are moved out before fallible work to avoid a second
    /// clone layer. Therefore callers must discard this instance on error. The
    /// borrowed public API satisfies that contract by running this method on its
    /// rollback copy; `into_partial_evaluated` consumes its instance outright.
    fn partial_evaluate_fallback_in_place(
        &mut self,
        state: &v1::State,
        atol: ATol,
        source: Option<&Instance>,
    ) -> Result<()> {
        // The input state belongs to Instance validation. Validate it before
        // special-constraint propagation so propagation errors only describe
        // failures in the derived state or the constraints themselves.
        PartialEvaluatePlan::validate_state(self, state, atol)?;
        let mut expanded = state.clone();
        self.canonicalize_supplied_state_values(&mut expanded, atol);

        let mut propagation = Propagation {
            source,
            expanded,
            promoted: BTreeMap::new(),
            journal: Vec::new(),
        };
        // Phase 1: Propagate through special constraints (unit propagation).
        self.propagate_special_constraints(&mut propagation, atol)?;

        // Phase 2: Store fixed values in the decision-variable table. Values for
        // dependent keys are consistency assertions checked during dependency
        // normalization below; they are not direct writes to fixed values.
        let mut dependent_assertions = BTreeMap::new();
        let mut rejected: Option<(VariableID, f64)> = None;
        for (id, value) in propagation.expanded.entries.iter() {
            let var_id = VariableID::from(*id);
            let Some(dv) = self.decision_variables.get(&var_id) else {
                return Err(crate::error!(
                    "special-constraint propagation produced an unknown decision variable (ID={id})"
                ));
            };
            match dv.check_value_consistency(var_id, *value, atol) {
                Ok(()) => {}
                Err(DecisionVariableError::SubstitutedValueInconsistent { .. })
                    if !state.entries.contains_key(id) =>
                {
                    // Only propagation added these entries. Trust the variable's
                    // exact domain (including holes and semi-domain zeros).
                    // Report the lowest conflicting ID regardless of hash order.
                    if rejected.is_none_or(|(other, _)| var_id < other) {
                        rejected = Some((var_id, *value));
                    }
                    continue;
                }
                Err(error) => return Err(invalid_propagated_value(var_id, *value, error)),
            }
            if self.decision_variable_dependency.get(&var_id).is_some() {
                dependent_assertions.insert(var_id, *value);
            } else {
                let value = self
                    .decision_variables
                    .fixed_value(var_id)
                    .unwrap_or_else(|| canonicalize_state_value(dv, *value, atol));
                self.decision_variables
                    .ensure_fixed_value(var_id, value, atol)
                    .map_err(|error| invalid_propagated_value(var_id, value, error))?;
            }
        }

        if let Some((id, value)) = rejected {
            let variable = self.decision_variables.get(&id).expect("checked above");
            return Err(propagation.domain_conflict(id, value, variable, atol));
        }
        let normalized_state = self.normalize_constant_dependencies(dependent_assertions, atol)?;

        // Phase 3: Regular partial evaluation with normalized fixed values.
        // Special constraint collections are already handled by propagation — not called again.
        self.objective.partial_evaluate(&normalized_state, atol)?;
        self.constraint_collection
            .partial_evaluate(&normalized_state, atol)?;
        let mut conflict = None;
        for (&id, row) in self.constraint_collection.active() {
            if let Some(reason) = row.constant_conflict(atol)? {
                conflict.get_or_insert((id, reason));
            }
        }
        if let Some((id, reason)) = conflict {
            return Err(propagation.constant_conflict(id, reason.into()));
        }
        // Reporting expressions retain their source variables. Evaluation
        // populates fixed and dependent values before interpreting them.

        // After propagation and substitution, no active expression or
        // structural constraint may still reference a fixed variable.
        for id in self.active_decision_variable_ids() {
            if self.decision_variables.fixed_value(id).is_some() {
                crate::bail!(
                    "Cannot partially evaluate fixed member {id:?} without changing constraint feasibility. Evaluate the complete state, or lower special constraints before partial evaluation."
                );
            }
        }

        Ok(())
    }

    fn normalize_constant_dependencies(
        &mut self,
        mut assertions: BTreeMap<VariableID, f64>,
        atol: ATol,
    ) -> Result<v1::State> {
        let mut evaluation_state = fixed_values_state(self.fixed_decision_variable_values());
        let mut remaining_assignments = Vec::new();

        let dependency = std::mem::take(&mut self.decision_variable_dependency);
        for (id, function) in dependency.into_evaluation_order() {
            let replacement = function
                .partial_evaluate_replacement(&evaluation_state, atol)
                .map_err(|error| normalize_dependency_partial_evaluation_error(id, error))?;
            let function = replacement.unwrap_or_else(|| function.normalize());
            let required_ids = function.required_ids();

            if required_ids.is_empty() {
                let value = function
                    .evaluate(&v1::State::default(), atol)
                    .map_err(|error| dependent_function_evaluation_error(id, error))?;
                if !value.is_finite() {
                    crate::bail!(
                        { id = ?id, value },
                        "dependent variable {id:?} evaluated to non-finite value: {value}",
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
                let dv = self.decision_variables.get(&id).ok_or_else(|| {
                    crate::error!(
                        "Variable ID {id:?} in decision_variable_dependency is not in decision_variables"
                    )
                })?;
                dv.check_value_consistency(id, value, atol)?;
                let value = canonicalize_state_value(dv, value, atol);
                self.decision_variables
                    .ensure_fixed_value(id, value, atol)?;
                evaluation_state.entries.insert(id.into_inner(), value);
            } else {
                if assertions.remove(&id).is_some() {
                    return Err(UnverifiableDependentAssertion { id, required_ids }.into());
                }
                remaining_assignments.push((id, function));
            }
        }

        self.decision_variable_dependency = AcyclicAssignments::new(remaining_assignments)?;
        Ok(evaluation_state)
    }
}

impl Evaluate for Instance {
    type Output = crate::Solution;
    type SampledOutput = crate::SampleSet;

    /// # Postconditions
    ///
    /// Evaluation reports the preserved output sense and objective.
    ///
    /// ```
    /// use ommx::{
    ///     linear, v1::State, ATol, DecisionVariable, Evaluate, Function, Instance,
    ///     Sense, VariableID,
    /// };
    /// use std::collections::{BTreeMap, HashMap};
    ///
    /// let mut instance = Instance::builder()
    ///     .sense(Sense::Maximize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(
    ///         VariableID::from(1),
    ///         DecisionVariable::binary(),
    ///     )]))
    ///     .active_constraints(BTreeMap::new())
    ///     .build()
    ///     .unwrap();
    /// assert!(instance.convert_active_objective(Sense::Minimize));
    /// let state = State::from(HashMap::from([(1, 1.0)]));
    ///
    /// let solution = instance.evaluate(&state, ATol::default()).unwrap();
    /// assert_eq!(*solution.sense(), Some(Sense::Maximize));
    /// assert_eq!(*solution.objective(), 1.0);
    /// ```
    #[tracing::instrument(skip_all)]
    fn evaluate(&self, state: &v1::State, atol: ATol) -> Result<Self::Output> {
        let state = self.populate_state(state.clone(), atol)?;

        let (sense, output_objective) = self.objective_for_output();
        let objective = output_objective.evaluate(&state, atol)?;
        let builder = collections::evaluate(self, &state, atol)?;

        let mut decision_variables = BTreeMap::default();
        for (id, dv) in self.decision_variables.iter() {
            let evaluated_dv = evaluate_decision_variable(*id, dv, &state)?;
            decision_variables.insert(*id, evaluated_dv);
        }

        let evaluated_named_functions = self.named_functions.evaluate(&state, atol)?;

        // SAFETY: Instance invariants guarantee Solution invariants
        let solution = unsafe {
            builder
                .objective(objective)
                .evaluated_named_function_table(evaluated_named_functions)
                .decision_variables(decision_variables)
                .variable_labels(self.variable_labels().clone())
                .sense(sense)
                .feasibility_atol(atol)
                .build_unchecked()?
        };

        Ok(solution)
    }

    /// # Postconditions
    ///
    /// Sample evaluation reports the preserved output semantics for every sample.
    ///
    /// ```
    /// use ommx::{
    ///     linear, v1::State, ATol, DecisionVariable, Evaluate, Function, Instance,
    ///     Sampled, Sense, VariableID,
    /// };
    /// use std::collections::{BTreeMap, HashMap};
    ///
    /// let mut instance = Instance::builder()
    ///     .sense(Sense::Maximize)
    ///     .objective(Function::from(linear!(1)))
    ///     .decision_variables(BTreeMap::from([(
    ///         VariableID::from(1),
    ///         DecisionVariable::binary(),
    ///     )]))
    ///     .active_constraints(BTreeMap::new())
    ///     .build()
    ///     .unwrap();
    /// assert!(instance.convert_active_objective(Sense::Minimize));
    /// let samples = Sampled::from(State::from(HashMap::from([(1, 1.0)])));
    ///
    /// let sample_set = instance.evaluate_samples(&samples, ATol::default()).unwrap();
    /// assert_eq!(*sample_set.sense(), Sense::Maximize);
    /// let sample_id = sample_set.sample_ids().into_iter().next().unwrap();
    /// assert_eq!(sample_set.objectives().get(sample_id), Some(&1.0));
    /// ```
    #[tracing::instrument(skip_all)]
    fn evaluate_samples(
        &self,
        samples: &crate::Sampled<v1::State>,
        atol: ATol,
    ) -> Result<Self::SampledOutput> {
        // Populate the decision variables in the samples
        let samples = {
            let population = self.prepare_state_population();
            let mut samples = samples.clone();
            for state in samples.iter_mut() {
                let taken = std::mem::take(state);
                *state = population.populate(taken, atol)?;
            }
            samples
        };

        let builder = collections::evaluate_samples(self, &samples, atol)?;

        // Objective
        let (sense, output_objective) = self.objective_for_output();
        let objectives = output_objective.evaluate_samples(&samples, atol)?;

        // Reconstruct decision variable values
        let mut decision_variables = std::collections::BTreeMap::new();
        for (id, dv) in self.decision_variables.iter() {
            let sampled_dv = evaluate_decision_variable_samples(*id, dv, &samples)?;
            decision_variables.insert(*id, sampled_dv);
        }

        let named_functions = self.named_functions.evaluate_samples(&samples, atol)?;

        Ok(builder
            .decision_variables(decision_variables)
            .variable_labels(self.variable_labels().clone())
            .objectives(objectives)
            .named_function_table(named_functions)
            .sense(sense)
            .feasibility_atol(atol)
            .build()?)
    }

    /// # Errors
    ///
    /// Returns [`crate::InfeasibleDetected`] when supplied or propagated fixings
    /// leave an active SOS1 row with two magnitudes above `atol`, an active
    /// OneHot row with multiple ones or all zeros, or an active regular row with
    /// constant violation above `atol`. This includes expressions with no free
    /// variables evaluated at the supplied tolerance. A propagated fixing outside
    /// a variable's domain returns [`crate::InfeasibleDetected::VariableDomain`].
    /// The error context identifies the row or variable.
    /// Invalid inputs and arithmetic failures are separate errors. Any error
    /// leaves the instance unchanged. Success does not imply feasibility.
    /// Inspect the history in [`crate::InfeasibilityDerivation::Propagation`] to trace
    /// additional fixings from the input state to the contradiction.
    ///
    /// Once one SOS1 member is classified as nonzero, propagation fixes every
    /// remaining unfixed member to exactly zero, including continuous variables.
    /// The signal applies to the problem with those fixings. Direct evaluation
    /// of the original instance can accept a different candidate with small
    /// nonzero values within `atol`.
    ///
    /// # Postconditions
    ///
    /// Partial evaluation canonicalizes validated supplied coordinates before
    /// propagation and substitution, rewrites active data, and preserves the
    /// output objective. Named functions and existing inactive constraints retain
    /// their expressions; evaluation populates fixed and dependent values first.
    /// Existing fixed values remain authoritative, while
    /// dependent assertions are checked before their derived targets are
    /// canonicalized. Values outside partial evaluation's existing kind/bound
    /// acceptance contract remain rejected.
    ///
    /// When an SOS1 constraint stays active, fixed members with absolute
    /// value at most `atol` are removed. This preserves SOS1 feasibility at
    /// that tolerance, but the violation can decrease. Evaluate the original
    /// instance for the original violation or to check a tighter tolerance.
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
    /// let output = instance.output_objective().cloned();
    ///
    /// let atol = ATol::new(0.125).unwrap();
    /// instance
    ///     .partial_evaluate(&State::from(HashMap::from([(1, 1.0625)])), atol)
    ///     .unwrap();
    /// assert_eq!(instance.output_objective(), output.as_ref());
    /// assert!(instance.required_ids().is_empty());
    /// assert_eq!(instance.fixed_decision_variable_value(variable), Some(1.0));
    /// let solution = instance.evaluate(&State::default(), atol).unwrap();
    /// assert_eq!(*solution.objective(), 1.0);
    /// ```
    #[tracing::instrument(skip_all)]
    fn partial_evaluate(&mut self, state: &v1::State, atol: ATol) -> Result<()> {
        if let Some(plan) = PartialEvaluatePlan::prepare(self, state, atol)? {
            self.commit_partial_evaluate_plan(plan, atol);
            return Ok(());
        }

        // Operate on a clone so that any failure leaves `self` unchanged (atomic).
        // Propagation consumes constraints via `self` in `Propagate`, so even a
        // partial failure would otherwise leave the Instance in an inconsistent state.
        let mut working = self.clone();
        working.partial_evaluate_fallback_in_place(state, atol, Some(self))?;
        // All operations succeeded; commit changes atomically.
        *self = working;
        Ok(())
    }

    /// Input IDs required before [`Instance::populate_state`] fills in the
    /// remaining values for evaluation.
    fn required_ids(&self) -> VariableIDSet {
        self.active_decision_variable_ids()
    }
}

impl Instance {
    /// Run unit propagation over special constraint types (OneHot, SOS1, Indicator).
    ///
    /// This is a fixed-point iteration: each constraint is propagated with the current
    /// state, and any additional variable fixings are merged back into the state.
    /// The loop continues until no new fixings are discovered.
    ///
    /// Consumed constraints are moved to the inactive set.
    /// Promoted indicator constraints are inserted into the regular constraint collection.
    /// This runs only on a root-level rollback copy or on a consumed `Instance`,
    /// so the collection-owned by-value rewrites may consume their working
    /// collection when propagation returns an error.
    fn propagate_special_constraints(
        &mut self,
        propagation: &mut Propagation<'_>,
        atol: ATol,
    ) -> Result<()> {
        let inactive_metadata = partial_evaluate_inactive_metadata();

        loop {
            let before = propagation.expanded.entries.len();

            // --- OneHot constraints ---
            let one_hots = std::mem::take(&mut self.one_hot_constraint_collection);
            self.one_hot_constraint_collection =
                one_hots.rewrite_active_rows_by_value(|id, one_hot| {
                    let (outcome, additional) = one_hot
                        .propagate(&propagation.expanded, atol)
                        .map_err(|e| infeasibility_context(e, id, Some(propagation), None))?;
                    propagation.merge(additional, PropagationReason::OneHot(id), atol)?;
                    Ok(match outcome {
                        PropagateOutcome::Active(one_hot) => ActiveRowRewrite::Active(one_hot),
                        PropagateOutcome::Consumed(one_hot) => {
                            ActiveRowRewrite::Inactive(one_hot, inactive_metadata.clone())
                        }
                        PropagateOutcome::Transformed { new, .. } => match new {},
                    })
                })?;

            // --- SOS1 constraints ---
            let sos1s = std::mem::take(&mut self.sos1_constraint_collection);
            self.sos1_constraint_collection = sos1s.rewrite_active_rows_by_value(|id, sos1| {
                let (outcome, additional) = sos1
                    .propagate(&propagation.expanded, atol)
                    .map_err(|e| infeasibility_context(e, id, Some(propagation), None))?;
                // Once classified, a propagated zero is a fixing for every
                // subsequent substitution, including in continuous expressions.
                propagation.merge(additional, PropagationReason::Sos1(id), atol)?;
                Ok(match outcome {
                    PropagateOutcome::Active(sos1) => ActiveRowRewrite::Active(sos1),
                    PropagateOutcome::Consumed(sos1) => {
                        ActiveRowRewrite::Inactive(sos1, inactive_metadata.clone())
                    }
                    PropagateOutcome::Transformed { new, .. } => match new {},
                })
            })?;

            // --- Indicator constraints ---
            let mut promoted_constraints = Vec::new();
            let max_id_before = self.maximum_constraint_number();
            let indicators = std::mem::take(&mut self.indicator_constraint_collection);
            self.indicator_constraint_collection =
                indicators.rewrite_active_rows_by_value(|id, indicator| {
                    let (outcome, additional) = indicator.propagate(&propagation.expanded, atol)
                        .map_err(|e| infeasibility_context(e, id, Some(propagation), None))?;
                    propagation.merge(additional, PropagationReason::Indicator(id), atol)?;
                    Ok(match outcome {
                        PropagateOutcome::Active(indicator) => ActiveRowRewrite::Active(indicator),
                        PropagateOutcome::Consumed(indicator) => {
                            ActiveRowRewrite::Inactive(indicator, inactive_metadata.clone())
                        }
                        PropagateOutcome::Transformed {
                            original,
                            new: constraint,
                        } => {
                            let next_offset = promoted_constraints.len() as u64 + 1;
                            let new_id = ConstraintID::from(match max_id_before {
                                Some(maximum_id) => {
                                    maximum_id.checked_add(next_offset).ok_or_else(|| {
                                        crate::error!(
                                            { maximum_id, count = next_offset },
                                            "Cannot allocate {next_offset} consecutive constraint IDs after maximum ID {maximum_id}"
                                        )
                                    })?
                                }
                                None => next_offset - 1,
                            });
                            promoted_constraints.push((id, new_id, constraint));
                            ActiveRowRewrite::Inactive(
                                original,
                                promoted_indicator_inactive_metadata(new_id),
                            )
                        }
                    })
                })?;
            for (indicator_id, new_id, constraint) in promoted_constraints {
                propagation.promoted.insert(new_id, indicator_id);
                // Indicator triggered → promote inner constraint to regular constraint.
                // Carry over the indicator's context into the regular collection's
                // store and record the promotion in provenance. The original
                // context remains owned by the inactive indicator row.
                let mut context = self
                    .indicator_constraint_collection
                    .context()
                    .collect_for(indicator_id);
                context
                    .provenance
                    .push(crate::constraint::Provenance::IndicatorConstraint(
                        indicator_id,
                    ));
                self.constraint_collection
                    .insert_active_with_context(new_id, constraint, context)?;
            }
            if propagation.expanded.entries.len() == before {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::arbitrary_split_state;
    use crate::{coeff, linear, Bound};
    use ::approx::AbsDiffEq;
    use proptest::prelude::*;
    use std::collections::HashMap;

    fn polynomial_regular_parameters() -> crate::InstanceParameters {
        let function =
            crate::FunctionParameters::polynomial_only(crate::PolynomialParameters::default());
        crate::InstanceParameters {
            objective: function,
            constraint: function,
            named_function: function,
            ..crate::InstanceParameters::regular_only()
        }
    }

    proptest! {
        #[test]
        fn test_evaluate_instance(
            (instance, state) in Instance::arbitrary()
                .prop_flat_map(|instance| {
                    let state = instance.arbitrary_state();
                    (Just(instance), state)
                })
        ) {
            match instance.evaluate(&state, ATol::default()) {
                Ok(solution) => {
                    // A successfully evaluated solution must contain the fully populated state.
                    let ids: VariableIDSet = solution
                        .state()
                        .entries
                        .keys()
                        .map(|id| VariableID::from(*id))
                        .collect();
                    let all: VariableIDSet =
                        instance.decision_variables().keys().copied().collect();
                    prop_assert_eq!(ids, all);
                }
                Err(error) => {
                    prop_assert!(
                        error.is::<crate::FunctionEvaluationError>(),
                        "arbitrary valid state produced a non-function evaluation error: {error:#}",
                    );
                }
            }
        }

        #[test]
        fn partial_evaluate(
            (instance, state, (u, v)) in Instance::arbitrary_with(polynomial_regular_parameters())
                .prop_flat_map(|instance| {
                    let state = instance.arbitrary_state();
                    (Just(instance), state).prop_flat_map(|(instance, state)| {
                        let split = arbitrary_split_state(&state);
                        (Just(instance), Just(state), split)
                    })
                })
        ) {
            let s1 = instance.evaluate(&state, ATol::default()).unwrap();
            let mut borrowed = instance.clone();
            let borrowed_result = borrowed.partial_evaluate(&u, ATol::default());
            let consumed_result = instance.clone().into_partial_evaluated(&u, ATol::default());
            if let Err(error) = borrowed_result {
                for err in [error, consumed_result.unwrap_err()] {
                    let signal = err.downcast_ref::<crate::InfeasibleDetected>();
                    let Some(crate::InfeasibleDetected::ConstantConstraint { equality, value, atol, .. }) = signal else {
                        return Err(TestCaseError::fail(format!("unexpected error: {err:#}")));
                    };
                    prop_assert!(!err.is::<crate::InfeasibilityDerivation>());
                    prop_assert!(!equality.is_satisfied(*value, *atol));
                }
                prop_assert_eq!(borrowed, instance);
                prop_assert!(!s1.feasible_constraints_relaxed());
                return Ok(());
            }
            let consumed = consumed_result.unwrap();
            prop_assert_eq!(&borrowed, &consumed);

            let s2 = consumed.evaluate(&v, ATol::default()).unwrap();
            prop_assert!(s1.state().abs_diff_eq(&s2.state(), ATol::default()));
        }
    }

    fn state_validation_instance() -> Instance {
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from((linear!(1) + linear!(2)).unwrap()))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::continuous()),
                (VariableID::from(2), crate::DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap()
    }

    fn state_canonicalization_instance() -> Instance {
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::binary()),
                (VariableID::from(2), crate::DecisionVariable::integer()),
                (VariableID::from(3), crate::DecisionVariable::semi_integer()),
                (VariableID::from(4), crate::DecisionVariable::continuous()),
                (
                    VariableID::from(5),
                    crate::DecisionVariable::semi_continuous(),
                ),
            ]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap()
    }

    #[test]
    fn populate_state_canonicalizes_discrete_values_within_atol() {
        let instance = state_canonicalization_instance();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([
            (1, 1.0625),
            (2, -2.0625),
            (3, -1.9375),
            (4, 2.125),
            (5, -2.125),
        ]));

        let populated = instance.populate_state(state.clone(), atol).unwrap();
        assert_eq!(
            populated.entries,
            HashMap::from([(1, 1.0), (2, -2.0), (3, -2.0), (4, 2.125), (5, -2.125),])
        );

        let solution = instance.evaluate(&state, atol).unwrap();
        assert_eq!(solution.state(), populated);
        assert_eq!(*solution.objective(), 1.0);
        assert!(solution.feasible_decision_variables());
    }

    #[test]
    fn partial_evaluate_matches_direct_canonical_evaluation() {
        let mut instance = state_canonicalization_instance();
        // Keep this fixture on the fallback path: canonicalization must happen
        // before a special constraint consumes the supplied discrete value.
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                crate::OneHotConstraintID::from(1),
                crate::OneHotConstraint::new(std::collections::BTreeSet::from([VariableID::from(
                    1,
                )]))
                .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([
            (1, 1.0625),
            (2, -2.0625),
            (3, -1.9375),
            (4, 2.125),
            (5, -2.125),
        ]));

        assert!(PartialEvaluatePlan::prepare(&instance, &state, atol)
            .unwrap()
            .is_none());
        let direct = instance.evaluate(&state, atol).unwrap();

        let mut rewritten = instance.clone();
        rewritten.partial_evaluate(&state, atol).unwrap();
        let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();

        assert_eq!(rewritten_solution.state(), direct.state());
        assert_eq!(rewritten_solution.objective(), direct.objective());
        assert_eq!(
            rewritten.fixed_decision_variable_values(),
            &BTreeMap::from([
                (VariableID::from(1), 1.0),
                (VariableID::from(2), -2.0),
                (VariableID::from(3), -2.0),
                (VariableID::from(4), 2.125),
                (VariableID::from(5), -2.125),
            ])
        );
    }

    #[test]
    fn partial_evaluate_rejects_values_outside_atol_and_is_atomic() {
        let mut instance = state_canonicalization_instance();
        let before = instance.clone();
        let atol = ATol::new(0.125).unwrap();
        let outside = f64::from_bits(1.125_f64.to_bits() + 1);
        let state = v1::State::from(HashMap::from([(1, outside)]));

        let error = instance.partial_evaluate(&state, atol).unwrap_err();

        assert!(matches!(
            error.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::SubstitutedValueInconsistent {
                id,
                substituted_value,
                ..
            }) if *id == VariableID::from(1) && *substituted_value == outside
        ));
        assert_eq!(instance, before);
    }

    #[test]
    fn populate_state_canonicalizes_discrete_values_at_the_atol_boundary() {
        let instance = state_canonicalization_instance();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 1.125), (2, -2.125), (3, -1.875)]));

        let populated = instance.populate_state(state.clone(), atol).unwrap();
        assert_eq!(populated.entries.get(&1), Some(&1.0));
        assert_eq!(populated.entries.get(&2), Some(&-2.0));
        assert_eq!(populated.entries.get(&3), Some(&-2.0));

        let solution = instance.evaluate(&state, atol).unwrap();
        assert_eq!(solution.state(), populated);
        assert!(solution.feasible_decision_variables());
    }

    #[test]
    fn canonicalization_boundary_is_separate_from_solution_feasibility() {
        let instance = state_canonicalization_instance();
        let atol = ATol::new(1.0).unwrap();
        let state = v1::State::from(HashMap::from([(1, 2.0)]));

        let populated = instance.populate_state(state.clone(), atol).unwrap();
        assert_eq!(populated.entries.get(&1), Some(&1.0));

        // Canonicalization includes the boundary relative to the selected
        // Binary value. Solution feasibility still applies kind and bound
        // checks under the same deliberately large tolerance.
        let solution = instance.evaluate(&state, atol).unwrap();
        assert!(solution.feasible_decision_variables());

        let mut rewritten = instance.clone();
        rewritten.partial_evaluate(&state, atol).unwrap();
        assert_eq!(
            rewritten.fixed_decision_variable_value(VariableID::from(1)),
            Some(1.0)
        );
        let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();
        assert_eq!(rewritten_solution.state(), populated);
        assert!(rewritten_solution.feasible_decision_variables());
    }

    #[test]
    fn populate_state_preserves_finite_values_outside_discrete_tolerance() {
        let instance = state_canonicalization_instance();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 0.5), (2, -2.25), (3, 1.5)]));

        let populated = instance.populate_state(state.clone(), atol).unwrap();
        assert_eq!(populated.entries.get(&1), Some(&0.5));
        assert_eq!(populated.entries.get(&2), Some(&-2.25));
        assert_eq!(populated.entries.get(&3), Some(&1.5));

        let solution = instance.evaluate(&state, atol).unwrap();
        assert_eq!(solution.state().entries.get(&1), Some(&0.5));
        assert_eq!(solution.state().entries.get(&2), Some(&-2.25));
        assert_eq!(solution.state().entries.get(&3), Some(&1.5));
        assert!(!solution.feasible_decision_variables());
    }

    #[test]
    fn populate_state_rejects_non_finite_solver_values() {
        let instance = state_canonicalization_instance();

        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let error = instance
                .populate_state(
                    v1::State::from(HashMap::from([(1, value)])),
                    ATol::default(),
                )
                .unwrap_err();
            assert!(matches!(
                error.downcast_ref::<DecisionVariableError>(),
                Some(DecisionVariableError::NonFiniteValue { id, value })
                    if *id == VariableID::from(1) && !value.is_finite()
            ));
        }
    }

    #[test]
    fn evaluate_samples_normalizes_negative_zero_and_regroups_sample_ids() {
        let instance = state_canonicalization_instance();
        let atol = ATol::new(0.5).unwrap();
        let negative = v1::State::from(HashMap::from([(1, 0.0), (2, -0.25)]));
        let positive = v1::State::from(HashMap::from([(1, 0.0), (2, 0.25)]));

        let populated = instance.populate_state(negative.clone(), atol).unwrap();
        assert_eq!(populated.entries[&2].to_bits(), 0.0_f64.to_bits());

        let samples = crate::Sampled::new(
            [
                vec![crate::SampleID::from(7)],
                vec![crate::SampleID::from(8)],
            ],
            [negative, positive],
        )
        .unwrap();
        let sample_set = instance.evaluate_samples(&samples, atol).unwrap();
        let integer_samples = sample_set
            .decision_variables()
            .get(&VariableID::from(2))
            .unwrap()
            .samples();

        for sample_id in [crate::SampleID::from(7), crate::SampleID::from(8)] {
            assert_eq!(
                integer_samples.get(sample_id).unwrap().to_bits(),
                0.0_f64.to_bits()
            );
        }
        let chunks = integer_samples.clone().chunk();
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].0.to_bits(), 0.0_f64.to_bits());
        assert_eq!(chunks[0].1.len(), 2);
    }

    fn fixed_and_dependent_canonicalization_instance() -> Instance {
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::integer()),
                (VariableID::from(10), crate::DecisionVariable::integer()),
                (VariableID::from(11), crate::DecisionVariable::continuous()),
                (VariableID::from(20), crate::DecisionVariable::continuous()),
                (VariableID::from(30), crate::DecisionVariable::continuous()),
                (VariableID::from(40), crate::DecisionVariable::integer()),
            ]))
            .fixed_decision_variable_values(BTreeMap::from([
                (VariableID::from(20), 4.0),
                (VariableID::from(40), 5.0 + 5e-7),
            ]))
            .decision_variable_dependency(crate::assign! {
                10 <- coeff!(2.0 + 5e-7) * linear!(1),
                11 <- coeff!(1_000_000.0) * linear!(10),
                30 <- coeff!(2.0) * linear!(20)
            })
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap()
    }

    #[test]
    fn populate_state_uses_authoritative_fixed_and_canonical_dependent_values() {
        let instance = fixed_and_dependent_canonicalization_instance();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 1.0625), (10, 2.0), (20, 4.125)]));

        let populated = instance.populate_state(state, atol).unwrap();
        assert_eq!(
            populated.entries,
            HashMap::from([
                (1, 1.0),
                (10, 2.0),
                (11, 2_000_000.0),
                (20, 4.0),
                (30, 8.0),
                (40, 5.0 + 5e-7),
            ])
        );

        let fixed_error = instance
            .populate_state(v1::State::from(HashMap::from([(1, 1.0), (20, 4.25)])), atol)
            .unwrap_err();
        assert!(matches!(
            fixed_error.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::SubstitutedValueOverwrite {
                id,
                previous_value,
                new_value,
                ..
            }) if *id == VariableID::from(20)
                && *previous_value == 4.0
                && *new_value == 4.25
        ));

        let dependent_error = instance
            .populate_state(v1::State::from(HashMap::from([(1, 1.0), (10, 3.0)])), atol)
            .unwrap_err();
        assert!(matches!(
            dependent_error.downcast_ref::<InconsistentDependentValue>(),
            Some(InconsistentDependentValue {
                id,
                state_value,
                dependency_value,
            }) if *id == VariableID::from(10)
                && *state_value == 3.0
                && *dependency_value == 2.0 + 5e-7
        ));
    }

    #[test]
    fn partial_evaluate_propagates_canonical_values_through_dependencies() {
        let instance = fixed_and_dependent_canonicalization_instance();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 1.0625), (10, 2.0), (20, 4.125)]));

        let direct = instance.evaluate(&state, atol).unwrap();
        let mut rewritten = instance.clone();
        rewritten.partial_evaluate(&state, atol).unwrap();
        let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();

        assert_eq!(rewritten_solution.state(), direct.state());
        assert_eq!(rewritten_solution.objective(), direct.objective());
        assert_eq!(
            rewritten.fixed_decision_variable_values(),
            &BTreeMap::from([
                (VariableID::from(1), 1.0),
                (VariableID::from(10), 2.0),
                (VariableID::from(11), 2_000_000.0),
                (VariableID::from(20), 4.0),
                (VariableID::from(30), 8.0),
                (VariableID::from(40), 5.0 + 5e-7),
            ])
        );
        assert!(rewritten.decision_variable_dependency.is_empty());
    }

    #[test]
    fn partial_evaluate_checks_dependent_assertion_before_target_canonicalization() {
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::continuous()),
                (VariableID::from(10), crate::DecisionVariable::integer()),
            ]))
            .decision_variable_dependency(crate::assign! {
                10 <- coeff!(2.1) * linear!(1)
            })
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        let before = instance.clone();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 1.0), (10, 1.9)]));

        let error = instance.partial_evaluate(&state, atol).unwrap_err();

        assert!(matches!(
            error.downcast_ref::<InconsistentDependentValue>(),
            Some(InconsistentDependentValue {
                id,
                state_value,
                dependency_value,
            }) if *id == VariableID::from(10)
                && *state_value == 1.9
                && *dependency_value == 2.1
        ));
        assert_eq!(instance, before);
    }

    #[test]
    fn evaluate_samples_canonicalizes_values_and_preserves_sample_ids() {
        let instance = fixed_and_dependent_canonicalization_instance();
        let atol = ATol::new(0.125).unwrap();
        let samples = crate::Sampled::new(
            [
                vec![crate::SampleID::from(7), crate::SampleID::from(9)],
                vec![crate::SampleID::from(8)],
            ],
            [
                v1::State::from(HashMap::from([(1, 1.0625), (10, 2.0), (20, 4.125)])),
                v1::State::from(HashMap::from([(1, 1.9375), (10, 4.0), (20, 3.875)])),
            ],
        )
        .unwrap();

        let sample_set = instance.evaluate_samples(&samples, atol).unwrap();
        assert_eq!(
            sample_set.sample_ids(),
            crate::SampleIDSet::from([
                crate::SampleID::from(7),
                crate::SampleID::from(8),
                crate::SampleID::from(9),
            ])
        );
        assert_eq!(
            sample_set.objectives().get(crate::SampleID::from(7)),
            Some(&1.0)
        );
        assert_eq!(
            sample_set.objectives().get(crate::SampleID::from(9)),
            Some(&1.0)
        );
        assert_eq!(
            sample_set.objectives().get(crate::SampleID::from(8)),
            Some(&2.0)
        );

        for (id, shared_value, distinct_value) in [
            (1, 1.0, 2.0),
            (10, 2.0, 4.0),
            (11, 2_000_000.0, 4_000_000.0),
            (20, 4.0, 4.0),
            (30, 8.0, 8.0),
            (40, 5.0 + 5e-7, 5.0 + 5e-7),
        ] {
            let sampled = sample_set
                .decision_variables()
                .get(&VariableID::from(id))
                .unwrap()
                .samples();
            assert_eq!(sampled.get(crate::SampleID::from(7)), Some(&shared_value));
            assert_eq!(sampled.get(crate::SampleID::from(9)), Some(&shared_value));
            assert_eq!(sampled.get(crate::SampleID::from(8)), Some(&distinct_value));

            let chunks = sampled.clone().chunk();
            if shared_value == distinct_value {
                assert_eq!(chunks.len(), 1);
                assert_eq!(chunks[0].0, shared_value);
                assert_eq!(chunks[0].1.len(), 3);
            } else {
                assert_eq!(chunks.len(), 2);
                let shared_ids = &chunks
                    .iter()
                    .find(|(value, _)| *value == shared_value)
                    .unwrap()
                    .1;
                assert_eq!(shared_ids.len(), 2);
                assert!(shared_ids.contains(&crate::SampleID::from(7)));
                assert!(shared_ids.contains(&crate::SampleID::from(9)));

                let distinct_ids = &chunks
                    .iter()
                    .find(|(value, _)| *value == distinct_value)
                    .unwrap()
                    .1;
                assert_eq!(distinct_ids.len(), 1);
                assert!(distinct_ids.contains(&crate::SampleID::from(8)));
            }
        }
    }

    #[test]
    fn evaluate_defaults_omitted_irrelevant_values_but_respects_explicit_values() {
        for (kind, lower, upper, default, explicit) in [
            (Kind::Binary, 0.0, 1.0, 0.0, 1.0),
            (Kind::Integer, 2.0, 5.0, 2.0, 4.0),
            (Kind::Continuous, -5.0, -2.0, -2.0, -3.0),
            (Kind::SemiInteger, 2.0, 5.0, 0.0, 3.0),
            (Kind::SemiContinuous, 2.0, 5.0, 0.0, 3.5),
        ] {
            let irrelevant = crate::DecisionVariable::new(
                kind,
                crate::Bound::new(lower, upper).unwrap(),
                ATol::default(),
            )
            .unwrap();
            let instance = Instance::new(
                Sense::Minimize,
                Function::from(linear!(1)),
                BTreeMap::from([
                    (VariableID::from(1), crate::DecisionVariable::binary()),
                    (VariableID::from(2), irrelevant),
                ]),
                BTreeMap::new(),
            )
            .unwrap();
            assert_eq!(
                instance.decision_variable_role(VariableID::from(2)),
                Some(crate::DecisionVariableRole::Irrelevant),
            );

            let defaulted = instance
                .evaluate(&v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();
            assert_eq!(defaulted.state().entries[&2], default);

            let supplied = instance
                .evaluate(
                    &v1::State::from_iter([(1, 1.0), (2, explicit)]),
                    ATol::default(),
                )
                .unwrap();
            assert_eq!(supplied.state().entries[&2], explicit);
            assert_eq!(supplied.objective(), defaulted.objective());
        }
    }

    #[test]
    fn evaluate_defaults_omitted_irrelevant_finite_domain_to_a_member() {
        let instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([(
                VariableID::from(1),
                DecisionVariable::new_finite_domain(vec![-3.0, 2.0, 4.0]).unwrap(),
            )]),
            BTreeMap::new(),
        )
        .unwrap();
        let defaulted = instance
            .evaluate(&v1::State::default(), ATol::default())
            .unwrap();
        assert_eq!(defaulted.state().entries[&1], 2.0);
        let supplied = instance
            .evaluate(&v1::State::from_iter([(1, -3.0)]), ATol::default())
            .unwrap();
        assert_eq!(supplied.state().entries[&1], -3.0);
    }

    #[test]
    fn test_populate_state_preserves_individual_state_shape_signals() {
        let instance = state_validation_instance();

        let missing = instance
            .populate_state(v1::State::default(), ATol::default())
            .unwrap_err();
        assert_eq!(
            missing
                .downcast_ref::<MissingStateEntries>()
                .map(|error| &error.ids),
            Some(&VariableIDSet::from([
                VariableID::from(1),
                VariableID::from(2),
            ]))
        );

        let unknown = instance
            .populate_state(
                v1::State::from(HashMap::from([(1, 0.0), (99, 0.0)])),
                ATol::default(),
            )
            .unwrap_err();
        assert_eq!(
            unknown
                .downcast_ref::<UnknownStateEntries>()
                .map(|error| &error.ids),
            Some(&VariableIDSet::from([VariableID::from(99)]))
        );
    }

    #[test]
    fn test_populate_state_rejects_non_finite_fixed_value_from_state() {
        let decision_variables = BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(2), crate::DecisionVariable::continuous()),
        ]);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(decision_variables)
            .fixed_decision_variable_values(BTreeMap::from([(VariableID::from(2), 3.0)]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        let state = v1::State::from(HashMap::from([(1, 1.0), (2, f64::NAN)]));

        let err = instance.populate_state(state, ATol::default()).unwrap_err();
        assert!(matches!(
            err.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::NonFiniteValue { id, value })
                if *id == VariableID::from(2) && value.is_nan()
        ));
        assert!(err.to_string().contains("must be finite"));

        let error = instance
            .populate_state(
                v1::State::from(HashMap::from([(1, 1.0), (2, 4.0)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::SubstitutedValueOverwrite {
                id,
                previous_value,
                new_value,
                ..
            }) if *id == VariableID::from(2)
                && *previous_value == 3.0
                && *new_value == 4.0
        ));
    }

    #[test]
    fn test_partial_evaluate_accepts_existing_fixed_value_at_atol_boundary() {
        let decision_variables = BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(2), crate::DecisionVariable::continuous()),
        ]);
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(decision_variables)
            .fixed_decision_variable_values(BTreeMap::from([(VariableID::from(2), 0.0)]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();

        let atol = ATol::default();
        let state = v1::State::from(HashMap::from([(2, *atol)]));
        instance.partial_evaluate(&state, atol).unwrap();

        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(2)),
            Some(0.0)
        );
    }

    #[test]
    fn inactive_constraint_evaluation_uses_populated_values() {
        let x = VariableID::from(1);
        let y = VariableID::from(2);
        let constraint_id = ConstraintID::from(1);
        let atol = ATol::default();
        for skip_feasibility_check in [false, true] {
            let instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::from(linear!(1)))
                .decision_variables(BTreeMap::from([
                    (x, crate::DecisionVariable::binary()),
                    (y, crate::DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::new())
                .inactive_constraints(BTreeMap::from([(
                    constraint_id,
                    (
                        Constraint::equal_to_zero(Function::from(
                            (linear!(2) + coeff!(-1.0)).unwrap(),
                        )),
                        InactiveConstraintMetadata {
                            skip_feasibility_check,
                            reason: "report".into(),
                            parameters: Default::default(),
                        },
                    ),
                )]))
                .build()
                .unwrap();

            assert_eq!(instance.required_ids(), VariableIDSet::from([x]));
            assert_eq!(
                instance.constraint_collection().required_ids(),
                VariableIDSet::from([y]),
            );
            let state = v1::State::from(HashMap::from([(1, 1.0)]));
            let populated = instance.populate_state(state.clone(), atol).unwrap();
            assert_eq!(populated.entries, HashMap::from([(1, 1.0), (2, 0.0)]));
            let solution = instance.evaluate(&state, atol).unwrap();
            assert_eq!(solution.state(), populated);
            assert_eq!(
                solution.evaluated_constraints()[&constraint_id].violation(),
                1.0,
            );
            assert_eq!(solution.feasible(), skip_feasibility_check);
            assert!(solution.feasible_relaxed());

            let supplied = v1::State::from(HashMap::from([(1, 1.0), (2, 1.0)]));
            let solution = instance.evaluate(&supplied, atol).unwrap();
            assert_eq!(solution.state(), supplied);
            assert_eq!(
                solution.evaluated_constraints()[&constraint_id].violation(),
                0.0,
            );
            assert!(solution.feasible());
        }
    }

    fn inactive_only_instance(fixed_values: BTreeMap<VariableID, f64>) -> (Instance, ConstraintID) {
        let constraint_id = ConstraintID::from(1);
        let inactive_metadata = InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        };
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::continuous()),
                (VariableID::from(2), crate::DecisionVariable::continuous()),
            ]))
            .fixed_decision_variable_values(fixed_values)
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(
                constraint_id,
                (
                    Constraint::equal_to_zero(Function::from(linear!(1) + linear!(2))),
                    inactive_metadata,
                ),
            )]))
            .build()
            .unwrap();
        (instance, constraint_id)
    }

    #[test]
    fn test_partial_evaluate_inactive_only_fast_path_does_not_revalidate_existing_fixed_values() {
        let var_id = VariableID::from(1);
        let existing_value = 1.0000005;
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([(
                var_id,
                crate::DecisionVariable::integer(),
            )]))
            .fixed_decision_variable_values(BTreeMap::from([(var_id, existing_value)]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();

        instance
            .partial_evaluate(&v1::State::default(), ATol::new(1e-9).unwrap())
            .unwrap();

        assert_eq!(
            instance.fixed_decision_variable_value(var_id),
            Some(existing_value)
        );
    }

    #[test]
    fn test_partial_evaluate_fixed_values_only_fast_path_canonicalizes_new_values() {
        let var_id = VariableID::from(1);
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([(
                var_id,
                crate::DecisionVariable::binary(),
            )]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 1.0625)]));

        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, atol).unwrap(),
            Some(PartialEvaluatePlan::FixedValuesOnly { .. })
        ));
        instance.partial_evaluate(&state, atol).unwrap();

        assert_eq!(instance.fixed_decision_variable_value(var_id), Some(1.0));
    }

    #[test]
    fn test_partial_evaluate_inactive_only_fast_path_preserves_activation_semantics() {
        let (mut instance, constraint_id) = inactive_only_instance(BTreeMap::new());
        let inactive_before = instance.inactive_constraints().clone();

        let state = v1::State::from(HashMap::from([(1, 3.0), (2, 4.0)]));
        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints(), &inactive_before);
        assert_eq!(
            instance.fixed_decision_variable_values(),
            &BTreeMap::from([(VariableID::from(1), 3.0), (VariableID::from(2), 4.0)])
        );

        instance.activate_constraint(constraint_id).unwrap();
        let activated = instance.active_constraints().get(&constraint_id).unwrap();
        assert!(activated.required_ids().is_empty());
    }

    #[test]
    fn test_into_partial_evaluated_inactive_only_fast_path_preserves_activation_semantics() {
        let (instance, constraint_id) = inactive_only_instance(BTreeMap::new());
        let inactive_before = instance.inactive_constraints().clone();

        let state = v1::State::from(HashMap::from([(1, 3.0), (2, 4.0)]));
        let mut instance = instance
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();

        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints(), &inactive_before);
        assert_eq!(
            instance.fixed_decision_variable_values(),
            &BTreeMap::from([(VariableID::from(1), 3.0), (VariableID::from(2), 4.0)])
        );

        instance.activate_constraint(constraint_id).unwrap();
        let activated = instance.active_constraints().get(&constraint_id).unwrap();
        assert!(activated.required_ids().is_empty());
    }

    #[test]
    fn test_partial_evaluate_inactive_only_fast_path_rejects_conflict_atomically() {
        let (mut instance, _constraint_id) =
            inactive_only_instance(BTreeMap::from([(VariableID::from(2), 0.0)]));
        let fixed_before = instance.fixed_decision_variable_values().clone();
        let inactive_before = instance.inactive_constraints().clone();

        let state = v1::State::from(HashMap::from([(1, 1.0), (2, 2.0)]));
        let err = instance
            .partial_evaluate(&state, ATol::default())
            .unwrap_err();

        assert!(matches!(
            err.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::SubstitutedValueOverwrite {
                id,
                previous_value,
                new_value,
                ..
            }) if *id == VariableID::from(2)
                && *previous_value == 0.0
                && *new_value == 2.0
        ));
        assert_eq!(instance.fixed_decision_variable_values(), &fixed_before);
        assert_eq!(instance.inactive_constraints(), &inactive_before);
    }

    #[test]
    fn test_partial_evaluate_fixed_values_only_fast_path_allows_inactive_special_rows() {
        use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::binary()),
                (VariableID::from(4), DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect())
                    .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();
        instance
            .partial_evaluate(&v1::State::from(HashMap::from([(2, 1.0)])), ATol::default())
            .unwrap();

        let inactive_before = instance.inactive_one_hot_constraints().clone();
        let state = v1::State::from(HashMap::from([(4, 2.0)]));
        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::FixedValuesOnly { .. })
        ));

        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(4)),
            Some(2.0)
        );
        assert_eq!(instance.inactive_one_hot_constraints(), &inactive_before);
    }

    #[test]
    fn test_partial_evaluate_regular_plan_allows_inactive_special_rows() {
        use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::binary()),
                (VariableID::from(4), DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::from([(
                ConstraintID::from(10),
                Constraint::equal_to_zero(Function::from(linear!(4))),
            )]))
            .build()
            .unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect())
                    .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();
        instance
            .partial_evaluate(&v1::State::from(HashMap::from([(2, 1.0)])), ATol::default())
            .unwrap();

        let inactive_before = instance.inactive_one_hot_constraints().clone();
        let state = v1::State::from(HashMap::from([(4, 2.0)]));
        let err = instance
            .clone()
            .partial_evaluate(&state, ATol::default())
            .unwrap_err();
        assert!(err.is::<crate::InfeasibleDetected>());
        let state = v1::State::from(HashMap::from([(4, 0.0)]));
        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));

        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(instance.inactive_one_hot_constraints(), &inactive_before);
        assert!(instance
            .active_constraints()
            .get(&ConstraintID::from(10))
            .unwrap()
            .required_ids()
            .is_empty());
    }

    fn regular_plan_instance() -> Instance {
        let named_function_id = crate::NamedFunctionID::from(1);
        let constraint_id = ConstraintID::from(1);
        let remaining_constraint_id = ConstraintID::from(2);
        let inactive_constraint_id = ConstraintID::from(10);
        let inactive_metadata = InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        };
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from((linear!(1) + linear!(3)).unwrap()))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::integer()),
                (VariableID::from(2), crate::DecisionVariable::continuous()),
                (VariableID::from(3), crate::DecisionVariable::continuous()),
            ]))
            .fixed_decision_variable_values(BTreeMap::from([(VariableID::from(2), 3.0)]))
            .active_constraints(BTreeMap::from([
                (
                    constraint_id,
                    Constraint::equal_to_zero(Function::from((linear!(1) + linear!(3)).unwrap())),
                ),
                (
                    remaining_constraint_id,
                    Constraint::equal_to_zero(Function::from(linear!(3))),
                ),
            ]))
            .inactive_constraints(BTreeMap::from([(
                inactive_constraint_id,
                (
                    Constraint::equal_to_zero(Function::from(linear!(2))),
                    inactive_metadata,
                ),
            )]))
            .named_functions(BTreeMap::from([(
                named_function_id,
                crate::NamedFunction {
                    function: Function::from(
                        ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
                    ),
                },
            )]))
            .build()
            .unwrap()
    }

    #[test]
    fn partial_evaluate_preserves_reporting_context_in_every_path() {
        use crate::{OneHotConstraint, OneHotConstraintID};
        for path in ["fixed_only", "regular", "dependent", "one_hot"] {
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(if path == "fixed_only" {
                    Function::Zero
                } else {
                    Function::from((linear!(1) + linear!(2)).unwrap())
                })
                .decision_variables(BTreeMap::from([
                    (VariableID::from(1), DecisionVariable::binary()),
                    (VariableID::from(2), DecisionVariable::binary()),
                    (VariableID::from(3), DecisionVariable::continuous()),
                ]))
                .active_constraints(BTreeMap::new())
                .inactive_constraints(BTreeMap::from([(
                    ConstraintID::from(7),
                    (
                        Constraint::equal_to_zero(Function::from(
                            ((linear!(1) + linear!(2)).unwrap() + coeff!(-1.0)).unwrap(),
                        )),
                        InactiveConstraintMetadata {
                            skip_feasibility_check: false,
                            reason: "source".into(),
                            ..Default::default()
                        },
                    ),
                )]))
                .named_functions(BTreeMap::from([(
                    NamedFunctionID::from(9),
                    NamedFunction {
                        function: Function::from(
                            ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
                        ),
                    },
                )]))
                .build()
                .unwrap();
            instance
                .set_named_function_label(
                    NamedFunctionID::from(9),
                    crate::ModelingLabel {
                        name: Some("source_metric".into()),
                        subscripts: vec![4],
                        ..Default::default()
                    },
                )
                .unwrap();
            if path == "dependent" {
                instance.decision_variable_dependency =
                    crate::assign! { 3 <- coeff!(2.0) * linear!(1) };
            } else if path == "one_hot" {
                instance
                    .one_hot_constraint_collection
                    .insert_active_with_context(
                        OneHotConstraintID::from(8),
                        OneHotConstraint::new([1, 2].into_iter().map(VariableID::from).collect())
                            .unwrap(),
                        crate::ConstraintContext::default(),
                    )
                    .unwrap();
            }
            let state = v1::State::from_iter([(1, 1.0)]);
            let atol = ATol::default();
            let plan = PartialEvaluatePlan::prepare(&instance, &state, atol).unwrap();
            match path {
                "fixed_only" => assert!(matches!(
                    plan,
                    Some(PartialEvaluatePlan::FixedValuesOnly { .. })
                )),
                "regular" => assert!(matches!(
                    plan,
                    Some(PartialEvaluatePlan::Replacement { .. })
                )),
                _ => assert!(plan.is_none()),
            }
            let mut borrowed = instance.clone();
            borrowed.partial_evaluate(&state, atol).unwrap();
            let consumed = instance
                .clone()
                .into_partial_evaluated(&state, atol)
                .unwrap();
            assert_eq!(borrowed, consumed);
            assert_eq!(
                borrowed.named_function_table(),
                instance.named_function_table()
            );
            assert_eq!(
                borrowed.inactive_constraints(),
                instance.inactive_constraints()
            );
            assert_eq!(borrowed.constraint_context(), instance.constraint_context());
            if path == "one_hot" {
                assert_eq!(
                    borrowed.fixed_decision_variable_value(VariableID::from(2)),
                    Some(0.0)
                );
            }
            if path == "dependent" {
                assert_eq!(
                    borrowed.fixed_decision_variable_value(VariableID::from(3)),
                    Some(2.0)
                );
            }
            let expected = instance
                .evaluate(&v1::State::from_iter([(1, 1.0), (2, 0.0), (3, 2.0)]), atol)
                .unwrap();
            let actual = borrowed
                .evaluate(&v1::State::from_iter([(2, 0.0), (3, 2.0)]), atol)
                .unwrap();
            assert_eq!(
                actual.evaluated_named_function_table(),
                expected.evaluated_named_function_table()
            );
            assert_eq!(actual.objective(), expected.objective());
        }
    }

    #[test]
    fn test_partial_evaluate_active_regular_shape_uses_replacement_plan() {
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([(
                VariableID::from(1),
                crate::DecisionVariable::continuous(),
            )]))
            .active_constraints(BTreeMap::from([(
                ConstraintID::from(1),
                Constraint::equal_to_zero(Function::from(linear!(1))),
            )]))
            .build()
            .unwrap();
        let state = v1::State::from(HashMap::from([(1, 2.0)]));
        let err = instance
            .clone()
            .partial_evaluate(&state, ATol::default())
            .unwrap_err();
        assert!(err.is::<crate::InfeasibleDetected>());
        let state = v1::State::from(HashMap::from([(1, 0.0)]));

        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));

        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, ATol::default()).unwrap();
        let consumed = instance
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();
        assert_eq!(borrowed, consumed);
    }

    #[test]
    fn test_partial_evaluate_regular_plan_matches_consuming_path() {
        let instance = regular_plan_instance();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 2.0625)]));

        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, atol).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));

        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, atol).unwrap();
        let consumed = instance
            .clone()
            .into_partial_evaluated(&state, atol)
            .unwrap();

        assert_eq!(borrowed, consumed);
        assert_eq!(
            borrowed.fixed_decision_variable_values(),
            &BTreeMap::from([(VariableID::from(1), 2.0), (VariableID::from(2), 3.0)])
        );
        assert_eq!(
            borrowed.objective().required_ids(),
            VariableIDSet::from([VariableID::from(3)])
        );
        assert_eq!(
            borrowed
                .active_constraints()
                .get(&ConstraintID::from(1))
                .unwrap()
                .required_ids(),
            VariableIDSet::from([VariableID::from(3)])
        );

        let original_solution = instance
            .evaluate(
                &v1::State::from(HashMap::from([(1, 2.0625), (3, 5.0)])),
                atol,
            )
            .unwrap();
        let rewritten_solution = borrowed
            .evaluate(&v1::State::from(HashMap::from([(3, 5.0)])), atol)
            .unwrap();
        assert_eq!(
            original_solution.objective(),
            rewritten_solution.objective()
        );
        assert_eq!(
            original_solution
                .evaluated_named_functions()
                .get(&crate::NamedFunctionID::from(1))
                .unwrap()
                .evaluated_value(),
            rewritten_solution
                .evaluated_named_functions()
                .get(&crate::NamedFunctionID::from(1))
                .unwrap()
                .evaluated_value()
        );
    }

    #[test]
    fn test_partial_evaluate_regular_plan_replaces_only_overlapping_functions() {
        let changed_constraint_id = ConstraintID::from(1);
        let unchanged_constraint_id = ConstraintID::from(2);
        let overlapping_named_function_id = NamedFunctionID::from(1);
        let unchanged_named_function_id = NamedFunctionID::from(2);
        let inactive_metadata = InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        };
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(3)))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::continuous()),
                (VariableID::from(2), crate::DecisionVariable::continuous()),
                (VariableID::from(3), crate::DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::from([
                (
                    changed_constraint_id,
                    Constraint::less_than_or_equal_to_zero(Function::from(
                        (linear!(1) + linear!(3)).unwrap(),
                    )),
                ),
                (
                    unchanged_constraint_id,
                    Constraint::equal_to_zero(Function::from(linear!(3))),
                ),
            ]))
            .inactive_constraints(BTreeMap::from([(
                ConstraintID::from(10),
                (
                    Constraint::equal_to_zero(Function::from(linear!(2))),
                    inactive_metadata,
                ),
            )]))
            .named_functions(BTreeMap::from([
                (
                    overlapping_named_function_id,
                    NamedFunction {
                        function: Function::from((linear!(1) + linear!(3)).unwrap()),
                    },
                ),
                (
                    unchanged_named_function_id,
                    NamedFunction {
                        function: Function::from(linear!(3)),
                    },
                ),
            ]))
            .build()
            .unwrap();
        let state = v1::State::from(HashMap::from([(1, 2.0)]));

        let Some(PartialEvaluatePlan::Replacement {
            objective,
            active_constraint_replacements,
            ..
        }) = PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap()
        else {
            panic!("regular-only shape with inactive rows must use replacement planning");
        };

        assert!(objective.is_none());
        assert_eq!(
            active_constraint_replacements
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![changed_constraint_id]
        );

        let original_objective = instance.objective().clone();
        let original_unchanged_constraint = instance
            .active_constraints()
            .get(&unchanged_constraint_id)
            .unwrap()
            .clone();
        let original_named_functions = instance.named_function_table().clone();
        let mut rewritten = instance;
        rewritten.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(rewritten.objective(), &original_objective);
        assert_eq!(
            rewritten.active_constraints().get(&unchanged_constraint_id),
            Some(&original_unchanged_constraint)
        );
        assert_eq!(rewritten.named_function_table(), &original_named_functions);
        assert_eq!(
            rewritten
                .active_constraints()
                .get(&changed_constraint_id)
                .unwrap()
                .equality,
            crate::Equality::LessThanOrEqualToZero
        );
    }

    #[test]
    fn test_partial_evaluate_regular_plan_error_leaves_original_unchanged() {
        let inactive_metadata = InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        };
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()))
            .decision_variables(BTreeMap::from([(
                VariableID::from(1),
                crate::DecisionVariable::continuous(),
            )]))
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(
                ConstraintID::from(1),
                (
                    Constraint::equal_to_zero(Function::from(linear!(1))),
                    inactive_metadata,
                ),
            )]))
            .build()
            .unwrap();
        assert!(matches!(
            PartialEvaluatePlan::prepare(
                &instance,
                &v1::State::from(HashMap::from([(1, 1.0)])),
                ATol::default(),
            )
            .unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));
        let before = instance.clone();

        let err = instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(1, f64::MAX)])),
                ATol::default(),
            )
            .unwrap_err();

        assert!(
            err.to_string().contains("finite"),
            "unexpected error: {err}"
        );
        assert_eq!(instance, before);
    }

    #[test]
    fn test_partial_evaluate_active_special_constraint_stays_on_fallback_path() {
        use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

        let inactive_metadata = InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        };
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(
                ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
            ))
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(
                ConstraintID::from(10),
                (
                    Constraint::equal_to_zero(Function::from(linear!(1))),
                    inactive_metadata,
                ),
            )]))
            .build()
            .unwrap();
        let state = v1::State::from(HashMap::from([(2, 1.0)]));
        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect())
                    .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();

        assert!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default())
                .unwrap()
                .is_none()
        );

        let mut with_output = instance.clone();
        assert!(with_output.convert_active_objective(Sense::Maximize));
        let output = with_output.output_objective().cloned().unwrap();

        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, ATol::default()).unwrap();
        let consumed = instance
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();

        assert_eq!(borrowed, consumed);
        assert!(borrowed.one_hot_constraint_collection.active().is_empty());
        assert_eq!(borrowed.one_hot_constraint_collection.inactive().len(), 1);
        assert_eq!(
            borrowed.fixed_decision_variable_values(),
            &BTreeMap::from([
                (VariableID::from(1), 0.0),
                (VariableID::from(2), 1.0),
                (VariableID::from(3), 0.0),
            ])
        );

        with_output
            .partial_evaluate(&state, ATol::default())
            .unwrap();
        assert_eq!(with_output.output_objective(), Some(&output));
        let solution = with_output
            .evaluate(&v1::State::default(), ATol::default())
            .unwrap();
        assert_eq!(*solution.sense(), Some(Sense::Minimize));
        assert_eq!(*solution.objective(), 1.0);
    }

    #[test]
    fn test_evaluate_samples_preserves_sample_groups_for_decision_variables() {
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(BTreeMap::from([(
                VariableID::from(1),
                crate::DecisionVariable::continuous(),
            )]))
            .active_constraints(BTreeMap::new())
            .build()
            .unwrap();
        let samples = crate::Sampled::new(
            [
                vec![crate::SampleID::from(0)],
                vec![crate::SampleID::from(1)],
                vec![crate::SampleID::from(2)],
            ],
            [
                v1::State::from(HashMap::from([(1, 2.0)])),
                v1::State::from(HashMap::from([(1, 7.0)])),
                v1::State::from(HashMap::from([(1, 2.0)])),
            ],
        )
        .unwrap();

        let sample_set = instance
            .evaluate_samples(&samples, ATol::default())
            .unwrap();
        let sampled = sample_set
            .decision_variables()
            .get(&VariableID::from(1))
            .unwrap()
            .samples();

        assert_eq!(sampled.get(crate::SampleID::from(0)), Some(&2.0));
        assert_eq!(sampled.get(crate::SampleID::from(1)), Some(&7.0));
        assert_eq!(sampled.get(crate::SampleID::from(2)), Some(&2.0));

        let chunks = sampled.clone().chunk();
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].0, 2.0);
        assert_eq!(chunks[0].1.len(), 2);
        assert!(chunks[0].1.contains(&crate::SampleID::from(0)));
        assert!(chunks[0].1.contains(&crate::SampleID::from(2)));
        assert_eq!(chunks[1].0, 7.0);
        assert_eq!(chunks[1].1.len(), 1);
        assert!(chunks[1].1.contains(&crate::SampleID::from(1)));
    }

    fn dependent_instance_y_eq_2x() -> Instance {
        let decision_variables = BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(10), crate::DecisionVariable::continuous()),
        ]);
        let inactive_metadata = InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        };
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(
                ConstraintID::from(1),
                (
                    Constraint::equal_to_zero(Function::from(linear!(1))),
                    inactive_metadata,
                ),
            )]))
            .decision_variable_dependency(crate::assign! {
                10 <- coeff!(2.0) * linear!(1)
            })
            .build()
            .unwrap()
    }

    #[test]
    fn test_partial_evaluate_normalizes_constant_dependency_from_input() {
        let mut instance = dependent_instance_y_eq_2x();

        let state = v1::State::from(HashMap::from([(1, 2.0)]));
        assert!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default())
                .unwrap()
                .is_none()
        );

        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(
            instance.fixed_decision_variable_values(),
            &BTreeMap::from([(VariableID::from(1), 2.0), (VariableID::from(10), 4.0)])
        );
        assert!(instance.decision_variable_dependency.is_empty());
        assert_eq!(
            instance
                .populate_state(v1::State::default(), ATol::default())
                .unwrap()
                .entries,
            HashMap::from([(1, 2.0), (10, 4.0)])
        );
    }

    #[test]
    fn test_partial_evaluate_dependency_overflow_is_unclassified_and_atomic() {
        let mut instance = dependent_instance_y_eq_2x();
        instance.decision_variable_dependency = crate::assign! {
            10 <- coeff!(f64::MAX) * linear!(1)
        };
        let before = instance.clone();

        let error = instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(1, f64::MAX)])),
                ATol::default(),
            )
            .unwrap_err();

        assert!(!error.is::<crate::CoefficientError>());
        assert!(error
            .to_string()
            .contains("failed to normalize dependent variable"));
        assert_eq!(instance, before);
    }

    #[test]
    fn test_partial_evaluate_accepts_consistent_dependent_assertion() {
        let mut instance = dependent_instance_y_eq_2x();

        let state = v1::State::from(HashMap::from([(1, 2.0), (10, 4.0)]));
        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(
            instance.fixed_decision_variable_values(),
            &BTreeMap::from([(VariableID::from(1), 2.0), (VariableID::from(10), 4.0)])
        );
        assert!(instance.decision_variable_dependency.is_empty());
    }

    #[test]
    fn test_partial_evaluate_rejects_inconsistent_dependent_assertion_atomically() {
        let mut instance = dependent_instance_y_eq_2x();

        let state = v1::State::from(HashMap::from([(1, 2.0), (10, 5.0)]));
        let err = instance
            .partial_evaluate(&state, ATol::default())
            .unwrap_err();

        assert!(matches!(
            err.downcast_ref::<InconsistentDependentValue>(),
            Some(InconsistentDependentValue {
                id,
                state_value,
                dependency_value,
            }) if *id == VariableID::from(10)
                && *state_value == 5.0
                && *dependency_value == 4.0
        ));
        assert!(
            err.to_string()
                .contains("state value for dependent variable VariableID(10) is inconsistent"),
            "unexpected error: {err}"
        );
        assert!(instance.fixed_decision_variable_values().is_empty());
        assert!(instance
            .decision_variable_dependency
            .get(&VariableID::from(10))
            .is_some());
    }

    #[test]
    fn test_populate_state_preserves_inconsistent_dependent_value_payload() {
        let instance = dependent_instance_y_eq_2x();
        let state = v1::State::from(HashMap::from([(1, 2.0), (10, 5.0)]));

        let err = instance.populate_state(state, ATol::default()).unwrap_err();

        assert!(matches!(
            err.downcast_ref::<InconsistentDependentValue>(),
            Some(InconsistentDependentValue {
                id,
                state_value,
                dependency_value,
            }) if *id == VariableID::from(10)
                && *state_value == 5.0
                && *dependency_value == 4.0
        ));
    }

    #[test]
    fn test_partial_evaluate_rejects_unverifiable_dependent_assertion_atomically() {
        let mut instance = dependent_instance_y_eq_2x();

        let state = v1::State::from(HashMap::from([(10, 4.0)]));
        let err = instance
            .partial_evaluate(&state, ATol::default())
            .unwrap_err();

        assert_eq!(
            err.downcast_ref::<UnverifiableDependentAssertion>()
                .map(|error| (error.id, &error.required_ids)),
            Some((
                VariableID::from(10),
                &VariableIDSet::from([VariableID::from(1)]),
            ))
        );
        assert!(
            err.to_string()
                .contains("Dependent variable (ID=10) cannot be asserted"),
            "unexpected error: {err}"
        );
        assert!(instance.fixed_decision_variable_values().is_empty());
        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(10)),
            None
        );
        assert!(instance
            .decision_variable_dependency
            .get(&VariableID::from(10))
            .is_some());
    }

    #[test]
    fn test_partial_evaluate_normalizes_dependency_chain_in_order() {
        let decision_variables = BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(10), crate::DecisionVariable::continuous()),
            (VariableID::from(11), crate::DecisionVariable::continuous()),
        ]);
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .decision_variable_dependency(crate::assign! {
                10 <- coeff!(2.0) * linear!(1),
                11 <- linear!(10) + coeff!(1.0)
            })
            .build()
            .unwrap();

        let state = v1::State::from(HashMap::from([(1, 2.0)]));
        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(
            instance.fixed_decision_variable_values(),
            &BTreeMap::from([
                (VariableID::from(1), 2.0),
                (VariableID::from(10), 4.0),
                (VariableID::from(11), 5.0),
            ])
        );
        assert!(instance.decision_variable_dependency.is_empty());
    }

    #[test]
    fn test_populate_state_rejects_non_finite_existing_dependent_value() {
        let decision_variables = BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(10), crate::DecisionVariable::continuous()),
        ]);
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();
        instance.decision_variable_dependency = crate::assign! {
            10 <- linear!(1)
        };
        let state = v1::State::from(HashMap::from([(1, 1.0), (10, f64::INFINITY)]));

        let err = instance.populate_state(state, ATol::default()).unwrap_err();
        assert!(err.to_string().contains("must be finite"));
    }

    #[test]
    fn test_populate_state_rejects_non_finite_dependent_evaluation() {
        let decision_variables = BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(10), crate::DecisionVariable::continuous()),
        ]);
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();
        instance.decision_variable_dependency = crate::assign! {
            10 <- coeff!(f64::MAX) * linear!(1)
        };
        let state = v1::State::from(HashMap::from([(1, f64::MAX)]));

        let err = instance.populate_state(state, ATol::default()).unwrap_err();
        assert!(!err.is::<MissingStateEntries>());
        assert!(!err.is::<UnknownStateEntries>());
        assert!(!err.is::<InconsistentDependentValue>());
        assert!(!err.is::<UnverifiableDependentAssertion>());
        assert!(!err.is::<DecisionVariableError>());
        assert!(err
            .to_string()
            .contains("failed to evaluate dependent variable VariableID(10)"));
        assert!(!err.is::<crate::FunctionEvaluationError>());
    }

    /// Test that named functions can reference fixed, dependent, and irrelevant variables
    #[test]
    fn test_evaluate_named_function_with_fixed_dependent_irrelevant_variables() {
        use crate::{DecisionVariable, NamedFunction, NamedFunctionID};
        use maplit::btreemap;

        // Create decision variables:
        // x1 (id=1): used in objective
        // x2 (id=2): fixed variable (value = 3.0)
        // x3 (id=3): dependent on x4 (x3 = 2 * x4)
        // x4 (id=4): irrelevant (not used in objective/constraints)
        // x5 (id=5): only used in named_functions

        let x1 = DecisionVariable::continuous();
        let x2 = DecisionVariable::continuous();
        let x3 = DecisionVariable::continuous();
        let x4 = DecisionVariable::continuous();
        let x5 = DecisionVariable::continuous();

        let decision_variables = btreemap! {
            VariableID::from(1) => x1,
            VariableID::from(2) => x2,
            VariableID::from(3) => x3,
            VariableID::from(4) => x4,
            VariableID::from(5) => x5,
        };

        // Objective: minimize x1 (only x1 is "active")
        let objective = Function::from(linear!(1));

        // Create instance with dependency: x3 = 2 * x4
        let decision_variable_dependency = crate::AcyclicAssignments::new(vec![(
            VariableID::from(3),
            Function::from(coeff!(2.0) * linear!(4)),
        )])
        .unwrap();

        // Named function: f = x2 + x3 + x4 + x5
        // This references:
        // - x2: fixed variable
        // - x3: dependent variable
        // - x4: irrelevant variable
        // - x5: only used in named function
        let named_function = NamedFunction {
            function: Function::from(
                (((linear!(2) + linear!(3)).unwrap() + linear!(4)).unwrap() + linear!(5)).unwrap(),
            ),
        };

        let named_functions = btreemap! {
            NamedFunctionID::from(1) => named_function,
        };

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(objective)
            .decision_variables(decision_variables)
            .fixed_decision_variable_values(btreemap! {
                VariableID::from(2) => 3.0,
            })
            .active_constraints(BTreeMap::new()) // No constraints
            .named_functions(named_functions)
            .build()
            .unwrap();
        instance.decision_variable_dependency = decision_variable_dependency;

        // Verify the roles: x1 is active, x2 is fixed, x3 is dependent,
        // x4 and x5 should be irrelevant (named_functions do not contribute to "active")
        let usage = instance.decision_variable_usage();
        assert!(usage.active().contains(&VariableID::from(1)));
        assert!(usage.fixed().contains_key(&VariableID::from(2)));
        assert!(usage.dependent().contains(&VariableID::from(3)));
        assert!(usage.irrelevant().contains(&VariableID::from(4)));
        assert!(usage.irrelevant().contains(&VariableID::from(5)));

        // Create state: x1=1.0, x4=2.0, x5=10.0
        // x2 is fixed to 3.0
        // x3 is dependent: x3 = 2 * x4 = 4.0
        let state = v1::State::from(HashMap::from([(1, 1.0), (4, 2.0), (5, 10.0)]));

        let solution = instance.evaluate(&state, ATol::default()).unwrap();

        // Check objective value
        assert_eq!(*solution.objective(), 1.0);

        // Check named function evaluation
        // f = x2 + x3 + x4 + x5 = 3.0 + 4.0 + 2.0 + 10.0 = 19.0
        let evaluated_nf = solution
            .evaluated_named_functions()
            .get(&NamedFunctionID::from(1))
            .unwrap();
        assert_eq!(evaluated_nf.evaluated_value(), 19.0);

        // Check used_decision_variable_ids of the evaluated named function
        // It contains the variable IDs referenced in the named function's expression,
        // which are x2, x3, x4, x5 (dependency substitution is done at the state level,
        // not at the expression level)
        let used_ids = evaluated_nf.used_decision_variable_ids();
        assert!(used_ids.contains(&VariableID::from(2)));
        assert!(used_ids.contains(&VariableID::from(3)));
        assert!(used_ids.contains(&VariableID::from(4)));
        assert!(used_ids.contains(&VariableID::from(5)));
        // x1 is not used in the named function
        assert!(!used_ids.contains(&VariableID::from(1)));
    }

    // === Unit propagation integration tests ===

    #[test]
    fn test_partial_evaluate_special_constraints_validate_state_before_propagation() {
        use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
            ]),
            BTreeMap::new(),
        )
        .unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                OneHotConstraint::new(
                    [VariableID::from(1), VariableID::from(2)]
                        .into_iter()
                        .collect(),
                )
                .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();

        let unknown = instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(99, 0.0), (100, 0.0)])),
                ATol::default(),
            )
            .unwrap_err();
        assert_eq!(
            unknown
                .downcast_ref::<UnknownStateEntries>()
                .map(|error| &error.ids),
            Some(&VariableIDSet::from([
                VariableID::from(99),
                VariableID::from(100),
            ]))
        );

        let non_finite = instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(1, f64::NAN)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(matches!(
            non_finite.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::NonFiniteValue { id, value })
                if *id == VariableID::from(1) && value.is_nan()
        ));

        let inconsistent = instance
            .partial_evaluate(&v1::State::from(HashMap::from([(1, 0.5)])), ATol::default())
            .unwrap_err();
        assert!(matches!(
            inconsistent.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::SubstitutedValueInconsistent { id, .. })
                if *id == VariableID::from(1)
        ));

        assert_eq!(instance.one_hot_constraint_collection.active().len(), 1);
        assert!(instance.fixed_decision_variable_values().is_empty());
    }

    fn sos1_with_member(member: DecisionVariable) -> Instance {
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (1.into(), member),
                (2.into(), crate::DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(
                7.into(),
                crate::Sos1Constraint::new([1.into(), 2.into()].into()).unwrap(),
            )]))
            .build()
            .unwrap()
    }

    #[test]
    fn propagated_zero_outside_domain_reports_conflict_and_preserves_instance() {
        use crate::{InfeasibilityDerivation, InfeasibleDetected, PropagationReason};

        let atol = ATol::new(0.125).unwrap();
        let outside = (*atol).next_up();
        let state = v1::State::from_iter([(2, 1.0)]);
        for member in [
            DecisionVariable::new(Kind::Continuous, Bound::new(outside, 2.0).unwrap(), atol)
                .unwrap(),
            DecisionVariable::new(Kind::Continuous, Bound::new(-2.0, -outside).unwrap(), atol)
                .unwrap(),
            DecisionVariable::new_finite_domain(vec![-1.0, outside]).unwrap(),
            DecisionVariable::new_finite_domain(vec![1.0, 2.0]).unwrap(),
        ] {
            let mut instance = sos1_with_member(member.clone());
            let before = instance.clone();
            let error = instance.partial_evaluate(&state, atol).unwrap_err();
            assert_eq!(instance, before);
            let consumed = instance.into_partial_evaluated(&state, atol).unwrap_err();
            for error in [error, consumed] {
                assert!(!error.is::<DecisionVariableError>());
                assert!(
                    matches!(
                        error.downcast_ref::<InfeasibleDetected>(),
                        Some(InfeasibleDetected::VariableDomain { id, value, variable, atol: tolerance })
                            if *id == 1.into() && *value == 0.0 && *variable == member && *tolerance == atol
                    ),
                    "{error:#}"
                );
                let Some(InfeasibilityDerivation::Propagation { history, .. }) =
                    error.downcast_ref::<InfeasibilityDerivation>()
                else {
                    panic!("missing propagation history: {error:#}");
                };
                assert_eq!(history.len(), 1);
                assert_eq!(history[0].variable_id, 1.into());
                assert_eq!(history[0].value, 0.0);
                assert_eq!(history[0].reason, PropagationReason::Sos1(7.into()));
            }
        }
    }

    #[test]
    fn propagated_zero_respects_tolerance_and_semi_domains() {
        let atol = ATol::new(0.125).unwrap();
        let intervals = [
            (Kind::Continuous, *atol, 2.0),
            (Kind::Continuous, -2.0, -*atol),
            (Kind::SemiContinuous, 1.0, 2.0),
            (Kind::SemiInteger, 1.0, 2.0),
        ]
        .map(|(kind, lower, upper)| {
            DecisionVariable::new(kind, Bound::new(lower, upper).unwrap(), atol).unwrap()
        });
        let finite = DecisionVariable::new_finite_domain(vec![-1.0, *atol]).unwrap();
        for member in intervals.into_iter().chain([finite]) {
            let mut instance = sos1_with_member(member);
            instance
                .partial_evaluate(&v1::State::from_iter([(2, 1.0)]), atol)
                .unwrap();
            assert_eq!(instance.fixed_decision_variable_value(1.into()), Some(0.0));
        }
    }

    #[test]
    fn test_partial_evaluate_rolls_back_changes_before_later_propagation_failure() {
        use crate::{
            DecisionVariable, OneHotConstraint, OneHotConstraintID, Sos1Constraint,
            Sos1ConstraintID,
        };

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::continuous()),
            ]),
            BTreeMap::new(),
        )
        .unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                OneHotConstraint::new(
                    [VariableID::from(1), VariableID::from(2)]
                        .into_iter()
                        .collect(),
                )
                .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();
        instance
            .sos1_constraint_collection
            .insert_active_with_context(
                Sos1ConstraintID::from(1),
                Sos1Constraint::new(
                    [VariableID::from(2), VariableID::from(3)]
                        .into_iter()
                        .collect(),
                )
                .unwrap(),
                crate::ConstraintContext::default(),
            )
            .unwrap();
        let before = instance.clone();

        let error = instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(1, 0.0), (3, 1.0)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<crate::InfeasibleDetected>(),
            Some(crate::InfeasibleDetected::Sos1MultipleNonzero { .. })
        ));
        let crate::InfeasibilityDerivation::Propagation { history, .. } = error
            .downcast_ref::<crate::InfeasibilityDerivation>()
            .unwrap();
        assert!(error.to_string().contains("Sos1ConstraintID(1)"));
        assert_eq!(
            history.as_slice(),
            &[PropagatedFixing {
                variable_id: 2.into(),
                value: 1.0,
                reason: PropagationReason::OneHot(1.into()),
            }]
        );

        assert_eq!(instance, before);
    }

    #[test]
    fn test_partial_evaluate_one_hot_propagation() {
        use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};
        use maplit::btreemap;

        // Binary variables x1, x2, x3 with OneHot{x1, x2, x3}
        let decision_variables = btreemap! {
            VariableID::from(1) => DecisionVariable::binary(),
            VariableID::from(2) => DecisionVariable::binary(),
            VariableID::from(3) => DecisionVariable::binary(),
        };
        let objective = Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap());

        let mut instance = Instance::new(
            Sense::Minimize,
            objective,
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        let oh =
            OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                oh,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        // Fix x2 approximately to 1. Canonicalization precedes OneHot
        // propagation, so x2 is stored as 1 and x1/x3 are fixed to 0.
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(2, 1.0625)]));
        instance.partial_evaluate(&state, atol).unwrap();

        // All three variables should be substituted
        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(1)),
            Some(0.0)
        );
        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(2)),
            Some(1.0)
        );
        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(3)),
            Some(0.0)
        );

        // OneHot constraint should be consumed (moved to inactive)
        assert!(instance.one_hot_constraint_collection.active().is_empty());
        assert_eq!(instance.one_hot_constraint_collection.inactive().len(), 1);
    }

    #[test]
    fn test_partial_evaluate_one_hot_unit_propagation() {
        use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};
        use maplit::btreemap;

        let decision_variables = btreemap! {
            VariableID::from(1) => DecisionVariable::binary(),
            VariableID::from(2) => DecisionVariable::binary(),
            VariableID::from(3) => DecisionVariable::binary(),
        };
        let objective = Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap());

        let mut instance = Instance::new(
            Sense::Minimize,
            objective,
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        let oh =
            OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                oh,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        // Fix x1=0, x2=0 → unit propagation: x3 must be 1
        let state = v1::State::from(HashMap::from([(1, 0.0), (2, 0.0)]));
        instance.partial_evaluate(&state, ATol::default()).unwrap();

        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(3)),
            Some(1.0)
        );
    }

    #[test]
    fn test_partial_evaluate_cascade_one_hot_sos1() {
        use crate::{
            DecisionVariable, OneHotConstraint, OneHotConstraintID, Sos1Constraint,
            Sos1ConstraintID,
        };
        use maplit::btreemap;

        // x1, x2 in OneHot; x2, x3 in SOS1
        // Fix x1=1 → OneHot propagates x2=0 → SOS1 shrinks (x2 removed)
        let decision_variables = btreemap! {
            VariableID::from(1) => DecisionVariable::binary(),
            VariableID::from(2) => DecisionVariable::binary(),
            VariableID::from(3) => DecisionVariable::continuous(),
        };
        let objective = Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap());

        let mut instance = Instance::new(
            Sense::Minimize,
            objective,
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        let oh = OneHotConstraint::new([1, 2].into_iter().map(VariableID::from).collect()).unwrap();
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(1),
                oh,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        let sos1 = Sos1Constraint::new([2, 3].into_iter().map(VariableID::from).collect()).unwrap();
        instance
            .sos1_constraint_collection
            .insert_active_with_context(
                Sos1ConstraintID::from(1),
                sos1,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        // Fix x1=1 → OneHot: x2=0 → SOS1{x2,x3} shrinks to SOS1{x3}
        let state = v1::State::from(HashMap::from([(1, 1.0)]));
        instance.partial_evaluate(&state, ATol::default()).unwrap();

        // x2 should be fixed to 0 by propagation
        assert_eq!(
            instance.fixed_decision_variable_value(VariableID::from(2)),
            Some(0.0)
        );

        // OneHot consumed, SOS1 shrunk to just x3
        assert!(instance.one_hot_constraint_collection.active().is_empty());
        let sos1_active = instance.sos1_constraint_collection.active();
        assert_eq!(sos1_active.len(), 1);
        let remaining_sos1 = sos1_active.values().next().unwrap();
        assert_eq!(remaining_sos1.variables.len(), 1);
        assert!(remaining_sos1.variables.contains(&VariableID::from(3)));
    }

    #[test]
    fn test_partial_evaluate_indicator_promotion() {
        use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
        use maplit::btreemap;

        // x10 (indicator), x1, x2 (function variables)
        let decision_variables = btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(2) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
        };
        let objective = Function::from(linear!(1) + linear!(2));

        let mut indicator_constraints = BTreeMap::new();
        indicator_constraints.insert(
            IndicatorConstraintID::from(100),
            crate::IndicatorConstraint::new(
                VariableID::from(10),
                Equality::LessThanOrEqualToZero,
                Function::from(((linear!(1) + linear!(2)).unwrap() + coeff!(-5.0)).unwrap()),
                crate::IndicatorTriggerValue::One,
            ),
        );

        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(objective)
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(indicator_constraints)
            .build()
            .unwrap();

        let mut instance = instance;

        // Fix x10=1 → indicator promoted to regular constraint via PartialEvaluatePlan
        let state = v1::State::from(HashMap::from([(10, 1.0)]));
        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));
        let consumed = instance
            .clone()
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();
        instance.partial_evaluate(&state, ATol::default()).unwrap();
        assert_eq!(instance, consumed);

        // Indicator constraint should be inactive with reason pointing to the new regular constraint
        assert!(instance.indicator_constraint_collection.active().is_empty());
        assert_eq!(instance.indicator_constraint_collection.inactive().len(), 1);

        // A new regular constraint should be added, and its provenance
        // should reference the original IndicatorConstraintID so that the
        // transformation lineage is preserved.
        assert_eq!(instance.constraint_collection.active().len(), 1);
        let (cid, _promoted) = instance
            .constraint_collection
            .active()
            .iter()
            .next()
            .unwrap();
        assert_eq!(*cid, ConstraintID::from(101));
        let (_inactive_ic, inactive_metadata) = instance
            .indicator_constraint_collection
            .inactive()
            .get(&IndicatorConstraintID::from(100))
            .unwrap();
        assert_eq!(inactive_metadata.reason, "ommx.Instance.partial_evaluate");
        assert!(!inactive_metadata.skip_feasibility_check);
        assert_eq!(
            inactive_metadata
                .parameters
                .get("constraint_id")
                .map(String::as_str),
            Some("101")
        );
        assert_eq!(
            instance.constraint_collection.context().provenance(*cid),
            &[crate::constraint::Provenance::IndicatorConstraint(
                IndicatorConstraintID::from(100)
            )]
        );
    }

    #[test]
    fn test_partial_evaluate_indicator_promotion_uses_canonical_state() {
        use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
        use maplit::btreemap;

        let decision_variables = btreemap! {
            VariableID::from(1) => DecisionVariable::integer(),
            VariableID::from(10) => DecisionVariable::binary(),
        };
        let scaled_x = (coeff!(1_000_000.0) * linear!(1)).unwrap();
        let inner_function = Function::from((scaled_x + coeff!(-2_000_000.0)).unwrap());
        let indicator_id = IndicatorConstraintID::from(100);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(
                indicator_id,
                crate::IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    inner_function,
                    crate::IndicatorTriggerValue::One,
                ),
            )]))
            .build()
            .unwrap();
        let atol = ATol::new(0.125).unwrap();
        let state = v1::State::from(HashMap::from([(1, 2.0625), (10, 1.0625)]));

        let direct = instance.evaluate(&state, atol).unwrap();
        assert_eq!(direct.state().entries.get(&1), Some(&2.0));
        assert_eq!(direct.state().entries.get(&10), Some(&1.0));
        assert_eq!(
            direct
                .evaluated_indicator_constraints()
                .get(&indicator_id)
                .unwrap()
                .stage
                .evaluated_value,
            0.0
        );
        assert!(direct.feasible_constraints());

        let mut rewritten = instance.clone();
        rewritten.partial_evaluate(&state, atol).unwrap();
        let promoted_id = *rewritten
            .constraint_collection
            .active()
            .keys()
            .next()
            .unwrap();
        let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();

        assert_eq!(rewritten_solution.state(), direct.state());
        assert_eq!(rewritten_solution.objective(), direct.objective());
        assert_eq!(
            rewritten_solution
                .evaluated_constraints()
                .get(&promoted_id)
                .unwrap()
                .stage
                .evaluated_value,
            0.0
        );
        assert!(rewritten_solution.feasible_constraints());
    }

    #[test]
    fn test_partial_evaluate_indicator_inactive() {
        use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
        use maplit::btreemap;

        let decision_variables = btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
        };
        let objective = Function::from(linear!(1));

        let mut indicator_constraints = BTreeMap::new();
        indicator_constraints.insert(
            IndicatorConstraintID::from(1),
            crate::IndicatorConstraint::new(
                VariableID::from(10),
                Equality::LessThanOrEqualToZero,
                Function::from(linear!(1) + coeff!(-5.0)),
                crate::IndicatorTriggerValue::One,
            ),
        );

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(objective)
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(indicator_constraints)
            .build()
            .unwrap();

        // Fix x10=0 → indicator inactive (vacuously satisfied)
        let state = v1::State::from(HashMap::from([(10, 0.0)]));
        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));
        let consumed = instance
            .clone()
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();
        instance.partial_evaluate(&state, ATol::default()).unwrap();
        assert_eq!(instance, consumed);

        assert!(instance.indicator_constraint_collection.active().is_empty());
        assert_eq!(instance.indicator_constraint_collection.inactive().len(), 1);
        let (_inactive_ic, inactive_metadata) = instance
            .indicator_constraint_collection
            .inactive()
            .get(&IndicatorConstraintID::from(1))
            .unwrap();
        assert_eq!(inactive_metadata.reason, "ommx.Instance.partial_evaluate");
        assert!(inactive_metadata.parameters.is_empty());
        // No new regular constraint should be added
        assert!(instance.constraint_collection.active().is_empty());
    }

    #[test]
    fn test_partial_evaluate_indicator_plan_both_trigger_values_and_body_fixing() {
        use crate::{
            constraint::{Equality, Provenance},
            DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue, ModelingLabel,
        };
        use maplit::btreemap;

        for trigger_value in [IndicatorTriggerValue::One, IndicatorTriggerValue::Zero] {
            for equality in [Equality::LessThanOrEqualToZero, Equality::EqualToZero] {
                let indicator_id = IndicatorConstraintID::from(50);
                // Body references x1, x2, and the indicator variable x10 itself:
                // 2*x1 + x2 + 3*x10 - 5 {<=, ==} 0
                let body = Function::from(
                    (((((coeff!(2.0) * linear!(1)).unwrap() + linear!(2)).unwrap())
                        + (coeff!(3.0) * linear!(10)).unwrap())
                    .unwrap()
                        + coeff!(-5.0))
                    .unwrap(),
                );
                let mut instance = Instance::builder()
                    .sense(Sense::Minimize)
                    .objective(Function::from(linear!(2)))
                    .decision_variables(btreemap! {
                        VariableID::from(1) => DecisionVariable::continuous(),
                        VariableID::from(2) => DecisionVariable::continuous(),
                        VariableID::from(10) => DecisionVariable::binary(),
                    })
                    .active_constraints(BTreeMap::new())
                    .active_indicator_constraints(BTreeMap::from([(
                        indicator_id,
                        IndicatorConstraint::new(
                            VariableID::from(10),
                            equality,
                            body.clone(),
                            trigger_value,
                        ),
                    )]))
                    .build()
                    .unwrap();
                let label = ModelingLabel {
                    name: Some("cap".to_string()),
                    subscripts: vec![1, 2],
                    parameters: [("kind".to_string(), "flow".to_string())]
                        .into_iter()
                        .collect(),
                    description: Some("capacity bound".to_string()),
                };
                instance
                    .set_indicator_constraint_context(
                        indicator_id,
                        crate::ConstraintContext {
                            label: label.clone(),
                            provenance: vec![],
                        },
                    )
                    .unwrap();

                let on_value = f64::from(u8::from(trigger_value));
                let off_value = 1.0 - on_value;

                // Triggered: x10 fixed to trigger_value AND x1 fixed to 1.5 simultaneously.
                let on_state = v1::State::from(HashMap::from([(10, on_value), (1, 1.5)]));
                assert!(matches!(
                    PartialEvaluatePlan::prepare(&instance, &on_state, ATol::default()).unwrap(),
                    Some(PartialEvaluatePlan::Replacement { .. })
                ));
                let mut promoted = instance.clone();
                promoted
                    .partial_evaluate(&on_state, ATol::default())
                    .unwrap();
                let promoted_consumed = instance
                    .clone()
                    .into_partial_evaluated(&on_state, ATol::default())
                    .unwrap();
                assert_eq!(promoted, promoted_consumed);

                assert!(promoted.indicator_constraint_collection.active().is_empty());
                let (inactive_ic, inactive_meta) = promoted
                    .indicator_constraint_collection
                    .inactive()
                    .get(&indicator_id)
                    .unwrap();
                assert_eq!(inactive_ic.trigger_value, trigger_value);
                assert_eq!(inactive_ic.function(), &body);
                assert_eq!(inactive_meta.reason, "ommx.Instance.partial_evaluate");
                let new_id = ConstraintID::from(51);
                assert_eq!(
                    inactive_meta
                        .parameters
                        .get("constraint_id")
                        .map(String::as_str),
                    Some("51")
                );

                let regular = promoted
                    .constraint_collection
                    .active()
                    .get(&new_id)
                    .expect("promoted regular constraint must exist under new ID");
                assert_eq!(regular.equality, equality);
                assert_eq!(
                    regular.required_ids(),
                    VariableIDSet::from([VariableID::from(2)])
                );
                let regular_ctx = promoted.constraint_collection.context().collect_for(new_id);
                assert_eq!(regular_ctx.label, label);
                assert_eq!(
                    regular_ctx.provenance,
                    vec![Provenance::IndicatorConstraint(indicator_id)]
                );

                // Verify evaluation equivalence against the original instance.
                for x2 in [-5.0, 2.0 - 3.0 * on_value, 10.0] {
                    let direct = instance
                        .evaluate(
                            &v1::State::from(HashMap::from([(10, on_value), (1, 1.5), (2, x2)])),
                            ATol::default(),
                        )
                        .unwrap();
                    let actual = promoted
                        .evaluate(&v1::State::from(HashMap::from([(2, x2)])), ATol::default())
                        .unwrap();
                    assert_eq!(actual.feasible(), direct.feasible());
                    assert_eq!(actual.feasible_relaxed(), direct.feasible());
                    assert_eq!(actual.objective(), direct.objective());
                    assert_eq!(actual.state(), direct.state());
                }

                // Non-triggered: x10 fixed to 1 - trigger_value AND x1 fixed to 1.5.
                let off_state = v1::State::from(HashMap::from([(10, off_value), (1, 1.5)]));
                assert!(matches!(
                    PartialEvaluatePlan::prepare(&instance, &off_state, ATol::default()).unwrap(),
                    Some(PartialEvaluatePlan::Replacement { .. })
                ));
                let mut deactivated = instance.clone();
                deactivated
                    .partial_evaluate(&off_state, ATol::default())
                    .unwrap();
                let deactivated_consumed = instance
                    .clone()
                    .into_partial_evaluated(&off_state, ATol::default())
                    .unwrap();
                assert_eq!(deactivated, deactivated_consumed);

                assert!(deactivated
                    .indicator_constraint_collection
                    .active()
                    .is_empty());
                assert!(deactivated.constraint_collection.active().is_empty());
                let (inactive_ic, inactive_meta) = deactivated
                    .indicator_constraint_collection
                    .inactive()
                    .get(&indicator_id)
                    .unwrap();
                assert_eq!(inactive_ic.trigger_value, trigger_value);
                assert_eq!(inactive_ic.function(), &body);
                assert_eq!(inactive_meta.reason, "ommx.Instance.partial_evaluate");
                assert!(inactive_meta.parameters.is_empty());

                let actual = deactivated
                    .evaluate(
                        &v1::State::from(HashMap::from([(2, 100.0)])),
                        ATol::default(),
                    )
                    .unwrap();
                assert!(actual.feasible());
                assert!(actual.feasible_relaxed());
            }
        }
    }

    #[test]
    fn test_partial_evaluate_indicator_plan_body_only_keeps_indicator_active() {
        use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
        use maplit::btreemap;

        let changed_id = IndicatorConstraintID::from(10);
        let unchanged_id = IndicatorConstraintID::from(20);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(2)))
            .decision_variables(btreemap! {
                VariableID::from(1) => DecisionVariable::continuous(),
                VariableID::from(2) => DecisionVariable::continuous(),
                VariableID::from(3) => DecisionVariable::continuous(),
                VariableID::from(10) => DecisionVariable::binary(),
                VariableID::from(11) => DecisionVariable::binary(),
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([
                (
                    changed_id,
                    IndicatorConstraint::new(
                        VariableID::from(10),
                        Equality::LessThanOrEqualToZero,
                        Function::from((linear!(1) + linear!(2)).unwrap()),
                        crate::IndicatorTriggerValue::One,
                    ),
                ),
                (
                    unchanged_id,
                    IndicatorConstraint::new(
                        VariableID::from(11),
                        Equality::EqualToZero,
                        Function::from(linear!(3)),
                        crate::IndicatorTriggerValue::Zero,
                    ),
                ),
            ]))
            .build()
            .unwrap();

        let state = v1::State::from(HashMap::from([(1, 4.0)]));
        let Some(PartialEvaluatePlan::Replacement {
            active_indicator_replacements,
            indicator_deactivations,
            promoted_constraints,
            ..
        }) = PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap()
        else {
            panic!("indicator-only shape must use PartialEvaluatePlan::Replacement");
        };
        assert_eq!(
            active_indicator_replacements
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![changed_id]
        );
        assert!(indicator_deactivations.is_empty());
        assert!(promoted_constraints.is_empty());

        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, ATol::default()).unwrap();
        let consumed = instance
            .clone()
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();
        assert_eq!(borrowed, consumed);

        assert!(borrowed.constraint_collection.active().is_empty());
        assert!(borrowed
            .indicator_constraint_collection
            .inactive()
            .is_empty());
        let updated = borrowed
            .indicator_constraint_collection
            .active()
            .get(&changed_id)
            .unwrap();
        assert_eq!(updated.indicator_variable, VariableID::from(10));
        assert_eq!(
            updated.function().required_ids(),
            VariableIDSet::from([VariableID::from(2)])
        );
        assert_eq!(
            borrowed
                .indicator_constraint_collection
                .active()
                .get(&unchanged_id),
            instance
                .indicator_constraint_collection
                .active()
                .get(&unchanged_id)
        );
    }

    #[test]
    fn test_partial_evaluate_indicator_plan_mixed_batch_allocates_sequential_ids() {
        use crate::{
            constraint::{Equality, Provenance},
            DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue,
        };
        use maplit::btreemap;

        let id_promote_1 = IndicatorConstraintID::from(10);
        let id_deactivate = IndicatorConstraintID::from(20);
        let id_body_only = IndicatorConstraintID::from(30);
        let id_promote_2 = IndicatorConstraintID::from(40);
        let id_unchanged = IndicatorConstraintID::from(50);

        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from((linear!(1) + linear!(2)).unwrap()))
            .decision_variables(btreemap! {
                VariableID::from(1) => DecisionVariable::continuous(),
                VariableID::from(2) => DecisionVariable::continuous(),
                VariableID::from(3) => DecisionVariable::continuous(),
                VariableID::from(10) => DecisionVariable::binary(),
                VariableID::from(11) => DecisionVariable::binary(),
                VariableID::from(12) => DecisionVariable::binary(),
                VariableID::from(13) => DecisionVariable::binary(),
                VariableID::from(14) => DecisionVariable::binary(),
            })
            .active_constraints(BTreeMap::from([(
                ConstraintID::from(5),
                Constraint::less_than_or_equal_to_zero(Function::from(
                    (linear!(1) + linear!(2)).unwrap(),
                )),
            )]))
            .active_indicator_constraints(BTreeMap::from([
                (
                    id_promote_1,
                    IndicatorConstraint::new(
                        VariableID::from(10),
                        Equality::LessThanOrEqualToZero,
                        Function::from((linear!(1) + linear!(2)).unwrap()),
                        IndicatorTriggerValue::One,
                    ),
                ),
                (
                    id_deactivate,
                    IndicatorConstraint::new(
                        VariableID::from(11),
                        Equality::LessThanOrEqualToZero,
                        Function::from(linear!(2)),
                        IndicatorTriggerValue::Zero,
                    ),
                ),
                (
                    id_body_only,
                    IndicatorConstraint::new(
                        VariableID::from(12),
                        Equality::EqualToZero,
                        Function::from((linear!(1) + linear!(3)).unwrap()),
                        IndicatorTriggerValue::One,
                    ),
                ),
                (
                    id_promote_2,
                    IndicatorConstraint::new(
                        VariableID::from(13),
                        Equality::EqualToZero,
                        Function::from((linear!(1) + linear!(3)).unwrap()),
                        IndicatorTriggerValue::Zero,
                    ),
                ),
                (
                    id_unchanged,
                    IndicatorConstraint::new(
                        VariableID::from(14),
                        Equality::LessThanOrEqualToZero,
                        Function::from(linear!(3)),
                        IndicatorTriggerValue::One,
                    ),
                ),
            ]))
            .build()
            .unwrap();

        let state = v1::State::from(HashMap::from([
            (1, 2.0),
            (10, 1.0), // triggers id_promote_1
            (11, 1.0), // deactivates id_deactivate (trigger=Zero)
            (13, 0.0), // triggers id_promote_2 (trigger=Zero)
        ]));
        assert!(matches!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
            Some(PartialEvaluatePlan::Replacement { .. })
        ));

        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, ATol::default()).unwrap();
        let consumed = instance
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();
        assert_eq!(borrowed, consumed);

        // Promoted IDs start after max existing constraint number (50): 51 and 52.
        assert_eq!(
            borrowed
                .constraint_collection
                .active()
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![
                ConstraintID::from(5),
                ConstraintID::from(51),
                ConstraintID::from(52),
            ]
        );
        assert_eq!(
            borrowed
                .indicator_constraint_collection
                .active()
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![id_body_only, id_unchanged]
        );
        assert_eq!(
            borrowed
                .indicator_constraint_collection
                .inactive()
                .get(&id_promote_1)
                .unwrap()
                .1
                .parameters
                .get("constraint_id")
                .map(String::as_str),
            Some("51")
        );
        assert_eq!(
            borrowed
                .indicator_constraint_collection
                .inactive()
                .get(&id_promote_2)
                .unwrap()
                .1
                .parameters
                .get("constraint_id")
                .map(String::as_str),
            Some("52")
        );
        assert!(borrowed
            .indicator_constraint_collection
            .inactive()
            .get(&id_deactivate)
            .unwrap()
            .1
            .parameters
            .is_empty());
        assert_eq!(
            borrowed
                .constraint_collection
                .context()
                .provenance(ConstraintID::from(51)),
            &[Provenance::IndicatorConstraint(id_promote_1)]
        );
        assert_eq!(
            borrowed
                .constraint_collection
                .context()
                .provenance(ConstraintID::from(52)),
            &[Provenance::IndicatorConstraint(id_promote_2)]
        );
    }

    #[test]
    fn test_partial_evaluate_indicator_plan_errors_leave_instance_unchanged() {
        use crate::{
            constraint::Equality, DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue,
        };
        use maplit::btreemap;

        // 1. Body coefficient overflow when indicator is triggered AND when indicator is free.
        let mut overflow_instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! {
                VariableID::from(1) => DecisionVariable::continuous(),
                VariableID::from(10) => DecisionVariable::binary(),
                VariableID::from(11) => DecisionVariable::binary(),
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([
                (
                    IndicatorConstraintID::from(1),
                    IndicatorConstraint::new(
                        VariableID::from(10),
                        Equality::LessThanOrEqualToZero,
                        Function::from(linear!(1)),
                        IndicatorTriggerValue::One,
                    ),
                ),
                (
                    IndicatorConstraintID::from(2),
                    IndicatorConstraint::new(
                        VariableID::from(11),
                        Equality::LessThanOrEqualToZero,
                        Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()),
                        IndicatorTriggerValue::One,
                    ),
                ),
            ]))
            .build()
            .unwrap();
        let before = overflow_instance.clone();

        // Trigger both indicators while x1 causes overflow in the second indicator's body.
        let err = overflow_instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(10, 1.0), (11, 1.0), (1, f64::MAX)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(
            err.to_string().contains("finite"),
            "unexpected error: {err}"
        );
        assert_eq!(overflow_instance, before);

        // Leave second indicator free while x1 causes overflow in its body.
        let err = overflow_instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(10, 1.0), (1, f64::MAX)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(
            err.to_string().contains("finite"),
            "unexpected error: {err}"
        );
        assert_eq!(overflow_instance, before);

        // Invalid binary value for indicator preserves DecisionVariableError signal atomically.
        let err = overflow_instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(10, 0.5)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(matches!(
            err.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::SubstitutedValueInconsistent { id, .. })
                if *id == VariableID::from(10)
        ));
        assert_eq!(overflow_instance, before);

        // 2. Constraint ID exhaustion during indicator promotion leaves instance untouched.
        let mut max_id_instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! {
                VariableID::from(1) => DecisionVariable::continuous(),
                VariableID::from(10) => DecisionVariable::binary(),
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(
                IndicatorConstraintID::from(u64::MAX),
                IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    Function::from(linear!(1)),
                    IndicatorTriggerValue::One,
                ),
            )]))
            .build()
            .unwrap();
        let before_max = max_id_instance.clone();
        let err = max_id_instance
            .partial_evaluate(
                &v1::State::from(HashMap::from([(10, 1.0)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(
            err.to_string().contains("Cannot allocate"),
            "unexpected error: {err}"
        );
        assert_eq!(max_id_instance, before_max);
    }

    #[test]
    fn test_partial_evaluate_one_hot_propagating_indicator_records_constraint_id() {
        use crate::{
            constraint::{Equality, Provenance},
            DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue, OneHotConstraint,
            OneHotConstraintID,
        };
        use maplit::btreemap;

        let indicator_id = IndicatorConstraintID::from(10);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(btreemap! {
                VariableID::from(1) => DecisionVariable::continuous(),
                VariableID::from(10) => DecisionVariable::binary(),
                VariableID::from(11) => DecisionVariable::binary(),
            })
            .active_constraints(BTreeMap::new())
            .active_one_hot_constraints(BTreeMap::from([(
                OneHotConstraintID::from(1),
                OneHotConstraint::new([VariableID::from(10), VariableID::from(11)].into()).unwrap(),
            )]))
            .active_indicator_constraints(BTreeMap::from([(
                indicator_id,
                IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    Function::from(linear!(1) + coeff!(-5.0)),
                    IndicatorTriggerValue::One,
                ),
            )]))
            .build()
            .unwrap();

        // Fix x11=0 → OneHot propagates x10=1 → IndicatorConstraint(10) promoted to Constraint(11).
        let state = v1::State::from(HashMap::from([(11, 0.0)]));
        assert!(
            PartialEvaluatePlan::prepare(&instance, &state, ATol::default())
                .unwrap()
                .is_none()
        );

        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, ATol::default()).unwrap();
        let consumed = instance
            .into_partial_evaluated(&state, ATol::default())
            .unwrap();
        assert_eq!(borrowed, consumed);

        let promoted_id = ConstraintID::from(11);
        assert!(borrowed
            .constraint_collection
            .active()
            .contains_key(&promoted_id));
        let (_inactive_ic, inactive_meta) = borrowed
            .indicator_constraint_collection
            .inactive()
            .get(&indicator_id)
            .unwrap();
        assert_eq!(inactive_meta.reason, "ommx.Instance.partial_evaluate");
        assert_eq!(
            inactive_meta
                .parameters
                .get("constraint_id")
                .map(String::as_str),
            Some("11")
        );
        assert_eq!(
            borrowed
                .constraint_collection
                .context()
                .provenance(promoted_id),
            &[Provenance::IndicatorConstraint(indicator_id)]
        );
    }
}
