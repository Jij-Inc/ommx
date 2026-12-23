//! Stage all fallible work before committing a partial evaluation that
//! cannot derive additional fixings. Other instances use the propagation path.
use super::{prepare_state, ConstantCheck, IndicatorPlan};
use crate::{
    v1, ATol, Constraint, ConstraintID, ConstraintKind, Evaluate, Function, InfeasibilityLocation,
    Instance, Result, VariableID,
};
use std::collections::BTreeMap;

pub enum PartialEvaluatePlan {
    FixedValuesOnly {
        fixed_values: BTreeMap<VariableID, f64>,
    },
    Replacement {
        fixed_values: BTreeMap<VariableID, f64>,
        objective: Option<Function>,
        active_constraint_replacements: BTreeMap<ConstraintID, Constraint>,
        indicators: IndicatorPlan,
    },
}

impl PartialEvaluatePlan {
    pub fn prepare(instance: &Instance, state: &v1::State, atol: ATol) -> Result<Option<Self>> {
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

        // Check rows as we prepare them, but finish every substitution first.
        let mut check = ConstantCheck::NoError;
        let mut active_constraint_replacements = BTreeMap::new();
        for (&id, constraint) in instance.constraint_collection.active() {
            let replacement = constraint.partial_evaluate_replacement(&evaluation_state, atol)?;
            let row = replacement.as_ref().unwrap_or(constraint);
            check.fold_row(row, atol, |reason| {
                crate::Error::from(reason)
                    .context(constraint.to_string())
                    .context(InfeasibilityLocation::from(id))
            });
            if let Some(replacement) = replacement {
                active_constraint_replacements.insert(id, replacement);
            }
        }

        let indicators = IndicatorPlan::prepare(
            instance,
            &evaluation_state,
            atol,
            &mut check,
            |id, indicator, reason| {
                crate::Error::from(reason)
                    .context(indicator.to_string())
                    .context(InfeasibilityLocation::from(id))
            },
        )?;
        check.into_result()?;

        Ok(Some(Self::Replacement {
            fixed_values,
            objective,
            active_constraint_replacements,
            indicators,
        }))
    }

    pub fn prepare_fixed_values_only(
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
        let state = prepare_state(instance, state, atol)?;
        Ok(state
            .entries
            .iter()
            .map(|(&id, &value)| (VariableID::from(id), value))
            .collect())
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

    pub fn commit(self, instance: &mut Instance, atol: ATol) {
        match self {
            PartialEvaluatePlan::FixedValuesOnly { fixed_values } => {
                instance
                    .decision_variables
                    .merge_validated_fixed_values(fixed_values, atol);
            }
            PartialEvaluatePlan::Replacement {
                fixed_values,
                objective,
                active_constraint_replacements,
                indicators,
            } => {
                instance
                    .decision_variables
                    .merge_validated_fixed_values(fixed_values, atol);
                if let Some(objective) = objective {
                    instance.objective = objective;
                }
                instance
                    .constraint_collection
                    .replace_active_rows(active_constraint_replacements)
                    .expect(
                        "partial-evaluate plan prepared replacements from active constraint IDs",
                    );
                indicators.commit(instance);
            }
        }
    }
}
