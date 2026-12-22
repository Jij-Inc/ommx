//! Stage all fallible work before committing a partial evaluation that
//! cannot derive additional fixings. Other instances use the propagation path.
use super::prepare_state;
use crate::instance::propagation::{
    partial_evaluate_inactive_metadata, promoted_indicator_inactive_metadata,
};
use crate::{
    constraint::InactiveConstraintMetadata, indicator_constraint::IndicatorPartialEvaluateOutcome,
    v1, ATol, Constraint, ConstraintID, ConstraintKind, Evaluate, Function, IndicatorConstraint,
    IndicatorConstraintID, Instance, Result, VariableID,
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
        active_indicator_replacements: BTreeMap<IndicatorConstraintID, IndicatorConstraint>,
        indicator_deactivations: BTreeMap<IndicatorConstraintID, InactiveConstraintMetadata>,
        promoted_constraints: Vec<(IndicatorConstraintID, ConstraintID, Constraint)>,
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

        // Finish all substitutions so a later arithmetic error stays visible.
        let mut conflict = None;
        let mut active_constraint_replacements = BTreeMap::new();
        for (&id, constraint) in instance.constraint_collection.active() {
            let replacement = constraint.partial_evaluate_replacement(&evaluation_state, atol)?;
            let row = replacement.as_ref().unwrap_or(constraint);
            if let Some(reason) = row.constant_conflict(atol)? {
                conflict.get_or_insert_with(|| {
                    crate::Error::from(reason)
                        .context(format!("Partial evaluation failed at {id:?}  {constraint}"))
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
                            crate::Error::from(reason).context(format!(
                                "Partial evaluation failed at {id:?}  {indicator}"
                            ))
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
                active_indicator_replacements,
                indicator_deactivations,
                promoted_constraints,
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
                instance
                    .indicator_constraint_collection
                    .replace_active_rows(active_indicator_replacements)
                    .expect(
                        "partial-evaluate plan prepared replacements from active indicator IDs",
                    );
                instance
                    .indicator_constraint_collection
                    .move_active_rows_to_inactive_with_reasons(indicator_deactivations)
                    .expect(
                        "partial-evaluate plan prepared deactivations from active indicator IDs",
                    );
                for (indicator_id, new_id, constraint) in promoted_constraints {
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
    }
}
