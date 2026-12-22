//! Fixed-point propagation across the active constraint collections of one Instance.
//! The caller owns the transaction. Only a disposable working instance may be
//! rewritten here, because each constraint is consumed by its propagation rule.

use super::{evaluate::values_are_consistent, Instance};
use crate::{
    constraint::InactiveConstraintMetadata, constraint_collection::ActiveRowRewrite, v1, ATol,
    ConstraintID, Propagate, PropagateOutcome, Result,
};

/// The expanded state owns the canonical supplied and derived values.
pub struct Propagation {
    expanded: v1::State,
}

impl Propagation {
    /// Run unit propagation over special constraint types (OneHot, SOS1, Indicator).
    ///
    /// This is a fixed-point iteration: each constraint is propagated with the current
    /// state, and any additional variable fixings are merged back into the state.
    /// The loop continues until no new fixings are discovered.
    ///
    /// Consumed constraints are moved to the inactive set.
    /// Promoted indicator constraints are inserted into the regular constraint collection.
    pub fn run(instance: &mut Instance, expanded: v1::State, atol: ATol) -> Result<Self> {
        let mut propagation = Self { expanded };
        let inactive_metadata = partial_evaluate_inactive_metadata();
        loop {
            let before = propagation.expanded.entries.len();

            // --- OneHot constraints ---
            let one_hots = std::mem::take(&mut instance.one_hot_constraint_collection);
            instance.one_hot_constraint_collection =
                one_hots.rewrite_active_rows_by_value(|_id, one_hot| {
                    let (outcome, additional) = one_hot.propagate(&propagation.expanded, atol)?;
                    propagation.merge(additional, atol)?;
                    Ok(match outcome {
                        PropagateOutcome::Active(one_hot) => ActiveRowRewrite::Active(one_hot),
                        PropagateOutcome::Consumed(one_hot) => {
                            ActiveRowRewrite::Inactive(one_hot, inactive_metadata.clone())
                        }
                        PropagateOutcome::Transformed { new, .. } => match new {},
                    })
                })?;

            // --- SOS1 constraints ---
            let sos1s = std::mem::take(&mut instance.sos1_constraint_collection);
            instance.sos1_constraint_collection =
                sos1s.rewrite_active_rows_by_value(|_id, sos1| {
                    let (outcome, additional) = sos1.propagate(&propagation.expanded, atol)?;
                    propagation.merge(additional, atol)?;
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
            let max_id_before = instance.maximum_constraint_number();
            let indicators = std::mem::take(&mut instance.indicator_constraint_collection);
            instance.indicator_constraint_collection =
                indicators.rewrite_active_rows_by_value(|id, indicator| {
                    let (outcome, additional) = indicator.propagate(&propagation.expanded, atol)?;
                    propagation.merge(additional, atol)?;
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
                // Indicator triggered → promote inner constraint to regular constraint.
                // Carry over the indicator's context into the regular collection's
                // store and record the promotion in provenance. The original
                // context remains owned by the inactive indicator row.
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
                    .insert_active_with_context(new_id, constraint, context)?;
            }
            if propagation.expanded.entries.len() == before {
                return Ok(propagation);
            }
        }
    }

    pub fn expanded(&self) -> &v1::State {
        &self.expanded
    }

    fn merge(&mut self, additional: v1::State, atol: ATol) -> Result<()> {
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
                // Same value: nothing to do.
            } else {
                self.expanded.entries.insert(var_id, value);
            }
        }
        Ok(())
    }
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

pub fn partial_evaluate_inactive_metadata() -> InactiveConstraintMetadata {
    InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "ommx.Instance.partial_evaluate".to_string(),
        parameters: Default::default(),
    }
}

pub fn promoted_indicator_inactive_metadata(new_id: ConstraintID) -> InactiveConstraintMetadata {
    let mut metadata = partial_evaluate_inactive_metadata();
    metadata
        .parameters
        .insert("constraint_id".to_string(), new_id.into_inner().to_string());
    metadata
}
