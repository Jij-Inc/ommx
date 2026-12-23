//! Shared mathematical detection signals for analysis, presolve, and solvers.
//!
//! Producers own detection and its numerical assumptions. These signals let
//! callers select further analysis without depending on a producer's status
//! codes; they do not carry independently validated certificates.

use itertools::Itertools;
use thiserror::Error;

use crate::{
    ATol, Bound, ConstraintID, DecisionVariable, Equality, IndicatorConstraintID,
    OneHotConstraintID, Sos1ConstraintID, VariableID, VariableIDSet,
};

const MAX_VALUES: usize = 5;

mod propagation;
pub use propagation::{InfeasibilityDerivation, PropagationDiagnostic, PropagationTrace};

/// The constraint or variable at which partial evaluation detected infeasibility.
///
/// ```
/// use ommx::{
///     linear, v1::State, ATol, Constraint, DecisionVariable, Evaluate, InfeasibilityLocation,
///     Instance, Sense,
/// };
///
/// let variables = [(1.into(), DecisionVariable::binary())].into();
/// let row = Constraint::equal_to_zero(linear!(1).into());
/// let mut instance = Instance::new(Sense::Minimize, linear!(1).into(), variables, [(10.into(), row)].into())?;
/// let error = instance
///     .partial_evaluate(&State::from_iter([(1, 1.0)]), ATol::default())
///     .unwrap_err();
/// assert_eq!(
///     error.downcast_ref(),
///     Some(&InfeasibilityLocation::Constraint(10.into())),
/// );
/// # Ok::<(), ommx::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, derive_more::From)]
#[non_exhaustive]
pub enum InfeasibilityLocation {
    Constraint(ConstraintID),
    Indicator(IndicatorConstraintID),
    OneHot(OneHotConstraintID),
    Sos1(Sos1ConstraintID),
    Variable(VariableID),
}

impl InfeasibilityLocation {
    fn id(&self) -> &dyn std::fmt::Debug {
        match self {
            Self::Constraint(id) => id,
            Self::Indicator(id) => id,
            Self::OneHot(id) => id,
            Self::Sos1(id) => id,
            Self::Variable(id) => id,
        }
    }
}

impl std::fmt::Display for InfeasibilityLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Partial evaluation failed at {:?}", self.id())
    }
}

/// Reports detected infeasibility, with an extensible set of reasons.
///
/// Downcast to this type to handle infeasibility regardless of its reason.
/// Callers inspecting a particular reason must allow unknown variants and
/// additional fields. During partial evaluation, the reason describes a conflict
/// under the supplied and propagated fixings, including exact zeros from SOS1.
/// During promotion of constraints with fixed variables, it applies to the
/// constraints as promoted so far.
/// Downcast the same error to [`InfeasibilityLocation`] for the row or variable.
/// Use `format!("{error:#}")` to display both. If propagation fixed additional
/// variables, downcast the same error to [`InfeasibilityDerivation`] to
/// inspect those steps independently of the contradiction.
///
/// ```
/// use ommx::{Bound, ConstraintID, Error, InfeasibleDetected};
///
/// let error = Error::from(InfeasibleDetected::inequality_constraint_bound(
///     ConstraintID::from(3), Bound::new(1.0, 2.0)?,
/// )).context("constraint analysis");
/// let signal = error.downcast_ref::<InfeasibleDetected>().unwrap();
/// match signal {
///     InfeasibleDetected::InequalityConstraintBound { id, bound, .. } => {
///         assert_eq!(*id, ConstraintID::from(3));
///         assert_eq!(bound.lower(), 1.0);
///     }
///     _ => { /* Handle other detected-infeasible reasons. */ }
/// }
/// # Ok::<(), ommx::Error>(())
/// ```
///
/// Exhaustive matching is intentionally rejected outside the SDK:
///
/// ```compile_fail,E0004
/// use ommx::InfeasibleDetected;
/// fn inspect(signal: &InfeasibleDetected) {
///     match signal {
///         InfeasibleDetected::InequalityConstraintBound { .. } => {}
///     }
/// }
/// ```
///
/// A known reason's fields are also open to extension:
///
/// ```compile_fail,E0638
/// use ommx::InfeasibleDetected;
/// fn inspect(signal: &InfeasibleDetected) {
///     match signal {
///         InfeasibleDetected::InequalityConstraintBound { id, bound } => {}
///         _ => {}
///     }
/// }
/// ```
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum InfeasibleDetected {
    /// A constraint's function bound establishes that its inequality is infeasible.
    #[non_exhaustive]
    #[error(
        "The bound of `f(x)` in inequality constraint({id:?}) `f(x) <= 0` is positive: {bound:?}"
    )]
    InequalityConstraintBound { id: ConstraintID, bound: Bound },

    /// A constraint's function bound establishes that its equality is infeasible.
    #[non_exhaustive]
    #[error("The bound of `f(x)` in equality constraint({id:?}) `f(x) = 0` excludes 0: {bound:?}")]
    EqualityConstraintBound { id: ConstraintID, bound: Bound },

    /// Two constraints imply different values for the same variable.
    #[non_exhaustive]
    #[error("constraints imply both {first} and {second} for {id:?}")]
    ConflictingFixings {
        id: VariableID,
        first: f64,
        second: f64,
    },

    /// A fixed value is outside the variable's domain at this tolerance.
    #[non_exhaustive]
    #[error("{}", domain_conflict(*.value, .variable, *.atol, MAX_VALUES))]
    VariableDomain {
        id: VariableID,
        value: f64,
        /// The definition used for the check, including any enumerated values.
        variable: DecisionVariable,
        atol: ATol,
    },

    /// Two fixed members already exceed the SOS1 zero tolerance.
    #[non_exhaustive]
    #[error(
        "Multiple variables fixed to non-zero in SOS1 constraint: {:?} = {} and {:?} = {} (atol={})",
        .first.0, .first.1, .second.0, .second.1, .atol.into_inner()
    )]
    Sos1MultipleNonzero {
        first: (VariableID, f64),
        second: (VariableID, f64),
        atol: ATol,
    },

    /// Two fixed members of a OneHot row are both classified as one.
    #[non_exhaustive]
    #[error(
        "Multiple variables fixed to 1 in one-hot constraint: {first:?} and {second:?} (atol={})",
        .atol.into_inner()
    )]
    OneHotMultipleOnes {
        first: VariableID,
        second: VariableID,
        atol: ATol,
    },

    /// No member of a OneHot row can still be selected.
    #[non_exhaustive]
    #[error("All variables in one-hot constraint are fixed to 0 (atol={})", .atol.into_inner())]
    OneHotAllZero {
        /// Members at the start of this call, including any zeros removed
        /// in earlier rounds of instance propagation.
        members: VariableIDSet,
        atol: ATol,
    },

    /// Substitution leaves a constant residual outside the allowed tolerance.
    #[non_exhaustive]
    #[error(
        "constant residual {value} violates {} (atol={})",
        match .equality { Equality::EqualToZero => "f(x) == 0", Equality::LessThanOrEqualToZero => "f(x) <= 0" },
        .atol.into_inner()
    )]
    ConstantConstraint {
        equality: Equality,
        value: f64,
        atol: ATol,
    },
}

fn domain_conflict(value: f64, variable: &DecisionVariable, atol: ATol, limit: usize) -> String {
    let domain = if let Some(domain) = variable.finite_domain() {
        let values = domain.values();
        let shown = values.iter().take(limit).join(", ");
        if values.len() > limit {
            format!("{{{shown}, ... (+{} more)}}", values.len() - limit)
        } else {
            format!("{{{shown}}}")
        }
    } else {
        variable.bound().to_string()
    };
    format!(
        "fixed value {value} is outside {domain} (atol={})",
        atol.into_inner()
    )
}

impl InfeasibleDetected {
    /// Report an inequality detected to be infeasible from its function bound.
    ///
    /// The producer owns the bound calculation and numerical policy establishing
    /// infeasibility. This constructor records the report; it does not validate
    /// a certificate against an Instance.
    pub fn inequality_constraint_bound(id: ConstraintID, bound: Bound) -> Self {
        Self::InequalityConstraintBound { id, bound }
    }
}

/// Reports that a model is infeasible or unbounded, without distinguishing which.
///
/// This signal is shared by solver integrations and presolve/analysis operations.
/// A producer must have established or received that disjunctive conclusion
/// under its numerical contract. An unknown status, a time limit, or failure to
/// find a feasible solution is not enough to emit it.
///
/// Callers may retain the unresolved result or explicitly select further
/// analysis or another solve to distinguish the alternatives. They must not
/// treat this as definite [`InfeasibleDetected`] or definite unboundedness.
/// Emitting the signal does not itself certify the producer's conclusion or
/// authorize transporting it to a different, unreconstructed source model.
/// Backend-specific evidence and diagnostic context remain with the producer.
///
/// The marker can be preserved in [`crate::Error`] through ordinary context:
///
/// ```
/// use ommx::{Error, InfeasibleOrUnboundedDetected};
///
/// let error = Error::from(InfeasibleOrUnboundedDetected)
///     .context("presolver returned an unresolved terminal result");
/// assert!(error.is::<InfeasibleOrUnboundedDetected>());
/// assert!(!error.is::<ommx::InfeasibleDetected>());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error(
    "The model was detected to be infeasible or unbounded; which alternative holds is unresolved"
)]
pub struct InfeasibleOrUnboundedDetected;
