//! Generic scalar numeric trait for exact and floating-point arithmetic.

/// Minimal ordered-ring scalar abstraction for `ommx-core`.
///
/// Designed to support both `Copy` floating-point types (`f64`, `f32`) and
/// heap-allocated exact rationals (`num::BigRational`, which is `Clone + !Copy`),
/// while extracting cleanly to a single Lean typeclass dictionary in Aeneas.
///
/// Implementations must ensure:
/// - `zero()` and `one()` are finite (`is_finite() == true`).
/// - `zero().is_zero() == true` and `!one().is_zero()`.
/// - On finite values, `eq_ref`, `le_ref`, and `lt_ref` agree with a total
///   order compatible with `zero`, `one`, `neg_ref`, `abs_ref`, `add_ref`,
///   `sub_ref`, and `mul_ref`.
pub trait Scalar: Clone {
    /// Additive identity (`0`).
    fn zero() -> Self;

    /// Multiplicative identity (`1`).
    fn one() -> Self;

    /// Returns `true` iff `self` is exactly zero.
    fn is_zero(&self) -> bool;

    /// Returns `true` iff `self` is finite (not NaN and not ±∞).
    ///
    /// Exact rational implementations unconditionally return `true`.
    fn is_finite(&self) -> bool;

    /// Additive inverse (`-self`).
    fn neg_ref(&self) -> Self;

    /// Absolute value (`|self|`).
    fn abs_ref(&self) -> Self;

    /// Addition (`self + rhs`).
    fn add_ref(&self, rhs: &Self) -> Self;

    /// Subtraction (`self - rhs`).
    fn sub_ref(&self, rhs: &Self) -> Self;

    /// Multiplication (`self * rhs`).
    fn mul_ref(&self, rhs: &Self) -> Self;

    /// Equality comparison (`self == rhs`).
    fn eq_ref(&self, rhs: &Self) -> bool;

    /// Less-than-or-equal comparison (`self <= rhs`).
    fn le_ref(&self, rhs: &Self) -> bool;

    /// Strict less-than comparison (`self < rhs`).
    fn lt_ref(&self, rhs: &Self) -> bool;
}
