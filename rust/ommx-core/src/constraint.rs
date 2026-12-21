//! Optimization sense and regular affine constraints.

use crate::Linear;

/// Optimization direction of an instance's objective function.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Hash))]
pub enum Sense {
    /// Minimize the objective value.
    Minimize,
    /// Maximize the objective value.
    Maximize,
}

/// Comparison relation of a normalized constraint (`f(x) = 0` or `f(x) <= 0`).
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Hash))]
pub enum Equality {
    /// Equality constraint `f(x) = 0`.
    EqualToZero,
    /// Inequality constraint `f(x) <= 0`.
    LessThanOrEqualToZero,
}

/// A regular affine constraint (`function == 0` or `function <= 0`).
///
/// # Invariants
/// - `function` satisfies [`Linear`]'s invariants (finite constant, sorted
///   finite non-zero coefficients).
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Constraint<N> {
    equality: Equality,
    function: Linear<N>,
}

impl<N> Constraint<N> {
    /// Construct a constraint with the given relation and affine body.
    pub fn new(equality: Equality, function: Linear<N>) -> Self {
        Self { equality, function }
    }

    /// Construct an equality constraint `function = 0`.
    pub fn equal_to_zero(function: Linear<N>) -> Self {
        Self {
            equality: Equality::EqualToZero,
            function,
        }
    }

    /// Construct an inequality constraint `function <= 0`.
    pub fn less_than_or_equal_to_zero(function: Linear<N>) -> Self {
        Self {
            equality: Equality::LessThanOrEqualToZero,
            function,
        }
    }

    /// Return the constraint's comparison relation.
    #[inline]
    pub fn equality(&self) -> Equality {
        self.equality
    }

    /// Borrow the constraint's affine body.
    #[inline]
    pub fn function(&self) -> &Linear<N> {
        &self.function
    }
}
