//! Generic nonempty closed interval bounds with explicit unbounded endpoints.

use crate::{Scalar, Tolerance};

/// Error returned when constructing or computing a [`Bound`].
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum BoundError {
    /// A finite endpoint or scaling factor was NaN or infinite, or interval
    /// arithmetic overflowed to a non-finite value.
    NonFiniteEndpoint,
    /// `lower > upper` for two finite endpoints.
    UpperSmallerThanLower,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for BoundError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            BoundError::NonFiniteEndpoint => {
                f.write_str("bound endpoint or scale factor must be finite")
            }
            BoundError::UpperSmallerThanLower => {
                f.write_str("bound lower endpoint must not exceed upper endpoint")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for BoundError {}

/// A nonempty closed interval `[lower, upper]` with explicit unbounded sides.
///
/// `lower: None` represents `-∞` and `upper: None` represents `+∞`, so invalid
/// infinities (`lower = +∞` or `upper = -∞`) are unrepresentable at the type
/// level and exact rational types without infinities are supported natively.
///
/// # Invariants
/// - Every `Some(x)` endpoint satisfies `x.is_finite()`.
/// - Whenever both `lower = Some(l)` and `upper = Some(u)`, `l.le_ref(u)` holds.
///
/// Enforced by [`Bound::new`] and all constructors and interval operations.
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Bound<N> {
    lower: Option<N>,
    upper: Option<N>,
}

impl<N: Clone> Clone for Bound<N> {
    #[allow(clippy::manual_map)] // Avoid Option::as_ref / Option::clone external stubs in Aeneas.
    fn clone(&self) -> Self {
        let lower = match &self.lower {
            Some(v) => Some(v.clone()),
            None => None,
        };
        let upper = match &self.upper {
            Some(v) => Some(v.clone()),
            None => None,
        };
        Self { lower, upper }
    }
}

impl<N: Scalar> Default for Bound<N> {
    fn default() -> Self {
        Self::unbounded()
    }
}

impl<N: Scalar> Bound<N> {
    /// Validate and construct an interval bound.
    #[inline]
    pub fn new(lower: Option<N>, upper: Option<N>) -> Result<Self, BoundError> {
        if let Some(ref l) = lower {
            if !l.is_finite() {
                return Err(BoundError::NonFiniteEndpoint);
            }
        }
        if let Some(ref u) = upper {
            if !u.is_finite() {
                return Err(BoundError::NonFiniteEndpoint);
            }
        }
        if let (Some(ref l), Some(ref u)) = (&lower, &upper) {
            if !l.le_ref(u) {
                return Err(BoundError::UpperSmallerThanLower);
            }
        }
        Ok(Self { lower, upper })
    }

    /// Unbounded interval `(-∞, +∞)`.
    pub fn unbounded() -> Self {
        Self {
            lower: None,
            upper: None,
        }
    }

    /// Singleton interval `[value, value]`.
    pub fn point(value: N) -> Result<Self, BoundError> {
        if !value.is_finite() {
            return Err(BoundError::NonFiniteEndpoint);
        }
        let upper = value.clone();
        Ok(Self {
            lower: Some(value),
            upper: Some(upper),
        })
    }

    /// Singleton zero interval `[0, 0]`.
    pub fn zero() -> Self {
        Self {
            lower: Some(N::zero()),
            upper: Some(N::zero()),
        }
    }

    /// Singleton one interval `[1, 1]`.
    pub fn one() -> Self {
        Self {
            lower: Some(N::one()),
            upper: Some(N::one()),
        }
    }

    /// Binary variable interval `[0, 1]`.
    #[inline]
    pub fn of_binary() -> Self {
        Self {
            lower: Some(N::zero()),
            upper: Some(N::one()),
        }
    }

    /// Finite lower endpoint, or `None` for `-∞`.
    #[inline]
    pub fn lower(&self) -> Option<&N> {
        match &self.lower {
            Some(v) => Some(v),
            None => None,
        }
    }

    /// Finite upper endpoint, or `None` for `+∞`.
    #[inline]
    pub fn upper(&self) -> Option<&N> {
        match &self.upper {
            Some(v) => Some(v),
            None => None,
        }
    }

    /// Returns `true` iff both endpoints are finite.
    pub fn is_finite(&self) -> bool {
        self.lower.is_some() && self.upper.is_some()
    }

    /// Structural equality using [`Scalar::eq_ref`].
    pub fn eq_ref(&self, rhs: &Self) -> bool {
        let lower_eq = match (&self.lower, &rhs.lower) {
            (None, None) => true,
            (Some(a), Some(b)) => a.eq_ref(b),
            _ => false,
        };
        if !lower_eq {
            return false;
        }
        match (&self.upper, &rhs.upper) {
            (None, None) => true,
            (Some(a), Some(b)) => a.eq_ref(b),
            _ => false,
        }
    }

    /// Exact interval intersection `self ∩ rhs`, returning `None` if empty.
    pub fn intersection(&self, rhs: &Self) -> Option<Self> {
        let lower = match (&self.lower, &rhs.lower) {
            (Some(a), Some(b)) => {
                if a.le_ref(b) {
                    Some(b.clone())
                } else {
                    Some(a.clone())
                }
            }
            (Some(a), None) => Some(a.clone()),
            (None, Some(b)) => Some(b.clone()),
            (None, None) => None,
        };
        let upper = match (&self.upper, &rhs.upper) {
            (Some(a), Some(b)) => {
                if a.le_ref(b) {
                    Some(a.clone())
                } else {
                    Some(b.clone())
                }
            }
            (Some(a), None) => Some(a.clone()),
            (None, Some(b)) => Some(b.clone()),
            (None, None) => None,
        };
        match (&lower, &upper) {
            (Some(l), Some(u)) if !l.le_ref(u) => None,
            _ => Some(Self { lower, upper }),
        }
    }

    /// Check whether `value` satisfies this interval bound under `tol`.
    ///
    /// `value` must be finite, and each finite endpoint must satisfy
    /// `tol.approx_le(lower, value)` and `tol.approx_le(value, upper)`.
    /// Comparing endpoints directly via `approx_le` avoids spurious overflow on
    /// wide intervals such as `[-f64::MAX, f64::MAX]`.
    /// At `Tolerance::exact()` over `ℚ`, this reduces to `lower <= value <= upper`.
    pub fn contains(&self, value: &N, tol: &Tolerance<N>) -> bool {
        if !value.is_finite() {
            return false;
        }
        if let Some(ref l) = self.lower {
            if !tol.approx_le(l, value) {
                return false;
            }
        }
        if let Some(ref u) = self.upper {
            if !tol.approx_le(value, u) {
                return false;
            }
        }
        true
    }

    /// Minkowski sum of two intervals (`self + rhs`).
    ///
    /// An unbounded side absorbs any finite endpoint on the same side. Returns
    /// `Err(BoundError::NonFiniteEndpoint)` if adding two finite endpoints
    /// overflows to a non-finite value.
    pub fn add_ref(&self, rhs: &Self) -> Result<Self, BoundError> {
        let lower = match (&self.lower, &rhs.lower) {
            (Some(a), Some(b)) => Some(a.add_ref(b)),
            _ => None,
        };
        let upper = match (&self.upper, &rhs.upper) {
            (Some(a), Some(b)) => Some(a.add_ref(b)),
            _ => None,
        };
        Self::new(lower, upper)
    }

    /// Image of this interval under multiplication by `scalar`.
    ///
    /// Matches `OMMXProof.Bound.scale`:
    /// - `!scalar.is_finite()` returns `Err(BoundError::NonFiniteEndpoint)`.
    /// - `scalar == 0` returns `[0, 0]` even for unbounded intervals.
    /// - `scalar > 0` scales `[l, u]` to `[scalar * l, scalar * u]`.
    /// - `scalar < 0` flips and scales `[l, u]` to `[scalar * u, scalar * l]`.
    pub fn scale_ref(&self, scalar: &N) -> Result<Self, BoundError> {
        if !scalar.is_finite() {
            return Err(BoundError::NonFiniteEndpoint);
        }
        if scalar.is_zero() {
            return Ok(Self::zero());
        }
        let zero = N::zero();
        if zero.lt_ref(scalar) {
            let lower = match &self.lower {
                Some(l) => Some(scalar.mul_ref(l)),
                None => None,
            };
            let upper = match &self.upper {
                Some(u) => Some(scalar.mul_ref(u)),
                None => None,
            };
            Self::new(lower, upper)
        } else {
            let lower = match &self.upper {
                Some(u) => Some(scalar.mul_ref(u)),
                None => None,
            };
            let upper = match &self.lower {
                Some(l) => Some(scalar.mul_ref(l)),
                None => None,
            };
            Self::new(lower, upper)
        }
    }
}
