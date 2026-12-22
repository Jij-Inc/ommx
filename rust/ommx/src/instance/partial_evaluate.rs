//! Partial evaluation owns the transaction, variable fixings and substitution.
//! It delegates fixed-point inference to the Instance propagation module.
mod plan;
#[cfg(test)]
mod properties;
#[cfg(test)]
mod tests;

use self::plan::PartialEvaluatePlan;
use super::{
    evaluate::{
        canonicalize_state_value, canonicalize_supplied_state_values,
        dependent_function_evaluation_error, ensure_state_value_is_finite, values_are_consistent,
    },
    propagation::{partial_evaluate_inactive_metadata, Propagation},
    Instance,
};
use crate::{
    constraint::InactiveConstraintMetadata, indicator_constraint::IndicatorPartialEvaluateOutcome,
    v1, ATol, AcyclicAssignments, Constraint, ConstraintID, DecisionVariableError, Evaluate,
    InconsistentDependentValue, IndicatorConstraint, IndicatorConstraintID, InfeasibleDetected,
    PropagationDiagnostic, Result, UnknownStateEntries, UnverifiableDependentAssertion, VariableID,
    VariableIDSet,
};
use std::collections::BTreeMap;

/// Keep the first result of highest priority across active rows.
/// A violated constant rules out every completion even if another residual
/// is undefined. Substitution errors bypass this fold and return immediately.
enum ConstantCheck {
    NoError,
    EvaluationError(crate::Error),
    Infeasible(crate::Error),
}

impl ConstantCheck {
    fn fold_row(
        &mut self,
        row: &crate::Constraint,
        atol: ATol,
        report: impl FnOnce(InfeasibleDetected) -> crate::Error,
    ) {
        if matches!(self, Self::Infeasible(_)) {
            return;
        }
        match row.constant_conflict(atol) {
            Ok(Some(reason)) => *self = Self::Infeasible(report(reason)),
            Err(error) if matches!(self, Self::NoError) => *self = Self::EvaluationError(error),
            Ok(None) | Err(_) => {}
        }
    }

    fn into_result(self) -> Result<()> {
        match self {
            Self::NoError => Ok(()),
            Self::EvaluationError(error) | Self::Infeasible(error) => Err(error),
        }
    }
}

/// Indicators cannot derive fixings. Both paths substitute their bodies once,
/// after all fixings are known, and check promoted rows before allocating IDs.
struct IndicatorPlan {
    replacements: BTreeMap<IndicatorConstraintID, IndicatorConstraint>,
    deactivations: BTreeMap<IndicatorConstraintID, InactiveConstraintMetadata>,
    promotions: Vec<(IndicatorConstraintID, ConstraintID, Constraint)>,
}

impl IndicatorPlan {
    fn prepare(
        instance: &Instance,
        state: &v1::State,
        atol: ATol,
        check: &mut ConstantCheck,
        report: impl Fn(IndicatorConstraintID, &IndicatorConstraint, InfeasibleDetected) -> crate::Error,
    ) -> Result<Self> {
        let mut replacements = BTreeMap::new();
        let mut deactivations = BTreeMap::new();
        let mut pending_promotions = Vec::new();
        for (&id, indicator) in instance.indicator_constraint_collection.active() {
            match indicator.plan_partial_evaluate(state, atol)? {
                IndicatorPartialEvaluateOutcome::Unchanged => {}
                IndicatorPartialEvaluateOutcome::ReplaceBody(replacement) => {
                    replacements.insert(id, replacement);
                }
                IndicatorPartialEvaluateOutcome::Deactivate => {
                    deactivations.insert(id, partial_evaluate_inactive_metadata());
                }
                IndicatorPartialEvaluateOutcome::PromoteToRegular(constraint) => {
                    check.fold_row(&constraint, atol, |reason| report(id, indicator, reason));
                    pending_promotions.push((id, constraint));
                }
            }
        }

        instance.ensure_constraint_id_capacity(pending_promotions.len())?;
        let mut promotions = Vec::with_capacity(pending_promotions.len());
        if !pending_promotions.is_empty() {
            let first_new_id = instance.maximum_constraint_number().map_or(0, |id| id + 1);
            for (offset, (indicator_id, constraint)) in pending_promotions.into_iter().enumerate() {
                let new_id = ConstraintID::from(first_new_id + offset as u64);
                let mut metadata = partial_evaluate_inactive_metadata();
                metadata
                    .parameters
                    .insert("constraint_id".into(), new_id.into_inner().to_string());
                deactivations.insert(indicator_id, metadata);
                promotions.push((indicator_id, new_id, constraint));
            }
        }

        Ok(Self {
            replacements,
            deactivations,
            promotions,
        })
    }

    fn commit(self, instance: &mut Instance) {
        instance
            .indicator_constraint_collection
            .replace_active_rows(self.replacements)
            .expect("partial-evaluate plan prepared replacements from active indicator IDs");
        instance
            .indicator_constraint_collection
            .move_active_rows_to_inactive_with_reasons(self.deactivations)
            .expect("partial-evaluate plan prepared deactivations from active indicator IDs");
        for (indicator_id, new_id, constraint) in self.promotions {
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
                .expect("partial-evaluate plan pre-allocated fresh regular constraint IDs");
        }
    }
}

/// The borrowed entry point only commits after all fallible work succeeds.
pub fn apply(instance: &mut Instance, state: &v1::State, atol: ATol) -> Result<()> {
    if let Some(plan) = PartialEvaluatePlan::prepare(instance, state, atol)? {
        plan.commit(instance, atol);
        return Ok(());
    }

    // Commit only after the consuming operation succeeds on the rollback copy.
    *instance = instance.clone().into_partial_evaluated(state, atol)?;
    Ok(())
}

/// Validate caller-supplied fixings before deriving any additional values.
/// Both execution paths substitute the same canonical coordinates.
fn prepare_state(instance: &Instance, state: &v1::State, atol: ATol) -> Result<v1::State> {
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
    let mut prepared = state.clone();
    canonicalize_supplied_state_values(instance, &mut prepared, atol);
    Ok(prepared)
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

fn fixed_values_state(fixed_values: &BTreeMap<VariableID, f64>) -> v1::State {
    v1::State::from(
        fixed_values
            .iter()
            .map(|(id, value)| (id.into_inner(), *value))
            .collect::<std::collections::HashMap<_, _>>(),
    )
}

impl Instance {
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
    /// A [`crate::PropagationTrace`] owns the premises and conclusions of
    /// each applied rule, including members pruned in earlier rounds.
    pub fn into_partial_evaluated(self, state: &v1::State, atol: ATol) -> Result<Self> {
        self.into_partial_evaluated_after(&[], state, atol)
    }

    /// `prior` are the steps that derived values in `state` from this instance.
    /// They come first in the trace of an infeasibility.
    pub(super) fn into_partial_evaluated_after(
        mut self,
        prior: &[PropagationDiagnostic],
        state: &v1::State,
        atol: ATol,
    ) -> Result<Self> {
        if let Some(plan) = PartialEvaluatePlan::prepare_fixed_values_only(&self, state, atol)? {
            plan.commit(&mut self, atol);
            return Ok(self);
        }

        let expanded = prepare_state(&self, state, atol)?;
        let propagation = Propagation::run(&mut self, prior, state, expanded, atol)?;

        // Store fixed values in the decision-variable table. Values for
        // dependent keys are consistency assertions checked during dependency
        // normalization below; they are not direct writes to fixed values.
        let mut dependent_assertions = BTreeMap::new();
        let mut rejected: Option<(VariableID, f64)> = None;
        for (id, value) in &propagation.expanded().entries {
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
            return Err(propagation.variable_domain_error(&self, id, value, atol));
        }
        let normalized_state = self.normalize_constant_dependencies(dependent_assertions, atol)?;

        // Regular partial evaluation with normalized fixed values.
        self.objective.partial_evaluate(&normalized_state, atol)?;
        let mut check = ConstantCheck::NoError;
        // Inspect the residual while its original row is still available.
        // A later substitution failure still takes precedence over these checks.
        let rows = std::mem::take(&mut self.constraint_collection).substitute_active_rows(
            &normalized_state,
            atol,
            |id, original, residual| {
                check.fold_row(residual, atol, |reason| {
                    propagation.constraint_error(&self, id, original, reason)
                });
            },
        )?;
        self.constraint_collection = rows;

        // Promoted rows already contain the final substitutions. Insert them
        // after regular rows so they never pass through substitution twice.
        let indicators = IndicatorPlan::prepare(
            &self,
            &normalized_state,
            atol,
            &mut check,
            |id, original, reason| propagation.constraint_error(&self, id, original, reason),
        )?;
        check.into_result()?;
        indicators.commit(&mut self);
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

        Ok(self)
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
