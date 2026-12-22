//! Decision variable kinds and bound-normalized variable descriptors.

use crate::{Bound, Scalar, Tolerance};

/// Domain kind of a decision variable.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Hash))]
#[non_exhaustive]
pub enum Kind {
    /// Continuous real/rational variable in `[lower, upper]`.
    Continuous,
    /// Integer-valued variable in `[lower, upper] ∩ ℤ`.
    Integer,
    /// Binary variable in `{0, 1} ∩ [lower, upper]`.
    Binary,
    /// Semi-continuous variable in `{0} ∪ [lower, upper]`.
    SemiContinuous,
    /// Semi-integer variable in `{0} ∪ ([lower, upper] ∩ ℤ)`.
    SemiInteger,
    /// Explicitly enumerated finite domain (represented in `ommx-core` by its
    /// convex-hull bound; unsupported by interval indicator Big-M lowering).
    FiniteDomain,
}

impl Kind {
    /// Normalize `bound` for consistency with `self` under `tol`.
    ///
    /// - For [`Kind::Binary`], tests whether `0` and `1` belong to `bound`
    ///   under `tol`:
    ///   - neither in `bound` → `None` (inconsistent binary domain),
    ///   - only `0` → `Some([0, 0])`,
    ///   - only `1` → `Some([1, 1])`,
    ///   - both `0` and `1` → `Some([0, 1])`.
    /// - For all other kinds, returns `Some(bound)`.
    pub fn consistent_bound<N: Scalar>(
        self,
        interval: Bound<N>,
        tol: &Tolerance<N>,
    ) -> Option<Bound<N>> {
        match self {
            Kind::Binary => {
                let zero = N::zero();
                let one = N::one();
                let has_zero = interval.contains(&zero, tol);
                let has_one = interval.contains(&one, tol);
                match (has_zero, has_one) {
                    (false, false) => None,
                    (true, false) => Some(Bound::zero()),
                    (false, true) => Some(Bound::one()),
                    (true, true) => Some(Bound::of_binary()),
                }
            }
            Kind::Continuous | Kind::Integer | Kind::SemiContinuous | Kind::SemiInteger => {
                Some(interval)
            }
            Kind::FiniteDomain => None,
        }
    }

    /// Exact mathematical bound normalization for `self` without tolerance expansion.
    ///
    /// - For [`Kind::Continuous`], [`Kind::SemiContinuous`], and
    ///   [`Kind::FiniteDomain`], preserves `interval` (hosts owning an explicit
    ///   finite value set filter it via `PromotionView::clip_variable_bound`).
    /// - For [`Kind::Integer`], rounds `lower` up (`⌈lower⌉ = -⌊-lower⌋`) and
    ///   `upper` down (`⌊upper⌋`), returning `None` if empty.
    /// - For [`Kind::Binary`], intersects with `[0, 1]` and rounds to integers.
    /// - For [`Kind::SemiInteger`], rounds the interval or falls back to `[0, 0]`.
    #[allow(clippy::question_mark)]
    pub fn consistent_bound_exact<N: Scalar>(self, interval: Bound<N>) -> Option<Bound<N>> {
        match self {
            Kind::Continuous | Kind::SemiContinuous | Kind::FiniteDomain => Some(interval),
            Kind::Integer => integer_bound_exact(&interval),
            Kind::Binary => {
                let intersected = match interval.intersection(&Bound::of_binary()) {
                    Some(b) => b,
                    None => return None,
                };
                integer_bound_exact(&intersected)
            }
            Kind::SemiInteger => match integer_bound_exact(&interval) {
                Some(b) => Some(b),
                None => Some(Bound::zero()),
            },
        }
    }
}

#[allow(clippy::question_mark)]
fn integer_bound_exact<N: Scalar>(interval: &Bound<N>) -> Option<Bound<N>> {
    let lower = match interval.lower() {
        None => None,
        Some(l) => {
            let neg_l = l.neg_ref();
            let fl = match neg_l.floor_ref() {
                Some(v) => v,
                None => return None,
            };
            let c = fl.neg_ref();
            if c.is_zero() {
                Some(N::zero())
            } else {
                Some(c)
            }
        }
    };
    let upper = match interval.upper() {
        None => None,
        Some(u) => {
            let fl = match u.floor_ref() {
                Some(v) => v,
                None => return None,
            };
            if fl.is_zero() {
                Some(N::zero())
            } else {
                Some(fl)
            }
        }
    };
    #[allow(clippy::manual_ok_err)]
    match Bound::new(lower, upper) {
        Ok(b) => Some(b),
        Err(_) => None,
    }
}

/// Error returned when constructing a [`DecisionVariable`].
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum DecisionVariableError {
    /// The provided bound is inconsistent with the variable's [`Kind`]
    /// (for example, a [`Kind::Binary`] variable whose bound contains neither `0` nor `1`).
    BoundInconsistentWithKind,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for DecisionVariableError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecisionVariableError::BoundInconsistentWithKind => {
                f.write_str("decision variable bound is inconsistent with its kind")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for DecisionVariableError {}

/// Mathematical definition of a decision variable (domain kind + normalized bound).
///
/// Modeling metadata (`name`, `subscripts`, `description`, `parameters`) is
/// intentionally kept outside `ommx-core`.
///
/// # Invariants
/// - `bound` satisfies [`Bound`]'s interval invariants.
/// - If `kind == Kind::Binary`, `bound` is normalized to `[0, 1]`, `[0, 0]`, or `[1, 1]`.
///
/// Enforced by [`DecisionVariable::new`] and the kind-specific constructors.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct DecisionVariable<N> {
    kind: Kind,
    bound: Bound<N>,
}

impl<N: Scalar> DecisionVariable<N> {
    /// Validate and construct a decision variable, normalizing `interval` against `kind`.
    pub fn new(
        kind: Kind,
        interval: Bound<N>,
        tol: &Tolerance<N>,
    ) -> Result<Self, DecisionVariableError> {
        let normalized = match kind.consistent_bound(interval, tol) {
            Some(b) => b,
            None => return Err(DecisionVariableError::BoundInconsistentWithKind),
        };
        Ok(Self {
            kind,
            bound: normalized,
        })
    }

    /// Construct a standard binary variable in `[0, 1]`.
    #[inline]
    pub fn binary() -> Self {
        Self {
            kind: Kind::Binary,
            bound: Bound::of_binary(),
        }
    }

    /// Construct a continuous variable with the given bound.
    #[inline]
    pub fn continuous(bound: Bound<N>) -> Self {
        Self {
            kind: Kind::Continuous,
            bound,
        }
    }

    /// Construct an integer variable with the given bound.
    #[inline]
    pub fn integer(bound: Bound<N>) -> Self {
        Self {
            kind: Kind::Integer,
            bound,
        }
    }

    /// Construct a semi-continuous variable with the given bound.
    pub fn semi_continuous(bound: Bound<N>) -> Self {
        Self {
            kind: Kind::SemiContinuous,
            bound,
        }
    }

    /// Construct a semi-integer variable with the given bound.
    pub fn semi_integer(interval: Bound<N>) -> Self {
        Self {
            kind: Kind::SemiInteger,
            bound: interval,
        }
    }

    /// Construct a finite-domain variable descriptor carrying its convex-hull bound.
    pub fn finite_domain(interval: Bound<N>) -> Self {
        Self {
            kind: Kind::FiniteDomain,
            bound: interval,
        }
    }

    /// Check whether `value` is consistent with this variable's domain for
    /// binary/bound fixings under `tol`.
    ///
    /// - Requires `value.is_finite()`.
    /// - For [`Kind::Binary`], requires `self.bound.contains(value, tol)` and
    ///   `tol.approx_is_zero(value) || tol.approx_eq(value, &N::one())`.
    /// - For [`Kind::Continuous`], [`Kind::Integer`], and [`Kind::FiniteDomain`],
    ///   checks `self.bound.contains(value, tol)` (for `FiniteDomain`, checking
    ///   its convex-hull bound is a sound necessary condition for infeasibility
    ///   while exact finite-set membership remains owned by the outer host).
    /// - For [`Kind::SemiContinuous`] and [`Kind::SemiInteger`], accepts `0` or `bound`.
    pub fn check_value_consistency(&self, value: &N, tol: &Tolerance<N>) -> bool {
        if !value.is_finite() {
            return false;
        }
        match self.kind {
            Kind::Binary => {
                if !self.bound.contains(value, tol) {
                    return false;
                }
                let one = N::one();
                tol.approx_is_zero(value) || tol.approx_eq(value, &one)
            }
            Kind::Continuous | Kind::Integer | Kind::FiniteDomain => {
                self.bound.contains(value, tol)
            }
            Kind::SemiContinuous | Kind::SemiInteger => {
                tol.approx_is_zero(value) || self.bound.contains(value, tol)
            }
        }
    }

    /// Return the variable's domain [`Kind`].
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Borrow the variable's normalized [`Bound`].
    pub fn bound(&self) -> &Bound<N> {
        &self.bound
    }

    /// Intersect this variable's bound with `interval` and normalize exactly
    /// for its [`Kind`], returning `None` if the clipped domain is empty.
    #[allow(clippy::question_mark)]
    pub fn clip_bound_exact(&self, interval: &Bound<N>) -> Option<Bound<N>> {
        let intersected = match self.bound.intersection(interval) {
            Some(b) => b,
            None => return None,
        };
        self.kind.consistent_bound_exact(intersected)
    }

    /// Return a copy of this variable carrying the validated clipped `interval`.
    pub(crate) fn with_bound(&self, interval: Bound<N>) -> Self {
        Self {
            kind: self.kind,
            bound: interval,
        }
    }
}
