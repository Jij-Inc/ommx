//! A self-contained explanation of the rule applications preceding a conflict.
use super::{domain_conflict, InfeasibilityLocation, InfeasibleDetected, MAX_VALUES};
use crate::{
    ConstraintID, OneHotConstraintID, Sos1BigMSelectorClaim, Sos1ConstraintID, VariableID,
    VariableIDSet,
};
use std::{collections::BTreeMap, fmt, sync::Arc};

const MAX_STEPS: usize = 10;
const FIRST_STEPS: usize = 3;
const LAST_STEPS: usize = 5;
const MAX_ROW_CHARS: usize = 160;

/// One application of a propagation rule. Premises are the values already
/// known when the rule ran, including approximate zeros. Outputs are new
/// fixings only. Both lists are ordered by variable ID.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PropagationDiagnostic {
    /// The constraint of a OneHot promotion request determines further variables.
    #[non_exhaustive]
    OneHotPromotionRequest {
        /// The requested constraint.
        id: ConstraintID,
        /// The requested members, including the fixed ones.
        members: VariableIDSet,
        premises: Box<[(VariableID, f64)]>,
        fixed: Box<[(VariableID, f64)]>,
    },
    /// The cardinality constraint and the links of an SOS1 Big-M promotion request
    /// determine further variables.
    #[non_exhaustive]
    Sos1BigMPromotionRequest {
        /// The requested cardinality constraint.
        id: ConstraintID,
        /// The requested members, including the fixed ones, and their selectors.
        claims: BTreeMap<VariableID, Sos1BigMSelectorClaim>,
        premises: Box<[(VariableID, f64)]>,
        fixed: Box<[(VariableID, f64)]>,
    },
    /// One member is nonzero at the supplied tolerance.
    #[non_exhaustive]
    Sos1 {
        id: Sos1ConstraintID,
        premises: Box<[(VariableID, f64)]>,
        fixed_to_zero: Box<[VariableID]>,
    },
    /// One member is already selected.
    #[non_exhaustive]
    OneHotSelected {
        id: OneHotConstraintID,
        premises: Box<[(VariableID, f64)]>,
        fixed_to_zero: Box<[VariableID]>,
    },
    /// All other members are zero.
    #[non_exhaustive]
    OneHotLastRemaining {
        id: OneHotConstraintID,
        premises: Box<[(VariableID, f64)]>,
        fixed_to_one: VariableID,
    },
}

impl PropagationDiagnostic {
    fn premises(&self) -> &[(VariableID, f64)] {
        match self {
            Self::OneHotPromotionRequest { premises, .. }
            | Self::Sos1BigMPromotionRequest { premises, .. }
            | Self::Sos1 { premises, .. }
            | Self::OneHotSelected { premises, .. }
            | Self::OneHotLastRemaining { premises, .. } => premises,
        }
    }

    fn outputs(&self) -> Vec<(VariableID, f64)> {
        match self {
            Self::OneHotPromotionRequest { fixed, .. }
            | Self::Sos1BigMPromotionRequest { fixed, .. } => fixed.to_vec(),
            Self::Sos1 { fixed_to_zero, .. } | Self::OneHotSelected { fixed_to_zero, .. } => {
                fixed_to_zero.iter().map(|&id| (id, 0.0)).collect()
            }
            Self::OneHotLastRemaining { fixed_to_one, .. } => vec![(*fixed_to_one, 1.0)],
        }
    }

    fn write_step(&self, f: &mut fmt::Formatter<'_>, abbreviated: bool) -> fmt::Result {
        let limit = if abbreviated { MAX_VALUES } else { usize::MAX };
        match self {
            Self::OneHotPromotionRequest { id, .. } => write!(f, "OneHot request {id:?}  ")?,
            Self::Sos1BigMPromotionRequest { id, claims, .. } => {
                write!(f, "SOS1 Big-M request {id:?}")?;
                let links: Vec<_> = claims.values().flat_map(claimed_links).collect();
                for (i, link) in links.iter().take(limit).enumerate() {
                    write!(f, "{}{link}", if i == 0 { " with links " } else { ", " })?;
                }
                if links.len() > limit {
                    write!(f, ", ... (+{} more)", links.len() - limit)?;
                }
                f.write_str("  ")?;
            }
            Self::Sos1 { id, .. } => write!(f, "{id:?}  ")?,
            Self::OneHotSelected { id, .. } | Self::OneHotLastRemaining { id, .. } => {
                write!(f, "{id:?}  ")?
            }
        }
        let inputs = self.premises();
        if !inputs.is_empty() {
            let visible = inputs.len().min(limit);
            // Keep the selected member visible even if its ID sorts last.
            let mut last = visible - 1;
            for i in visible..inputs.len() {
                if inputs[i].1.abs() > inputs[last].1.abs() {
                    last = i;
                }
            }
            for &(id, value) in &inputs[..visible - 1] {
                write!(f, "x{id} = {value}, ")?;
            }
            let (id, value) = inputs[last];
            write!(f, "x{id} = {value}")?;
            if inputs.len() > visible {
                write!(f, ", ... (+{} more)", inputs.len() - visible)?;
            }
            f.write_str("  =>  ")?;
        }
        let outputs = self.outputs();
        for (i, (id, value)) in outputs.iter().take(limit).enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "x{id} = {value}")?;
        }
        if outputs.len() > limit {
            write!(f, ", ... (+{} more)", outputs.len() - limit)?;
        }
        Ok(())
    }
}

fn claimed_links(claim: &Sos1BigMSelectorClaim) -> impl Iterator<Item = ConstraintID> {
    let links = match *claim {
        Sos1BigMSelectorClaim::Reused => [None, None],
        Sos1BigMSelectorClaim::Fresh {
            upper_link,
            lower_link,
            ..
        } => [upper_link, lower_link],
    };
    links.into_iter().flatten()
}

/// Owned evidence assembled by instance partial evaluation on failure.
/// It can explain the conflict even after the instance and state are dropped.
#[derive(Debug)]
pub struct PropagationTrace {
    history: Box<[PropagationDiagnostic]>,
    location: InfeasibilityLocation,
    original: Option<String>,
    reason: String,
    fixings: usize,
    abbreviated: bool,
}

impl PropagationTrace {
    /// Instance propagation supplies the ordered steps and the final conflict
    /// before the working constraint collections are discarded.
    pub(crate) fn new(
        history: Box<[PropagationDiagnostic]>,
        location: InfeasibilityLocation,
        original: Option<String>,
        reason: &InfeasibleDetected,
    ) -> Self {
        let fixings = history.iter().map(|step| step.outputs().len()).sum();
        let mut abbreviated = history.len() > MAX_STEPS
            || original
                .as_ref()
                .is_some_and(|row| row.chars().nth(MAX_ROW_CHARS).is_some())
            || history.iter().any(|step| {
                step.premises().len() > MAX_VALUES || step.outputs().len() > MAX_VALUES
            });
        let reason = match reason {
            InfeasibleDetected::VariableDomain {
                value,
                variable,
                atol,
                ..
            } if variable
                .finite_domain()
                .is_some_and(|domain| domain.values().len() > MAX_VALUES) =>
            {
                abbreviated = true;
                domain_conflict(*value, variable, *atol, usize::MAX)
            }
            _ => reason.to_string(),
        };
        Self {
            history,
            location,
            original,
            reason,
            fixings,
            abbreviated,
        }
    }

    /// All applications in execution order, including unrelated fixings.
    pub fn history(&self) -> &[PropagationDiagnostic] {
        &self.history
    }

    /// The constraint or variable where the final conflict was detected.
    pub fn location(&self) -> InfeasibilityLocation {
        self.location
    }

    /// Whether the standard display omits steps, values or part of the conflicting row.
    pub fn is_abbreviated(&self) -> bool {
        self.abbreviated
    }

    /// Render every step and the final contradiction on demand.
    pub fn explain(&self) -> String {
        format!("{}: {self:#}: {}", self.location, self.reason)
    }
}

impl fmt::Display for PropagationTrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.history.len();
        let shorten = self.abbreviated && !f.alternate();
        f.write_str("Propagation: ")?;
        if self.abbreviated {
            write!(f, "{count} step{}, ", if count == 1 { "" } else { "s" })?;
        }
        write!(
            f,
            "{} additional fixing{}",
            self.fixings,
            if self.fixings == 1 { "" } else { "s" }
        )?;
        let mut i = 0;
        while i < count {
            if shorten && count > MAX_STEPS && i == FIRST_STEPS {
                write!(
                    f,
                    "\n  ... {} steps omitted ...",
                    count - FIRST_STEPS - LAST_STEPS
                )?;
                i = count - LAST_STEPS;
            }
            write!(f, "\n  {}. ", i + 1)?;
            self.history[i].write_step(f, shorten)?;
            i += 1;
        }
        write!(f, "\n  Conflict in {:?}", self.location.id())?;
        if let Some(row) = &self.original {
            if let Some((end, _)) = shorten
                .then(|| row.char_indices().nth(MAX_ROW_CHARS))
                .flatten()
            {
                write!(
                    f,
                    "  {}... (+{} chars)",
                    &row[..end],
                    row[end..].chars().count()
                )?;
            } else {
                write!(f, "  {row}")?;
            }
        }
        Ok(())
    }
}

/// How additional facts were derived before an infeasibility was detected.
/// Downcast the same error to [`crate::InfeasibleDetected`] for the contradiction.
/// Direct substitution needs no derivation.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum InfeasibilityDerivation {
    /// Instance partial evaluation applied one or more propagation rules.
    #[non_exhaustive]
    Propagation { trace: Arc<PropagationTrace> },
}

impl fmt::Display for InfeasibilityDerivation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Propagation { trace } => trace.fmt(f),
        }
    }
}
