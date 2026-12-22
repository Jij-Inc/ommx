//! Reconstruct evidence only on failure. During a consuming rewrite the
//! current family's inactive rows still live inside the collection callback.
use super::{Propagation, PropagationStep};
use crate::{
    v1::State, ConstraintID, InactiveConstraintMetadata, InfeasibilityDerivation,
    InfeasibleDetected, Instance, OneHotConstraint, OneHotConstraintID, PropagationDiagnostic,
    PropagationTrace, Sos1Constraint, Sos1ConstraintID,
};
use itertools::Itertools;
use std::collections::{BTreeMap, HashSet};

/// Borrow the consumed rows just long enough to reconstruct the premises.
/// When a rollback source exists it also contains any members removed by
/// earlier rounds of simplification.
pub struct Replay<'a> {
    pub supplied: &'a State,
    pub source: Option<&'a Instance>,
    pub one_hot: &'a BTreeMap<OneHotConstraintID, (OneHotConstraint, InactiveConstraintMetadata)>,
    pub sos1: &'a BTreeMap<Sos1ConstraintID, (Sos1Constraint, InactiveConstraintMetadata)>,
}

impl<'a> Replay<'a> {
    pub fn new(instance: &'a Instance, supplied: &'a State, source: Option<&'a Instance>) -> Self {
        Self {
            supplied,
            source,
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
                    PropagationStep::Sos1(id) => {
                        &self
                            .source
                            .and_then(|s| s.active_sos1_constraints().get(&id))
                            .unwrap_or_else(|| &self.sos1[&id].0)
                            .variables
                    }
                    PropagationStep::OneHot(id) => {
                        &self
                            .source
                            .and_then(|s| s.active_one_hot_constraints().get(&id))
                            .unwrap_or_else(|| &self.one_hot[&id].0)
                            .variables
                    }
                };
                let mut premises = Vec::new();
                let mut outputs = Vec::new();
                for &id in members {
                    let raw_id = id.into_inner();
                    if self.supplied.entries.contains_key(&raw_id) || !derived.insert(id) {
                        premises.push((id, propagation.expanded.entries[&raw_id]));
                    } else {
                        outputs.push(id);
                    }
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
}

impl Propagation {
    /// Restore the source row identity when an indicator was promoted.
    pub fn constraint_error(
        &self,
        id: ConstraintID,
        reason: InfeasibleDetected,
        replay: Replay<'_>,
    ) -> crate::Error {
        if let Some(indicator) = self.promoted.get(&id) {
            let original = replay
                .source
                .and_then(|s| s.indicator_constraint_collection.active().get(indicator))
                .map(ToString::to_string);
            return self.with_context(reason.into(), indicator, replay, original);
        }
        let original = replay
            .source
            .and_then(|s| s.constraint_collection.active().get(&id))
            .map(ToString::to_string);
        self.with_context(reason.into(), id, replay, original)
    }

    pub fn with_context(
        &self,
        error: crate::Error,
        id: impl std::fmt::Debug,
        replay: Replay<'_>,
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
        if self.journal.is_empty() {
            return error.context(match original {
                Some(row) => format!("{heading}  {row}"),
                None => heading,
            });
        }
        let trace =
            PropagationTrace::new(replay.history(self), format!("{id:?}"), original, reason);
        error
            .context(InfeasibilityDerivation::Propagation {
                trace: trace.into(),
            })
            .context(heading)
    }
}
