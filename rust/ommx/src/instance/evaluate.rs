//! State population and evaluation of candidate states and samples.
mod collections;
#[cfg(test)]
mod tests;

use super::*;
use crate::{
    ATol, DecisionVariableError, InconsistentDependentValue, Kind, MissingStateEntries, Result,
    UnknownStateEntries,
};

pub fn ensure_state_value_is_finite(var_id: u64, value: f64) -> Result<()> {
    if !value.is_finite() {
        return Err(DecisionVariableError::NonFiniteValue {
            id: var_id.into(),
            value,
        }
        .into());
    }
    Ok(())
}

pub fn dependent_function_evaluation_error(id: VariableID, error: crate::Error) -> crate::Error {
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

pub fn values_are_consistent(left: f64, right: f64, atol: ATol) -> bool {
    left.is_finite() && right.is_finite() && atol.approx_eq(left, right)
}

/// Canonicalize a finite state value only when it represents the variable's
/// discrete kind under the caller's tolerance.
///
/// Values outside the discrete tolerance remain unchanged so evaluation can
/// return an infeasible [`Solution`](crate::Solution) instead of rejecting
/// solver output. Bound feasibility remains a separate concern. Continuous and
/// semi-continuous values are never rounded.
pub fn canonicalize_state_value(
    decision_variable: &DecisionVariable,
    value: f64,
    atol: ATol,
) -> f64 {
    decision_variable
        .kind()
        .canonical_discrete_value(value, atol)
        .unwrap_or(value)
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

        canonicalize_supplied_state_values(self.instance, &mut state, atol);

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

/// Select the Instance-owned representation of already-validated supplied
/// state entries.
///
/// Existing fixed values remain authoritative, dependent values remain raw
/// consistency assertions, and all other coordinates use their kind-owned
/// discrete canonicalization rule. Callers must validate state IDs, numeric
/// values, and fixed-value assertions before invoking this helper.
pub fn canonicalize_supplied_state_values(instance: &Instance, state: &mut v1::State, atol: ATol) {
    for (&raw_id, value) in &mut state.entries {
        let id = VariableID::from(raw_id);
        if let Some(fixed_value) = instance.decision_variables.fixed_value(id) {
            *value = fixed_value;
            continue;
        }
        if instance.decision_variable_dependency.get(&id).is_some() {
            continue;
        }
        let decision_variable = instance
            .decision_variables
            .get(&id)
            .expect("state variable IDs were validated before canonicalization");
        *value = canonicalize_state_value(decision_variable, *value, atol);
    }
}

impl Instance {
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
    /// The same error downcasts to [`crate::InfeasibilityLocation`], which identifies
    /// the row or variable.
    /// During the final check of constant rows, a violation takes precedence
    /// over an undefined residual in another row, regardless of row order.
    /// Earlier failures, including invalid inputs and arithmetic errors during
    /// substitution, stop the operation before this check. Any error
    /// leaves the instance unchanged. Success does not imply feasibility.
    /// Inspect the trace in [`crate::InfeasibilityDerivation::Propagation`] for
    /// the rule applications and their simultaneous fixings. Use
    /// [`crate::PropagationTrace::explain`] to render the complete explanation.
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
        super::partial_evaluate::apply(self, state, atol)
    }

    /// Input IDs required before [`Instance::populate_state`] fills in the
    /// remaining values for evaluation.
    fn required_ids(&self) -> VariableIDSet {
        self.active_decision_variable_ids()
    }
}
