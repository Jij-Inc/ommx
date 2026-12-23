//! Validated finite non-zero scalar coefficients for linear/polynomial terms.

use crate::Scalar;
use core::ops::{Add, Mul, Neg, Sub};

/// Error returned when constructing or computing a [`Coefficient`].
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum CoefficientError {
    /// Value was exactly zero (zero terms are omitted from sparse expressions).
    Zero,
    /// Value was NaN or infinite (e.g. due to floating-point overflow).
    NonFinite,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for CoefficientError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            CoefficientError::Zero => f.write_str("coefficient must be non-zero"),
            CoefficientError::NonFinite => f.write_str("coefficient must be finite"),
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for CoefficientError {}

/// A validated finite, non-zero scalar coefficient.
///
/// # Invariants
/// - `self.0.is_finite()` is always `true`.
/// - `self.0.is_zero()` is always `false`.
///
/// Enforced by [`Coefficient::try_new`], [`Coefficient::one`], and every
/// arithmetic method. Addition, subtraction, and multiplication return
/// `Result<Option<Coefficient<N>>, CoefficientError>`, where `Ok(None)` signals
/// exact cancellation/underflow to zero and `Err(CoefficientError::NonFinite)`
/// signals overflow to a non-finite value.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Coefficient<N>(N);

impl<N: Scalar> Coefficient<N> {
    /// Validate and construct a finite, non-zero coefficient.
    #[inline]
    pub fn try_new(value: N) -> Result<Self, CoefficientError> {
        if !value.is_finite() {
            return Err(CoefficientError::NonFinite);
        }
        if value.is_zero() {
            return Err(CoefficientError::Zero);
        }
        Ok(Self(value))
    }

    /// Multiplicative identity coefficient (`1`).
    pub fn one() -> Self {
        Self(N::one())
    }

    /// Borrow the underlying scalar value.
    #[inline]
    pub fn value(&self) -> &N {
        &self.0
    }

    /// Consume the wrapper and return the underlying scalar value.
    #[inline]
    pub fn into_inner(self) -> N {
        self.0
    }

    /// Negate the coefficient (`-self`). Negating a finite non-zero scalar
    /// remains finite and non-zero.
    pub fn neg_ref(&self) -> Self {
        Self(self.0.neg_ref())
    }

    /// Absolute value of the coefficient (`|self|`).
    pub fn abs_ref(&self) -> Self {
        Self(self.0.abs_ref())
    }

    fn classify(value: N) -> Result<Option<Self>, CoefficientError> {
        if !value.is_finite() {
            return Err(CoefficientError::NonFinite);
        }
        if value.is_zero() {
            return Ok(None);
        }
        Ok(Some(Self(value)))
    }

    /// Checked coefficient addition (`self + rhs`).
    pub fn add_ref(&self, rhs: &Self) -> Result<Option<Self>, CoefficientError> {
        Self::classify(self.0.add_ref(&rhs.0))
    }

    /// Checked coefficient subtraction (`self - rhs`).
    pub fn sub_ref(&self, rhs: &Self) -> Result<Option<Self>, CoefficientError> {
        Self::classify(self.0.sub_ref(&rhs.0))
    }

    /// Checked coefficient multiplication (`self * rhs`).
    pub fn mul_ref(&self, rhs: &Self) -> Result<Option<Self>, CoefficientError> {
        Self::classify(self.0.mul_ref(&rhs.0))
    }
}

impl<N: Scalar> Neg for Coefficient<N> {
    type Output = Self;

    fn neg(self) -> Self::Output {
        self.neg_ref()
    }
}

impl<N: Scalar> Add for Coefficient<N> {
    type Output = Result<Option<Self>, CoefficientError>;

    fn add(self, rhs: Self) -> Self::Output {
        self.add_ref(&rhs)
    }
}

impl<N: Scalar> Sub for Coefficient<N> {
    type Output = Result<Option<Self>, CoefficientError>;

    fn sub(self, rhs: Self) -> Self::Output {
        self.sub_ref(&rhs)
    }
}

impl<N: Scalar> Mul for Coefficient<N> {
    type Output = Result<Option<Self>, CoefficientError>;

    fn mul(self, rhs: Self) -> Self::Output {
        self.mul_ref(&rhs)
    }
}
