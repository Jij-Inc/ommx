//! Structural SOS1 constraint (`at most one member is non-zero`), unit
//! propagation, and depth-1 dependency expressions.

use crate::collections::{OrderedMap, OrderedSet, SetIter};
use crate::{Scalar, Tolerance, VariableID};

/// Error returned when constructing a [`Sos1Constraint`].
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum Sos1ConstraintError {
    /// An SOS1 constraint must reference at least one variable.
    EmptyVariables,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for Sos1ConstraintError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Sos1ConstraintError::EmptyVariables => {
                f.write_str("SOS1 constraint requires at least one decision variable")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for Sos1ConstraintError {}

/// Outcome of unit propagation on a [`Sos1Constraint`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum Sos1PropagateOutcome {
    /// The constraint remains active with the reduced unfixed member set.
    Active(Sos1Constraint),
    /// The constraint is fully satisfied / consumed, retaining its original members.
    Consumed(Sos1Constraint),
}

/// Error returned by [`Sos1Constraint::propagate`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum Sos1PropagateError<N> {
    /// A fixed member value is non-finite (`NaN` or `±∞`).
    NonFiniteValue(VariableID, N),
    /// Two distinct members were fixed to non-zero values (true infeasibility conflict).
    MultipleNonzero(VariableID, VariableID),
    /// Fixed approximately-zero members exceed tolerance (operational failure).
    FixedDeviationExceedsTolerance(N),
}

impl<N> Sos1PropagateError<N> {
    /// Returns `true` iff this error certifies a propagation conflict rather
    /// than an operational failure.
    pub fn is_conflict(&self) -> bool {
        matches!(self, Sos1PropagateError::MultipleNonzero(_, _))
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Display> core::fmt::Display for Sos1PropagateError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Sos1PropagateError::NonFiniteValue(id, value) => {
                write!(
                    f,
                    "Variable {id:?} in SOS1 constraint must be finite (value={value})"
                )
            }
            Sos1PropagateError::MultipleNonzero(first, second) => {
                write!(
                    f,
                    "Multiple variables fixed to non-zero in SOS1 constraint: {first:?} and {second:?}"
                )
            }
            Sos1PropagateError::FixedDeviationExceedsTolerance(violation) => {
                write!(
                    f,
                    "Fixed SOS1 values exceed the constraint tolerance: violation={violation}"
                )
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug + core::fmt::Display> std::error::Error for Sos1PropagateError<N> {}

/// Depth-1 dependency expression reconstructing an absorbed variable from an
/// active or fixed member variable.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Hash))]
#[non_exhaustive]
pub enum DependencyExpr {
    /// Canonical binary indicator `|signum(member)|`: evaluates to `0` when
    /// `member` is zero within tolerance and `1` otherwise.
    NonzeroIndicator(VariableID),
}

impl DependencyExpr {
    /// Return the single RHS variable referenced by this dependency.
    #[inline]
    pub const fn source_variable(self) -> VariableID {
        match self {
            DependencyExpr::NonzeroIndicator(v) => v,
        }
    }

    /// Evaluate the dependency expression at `source_value` under `tol`.
    pub fn evaluate_value<N: Scalar>(self, source_value: &N, tol: &Tolerance<N>) -> N {
        match self {
            DependencyExpr::NonzeroIndicator(_) => {
                if tol.approx_is_zero(source_value) {
                    N::zero()
                } else {
                    N::one()
                }
            }
        }
    }
}

/// Structural SOS1 constraint: at most one variable in `variables` may be
/// non-zero.
///
/// # Invariants
/// - `variables` is non-empty (`!variables.is_empty()`).
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Sos1Constraint {
    variables: OrderedSet<VariableID>,
}

fn scan_sos1_members<N: Scalar>(
    variables: &OrderedSet<VariableID>,
    state: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
) -> Result<(Option<VariableID>, OrderedSet<VariableID>, N), Sos1PropagateError<N>> {
    let mut fixed_nonzero: Option<VariableID> = None;
    let mut unfixed = OrderedSet::new();
    let mut fixed_deviation = N::zero();
    let mut it: SetIter<'_, VariableID> = variables.iter();
    while let Some(var_id) = it.next() {
        match state.get(var_id) {
            None => {
                unfixed.insert(var_id);
            }
            Some(val) => {
                if !val.is_finite() {
                    return Err(Sos1PropagateError::NonFiniteValue(var_id, val.clone()));
                }
                if tol.approx_is_zero(val) {
                    let abs_val = val.abs_ref();
                    if fixed_deviation.lt_ref(&abs_val) {
                        fixed_deviation = abs_val;
                    }
                } else {
                    match fixed_nonzero {
                        None => {
                            fixed_nonzero = Some(var_id);
                        }
                        Some(first) => {
                            return Err(Sos1PropagateError::MultipleNonzero(first, var_id));
                        }
                    }
                }
            }
        }
    }
    Ok((fixed_nonzero, unfixed, fixed_deviation))
}

fn set_all_zero_sos1<N: Scalar>(unfixed: &OrderedSet<VariableID>) -> OrderedMap<VariableID, N> {
    let mut additional = OrderedMap::new();
    let mut it: SetIter<'_, VariableID> = unfixed.iter();
    while let Some(var_id) = it.next() {
        additional.insert(var_id, N::zero());
    }
    additional
}

impl Sos1Constraint {
    /// Construct a new SOS1 constraint from a non-empty set of variables.
    pub fn new(variables: OrderedSet<VariableID>) -> Result<Self, Sos1ConstraintError> {
        if variables.is_empty() {
            return Err(Sos1ConstraintError::EmptyVariables);
        }
        Ok(Self { variables })
    }

    /// Borrow the constraint's member variable set.
    pub fn variables(&self) -> &OrderedSet<VariableID> {
        &self.variables
    }

    /// Consume the constraint and return its member variable set.
    pub fn into_variables(self) -> OrderedSet<VariableID> {
        self.variables
    }

    /// Unit-propagate fixed variable values through this SOS1 constraint.
    ///
    /// - If two or more members are fixed outside `tol` of zero, returns
    ///   `Err(Sos1PropagateError::MultipleNonzero(..))`.
    /// - If one member is fixed non-zero, returns `Consumed(self)` and fixes
    ///   every remaining unfixed member to `0`.
    /// - If all members are fixed to zero within `tol`, returns `Consumed(self)`
    ///   with no additional fixes.
    /// - Otherwise returns `Active` on the remaining unfixed members.
    pub fn propagate<N: Scalar>(
        self,
        state: &OrderedMap<VariableID, N>,
        tol: &Tolerance<N>,
    ) -> Result<(Sos1PropagateOutcome, OrderedMap<VariableID, N>), Sos1PropagateError<N>> {
        let (fixed_nonzero, unfixed, fixed_deviation) =
            scan_sos1_members(&self.variables, state, tol)?;
        if fixed_nonzero.is_some() {
            if !fixed_deviation.le_ref(tol.eps()) {
                return Err(Sos1PropagateError::FixedDeviationExceedsTolerance(
                    fixed_deviation,
                ));
            }
            let additional = set_all_zero_sos1(&unfixed);
            return Ok((Sos1PropagateOutcome::Consumed(self), additional));
        }
        if unfixed.is_empty() {
            if !fixed_deviation.le_ref(tol.eps()) {
                return Err(Sos1PropagateError::FixedDeviationExceedsTolerance(
                    fixed_deviation,
                ));
            }
            return Ok((Sos1PropagateOutcome::Consumed(self), OrderedMap::new()));
        }
        Ok((
            Sos1PropagateOutcome::Active(Sos1Constraint { variables: unfixed }),
            OrderedMap::new(),
        ))
    }
}
