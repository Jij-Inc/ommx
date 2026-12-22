//! Fixed-point propagation across the active constraint collections of one Instance.
//! The caller owns the transaction. Only a disposable working instance may be
//! rewritten here, because each constraint is consumed by its propagation rule.

mod trace;
pub use trace::Replay;

use super::{evaluate::values_are_consistent, Instance};
use crate::{
    constraint::InactiveConstraintMetadata, constraint_collection::ActiveRowRewrite, v1, ATol,
    ConstraintID, IndicatorConstraintID, InfeasibleDetected, OneHotConstraintID, Propagate,
    PropagateOutcome, Result, Sos1ConstraintID, VariableID,
};
use std::collections::BTreeMap;

/// An application that derived at least one new value. Indicator promotion
/// changes the row representation and never derives variable fixings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PropagationStep {
    Sos1(Sos1ConstraintID),
    OneHot(OneHotConstraintID),
}

/// The expanded state owns the canonical supplied and derived values.
/// The journal records one ID per productive rule application, in order.
/// Promotions map new regular rows back to the indicator that produced them.
pub struct Propagation {
    expanded: v1::State,
    promoted: BTreeMap<ConstraintID, IndicatorConstraintID>,
    journal: Vec<PropagationStep>,
}

impl Propagation {
    /// Run unit propagation over special constraint types (OneHot, SOS1, Indicator).
    ///
    /// This is a fixed-point iteration: each constraint is propagated with the current
    /// state, and any additional variable fixings are merged back into the state.
    /// The loop continues until no new fixings are discovered.
    ///
    /// Consumed constraints are moved to the inactive set.
    /// The optional original instance supplies diagnostic text only. It is
    /// never needed to derive a fixing or retained in the result.
    pub fn run(
        instance: &mut Instance,
        supplied: &v1::State,
        expanded: v1::State,
        atol: ATol,
        source: Option<&Instance>,
    ) -> Result<Self> {
        let mut propagation = Self {
            expanded,
            promoted: BTreeMap::new(),
            journal: Vec::new(),
        };
        let inactive_metadata = partial_evaluate_inactive_metadata();
        // A borrowed call can recover the original row from its rollback source.
        // A consuming call retains only IDs pruned from still-active OneHot rows.
        let mut removed = BTreeMap::<OneHotConstraintID, Vec<VariableID>>::new();

        loop {
            let before = propagation.expanded.entries.len();

            // --- OneHot constraints ---
            let one_hots = std::mem::take(&mut instance.one_hot_constraint_collection);
            instance.one_hot_constraint_collection =
                one_hots.rewrite_active_rows_by_value(|id, one_hot, one_hot_rows| {
                    let (outcome, additional) = one_hot
                        .propagate_recording_removals(&propagation.expanded, atol, |member| {
                            if source.is_none() {
                                removed.entry(id).or_default().push(member);
                            }
                        })
                        .map_err(|mut e| {
                            if let Some(InfeasibleDetected::OneHotAllZero { members, .. }) =
                                e.downcast_mut()
                            {
                                if let Some(original) = source {
                                    members.clone_from(
                                        &original.active_one_hot_constraints()[&id].variables,
                                    );
                                } else if let Some(previous) = removed.remove(&id) {
                                    members.extend(previous);
                                }
                            }
                            propagation.with_context(
                                e,
                                id,
                                Replay {
                                    one_hot: one_hot_rows,
                                    ..Replay::new(instance, supplied, source)
                                },
                                None,
                            )
                        })?;
                    propagation.merge(additional, PropagationStep::OneHot(id), atol)?;
                    Ok(match outcome {
                        PropagateOutcome::Active(one_hot) => ActiveRowRewrite::Active(one_hot),
                        PropagateOutcome::Consumed(one_hot) => {
                            removed.remove(&id);
                            ActiveRowRewrite::Inactive(one_hot, inactive_metadata.clone())
                        }
                        PropagateOutcome::Transformed { new, .. } => match new {},
                    })
                })?;

            // --- SOS1 constraints ---
            let sos1s = std::mem::take(&mut instance.sos1_constraint_collection);
            instance.sos1_constraint_collection =
                sos1s.rewrite_active_rows_by_value(|id, sos1, sos1_rows| {
                    let (outcome, additional) =
                        sos1.propagate(&propagation.expanded, atol).map_err(|e| {
                            propagation.with_context(
                                e,
                                id,
                                Replay {
                                    sos1: sos1_rows,
                                    ..Replay::new(instance, supplied, source)
                                },
                                None,
                            )
                        })?;
                    // Once classified, a propagated zero is a fixing for every
                    // subsequent substitution, including in continuous expressions.
                    propagation.merge(additional, PropagationStep::Sos1(id), atol)?;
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
                indicators.rewrite_active_rows_by_value(|id, indicator, _| {
                    let (outcome, additional) = indicator
                        .propagate(&propagation.expanded, atol)
                        .map_err(|e| {
                            propagation.with_context(e, id, Replay::new(instance, supplied, source), None)
                        })?;
                    crate::ensure!(
                        additional.entries.is_empty(),
                        "Indicator propagation returned unexpected variable fixings"
                    );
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

    fn merge(&mut self, additional: v1::State, step: PropagationStep, atol: ATol) -> Result<()> {
        let before = self.expanded.entries.len();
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
            }
        }
        if self.expanded.entries.len() > before {
            self.journal.push(step);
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

#[test]
fn fixed_point_precedes_substitution() {
    let mut instance = crate::instance::fixtures::binary_chain(true);
    let regular = instance.active_constraints().clone();
    let supplied = v1::State::from_iter([(0, 1.0)]);

    // OneHot is visited before SOS1, so deriving x2 requires another pass.
    let propagation = Propagation::run(
        &mut instance,
        &supplied,
        supplied.clone(),
        ATol::default(),
        None,
    )
    .unwrap();
    assert_eq!(
        propagation.expanded(),
        &v1::State::from_iter([(0, 1.0), (1, 0.0), (2, 1.0)])
    );
    assert_eq!(
        propagation.journal,
        [
            PropagationStep::Sos1(7.into()),
            PropagationStep::OneHot(8.into())
        ]
    );
    assert!(instance.active_special_constraint_kinds().is_empty());
    // Only partial evaluation writes the fixed values and substitutes x2 = 1
    // into the contradictory regular row x2 = 0.
    assert!(instance.fixed_decision_variable_values().is_empty());
    assert_eq!(instance.active_constraints(), &regular);
}
