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
    propagation::{Propagation, Replay},
    Instance,
};
use crate::{
    v1, ATol, AcyclicAssignments, DecisionVariableError, Evaluate, InconsistentDependentValue,
    InfeasibleDetected, Result, UnknownStateEntries, UnverifiableDependentAssertion, VariableID,
    VariableIDSet,
};
use std::collections::BTreeMap;

/// One violated constant rules out every completion, even if a different
/// residual is undefined. Only defer errors from checking closed rows.
/// Substitution itself must succeed before the result can be reported.
#[derive(Default)]
struct ConstantChecks {
    conflict: Option<crate::Error>,
    evaluation_error: Option<crate::Error>,
}

impl ConstantChecks {
    fn check(
        &mut self,
        row: &crate::Constraint,
        atol: ATol,
        report: impl FnOnce(InfeasibleDetected) -> crate::Error,
    ) {
        if self.conflict.is_some() {
            return;
        }
        match row.constant_conflict(atol) {
            Ok(Some(reason)) => self.conflict = Some(report(reason)),
            Ok(None) => {}
            Err(error) => {
                self.evaluation_error.get_or_insert(error);
            }
        }
    }

    fn finish(self) -> Result<()> {
        self.conflict.or(self.evaluation_error).map_or(Ok(()), Err)
    }
}

/// The borrowed entry point only commits after all fallible work succeeds.
pub fn apply(instance: &mut Instance, state: &v1::State, atol: ATol) -> Result<()> {
    if let Some(plan) = PartialEvaluatePlan::prepare(instance, state, atol)? {
        plan.commit(instance, atol);
        return Ok(());
    }

    // Propagation consumes rows and must run on a rollback copy.
    let mut working = instance.clone();
    working.partial_evaluate_fallback_in_place(state, atol, Some(instance))?;
    // All operations succeeded; commit changes atomically.
    *instance = working;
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
    /// each applied rule as it ran, including rows simplified in earlier rounds.
    /// The original text of a substituted regular row may no longer be available.
    pub fn into_partial_evaluated(mut self, state: &v1::State, atol: ATol) -> Result<Self> {
        self.partial_evaluate_in_place(state, atol)?;
        Ok(self)
    }

    fn partial_evaluate_in_place(&mut self, state: &v1::State, atol: ATol) -> Result<()> {
        if let Some(plan) = PartialEvaluatePlan::prepare_fixed_values_only(self, state, atol)? {
            plan.commit(self, atol);
            return Ok(());
        }

        self.partial_evaluate_fallback_in_place(state, atol, None)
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
        let expanded = prepare_state(self, state, atol)?;
        let propagation = Propagation::run(self, state, expanded, atol, source)?;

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
            let variable = self.decision_variables.get(&id).expect("checked above");
            let conflict = InfeasibleDetected::VariableDomain {
                id,
                value,
                variable: variable.clone(),
                atol,
            };
            return Err(propagation.with_context(
                conflict.into(),
                id,
                Replay::new(self, state, source),
                None,
            ));
        }
        let normalized_state = self.normalize_constant_dependencies(dependent_assertions, atol)?;

        // Regular partial evaluation with normalized fixed values.
        // Special constraint collections are already handled by propagation — not called again.
        self.objective.partial_evaluate(&normalized_state, atol)?;
        self.constraint_collection
            .partial_evaluate(&normalized_state, atol)?;
        let mut checks = ConstantChecks::default();
        for (&id, row) in self.constraint_collection.active() {
            checks.check(row, atol, |reason| {
                propagation.constraint_error(id, reason, Replay::new(self, state, source))
            });
        }
        checks.finish()?;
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
