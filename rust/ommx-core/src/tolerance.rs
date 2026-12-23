//! Generic absolute tolerance abstraction for approximate and exact comparisons.

use crate::Scalar;

/// Error returned when constructing a [`Tolerance`] with an invalid epsilon.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum ToleranceError {
    /// Epsilon was NaN or infinite.
    NonFinite,
    /// Epsilon was strictly negative (rejected by [`Tolerance::new`]).
    Negative,
    /// Epsilon was zero or negative (rejected by [`Tolerance::new_positive`]).
    NonPositive,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for ToleranceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ToleranceError::NonFinite => f.write_str("tolerance must be finite"),
            ToleranceError::Negative => f.write_str("tolerance must be non-negative"),
            ToleranceError::NonPositive => f.write_str("tolerance must be strictly positive"),
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for ToleranceError {}

/// Non-negative finite absolute tolerance for scalar comparisons.
///
/// # Invariants
/// - `eps` is finite (`eps.is_finite()`).
/// - `eps` is non-negative (`N::zero().le_ref(&eps)`).
///
/// For exact rational arithmetic (`num::BigRational` or Lean `ℚ`), use
/// [`Tolerance::exact`] (`eps = 0`). For floating-point arithmetic (`f64`), use
/// [`Tolerance::new_positive`] to enforce a strictly positive tolerance matching
/// `ommx::ATol`.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Tolerance<N> {
    eps: N,
}

impl<N: Scalar> Tolerance<N> {
    /// Construct an exact zero tolerance (`eps = 0`).
    pub fn exact() -> Self {
        Self { eps: N::zero() }
    }

    /// Construct a tolerance accepting any finite `eps >= 0`.
    pub fn new(eps: N) -> Result<Self, ToleranceError> {
        if !eps.is_finite() {
            return Err(ToleranceError::NonFinite);
        }
        let zero = N::zero();
        if eps.lt_ref(&zero) {
            return Err(ToleranceError::Negative);
        }
        Ok(Self { eps })
    }

    /// Construct a strictly positive finite tolerance (`eps > 0`), matching `ommx::ATol`.
    pub fn new_positive(eps: N) -> Result<Self, ToleranceError> {
        if !eps.is_finite() {
            return Err(ToleranceError::NonFinite);
        }
        let zero = N::zero();
        if !zero.lt_ref(&eps) {
            return Err(ToleranceError::NonPositive);
        }
        Ok(Self { eps })
    }

    /// Borrow the underlying non-negative epsilon value.
    #[inline]
    pub fn eps(&self) -> &N {
        &self.eps
    }

    /// Inclusive approximate equality: both operands and `lhs - rhs` are finite
    /// and `|lhs - rhs| <= self.eps`.
    ///
    /// At `eps = 0` on exact rationals, this reduces to `lhs == rhs`.
    #[inline]
    pub fn approx_eq(&self, lhs: &N, rhs: &N) -> bool {
        if !lhs.is_finite() || !rhs.is_finite() {
            return false;
        }
        let diff = lhs.sub_ref(rhs);
        if !diff.is_finite() {
            return false;
        }
        diff.abs_ref().le_ref(&self.eps)
    }

    /// Inclusive approximate zero check: `self.approx_eq(value, &N::zero())`.
    pub fn approx_is_zero(&self, value: &N) -> bool {
        let zero = N::zero();
        self.approx_eq(value, &zero)
    }

    /// Inclusive approximate less-than-or-equal check on finite scalars:
    /// `(lhs.is_finite() && rhs.is_finite() && lhs < rhs) || self.approx_eq(lhs, rhs)`.
    ///
    /// Non-finite operands (`NaN`, `±inf`) always return `false`.
    /// At `eps = 0` on exact rationals, this reduces to `lhs <= rhs`.
    pub fn approx_le(&self, lhs: &N, rhs: &N) -> bool {
        if lhs.is_finite() && rhs.is_finite() && lhs.lt_ref(rhs) {
            return true;
        }
        self.approx_eq(lhs, rhs)
    }
}
