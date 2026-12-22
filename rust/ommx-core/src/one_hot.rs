//! One-hot constraints (exactly one binary variable in a non-empty set equals 1).

use crate::{OrderedSet, VariableID};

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
}
