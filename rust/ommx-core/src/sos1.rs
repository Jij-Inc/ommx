//! SOS1 constraints and canonical selector dependencies.

use crate::collections::OrderedSet;
use crate::VariableID;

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
}
