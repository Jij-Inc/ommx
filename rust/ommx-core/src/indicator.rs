//! Indicator constraints (`y = trigger_value => f(x) <= 0` or `= 0`).

use crate::{Equality, Linear, VariableID};

/// Binary value of the indicator variable that activates an [`IndicatorConstraint`].
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Hash))]
pub enum IndicatorTriggerValue {
    /// Constraint body is enforced when `y = 0`.
    Zero,
    /// Constraint body is enforced when `y = 1`.
    One,
}

/// An affine indicator constraint: `y = trigger_value => f(x) <equality> 0`.
///
/// # Invariants
/// - `function` satisfies [`Linear`]'s invariants.
/// - Instance-level ownership (`indicator_variable` exists and has
///   [`crate::Kind::Binary`], and all variables in `function` exist) is
///   enforced by [`crate::Instance`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct IndicatorConstraint<N> {
    indicator_variable: VariableID,
    trigger_value: IndicatorTriggerValue,
    equality: Equality,
    function: Linear<N>,
}

impl<N> IndicatorConstraint<N> {
    /// Construct an indicator constraint.
    pub fn new(
        indicator_variable: VariableID,
        trigger_value: IndicatorTriggerValue,
        equality: Equality,
        function: Linear<N>,
    ) -> Self {
        Self {
            indicator_variable,
            trigger_value,
            equality,
            function,
        }
    }

    /// Return the binary indicator variable ID (`y`).
    pub fn indicator_variable(&self) -> VariableID {
        self.indicator_variable
    }

    /// Return the trigger value (`Zero` or `One`) that activates the body.
    pub fn trigger_value(&self) -> IndicatorTriggerValue {
        self.trigger_value
    }

    /// Return the body's comparison relation (`EqualToZero` or `LessThanOrEqualToZero`).
    pub fn equality(&self) -> Equality {
        self.equality
    }

    /// Borrow the affine body `f(x)`.
    pub fn function(&self) -> &Linear<N> {
        &self.function
    }
}
