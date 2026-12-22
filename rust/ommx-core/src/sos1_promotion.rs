//! Validation of native SOS1 Big-M formulations through a read-only instance view.

use crate::{
    Bound, ConstraintID, Equality, Kind, OrderedMap, OrderedSet, PromotionView, RegularRowLookup,
    Scalar, Sos1Constraint, VariableID,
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
}

impl Sos1BigMSelectorClaim {
    /// Return `(selector, upper_link, lower_link)` for `Fresh`,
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
            Self::EmptyMembers => f.write_str("SOS1 Big-M promotion request must contain at least one member"),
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

        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> std::error::Error for Sos1PromotionError<N> {}

/// Validated native SOS1 formulation in an instance.
///
/// The fields describe the candidate at construction. The host must reconcile
/// candidates, allocate IDs, and apply these effects to the unchanged instance.
#[derive(Clone)]
pub struct Sos1Candidate<N> {
    /// Domain bounds implied by the source links.
    pub tightened_bounds: OrderedMap<VariableID, Bound<N>>,
    /// Member-to-selector mapping for canonical reconstruction.
    pub fresh_selectors: OrderedMap<VariableID, VariableID>,
    /// Source rows replaced by the SOS1 constraint.
    pub relaxed_constraint_ids: OrderedSet<ConstraintID>,
    /// Nonempty structural constraint over the validated members.
    pub sos1_constraint: Sos1Constraint,
}

type Sos1Claims = OrderedMap<VariableID, Sos1BigMSelectorClaim>;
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

/// Validate one native SOS1 Big-M formulation without changing the instance.
pub fn build_sos1_candidate<N: Scalar, V: PromotionView<N>>(
    view: &V,
    cardinality: ConstraintID,
    claims: &Sos1Claims,
) -> Result<Sos1Candidate<N>, Sos1PromotionError<N>> {
    if claims.is_empty() {
        return Err(Sos1PromotionError::EmptyMembers);
    }
    let tightened_bounds = prepare_sos1_link_bounds(view, claims)?;
    let (members, fresh_selectors, mut relaxed_constraint_ids) =
        validate_sos1_members(view, claims, &tightened_bounds)?;

    if !relaxed_constraint_ids.insert(cardinality) {
        return Err(Sos1PromotionError::CardinalityAlsoClaimedAsLink(
            cardinality,
        ));
    }
    ensure_canonical_sos1_cardinality(view, cardinality, claims)?;
    check_surviving_fresh_obstacles(view, cardinality, claims)?;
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
