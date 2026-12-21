//! One-hot constraints (exactly one binary variable in a non-empty set equals 1).

use crate::{OrderedMap, OrderedSet, Scalar, Tolerance, VariableID};

/// Error returned when constructing a [`OneHotConstraint`].
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum OneHotConstraintError {
    /// A one-hot constraint must reference at least one binary variable.
    EmptyVariables,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for OneHotConstraintError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            OneHotConstraintError::EmptyVariables => {
                f.write_str("one-hot constraint must contain at least one variable")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for OneHotConstraintError {}

/// Outcome of unit-propagating fixed values through a [`OneHotConstraint`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum OneHotPropagateOutcome {
    /// At least two variables remain unfixed; the constraint stays active
    /// (with exact-zero fixed members removed).
    Active(OneHotConstraint),
    /// The constraint is satisfied (either one variable was fixed to `1` or
    /// unit propagation forced the sole remaining unfixed variable to `1`).
    Consumed(OneHotConstraint),
}

/// Error returned by [`OneHotConstraint::propagate`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum OneHotPropagateError<N> {
    /// Tolerance must satisfy `2 * eps < 1` (`atol < 0.5`) so `0` and `1`
    /// neighborhoods do not overlap.
    ToleranceTooLarge,
    /// Two distinct variables in the one-hot set were fixed to `~1`.
    MultipleFixedToOne(VariableID, VariableID),
    /// Every variable in the one-hot set was fixed to `~0`.
    AllFixedToZero,
    /// A variable in the one-hot set was fixed to a value not near `0` or `1`.
    InvalidFixedValue(VariableID, N),
}

impl<N> OneHotPropagateError<N> {
    /// Returns `true` iff this error is a structural propagation conflict
    /// (multiple ones or all zeros) rather than an operational error (invalid
    /// tolerance or non-binary fixed value).
    pub fn is_conflict(&self) -> bool {
        matches!(
            self,
            OneHotPropagateError::MultipleFixedToOne(_, _) | OneHotPropagateError::AllFixedToZero
        )
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Display> core::fmt::Display for OneHotPropagateError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            OneHotPropagateError::ToleranceTooLarge => {
                f.write_str("one-hot constraint evaluation and propagation require atol < 0.5")
            }
            OneHotPropagateError::MultipleFixedToOne(first, second) => {
                write!(
                    f,
                    "Multiple variables fixed to 1 in one-hot constraint: {first:?} and {second:?}"
                )
            }
            OneHotPropagateError::AllFixedToZero => f.write_str(
                "All variables in one-hot constraint are fixed to 0, constraint cannot be satisfied",
            ),
            OneHotPropagateError::InvalidFixedValue(var_id, value) => {
                write!(
                    f,
                    "Variable {var_id:?} in one-hot constraint fixed to invalid value {value} (must be 0 or 1)"
                )
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug + core::fmt::Display> std::error::Error for OneHotPropagateError<N> {}

/// A structural one-hot constraint requiring exactly one member variable to be `1`
/// and all others `0`.
///
/// # Invariants
/// - `variables` is non-empty (`!variables.is_empty()`).
/// - Instance-level ownership (all members exist in `decision_variables` and
///   have [`crate::Kind::Binary`]) is enforced by [`crate::Instance`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct OneHotConstraint {
    variables: OrderedSet<VariableID>,
}

fn scan_one_hot_members<N: Scalar>(
    variables: &OrderedSet<VariableID>,
    state: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
) -> Result<(Option<VariableID>, OrderedSet<VariableID>), OneHotPropagateError<N>> {
    let one = N::one();
    let mut fixed_to_one: Option<VariableID> = None;
    let mut unfixed: OrderedSet<VariableID> = OrderedSet::new();
    let mut it = variables.iter();
    while let Some(var_id) = it.next() {
        match state.get(var_id) {
            None => {
                unfixed.insert(var_id);
            }
            Some(val) => {
                let two_val = val.add_ref(val);
                if one.le_ref(&two_val) && tol.approx_eq(val, &one) {
                    if let Some(first) = fixed_to_one {
                        return Err(OneHotPropagateError::MultipleFixedToOne(first, var_id));
                    }
                    fixed_to_one = Some(var_id);
                } else if two_val.lt_ref(&one) && tol.approx_is_zero(val) {
                    // Valid ~0 member.
                } else {
                    return Err(OneHotPropagateError::InvalidFixedValue(var_id, val.clone()));
                }
            }
        }
    }
    Ok((fixed_to_one, unfixed))
}

fn set_all_zero<N: Scalar>(unfixed: &OrderedSet<VariableID>) -> OrderedMap<VariableID, N> {
    let mut additional: OrderedMap<VariableID, N> = OrderedMap::new();
    let mut it = unfixed.iter();
    while let Some(var_id) = it.next() {
        additional.insert(var_id, N::zero());
    }
    additional
}

fn is_fixed_exact_zero<N: Scalar>(state: &OrderedMap<VariableID, N>, var_id: VariableID) -> bool {
    match state.get(var_id) {
        Some(val) => val.is_zero(),
        None => false,
    }
}

fn retain_nonzero_members<N: Scalar>(
    variables: &OrderedSet<VariableID>,
    state: &OrderedMap<VariableID, N>,
) -> OrderedSet<VariableID> {
    let mut remaining: OrderedSet<VariableID> = OrderedSet::new();
    let mut it = variables.iter();
    while let Some(var_id) = it.next() {
        if !is_fixed_exact_zero(state, var_id) {
            remaining.insert(var_id);
        }
    }
    remaining
}

impl OneHotConstraint {
    /// Construct a one-hot constraint over a non-empty set of variables.
    pub fn new(variables: OrderedSet<VariableID>) -> Result<Self, OneHotConstraintError> {
        if variables.is_empty() {
            return Err(OneHotConstraintError::EmptyVariables);
        }
        Ok(Self { variables })
    }

    /// Borrow the ordered set of member variables.
    pub fn variables(&self) -> &OrderedSet<VariableID> {
        &self.variables
    }

    /// Consume the constraint and return its ordered set of member variables.
    pub fn into_variables(self) -> OrderedSet<VariableID> {
        self.variables
    }

    /// Propagate fixed variable values in `state` through this one-hot constraint.
    ///
    /// Matches `ommx::OneHotConstraint<Created>::propagate` semantics:
    /// - Rejects tolerances with `2 * eps >= 1` (`atol >= 0.5`).
    /// - Classifies fixed values as `~1` (`2*v >= 1 && |v - 1| <= eps`) or
    ///   `~0` (`2*v < 1 && |v| <= eps`); anything else returns `InvalidFixedValue`.
    /// - If one member is `~1`, returns `Consumed` and derives `0` for all
    ///   unfixed members.
    /// - If two members are `~1`, returns `MultipleFixedToOne`.
    /// - If all members are `~0`, returns `AllFixedToZero`.
    /// - If exactly one member is unfixed, returns `Consumed` and derives `1`
    ///   for that member.
    /// - Otherwise returns `Active` with exact-zero fixed members removed
    ///   (retaining approximate zeros so violation semantics are preserved).
    pub fn propagate<N: Scalar>(
        self,
        state: &OrderedMap<VariableID, N>,
        tol: &Tolerance<N>,
    ) -> Result<(OneHotPropagateOutcome, OrderedMap<VariableID, N>), OneHotPropagateError<N>> {
        let two_eps = tol.eps().add_ref(tol.eps());
        if !two_eps.lt_ref(&N::one()) {
            return Err(OneHotPropagateError::ToleranceTooLarge);
        }

        let (fixed_to_one, unfixed) = scan_one_hot_members(&self.variables, state, tol)?;

        if fixed_to_one.is_some() {
            let additional = set_all_zero(&unfixed);
            return Ok((OneHotPropagateOutcome::Consumed(self), additional));
        }

        if unfixed.is_empty() {
            return Err(OneHotPropagateError::AllFixedToZero);
        }

        if unfixed.len() == 1 {
            let mut it = unfixed.iter();
            if let Some(sole) = it.next() {
                let mut additional: OrderedMap<VariableID, N> = OrderedMap::new();
                additional.insert(sole, N::one());
                return Ok((OneHotPropagateOutcome::Consumed(self), additional));
            }
        }

        let remaining = retain_nonzero_members(&self.variables, state);
        Ok((
            OneHotPropagateOutcome::Active(OneHotConstraint {
                variables: remaining,
            }),
            OrderedMap::new(),
        ))
    }
}
