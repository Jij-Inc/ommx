//! View-generic SOS1 Big-M promotion planner and substitution-aware SOS1
//! reification.
//!
//! All validation, bound tightening, conflict reconciliation, and reification
//! logic is generic over both the scalar `N` and any read-only
//! [`PromotionView<N>`], keeping `ommx` and `ommx-core` on one shared verified
//! implementation.

use crate::promotion::{advance_next_id_check, merge_derived_fixes};
use crate::{
    BatchInfeasibility, Bound, ConstraintID, Equality, Kind, Linear, OrderedMap, OrderedSet,
    PromotionView, RegularRowLookup, ReifiedPromotion, Scalar, Sos1Constraint, Sos1ConstraintID,
    Tolerance, VariableID,
};

/// Claimed selector role for one member of an SOS1 Big-M formulation.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum Sos1BigMSelectorClaim {
    /// The member itself is claimed to be a binary selector.
    Reused,
    /// A separate private binary selector is claimed for the member.
    Fresh {
        /// Private binary selector associated with the member.
        selector: VariableID,
        /// Upper link (`a * member + b * selector <= 0` with `a > 0, b < 0`), when present.
        upper_link: Option<ConstraintID>,
        /// Lower link (`a * member + b * selector <= 0` with `a < 0, b < 0`), when present.
        lower_link: Option<ConstraintID>,
    },
    /// Treat the selector as private if it is neither fixed, dependent, nor
    /// used in active solver input outside the cardinality and its links;
    /// otherwise promote the selector itself as a binary `Reused` member.
    FreshIfIsolated {
        /// Candidate private binary selector associated with the member.
        selector: VariableID,
        /// Upper link, when present.
        upper_link: Option<ConstraintID>,
        /// Lower link, when present.
        lower_link: Option<ConstraintID>,
    },
}

impl Sos1BigMSelectorClaim {
    /// Return `(selector, upper_link, lower_link)` for `Fresh` or `FreshIfIsolated`,
    /// or `None` for `Reused`.
    pub fn linked_selector(
        self,
    ) -> Option<(VariableID, Option<ConstraintID>, Option<ConstraintID>)> {
        match self {
            Sos1BigMSelectorClaim::Reused => None,
            Sos1BigMSelectorClaim::Fresh {
                selector,
                upper_link,
                lower_link,
            }
            | Sos1BigMSelectorClaim::FreshIfIsolated {
                selector,
                upper_link,
                lower_link,
            } => Some((selector, upper_link, lower_link)),
        }
    }

    /// Return the selector variable ID representing `member` under this claim.
    pub fn selector_id(self, member: VariableID) -> VariableID {
        match self.linked_selector() {
            Some((selector, _, _)) => selector,
            None => member,
        }
    }
}

/// Which Big-M link side is being validated.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug))]
pub enum Sos1LinkSide {
    /// Upper Big-M link (`a * x + b * y <= 0` with `a > 0, b < 0`).
    Upper,
    /// Lower Big-M link (`a * x + b * y <= 0` with `a < 0, b < 0`).
    Lower,
}

impl Sos1LinkSide {
    fn is_required<N: Scalar>(self, interval: &Bound<N>) -> bool {
        let zero = N::zero();
        match self {
            Sos1LinkSide::Upper => match interval.upper() {
                Some(u) => zero.lt_ref(u),
                None => true,
            },
            Sos1LinkSide::Lower => match interval.lower() {
                Some(l) => l.lt_ref(&zero),
                None => true,
            },
        }
    }

    fn member_coefficient_has_expected_sign<N: Scalar>(self, coeff: &N) -> bool {
        let zero = N::zero();
        match self {
            Sos1LinkSide::Upper => zero.lt_ref(coeff),
            Sos1LinkSide::Lower => coeff.lt_ref(&zero),
        }
    }
}

/// Reason why a candidate fresh selector cannot be absorbed as private.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug))]
pub enum SelectorObstacle {
    /// Selector already has a fixed value.
    Fixed,
    /// Selector is already a dependency target.
    Dependent,
    /// Selector is referenced by active solver input outside the formulation rows.
    UsedOutside,
}

/// Non-infeasibility rejection reason for a single SOS1 Big-M native promotion request.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum Sos1PromotionError<N> {
    /// Two claims resolved to the same SOS1 member after `FreshIfIsolated` fallback.
    DuplicateResolvedMember(VariableID),
    /// The request contains no members.
    EmptyMembers,
    /// A fresh selector collides with a promoted member ID.
    SelectorCollidesWithMember(VariableID, VariableID),
    /// A fresh selector is assigned to more than one member.
    DuplicateFreshSelector(VariableID, VariableID),
    /// A claimed member variable is not registered in `decision_variables`.
    MemberNotRegistered(VariableID),
    /// A claimed fresh selector variable is not registered in `decision_variables`.
    SelectorNotRegistered(VariableID),
    /// A claimed fresh selector does not have [`Kind::Binary`].
    SelectorNotBinary(VariableID, Kind),
    /// A claimed link constraint is not active.
    LinkNotActive(ConstraintID, Sos1LinkSide),
    /// A claimed link constraint is not `LessThanOrEqualToZero`.
    LinkNotLeZero(ConstraintID, Sos1LinkSide, Equality),
    /// A claimed link constraint is not linear.
    LinkNotLinear(ConstraintID, Sos1LinkSide),
    /// A claimed link constraint does not have exact two-variable homogeneous shape.
    LinkWrongShape(ConstraintID, VariableID, VariableID, Sos1LinkSide),
    /// A claimed link constraint has the wrong member-coefficient sign.
    LinkWrongMemberSign(ConstraintID, VariableID, N, Sos1LinkSide),
    /// A claimed link constraint does not have a strictly negative selector coefficient.
    LinkNonNegativeSelectorCoeff(ConstraintID, VariableID, N, Sos1LinkSide),
    /// A claimed link does not have a finite positive normalized Big-M.
    LinkNonFiniteBigM(ConstraintID, Sos1LinkSide),
    /// A claimed link yields no finite representable bound endpoint.
    LinkNoFiniteRepresentableBound(ConstraintID),
    /// The claimed links leave an empty member or selector domain after clipping.
    InfeasibleLinkBounds(VariableID),
    /// Clipping the derived bound against the variable's kind failed.
    InvalidClippedBound(VariableID),
    /// A member still has non-finite bounds after link tightening.
    MemberNonFiniteBound(VariableID),
    /// A member has an unsupported variable kind (`SemiContinuous` or `SemiInteger`).
    MemberUnsupportedKind(VariableID, Kind),
    /// A member is already fixed.
    MemberIsFixed(VariableID),
    /// A member is already a dependency target.
    MemberIsDependent(VariableID),
    /// A `Reused` member does not have [`Kind::Binary`].
    ReusedMemberNotBinary(VariableID, Kind),
    /// A `Binary` member was claimed as `Fresh` instead of `Reused`.
    BinaryMemberMustBeReused(VariableID),
    /// A fresh selector's domain cannot represent the member's canonical nonzero indicator.
    SelectorCannotRepresentIndicator(VariableID, VariableID),
    /// A member is missing a required upper or lower Big-M link.
    MissingRequiredLink(VariableID, VariableID, Sos1LinkSide),
    /// A regular constraint ID is claimed for more than one role in the same formulation.
    DuplicateFormulationRow(ConstraintID, VariableID, VariableID, Sos1LinkSide),
    /// A claimed link does not cover the tightened member domain (`|a| * endpoint > -b`).
    LinkDoesNotCoverDomain(ConstraintID, VariableID, Sos1LinkSide),
    /// A claimed link overflows to a non-finite residual at a domain corner.
    LinkNonFiniteResidual(ConstraintID, VariableID, Sos1LinkSide),
    /// The cardinality constraint was also claimed as a member link.
    CardinalityAlsoClaimedAsLink(ConstraintID),
    /// The cardinality constraint is not active.
    CardinalityNotActive(ConstraintID),
    /// The cardinality constraint does not match `sum(selectors) - 1 <= 0` exactly.
    CardinalityWrongShape(ConstraintID),
    /// A surviving `Fresh` selector cannot be absorbed as private.
    FreshSelectorObstacle(VariableID, SelectorObstacle),
    /// Two individually valid requests consume at least one common regular row.
    RowConflict {
        /// Cardinality constraint ID of this request.
        cardinality: ConstraintID,
        /// Overlapping regular constraint IDs.
        overlapping_rows: OrderedSet<ConstraintID>,
    },
    /// Allocating fresh [`Sos1ConstraintID`]s for the compatible batch would overflow `u64::MAX`.
    ConstraintIDExhausted {
        /// Cardinality constraint ID of this request.
        cardinality: ConstraintID,
        /// Number of surviving compatible promotions.
        survivor_count: usize,
    },
}

#[cfg(any(test, feature = "std-fmt"))]
impl Sos1LinkSide {
    fn name(self) -> &'static str {
        match self {
            Self::Upper => "upper",
            Self::Lower => "lower",
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> core::fmt::Display for Sos1PromotionError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::DuplicateResolvedMember(v) => write!(f, "Duplicate resolved SOS1 member {v:?}"),
            Self::EmptyMembers => {
                write!(f, "SOS1 Big-M promotion request must contain at least one member")
            }
            Self::SelectorCollidesWithMember(_, s) => {
                write!(f, "Fresh SOS1 selector {s:?} collides with a promoted member")
            }
            Self::DuplicateFreshSelector(_, s) => {
                write!(f, "Fresh SOS1 selector {s:?} is assigned to more than one member")
            }
            Self::MemberNotRegistered(m) => {
                write!(f, "SOS1 Big-M promotion member {m:?} is not registered")
            }
            Self::SelectorNotRegistered(s) => {
                write!(f, "Fresh SOS1 selector {s:?} is not registered")
            }
            Self::SelectorNotBinary(s, _) => write!(f, "Fresh SOS1 selector {s:?} is not binary"),
            Self::LinkNotActive(id, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} is not active",
                side.name()
            ),
            Self::LinkNotLeZero(id, side, _) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} is not a less-than-or-equal-to-zero row",
                side.name()
            ),
            Self::LinkNotLinear(id, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} is not linear",
                side.name()
            ),
            Self::LinkWrongShape(id, _, _, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} must contain exactly the member and selector terms with no constant",
                side.name()
            ),
            Self::LinkWrongMemberSign(id, _, _, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} has the wrong member-coefficient sign",
                side.name()
            ),
            Self::LinkNonNegativeSelectorCoeff(id, _, _, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} must have a negative selector coefficient",
                side.name()
            ),
            Self::LinkNonFiniteBigM(id, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} does not have a finite positive Big-M after normalization",
                side.name()
            ),
            Self::LinkNoFiniteRepresentableBound(_) => {
                write!(f, "SOS1 link has no finite representable bound")
            }
            Self::InfeasibleLinkBounds(m) => {
                write!(f, "SOS1 links are infeasible over member {m:?}'s domain")
            }
            Self::InvalidClippedBound(v) => {
                write!(f, "Clipped SOS1 bound for {v:?} is inconsistent with its kind")
            }
            Self::MemberNonFiniteBound(m) => {
                write!(f, "SOS1 Big-M promotion member {m:?} does not have finite bounds")
            }
            Self::MemberUnsupportedKind(m, _) => write!(
                f,
                "SOS1 Big-M promotion member {m:?} has an unsupported semi-variable kind"
            ),
            Self::MemberIsFixed(m) => write!(f, "SOS1 Big-M promotion member {m:?} is fixed"),
            Self::MemberIsDependent(m) => {
                write!(f, "SOS1 Big-M promotion member {m:?} is a dependency target")
            }
            Self::ReusedMemberNotBinary(m, _) => {
                write!(f, "Reused SOS1 selector {m:?} is not binary")
            }
            Self::BinaryMemberMustBeReused(m) => {
                write!(f, "Binary SOS1 member {m:?} must be reused")
            }
            Self::SelectorCannotRepresentIndicator(_, s) => write!(
                f,
                "Fresh SOS1 selector {s:?} cannot represent the member's canonical nonzero indicator"
            ),
            Self::MissingRequiredLink(m, _, side) => write!(
                f,
                "SOS1 member {m:?} is missing its required {} link",
                side.name()
            ),
            Self::DuplicateFormulationRow(id, _, _, _) => write!(
                f,
                "Regular constraint {id:?} is claimed for more than one SOS1 formulation role"
            ),
            Self::LinkDoesNotCoverDomain(id, _, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} does not cover the member domain",
                side.name()
            ),
            Self::LinkNonFiniteResidual(id, _, side) => write!(
                f,
                "Claimed SOS1 {} link constraint {id:?} has a non-finite residual on the member domain",
                side.name()
            ),
            Self::CardinalityAlsoClaimedAsLink(_) => {
                write!(f, "SOS1 cardinality constraint is also claimed as a member link")
            }
            Self::CardinalityNotActive(id) => {
                write!(f, "Claimed SOS1 cardinality constraint {id:?} is not active")
            }
            Self::CardinalityWrongShape(id) => write!(
                f,
                "Claimed SOS1 cardinality constraint {id:?} does not match the canonical row exactly"
            ),
            Self::FreshSelectorObstacle(s, obstacle) => {
                let cause = match obstacle {
                    SelectorObstacle::Fixed => "fixed",
                    SelectorObstacle::Dependent => "a dependency target",
                    SelectorObstacle::UsedOutside => {
                        "used by active solver input outside the claimed formulation rows"
                    }
                };
                write!(f, "Fresh SOS1 selector {s:?} is {cause}")
            }
            Self::RowConflict {
                cardinality,
                overlapping_rows,
            } => write!(
                f,
                "SOS1 Big-M formulation with cardinality constraint {} conflicts with another individually valid request: consumed regular rows {:?}",
                cardinality.into_inner(),
                overlapping_rows.as_raw_btreeset()
            ),
            Self::ConstraintIDExhausted { .. } => write!(
                f,
                "Cannot allocate SOS1 constraint IDs for the compatible promotion batch: constraint ID space exhausted"
            ),
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> std::error::Error for Sos1PromotionError<N> {}

/// Non-infeasibility rejection reason for a single SOS1 reification request.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum Sos1ReifyError<N> {
    /// Native SOS1 Big-M promotion rejected the formulation.
    Promotion(Sos1PromotionError<N>),
    /// Expected an active linear `<= 0` cardinality row.
    ExpectedActiveLinearLe(ConstraintID),
    /// Two claims in the request share the same selector variable ID.
    RepeatedSelector(ConstraintID),
    /// Binary reification requires `2 * eps < 1` (`atol < 0.5`).
    ToleranceTooLarge,
    /// A claimed selector is missing or not [`Kind::Binary`].
    ExpectedBinarySelector(ConstraintID, VariableID),
    /// A claimed selector has a fixed value other than exact `0` or `1`.
    NonCanonicalFixedValue(VariableID, N),
    /// The active cardinality row's support does not match the unfixed selectors.
    UnexpectedRemainingVariables(ConstraintID),
    /// The active cardinality row does not match `sum(live) + ones - 1 <= 0`.
    UnexpectedCardinalityRow(ConstraintID),
    /// Two claims collapsed to the same member key during reduction.
    DuplicateMember(VariableID),
    /// Expected an active linear `<= 0` substituted link row.
    ExpectedActiveLinearLeLink(ConstraintID),
    /// A substituted link did not have the expected single-selector negative shape.
    UnexpectedSubstitutedLink(ConstraintID),
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> core::fmt::Display for Sos1ReifyError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Promotion(e) => write!(f, "{e}"),
            Self::ExpectedActiveLinearLe(id) | Self::ExpectedActiveLinearLeLink(id) => {
                write!(
                    f,
                    "Expected an active linear LessThanOrEqualToZero row at {id:?}"
                )
            }
            Self::RepeatedSelector(id) => write!(f, "Repeated selector in {id:?}"),
            Self::ToleranceTooLarge => write!(f, "Binary reification requires atol < 0.5"),
            Self::ExpectedBinarySelector(cid, vid) => {
                write!(f, "Expected binary {vid:?} in {cid:?}")
            }
            Self::NonCanonicalFixedValue(vid, _) => {
                write!(f, "Noncanonical fixed value for {vid:?}")
            }
            Self::UnexpectedRemainingVariables(cid) => {
                write!(f, "Unexpected remaining variables in {cid:?}")
            }
            Self::UnexpectedCardinalityRow(cid) => {
                write!(f, "Unexpected SOS1 cardinality row at {cid:?}")
            }
            Self::DuplicateMember(vid) => write!(f, "Duplicate member {vid:?}"),
            Self::UnexpectedSubstitutedLink(id) => {
                write!(f, "Unexpected substituted link {id:?}")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> std::error::Error for Sos1ReifyError<N> {}

/// Fully validated SOS1 Big-M promotion ready to commit to an instance.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct PlannedSos1BigM<N> {
    /// Cardinality constraint ID of the source formulation.
    pub source_constraint_id: ConstraintID,
    /// Freshly allocated target [`Sos1ConstraintID`].
    pub sos1_constraint_id: Sos1ConstraintID,
    /// Validated structural [`Sos1Constraint`].
    pub sos1_constraint: Sos1Constraint,
    /// All active regular rows consumed by this formulation (cardinality + links).
    pub relaxed_constraint_ids: OrderedSet<ConstraintID>,
    /// Absorbed fresh selectors keyed by `member_id -> selector_id`.
    pub fresh_selectors: OrderedMap<VariableID, VariableID>,
    /// Per-candidate exact bound tightenings derived from its validated links.
    pub tightened_bounds: OrderedMap<VariableID, Bound<N>>,
}

/// Result of planning a batch of native SOS1 Big-M promotions.
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Clone, PartialEq, Eq))]
pub struct Sos1BatchPlan<N> {
    /// One entry per requested cardinality ID.
    pub entries: OrderedMap<ConstraintID, Result<PlannedSos1BigM<N>, Sos1PromotionError<N>>>,
    /// Joint intersection of `tightened_bounds` across all surviving entries.
    pub tightened_bounds: OrderedMap<VariableID, Bound<N>>,
}

/// Read-only plan returned by [`plan_reify_and_promote_sos1_big_m`].
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, Clone, PartialEq, Eq))]
pub struct Sos1ReificationPlan<N> {
    /// Per-request outcomes (before `LeftRegular` -> `Determined` upgrade).
    pub outcomes: OrderedMap<ConstraintID, ReifiedPromotion<Sos1ConstraintID, Sos1ReifyError<N>>>,
    /// Validated native SOS1 Big-M promotions to commit atomically.
    pub promotions: Vec<PlannedSos1BigM<N>>,
    /// Joint intersection of `tightened_bounds` across all promoted entries.
    pub tightened_bounds: OrderedMap<VariableID, Bound<N>>,
    /// Merged, domain-validated derived variable fixings to apply after promotions.
    pub derived_fixes: OrderedMap<VariableID, N>,
}

/// Internal candidate prior to batch conflict reconciliation and ID allocation.
#[derive(Clone)]
struct Sos1Candidate<N> {
    tightened_bounds: OrderedMap<VariableID, Bound<N>>,
    fresh_selectors: OrderedMap<VariableID, VariableID>,
    relaxed_constraint_ids: OrderedSet<ConstraintID>,
    sos1_constraint: Sos1Constraint,
}

type Sos1Claims = OrderedMap<VariableID, Sos1BigMSelectorClaim>;
type Sos1Outcomes<N> =
    OrderedMap<ConstraintID, ReifiedPromotion<Sos1ConstraintID, Sos1ReifyError<N>>>;
type StagedFixes<N> = Vec<(ConstraintID, OrderedMap<VariableID, N>)>;

fn scalar_from_usize<N: Scalar>(n: usize) -> N {
    let mut acc = N::zero();
    let one = N::one();
    let mut i: usize = 0;
    while i < n {
        acc = acc.add_ref(&one);
        i += 1;
    }
    acc
}

fn selector_obstacle<N: Scalar, V: PromotionView<N>>(
    view: &V,
    selector: VariableID,
    cardinality: ConstraintID,
    upper_link: Option<ConstraintID>,
    lower_link: Option<ConstraintID>,
) -> Option<SelectorObstacle> {
    if view.fixed_value(selector).is_some() {
        return Some(SelectorObstacle::Fixed);
    }
    if view.is_dependent(selector) {
        return Some(SelectorObstacle::Dependent);
    }
    if view.selector_used_outside(selector, cardinality, upper_link, lower_link) {
        return Some(SelectorObstacle::UsedOutside);
    }
    None
}

fn sos1_link_coefficients<N: Scalar, V: PromotionView<N>>(
    view: &V,
    link_cid: ConstraintID,
    member: VariableID,
    selector: VariableID,
    side: Sos1LinkSide,
) -> Result<(N, N), Sos1PromotionError<N>> {
    let row = match view.regular_row(link_cid) {
        RegularRowLookup::Missing => return Err(Sos1PromotionError::LinkNotActive(link_cid, side)),
        RegularRowLookup::NonLinear { equality } => {
            if equality != Equality::LessThanOrEqualToZero {
                return Err(Sos1PromotionError::LinkNotLeZero(link_cid, side, equality));
            }
            return Err(Sos1PromotionError::LinkNotLinear(link_cid, side));
        }
        RegularRowLookup::Linear(c) => c,
    };
    let eq = row.equality();
    if eq != Equality::LessThanOrEqualToZero {
        return Err(Sos1PromotionError::LinkNotLeZero(link_cid, side, eq));
    }
    let lin = row.function();
    let terms = lin.terms();
    let member_coeff = match terms.get(member) {
        Some(c) => c.value().clone(),
        None => {
            return Err(Sos1PromotionError::LinkWrongShape(
                link_cid, member, selector, side,
            ))
        }
    };
    let selector_coeff = match terms.get(selector) {
        Some(c) => c.value().clone(),
        None => {
            return Err(Sos1PromotionError::LinkWrongShape(
                link_cid, member, selector, side,
            ))
        }
    };
    if terms.len() != 2 || !lin.constant_term().is_zero() {
        return Err(Sos1PromotionError::LinkWrongShape(
            link_cid, member, selector, side,
        ));
    }
    if !side.member_coefficient_has_expected_sign(&member_coeff) {
        return Err(Sos1PromotionError::LinkWrongMemberSign(
            link_cid,
            member,
            member_coeff,
            side,
        ));
    }
    let zero = N::zero();
    if !selector_coeff.lt_ref(&zero) {
        return Err(Sos1PromotionError::LinkNonNegativeSelectorCoeff(
            link_cid,
            selector,
            selector_coeff,
            side,
        ));
    }
    let scale = member_coeff.abs_ref();
    let neg_sel = selector_coeff.neg_ref();
    let big_m = match neg_sel.div_outward_upper(&scale, false) {
        Some(v) => v,
        None => return Err(Sos1PromotionError::LinkNonFiniteBigM(link_cid, side)),
    };
    if !big_m.is_finite() || !zero.lt_ref(&big_m) {
        return Err(Sos1PromotionError::LinkNonFiniteBigM(link_cid, side));
    }
    Ok((member_coeff, selector_coeff))
}

#[allow(clippy::too_many_arguments)]
fn tighten_one_link_side<N: Scalar, V: PromotionView<N>>(
    view: &V,
    link_id: Option<ConstraintID>,
    member: VariableID,
    selector: VariableID,
    member_kind: Kind,
    selector_upper: &N,
    side: Sos1LinkSide,
    lower: Option<N>,
    upper: Option<N>,
) -> Result<(Option<N>, Option<N>), Sos1PromotionError<N>> {
    let link_cid = match link_id {
        Some(cid) => cid,
        None => return Ok((lower, upper)),
    };
    let (a, b) = sos1_link_coefficients(view, link_cid, member, selector, side)?;
    let outward = if selector_upper.is_zero() {
        N::zero()
    } else {
        let neg_b = b.neg_ref();
        let numer = neg_b.mul_ref(selector_upper);
        let scale = a.abs_ref();
        let floor_to_int = member_kind == Kind::Integer;
        match numer.div_outward_upper(&scale, floor_to_int) {
            Some(v) => v,
            None => return Err(Sos1PromotionError::LinkNoFiniteRepresentableBound(link_cid)),
        }
    };
    match side {
        Sos1LinkSide::Upper => {
            let next_upper = match upper {
                Some(cur) => {
                    if cur.le_ref(&outward) {
                        Some(cur)
                    } else {
                        Some(outward)
                    }
                }
                None => Some(outward),
            };
            Ok((lower, next_upper))
        }
        Sos1LinkSide::Lower => {
            let neg_out = outward.neg_ref();
            let next_lower = match lower {
                Some(cur) => {
                    if neg_out.le_ref(&cur) {
                        Some(cur)
                    } else {
                        Some(neg_out)
                    }
                }
                None => Some(neg_out),
            };
            Ok((next_lower, upper))
        }
    }
}

fn clip_link_bounds<N: Scalar, V: PromotionView<N>>(
    view: &V,
    link_bounds: &OrderedMap<VariableID, Bound<N>>,
) -> Result<OrderedMap<VariableID, Bound<N>>, Sos1PromotionError<N>> {
    let mut prepared: OrderedMap<VariableID, Bound<N>> = OrderedMap::new();
    let mut it = link_bounds.iter();
    while let Some((var_id, interval)) = it.next() {
        let original = match view.decision_variable(var_id) {
            Some(dv) => dv,
            None => return Err(Sos1PromotionError::MemberNotRegistered(var_id)),
        };
        let clipped = match view.clip_variable_bound(var_id, interval) {
            Some(b) => b,
            None => return Err(Sos1PromotionError::InvalidClippedBound(var_id)),
        };
        if !clipped.eq_ref(original.bound()) {
            prepared.insert(var_id, clipped);
        }
    }
    Ok(prepared)
}

#[allow(clippy::manual_map)]
fn clone_bound_lower<N: Scalar>(interval: &Bound<N>) -> Option<N> {
    match interval.lower() {
        Some(l) => Some(l.clone()),
        None => None,
    }
}

#[allow(clippy::manual_map)]
fn clone_bound_upper<N: Scalar>(interval: &Bound<N>) -> Option<N> {
    match interval.upper() {
        Some(u) => Some(u.clone()),
        None => None,
    }
}

fn clone_bound_upper_or<N: Scalar>(interval: &Bound<N>, default: &N) -> N {
    match interval.upper() {
        Some(u) => u.clone(),
        None => default.clone(),
    }
}

fn bound_lower_le_zero<N: Scalar>(interval: &Bound<N>, zero: &N) -> bool {
    match interval.lower() {
        Some(l) => l.le_ref(zero),
        None => true,
    }
}

fn bound_upper_ge_zero<N: Scalar>(interval: &Bound<N>, zero: &N) -> bool {
    match interval.upper() {
        Some(u) => zero.le_ref(u),
        None => true,
    }
}

fn bound_contains_zero_exact<N: Scalar>(interval: &Bound<N>, zero: &N) -> bool {
    bound_lower_le_zero(interval, zero) && bound_upper_ge_zero(interval, zero)
}

fn prepare_sos1_link_bounds<N: Scalar, V: PromotionView<N>>(
    view: &V,
    claims: &Sos1Claims,
) -> Result<OrderedMap<VariableID, Bound<N>>, Sos1PromotionError<N>> {
    let link_bounds = collect_sos1_link_bounds(view, claims)?;
    clip_link_bounds(view, &link_bounds)
}

fn collect_sos1_link_bounds<N: Scalar, V: PromotionView<N>>(
    view: &V,
    claims: &Sos1Claims,
) -> Result<OrderedMap<VariableID, Bound<N>>, Sos1PromotionError<N>> {
    let mut link_bounds: OrderedMap<VariableID, Bound<N>> = OrderedMap::new();
    let mut selectors: OrderedSet<VariableID> = OrderedSet::new();
    let zero = N::zero();
    let one = N::one();
    let mut it = claims.iter();
    while let Some((member, claim)) = it.next() {
        let (selector, upper_link, lower_link) = match claim.linked_selector() {
            Some(parts) => parts,
            None => continue,
        };
        if claims.contains_key(selector) {
            return Err(Sos1PromotionError::SelectorCollidesWithMember(
                member, selector,
            ));
        }
        if !selectors.insert(selector) {
            return Err(Sos1PromotionError::DuplicateFreshSelector(member, selector));
        }
        let variable = match view.decision_variable(member) {
            Some(dv) => dv,
            None => return Err(Sos1PromotionError::MemberNotRegistered(member)),
        };
        let selector_variable = match view.decision_variable(selector) {
            Some(dv) => dv,
            None => return Err(Sos1PromotionError::SelectorNotRegistered(selector)),
        };
        if selector_variable.kind() != Kind::Binary {
            return Err(Sos1PromotionError::SelectorNotBinary(
                selector,
                selector_variable.kind(),
            ));
        }
        let sel_upper = clone_bound_upper_or(selector_variable.bound(), &one);
        let lower0 = clone_bound_lower(variable.bound());
        let upper0 = clone_bound_upper(variable.bound());
        let (lower1, upper1) = tighten_one_link_side(
            view,
            upper_link,
            member,
            selector,
            variable.kind(),
            &sel_upper,
            Sos1LinkSide::Upper,
            lower0,
            upper0,
        )?;
        let (lower2, upper2) = tighten_one_link_side(
            view,
            lower_link,
            member,
            selector,
            variable.kind(),
            &sel_upper,
            Sos1LinkSide::Lower,
            lower1,
            upper1,
        )?;
        let member_bound = match Bound::new(lower2, upper2) {
            Ok(b) => b,
            Err(_) => return Err(Sos1PromotionError::InfeasibleLinkBounds(member)),
        };
        let sel_lower = if bound_contains_zero_exact(&member_bound, &zero) {
            clone_bound_lower(selector_variable.bound())
        } else {
            Some(one.clone())
        };
        let sel_bound = match Bound::new(sel_lower, Some(sel_upper)) {
            Ok(b) => b,
            Err(_) => return Err(Sos1PromotionError::InvalidClippedBound(selector)),
        };
        link_bounds.insert(member, member_bound);
        link_bounds.insert(selector, sel_bound);
    }
    Ok(link_bounds)
}

fn check_corner_residual<N: Scalar>(a: &N, b: &N, x: &N, y: &N) -> bool {
    let ax = a.mul_ref(x);
    let by = b.mul_ref(y);
    let sum = ax.add_ref(&by);
    sum.is_finite()
}

fn ensure_sufficient_sos1_link<N: Scalar, V: PromotionView<N>>(
    view: &V,
    link_cid: ConstraintID,
    member: VariableID,
    selector: VariableID,
    interval: &Bound<N>,
    side: Sos1LinkSide,
) -> Result<(), Sos1PromotionError<N>> {
    let (a, b) = sos1_link_coefficients(view, link_cid, member, selector, side)?;
    let (lo, hi) = match (interval.lower(), interval.upper()) {
        (Some(l), Some(u)) => (l, u),
        _ => return Err(Sos1PromotionError::MemberNonFiniteBound(member)),
    };
    let scale = a.abs_ref();
    let neg_b = b.neg_ref();
    let endpoint = match side {
        Sos1LinkSide::Upper => hi.clone(),
        Sos1LinkSide::Lower => lo.neg_ref(),
    };
    if !scale.product_le(&endpoint, &neg_b) {
        return Err(Sos1PromotionError::LinkDoesNotCoverDomain(
            link_cid, member, side,
        ));
    }
    let zero = N::zero();
    let one = N::one();
    if !check_corner_residual(&a, &b, lo, &zero)
        || !check_corner_residual(&a, &b, lo, &one)
        || !check_corner_residual(&a, &b, hi, &zero)
        || !check_corner_residual(&a, &b, hi, &one)
    {
        return Err(Sos1PromotionError::LinkNonFiniteResidual(
            link_cid, member, side,
        ));
    }
    Ok(())
}

fn validate_optional_sos1_link<N: Scalar, V: PromotionView<N>>(
    view: &V,
    member: VariableID,
    selector: VariableID,
    actual_id: Option<ConstraintID>,
    interval: &Bound<N>,
    side: Sos1LinkSide,
    relaxed: &mut OrderedSet<ConstraintID>,
) -> Result<(), Sos1PromotionError<N>> {
    match actual_id {
        None => {
            if side.is_required(interval) {
                Err(Sos1PromotionError::MissingRequiredLink(
                    member, selector, side,
                ))
            } else {
                Ok(())
            }
        }
        Some(link_cid) => {
            if !relaxed.insert(link_cid) {
                return Err(Sos1PromotionError::DuplicateFormulationRow(
                    link_cid, member, selector, side,
                ));
            }
            ensure_sufficient_sos1_link(view, link_cid, member, selector, interval, side)
        }
    }
}

fn collect_expected_selectors(claims: &Sos1Claims) -> OrderedSet<VariableID> {
    let mut selectors: OrderedSet<VariableID> = OrderedSet::new();
    let mut it = claims.iter();
    while let Some((member, claim)) = it.next() {
        selectors.insert(claim.selector_id(member));
    }
    selectors
}

fn terms_match_unit_set<N: Scalar>(
    terms: &OrderedMap<VariableID, crate::Coefficient<N>>,
    expected: &OrderedSet<VariableID>,
) -> bool {
    if terms.len() != expected.len() {
        return false;
    }
    let one = N::one();
    let mut t_it = terms.iter();
    while let Some((tk, tc)) = t_it.next() {
        if !expected.contains(tk) || !tc.value().eq_ref(&one) {
            return false;
        }
    }
    true
}

fn ensure_canonical_sos1_cardinality<N: Scalar, V: PromotionView<N>>(
    view: &V,
    cardinality_id: ConstraintID,
    claims: &Sos1Claims,
) -> Result<(), Sos1PromotionError<N>> {
    let row = match view.regular_row(cardinality_id) {
        RegularRowLookup::Missing => {
            return Err(Sos1PromotionError::CardinalityNotActive(cardinality_id))
        }
        RegularRowLookup::NonLinear { .. } => {
            return Err(Sos1PromotionError::CardinalityWrongShape(cardinality_id))
        }
        RegularRowLookup::Linear(c) => c,
    };
    if row.equality() != Equality::LessThanOrEqualToZero {
        return Err(Sos1PromotionError::CardinalityWrongShape(cardinality_id));
    }
    let lin = row.function();
    let neg_one = N::one().neg_ref();
    if !lin.constant_term().eq_ref(&neg_one) {
        return Err(Sos1PromotionError::CardinalityWrongShape(cardinality_id));
    }
    let expected = collect_expected_selectors(claims);
    if !terms_match_unit_set(lin.terms(), &expected) {
        return Err(Sos1PromotionError::CardinalityWrongShape(cardinality_id));
    }
    Ok(())
}

fn resolve_fresh_if_isolated<N: Scalar, V: PromotionView<N>>(
    view: &V,
    cardinality: ConstraintID,
    claims: &Sos1Claims,
) -> Result<Sos1Claims, Sos1PromotionError<N>> {
    let mut resolved: Sos1Claims = OrderedMap::new();
    let mut it = claims.iter();
    while let Some((member, claim)) = it.next() {
        let (key, role) = match *claim {
            Sos1BigMSelectorClaim::FreshIfIsolated {
                selector,
                upper_link,
                lower_link,
            } => {
                if selector_obstacle(view, selector, cardinality, upper_link, lower_link).is_some()
                {
                    (selector, Sos1BigMSelectorClaim::Reused)
                } else {
                    (member, *claim)
                }
            }
            other => (member, other),
        };
        if resolved.insert(key, role).is_some() {
            return Err(Sos1PromotionError::DuplicateResolvedMember(key));
        }
    }
    Ok(resolved)
}

fn check_surviving_fresh_obstacles<N: Scalar, V: PromotionView<N>>(
    view: &V,
    cardinality: ConstraintID,
    claims: &Sos1Claims,
) -> Result<(), Sos1PromotionError<N>> {
    let mut it = claims.iter();
    while let Some((_, claim)) = it.next() {
        if let Sos1BigMSelectorClaim::Fresh {
            selector,
            upper_link,
            lower_link,
        } = *claim
        {
            if let Some(cause) =
                selector_obstacle(view, selector, cardinality, upper_link, lower_link)
            {
                return Err(Sos1PromotionError::FreshSelectorObstacle(selector, cause));
            }
        }
    }
    Ok(())
}

fn lookup_effective_bound<N: Scalar>(
    tightened: &OrderedMap<VariableID, Bound<N>>,
    var_id: VariableID,
    fallback: &Bound<N>,
) -> Bound<N> {
    match tightened.get(var_id) {
        Some(b) => b.clone(),
        None => fallback.clone(),
    }
}

type ValidatedSos1Members = (
    OrderedSet<VariableID>,
    OrderedMap<VariableID, VariableID>,
    OrderedSet<ConstraintID>,
);

fn bound_excludes_zero<N: Scalar>(b: &Bound<N>, zero: &N) -> bool {
    match b.lower() {
        Some(sl) => zero.lt_ref(sl),
        None => false,
    }
}

fn bound_excludes_one<N: Scalar>(b: &Bound<N>, one: &N) -> bool {
    match b.upper() {
        Some(su) => su.lt_ref(one),
        None => false,
    }
}

fn selector_bound_covers_member<N: Scalar>(
    member_bound: &Bound<N>,
    sel_bound: &Bound<N>,
    zero: &N,
    one: &N,
) -> bool {
    let (lo, hi) = match (member_bound.lower(), member_bound.upper()) {
        (Some(l), Some(u)) => (l, u),
        _ => return false,
    };
    let can_be_zero = lo.le_ref(zero) && zero.le_ref(hi);
    let can_be_nonzero = lo.lt_ref(zero) || zero.lt_ref(hi);
    let sel_excludes_zero = bound_excludes_zero(sel_bound, zero);
    let sel_excludes_one = bound_excludes_one(sel_bound, one);
    !((can_be_zero && sel_excludes_zero) || (can_be_nonzero && sel_excludes_one))
}

fn validate_sos1_members<N: Scalar, V: PromotionView<N>>(
    view: &V,
    resolved: &Sos1Claims,
    tightened_bounds: &OrderedMap<VariableID, Bound<N>>,
) -> Result<ValidatedSos1Members, Sos1PromotionError<N>> {
    let mut members: OrderedSet<VariableID> = OrderedSet::new();
    let mut fresh_selectors: OrderedMap<VariableID, VariableID> = OrderedMap::new();
    let mut relaxed_constraint_ids: OrderedSet<ConstraintID> = OrderedSet::new();
    let zero = N::zero();
    let one = N::one();

    let mut it = resolved.iter();
    while let Some((member, claim)) = it.next() {
        let variable = match view.decision_variable(member) {
            Some(dv) => dv,
            None => return Err(Sos1PromotionError::MemberNotRegistered(member)),
        };
        let member_bound = lookup_effective_bound(tightened_bounds, member, variable.bound());
        if !member_bound.is_finite() {
            return Err(Sos1PromotionError::MemberNonFiniteBound(member));
        }
        let kind = variable.kind();
        if matches!(kind, Kind::SemiContinuous | Kind::SemiInteger) {
            return Err(Sos1PromotionError::MemberUnsupportedKind(member, kind));
        }
        if view.fixed_value(member).is_some() {
            return Err(Sos1PromotionError::MemberIsFixed(member));
        }
        if view.is_dependent(member) {
            return Err(Sos1PromotionError::MemberIsDependent(member));
        }
        members.insert(member);

        match claim.linked_selector() {
            None => {
                if kind != Kind::Binary {
                    return Err(Sos1PromotionError::ReusedMemberNotBinary(member, kind));
                }
            }
            Some((selector, upper_link, lower_link)) => {
                if kind == Kind::Binary {
                    return Err(Sos1PromotionError::BinaryMemberMustBeReused(member));
                }
                let selector_variable = match view.decision_variable(selector) {
                    Some(dv) => dv,
                    None => return Err(Sos1PromotionError::SelectorNotRegistered(selector)),
                };
                if selector_variable.kind() != Kind::Binary {
                    return Err(Sos1PromotionError::SelectorNotBinary(
                        selector,
                        selector_variable.kind(),
                    ));
                }
                let sel_bound =
                    lookup_effective_bound(tightened_bounds, selector, selector_variable.bound());
                if !selector_bound_covers_member(&member_bound, &sel_bound, &zero, &one) {
                    return Err(Sos1PromotionError::SelectorCannotRepresentIndicator(
                        member, selector,
                    ));
                }
                validate_optional_sos1_link(
                    view,
                    member,
                    selector,
                    upper_link,
                    &member_bound,
                    Sos1LinkSide::Upper,
                    &mut relaxed_constraint_ids,
                )?;
                validate_optional_sos1_link(
                    view,
                    member,
                    selector,
                    lower_link,
                    &member_bound,
                    Sos1LinkSide::Lower,
                    &mut relaxed_constraint_ids,
                )?;
                fresh_selectors.insert(member, selector);
            }
        }
    }
    Ok((members, fresh_selectors, relaxed_constraint_ids))
}

fn build_sos1_candidate<N: Scalar, V: PromotionView<N>>(
    view: &V,
    cardinality: ConstraintID,
    claims: &Sos1Claims,
) -> Result<Sos1Candidate<N>, Sos1PromotionError<N>> {
    let resolved = resolve_fresh_if_isolated(view, cardinality, claims)?;
    if resolved.is_empty() {
        return Err(Sos1PromotionError::EmptyMembers);
    }
    let tightened_bounds = prepare_sos1_link_bounds(view, &resolved)?;
    let (members, fresh_selectors, mut relaxed_constraint_ids) =
        validate_sos1_members(view, &resolved, &tightened_bounds)?;

    if !relaxed_constraint_ids.insert(cardinality) {
        return Err(Sos1PromotionError::CardinalityAlsoClaimedAsLink(
            cardinality,
        ));
    }
    ensure_canonical_sos1_cardinality(view, cardinality, &resolved)?;
    check_surviving_fresh_obstacles(view, cardinality, &resolved)?;
    let sos1_constraint = match Sos1Constraint::new(members) {
        Ok(c) => c,
        Err(_) => return Err(Sos1PromotionError::EmptyMembers),
    };
    Ok(Sos1Candidate {
        tightened_bounds,
        fresh_selectors,
        relaxed_constraint_ids,
        sos1_constraint,
    })
}

fn check_sos1_candidates<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedMap<ConstraintID, Sos1Claims>,
) -> OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>> {
    let mut out: OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>> =
        OrderedMap::new();
    let mut it = request.iter();
    while let Some((cardinality, claims)) = it.next() {
        let res = build_sos1_candidate(view, cardinality, claims);
        out.insert(cardinality, res);
    }
    out
}

fn record_row_claimants_for_set(
    rows: &OrderedSet<ConstraintID>,
    cardinality: ConstraintID,
    mut claimants: OrderedMap<ConstraintID, Vec<ConstraintID>>,
) -> OrderedMap<ConstraintID, Vec<ConstraintID>> {
    let mut it = rows.iter();
    while let Some(row_id) = it.next() {
        #[allow(clippy::manual_unwrap_or_default)]
        let mut list = match claimants.remove(row_id) {
            Some(v) => v,
            None => Vec::new(),
        };
        list.push(cardinality);
        claimants.insert(row_id, list);
    }
    claimants
}

fn collect_row_claimants<N>(
    candidates: &OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>>,
) -> OrderedMap<ConstraintID, Vec<ConstraintID>> {
    let mut claimants: OrderedMap<ConstraintID, Vec<ConstraintID>> = OrderedMap::new();
    let mut it = candidates.iter();
    while let Some((cardinality, res)) = it.next() {
        if let Ok(cand) = res {
            claimants =
                record_row_claimants_for_set(&cand.relaxed_constraint_ids, cardinality, claimants);
        }
    }
    claimants
}

fn insert_conflict_rows(
    claimant_list: &[ConstraintID],
    row_id: ConstraintID,
    mut conflicts: OrderedMap<ConstraintID, OrderedSet<ConstraintID>>,
) -> OrderedMap<ConstraintID, OrderedSet<ConstraintID>> {
    let mut i: usize = 0;
    while i < claimant_list.len() {
        let card = claimant_list[i];
        #[allow(clippy::manual_unwrap_or_default)]
        let mut set = match conflicts.remove(card) {
            Some(s) => s,
            None => OrderedSet::new(),
        };
        set.insert(row_id);
        conflicts.insert(card, set);
        i += 1;
    }
    conflicts
}

fn find_sos1_row_conflicts<N>(
    candidates: &OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>>,
) -> OrderedMap<ConstraintID, OrderedSet<ConstraintID>> {
    let claimants = collect_row_claimants(candidates);
    let mut conflicts: OrderedMap<ConstraintID, OrderedSet<ConstraintID>> = OrderedMap::new();
    let mut it = claimants.iter();
    while let Some((row_id, list)) = it.next() {
        if list.len() > 1 {
            conflicts = insert_conflict_rows(list, row_id, conflicts);
        }
    }
    conflicts
}

type CandidateMap<N> = OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>>;

#[allow(clippy::manual_map)]
fn lookup_conflict_rows(
    conflicts: &OrderedMap<ConstraintID, OrderedSet<ConstraintID>>,
    cardinality: ConstraintID,
) -> Option<OrderedSet<ConstraintID>> {
    match conflicts.get(cardinality) {
        Some(rows) => Some(rows.clone()),
        None => None,
    }
}

fn apply_sos1_conflicts<N: Clone>(
    candidates: &CandidateMap<N>,
    conflicts: &OrderedMap<ConstraintID, OrderedSet<ConstraintID>>,
) -> (CandidateMap<N>, usize) {
    let mut reconciled: OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>> =
        OrderedMap::new();
    let mut survivors: usize = 0;
    let mut it = candidates.iter();
    while let Some((cardinality, res)) = it.next() {
        let next_res = match lookup_conflict_rows(conflicts, cardinality) {
            Some(rows) => Err(Sos1PromotionError::RowConflict {
                cardinality,
                overlapping_rows: rows,
            }),
            None => match res {
                Ok(cand) => {
                    survivors += 1;
                    Ok(cand.clone())
                }
                Err(err) => Err(err.clone()),
            },
        };
        reconciled.insert(cardinality, next_res);
    }
    (reconciled, survivors)
}

fn reject_sos1_for_id_exhaustion<N: Clone>(
    candidates: &OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>>,
    survivor_count: usize,
) -> OrderedMap<ConstraintID, Result<PlannedSos1BigM<N>, Sos1PromotionError<N>>> {
    let mut out: OrderedMap<ConstraintID, Result<PlannedSos1BigM<N>, Sos1PromotionError<N>>> =
        OrderedMap::new();
    let mut it = candidates.iter();
    while let Some((cardinality, res)) = it.next() {
        let err = match res {
            Ok(_) => Sos1PromotionError::ConstraintIDExhausted {
                cardinality,
                survivor_count,
            },
            Err(e) => e.clone(),
        };
        out.insert(cardinality, Err(err));
    }
    out
}

fn check_tightened_bounds_compatible<N: Scalar>(
    acc: &OrderedMap<VariableID, Bound<N>>,
    cand_bounds: &OrderedMap<VariableID, Bound<N>>,
) -> Result<(), VariableID> {
    let mut it = cand_bounds.iter();
    while let Some((var_id, interval)) = it.next() {
        if let Some(prev) = acc.get(var_id) {
            match prev.intersection(interval) {
                Some(_) => {}
                None => return Err(var_id),
            }
        }
    }
    Ok(())
}

fn merge_tightened_bounds_one<N: Scalar>(
    mut acc: OrderedMap<VariableID, Bound<N>>,
    cand_bounds: &OrderedMap<VariableID, Bound<N>>,
) -> OrderedMap<VariableID, Bound<N>> {
    let mut it = cand_bounds.iter();
    while let Some((var_id, interval)) = it.next() {
        let merged = match acc.remove(var_id) {
            Some(prev) => match prev.intersection(interval) {
                Some(inter) => inter,
                None => interval.clone(),
            },
            None => interval.clone(),
        };
        acc.insert(var_id, merged);
    }
    acc
}

fn allocate_sos1_ids_and_bounds<N: Scalar>(
    candidates: &OrderedMap<ConstraintID, Result<Sos1Candidate<N>, Sos1PromotionError<N>>>,
    mut next_id: Option<u64>,
    survivor_count: usize,
) -> Sos1BatchPlan<N> {
    let mut entries: OrderedMap<ConstraintID, Result<PlannedSos1BigM<N>, Sos1PromotionError<N>>> =
        OrderedMap::new();
    let mut tightened_bounds: OrderedMap<VariableID, Bound<N>> = OrderedMap::new();
    let mut it = candidates.iter();
    while let Some((cardinality, res)) = it.next() {
        let entry = match res {
            Ok(cand) => {
                match check_tightened_bounds_compatible(&tightened_bounds, &cand.tightened_bounds) {
                    Err(member) => Err(Sos1PromotionError::InfeasibleLinkBounds(member)),
                    Ok(()) => match next_id {
                        Some(raw) => {
                            next_id = raw.checked_add(1);
                            tightened_bounds = merge_tightened_bounds_one(
                                tightened_bounds,
                                &cand.tightened_bounds,
                            );
                            Ok(PlannedSos1BigM {
                                source_constraint_id: cardinality,
                                sos1_constraint_id: Sos1ConstraintID::new(raw),
                                sos1_constraint: cand.sos1_constraint.clone(),
                                relaxed_constraint_ids: cand.relaxed_constraint_ids.clone(),
                                fresh_selectors: cand.fresh_selectors.clone(),
                                tightened_bounds: cand.tightened_bounds.clone(),
                            })
                        }
                        None => Err(Sos1PromotionError::ConstraintIDExhausted {
                            cardinality,
                            survivor_count,
                        }),
                    },
                }
            }
            Err(e) => Err(e.clone()),
        };
        entries.insert(cardinality, entry);
    }
    Sos1BatchPlan {
        entries,
        tightened_bounds,
    }
}

/// Plan a batch of native SOS1 Big-M promotions against any read-only
/// [`PromotionView`].
pub fn plan_promote_sos1_big_m<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedMap<ConstraintID, Sos1Claims>,
) -> Sos1BatchPlan<N> {
    let initial = check_sos1_candidates(view, request);
    let conflicts = find_sos1_row_conflicts(&initial);
    let (reconciled, survivor_count) = apply_sos1_conflicts(&initial, &conflicts);
    let next_id = view.next_constraint_id();
    if advance_next_id_check(next_id, survivor_count) {
        allocate_sos1_ids_and_bounds(&reconciled, next_id, survivor_count)
    } else {
        Sos1BatchPlan {
            entries: reject_sos1_for_id_exhaustion(&reconciled, survivor_count),
            tightened_bounds: OrderedMap::new(),
        }
    }
}

// =========================================================================
// Substitution-aware SOS1 reification
// =========================================================================

fn any_sos1_member_or_selector_fixed<N: Scalar, V: PromotionView<N>>(
    view: &V,
    claims: &Sos1Claims,
) -> bool {
    let mut it = claims.iter();
    while let Some((member, claim)) = it.next() {
        if view.fixed_value(member).is_some() {
            return true;
        }
        let sel = claim.selector_id(member);
        if view.fixed_value(sel).is_some() {
            return true;
        }
    }
    false
}

fn collect_distinct_selectors<N>(
    row_id: ConstraintID,
    claims: &Sos1Claims,
) -> Result<OrderedSet<VariableID>, Sos1ReifyError<N>> {
    let mut selectors: OrderedSet<VariableID> = OrderedSet::new();
    let mut it = claims.iter();
    while let Some((member, claim)) = it.next() {
        if !selectors.insert(claim.selector_id(member)) {
            return Err(Sos1ReifyError::RepeatedSelector(row_id));
        }
    }
    Ok(selectors)
}

fn terms_keys_eq_set_sos1<N>(
    terms: &OrderedMap<VariableID, crate::Coefficient<N>>,
    set: &OrderedSet<VariableID>,
) -> bool {
    let mut t_it = terms.iter();
    let mut s_it = set.iter();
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

fn scan_sos1_cardinality_selectors<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    selectors: &OrderedSet<VariableID>,
) -> Result<(OrderedSet<VariableID>, usize), Sos1ReifyError<N>> {
    let one = N::one();
    let mut live: OrderedSet<VariableID> = OrderedSet::new();
    let mut ones: usize = 0;
    let mut it = selectors.iter();
    while let Some(var_id) = it.next() {
        let is_bin = match view.decision_variable(var_id) {
            Some(dv) => dv.kind() == Kind::Binary,
            None => false,
        };
        if !is_bin {
            return Err(Sos1ReifyError::ExpectedBinarySelector(row_id, var_id));
        }
        match view.fixed_value(var_id) {
            None => {
                live.insert(var_id);
            }
            Some(val) => {
                if val.is_zero() {
                    // canonical 0
                } else if val.eq_ref(&one) {
                    ones += 1;
                } else {
                    return Err(Sos1ReifyError::NonCanonicalFixedValue(var_id, val));
                }
            }
        }
    }
    Ok((live, ones))
}

fn check_sos1_cardinality<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    row: &Linear<N>,
    selectors: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
) -> Result<(OrderedSet<VariableID>, usize), Sos1ReifyError<N>> {
    let two_eps = tol.eps().add_ref(tol.eps());
    if !two_eps.lt_ref(&N::one()) {
        return Err(Sos1ReifyError::ToleranceTooLarge);
    }
    let (live, ones) = scan_sos1_cardinality_selectors(view, row_id, selectors)?;
    if !terms_keys_eq_set_sos1(row.terms(), &live) {
        return Err(Sos1ReifyError::UnexpectedRemainingVariables(row_id));
    }
    Ok((live, ones))
}

fn all_terms_eq_one<N: Scalar>(terms: &OrderedMap<VariableID, crate::Coefficient<N>>) -> bool {
    let one = N::one();
    let mut it = terms.iter();
    while let Some((_, coeff)) = it.next() {
        if !coeff.value().eq_ref(&one) {
            return false;
        }
    }
    true
}

fn all_terms_neg_on_var<N: Scalar>(
    terms: &OrderedMap<VariableID, crate::Coefficient<N>>,
    target: VariableID,
) -> bool {
    let zero = N::zero();
    let mut it = terms.iter();
    while let Some((v, coeff)) = it.next() {
        if v != target || !coeff.value().lt_ref(&zero) {
            return false;
        }
    }
    true
}

fn all_terms_in_pair<N>(
    terms: &OrderedMap<VariableID, crate::Coefficient<N>>,
    a: VariableID,
    b: VariableID,
) -> bool {
    let mut it = terms.iter();
    while let Some((v, _)) = it.next() {
        if v != a && v != b {
            return false;
        }
    }
    true
}

fn coeff_or_zero<N: Scalar>(row: &Linear<N>, var_id: VariableID) -> N {
    match row.terms().get(var_id) {
        Some(c) => c.value().clone(),
        None => N::zero(),
    }
}

fn check_off_link<N: Scalar, V: PromotionView<N>>(
    view: &V,
    link_id: Option<ConstraintID>,
    x: VariableID,
    y: VariableID,
    tol: &Tolerance<N>,
    mut positive: bool,
    mut negative: bool,
) -> (bool, bool) {
    let link_cid = match link_id {
        Some(cid) => cid,
        None => return (positive, negative),
    };
    let row = match view.regular_row(link_cid) {
        RegularRowLookup::Linear(c) => c,
        _ => return (positive, negative),
    };
    if row.equality() != Equality::LessThanOrEqualToZero {
        return (positive, negative);
    }
    let lin = row.function();
    if lin.constant_term().is_zero() && all_terms_in_pair(lin.terms(), x, y) {
        let residual = coeff_or_zero(lin, x);
        if tol.eps().lt_ref(&residual) {
            positive = true;
        }
        let neg_res = residual.neg_ref();
        if tol.eps().lt_ref(&neg_res) {
            negative = true;
        }
    }
    (positive, negative)
}

fn bound_upper_le_zero<N: Scalar>(interval: &Bound<N>, zero: &N) -> bool {
    match interval.upper() {
        Some(u) => u.le_ref(zero),
        None => false,
    }
}

fn bound_lower_ge_zero<N: Scalar>(interval: &Bound<N>, zero: &N) -> bool {
    match interval.lower() {
        Some(l) => zero.le_ref(l),
        None => false,
    }
}

fn off_implies_zero<N: Scalar, V: PromotionView<N>>(
    view: &V,
    x: VariableID,
    y: VariableID,
    upper_link: Option<ConstraintID>,
    lower_link: Option<ConstraintID>,
    tol: &Tolerance<N>,
) -> bool {
    let dv = match view.decision_variable(x) {
        Some(v) => v,
        None => return false,
    };
    if view.is_dependent(x) || !matches!(dv.kind(), Kind::Integer | Kind::Binary) {
        return false;
    }
    let zero = N::zero();
    let positive0 = bound_upper_le_zero(dv.bound(), &zero);
    let negative0 = bound_lower_ge_zero(dv.bound(), &zero);
    let (positive1, negative1) = check_off_link(view, upper_link, x, y, tol, positive0, negative0);
    let (positive2, negative2) = check_off_link(view, lower_link, x, y, tol, positive1, negative1);
    positive2 && negative2
}

enum SubLinkCheck<N> {
    Ok(bool),
    Infeasible(ConstraintID),
    Rejected(Sos1ReifyError<N>),
}

fn check_substituted_link<N: Scalar, V: PromotionView<N>>(
    view: &V,
    link_id: Option<ConstraintID>,
    y: VariableID,
    tol: &Tolerance<N>,
) -> SubLinkCheck<N> {
    let link = match link_id {
        Some(cid) => cid,
        None => return SubLinkCheck::Ok(false),
    };
    let row = match view.regular_row(link) {
        RegularRowLookup::Linear(c) => c,
        _ => return SubLinkCheck::Rejected(Sos1ReifyError::ExpectedActiveLinearLeLink(link)),
    };
    if row.equality() != Equality::LessThanOrEqualToZero {
        return SubLinkCheck::Rejected(Sos1ReifyError::ExpectedActiveLinearLeLink(link));
    }
    let lin = row.function();
    if !all_terms_neg_on_var(lin.terms(), y) {
        return SubLinkCheck::Rejected(Sos1ReifyError::UnexpectedSubstitutedLink(link));
    }
    let c = lin.constant_term();
    let b = coeff_or_zero(lin, y);
    let sum = c.add_ref(&b);
    if tol.eps().lt_ref(&sum) {
        return SubLinkCheck::Infeasible(link);
    }
    SubLinkCheck::Ok(tol.eps().lt_ref(c))
}

fn is_fixed_equal_to<N: Scalar, V: PromotionView<N>>(
    view: &V,
    var_id: VariableID,
    target: &N,
) -> bool {
    match view.fixed_value(var_id) {
        Some(v) => v.eq_ref(target),
        None => false,
    }
}

fn conflicts_with_local<N: Scalar>(
    fixes: &OrderedMap<VariableID, N>,
    var_id: VariableID,
    val: &N,
) -> bool {
    match fixes.get(var_id) {
        Some(old) => !old.eq_ref(val),
        None => false,
    }
}

fn stage_local_fix<N: Scalar, V: PromotionView<N>>(
    view: &V,
    var_id: VariableID,
    val: N,
    tol: &Tolerance<N>,
    fixes: &mut OrderedMap<VariableID, N>,
) -> bool {
    let domain_ok = match view.decision_variable(var_id) {
        Some(dv) => dv.check_value_consistency(&val, tol),
        None => false,
    };
    if !domain_ok {
        return false;
    }
    if conflicts_with_local(fixes, var_id, &val) {
        return false;
    }
    fixes.insert(var_id, val);
    true
}

fn stage_live_selector_fixes<N: Scalar, V: PromotionView<N>>(
    view: &V,
    live: &OrderedSet<VariableID>,
    forced: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
    mut fixes: OrderedMap<VariableID, N>,
) -> Option<OrderedMap<VariableID, N>> {
    let mut it = live.iter();
    while let Some(y) = it.next() {
        let val = if forced.contains(y) {
            N::one()
        } else {
            N::zero()
        };
        if !stage_local_fix(view, y, val, tol, &mut fixes) {
            return None;
        }
    }
    Some(fixes)
}

fn stage_off_member_fixes<N: Scalar, V: PromotionView<N>>(
    view: &V,
    off_members: &[(VariableID, VariableID)],
    full: bool,
    forced: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
    mut fixes: OrderedMap<VariableID, N>,
) -> Option<OrderedMap<VariableID, N>> {
    let zero = N::zero();
    let mut i: usize = 0;
    while i < off_members.len() {
        let (x, y) = off_members[i];
        let y_is_zero = is_fixed_equal_to(view, y, &zero);
        if (y_is_zero || (full && !forced.contains(y)))
            && !stage_local_fix(view, x, N::zero(), tol, &mut fixes)
        {
            return None;
        }
        i += 1;
    }
    Some(fixes)
}

enum Sos1RowReify<N> {
    PendingNative(Sos1Claims, OrderedMap<VariableID, N>),
    LeftRegular(OrderedMap<VariableID, N>),
    Infeasible(ConstraintID),
    Rejected(Sos1ReifyError<N>),
}

enum ScanSos1ClaimsResult<N> {
    Ok(
        Sos1Claims,
        OrderedSet<VariableID>,
        Vec<(VariableID, VariableID)>,
    ),
    Infeasible(ConstraintID),
    Rejected(Sos1ReifyError<N>),
}

fn selector_lower_is_one<N: Scalar, V: PromotionView<N>>(view: &V, y: VariableID, one: &N) -> bool {
    match view.decision_variable(y) {
        Some(dv_y) => match dv_y.bound().lower() {
            Some(lo_y) => lo_y.eq_ref(one),
            None => false,
        },
        None => false,
    }
}

fn scan_sos1_reify_claims<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    claims: &Sos1Claims,
    live: &OrderedSet<VariableID>,
    tol: &Tolerance<N>,
) -> ScanSos1ClaimsResult<N> {
    let zero = N::zero();
    let one = N::one();
    let mut reduced: Sos1Claims = OrderedMap::new();
    let mut forced: OrderedSet<VariableID> = OrderedSet::new();
    let mut off_members: Vec<(VariableID, VariableID)> = Vec::new();
    let mut it = claims.iter();
    while let Some((x, claim)) = it.next() {
        let y = claim.selector_id(x);
        let x_fixed = view.fixed_value(x).is_some();
        if live.contains(y) {
            let (key, role) = if x_fixed {
                (y, Sos1BigMSelectorClaim::Reused)
            } else {
                (x, *claim)
            };
            if reduced.insert(key, role).is_some() {
                return ScanSos1ClaimsResult::Rejected(Sos1ReifyError::DuplicateMember(key));
            }
            if selector_lower_is_one(view, y, &one) {
                forced.insert(y);
            }
        }
        let (_, upper_link, lower_link) = match claim.linked_selector() {
            Some(parts) => parts,
            None => continue,
        };
        if x_fixed {
            match check_substituted_link(view, upper_link, y, tol) {
                SubLinkCheck::Ok(force_y) => {
                    if force_y {
                        forced.insert(y);
                    }
                }
                SubLinkCheck::Infeasible(cid) => return ScanSos1ClaimsResult::Infeasible(cid),
                SubLinkCheck::Rejected(e) => return ScanSos1ClaimsResult::Rejected(e),
            }
            match check_substituted_link(view, lower_link, y, tol) {
                SubLinkCheck::Ok(force_y) => {
                    if force_y {
                        forced.insert(y);
                    }
                }
                SubLinkCheck::Infeasible(cid) => return ScanSos1ClaimsResult::Infeasible(cid),
                SubLinkCheck::Rejected(e) => return ScanSos1ClaimsResult::Rejected(e),
            }
        } else if !is_fixed_equal_to(view, y, &one)
            && off_implies_zero(view, x, y, upper_link, lower_link, tol)
        {
            off_members.push((x, y));
            let zero_ok = match view.decision_variable(x) {
                Some(dv_x) => dv_x.check_value_consistency(&zero, tol),
                None => false,
            };
            if !zero_ok {
                if is_fixed_equal_to(view, y, &zero) {
                    return ScanSos1ClaimsResult::Infeasible(row_id);
                }
                forced.insert(y);
            }
        }
    }
    ScanSos1ClaimsResult::Ok(reduced, forced, off_members)
}

fn reify_sos1_row<N: Scalar, V: PromotionView<N>>(
    view: &V,
    row_id: ConstraintID,
    claims: &Sos1Claims,
    tol: &Tolerance<N>,
) -> Sos1RowReify<N> {
    if !any_sos1_member_or_selector_fixed(view, claims) {
        return Sos1RowReify::PendingNative(claims.clone(), OrderedMap::new());
    }
    let row = match view.regular_row(row_id) {
        RegularRowLookup::Linear(c) => c,
        _ => return Sos1RowReify::Rejected(Sos1ReifyError::ExpectedActiveLinearLe(row_id)),
    };
    if row.equality() != Equality::LessThanOrEqualToZero {
        return Sos1RowReify::Rejected(Sos1ReifyError::ExpectedActiveLinearLe(row_id));
    }
    let selectors = match collect_distinct_selectors(row_id, claims) {
        Ok(s) => s,
        Err(e) => return Sos1RowReify::Rejected(e),
    };
    let (live, ones) = match check_sos1_cardinality(view, row_id, row.function(), &selectors, tol) {
        Ok(pair) => pair,
        Err(e) => return Sos1RowReify::Rejected(e),
    };
    let expected_const = scalar_from_usize::<N>(ones).sub_ref(&N::one());
    if !row.function().constant_term().eq_ref(&expected_const)
        || !all_terms_eq_one(row.function().terms())
    {
        return Sos1RowReify::Rejected(Sos1ReifyError::UnexpectedCardinalityRow(row_id));
    }
    if ones > 1 {
        return Sos1RowReify::Infeasible(row_id);
    }

    let (reduced, forced, off_members) =
        match scan_sos1_reify_claims(view, row_id, claims, &live, tol) {
            ScanSos1ClaimsResult::Ok(r, f, o) => (r, f, o),
            ScanSos1ClaimsResult::Infeasible(cid) => return Sos1RowReify::Infeasible(cid),
            ScanSos1ClaimsResult::Rejected(e) => return Sos1RowReify::Rejected(e),
        };

    if ones + forced.len() > 1 {
        return Sos1RowReify::Infeasible(row_id);
    }
    #[allow(clippy::needless_bool)]
    let full = if ones == 1 {
        true
    } else if forced.is_empty() {
        false
    } else {
        true
    };
    let mut local: OrderedMap<VariableID, N> = OrderedMap::new();
    if full {
        local = match stage_live_selector_fixes(view, &live, &forced, tol, local) {
            Some(m) => m,
            None => return Sos1RowReify::Infeasible(row_id),
        };
    }
    local = match stage_off_member_fixes(view, &off_members, full, &forced, tol, local) {
        Some(m) => m,
        None => return Sos1RowReify::Infeasible(row_id),
    };
    if !full && !reduced.is_empty() {
        Sos1RowReify::PendingNative(reduced, local)
    } else {
        Sos1RowReify::LeftRegular(local)
    }
}

fn reify_sos1_requests<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedMap<ConstraintID, Sos1Claims>,
    tol: &Tolerance<N>,
) -> (
    OrderedMap<ConstraintID, Sos1Claims>,
    Sos1Outcomes<N>,
    StagedFixes<N>,
) {
    let mut pending: OrderedMap<ConstraintID, Sos1Claims> = OrderedMap::new();
    let mut outcomes: Sos1Outcomes<N> = OrderedMap::new();
    let mut derived: StagedFixes<N> = Vec::new();
    let mut it = request.iter();
    while let Some((row_id, claims)) = it.next() {
        match reify_sos1_row(view, row_id, claims, tol) {
            Sos1RowReify::PendingNative(reduced, local) => {
                pending.insert(row_id, reduced);
                if !local.is_empty() {
                    derived.push((row_id, local));
                }
            }
            Sos1RowReify::LeftRegular(local) => {
                outcomes.insert(row_id, ReifiedPromotion::LeftRegular);
                if !local.is_empty() {
                    derived.push((row_id, local));
                }
            }
            Sos1RowReify::Infeasible(cid) => {
                outcomes.insert(row_id, ReifiedPromotion::Infeasible(cid));
            }
            Sos1RowReify::Rejected(err) => {
                outcomes.insert(row_id, ReifiedPromotion::Rejected(err));
            }
        }
    }
    (pending, outcomes, derived)
}

fn fold_native_sos1_plan<N: Scalar>(
    native: &Sos1BatchPlan<N>,
    mut outcomes: Sos1Outcomes<N>,
) -> (Sos1Outcomes<N>, Vec<PlannedSos1BigM<N>>) {
    let mut promotions: Vec<PlannedSos1BigM<N>> = Vec::new();
    let mut it = native.entries.iter();
    while let Some((row_id, res)) = it.next() {
        match res {
            Ok(planned) => {
                outcomes.insert(
                    row_id,
                    ReifiedPromotion::Promoted(planned.sos1_constraint_id),
                );
                promotions.push(planned.clone());
            }
            Err(err) => {
                outcomes.insert(
                    row_id,
                    ReifiedPromotion::Rejected(Sos1ReifyError::Promotion(err.clone())),
                );
            }
        }
    }
    (outcomes, promotions)
}

/// Plan substitution-aware SOS1 Big-M reification and native promotion against
/// any read-only [`PromotionView`].
pub fn plan_reify_and_promote_sos1_big_m<N: Scalar, V: PromotionView<N>>(
    view: &V,
    request: &OrderedMap<ConstraintID, Sos1Claims>,
    tol: &Tolerance<N>,
) -> Result<Sos1ReificationPlan<N>, BatchInfeasibility<N>> {
    let (pending, initial_outcomes, derived) = reify_sos1_requests(view, request, tol);
    let native = plan_promote_sos1_big_m(view, &pending);
    let (outcomes, promotions) = fold_native_sos1_plan(&native, initial_outcomes);
    let derived_fixes = merge_derived_fixes(view, &outcomes, &derived, tol)?;
    Ok(Sos1ReificationPlan {
        outcomes,
        promotions,
        tightened_bounds: native.tightened_bounds,
        derived_fixes,
    })
}

/// Returns `true` iff every claimed member and its selector have fixed values in `view`.
pub fn is_sos1_determined<N: Scalar, V: PromotionView<N>>(view: &V, claims: &Sos1Claims) -> bool {
    let mut it = claims.iter();
    while let Some((member, claim)) = it.next() {
        if view.fixed_value(member).is_none() {
            return false;
        }
        let sel = claim.selector_id(member);
        if view.fixed_value(sel).is_none() {
            return false;
        }
    }
    true
}
