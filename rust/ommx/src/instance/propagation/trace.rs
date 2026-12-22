//! Reconstruct evidence only on failure. During a consuming rewrite the
//! current family's inactive rows still live inside the collection callback.
use super::{Propagation, PropagationStep};
use crate::{
    Constraint, ConstraintID, InactiveConstraintMetadata, InfeasibilityDerivation,
    InfeasibleDetected, Instance, OneHotConstraint, OneHotConstraintID, PropagationDiagnostic,
    PropagationTrace, Sos1Constraint, Sos1ConstraintID, VariableID,
};
use itertools::Itertools;
use std::collections::{BTreeMap, HashSet};

/// Borrow the consumed rows just long enough to reconstruct the premises.
pub struct Replay<'a> {
    pub one_hot: &'a BTreeMap<OneHotConstraintID, (OneHotConstraint, InactiveConstraintMetadata)>,
    pub sos1: &'a BTreeMap<Sos1ConstraintID, (Sos1Constraint, InactiveConstraintMetadata)>,
}

impl<'a> Replay<'a> {
    fn new(instance: &'a Instance) -> Self {
        Self {
            one_hot: instance.inactive_one_hot_constraints(),
            sos1: instance.inactive_sos1_constraints(),
        }
    }

    fn history(&self, propagation: &Propagation) -> Box<[PropagationDiagnostic]> {
        // A fixing is inserted exactly once. A member already supplied or
        // introduced by an earlier step is a premise. Every other member of
        // a consumed SOS1/OneHot row is fixed simultaneously by this step.
        // Read canonical values from the expanded state, never the raw input.
        let mut derived = HashSet::new();
        propagation
            .journal
            .iter()
            .map(|&step| {
                let members = match step {
                    PropagationStep::Sos1(id) => &self.sos1[&id].0.variables,
                    PropagationStep::OneHot(id) => &self.one_hot[&id].0.variables,
                };
                let mut premises = Vec::new();
                let mut outputs = Vec::new();
                for &id in members {
                    let raw_id = id.into_inner();
                    if propagation.supplied.entries.contains_key(&raw_id) || !derived.insert(id) {
                        premises.push((id, propagation.expanded.entries[&raw_id]));
                    } else {
                        outputs.push(id);
                    }
                }
                // Pruned members were already fixed when this rule ran.
                // A tolerance-zero SOS1 premise can have a nonzero value.
                if let Some(pruned) = propagation.pruned.get(&step) {
                    premises.extend(
                        pruned
                            .iter()
                            .map(|&id| (id, propagation.expanded.entries[&id.into_inner()])),
                    );
                    premises.sort_unstable_by_key(|&(id, _)| id);
                }
                let premises = premises.into_boxed_slice();
                match step {
                    PropagationStep::Sos1(id) => PropagationDiagnostic::Sos1 {
                        id,
                        premises,
                        fixed_to_zero: outputs.into_boxed_slice(),
                    },
                    PropagationStep::OneHot(id) => match outputs.as_slice() {
                        &[last] if propagation.expanded.entries[&last.into_inner()] == 1.0 => {
                            PropagationDiagnostic::OneHotLastRemaining {
                                id,
                                premises,
                                fixed_to_one: last,
                            }
                        }
                        _ => PropagationDiagnostic::OneHotSelected {
                            id,
                            premises,
                            fixed_to_zero: outputs.into_boxed_slice(),
                        },
                    },
                }
            })
            .collect()
    }

    pub fn with_context(
        &self,
        propagation: &Propagation,
        error: crate::Error,
        id: impl std::fmt::Debug,
        original: Option<String>,
    ) -> crate::Error {
        let Some(reason) = error.downcast_ref::<InfeasibleDetected>() else {
            return error;
        };
        let original = match reason {
            InfeasibleDetected::OneHotAllZero { members, .. } => Some(format!(
                "OneHotConstraint({})",
                members
                    .iter()
                    .format_with(", ", |id, f| f(&format_args!("x{id}")))
            )),
            _ => original,
        };
        let heading = format!("Partial evaluation failed at {id:?}");
        if propagation.journal.is_empty() {
            return error.context(match original {
                Some(row) => format!("{heading}  {row}"),
                None => heading,
            });
        }
        let trace = PropagationTrace::new(
            self.history(propagation),
            format!("{id:?}"),
            original,
            reason,
        );
        error
            .context(InfeasibilityDerivation::Propagation {
                trace: trace.into(),
            })
            .context(heading)
    }
}

impl Propagation<'_> {
    pub fn variable_domain_error(
        &self,
        instance: &Instance,
        id: VariableID,
        value: f64,
        atol: crate::ATol,
    ) -> crate::Error {
        let reason = InfeasibleDetected::VariableDomain {
            id,
            value,
            atol,
            variable: instance
                .decision_variables
                .get(&id)
                .expect("validated propagated variable")
                .clone(),
        };
        Replay::new(instance).with_context(self, reason.into(), id, None)
    }

    /// Report an indicator as it was before its first substitution, even for a late trigger.
    pub fn constraint_error(
        &self,
        instance: &Instance,
        id: ConstraintID,
        original: &Constraint,
        reason: InfeasibleDetected,
    ) -> crate::Error {
        let replay = Replay::new(instance);
        if let Some(indicator) = self.promoted.get(&id) {
            let row = self
                .original_indicators
                .get(indicator)
                .unwrap_or_else(|| &instance.inactive_indicator_constraints()[indicator].0);
            replay.with_context(self, reason.into(), indicator, Some(row.to_string()))
        } else {
            replay.with_context(self, reason.into(), id, Some(original.to_string()))
        }
    }
}
