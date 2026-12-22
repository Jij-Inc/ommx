//! Fixed-point propagation across the active constraint collections of one Instance.
//! The caller owns the transaction. Only a disposable working instance may be
//! rewritten here, because each constraint is consumed by its propagation rule.

mod trace;
use trace::Replay;

use super::{evaluate::values_are_consistent, Instance};
use crate::{
    constraint::InactiveConstraintMetadata, constraint_collection::ActiveRowRewrite, v1, ATol,
    InfeasibleDetected, OneHotConstraintID, PropagateOutcome, PropagationDiagnostic, Result,
    Sos1ConstraintID, VariableID,
};
use std::collections::BTreeMap;

/// An application that derived at least one new value. Indicator promotion
/// changes the row representation and never derives variable fixings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PropagationStep {
    Sos1(Sos1ConstraintID),
    OneHot(OneHotConstraintID),
}

/// The expanded state owns the canonical supplied and derived values.
/// The journal records one ID per productive rule application, in order.
/// Pruned members are recorded by ID so earlier simplifications can be explained.
/// Their canonical values remain in the expanded state.
pub struct Propagation<'a> {
    /// Steps that derived part of `supplied`.
    prior: &'a [PropagationDiagnostic],
    supplied: &'a v1::State,
    pruned: BTreeMap<PropagationStep, Vec<VariableID>>,
    expanded: v1::State,
    journal: Vec<PropagationStep>,
}

impl<'a> Propagation<'a> {
    /// Run OneHot and SOS1 propagation to a fixed point.
    ///
    /// This is a fixed-point iteration: each constraint is propagated with the current
    /// state, and any additional variable fixings are merged back into the state.
    /// The loop continues until no new fixings are discovered.
    ///
    /// Consumed constraints are moved to the inactive set.
    pub fn run(
        instance: &mut Instance,
        prior: &'a [PropagationDiagnostic],
        supplied: &'a v1::State,
        expanded: v1::State,
        atol: ATol,
    ) -> Result<Self> {
        let mut propagation = Self {
            prior,
            supplied,
            pruned: BTreeMap::new(),
            expanded,
            journal: Vec::new(),
        };
        let inactive_metadata = partial_evaluate_inactive_metadata();

        loop {
            let before = propagation.expanded.entries.len();

            // --- OneHot constraints ---
            let one_hots = std::mem::take(&mut instance.one_hot_constraint_collection);
            instance.one_hot_constraint_collection =
                one_hots.rewrite_active_rows_by_value(|id, one_hot, one_hot_rows| {
                    let step = PropagationStep::OneHot(id);
                    let (outcome, additional) = one_hot
                        .propagate_recording_removals(&propagation.expanded, atol, |member| {
                            propagation.pruned.entry(step).or_default().push(member);
                        })
                        .map_err(|mut e| {
                            if let Some(InfeasibleDetected::OneHotAllZero { members, .. }) =
                                e.downcast_mut()
                            {
                                if let Some(previous) = propagation.pruned.remove(&step) {
                                    members.extend(previous);
                                }
                            }
                            Replay {
                                one_hot: one_hot_rows,
                                sos1: instance.inactive_sos1_constraints(),
                            }
                            .with_context(&propagation, e, id, None)
                        })?;
                    propagation.merge(additional, step, atol)?;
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
                sos1s.rewrite_active_rows_by_value(|id, sos1, sos1_rows| {
                    let step = PropagationStep::Sos1(id);
                    let (outcome, additional) = sos1
                        .propagate_recording_removals(&propagation.expanded, atol, |member| {
                            propagation.pruned.entry(step).or_default().push(member);
                        })
                        .map_err(|e| {
                            Replay {
                                one_hot: instance.inactive_one_hot_constraints(),
                                sos1: sos1_rows,
                            }
                            .with_context(&propagation, e, id, None)
                        })?;
                    // Once classified, a propagated zero is a fixing for every
                    // subsequent substitution, including in continuous expressions.
                    propagation.merge(additional, step, atol)?;
                    Ok(match outcome {
                        PropagateOutcome::Active(sos1) => ActiveRowRewrite::Active(sos1),
                        PropagateOutcome::Consumed(sos1) => {
                            ActiveRowRewrite::Inactive(sos1, inactive_metadata.clone())
                        }
                        PropagateOutcome::Transformed { new, .. } => match new {},
                    })
                })?;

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

#[test]
fn fixed_point_precedes_substitution() {
    let mut instance = crate::instance::fixtures::binary_chain(true);
    let regular = instance.active_constraints().clone();
    let supplied = v1::State::from_iter([(0, 1.0)]);

    // OneHot is visited before SOS1, so deriving x2 requires another pass.
    let propagation = Propagation::run(
        &mut instance,
        &[],
        &supplied,
        supplied.clone(),
        ATol::default(),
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
