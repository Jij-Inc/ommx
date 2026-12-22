//! Render propagation only after a contradiction. Limits apply to the display,
//! never to the history or to the final conflicting constraint.
use super::{PropagatedFixing, Propagation, PropagationReason, VariableID};
use crate::{ConstraintID, InfeasibleDetected, Instance};
use std::fmt::Write;

const MAX_STEPS: usize = 10;
const FIRST_STEPS: usize = 3;
const LAST_STEPS: usize = 5;
const MAX_VALUES: usize = 5;

impl Propagation {
    /// Restore the source row identity when an indicator was promoted.
    pub fn constraint_error(
        &self,
        id: ConstraintID,
        reason: InfeasibleDetected,
        source: Option<&Instance>,
    ) -> crate::Error {
        if let Some(indicator) = self.promoted.get(&id) {
            let row =
                source.and_then(|s| s.indicator_constraint_collection.active().get(indicator));
            return self.with_context(
                reason.into(),
                indicator,
                source,
                row.map(ToString::to_string),
            );
        }
        let row = source.and_then(|s| s.constraint_collection.active().get(&id));
        self.with_context(reason.into(), id, source, row.map(ToString::to_string))
    }

    /// Attach the fixing history only to a mathematical contradiction.
    pub fn with_context(
        &self,
        error: crate::Error,
        id: impl std::fmt::Debug,
        source: Option<&Instance>,
        original: Option<String>,
    ) -> crate::Error {
        if !error.is::<crate::InfeasibleDetected>() {
            return error;
        }
        let conflict = match original {
            Some(row) => format!("{id:?}  {row}"),
            None => format!("{id:?}"),
        };
        let Some(history) = self.history() else {
            return error.context(format!("Partial evaluation failed at {conflict}"));
        };
        let heading = format!("Partial evaluation failed at {id:?}");
        let (steps, full_steps) = self.trace(&history, source);
        let full_explanation = full_steps.map(|full| {
            format!("{heading}: Propagation: {full}\n  Conflict in {conflict}: {error:#}")
        });
        error
            .context(format!("{steps}\n  Conflict in {conflict}"))
            .context(crate::InfeasibilityDerivation::Propagation {
                history,
                full_explanation,
            })
            .context(heading)
    }

    /// Return the displayed trace and, only if it differs, the complete trace.
    fn trace(
        &self,
        history: &[PropagatedFixing],
        source: Option<&Instance>,
    ) -> (String, Option<String>) {
        // Each consumed row contributes one group of simultaneous fixings.
        let groups = || history.chunk_by(|a, b| a.reason == b.reason);
        let count = groups().count();
        let mut full = String::new();
        // Allocate a second buffer only at the first omission. The summary
        // prefix up to that point is identical to the full trace.
        let mut summary = None;

        for (index, group) in groups().enumerate() {
            let (row, members) = match group[0].reason {
                PropagationReason::Sos1(id) => (
                    format!("{id:?}"),
                    source
                        .and_then(|s| s.sos1_constraint_collection.active().get(&id))
                        .map(|row| &row.variables),
                ),
                PropagationReason::OneHot(id) => (
                    format!("{id:?}"),
                    source
                        .and_then(|s| s.one_hot_constraint_collection.active().get(&id))
                        .map(|row| &row.variables),
                ),
                PropagationReason::Indicator(id) => (format!("{id:?}"), None),
            };
            // Both lists are sorted by variable ID. Exclude all simultaneous
            // outputs from the premises, including outputs hidden in the summary.
            let mut outputs = group.iter().peekable();
            let premises = members
                .into_iter()
                .flatten()
                .filter_map(|id| {
                    if outputs
                        .next_if(|fixing| fixing.variable_id == *id)
                        .is_some()
                    {
                        return None;
                    }
                    self.expanded
                        .entries
                        .get(&id.into_inner())
                        .map(|&value| (*id, value))
                })
                .collect::<Vec<_>>();
            let hidden = count > MAX_STEPS && (FIRST_STEPS..count - LAST_STEPS).contains(&index);
            let wide = premises.len() > MAX_VALUES || group.len() > MAX_VALUES;
            if hidden || wide {
                summary.get_or_insert_with(|| full.clone());
            }
            let start = full.len();
            write_step(&mut full, index, &row, &premises, group, false);
            let Some(summary) = &mut summary else {
                continue;
            };
            if hidden {
                if index == FIRST_STEPS {
                    write!(
                        summary,
                        "\n  ... {} steps omitted ...",
                        count - FIRST_STEPS - LAST_STEPS
                    )
                    .unwrap();
                }
            } else if wide {
                write_step(summary, index, &row, &premises, group, true);
            } else {
                summary.push_str(&full[start..]);
            }
        }

        let fixings = format!(
            "{} additional fixing{}",
            history.len(),
            if history.len() == 1 { "" } else { "s" }
        );
        if let Some(summary) = summary {
            let heading = format!(
                "{count} step{}, {fixings}",
                if count == 1 { "" } else { "s" }
            );
            (
                format!("{heading}{summary}"),
                Some(format!("{heading}{full}")),
            )
        } else {
            (format!("{fixings}{full}"), None)
        }
    }
}

fn write_step(
    text: &mut String,
    index: usize,
    row: &str,
    premises: &[(VariableID, f64)],
    outputs: &[PropagatedFixing],
    abbreviate: bool,
) {
    write!(text, "\n  {}. {row}  ", index + 1).unwrap();
    if !premises.is_empty() {
        // The largest magnitude is the selected member for SOS1 and OneHot
        // when there is one. Keep it even when its ID sorts after the cutoff.
        let mut visible = premises.len();
        let mut last = visible - 1;
        if abbreviate && visible > MAX_VALUES {
            visible = MAX_VALUES;
            last = visible - 1;
            for i in visible..premises.len() {
                if premises[i].1.abs() > premises[last].1.abs() {
                    last = i;
                }
            }
        }
        for &(id, value) in &premises[..visible - 1] {
            write!(text, "x{id} = {value}, ").unwrap();
        }
        let (id, value) = premises[last];
        write!(text, "x{id} = {value}").unwrap();
        if visible < premises.len() {
            write!(text, ", ... (+{} more)", premises.len() - visible).unwrap();
        }
        text.push_str("  =>  ");
    }
    for (i, fixing) in outputs.iter().enumerate() {
        if abbreviate && i == MAX_VALUES {
            write!(text, ", ... (+{} more)", outputs.len() - i).unwrap();
            break;
        }
        if i > 0 {
            text.push_str(", ");
        }
        write!(text, "x{} = {}", fixing.variable_id, fixing.value).unwrap();
    }
}
