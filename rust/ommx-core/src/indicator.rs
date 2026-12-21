//! Indicator constraints (`y = trigger_value => f(x) <= 0` or `= 0`).

use crate::{Constraint, Equality, Linear, OrderedMap, Scalar, Tolerance, VariableID};

/// Binary value of the indicator variable that activates an [`IndicatorConstraint`].
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Hash))]
pub enum IndicatorTriggerValue {
    /// Constraint body is enforced when `y = 0`.
    Zero,
    /// Constraint body is enforced when `y = 1`.
    One,
}

/// Outcome of propagating fixed values through an [`IndicatorConstraint`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum IndicatorPropagateOutcome<N> {
    /// Trigger variable remains unfixed; the body was partially evaluated.
    Active(IndicatorConstraint<N>),
    /// Trigger variable was fixed to the non-triggering value (vacuous).
    Deactivated,
    /// Trigger variable was fixed to the triggering value; body becomes a regular constraint.
    PromotedToRegular(Constraint<N>),
}

/// Error returned when propagating fixed values through an [`IndicatorConstraint`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum IndicatorPropagateError<N> {
    /// The indicator trigger variable was fixed to a value not interpretable as binary.
    InvalidTriggerValue(VariableID, N),
    /// Partial evaluation of the indicator body overflowed to a non-finite value.
    ArithmeticOverflow,
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Display> core::fmt::Display for IndicatorPropagateError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            IndicatorPropagateError::InvalidTriggerValue(var_id, val) => {
                write!(
                    f,
                    "indicator variable {var_id} has invalid binary value {val}"
                )
            }
            IndicatorPropagateError::ArithmeticOverflow => {
                f.write_str("arithmetic overflow while partially evaluating indicator body")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug + core::fmt::Display> std::error::Error for IndicatorPropagateError<N> {}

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

impl<N: Scalar> IndicatorConstraint<N> {
    /// Propagate fixed variable values through this indicator constraint.
    ///
    /// - If `indicator_variable` is fixed to the triggering value, partially
    ///   evaluates the body and returns [`IndicatorPropagateOutcome::PromotedToRegular`].
    /// - If `indicator_variable` is fixed to the non-triggering value, returns
    ///   [`IndicatorPropagateOutcome::Deactivated`].
    /// - If `indicator_variable` is unfixed, partially evaluates the body and
    ///   returns [`IndicatorPropagateOutcome::Active`].
    pub fn propagate(
        &self,
        fixed: &OrderedMap<VariableID, N>,
        tol: &Tolerance<N>,
    ) -> Result<IndicatorPropagateOutcome<N>, IndicatorPropagateError<N>> {
        if let Some(val) = fixed.get(self.indicator_variable) {
            let zero = N::zero();
            let one = N::one();
            let is_zero = tol.approx_eq(val, &zero);
            let is_one = tol.approx_eq(val, &one);
            if !val.is_finite() || (!is_zero && !is_one) {
                return Err(IndicatorPropagateError::InvalidTriggerValue(
                    self.indicator_variable,
                    val.clone(),
                ));
            }
            let active = match self.trigger_value {
                IndicatorTriggerValue::Zero => is_zero,
                IndicatorTriggerValue::One => is_one,
            };
            if active {
                let body = match self.function.partial_evaluate(fixed) {
                    Ok(f) => f,
                    Err(_) => return Err(IndicatorPropagateError::ArithmeticOverflow),
                };
                return Ok(IndicatorPropagateOutcome::PromotedToRegular(
                    Constraint::new(self.equality, body),
                ));
            }
            return Ok(IndicatorPropagateOutcome::Deactivated);
        }
        let body = match self.function.partial_evaluate(fixed) {
            Ok(f) => f,
            Err(_) => return Err(IndicatorPropagateError::ArithmeticOverflow),
        };
        Ok(IndicatorPropagateOutcome::Active(Self::new(
            self.indicator_variable,
            self.trigger_value,
            self.equality,
            body,
        )))
    }
}
