//! Read-only [`PromotionView`] boundary, One-Hot promotion planner, and
//! substitution-aware One-Hot reification.
//!
//! All planning and reification logic here is generic over both the scalar `N`
//! and a lightweight read-only view `V: PromotionView<N>`, so `ommx::Instance`
//! can delegate directly without copying untouched rows or fixed-value tables
//! while Lean proofs apply to every consistent view implementation.

use crate::{
    Bound, Coefficient, Constraint, ConstraintID, DecisionVariable, Equality,
    IndicatorPropagateError, Kind, Linear, LinearError, OneHotConstraint, OneHotConstraintID,
    OneHotPropagateError, OrderedMap, OrderedSet, Scalar, Sos1PropagateError, Tolerance,
    VariableID,
};

/// Result of looking up a regular constraint row in a [`PromotionView`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum RegularRowLookup<N> {
    /// No active regular constraint with the requested ID exists.
    Missing,
    /// An active regular constraint exists, but its function is not linear.
    NonLinear {
        /// Comparison relation of the active non-linear row.
        equality: Equality,
    },
    /// An active linear regular constraint.
    Linear(Constraint<N>),
}

/// Minimal read-only instance view consumed by promotion and reification planners.
///
/// Intentionally associated-type-free for clean Aeneas extraction.
pub trait PromotionView<N> {
    /// Look up a decision variable's domain definition.
    fn decision_variable(&self, var_id: VariableID) -> Option<DecisionVariable<N>>;

    /// Clip a decision variable's domain to `interval` and return the resulting
    /// convex-hull bound, or `None` if `var_id` is absent or the clipped domain
    /// is empty.
    ///
    /// Hosts with richer domain representations (such as `Kind::FiniteDomain`)
    /// filter their exact value set here and return the tightened hull bound.
    fn clip_variable_bound(&self, var_id: VariableID, interval: &Bound<N>) -> Option<Bound<N>>;

    /// Look up a decision variable's current fixed value, if any.
    fn fixed_value(&self, var_id: VariableID) -> Option<N>;

    /// Returns `true` iff `var_id` is currently a dependent variable target.
    fn is_dependent(&self, var_id: VariableID) -> bool;

    /// Look up an active regular constraint row.
    fn regular_row(&self, row_id: ConstraintID) -> RegularRowLookup<N>;

    /// Returns `true` iff `selector` appears in any active solver input
    /// (objective, regular constraints other than `cardinality`/`upper_link`/`lower_link`,
    /// or any active indicator, one-hot, or SOS1 constraint).
    fn selector_used_outside(
        &self,
        selector: VariableID,
        cardinality: ConstraintID,
        upper_link: Option<ConstraintID>,
        lower_link: Option<ConstraintID>,
    ) -> bool;

    /// Return the next numeric constraint ID available for allocation, or `None`
    /// if `u64::MAX` is already used or reserved.
    fn next_constraint_id(&self) -> Option<u64>;
}

/// Error returned when a single regular row fails native One-Hot promotion checks.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum OneHotPromotionError<N> {
    /// The requested source constraint ID is not an active regular constraint.
    ConstraintNotFound(ConstraintID),
    /// The active source constraint is not an `EqualToZero` constraint.
    NotEqualityToZero(ConstraintID),
    /// The active source constraint's function is not exactly linear.
    NotLinear(ConstraintID),
    /// The active linear equality has no variable terms.
    EmptySupport(ConstraintID),
    /// A variable in the row's support is absent from `decision_variables`.
    MissingVariable(VariableID),
    /// A variable in the row's support does not have [`Kind::Binary`].
    NonBinaryMember(VariableID, Kind),
    /// The row's variable terms do not share one common coefficient.
    UnequalCoefficients(ConstraintID),
    /// The row's constant term is not `-common_coefficient`.
    UnexpectedConstant {
        /// Source regular constraint ID.
        source_constraint_id: ConstraintID,
        /// Actual constant term of the row.
        actual: N,
        /// Expected constant term (`-common_coefficient`).
        expected: N,
    },
    /// Allocating fresh [`OneHotConstraintID`]s for the compatible batch would overflow `u64::MAX`.
    ConstraintIDExhausted {
        /// Source regular constraint ID that passed individual checks.
        source_constraint_id: ConstraintID,
        /// Number of compatible rows in the batch.
        promotion_count: usize,
    },
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> core::fmt::Display for OneHotPromotionError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ConstraintNotFound(id) => {
                write!(f, "Active regular constraint {id:?} was not found")
            }
            Self::NotEqualityToZero(id) => {
                write!(f, "Regular constraint {id:?} is not an equality-to-zero constraint")
            }
            Self::NotLinear(id) => {
                write!(f, "Regular constraint {id:?} is not exactly linear")
            }
            Self::EmptySupport(id) => {
                write!(f, "Regular constraint {id:?} has no one-hot members")
            }
            Self::MissingVariable(id) => {
                write!(f, "One-hot promotion member {id:?} is not a decision variable")
            }
            Self::NonBinaryMember(id, _) => {
                write!(f, "One-hot promotion member {id:?} must be binary")
            }
            Self::UnequalCoefficients(id) => write!(
                f,
                "Regular constraint {id:?} does not use one common coefficient for all one-hot members"
            ),
            Self::UnexpectedConstant {
                source_constraint_id,
                actual,
                expected,
            } => write!(
                f,
                "Regular constraint {source_constraint_id:?} has constant coefficient {actual:?}, expected {expected:?}"
            ),
            Self::ConstraintIDExhausted { .. } => write!(
                f,
                "Cannot allocate OneHot constraint IDs for the compatible promotion batch: constraint ID space exhausted"
            ),
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> std::error::Error for OneHotPromotionError<N> {}

/// Planned One-Hot promotion for one validated regular source row.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct PlannedOneHot {
    /// Source active regular constraint ID to deactivate.
    pub source_constraint_id: ConstraintID,
    /// Freshly allocated target [`OneHotConstraintID`].
    pub one_hot_constraint_id: OneHotConstraintID,
    /// Validated structural [`OneHotConstraint`].
    pub one_hot_constraint: OneHotConstraint,
}

/// Outcome for one source row after substitution-aware reification and promotion.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum ReifiedPromotion<Id, E> {
    /// Native promotion succeeded (unit propagation may subsequently consume it).
    Promoted(Id),
    /// Every claimed variable is fixed after applying derived fixes.
    Determined,
    /// The source row stays regular and at least one claimed variable remains unfixed.
    LeftRegular,
    /// The source row, domains, and fixed values alone prove infeasibility.
    Infeasible(ConstraintID),
    /// The claimed formulation could not be verified (no infeasibility claim).
    Rejected(E),
}

/// Non-infeasibility rejection reason for a single One-Hot reification request.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum OneHotReifyError<N> {
    /// Native One-Hot promotion rejected the row.
    Promotion(OneHotPromotionError<N>),
    /// Expected an active linear `EqualToZero` row at the requested ID.
    ExpectedActiveLinearEquality(ConstraintID),
    /// Binary reification requires `2 * eps < 1` (`atol < 0.5`).
    ToleranceTooLarge,
    /// A claimed member variable is missing or not [`Kind::Binary`].
    ExpectedBinaryMember(ConstraintID, VariableID),
    /// A claimed binary member has a fixed value other than exact `0` or `1`.
    NonCanonicalFixedValue(VariableID, N),
    /// The active row's support does not match the unfixed claimed members.
    UnexpectedRemainingVariables(ConstraintID),
    /// The active row's remaining terms do not share one common coefficient.
    UnequalCoefficients(ConstraintID),
    /// The active row's constant is unexpected and may still admit a binary sum.
    UnexpectedConstant(ConstraintID),
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> core::fmt::Display for OneHotReifyError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Promotion(e) => write!(f, "{e}"),
            Self::ExpectedActiveLinearEquality(id) => {
                write!(f, "Expected an active linear EqualToZero row at {id:?}")
            }
            Self::ToleranceTooLarge => write!(f, "Binary reification requires atol < 0.5"),
            Self::ExpectedBinaryMember(cid, vid) => {
                write!(f, "Expected binary {vid:?} in {cid:?}")
            }
            Self::NonCanonicalFixedValue(vid, _) => {
                write!(f, "Noncanonical fixed value for {vid:?}")
            }
            Self::UnexpectedRemainingVariables(cid) => {
                write!(f, "Unexpected remaining variables in {cid:?}")
            }
            Self::UnequalCoefficients(cid) => {
                write!(f, "Unequal OneHot coefficients in {cid:?}")
            }
            Self::UnexpectedConstant(cid) => {
                write!(f, "Unexpected OneHot constant in {cid:?}")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> std::error::Error for OneHotReifyError<N> {}

/// Typed infeasibility certificate returned when combining or propagating
/// derived fixes across a reification batch proves a contradiction.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum BatchInfeasibility<N> {
    /// A derived value violates the variable's declared domain.
    ValueOutsideDomain(VariableID, N),
    /// Two requests derived incompatible values for the same variable.
    ConflictingDerivedFixes {
        /// Variable receiving conflicting derived values.
        variable_id: VariableID,
        /// Earlier derived value.
        first: N,
        /// Conflicting derived value.
        second: N,
    },
    /// Unit propagation through active one-hot constraints reached a conflict.
    PropagationConflict(OneHotPropagateError<N>),
    /// Unit propagation through active SOS1 constraints reached a conflict.
    Sos1PropagationConflict(Sos1PropagateError<N>),
    /// A derived fixing conflicted with an already-stored fixed value.
    ConflictingFixedValue {
        /// Variable with conflicting values.
        variable_id: VariableID,
        /// Existing fixed value.
        existing: N,
        /// Conflicting derived value.
        derived: N,
    },
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Display + core::fmt::Debug> core::fmt::Display for BatchInfeasibility<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ValueOutsideDomain(var, value) => {
                write!(f, "{var:?} = {value} is outside its domain")
            }
            Self::ConflictingDerivedFixes {
                variable_id,
                first,
                second,
            } => write!(
                f,
                "Requests derive both {first} and {second} for {variable_id:?}"
            ),
            Self::PropagationConflict(e) => write!(f, "{e}"),
            Self::Sos1PropagationConflict(e) => write!(f, "{e}"),
            Self::ConflictingFixedValue {
                variable_id,
                existing,
                derived,
            } => write!(
                f,
                "Conflicting variable fixings for {variable_id:?}: existing={existing}, new={derived}"
            ),
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Display + core::fmt::Debug> std::error::Error for BatchInfeasibility<N> {}

/// Operational (non-infeasibility) error during batch fix application.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum BatchOperationalError<N> {
    /// Non-certifying one-hot propagation error (e.g. tolerance too large,
    /// invalid value, or H1 sub-tolerance promotion safeguard).
    Propagation(OneHotPropagateError<N>),
    /// Non-certifying SOS1 propagation error.
    Sos1Propagation(Sos1PropagateError<N>),
    /// Indicator propagation error during derived-fix application.
    IndicatorPropagation(IndicatorPropagateError<N>),
    /// Evaluating a constant dependency produced a value inconsistent with the
    /// dependent variable's domain.
    DependencyValueInconsistent(VariableID, N),
    /// Linear partial-evaluation error (non-finite overflow).
    Linear(LinearError),
    /// Constraint ID space was exhausted while promoting an active indicator.
    ConstraintIDExhausted,
    /// A fixed variable still appeared in an active expression or constraint.
    FixedVariableRemainsActive(VariableID),
    /// Propagation fuel was exhausted before reaching a fixed point.
    FuelExhausted,
}

/// Outer error returned by [`crate::Instance::reify_and_promote_one_hot`].
///
/// Only [`ReifyBatchError::Infeasible`] certifies that the input instance has
/// no feasible solution.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum ReifyBatchError<N> {
    /// Certified infeasibility of the input instance.
    Infeasible(BatchInfeasibility<N>),
    /// Operational failure making no infeasibility claim.
    Operational(BatchOperationalError<N>),
}

/// Read-only plan returned by [`plan_reify_and_promote_one_hot`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct OneHotReificationPlan<N> {
    /// Per-request outcomes (before `LeftRegular` -> `Determined` upgrade).
    pub outcomes:
        OrderedMap<ConstraintID, ReifiedPromotion<OneHotConstraintID, OneHotReifyError<N>>>,
    /// Validated native One-Hot promotions to commit atomically.
    pub promotions: Vec<PlannedOneHot>,
    /// Merged, domain-validated derived variable fixings to apply after promotions.
    pub derived_fixes: OrderedMap<VariableID, N>,
}

pub(crate) fn advance_next_id_check(mut next: Option<u64>, count: usize) -> bool {
    let mut i: usize = 0;
    while i < count {
        match next {
            Some(v) => {
                next = v.checked_add(1);
            }
            None => return false,
        }
        i += 1;
    }
    true
}

fn collect_binary_support<N: Scalar, V: PromotionView<N>>(
    view: &V,
    terms: &OrderedMap<VariableID, Coefficient<N>>,
) -> Result<OrderedSet<VariableID>, OneHotPromotionError<N>> {
    let mut support: OrderedSet<VariableID> = OrderedSet::new();
    let mut it = terms.iter();
    while let Some((var_id, _)) = it.next() {
        let dv = match view.decision_variable(var_id) {
            Some(v) => v,
            None => return Err(OneHotPromotionError::MissingVariable(var_id)),
        };
        let kind = dv.kind();
        if kind != Kind::Binary {
            return Err(OneHotPromotionError::NonBinaryMember(var_id, kind));
        }
        support.insert(var_id);
    }
    Ok(support)
}

fn check_common_coeff<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    expected: &N,
) -> bool {
    let mut it = terms.iter();
    while let Some((_, coeff)) = it.next() {
        if !coeff.value().eq_ref(expected) {
            return false;
        }
    }
    true
}

/// Validate a single active regular row for native One-Hot promotion.
pub fn build_one_hot_promotion_candidate<N: Scalar, V: PromotionView<N>>(
    view: &V,
    source_id: ConstraintID,
) -> Result<OneHotConstraint, OneHotPromotionError<N>> {
    let row = match view.regular_row(source_id) {
        RegularRowLookup::Missing => {
            return Err(OneHotPromotionError::ConstraintNotFound(source_id))
        }
        RegularRowLookup::NonLinear { equality } => {
            if equality != Equality::EqualToZero {
                return Err(OneHotPromotionError::NotEqualityToZero(source_id));
            }
            return Err(OneHotPromotionError::NotLinear(source_id));
        }
        RegularRowLookup::Linear(c) => c,
    };
    if row.equality() != Equality::EqualToZero {
        return Err(OneHotPromotionError::NotEqualityToZero(source_id));
    }
    let terms = row.function().terms();
    let mut first_it = terms.iter();
    let common_val = match first_it.next() {
        Some((_, c)) => c.value().clone(),
        None => return Err(OneHotPromotionError::EmptySupport(source_id)),
    };
    let support = collect_binary_support(view, terms)?;
    if !check_common_coeff(terms, &common_val) {
        return Err(OneHotPromotionError::UnequalCoefficients(source_id));
    }
    let expected_const = common_val.neg_ref();
    let actual_const = row.function().constant_term();
    if !actual_const.eq_ref(&expected_const) {
        return Err(OneHotPromotionError::UnexpectedConstant {
            source_constraint_id: source_id,
            actual: actual_const.clone(),
            expected: expected_const,
        });
    }
    match OneHotConstraint::new(support) {
        Ok(oh) => Ok(oh),
        Err(_) => Err(OneHotPromotionError::EmptySupport(source_id)),
    }
}

fn check_one_hot_candidates<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedSet<ConstraintID>,
) -> (
    OrderedMap<ConstraintID, Result<OneHotConstraint, OneHotPromotionError<N>>>,
    usize,
) {
    let mut checked: OrderedMap<ConstraintID, Result<OneHotConstraint, OneHotPromotionError<N>>> =
        OrderedMap::new();
    let mut promotion_count: usize = 0;
    let mut it = request.iter();
    while let Some(source_id) = it.next() {
        let res = build_one_hot_promotion_candidate(view, source_id);
        if res.is_ok() {
            promotion_count = promotion_count.saturating_add(1);
        }
        checked.insert(source_id, res);
    }
    (checked, promotion_count)
}

fn reject_for_id_exhaustion<N: Scalar>(
    checked: &OrderedMap<ConstraintID, Result<OneHotConstraint, OneHotPromotionError<N>>>,
    promotion_count: usize,
) -> OrderedMap<ConstraintID, Result<PlannedOneHot, OneHotPromotionError<N>>> {
    let mut out: OrderedMap<ConstraintID, Result<PlannedOneHot, OneHotPromotionError<N>>> =
        OrderedMap::new();
    let mut it = checked.iter();
    while let Some((source_id, res)) = it.next() {
        let entry = match res {
            Ok(_) => Err(OneHotPromotionError::ConstraintIDExhausted {
                source_constraint_id: source_id,
                promotion_count,
            }),
            Err(err) => Err(err.clone()),
        };
        out.insert(source_id, entry);
    }
    out
}

fn allocate_one_hot_ids<N: Scalar>(
    checked: &OrderedMap<ConstraintID, Result<OneHotConstraint, OneHotPromotionError<N>>>,
    mut next_id: Option<u64>,
    promotion_count: usize,
) -> OrderedMap<ConstraintID, Result<PlannedOneHot, OneHotPromotionError<N>>> {
    let mut out: OrderedMap<ConstraintID, Result<PlannedOneHot, OneHotPromotionError<N>>> =
        OrderedMap::new();
    let mut it = checked.iter();
    while let Some((source_id, res)) = it.next() {
        let entry = match res {
            Ok(oh) => match next_id {
                Some(raw) => {
                    next_id = raw.checked_add(1);
                    Ok(PlannedOneHot {
                        source_constraint_id: source_id,
                        one_hot_constraint_id: OneHotConstraintID::new(raw),
                        one_hot_constraint: oh.clone(),
                    })
                }
                None => Err(OneHotPromotionError::ConstraintIDExhausted {
                    source_constraint_id: source_id,
                    promotion_count,
                }),
            },
            Err(err) => Err(err.clone()),
        };
        out.insert(source_id, entry);
    }
    out
}

/// Plan a batch of native One-Hot promotions against any read-only [`PromotionView`].
///
/// Validates every requested source row independently before checking aggregate
/// [`OneHotConstraintID`] capacity. If ID space is exhausted, individual
/// validation rejections are preserved while valid candidates fail with
/// [`OneHotPromotionError::ConstraintIDExhausted`].
pub fn plan_promote_one_hot<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedSet<ConstraintID>,
) -> OrderedMap<ConstraintID, Result<PlannedOneHot, OneHotPromotionError<N>>> {
    let (checked, promotion_count) = check_one_hot_candidates(view, request);
    if !advance_next_id_check(view.next_constraint_id(), promotion_count) {
        return reject_for_id_exhaustion(&checked, promotion_count);
    }
    allocate_one_hot_ids(&checked, view.next_constraint_id(), promotion_count)
}

fn any_member_fixed<N: Scalar, V: PromotionView<N>>(
    view: &V,
    members: &OrderedSet<VariableID>,
) -> bool {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        if view.fixed_value(var_id).is_some() {
            return true;
        }
    }
    false
}

fn terms_keys_eq_set<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    expected: &OrderedSet<VariableID>,
) -> bool {
    let mut t_it = terms.iter();
    let mut s_it = expected.iter();
    loop {
        match (t_it.next(), s_it.next()) {
            (None, None) => return true,
            (Some((tk, _)), Some(sk)) => {
                if tk != sk {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

fn scan_cardinality_members<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    selectors: &OrderedSet<VariableID>,
) -> Result<(OrderedSet<VariableID>, usize), OneHotReifyError<N>> {
    let one = N::one();
    let mut live: OrderedSet<VariableID> = OrderedSet::new();
    let mut ones: usize = 0;
    let mut it = selectors.iter();
    while let Some(var_id) = it.next() {
        let is_binary = match view.decision_variable(var_id) {
            Some(dv) => dv.kind() == Kind::Binary,
            None => false,
        };
        if !is_binary {
            return Err(OneHotReifyError::ExpectedBinaryMember(row_id, var_id));
        }
        match view.fixed_value(var_id) {
            None => {
                live.insert(var_id);
            }
            Some(val) => {
                if val.is_zero() {
                    // Fixed to canonical 0.
                } else if val.eq_ref(&one) {
                    ones = ones.saturating_add(1);
                } else {
                    return Err(OneHotReifyError::NonCanonicalFixedValue(var_id, val));
                }
            }
        }
    }
    Ok((live, ones))
}

fn check_cardinality<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    row_fn: &Linear<N>,
    selectors: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
) -> Result<(OrderedSet<VariableID>, usize), OneHotReifyError<N>> {
    let two_eps = tol.eps().add_ref(tol.eps());
    if !two_eps.lt_ref(&N::one()) {
        return Err(OneHotReifyError::ToleranceTooLarge);
    }
    let (live, ones) = scan_cardinality_members(view, row_id, selectors)?;
    if !terms_keys_eq_set(row_fn.terms(), &live) {
        return Err(OneHotReifyError::UnexpectedRemainingVariables(row_id));
    }
    Ok((live, ones))
}

/// NaN-ignoring minimum matching `f64::min` on IEEE-754 and exact `min` on `ℚ`.
fn min_scalar<N: Scalar>(lhs: &N, rhs: &N) -> N {
    if !rhs.eq_ref(rhs) {
        return lhs.clone();
    }
    if !lhs.eq_ref(lhs) {
        return rhs.clone();
    }
    if lhs.le_ref(rhs) {
        lhs.clone()
    } else {
        rhs.clone()
    }
}

/// NaN-ignoring maximum matching `f64::max` on IEEE-754 and exact `max` on `ℚ`.
fn max_scalar<N: Scalar>(lhs: &N, rhs: &N) -> N {
    if !rhs.eq_ref(rhs) {
        return lhs.clone();
    }
    if !lhs.eq_ref(lhs) {
        return rhs.clone();
    }
    if lhs.le_ref(rhs) {
        rhs.clone()
    } else {
        lhs.clone()
    }
}

fn may_satisfy_binary_sum_loop<N: Scalar>(
    coeff_a: &N,
    const_c: &N,
    count: usize,
    tol: &Tolerance<N>,
) -> bool {
    let neg_eps = tol.eps().neg_ref();
    let mut sum = N::zero();
    let mut lo = const_c.clone();
    let mut hi = const_c.clone();
    let mut i: usize = 0;
    while i < count {
        sum = sum.add_ref(coeff_a);
        let lo_a = lo.add_ref(coeff_a);
        let hi_a = hi.add_ref(coeff_a);
        let sum_c = sum.add_ref(const_c);
        lo = min_scalar(&lo_a, &sum_c);
        hi = max_scalar(&hi_a, &sum_c);
        if lo.le_ref(tol.eps()) && neg_eps.le_ref(&hi) {
            return true;
        }
        i += 1;
    }
    false
}

/// Conservative check for whether `k * coeff_a + const_c` can evaluate within
/// `[-tol.eps(), tol.eps()]` for some integer `0 <= k <= count` in any
/// summation order.
///
/// Over `f64`, bounds every evaluation order of adding `const_c` and `k` copies
/// of `coeff_a` by monotonicity of rounded addition. Over exact `ℚ` with
/// `tol = Tolerance::exact()`, reduces to `∃ k ∈ {0..=count}, k * coeff_a + const_c = 0`.
pub fn may_satisfy_binary_sum<N: Scalar>(
    coeff_a: &N,
    const_c: &N,
    count: usize,
    tol: &Tolerance<N>,
) -> bool {
    if tol.approx_is_zero(const_c) {
        return true;
    }
    may_satisfy_binary_sum_loop(coeff_a, const_c, count, tol)
}

fn stage_zeros_for_live<N: Scalar, V: PromotionView<N>>(
    view: &V,
    live: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
) -> Option<OrderedMap<VariableID, N>> {
    let zero = N::zero();
    let mut local: OrderedMap<VariableID, N> = OrderedMap::new();
    let mut it = live.iter();
    while let Some(var_id) = it.next() {
        let ok = match view.decision_variable(var_id) {
            Some(dv) => dv.check_value_consistency(&zero, tol),
            None => false,
        };
        if !ok {
            return None;
        }
        local.insert(var_id, zero.clone());
    }
    Some(local)
}

/// Internal per-row reification outcome before native promotion and fix merging.
enum OneHotRowReify<N> {
    PendingNative,
    LeftRegular(OrderedMap<VariableID, N>),
    Infeasible(ConstraintID),
    Rejected(OneHotReifyError<N>),
}

fn reify_one_hot_row<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    members: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
) -> OneHotRowReify<N> {
    if !any_member_fixed(view, members) {
        return OneHotRowReify::PendingNative;
    }
    let row = match view.regular_row(row_id) {
        RegularRowLookup::Linear(c) => {
            if c.equality() != Equality::EqualToZero {
                return OneHotRowReify::Rejected(OneHotReifyError::ExpectedActiveLinearEquality(
                    row_id,
                ));
            }
            c
        }
        RegularRowLookup::Missing | RegularRowLookup::NonLinear { .. } => {
            return OneHotRowReify::Rejected(OneHotReifyError::ExpectedActiveLinearEquality(
                row_id,
            ));
        }
    };
    let (live, ones) = match check_cardinality(view, row_id, row.function(), members, tol) {
        Ok(pair) => pair,
        Err(err) => return OneHotRowReify::Rejected(err),
    };
    let const_c = row.function().constant_term();
    let mut first_it = row.function().terms().iter();
    let (first_var, scale_val) = match first_it.next() {
        Some((v, coeff)) => (v, coeff.value().clone()),
        None => {
            if !tol.approx_is_zero(const_c) {
                return OneHotRowReify::Infeasible(row_id);
            }
            return OneHotRowReify::LeftRegular(OrderedMap::new());
        }
    };
    if !check_common_coeff(row.function().terms(), &scale_val) {
        return OneHotRowReify::Rejected(OneHotReifyError::UnequalCoefficients(row_id));
    }
    let neg_a = scale_val.neg_ref();
    if const_c.eq_ref(&neg_a) {
        if live.len() > 1 || tol.approx_is_zero(&scale_val) {
            return OneHotRowReify::PendingNative;
        }
        let one = N::one();
        let ok = match view.decision_variable(first_var) {
            Some(dv) => dv.check_value_consistency(&one, tol),
            None => false,
        };
        if !ok {
            return OneHotRowReify::Infeasible(row_id);
        }
        let mut local: OrderedMap<VariableID, N> = OrderedMap::new();
        local.insert(first_var, one);
        return OneHotRowReify::LeftRegular(local);
    }
    if ones == 1 && const_c.is_zero() && !tol.approx_is_zero(&scale_val) {
        match stage_zeros_for_live(view, &live, tol) {
            Some(local) => return OneHotRowReify::LeftRegular(local),
            None => return OneHotRowReify::Infeasible(row_id),
        }
    }
    if may_satisfy_binary_sum(&scale_val, const_c, live.len(), tol) {
        return OneHotRowReify::Rejected(OneHotReifyError::UnexpectedConstant(row_id));
    }
    OneHotRowReify::Infeasible(row_id)
}

type OneHotOutcomes<N> =
    OrderedMap<ConstraintID, ReifiedPromotion<OneHotConstraintID, OneHotReifyError<N>>>;

type StagedFixes<N> = Vec<(ConstraintID, OrderedMap<VariableID, N>)>;

fn reify_one_hot_requests<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedMap<ConstraintID, OrderedSet<VariableID>>,
    tol: &Tolerance<N>,
) -> (OrderedSet<ConstraintID>, OneHotOutcomes<N>, StagedFixes<N>) {
    let mut pending: OrderedSet<ConstraintID> = OrderedSet::new();
    let mut outcomes: OneHotOutcomes<N> = OrderedMap::new();
    let mut derived: StagedFixes<N> = Vec::new();
    let mut it = request.iter();
    while let Some((row_id, members)) = it.next() {
        match reify_one_hot_row(view, row_id, members, tol) {
            OneHotRowReify::PendingNative => {
                pending.insert(row_id);
            }
            OneHotRowReify::LeftRegular(local) => {
                outcomes.insert(row_id, ReifiedPromotion::LeftRegular);
                if !local.is_empty() {
                    derived.push((row_id, local));
                }
            }
            OneHotRowReify::Infeasible(cid) => {
                outcomes.insert(row_id, ReifiedPromotion::Infeasible(cid));
            }
            OneHotRowReify::Rejected(err) => {
                outcomes.insert(row_id, ReifiedPromotion::Rejected(err));
            }
        }
    }
    (pending, outcomes, derived)
}

fn fold_native_one_hot_plan<N: Scalar>(
    native: &OrderedMap<ConstraintID, Result<PlannedOneHot, OneHotPromotionError<N>>>,
    mut outcomes: OneHotOutcomes<N>,
) -> (OneHotOutcomes<N>, Vec<PlannedOneHot>) {
    let mut promotions: Vec<PlannedOneHot> = Vec::new();
    let mut it = native.iter();
    while let Some((row_id, res)) = it.next() {
        match res {
            Ok(planned) => {
                outcomes.insert(
                    row_id,
                    ReifiedPromotion::Promoted(planned.one_hot_constraint_id),
                );
                promotions.push(planned.clone());
            }
            Err(err) => {
                outcomes.insert(
                    row_id,
                    ReifiedPromotion::Rejected(OneHotReifyError::Promotion(err.clone())),
                );
            }
        }
    }
    (outcomes, promotions)
}

fn check_derived_fix_conflict<N: Scalar>(
    fixes: &OrderedMap<VariableID, N>,
    var_id: VariableID,
    val: &N,
) -> Result<(), BatchInfeasibility<N>> {
    if let Some(old) = fixes.get(var_id) {
        if !old.eq_ref(val) {
            return Err(BatchInfeasibility::ConflictingDerivedFixes {
                variable_id: var_id,
                first: old.clone(),
                second: val.clone(),
            });
        }
    }
    Ok(())
}

fn merge_one_local_map<N: Scalar, V: PromotionView<N>>(
    view: &V,
    local: &OrderedMap<VariableID, N>,
    tol: &Tolerance<N>,
    mut fixes: OrderedMap<VariableID, N>,
) -> Result<OrderedMap<VariableID, N>, BatchInfeasibility<N>> {
    let mut it = local.iter();
    while let Some((var_id, val)) = it.next() {
        let ok = match view.decision_variable(var_id) {
            Some(dv) => dv.check_value_consistency(val, tol),
            None => false,
        };
        if !ok {
            return Err(BatchInfeasibility::ValueOutsideDomain(var_id, val.clone()));
        }
        check_derived_fix_conflict(&fixes, var_id, val)?;
        fixes.insert(var_id, val.clone());
    }
    Ok(fixes)
}

fn is_outcome_rejected<Id, E>(
    outcomes: &OrderedMap<ConstraintID, ReifiedPromotion<Id, E>>,
    row_id: ConstraintID,
) -> bool {
    matches!(outcomes.get(row_id), Some(ReifiedPromotion::Rejected(_)))
}

pub(crate) fn merge_derived_fixes<N: Scalar, V: PromotionView<N>, Id, E>(
    view: &V,
    outcomes: &OrderedMap<ConstraintID, ReifiedPromotion<Id, E>>,
    derived: &StagedFixes<N>,
    tol: &Tolerance<N>,
) -> Result<OrderedMap<VariableID, N>, BatchInfeasibility<N>> {
    let mut fixes: OrderedMap<VariableID, N> = OrderedMap::new();
    let mut i: usize = 0;
    while i < derived.len() {
        let row_id = derived[i].0;
        if !is_outcome_rejected(outcomes, row_id) {
            fixes = merge_one_local_map(view, &derived[i].1, tol, fixes)?;
        }
        i += 1;
    }
    Ok(fixes)
}

/// Plan substitution-aware One-Hot reification and native promotion against
/// any read-only [`PromotionView`].
///
/// Reifies each requested row independently, runs [`plan_promote_one_hot`] on
/// the pending native rows, and merges derived fixes from non-rejected rows.
/// Returns `Err(BatchInfeasibility)` only when the merged derived fixes
/// violate a variable domain or contradict one another across requests.
pub fn plan_reify_and_promote_one_hot<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedMap<ConstraintID, OrderedSet<VariableID>>,
    tol: &Tolerance<N>,
) -> Result<OneHotReificationPlan<N>, BatchInfeasibility<N>> {
    let (pending, initial_outcomes, derived) = reify_one_hot_requests(view, request, tol);
    let native = plan_promote_one_hot(view, &pending);
    let (outcomes, promotions) = fold_native_one_hot_plan(&native, initial_outcomes);
    let derived_fixes = merge_derived_fixes(view, &outcomes, &derived, tol)?;
    Ok(OneHotReificationPlan {
        outcomes,
        promotions,
        derived_fixes,
    })
}

/// Returns `true` iff every claimed member variable has a fixed value in `view`.
pub fn is_one_hot_determined<N: Scalar, V: PromotionView<N>>(
    view: &V,
    members: &OrderedSet<VariableID>,
) -> bool {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        if view.fixed_value(var_id).is_none() {
            return false;
        }
    }
    true
}
