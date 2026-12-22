//! Checked promotion of SOS1 Big-M formulations.
//!
//! The promotion request accepted here is deliberately untrusted. It identifies
//! stable OMMX IDs and their claimed roles; the current [`Instance`] remains the
//! sole source of truth for domains and row contents. A successful promotion
//! rewrites the active formulation from
//!
//! `Base(x) AND ValidatedSos1BigM(x, z)`
//!
//! into
//!
//! `Base(x) AND SOS1(x)`
//!
//! while retaining the complete formulation history in the same [`Instance`].
//! Verified Big-M rows move to the inactive collection, and fresh selectors
//! become dependent variables reconstructed by a composed [`Function`].
//!
//! Each request is first checked without allocating a target SOS1 ID. The public
//! batch plan then rejects incompatible candidates, reserves distinct target
//! IDs, and records the invariants that make every combined commit effect valid
//! for its source instance. In particular, consumed regular rows and
//! fresh-selector assignment targets are disjoint, no fresh selector becomes a
//! member of another promoted SOS1, and the combined assignments cannot
//! introduce a dependency cycle. The plan retains an exclusive borrow of the
//! source instance: callers may inspect all rejections and either apply the
//! successful effects or drop the plan without mutation. Apply commits the
//! prepared bounds before moving the verified rows in one batch lifecycle move.
//! Failure while applying the remaining effects is therefore an internal
//! plan-invariant violation, not request rejection. No path clones the instance
//! or mutates first and rolls back later.

use super::{
    promotion_view::{
        format_sos1_promotion_error, from_core_bounds, from_core_var_set, to_core_sos1_request,
        OmmxPromotionView,
    },
    Instance,
};
use crate::{
    Bounds, ConstraintContext, ConstraintID, Evaluate, Function, InactiveConstraintMetadata, Kind,
    LinearMonomial, Sos1Constraint, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const PROMOTION_REASON: &str = "promoted validated SOS1 Big-M formulation";

/// Claimed selector role for one member of an SOS1 Big-M formulation.
///
/// This is an unchecked claim, not a verified fact.
/// [`Instance::plan_promote_sos1_big_m`] checks the role against the current
/// member domain and the meaning of the claimed regular rows before changing
/// the instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sos1BigMSelectorClaim {
    /// The member itself is claimed to be a binary selector.
    Reused,
    /// A separate private binary selector is claimed for the member.
    Fresh {
        /// Private binary selector associated with the member.
        selector: VariableID,
        /// Upper link whose positive normalization is
        /// `member - M * selector <= 0`, when required.
        upper_link: Option<ConstraintID>,
        /// Lower link whose positive normalization is
        /// `-member - M * selector <= 0`, when required.
        lower_link: Option<ConstraintID>,
    },
    /// Treat the selector as private if its only active uses are the cardinality
    /// and its links, and it is neither fixed nor dependent. Otherwise use
    /// the selector itself as a binary member and leave its links active.
    FreshIfIsolated {
        selector: VariableID,
        upper_link: Option<ConstraintID>,
        lower_link: Option<ConstraintID>,
    },
}

/// Untrusted stable-ID request for a batch of SOS1 Big-M promotions.
///
/// Each outer key identifies the regular cardinality constraint of one
/// formulation. Its value maps intended SOS1 member IDs to their claimed
/// selector roles. Duplicate cardinality claims are unrepresentable; overlap
/// between other claimed rows is checked by the instance-bound batch plan.
///
/// Bounds and coefficients are intentionally absent: validation always reads
/// them from the current [`Instance`]. The request is runtime-only and has no
/// serialization contract. All entries are untrusted claims; no
/// instance-dependent validation occurs until
/// [`Instance::plan_promote_sos1_big_m`] is called.
pub type Sos1BigMPromotionRequest =
    BTreeMap<ConstraintID, BTreeMap<VariableID, Sos1BigMSelectorClaim>>;

/// Result of a batch of checked SOS1 Big-M promotions.
///
/// The map has exactly the same cardinality-constraint keys as the request.
/// Each value is either the allocated SOS1 ID or that formulation's rejection
/// reason. Strict application returns this same report with only successful
/// entries, or returns a batch-rejection signal without mutation.
/// Membership, retained formulation history, and selector reconstruction are
/// owned by the mutated [`Instance`] and can be queried there.
pub type Sos1BigMPromotion = BTreeMap<ConstraintID, crate::Result<Sos1ConstraintID>>;

/// V1 hint export outcomes, keyed by every requested cardinality constraint ID.
///
/// Produced by
/// [`Sos1BigMPromotionPlan::apply_bound_tightening_and_convert_to_v1_hints`].
/// Each value is either a checked hint or that candidate's planning or V1
/// representability error. Only successful candidates contribute bound updates.
/// An empty request produces an empty map. Successful hints are mutable protobuf
/// data and must be revalidated by [`Instance::into_v1_with_hints`] when attached
/// to the final instance.
pub type Sos1BigMPromotionV1Hints = BTreeMap<ConstraintID, crate::Result<crate::v1::Sos1>>;

/// Signal that a fully-valid SOS1 Big-M promotion batch could not be formed.
///
/// This signal is produced by
/// [`Sos1BigMPromotionPlan::apply_if_fully_valid`] or
/// [`Sos1BigMPromotionPlan::apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid`] before the bound
/// [`Instance`] is mutated. It owns every planning rejection together with the
/// cardinality constraint ID of the corresponding formulation. Callers can inspect
/// those IDs, repair or remove the rejected claims, and retry against
/// the unchanged instance.
///
/// # Invariants
///
/// - `request_count` is the number of formulations in the batch request;
/// - `rejections` is non-empty and its keys are a subset of the request keys;
/// - `rejections.len() <= request_count`; and
/// - no plan effect was applied to the bound instance.
#[non_exhaustive]
#[derive(Debug)]
pub struct Sos1BigMPromotionBatchRejected {
    request_count: usize,
    rejections: BTreeMap<ConstraintID, crate::Error>,
}

impl Sos1BigMPromotionBatchRejected {
    /// Number of requests in the rejected batch.
    pub fn request_count(&self) -> usize {
        self.request_count
    }

    /// Iterates over all planning rejections in cardinality-constraint ID order.
    ///
    /// Each item contains the cardinality constraint ID and the complete Rust
    /// error chain for that formulation.
    pub fn rejections(&self) -> impl Iterator<Item = (ConstraintID, &crate::Error)> + '_ {
        self.rejections.iter().map(|(&id, error)| (id, error))
    }
}

impl std::fmt::Display for Sos1BigMPromotionBatchRejected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "SOS1 Big-M promotion rejected {} of {} requests",
            self.rejections.len(),
            self.request_count
        )?;
        for (id, error) in &self.rejections {
            write!(formatter, "\ncardinality constraint {id}: {error:#}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Sos1BigMPromotionBatchRejected {}

/// Checked SOS1 Big-M batch promotion bound to its source [`Instance`].
///
/// Construct this value with [`Instance::plan_promote_sos1_big_m`]. Planning
/// does not mutate the instance. Because the plan retains an exclusive borrow,
/// its successful entries cannot become stale and it cannot be applied to a
/// different instance.
///
/// Use [`Self::is_fully_valid`] and [`Self::rejections`] to inspect the batch.
/// Dropping the plan applies nothing; [`Self::apply_if_fully_valid`] provides
/// all-or-nothing application, while [`Self::apply`] applies every successful
/// entry and preserves every rejection in the result map. Neither
/// policy requires a rollback operation.
///
/// The source cannot be changed while a plan remains available for application:
///
/// ```compile_fail,E0499
/// use ommx::{Function, Instance, Sos1BigMPromotionRequest};
/// let mut instance = Instance::default();
/// let request = Sos1BigMPromotionRequest::new();
/// let plan = instance.plan_promote_sos1_big_m(&request);
/// instance.set_objective(Function::Zero).unwrap();
/// let _ = plan.apply();
/// ```
///
/// # Invariants
///
/// All planning validation, bound tightening, cross-candidate row-conflict
/// reconciliation, and target ID allocation are delegated to
/// [`ommx_core::plan_promote_sos1_big_m`]. Apply consumes the plan and cannot
/// introduce a new recoverable rejection under these invariants. An `expect`
/// reached while applying a successful entry therefore identifies an internal
/// invariant violation.
#[must_use = "inspect the plan and either apply it or deliberately drop it"]
#[derive(Debug)]
pub struct Sos1BigMPromotionPlan<'a> {
    instance: &'a mut Instance,
    entries: BTreeMap<ConstraintID, crate::Result<ommx_core::PlannedSos1BigM<f64>>>,
    tightened_bounds: Bounds,
}

impl<'a> Sos1BigMPromotionPlan<'a> {
    fn new(instance: &'a mut Instance, request: &Sos1BigMPromotionRequest) -> Self {
        let core_request = to_core_sos1_request(request);
        let core_plan =
            ommx_core::plan_promote_sos1_big_m(&OmmxPromotionView::new(&*instance), &core_request);
        let entries = core_plan
            .entries
            .into_raw_btreemap()
            .into_iter()
            .map(|(raw_id, res)| {
                (
                    ConstraintID::from(raw_id),
                    res.map_err(format_sos1_promotion_error),
                )
            })
            .collect();
        Self {
            instance,
            entries,
            tightened_bounds: from_core_bounds(&core_plan.tightened_bounds),
        }
    }

    /// Returns `true` when every request can be promoted.
    ///
    /// An empty batch is fully valid. This method only inspects the plan and
    /// does not mutate its bound instance.
    pub fn is_fully_valid(&self) -> bool {
        self.entries.values().all(Result::is_ok)
    }

    /// Iterates over rejected formulations in cardinality-constraint ID order.
    ///
    /// Each item contains the formulation's cardinality constraint ID and the
    /// caller-facing error that will be retained under that key by
    /// [`Self::apply`]. Inspecting rejections does not mutate the bound
    /// instance.
    pub fn rejections(&self) -> impl Iterator<Item = (ConstraintID, &crate::Error)> + '_ {
        self.entries
            .iter()
            .filter_map(|(&id, entry)| entry.as_ref().err().map(|error| (id, error)))
    }

    /// Applies the batch only when every request is valid.
    ///
    /// If any request was rejected during planning, this method returns a
    /// [`Sos1BigMPromotionBatchRejected`] containing every rejected cardinality ID
    /// and error chain, and leaves the bound instance unchanged. Otherwise it
    /// applies every planned effect and returns a report with the request's keys.
    /// An empty plan succeeds with an empty map.
    ///
    /// # Panics
    ///
    /// An `expect` failure denotes an SDK bug that violates the plan's stated
    /// invariants, not a failure permitted for a constructed plan. Rejected
    /// caller input takes the pre-application error path below.
    #[must_use = "a rejected batch leaves the instance unchanged"]
    pub fn apply_if_fully_valid(self) -> crate::Result<Sos1BigMPromotion> {
        Ok(self.require_fully_valid()?.apply())
    }

    fn require_fully_valid(self) -> crate::Result<Self> {
        if !self.is_fully_valid() {
            let Self {
                instance: _,
                entries,
                ..
            } = self;
            let request_count = entries.len();
            let rejections = entries
                .into_iter()
                .filter_map(|(id, entry)| entry.err().map(|error| (id, error)))
                .collect::<BTreeMap<_, _>>();
            debug_assert!(!rejections.is_empty());
            return Err(Sos1BigMPromotionBatchRejected {
                request_count,
                rejections,
            }
            .into());
        }

        Ok(self)
    }

    /// Export V1 hints and commit bounds only when the whole batch is valid.
    ///
    /// Bounds inferred from the claimed links are applied. Regular rows,
    /// dependencies, metadata, and IDs remain unchanged; no native SOS1 is added.
    /// The exclusive instance borrow is released.
    /// All entries and hint shapes must be valid before any bound is committed.
    /// Rejections retain the same
    /// [`Sos1BigMPromotionBatchRejected`] signal as strict application.
    ///
    /// The flat V1 hint must also identify every selector unambiguously.
    /// Normalize exact zero-bound members before constructing the formulation;
    /// multiple unlinked zero-bound members cannot be represented by this hint.
    /// An empty plan returns empty hints. The resulting mutable protobuf data
    /// must be checked again when attached with [`Instance::into_v1_with_hints`].
    pub fn apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid(
        self,
    ) -> crate::Result<crate::v1::ConstraintHints> {
        let (instance, outcomes, tightened_bounds) = self.require_fully_valid()?.prepare_v1_hints();
        let sos1_constraints = outcomes.into_values().collect::<crate::Result<_>>()?;
        // All fallible hint-shape checks finish before any bound is committed.
        instance
            .clip_bounds_exact(&tightened_bounds)
            .expect("bound updates were validated against the exclusively borrowed instance");
        Ok(crate::v1::ConstraintHints {
            sos1_constraints,
            ..Default::default()
        })
    }

    /// Export independent successful candidates as V1 hints and retain rejections.
    ///
    /// The result has exactly the request's cardinality keys. Each value is
    /// either a hint or its original planning error or V1 representability
    /// error (for example, ambiguous unlinked zero-bound members). A conversion
    /// failure does not discard unrelated successful candidates.
    ///
    /// Apply only bounds required by successful hints, intersecting updates for
    /// shared members. Rejected candidates contribute no bound updates. The
    /// existing batch conflict policy still applies: every participant sharing
    /// claimed regular rows is rejected during planning; hint export does not
    /// reconsider those rejections. Regular rows, variable IDs, dependencies,
    /// and metadata are retained. No native SOS1 is added and no selector is
    /// made dependent. An empty batch returns an empty map without mutation.
    ///
    /// This consumes the plan and releases its exclusive instance borrow. Use
    /// [`Self::apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid`] for all-or-nothing
    /// export. Revalidate successful hints with [`Instance::into_v1_with_hints`]
    /// when attaching them to the final instance.
    #[must_use = "each requested cardinality has a hint or rejection result"]
    pub fn apply_bound_tightening_and_convert_to_v1_hints(self) -> Sos1BigMPromotionV1Hints {
        let (instance, outcomes, tightened_bounds) = self.prepare_v1_hints();
        instance
            .clip_bounds_exact(&tightened_bounds)
            .expect("bound updates were validated against the exclusively borrowed instance");
        outcomes
    }

    // V1 loses explicit selector roles. Both export policies use the existing
    // reconstruction check before committing any bounds. Rebuild the bound
    // intersection from representable candidates so a V1 rejection cannot
    // leak its updates into another successful hint, including shared members.
    fn prepare_v1_hints(self) -> (&'a mut Instance, Sos1BigMPromotionV1Hints, Bounds) {
        let Self {
            instance, entries, ..
        } = self;
        let mut tightened_bounds = Bounds::new();
        let outcomes = entries
            .into_iter()
            .map(|(cardinality, planned)| {
                let outcome = planned.and_then(|planned| {
                    let hint = crate::v1::Sos1 {
                        binary_constraint_id: cardinality.into_inner(),
                        big_m_constraint_ids: planned
                            .relaxed_constraint_ids
                            .as_raw_btreeset()
                            .iter()
                            .copied()
                            .filter(|&id| id != cardinality.into_inner())
                            .collect(),
                        decision_variables: planned
                            .sos1_constraint
                            .variables()
                            .as_raw_btreeset()
                            .iter()
                            .copied()
                            .collect(),
                    };
                    // V1 omits selector-role mappings. Ensure the wire form retains
                    // enough information to reconstruct the checked formulation.
                    instance.sos1_big_m_promotion_request_from_v1_hint(&hint)?;
                    tightened_bounds
                        .intersect_with(&from_core_bounds(&planned.tightened_bounds))
                        .expect("a subset of validated SOS1 bound intersections is nonempty");
                    Ok(hint)
                });
                (cardinality, outcome)
            })
            .collect();
        (instance, outcomes, tightened_bounds)
    }

    /// Applies every successful entry to the unchanged bound instance.
    ///
    /// The returned map has exactly the same keys as the batch request.
    /// Rejected formulations retain their planning errors and have no
    /// storage effect. Successful entries are already jointly validated, so
    /// Apply introduces no new recoverable failure. A panic during their
    /// storage effects indicates an internal violation of this type's
    /// invariants.
    ///
    /// # Panics
    ///
    /// An `expect` failure denotes an SDK bug that violates the plan's stated
    /// invariants, not a failure permitted for a constructed plan. Every
    /// caller-controlled failure has already been recorded during planning.
    #[must_use = "each request has an aligned success or rejection result"]
    pub fn apply(self) -> Sos1BigMPromotion {
        let Self {
            instance,
            entries,
            tightened_bounds,
        } = self;
        let promotions: Vec<ommx_core::PlannedSos1BigM<f64>> = entries
            .values()
            .filter_map(|entry| entry.as_ref().ok().cloned())
            .collect();
        instance.commit_core_sos1_promotions(&promotions, &tightened_bounds);
        entries
            .into_iter()
            .map(|(cardinality, entry)| {
                (
                    cardinality,
                    entry.map(|planned| {
                        Sos1ConstraintID::from(planned.sos1_constraint_id.into_inner())
                    }),
                )
            })
            .collect()
    }
}

/// Mutable role-inference state for one legacy hinted member.
/// A successful conversion has at most one link per side and one selector;
/// conflicting insertions are rejected before a request is returned.
#[derive(Debug)]
struct LegacyV1FreshSelectorClaim {
    selector: VariableID,
    upper_link: Option<ConstraintID>,
    lower_link: Option<ConstraintID>,
}

impl Instance {
    /// Reconstruct an untrusted promotion request from one legacy v1 SOS1 hint.
    ///
    /// The legacy hint stores member IDs and an unordered flat list of Big-M
    /// row IDs, but not the member/selector/side role of each row. This
    /// conversion therefore inspects the supplied [`Instance`] and succeeds
    /// only when every listed row has one hinted member and one non-member
    /// selector and the complete mapping is unique. Duplicate IDs, stale
    /// active-row references, unused rows, and ambiguous or incomplete
    /// mappings are rejected.
    ///
    /// The returned request remains an untrusted claim. In particular, this
    /// conversion does not certify the Big-M bounds, link coefficients,
    /// cardinality semantics, or selector isolation. Pass it to
    /// [`Instance::promote_sos1_big_m`] for the complete checked promotion.
    /// Keeping conversion separate lets callers that obtained a raw
    /// [`crate::v1::Sos1`] independently decide when and how to apply it.
    /// The returned batch map contains exactly one entry, keyed by
    /// `hint.binary_constraint_id`. This method does not mutate the instance.
    pub fn sos1_big_m_promotion_request_from_v1_hint(
        &self,
        hint: &crate::v1::Sos1,
    ) -> crate::Result<Sos1BigMPromotionRequest> {
        let mut members = VariableIDSet::new();
        for &raw_id in &hint.decision_variables {
            let id = VariableID::from(raw_id);
            if !members.insert(id) {
                crate::bail!(
                    { ?id },
                    "Legacy v1 SOS1 hint lists decision variable {id:?} more than once"
                );
            }
        }
        if members.is_empty() {
            crate::bail!("Legacy v1 SOS1 hint must list at least one decision variable");
        }
        for &member in &members {
            if !self.decision_variables().contains_key(&member) {
                crate::bail!(
                    { ?member },
                    "Legacy v1 SOS1 hint member {member:?} is not registered in the current instance"
                );
            }
        }

        let cardinality_constraint = ConstraintID::from(hint.binary_constraint_id);
        let cardinality_row = self.active_constraints().get(&cardinality_constraint).ok_or_else(|| {
            crate::error!(
                { ?cardinality_constraint },
                "Legacy v1 SOS1 hint cardinality constraint {cardinality_constraint:?} is not active"
            )
        })?;

        let mut link_ids = BTreeSet::new();
        for &raw_id in &hint.big_m_constraint_ids {
            let id = ConstraintID::from(raw_id);
            if id == cardinality_constraint {
                crate::bail!(
                    { ?id },
                    "Legacy v1 SOS1 hint uses constraint {id:?} as both cardinality and Big-M link"
                );
            }
            if !link_ids.insert(id) {
                crate::bail!(
                    { ?id },
                    "Legacy v1 SOS1 hint lists Big-M constraint {id:?} more than once"
                );
            }
        }

        let mut fresh_claims = BTreeMap::<VariableID, LegacyV1FreshSelectorClaim>::new();
        let mut selector_owners = BTreeMap::<VariableID, VariableID>::new();
        for &id in &link_ids {
            let row = self.active_constraints().get(&id).ok_or_else(|| {
                crate::error!(
                    { ?id },
                    "Legacy v1 SOS1 hint Big-M constraint {id:?} is not active"
                )
            })?;
            let linear = row.function().as_linear().ok_or_else(|| {
                crate::error!(
                    { ?id },
                    "Legacy v1 SOS1 hint Big-M constraint {id:?} is not linear, so its selector role cannot be inferred"
                )
            })?;
            let support = linear
                .linear_terms()
                .map(|(variable, _)| variable)
                .collect::<VariableIDSet>();
            let linked_members = support.intersection(&members).copied().collect::<Vec<_>>();
            let selectors = support.difference(&members).copied().collect::<Vec<_>>();
            if linked_members.len() != 1 || selectors.len() != 1 {
                crate::bail!(
                    {
                        ?id,
                        hinted_members = linked_members.len(),
                        non_member_variables = selectors.len()
                    },
                    "Legacy v1 SOS1 hint Big-M constraint {id:?} must identify exactly one hinted member and one non-member selector"
                );
            }
            let member = linked_members[0];
            let selector = selectors[0];

            if let Some(previous_member) = selector_owners.insert(selector, member) {
                if previous_member != member {
                    crate::bail!(
                        { ?selector, ?member, ?previous_member },
                        "Legacy v1 SOS1 hint assigns selector {selector:?} to more than one member"
                    );
                }
            }

            let claim = fresh_claims
                .entry(member)
                .or_insert(LegacyV1FreshSelectorClaim {
                    selector,
                    upper_link: None,
                    lower_link: None,
                });
            if claim.selector != selector {
                crate::bail!(
                    { ?member, first_selector = ?claim.selector, ?selector },
                    "Legacy v1 SOS1 hint assigns different selectors to member {member:?}"
                );
            }

            let member_coefficient = linear
                .get(&LinearMonomial::Variable(member))
                .expect("member was collected from the linear row support")
                .into_inner();
            let (side, slot) = if member_coefficient > 0.0 {
                ("upper", &mut claim.upper_link)
            } else {
                ("lower", &mut claim.lower_link)
            };
            if let Some(previous_id) = slot.replace(id) {
                crate::bail!(
                    { ?member, ?selector, ?id, ?previous_id, side },
                    "Legacy v1 SOS1 hint assigns more than one {side} link to member {member:?}"
                );
            }
        }

        let cardinality_selectors = cardinality_row.function().required_ids();
        let mut selector_claims = BTreeMap::new();
        let mut assigned_selectors = VariableIDSet::new();
        let mut unresolved_members = Vec::new();
        for &member in &members {
            let variable = &self.decision_variables()[&member];
            let is_binary = variable.kind() == Kind::Binary;
            if is_binary {
                if fresh_claims.remove(&member).is_some() {
                    crate::bail!(
                        { ?member },
                        "Legacy v1 SOS1 hint assigns a Big-M link to binary member {member:?}"
                    );
                }
                assigned_selectors.insert(member);
                selector_claims.insert(member, Sos1BigMSelectorClaim::Reused);
            } else if let Some(claim) = fresh_claims.remove(&member) {
                assigned_selectors.insert(claim.selector);
                selector_claims.insert(
                    member,
                    Sos1BigMSelectorClaim::Fresh {
                        selector: claim.selector,
                        upper_link: claim.upper_link,
                        lower_link: claim.lower_link,
                    },
                );
            } else {
                unresolved_members.push(member);
            }
        }
        debug_assert!(fresh_claims.is_empty());

        let unresolved_selectors = cardinality_selectors
            .difference(&assigned_selectors)
            .copied()
            .collect::<Vec<_>>();
        match (unresolved_members.len(), unresolved_selectors.len()) {
            (0, 0) => {}
            (1, 1) => {
                selector_claims.insert(
                    unresolved_members[0],
                    Sos1BigMSelectorClaim::Fresh {
                        selector: unresolved_selectors[0],
                        upper_link: None,
                        lower_link: None,
                    },
                );
            }
            (members, selectors) if members > 1 && members == selectors => {
                crate::bail!(
                    {
                        unresolved_members = members,
                        unresolved_selectors = selectors
                    },
                    "Legacy v1 SOS1 hint is ambiguous: it does not map unlinked members to cardinality selectors"
                );
            }
            (members, selectors) => {
                crate::bail!(
                    {
                        unresolved_members = members,
                        unresolved_selectors = selectors
                    },
                    "Legacy v1 SOS1 hint is incomplete: it does not uniquely identify every member selector"
                );
            }
        }

        Ok(BTreeMap::from([(cardinality_constraint, selector_claims)]))
    }

    /// Check and reconcile SOS1 Big-M promotion requests as one batch.
    ///
    /// Every request is checked against the same unchanged instance. The
    /// resulting plan retains exactly one success or rejection for every
    /// cardinality constraint ID. Individually invalid formulations are rejected
    /// independently. If otherwise valid requests consume any of the same
    /// regular rows, every participant in that conflict is rejected; unrelated
    /// requests remain applicable. SOS1 members may be shared by independent
    /// requests.
    ///
    /// An empty request map produces an empty, fully valid plan.
    ///
    /// Each request is untrusted. This method validates all of the following
    /// against the current instance before mutation:
    ///
    /// - a non-empty member set with finite supported domains after tightening;
    /// - exact agreement between binary members and reused-selector roles;
    /// - distinct binary fresh selectors outside the member set, whose domains
    ///   permit every canonical nonzero indicator of their members;
    /// - upper and lower links that normalize to the expected two-variable
    ///   Big-M shape and preserve the claimed formulation's projected feasible
    ///   set over the mathematical member domains;
    /// - the exact canonical selector-cardinality row;
    /// - absence of every fresh selector from current active solver input,
    ///   except for the claimed formulation rows;
    ///
    /// Rust-side concepts not modeled by the initial Lean semantics are
    /// handled conservatively. Selected semi variables, fixed or dependent
    /// members, and already fixed/dependent fresh
    /// selectors are rejected. The output objective, inactive constraints,
    /// named functions, and dependency RHS expressions are outside active
    /// solver input. They may reference fresh selectors and observe the
    /// canonical dependent-selector value during evaluation. Row context,
    /// selector labels, unrelated nonlinear expressions, and unrelated special
    /// constraints are also preserved unchanged.
    /// Calling this family-specific method is the explicit request to add the
    /// SOS1 capability to the instance; request rejection means only that the
    /// claimed formulation is outside this conservative checker.
    ///
    /// Positive scaling of a link does not change its mathematical meaning.
    /// Bounds are derived directly from each request's validated link coefficients
    /// and the original binary selector domains. Coefficient ratios are computed
    /// as exact rational numbers, rounded down for integer members, and converted
    /// to outward-rounded floating-point bounds. No cardinality row or unrelated
    /// constraint is used. Exact bound clipping retains even sub-tolerance updates;
    /// neither inference nor application reads the default tolerance.
    /// Big-M must cover the resulting stored member bounds exactly; any remaining
    /// shortfall is rejected. Coverage compares
    /// the original f64 coefficients as exact rational numbers, avoiding
    /// division-rounding artifacts. The normalized Big-M and endpoint
    /// residuals must also remain finite.
    ///
    /// Promotion preserves the objective and mathematical feasible region on
    /// original members after existentially quantifying fresh selectors. It
    /// does not promise identical constraint violations or feasibility at a
    /// finite [`crate::ATol`]. Evaluation and dependent-selector reconstruction
    /// still use the caller's evaluation tolerance. Link-bound inference and
    /// coverage validation use the mathematical domains without expanding them.
    /// Unrelated inactive history is preserved rather than reinterpreted.
    ///
    /// Planning does not mutate the instance. The returned plan holds its
    /// exclusive borrow, so callers may inspect [`Sos1BigMPromotionPlan::rejections`]
    /// and drop it to apply nothing. If the caller invokes
    /// [`Sos1BigMPromotionPlan::apply`], every successful request applies its
    /// pending bounds, relaxes
    /// its verified formulation rows, retains fresh selectors as dependent
    /// variables, and inserts a new active SOS1 constraint. Rejected requests
    /// have no storage effect, while independent successful entries are still
    /// applied.
    ///
    /// Target IDs are allocated together only after validation and conflict
    /// detection. If the target SOS1 ID namespace cannot fit every otherwise
    /// successful request, those requests are rejected before mutation. The
    /// returned batch plan holds an exclusive borrow of this instance until
    /// it is dropped or consumed by Apply, so successful effects cannot become
    /// stale. Neither planning nor application clones the [`Instance`], and no
    /// rollback path is needed because all recoverable failures are retained
    /// by the plan before mutation.
    pub fn plan_promote_sos1_big_m(
        &mut self,
        request: &Sos1BigMPromotionRequest,
    ) -> Sos1BigMPromotionPlan<'_> {
        Sos1BigMPromotionPlan::new(self, request)
    }

    /// Plans and immediately applies SOS1 Big-M promotions as one batch.
    ///
    /// This is the best-effort convenience form of
    /// [`Self::plan_promote_sos1_big_m`]. The returned map has exactly the same
    /// keys as the batch request. Independently valid formulations are
    /// applied even when other entries are rejected. Use
    /// [`Self::promote_sos1_big_m_if_fully_valid`] when all requests must be
    /// valid, or [`Self::plan_promote_sos1_big_m`] to inspect the plan before
    /// choosing an application policy.
    #[must_use = "each request has an aligned success or rejection result"]
    pub fn promote_sos1_big_m(&mut self, request: &Sos1BigMPromotionRequest) -> Sos1BigMPromotion {
        self.plan_promote_sos1_big_m(request).apply()
    }

    /// Plans and applies SOS1 Big-M promotions only if the full batch is valid.
    ///
    /// This all-or-nothing convenience form leaves the instance unchanged and
    /// returns [`Sos1BigMPromotionBatchRejected`] in the error chain if any
    /// formulation is rejected. On success it returns the same batch report
    /// as the best-effort API, with every entry successful. An empty request
    /// succeeds without inspecting any rows or member domains.
    ///
    /// Use [`Self::promote_sos1_big_m`] when independently valid requests should
    /// still be applied from a partially rejected batch, or
    /// [`Self::plan_promote_sos1_big_m`] when the plan must be inspected before
    /// choosing an application policy.
    ///
    /// # Panics
    ///
    /// Panics only if an internal plan invariant is violated while applying a
    /// fully valid plan. See
    /// [`Sos1BigMPromotionPlan::apply_if_fully_valid`] for details.
    pub fn promote_sos1_big_m_if_fully_valid(
        &mut self,
        request: &Sos1BigMPromotionRequest,
    ) -> crate::Result<Sos1BigMPromotion> {
        self.plan_promote_sos1_big_m(request).apply_if_fully_valid()
    }

    /// Commit a batch of [`ommx_core::PlannedSos1BigM`] promotions validated
    /// against this instance.
    pub(super) fn commit_core_sos1_promotions(
        &mut self,
        promotions: &[ommx_core::PlannedSos1BigM<f64>],
        tightened_bounds: &Bounds,
    ) {
        self.clip_bounds_exact(tightened_bounds)
            .expect("bound updates were validated against the exclusively borrowed instance");
        if promotions.is_empty() {
            return;
        }

        let inactive_metadata = promotions
            .iter()
            .flat_map(|planned| {
                let target = Sos1ConstraintID::from(planned.sos1_constraint_id.into_inner());
                planned
                    .relaxed_constraint_ids
                    .as_raw_btreeset()
                    .iter()
                    .map(move |&raw_id| {
                        (
                            ConstraintID::from(raw_id),
                            InactiveConstraintMetadata {
                                skip_feasibility_check: false,
                                reason: PROMOTION_REASON.to_string(),
                                parameters: [(
                                    "sos1_constraint_id".to_string(),
                                    target.to_string(),
                                )]
                                .into_iter()
                                .collect(),
                            },
                        )
                    })
            })
            .collect();

        // The prepared effects prove that every row is active and claimed
        // once, so this storage-level validation cannot reject a valid plan.
        self.constraint_collection
            .move_active_rows_to_inactive_with_reasons(inactive_metadata)
            .expect("regular row availability is a Sos1BigMPromotionPlan invariant");

        let dependencies =
            std::mem::take(&mut self.decision_variable_dependency)
                .into_iter()
                .chain(promotions.iter().flat_map(|planned| {
                    planned.fresh_selectors.as_raw_btreemap().iter().map(
                        |(&raw_member, &selector)| {
                            (
                                VariableID::from(selector.into_inner()),
                                Function::from(crate::linear!(raw_member)).signum().abs(),
                            )
                        },
                    )
                }));
        self.decision_variable_dependency = crate::AcyclicAssignments::new(dependencies)
            .expect("acyclic dependencies are a Sos1BigMPromotionPlan invariant");

        for planned in promotions {
            let target = Sos1ConstraintID::from(planned.sos1_constraint_id.into_inner());
            let sos1 = Sos1Constraint::new(from_core_var_set(planned.sos1_constraint.variables()))
                .expect("validated SOS1 members are non-empty");
            self.sos1_constraint_collection
                .insert_active_with_context(target, sos1, ConstraintContext::default())
                .expect("fresh SOS1 IDs are a Sos1BigMPromotionPlan invariant");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        coeff, linear, quadratic, ATol, AcyclicAssignments, Bound, Constraint, DecisionVariable,
        DecisionVariableRole, Equality, Evaluate, Function, InactiveConstraintMetadata,
        IndicatorConstraint, Linear, ModelingLabel, NamedFunction, OneHotConstraint, Sense,
    };
    use crate::{EvaluatedConstraintBehavior, SampledConstraintBehavior};

    fn canonical_sos1_big_m_cardinality(
        selectors: impl IntoIterator<Item = VariableID>,
    ) -> crate::Result<Constraint> {
        let function = selectors.into_iter().try_fold(
            Linear::from(crate::coeff!(-1.0)),
            |sum, selector| {
                sum + Linear::single_term(LinearMonomial::Variable(selector), crate::coeff!(1.0))
            },
        )?;
        Ok(Constraint::less_than_or_equal_to_zero(Function::from(
            function,
        )))
    }

    fn member_binary_id() -> VariableID {
        VariableID::from(0)
    }

    fn member_integer_id() -> VariableID {
        VariableID::from(1)
    }

    fn selector_id() -> VariableID {
        VariableID::from(10)
    }

    fn unrelated_id() -> VariableID {
        VariableID::from(20)
    }

    fn upper_row_id() -> ConstraintID {
        ConstraintID::from(100)
    }

    fn lower_row_id() -> ConstraintID {
        ConstraintID::from(101)
    }

    fn cardinality_row_id() -> ConstraintID {
        ConstraintID::from(102)
    }

    fn integer(lower: f64, upper: f64) -> DecisionVariable {
        DecisionVariable::new(
            Kind::Integer,
            Bound::new(lower, upper).unwrap(),
            ATol::default(),
        )
        .unwrap()
    }

    fn two_term_link_for(
        member: VariableID,
        selector: VariableID,
        member_coefficient: f64,
        selector_coefficient: f64,
    ) -> Constraint {
        let function = (crate::Linear::single_term(
            LinearMonomial::Variable(member),
            crate::Coefficient::try_from(member_coefficient).unwrap(),
        ) + crate::Linear::single_term(
            LinearMonomial::Variable(selector),
            crate::Coefficient::try_from(selector_coefficient).unwrap(),
        ))
        .unwrap();
        Constraint::less_than_or_equal_to_zero(Function::from(function))
    }

    fn two_term_link(member_coefficient: f64, selector_coefficient: f64) -> Constraint {
        two_term_link_for(
            member_integer_id(),
            selector_id(),
            member_coefficient,
            selector_coefficient,
        )
    }

    fn upper_link(scale: f64, big_m: f64) -> Constraint {
        two_term_link(scale, -scale * big_m)
    }

    fn lower_link(scale: f64, big_m: f64) -> Constraint {
        two_term_link(-scale, -scale * big_m)
    }

    fn mixed_instance() -> (Instance, Sos1BigMPromotionRequest) {
        let constraints = BTreeMap::from([
            (upper_row_id(), upper_link(1.0, 3.0)),
            (lower_row_id(), lower_link(1.0, 2.0)),
            (
                cardinality_row_id(),
                canonical_sos1_big_m_cardinality([member_binary_id(), selector_id()]).unwrap(),
            ),
        ]);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (member_binary_id(), DecisionVariable::binary()),
                (member_integer_id(), integer(-2.0, 3.0)),
                (selector_id(), DecisionVariable::binary()),
                (unrelated_id(), DecisionVariable::continuous()),
            ]))
            .active_constraints(constraints)
            .build()
            .unwrap();
        let request = BTreeMap::from([(
            cardinality_row_id(),
            BTreeMap::from([
                (member_binary_id(), Sos1BigMSelectorClaim::Reused),
                (
                    member_integer_id(),
                    Sos1BigMSelectorClaim::Fresh {
                        selector: selector_id(),
                        upper_link: Some(upper_row_id()),
                        lower_link: Some(lower_row_id()),
                    },
                ),
            ]),
        )]);
        (instance, request)
    }

    fn fresh_instance(
        member: DecisionVariable,
        upper_link_id: Option<ConstraintID>,
        lower_link_id: Option<ConstraintID>,
    ) -> (Instance, Sos1BigMPromotionRequest) {
        let bound = member.bound();
        let mut constraints = BTreeMap::new();
        if let Some(id) = upper_link_id {
            constraints.insert(id, upper_link(1.0, bound.upper()));
        }
        if let Some(id) = lower_link_id {
            constraints.insert(id, lower_link(1.0, -bound.lower()));
        }
        constraints.insert(
            cardinality_row_id(),
            canonical_sos1_big_m_cardinality([selector_id()]).unwrap(),
        );
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (member_integer_id(), member),
                (selector_id(), DecisionVariable::binary()),
            ]))
            .active_constraints(constraints)
            .build()
            .unwrap();
        let request = BTreeMap::from([(
            cardinality_row_id(),
            BTreeMap::from([(
                member_integer_id(),
                Sos1BigMSelectorClaim::Fresh {
                    selector: selector_id(),
                    upper_link: upper_link_id,
                    lower_link: lower_link_id,
                },
            )]),
        )]);
        (instance, request)
    }

    fn shared_member_batch_instance() -> (Instance, Sos1BigMPromotionRequest) {
        let member = member_integer_id();
        let selectors = [selector_id(), VariableID::from(11)];
        let row_ids = [
            [upper_row_id(), lower_row_id(), cardinality_row_id()],
            [
                ConstraintID::from(200),
                ConstraintID::from(201),
                ConstraintID::from(202),
            ],
        ];
        let mut constraints = BTreeMap::new();
        let mut requests = BTreeMap::new();
        for (selector, [upper, lower, cardinality]) in selectors.into_iter().zip(row_ids) {
            constraints.insert(upper, two_term_link_for(member, selector, 1.0, -3.0));
            constraints.insert(lower, two_term_link_for(member, selector, -1.0, -2.0));
            constraints.insert(
                cardinality,
                canonical_sos1_big_m_cardinality([selector]).unwrap(),
            );
            requests.insert(
                cardinality,
                BTreeMap::from([(
                    member,
                    Sos1BigMSelectorClaim::Fresh {
                        selector,
                        upper_link: Some(upper),
                        lower_link: Some(lower),
                    },
                )]),
            );
        }
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (member, integer(-2.0, 3.0)),
                (selectors[0], DecisionVariable::binary()),
                (selectors[1], DecisionVariable::binary()),
            ]))
            .active_constraints(constraints)
            .build()
            .unwrap();
        (instance, requests)
    }

    fn overlapping_batch_instance() -> (Instance, Sos1BigMPromotionRequest) {
        let (mut instance, mut request) = shared_member_batch_instance();
        let duplicate_cardinality = ConstraintID::from(103);
        let row = instance.active_constraints()[&cardinality_row_id()].clone();
        instance
            .constraint_collection
            .insert_active_with_context(duplicate_cardinality, row, ConstraintContext::default())
            .unwrap();
        request.insert(
            duplicate_cardinality,
            request[&cardinality_row_id()].clone(),
        );
        (instance, request)
    }

    fn promote_one(
        instance: &mut Instance,
        request: &Sos1BigMPromotionRequest,
    ) -> crate::Result<Sos1ConstraintID> {
        let mut outcomes = instance.promote_sos1_big_m(request);
        assert_eq!(
            outcomes.len(),
            1,
            "one request must produce exactly one aligned SOS1 promotion outcome"
        );
        outcomes
            .pop_first()
            .expect("one formulation must retain its keyed SOS1 promotion outcome")
            .1
    }

    fn assert_atomic_rejection(
        mut instance: Instance,
        request: &Sos1BigMPromotionRequest,
        expected: &str,
    ) {
        let before = instance.clone();
        let error = promote_one(&mut instance, request).unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "expected {expected:?} in error, got: {error:#}"
        );
        assert_eq!(instance, before);
    }

    #[test]
    fn promotes_mixed_formulation_and_retains_history() {
        let (mut instance, request) = mixed_instance();
        assert_eq!(
            instance.decision_variable_role(selector_id()),
            Some(DecisionVariableRole::Active)
        );
        let promotion = promote_one(&mut instance, &request).unwrap();

        assert_eq!(promotion, Sos1ConstraintID::from(103));
        assert_eq!(
            &instance.active_sos1_constraints()[&promotion].variables,
            &VariableIDSet::from([member_binary_id(), member_integer_id()])
        );
        assert_eq!(
            instance.decision_variable_dependency().get(&selector_id()),
            Some(
                &Function::from(crate::linear!(member_integer_id().into_inner()))
                    .signum()
                    .abs()
            )
        );
        assert_eq!(
            instance
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([upper_row_id(), lower_row_id(), cardinality_row_id()])
        );
        assert!(instance.decision_variables().contains_key(&selector_id()));
        assert_eq!(
            instance.decision_variable_role(selector_id()),
            Some(DecisionVariableRole::Dependent)
        );
        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints().len(), 3);
        assert!(instance
            .inactive_constraints()
            .values()
            .all(|(_, reason)| reason.reason == "promoted validated SOS1 Big-M formulation"));
        assert!(instance.decision_variables().contains_key(&unrelated_id()));

        let zero = instance
            .populate_state(
                crate::v1::State::from_iter([(0, 0.0), (1, 0.0)]),
                ATol::default(),
            )
            .unwrap();
        assert_eq!(zero.entries[&10], 0.0);
        let nonzero = instance
            .populate_state(
                crate::v1::State::from_iter([(0, 0.0), (1, -2.0)]),
                ATol::default(),
            )
            .unwrap();
        assert_eq!(nonzero.entries[&10], 1.0);
    }

    #[test]
    fn batch_promotes_disjoint_formulations_with_shared_member() {
        let (mut instance, requests) = shared_member_batch_instance();

        let plan = instance.plan_promote_sos1_big_m(&requests);
        assert!(plan.is_fully_valid());
        assert_eq!(plan.rejections().count(), 0);
        let outcomes = plan.apply();

        assert_eq!(outcomes.len(), 2);
        assert_eq!(
            outcomes.keys().collect::<Vec<_>>(),
            requests.keys().collect::<Vec<_>>()
        );
        let promotions = outcomes
            .values()
            .map(|outcome| *outcome.as_ref().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            promotions,
            vec![Sos1ConstraintID::from(203), Sos1ConstraintID::from(204)]
        );
        assert!(promotions
            .iter()
            .all(
                |promotion| instance.active_sos1_constraints()[promotion].variables
                    == VariableIDSet::from([member_integer_id()])
            ));
        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints().len(), 6);
        assert_eq!(instance.active_sos1_constraints().len(), 2);
        assert_eq!(instance.decision_variable_dependency().len(), 2);
        assert!(instance
            .decision_variable_dependency()
            .get(&selector_id())
            .is_some());
        assert!(instance
            .decision_variable_dependency()
            .get(&VariableID::from(11))
            .is_some());
    }

    #[test]
    fn empty_batch_is_a_no_op() {
        let (mut instance, _) = mixed_instance();
        let before = instance.clone();

        let plan = instance.plan_promote_sos1_big_m(&BTreeMap::new());
        assert!(plan.is_fully_valid());
        assert_eq!(plan.rejections().count(), 0);
        let outcomes = plan.apply();

        assert!(outcomes.is_empty());
        assert_eq!(instance, before);
    }

    #[test]
    fn batch_reconstruction_preserves_existing_dependencies_on_both_selectors() {
        let (mut instance, request) = shared_member_batch_instance();
        instance
            .add_decision_variable(unrelated_id(), integer(0.0, 2.0), Default::default())
            .unwrap();
        instance.decision_variable_dependency = AcyclicAssignments::new([(
            unrelated_id(),
            Function::from((linear!(10) + linear!(11)).unwrap()).abs(),
        )])
        .unwrap();
        let original_dependency = instance
            .decision_variable_dependency
            .get(&unrelated_id())
            .unwrap()
            .clone();

        let report = instance
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap();

        assert!(report.values().all(Result::is_ok));
        assert_eq!(instance.decision_variable_dependency.len(), 3);
        assert_eq!(
            instance.decision_variable_dependency.get(&unrelated_id()),
            Some(&original_dependency)
        );
        for (member_value, selector_value) in [(0.0, 0.0), (-2.0, 1.0), (3.0, 1.0)] {
            let state = instance
                .populate_state(
                    crate::v1::State::from_iter([(1, member_value)]),
                    ATol::default(),
                )
                .unwrap();
            assert_eq!(state.entries[&10], selector_value);
            assert_eq!(state.entries[&11], selector_value);
            assert_eq!(state.entries[&20], 2.0 * selector_value);
        }
        assert_eq!(
            Instance::from_v2_bytes(&instance.to_v2_bytes()).unwrap(),
            instance
        );
    }

    #[test]
    fn rejected_plan_can_be_inspected_and_dropped_without_mutation() {
        let (mut instance, mut requests) = shared_member_batch_instance();
        let claims = requests.remove(&cardinality_row_id()).unwrap();
        requests.insert(ConstraintID::from(999), claims);
        let before = instance.clone();

        {
            let plan = instance.plan_promote_sos1_big_m(&requests);
            assert!(!plan.is_fully_valid());
            let rejections = plan.rejections().collect::<Vec<_>>();
            assert_eq!(rejections.len(), 1);
            assert_eq!(rejections[0].0, ConstraintID::from(999));
            assert!(rejections[0]
                .1
                .to_string()
                .contains("cardinality constraint ConstraintID(999) is not active"));
        }

        assert_eq!(instance, before);
    }

    #[test]
    fn fully_valid_application_reports_every_rejection_without_mutation() {
        let (mut instance, mut requests) = overlapping_batch_instance();
        requests.insert(ConstraintID::from(999), BTreeMap::new());
        let before = instance.clone();

        let error = instance
            .promote_sos1_big_m_if_fully_valid(&requests)
            .unwrap_err();
        let rejected = error
            .downcast_ref::<Sos1BigMPromotionBatchRejected>()
            .expect("the strict batch error retains its domain signal");

        assert_eq!(rejected.request_count(), 4);
        let rejections = rejected.rejections().collect::<Vec<_>>();
        assert_eq!(
            rejections
                .iter()
                .map(|(index, _)| *index)
                .collect::<Vec<_>>(),
            vec![
                cardinality_row_id(),
                ConstraintID::from(103),
                ConstraintID::from(999)
            ]
        );
        assert!(rejections[2]
            .1
            .to_string()
            .contains("must contain at least one member"));
        assert!(rejections[..2].iter().all(|(_, error)| error
            .to_string()
            .contains("outside the claimed formulation rows")));
        assert!(error
            .to_string()
            .contains("SOS1 Big-M promotion rejected 3 of 4 requests"));
        assert_eq!(instance, before);
    }

    #[test]
    fn fully_valid_application_preserves_all_request_keys() {
        let (mut instance, requests) = shared_member_batch_instance();

        let promotions = instance
            .promote_sos1_big_m_if_fully_valid(&requests)
            .unwrap();

        assert_eq!(promotions.len(), 2);
        assert_eq!(
            promotions
                .values()
                .map(|result| *result.as_ref().unwrap())
                .collect::<Vec<_>>(),
            vec![Sos1ConstraintID::from(203), Sos1ConstraintID::from(204)]
        );
        assert_eq!(
            promotions.keys().collect::<Vec<_>>(),
            requests.keys().collect::<Vec<_>>()
        );
        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints().len(), 6);
        assert_eq!(instance.active_sos1_constraints().len(), 2);
    }

    #[test]
    fn empty_fully_valid_application_is_a_no_op() {
        let (mut instance, _) = mixed_instance();
        let before = instance.clone();

        let promotions = instance
            .promote_sos1_big_m_if_fully_valid(&BTreeMap::new())
            .unwrap();

        assert!(promotions.is_empty());
        assert_eq!(instance, before);
    }

    #[test]
    fn batch_rejects_overlapping_formulations_and_promotes_unrelated_formulation() {
        let (mut instance, requests) = overlapping_batch_instance();

        let outcomes = instance.promote_sos1_big_m(&requests);

        assert_eq!(
            outcomes.keys().collect::<Vec<_>>(),
            requests.keys().collect::<Vec<_>>()
        );
        assert!(outcomes[&cardinality_row_id()]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("outside the claimed formulation rows"));
        assert!(outcomes[&ConstraintID::from(103)].is_err());
        let promotion = outcomes[&ConstraintID::from(202)].as_ref().unwrap();
        assert_eq!(*promotion, Sos1ConstraintID::from(203));
        assert_eq!(instance.active_sos1_constraints().len(), 1);
        for id in [
            upper_row_id(),
            lower_row_id(),
            cardinality_row_id(),
            ConstraintID::from(103),
        ] {
            assert!(instance.active_constraints().contains_key(&id));
        }
        for id in [
            ConstraintID::from(200),
            ConstraintID::from(201),
            ConstraintID::from(202),
        ] {
            assert!(instance.inactive_constraints().contains_key(&id));
        }
    }

    #[test]
    fn batch_rejects_an_invalid_request_and_promotes_an_independent_request() {
        let (mut instance, mut requests) = shared_member_batch_instance();
        let claims = requests.remove(&cardinality_row_id()).unwrap();
        requests.insert(ConstraintID::from(999), claims);

        let plan = instance.plan_promote_sos1_big_m(&requests);
        assert!(!plan.is_fully_valid());
        assert_eq!(
            plan.rejections()
                .map(|(index, _)| index)
                .collect::<Vec<_>>(),
            vec![ConstraintID::from(999)]
        );
        let outcomes = plan.apply();

        assert_eq!(outcomes.len(), 2);
        assert_eq!(
            outcomes.keys().collect::<Vec<_>>(),
            requests.keys().collect::<Vec<_>>()
        );
        assert!(outcomes[&ConstraintID::from(999)].is_err());
        assert_eq!(
            *outcomes[&ConstraintID::from(202)].as_ref().unwrap(),
            Sos1ConstraintID::from(203)
        );
        for id in [upper_row_id(), lower_row_id(), cardinality_row_id()] {
            assert!(instance.active_constraints().contains_key(&id));
        }
        for id in [
            ConstraintID::from(200),
            ConstraintID::from(201),
            ConstraintID::from(202),
        ] {
            assert!(instance.inactive_constraints().contains_key(&id));
        }
    }

    #[test]
    fn invalid_request_does_not_conflict_with_a_valid_claim_on_the_same_rows() {
        let (mut instance, mut request) = mixed_instance();
        let mut invalid = request[&cardinality_row_id()].clone();
        invalid.insert(VariableID::from(999), Sos1BigMSelectorClaim::Reused);
        request.insert(ConstraintID::from(999), invalid);

        let outcomes = instance.promote_sos1_big_m(&request);

        assert_eq!(outcomes.len(), 2);
        assert!(outcomes[&ConstraintID::from(999)].is_err());
        assert_eq!(
            *outcomes[&cardinality_row_id()].as_ref().unwrap(),
            Sos1ConstraintID::from(103)
        );
        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints().len(), 3);
        assert_eq!(instance.active_sos1_constraints().len(), 1);
    }

    #[test]
    fn batch_rejects_id_exhaustion_before_any_mutation() {
        let (mut instance, requests) = shared_member_batch_instance();
        instance
            .sos1_constraint_collection
            .insert_active_with_context(
                Sos1ConstraintID::from(u64::MAX),
                Sos1Constraint::new(VariableIDSet::from([member_integer_id()])).unwrap(),
                ConstraintContext::default(),
            )
            .unwrap();
        let before = instance.clone();

        let outcomes = instance.promote_sos1_big_m(&requests);

        assert!(outcomes.values().all(Result::is_err));
        assert!(outcomes.values().all(|outcome| outcome
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("Cannot allocate SOS1 constraint IDs")));
        assert_eq!(instance, before);
    }

    #[test]
    fn batch_id_reservation_accounts_for_inactive_ids_and_the_whole_batch() {
        for (maximum, fits) in [(u64::MAX - 2, true), (u64::MAX - 1, false)] {
            for strict in [false, true] {
                let (mut instance, request) = shared_member_batch_instance();
                let maximum = Sos1ConstraintID::from(maximum);
                instance
                    .sos1_constraint_collection
                    .insert_active_with_context(
                        maximum,
                        Sos1Constraint::new(VariableIDSet::from([member_integer_id()])).unwrap(),
                        ConstraintContext::default(),
                    )
                    .unwrap();
                instance
                    .sos1_constraint_collection
                    .deactivate(maximum, test_inactive_metadata())
                    .unwrap();
                let before = instance.clone();

                let report = if strict {
                    match instance.promote_sos1_big_m_if_fully_valid(&request) {
                        Ok(report) => report,
                        Err(error) => {
                            assert!(!fits);
                            let rejected = error
                                .downcast_ref::<Sos1BigMPromotionBatchRejected>()
                                .unwrap();
                            assert_eq!(rejected.request_count(), 2);
                            assert_eq!(rejected.rejections().count(), 2);
                            assert_eq!(instance, before);
                            continue;
                        }
                    }
                } else {
                    instance.promote_sos1_big_m(&request)
                };
                assert_eq!(
                    report.keys().collect::<Vec<_>>(),
                    request.keys().collect::<Vec<_>>()
                );
                if fits {
                    assert_eq!(
                        report
                            .values()
                            .map(|outcome| outcome.as_ref().unwrap().into_inner())
                            .collect::<Vec<_>>(),
                        vec![u64::MAX - 1, u64::MAX],
                    );
                    assert!(instance.inactive_sos1_constraints().contains_key(&maximum));
                    assert_eq!(instance.inactive_constraints().len(), 6);
                } else {
                    assert!(report.values().all(Result::is_err));
                    assert_eq!(instance, before);
                }
            }
        }
    }

    #[test]
    fn a_fresh_selector_cannot_become_a_member_of_another_successful_promotion() {
        let (mut instance, mut request) = shared_member_batch_instance();
        let reused_cardinality = instance
            .add_constraint(
                canonical_sos1_big_m_cardinality([selector_id()]).unwrap(),
                ConstraintContext::default(),
            )
            .unwrap();
        request.insert(
            reused_cardinality,
            BTreeMap::from([(selector_id(), Sos1BigMSelectorClaim::Reused)]),
        );

        let report = instance.promote_sos1_big_m(&request);

        assert!(report[&cardinality_row_id()]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("outside the claimed formulation rows"));
        assert!(report[&ConstraintID::from(202)].is_ok());
        let reused_sos1 = report[&reused_cardinality].as_ref().unwrap();
        assert_eq!(
            instance.active_sos1_constraints()[reused_sos1].variables,
            VariableIDSet::from([selector_id()])
        );
        assert!(instance
            .decision_variable_dependency()
            .get(&selector_id())
            .is_none());
        assert!(instance
            .decision_variable_dependency()
            .get(&VariableID::from(11))
            .is_some());
        assert!(instance
            .active_constraints()
            .contains_key(&cardinality_row_id()));
    }

    #[test]
    fn reconciliation_rejects_every_row_claimant_but_ignores_invalid_entries() {
        // Isolate cross-candidate row conflict reconciliation in `ommx_core::plan_promote_sos1_big_m`
        // via a mock view where selector isolation does not preempt overlap detection.
        struct OverlapView(Instance);
        impl ommx_core::PromotionView<f64> for OverlapView {
            fn decision_variable(
                &self,
                var_id: ommx_core::VariableID,
            ) -> Option<ommx_core::DecisionVariable<f64>> {
                OmmxPromotionView::new(&self.0).decision_variable(var_id)
            }
            fn clip_variable_bound(
                &self,
                var_id: ommx_core::VariableID,
                interval: &ommx_core::Bound<f64>,
            ) -> Option<ommx_core::Bound<f64>> {
                OmmxPromotionView::new(&self.0).clip_variable_bound(var_id, interval)
            }
            fn fixed_value(&self, var_id: ommx_core::VariableID) -> Option<f64> {
                OmmxPromotionView::new(&self.0).fixed_value(var_id)
            }
            fn is_dependent(&self, var_id: ommx_core::VariableID) -> bool {
                OmmxPromotionView::new(&self.0).is_dependent(var_id)
            }
            fn regular_row(
                &self,
                row_id: ommx_core::ConstraintID,
            ) -> ommx_core::RegularRowLookup<f64> {
                OmmxPromotionView::new(&self.0).regular_row(row_id)
            }
            fn selector_used_outside(
                &self,
                _: ommx_core::VariableID,
                _: ommx_core::ConstraintID,
                _: Option<ommx_core::ConstraintID>,
                _: Option<ommx_core::ConstraintID>,
            ) -> bool {
                false
            }
            fn next_constraint_id(&self) -> Option<u64> {
                OmmxPromotionView::new(&self.0).next_constraint_id()
            }
        }

        let (mut instance, _) = mixed_instance();
        // Add a second cardinality row (200) and third cardinality row (300) sharing upper_row_id()
        // and lower_row_id() respectively, plus an independent valid request (400) and an invalid one (500).
        let extra_bin = VariableID::from(30);
        instance
            .decision_variables
            .insert(
                extra_bin,
                DecisionVariable::binary(),
                ModelingLabel::default(),
                None,
                ATol::default(),
            )
            .unwrap();
        instance
            .insert_constraint(
                ConstraintID::from(200),
                canonical_sos1_big_m_cardinality([selector_id()]).unwrap(),
            )
            .unwrap();
        instance
            .insert_constraint(
                ConstraintID::from(400),
                canonical_sos1_big_m_cardinality([extra_bin]).unwrap(),
            )
            .unwrap();

        let shared_claim = Sos1BigMSelectorClaim::Fresh {
            selector: selector_id(),
            upper_link: Some(upper_row_id()),
            lower_link: Some(lower_row_id()),
        };
        let req = BTreeMap::from([
            (
                cardinality_row_id(),
                BTreeMap::from([
                    (member_integer_id(), shared_claim),
                    (member_binary_id(), Sos1BigMSelectorClaim::Reused),
                ]),
            ),
            (
                ConstraintID::from(200),
                BTreeMap::from([(member_integer_id(), shared_claim)]),
            ),
            (
                ConstraintID::from(400),
                BTreeMap::from([(extra_bin, Sos1BigMSelectorClaim::Reused)]),
            ),
            (
                ConstraintID::from(500),
                BTreeMap::from([(extra_bin, Sos1BigMSelectorClaim::Reused)]),
            ),
        ]);
        let core_req = to_core_sos1_request(&req);
        let plan = ommx_core::plan_promote_sos1_big_m(&OverlapView(instance), &core_req);

        assert!(matches!(
            plan.entries.get(ommx_core::ConstraintID::new(
                cardinality_row_id().into_inner()
            )),
            Some(Err(ommx_core::Sos1PromotionError::RowConflict { .. }))
        ));
        assert!(matches!(
            plan.entries.get(ommx_core::ConstraintID::new(200)),
            Some(Err(ommx_core::Sos1PromotionError::RowConflict { .. }))
        ));
        assert!(matches!(
            plan.entries.get(ommx_core::ConstraintID::new(400)),
            Some(Ok(_))
        ));
        assert!(matches!(
            plan.entries.get(ommx_core::ConstraintID::new(500)),
            Some(Err(ommx_core::Sos1PromotionError::CardinalityNotActive(_)))
        ));
    }

    #[test]
    fn promotion_preserves_the_claimed_formulations_projected_feasibility() {
        let atol = ATol::default();
        let (original, request) = mixed_instance();
        let mut promoted = original.clone();
        let _ = promote_one(&mut promoted, &request).unwrap();

        for reused_member in [0.0, 1.0] {
            for fresh_member in -2..=3 {
                let fresh_member = f64::from(fresh_member);
                let original_projected_feasible = [0.0, 1.0].into_iter().any(|selector| {
                    original
                        .evaluate(
                            &crate::v1::State::from_iter([
                                (0, reused_member),
                                (1, fresh_member),
                                (10, selector),
                            ]),
                            atol,
                        )
                        .unwrap()
                        .feasible()
                });
                let promoted_solution = promoted
                    .evaluate(
                        &crate::v1::State::from_iter([(0, reused_member), (1, fresh_member)]),
                        atol,
                    )
                    .unwrap();

                assert_eq!(
                    promoted_solution.feasible_relaxed(),
                    original_projected_feasible,
                    "projected feasibility differs at reused={reused_member}, fresh={fresh_member}"
                );
                assert_eq!(
                    promoted_solution.feasible(),
                    promoted_solution.feasible_relaxed(),
                    "canonical selector does not satisfy the claimed inactive rows at reused={reused_member}, fresh={fresh_member}"
                );
            }
        }
    }

    #[test]
    fn reconstructed_selector_uses_shared_atol_semantics() {
        let member = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(-2.0, 3.0).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let (mut instance, request) =
            fresh_instance(member, Some(upper_row_id()), Some(lower_row_id()));
        let atol = ATol::new(1.0e-6).unwrap();
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(1.0, 3.0 + atol.into_inner()))
            .unwrap();
        instance
            .constraint_collection
            .replace_active_row(lower_row_id(), lower_link(1.0, 2.0 + atol.into_inner()))
            .unwrap();
        let promotion = promote_one(&mut instance, &request).unwrap();

        let near_zero = instance
            .evaluate(&crate::v1::State::from_iter([(1, 5.0e-7)]), atol)
            .unwrap();
        assert_eq!(near_zero.state().entries[&selector_id().into_inner()], 0.0);
        let evaluated = near_zero
            .evaluated_sos1_constraints()
            .get(&promotion)
            .unwrap();
        assert!(evaluated.is_feasible(atol));
        assert_eq!(evaluated.stage.selected_variable, None);

        let on_boundary = instance
            .evaluate(&crate::v1::State::from_iter([(1, 1.0e-6)]), atol)
            .unwrap();
        assert_eq!(
            on_boundary.state().entries[&selector_id().into_inner()],
            0.0
        );
        let evaluated = on_boundary
            .evaluated_sos1_constraints()
            .get(&promotion)
            .unwrap();
        assert!(evaluated.is_feasible(atol));
        assert_eq!(evaluated.stage.selected_variable, None);
        assert!(on_boundary
            .evaluated_constraints()
            .get(&upper_row_id())
            .unwrap()
            .is_feasible(atol));
        assert!(on_boundary.feasible());
        assert!(on_boundary.feasible_relaxed());

        let sample_id = crate::SampleID::from(0);
        let sample_set = instance
            .evaluate_samples(
                &crate::Sampled::from(crate::v1::State::from_iter([(1, 1.0e-6)])),
                atol,
            )
            .unwrap();
        assert_eq!(
            sample_set.decision_variables()[&selector_id()]
                .samples()
                .get(sample_id),
            Some(&0.0)
        );
        let sampled = &sample_set.sos1_constraints()[&promotion];
        assert!(sampled.is_feasible_for(sample_id, atol).unwrap());
        assert_eq!(sampled.stage.selected_variable[&sample_id], None);
        assert_eq!(sample_set.is_sample_feasible(sample_id), Some(true));
        assert_eq!(sample_set.is_sample_feasible_relaxed(sample_id), Some(true));

        let negative_boundary = instance
            .evaluate(&crate::v1::State::from_iter([(1, -1.0e-6)]), atol)
            .unwrap();
        assert_eq!(
            negative_boundary.state().entries[&selector_id().into_inner()],
            0.0
        );
        assert_eq!(
            negative_boundary
                .evaluated_sos1_constraints()
                .get(&promotion)
                .unwrap()
                .stage
                .selected_variable,
            None
        );
        assert!(negative_boundary
            .evaluated_constraints()
            .get(&lower_row_id())
            .unwrap()
            .is_feasible(atol));
        assert!(negative_boundary.feasible());
        assert!(negative_boundary.feasible_relaxed());
    }

    #[test]
    fn accepts_tight_unit_scale_links_at_continuous_bound_endpoints() {
        let atol = ATol::new(1.0e-6).unwrap();
        let bound = Bound::new(-2.0, 2.0).unwrap();
        let member = DecisionVariable::new(Kind::Continuous, bound, ATol::default()).unwrap();
        let (original, request) =
            fresh_instance(member.clone(), Some(upper_row_id()), Some(lower_row_id()));
        let mut promoted = original.clone();

        let promotion = promote_one(&mut promoted, &request).unwrap();
        let (lower, upper) = bound.finite_feasible_extrema(atol);
        for member_value in [lower, upper] {
            let original_solution = original
                .evaluate(
                    &crate::v1::State::from_iter([
                        (member_integer_id().into_inner(), member_value),
                        (selector_id().into_inner(), 1.0),
                    ]),
                    atol,
                )
                .unwrap();
            let promoted_solution = promoted
                .evaluate(
                    &crate::v1::State::from_iter([(
                        member_integer_id().into_inner(),
                        member_value,
                    )]),
                    atol,
                )
                .unwrap();

            assert!(original_solution.feasible());
            assert!(promoted_solution.feasible());
            assert!(promoted_solution.feasible_relaxed());
            assert_eq!(
                promoted_solution.state().entries[&selector_id().into_inner()],
                1.0
            );
            assert!(promoted_solution
                .evaluated_sos1_constraints()
                .contains_key(&promotion));
        }

        let (mut too_small, request) =
            fresh_instance(member, Some(upper_row_id()), Some(lower_row_id()));
        too_small
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(1.0, 2.0 - atol.into_inner()))
            .unwrap();
        too_small
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap();
        assert_eq!(
            too_small.decision_variables()[&member_integer_id()].bound(),
            Bound::new(-2.0, 2.0 - atol.into_inner()).unwrap()
        );
    }

    #[test]
    fn accepts_finite_member_bounds_that_exclude_zero() {
        let (mut positive, request) = fresh_instance(integer(1.0, 3.0), Some(upper_row_id()), None);
        let _promotion = promote_one(&mut positive, &request).unwrap();
        assert_eq!(positive.active_sos1_constraints().len(), 1);

        let (mut negative, request) =
            fresh_instance(integer(-3.0, -1.0), None, Some(lower_row_id()));
        let _promotion = promote_one(&mut negative, &request).unwrap();
        assert_eq!(negative.active_sos1_constraints().len(), 1);
    }

    #[test]
    fn all_reused_members_need_no_dependency() {
        let variables = BTreeMap::from([
            (VariableID::from(3), DecisionVariable::binary()),
            (VariableID::from(4), DecisionVariable::binary()),
        ]);
        let cardinality = ConstraintID::from(8);
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            variables,
            BTreeMap::from([(
                cardinality,
                canonical_sos1_big_m_cardinality([VariableID::from(3), VariableID::from(4)])
                    .unwrap(),
            )]),
        )
        .unwrap();
        let request = BTreeMap::from([(
            cardinality,
            BTreeMap::from([
                (VariableID::from(3), Sos1BigMSelectorClaim::Reused),
                (VariableID::from(4), Sos1BigMSelectorClaim::Reused),
            ]),
        )]);
        let promotion = promote_one(&mut instance, &request).unwrap();
        assert_eq!(
            instance.active_sos1_constraints()[&promotion].variables,
            VariableIDSet::from([VariableID::from(3), VariableID::from(4)])
        );
        assert!(instance.decision_variable_dependency().is_empty());
        assert_eq!(instance.decision_variables().len(), 2);
        assert!(instance.active_constraints().is_empty());
        assert!(instance.inactive_constraints().contains_key(&cardinality));
    }

    #[test]
    fn accepts_loose_links_and_preserves_original_rows() {
        let (mut instance, request) = mixed_instance();
        let upper = upper_link(1.0, 10.0);
        let lower = lower_link(1.0, 8.0);
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), upper.clone())
            .unwrap();
        instance
            .constraint_collection
            .replace_active_row(lower_row_id(), lower.clone())
            .unwrap();

        let _promotion = promote_one(&mut instance, &request).unwrap();

        assert_eq!(instance.inactive_constraints().len(), 3);
        assert_eq!(instance.inactive_constraints()[&upper_row_id()].0, upper);
        assert_eq!(instance.inactive_constraints()[&lower_row_id()].0, lower);
    }

    #[test]
    fn positive_scaling_preserves_mathematical_member_assignments() {
        for kind in [Kind::Integer, Kind::Continuous] {
            for scale in [0.125, 0.5, 1.0, 2.0, 4.0] {
                let member =
                    DecisionVariable::new(kind, Bound::new(-2.0, 3.0).unwrap(), ATol::default())
                        .unwrap();
                let (mut instance, request) =
                    fresh_instance(member, Some(upper_row_id()), Some(lower_row_id()));
                instance
                    .constraint_collection
                    .replace_active_row(upper_row_id(), upper_link(scale, 3.0))
                    .unwrap();
                instance
                    .constraint_collection
                    .replace_active_row(lower_row_id(), lower_link(scale, 2.0))
                    .unwrap();
                let original = instance.clone();
                promote_one(&mut instance, &request).unwrap();
                for value in [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0] {
                    let before = original
                        .evaluate(
                            &crate::v1::State::from_iter([
                                (1, value),
                                (10, if value == 0.0 { 0.0 } else { 1.0 }),
                            ]),
                            ATol::default(),
                        )
                        .unwrap();
                    let after = instance
                        .evaluate(&crate::v1::State::from_iter([(1, value)]), ATol::default())
                        .unwrap();
                    assert!(before.feasible());
                    assert!(after.feasible());
                    assert_eq!(before.objective(), after.objective());
                }
            }
        }
    }

    #[test]
    fn sub_tolerance_updates_are_applied_exactly_for_continuous_and_integer_members() {
        for kind in [Kind::Integer, Kind::Continuous] {
            for upper in [true, false] {
                let member =
                    DecisionVariable::new(kind, Bound::new(-2.0, 3.0).unwrap(), ATol::default())
                        .unwrap();
                let (mut instance, request) =
                    fresh_instance(member, Some(upper_row_id()), Some(lower_row_id()));
                let (id, link) = if upper {
                    (upper_row_id(), upper_link(1.0, 3.0_f64.next_down()))
                } else {
                    (lower_row_id(), lower_link(1.0, 2.0_f64.next_down()))
                };
                instance
                    .constraint_collection
                    .replace_active_row(id, link)
                    .unwrap();
                let expected = match (kind, upper) {
                    (Kind::Continuous, true) => Bound::new(-2.0, 3.0_f64.next_down()),
                    (Kind::Continuous, false) => Bound::new(-2.0_f64.next_down(), 3.0),
                    (Kind::Integer, true) => Bound::new(-2.0, 2.0),
                    (Kind::Integer, false) => Bound::new(-1.0, 3.0),
                    _ => unreachable!(),
                }
                .unwrap();
                for export_hints in [false, true] {
                    let mut instance = instance.clone();
                    if export_hints {
                        instance
                            .plan_promote_sos1_big_m(&request)
                            .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
                            .unwrap();
                        assert_eq!(instance.active_constraints().len(), 3);
                    } else {
                        instance
                            .promote_sos1_big_m_if_fully_valid(&request)
                            .unwrap();
                    }
                    assert_eq!(
                        instance.decision_variables()[&member_integer_id()].bound(),
                        expected
                    );
                }
            }
        }
    }

    #[test]
    fn rejects_undersized_link_hidden_by_division_rounding() {
        let member = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(0.0, 0.1).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let (mut instance, request) = fresh_instance(member, Some(upper_row_id()), None);
        // In f64, 1 / 10 == 0.1, but the stored binary 0.1 is strictly
        // greater than the rational 1/10. Thus 10*x - z <= 0 excludes the
        // upper endpoint mathematically, despite rounded normalization.
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), two_term_link(10.0, -1.0))
            .unwrap();
        assert_atomic_rejection(instance, &request, "does not cover the member domain");
    }

    #[test]
    fn promotion_does_not_guarantee_finite_tolerance_feasibility() {
        let member = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(-2.0, 3.0).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let (mut instance, request) =
            fresh_instance(member, Some(upper_row_id()), Some(lower_row_id()));
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(4.0, 3.0))
            .unwrap();
        let original = instance.clone();
        promote_one(&mut instance, &request).unwrap();
        let atol = ATol::new(0.125).unwrap();
        let before = original
            .evaluate(&crate::v1::State::from_iter([(1, 0.0625), (10, 0.0)]), atol)
            .unwrap();
        let after = instance
            .evaluate(&crate::v1::State::from_iter([(1, 0.0625)]), atol)
            .unwrap();
        assert!(!before.feasible_relaxed());
        assert!(after.feasible_relaxed());
        // Retained inactive rows still expose their own violations.
        assert!(!after.feasible());
    }

    #[test]
    fn accepts_valid_redundant_links_on_domain_implied_sides() {
        let (mut positive, request) = fresh_instance(
            integer(1.0, 3.0),
            Some(upper_row_id()),
            Some(lower_row_id()),
        );
        positive
            .constraint_collection
            .replace_active_row(lower_row_id(), lower_link(2.0, 1.0))
            .unwrap();
        let _ = promote_one(&mut positive, &request).unwrap();

        let (mut negative, request) = fresh_instance(
            integer(-3.0, -1.0),
            Some(upper_row_id()),
            Some(lower_row_id()),
        );
        negative
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(2.0, 1.0))
            .unwrap();
        let _ = promote_one(&mut negative, &request).unwrap();
    }

    #[test]
    fn rejects_invalid_redundant_link_without_mutation() {
        let (mut instance, request) = fresh_instance(
            integer(1.0, 3.0),
            Some(upper_row_id()),
            Some(lower_row_id()),
        );
        instance
            .constraint_collection
            .replace_active_row(lower_row_id(), upper_link(1.0, 1.0))
            .unwrap();

        assert_atomic_rejection(instance, &request, "member-coefficient sign");
    }

    #[test]
    fn rejects_missing_required_link_without_mutation() {
        let (instance, request) = fresh_instance(integer(-2.0, 3.0), None, Some(lower_row_id()));
        assert_atomic_rejection(instance, &request, "missing its required upper link");

        let (instance, request) = fresh_instance(integer(-2.0, 3.0), Some(upper_row_id()), None);
        assert_atomic_rejection(instance, &request, "missing its required lower link");

        let small_positive = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(0.0, 0.0625).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let (instance, request) = fresh_instance(small_positive, None, None);
        assert_atomic_rejection(instance, &request, "missing its required upper link");
    }

    #[test]
    fn rejects_nonlinear_payload_with_canonical_looking_linear_terms() {
        let (mut instance, request) = mixed_instance();
        let linear_terms = (quadratic!(1) + (coeff!(-3.0) * quadratic!(10)).unwrap()).unwrap();
        let nonlinear = Function::from((linear_terms + quadratic!(1, 10)).unwrap());
        instance
            .constraint_collection
            .replace_active_row(
                upper_row_id(),
                Constraint::less_than_or_equal_to_zero(nonlinear),
            )
            .unwrap();

        assert_atomic_rejection(instance, &request, "is not linear");
    }

    #[test]
    fn rejects_nonsemantic_link_shapes_without_mutation() {
        let (mut wrong_member_sign, request) = mixed_instance();
        wrong_member_sign
            .constraint_collection
            .replace_active_row(upper_row_id(), lower_link(1.0, 3.0))
            .unwrap();
        assert_atomic_rejection(wrong_member_sign, &request, "member-coefficient sign");

        let (mut wrong_selector_sign, request) = mixed_instance();
        wrong_selector_sign
            .constraint_collection
            .replace_active_row(upper_row_id(), two_term_link(1.0, 3.0))
            .unwrap();
        assert_atomic_rejection(
            wrong_selector_sign,
            &request,
            "negative selector coefficient",
        );

        let (mut shifted, request) = mixed_instance();
        let shifted_function = (upper_link(1.0, 3.0)
            .function()
            .as_linear()
            .unwrap()
            .into_owned()
            + crate::Linear::from(coeff!(0.25)))
        .unwrap();
        shifted
            .constraint_collection
            .replace_active_row(
                upper_row_id(),
                Constraint::less_than_or_equal_to_zero(Function::from(shifted_function)),
            )
            .unwrap();
        assert_atomic_rejection(shifted, &request, "with no constant");

        let (mut extra_variable, request) = mixed_instance();
        let extra_function = (upper_link(1.0, 3.0)
            .function()
            .as_linear()
            .unwrap()
            .into_owned()
            + crate::Linear::single_term(LinearMonomial::Variable(unrelated_id()), coeff!(0.25)))
        .unwrap();
        extra_variable
            .constraint_collection
            .replace_active_row(
                upper_row_id(),
                Constraint::less_than_or_equal_to_zero(Function::from(extra_function)),
            )
            .unwrap();
        assert_atomic_rejection(extra_variable, &request, "with no constant");

        let (mut equality, request) = mixed_instance();
        equality
            .constraint_collection
            .replace_active_row(
                upper_row_id(),
                Constraint::equal_to_zero(upper_link(1.0, 3.0).function().clone()),
            )
            .unwrap();
        assert_atomic_rejection(equality, &request, "less-than-or-equal-to-zero");
    }

    #[test]
    fn rejects_nonfinite_validation_inputs_without_mutation() {
        let (mut overflowed_ratio, request) = mixed_instance();
        overflowed_ratio
            .constraint_collection
            .replace_active_row(upper_row_id(), two_term_link(f64::MIN_POSITIVE, -f64::MAX))
            .unwrap();
        assert_atomic_rejection(
            overflowed_ratio,
            &request,
            "finite positive Big-M after normalization",
        );

        let extreme_negative = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(-1.0e308, -1.0).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let (mut raw_residual_overflow, request) =
            fresh_instance(extreme_negative, Some(upper_row_id()), Some(lower_row_id()));
        raw_residual_overflow
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(2.0, 10.0))
            .unwrap();
        assert_atomic_rejection(
            raw_residual_overflow,
            &request,
            "non-finite residual on the member domain",
        );
    }

    #[test]
    fn rejects_exhausted_sos1_constraint_ids_without_mutation() {
        let (mut instance, request) = wide_mixed_instance();
        instance
            .sos1_constraint_collection
            .insert_active_with_context(
                Sos1ConstraintID::from(u64::MAX),
                Sos1Constraint::new(BTreeSet::from([unrelated_id()])).unwrap(),
                ConstraintContext::default(),
            )
            .unwrap();

        assert_atomic_rejection(instance, &request, "Cannot allocate");
    }

    #[test]
    fn link_ids_must_name_active_regular_constraints() {
        let (instance, mut request) = mixed_instance();
        request.get_mut(&cardinality_row_id()).unwrap().insert(
            member_integer_id(),
            Sos1BigMSelectorClaim::Fresh {
                selector: selector_id(),
                upper_link: Some(ConstraintID::from(999)),
                lower_link: Some(lower_row_id()),
            },
        );
        assert_atomic_rejection(instance, &request, "is not active");

        let (mut inactive, request) = mixed_instance();
        inactive
            .deactivate_constraint(upper_row_id(), "test".to_string(), [], false)
            .unwrap();
        assert_atomic_rejection(inactive, &request, "is not active");
    }

    #[test]
    fn cardinality_row_remains_exact() {
        let (mut instance, request) = mixed_instance();
        let changed_one = f64::from_bits(1.0f64.to_bits() + 1);
        let cardinality = ((crate::Linear::single_term(
            LinearMonomial::Variable(member_binary_id()),
            coeff!(1.0),
        ) + crate::Linear::single_term(
            LinearMonomial::Variable(selector_id()),
            crate::Coefficient::try_from(changed_one).unwrap(),
        ))
        .unwrap()
            + crate::Linear::from(coeff!(-1.0)))
        .unwrap();
        instance
            .constraint_collection
            .replace_active_row(
                cardinality_row_id(),
                Constraint::less_than_or_equal_to_zero(Function::from(cardinality)),
            )
            .unwrap();

        assert_atomic_rejection(
            instance,
            &request,
            "does not match the canonical row exactly",
        );
    }

    #[test]
    fn rejects_unmodeled_members_without_mutation() {
        let (instance, request) = fresh_instance(DecisionVariable::continuous(), None, None);
        assert_atomic_rejection(instance, &request, "does not have finite bounds");

        let fixed_binary =
            DecisionVariable::new(Kind::Binary, Bound::new(1.0, 1.0).unwrap(), ATol::default())
                .unwrap();
        let (instance, request) = fresh_instance(fixed_binary, Some(upper_row_id()), None);
        assert_atomic_rejection(instance, &request, "Binary SOS1 member");

        let semi = DecisionVariable::new(
            Kind::SemiContinuous,
            Bound::new(-2.0, 3.0).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let (instance, request) = fresh_instance(semi, Some(upper_row_id()), Some(lower_row_id()));
        assert_atomic_rejection(instance, &request, "semi-variable");

        let (mut instance, request) = mixed_instance();
        instance
            .decision_variables
            .set_fixed_value(member_integer_id(), 0.0, ATol::default())
            .unwrap();
        assert_atomic_rejection(instance, &request, "is fixed");

        let (mut instance, request) = mixed_instance();
        instance.decision_variable_dependency =
            AcyclicAssignments::new([(member_integer_id(), Function::Zero)]).unwrap();
        assert_atomic_rejection(instance, &request, "dependency target");
    }

    #[test]
    fn rejects_structurally_invalid_requests_without_mutation() {
        let mut empty = Instance::default();
        let empty_request = BTreeMap::from([(ConstraintID::from(0), BTreeMap::new())]);
        let before = empty.clone();
        assert!(promote_one(&mut empty, &empty_request)
            .unwrap_err()
            .to_string()
            .contains("at least one member"));
        assert_eq!(empty, before);

        let (instance, mut collision_request) = mixed_instance();
        collision_request
            .get_mut(&cardinality_row_id())
            .unwrap()
            .insert(
                member_integer_id(),
                Sos1BigMSelectorClaim::Fresh {
                    selector: member_binary_id(),
                    upper_link: Some(upper_row_id()),
                    lower_link: Some(lower_row_id()),
                },
            );
        assert_atomic_rejection(instance, &collision_request, "collides");

        let duplicate_member = VariableID::from(2);
        let (mut instance, mut duplicate_selector_request) = mixed_instance();
        instance
            .decision_variables
            .insert(
                duplicate_member,
                integer(-1.0, 1.0),
                Default::default(),
                None,
                ATol::default(),
            )
            .unwrap();
        duplicate_selector_request
            .get_mut(&cardinality_row_id())
            .unwrap()
            .insert(
                duplicate_member,
                Sos1BigMSelectorClaim::Fresh {
                    selector: selector_id(),
                    upper_link: None,
                    lower_link: None,
                },
            );
        assert_atomic_rejection(
            instance,
            &duplicate_selector_request,
            "assigned to more than one member",
        );

        let (instance, mut duplicate_row_request) = mixed_instance();
        let claims = duplicate_row_request.remove(&cardinality_row_id()).unwrap();
        duplicate_row_request.insert(upper_row_id(), claims);
        assert_atomic_rejection(instance, &duplicate_row_request, "also claimed");
    }

    #[test]
    fn preserves_selector_labels_and_relaxed_row_context_without_cloning_instance() {
        let (mut instance, request) = mixed_instance();
        instance
            .set_variable_label(
                selector_id(),
                ModelingLabel {
                    name: Some("user_selector".to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        instance
            .set_constraint_context(
                upper_row_id(),
                ConstraintContext {
                    label: ModelingLabel {
                        name: Some("user_link".to_string()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
            .unwrap();
        // A whole-Instance staging clone would duplicate these owned strings.
        // Their allocation identity guards the plan-first commit without
        // cloning the Instance.
        let selector_label_ptr = instance
            .variable_labels()
            .name(selector_id())
            .unwrap()
            .as_ptr();
        let link_label_ptr = instance
            .constraint_context()
            .name(upper_row_id())
            .unwrap()
            .as_ptr();
        let _ = promote_one(&mut instance, &request).unwrap();

        assert_eq!(
            instance.variable_labels().name(selector_id()),
            Some("user_selector")
        );
        assert_eq!(
            instance.constraint_context().name(upper_row_id()),
            Some("user_link")
        );
        assert_eq!(
            instance
                .variable_labels()
                .name(selector_id())
                .unwrap()
                .as_ptr(),
            selector_label_ptr
        );
        assert_eq!(
            instance
                .constraint_context()
                .name(upper_row_id())
                .unwrap()
                .as_ptr(),
            link_label_ptr
        );
        assert!(instance
            .inactive_constraints()
            .contains_key(&upper_row_id()));
    }

    #[test]
    fn fresh_selector_isolation_rejects_retained_active_solver_usage() {
        let (base, request) = mixed_instance();

        let mut instance = base.clone();
        instance.set_objective(Function::from(linear!(10))).unwrap();
        assert_atomic_rejection(instance, &request, "active solver input");

        let mut instance = base.clone();
        instance
            .add_constraint(
                Constraint::less_than_or_equal_to_zero(Function::from(linear!(10))),
                Default::default(),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "active solver input");

        let mut instance = base.clone();
        instance
            .add_indicator_constraint(
                IndicatorConstraint::new(
                    selector_id(),
                    Equality::LessThanOrEqualToZero,
                    Function::Zero,
                    crate::IndicatorTriggerValue::One,
                ),
                Default::default(),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "active solver input");

        let mut instance = base.clone();
        instance
            .add_one_hot_constraint(
                OneHotConstraint::new(BTreeSet::from([selector_id()])).unwrap(),
                Default::default(),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "active solver input");

        let mut instance = base.clone();
        instance
            .add_sos1_constraint(
                Sos1Constraint::new(BTreeSet::from([selector_id()])).unwrap(),
                Default::default(),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "active solver input");

        let mut instance = base.clone();
        instance.decision_variable_dependency =
            AcyclicAssignments::new([(selector_id(), Function::Zero)]).unwrap();
        assert_atomic_rejection(instance, &request, "dependency target");

        let mut instance = base;
        instance
            .decision_variables
            .set_fixed_value(selector_id(), 0.0, ATol::default())
            .unwrap();
        assert_atomic_rejection(instance, &request, "is fixed");
    }

    #[test]
    fn non_solver_references_are_preserved_and_use_the_canonical_selector() {
        let (mut instance, request) = mixed_instance();

        let regular_id = instance
            .add_constraint(
                Constraint::less_than_or_equal_to_zero(Function::from(linear!(10))),
                Default::default(),
            )
            .unwrap();
        instance
            .deactivate_constraint(regular_id, "test".to_string(), [], false)
            .unwrap();

        let indicator_id = instance
            .add_indicator_constraint(
                IndicatorConstraint::new(
                    selector_id(),
                    Equality::LessThanOrEqualToZero,
                    Function::Zero,
                    crate::IndicatorTriggerValue::One,
                ),
                Default::default(),
            )
            .unwrap();
        instance
            .indicator_constraint_collection
            .deactivate(indicator_id, test_inactive_metadata())
            .unwrap();

        let one_hot_id = instance
            .add_one_hot_constraint(
                OneHotConstraint::new(BTreeSet::from([selector_id()])).unwrap(),
                Default::default(),
            )
            .unwrap();
        instance
            .one_hot_constraint_collection
            .deactivate(one_hot_id, test_inactive_metadata())
            .unwrap();

        let inactive_sos1_id = instance
            .add_sos1_constraint(
                Sos1Constraint::new(BTreeSet::from([selector_id()])).unwrap(),
                Default::default(),
            )
            .unwrap();
        instance
            .sos1_constraint_collection
            .deactivate(inactive_sos1_id, test_inactive_metadata())
            .unwrap();

        instance
            .named_functions
            .insert(
                crate::NamedFunctionID::from(0),
                NamedFunction {
                    function: Function::from(linear!(10)),
                },
                Default::default(),
            )
            .unwrap();
        instance.decision_variable_dependency =
            AcyclicAssignments::new([(unrelated_id(), Function::from(linear!(10)).abs())]).unwrap();
        let dependency_instructions = match instance
            .decision_variable_dependency
            .get(&unrelated_id())
            .unwrap()
        {
            Function::Expression(expression) => {
                crate::function::operation::instructions(expression).as_ptr()
            }
            _ => unreachable!("abs creates an Expression"),
        };
        let output_objective = super::super::OutputObjective::new(
            Sense::Minimize,
            (Function::from(linear!(10)) + Function::from(linear!(20))).unwrap(),
            false,
        );
        instance.output_objective = Some(output_objective.clone());

        let _ = promote_one(&mut instance, &request).unwrap();

        assert!(instance.inactive_constraints().contains_key(&regular_id));
        assert!(instance
            .inactive_indicator_constraints()
            .contains_key(&indicator_id));
        assert!(instance
            .inactive_one_hot_constraints()
            .contains_key(&one_hot_id));
        assert!(instance
            .inactive_sos1_constraints()
            .contains_key(&inactive_sos1_id));
        assert!(instance
            .named_functions()
            .contains_key(&crate::NamedFunctionID::from(0)));
        assert_eq!(instance.output_objective(), Some(&output_objective));
        assert_eq!(instance.decision_variable_dependency().len(), 2);
        let retained_dependency_instructions = match instance
            .decision_variable_dependency
            .get(&unrelated_id())
            .unwrap()
        {
            Function::Expression(expression) => {
                crate::function::operation::instructions(expression).as_ptr()
            }
            _ => unreachable!("the existing Expression is preserved"),
        };
        assert_eq!(retained_dependency_instructions, dependency_instructions);
        assert_eq!(
            instance.decision_variable_role(selector_id()),
            Some(DecisionVariableRole::Dependent)
        );

        let solution = instance
            .evaluate(
                &crate::v1::State::from_iter([(0, 0.0), (1, -2.0)]),
                ATol::default(),
            )
            .unwrap();
        assert_eq!(solution.state().entries[&selector_id().into_inner()], 1.0);
        assert_eq!(solution.state().entries[&unrelated_id().into_inner()], 1.0);
        assert_eq!(*solution.objective(), 2.0);
    }

    #[test]
    fn dependent_selector_reconstruction_validates_input_state() {
        let (mut instance, request) = mixed_instance();
        let _ = promote_one(&mut instance, &request).unwrap();

        let inconsistent = instance
            .populate_state(
                crate::v1::State::from_iter([(0, 0.0), (1, 0.0), (10, 1.0)]),
                ATol::default(),
            )
            .unwrap_err();
        assert!(inconsistent.is::<crate::InconsistentDependentValue>());
        assert!(instance
            .populate_state(
                crate::v1::State::from_iter([(0, 0.0), (1, f64::NAN)]),
                ATol::default(),
            )
            .unwrap_err()
            .to_string()
            .contains("must be finite"));
    }

    fn mixed_v1_hint() -> crate::v1::Sos1 {
        crate::v1::Sos1 {
            binary_constraint_id: cardinality_row_id().into_inner(),
            // Legacy repeated fields do not encode request roles or ordering.
            big_m_constraint_ids: vec![lower_row_id().into_inner(), upper_row_id().into_inner()],
            decision_variables: vec![
                member_integer_id().into_inner(),
                member_binary_id().into_inner(),
            ],
        }
    }

    fn assert_v1_hint_atomic_rejection(
        mut instance: Instance,
        hint: &crate::v1::Sos1,
        expected: &str,
    ) {
        let before = instance.clone();
        let error = instance
            .sos1_big_m_promotion_request_from_v1_hint(hint)
            .and_then(|request| promote_one(&mut instance, &request))
            .unwrap_err();
        assert!(
            error.to_string().contains(expected),
            "expected {expected:?} in error, got: {error:#}"
        );
        assert_eq!(instance, before);
    }

    #[test]
    fn legacy_v1_hint_uses_the_same_checked_history_preserving_promotion() {
        let (mut direct, request) = mixed_instance();
        let mut from_hint = direct.clone();

        let expected = promote_one(&mut direct, &request).unwrap();
        let hint_request = from_hint
            .sos1_big_m_promotion_request_from_v1_hint(&mixed_v1_hint())
            .unwrap();
        let actual = promote_one(&mut from_hint, &hint_request).unwrap();

        assert_eq!(actual, expected);
        assert_eq!(from_hint, direct);
        assert_eq!(
            &from_hint
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            &BTreeSet::from([upper_row_id(), lower_row_id(), cardinality_row_id()])
        );
    }

    #[test]
    fn legacy_v1_hint_accepts_all_reactive_binary_members_without_big_m_rows() {
        let first = VariableID::from(0);
        let second = VariableID::from(2);
        let cardinality = ConstraintID::from(7);
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (first, DecisionVariable::binary()),
                (second, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([(
                cardinality,
                canonical_sos1_big_m_cardinality([first, second]).unwrap(),
            )]))
            .build()
            .unwrap();
        let hint = crate::v1::Sos1 {
            binary_constraint_id: cardinality.into_inner(),
            big_m_constraint_ids: vec![],
            decision_variables: vec![second.into_inner(), first.into_inner()],
        };

        let request = instance
            .sos1_big_m_promotion_request_from_v1_hint(&hint)
            .unwrap();
        let promotion = promote_one(&mut instance, &request).unwrap();

        assert_eq!(
            &instance.active_sos1_constraints()[&promotion].variables,
            &VariableIDSet::from([first, second])
        );
        assert!(instance.decision_variable_dependency().is_empty());
        assert_eq!(
            &instance
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            &BTreeSet::from([cardinality])
        );
    }

    #[test]
    fn legacy_v1_hint_infers_one_unlinked_fresh_selector_and_allows_id_zero() {
        let member = VariableID::from(1);
        let selector = VariableID::from(10);
        let cardinality = ConstraintID::from(0);
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (member, integer(0.0, 0.0)),
                (selector, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([(
                cardinality,
                canonical_sos1_big_m_cardinality([selector]).unwrap(),
            )]))
            .build()
            .unwrap();
        let hint = crate::v1::Sos1 {
            binary_constraint_id: 0,
            big_m_constraint_ids: vec![],
            decision_variables: vec![member.into_inner()],
        };

        let request = instance
            .sos1_big_m_promotion_request_from_v1_hint(&hint)
            .unwrap();
        let promotion = promote_one(&mut instance, &request).unwrap();

        assert!(instance.active_sos1_constraints().contains_key(&promotion));
        assert!(instance
            .decision_variable_dependency()
            .get(&selector)
            .is_some());
        assert_eq!(
            request[&cardinality][&member],
            Sos1BigMSelectorClaim::Fresh {
                selector,
                upper_link: None,
                lower_link: None
            }
        );
        assert_eq!(
            &instance
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            &BTreeSet::from([cardinality])
        );
    }

    #[test]
    fn legacy_v1_hint_rejects_missing_and_duplicate_ids_without_mutation() {
        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.decision_variables.clear();
        assert_v1_hint_atomic_rejection(instance, &hint, "at least one decision variable");

        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.decision_variables
            .push(member_integer_id().into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "more than once");

        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids.push(upper_row_id().into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "more than once");

        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids
            .push(cardinality_row_id().into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "both cardinality and Big-M link");
    }

    #[test]
    fn legacy_v1_hint_rejects_stale_ids_without_mutation() {
        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.decision_variables[0] = 999;
        assert_v1_hint_atomic_rejection(instance, &hint, "is not registered");

        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.binary_constraint_id = 999;
        assert_v1_hint_atomic_rejection(instance, &hint, "is not active");

        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids[0] = 999;
        assert_v1_hint_atomic_rejection(instance, &hint, "is not active");

        let (mut instance, _) = mixed_instance();
        instance
            .deactivate_constraint(upper_row_id(), "test".to_string(), [], false)
            .unwrap();
        assert_v1_hint_atomic_rejection(instance, &mixed_v1_hint(), "is not active");
    }

    #[test]
    fn legacy_v1_hint_rejects_ambiguous_selector_roles_without_mutation() {
        let (mut instance, _) = mixed_instance();
        let binary_member_selector = VariableID::from(11);
        instance
            .decision_variables
            .insert(
                binary_member_selector,
                DecisionVariable::binary(),
                Default::default(),
                None,
                ATol::default(),
            )
            .unwrap();
        let binary_member_link = Constraint::less_than_or_equal_to_zero(Function::from(
            (Linear::single_term(LinearMonomial::Variable(member_binary_id()), coeff!(1.0))
                + Linear::single_term(
                    LinearMonomial::Variable(binary_member_selector),
                    coeff!(-1.0),
                ))
            .unwrap(),
        ));
        let binary_member_link_id = instance
            .add_constraint(binary_member_link, Default::default())
            .unwrap();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids
            .push(binary_member_link_id.into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "binary member");

        let (mut instance, _) = mixed_instance();
        let second_selector = VariableID::from(11);
        instance
            .decision_variables
            .insert(
                second_selector,
                DecisionVariable::binary(),
                Default::default(),
                None,
                ATol::default(),
            )
            .unwrap();
        let second_link = Constraint::less_than_or_equal_to_zero(Function::from(
            (Linear::single_term(LinearMonomial::Variable(member_integer_id()), coeff!(1.0))
                + Linear::single_term(LinearMonomial::Variable(second_selector), coeff!(-3.0)))
            .unwrap(),
        ));
        let second_link_id = instance
            .add_constraint(second_link, Default::default())
            .unwrap();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids.push(second_link_id.into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "different selectors");

        let (mut instance, _) = mixed_instance();
        let duplicate_upper = instance
            .add_constraint(upper_link(1.0, 3.0), Default::default())
            .unwrap();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids.push(duplicate_upper.into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "more than one upper link");

        let (mut instance, _) = mixed_instance();
        let malformed_support = Constraint::less_than_or_equal_to_zero(Function::from(
            ((Linear::single_term(LinearMonomial::Variable(member_integer_id()), coeff!(1.0))
                + Linear::single_term(LinearMonomial::Variable(selector_id()), coeff!(-3.0)))
            .unwrap()
                + Linear::single_term(LinearMonomial::Variable(unrelated_id()), coeff!(1.0)))
            .unwrap(),
        ));
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), malformed_support)
            .unwrap();
        assert_v1_hint_atomic_rejection(
            instance,
            &mixed_v1_hint(),
            "exactly one hinted member and one non-member selector",
        );

        let first_member = VariableID::from(1);
        let second_member = VariableID::from(2);
        let first_selector = VariableID::from(10);
        let second_selector = VariableID::from(11);
        let cardinality = ConstraintID::from(100);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (first_member, integer(0.0, 0.0)),
                (second_member, integer(0.0, 0.0)),
                (first_selector, DecisionVariable::binary()),
                (second_selector, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([(
                cardinality,
                canonical_sos1_big_m_cardinality([first_selector, second_selector]).unwrap(),
            )]))
            .build()
            .unwrap();
        let hint = crate::v1::Sos1 {
            binary_constraint_id: cardinality.into_inner(),
            big_m_constraint_ids: vec![],
            decision_variables: vec![first_member.into_inner(), second_member.into_inner()],
        };
        assert_v1_hint_atomic_rejection(instance, &hint, "is ambiguous");
    }

    #[test]
    fn legacy_v1_hint_delegates_incomplete_and_invalid_semantics_to_checker() {
        let (mut instance, _) = mixed_instance();
        let extra_selector = VariableID::from(11);
        instance
            .decision_variables
            .insert(
                extra_selector,
                DecisionVariable::binary(),
                Default::default(),
                None,
                ATol::default(),
            )
            .unwrap();
        instance
            .constraint_collection
            .replace_active_row(
                cardinality_row_id(),
                canonical_sos1_big_m_cardinality([
                    member_binary_id(),
                    selector_id(),
                    extra_selector,
                ])
                .unwrap(),
            )
            .unwrap();
        assert_v1_hint_atomic_rejection(instance, &mixed_v1_hint(), "is incomplete");

        let (instance, _) = mixed_instance();
        let mut hint = mixed_v1_hint();
        hint.big_m_constraint_ids
            .retain(|&id| id != lower_row_id().into_inner());
        assert_v1_hint_atomic_rejection(instance, &hint, "missing its required lower link");

        let (mut instance, _) = mixed_instance();
        instance
            .constraint_collection
            .replace_active_row(
                cardinality_row_id(),
                Constraint::less_than_or_equal_to_zero(Function::Zero),
            )
            .unwrap();
        assert_v1_hint_atomic_rejection(
            instance,
            &mixed_v1_hint(),
            "does not match the canonical row exactly",
        );

        let (mut instance, _) = mixed_instance();
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(1.0, 1.0))
            .unwrap();
        let request = instance
            .sos1_big_m_promotion_request_from_v1_hint(&mixed_v1_hint())
            .unwrap();
        instance
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap();
        assert_eq!(
            instance.decision_variables()[&member_integer_id()].bound(),
            Bound::new(-2.0, 1.0).unwrap()
        );
    }

    fn wide_mixed_instance() -> (Instance, Sos1BigMPromotionRequest) {
        let (instance, request) = mixed_instance();
        let mut variables = instance.decision_variables().clone();
        variables.insert(member_integer_id(), integer(-100.0, 100.0));
        let instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            variables,
            instance.active_constraints().clone(),
        )
        .unwrap();
        (instance, request)
    }

    #[test]
    fn tightening_is_pending_until_successful_application() {
        let (mut instance, request) = wide_mixed_instance();
        let original = instance.clone();
        let plan = instance.plan_promote_sos1_big_m(&request);
        assert!(plan.is_fully_valid());
        assert_eq!(
            plan.tightened_bounds[&member_integer_id()],
            Bound::new(-2.0, 3.0).unwrap()
        );
        drop(plan);
        assert_eq!(instance, original);
        let mut invalid = request.clone();
        invalid.insert(999.into(), BTreeMap::new());
        assert!(instance
            .promote_sos1_big_m_if_fully_valid(&invalid)
            .is_err());
        assert_eq!(instance, original);
        assert!(instance
            .plan_promote_sos1_big_m(&invalid)
            .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
            .is_err());
        assert_eq!(instance, original);
        let report = instance.promote_sos1_big_m(&invalid);
        assert!(report[&cardinality_row_id()].is_ok());
        assert!(report[&999.into()].is_err());
        assert_eq!(
            instance.decision_variables()[&member_integer_id()].bound(),
            Bound::new(-2.0, 3.0).unwrap()
        );
    }

    #[test]
    fn rejected_candidate_does_not_commit_its_inferred_bounds() {
        let (mut instance, request) = wide_mixed_instance();
        instance
            .constraint_collection
            .replace_active_row(
                cardinality_row_id(),
                Constraint::less_than_or_equal_to_zero(Function::Zero),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "canonical row");
        let (mut instance, request) = wide_mixed_instance();
        instance
            .clip_bounds(
                &Bounds::from([(member_integer_id(), Bound::new(4.0, 100.0).unwrap())]),
                ATol::default(),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "infeasible");
    }

    #[test]
    fn scaled_links_preserve_mathematical_projection_and_narrowed_selectors() {
        for scale in [0.25, 1.0, 4.0] {
            for (lower, upper, expected, selector_lower) in [
                (-100.0, 100.0, Bound::new(-2.0, 3.0).unwrap(), 0.0),
                (1.0, 100.0, Bound::new(1.0, 3.0).unwrap(), 1.0),
            ] {
                let member = DecisionVariable::new(
                    Kind::Continuous,
                    Bound::new(lower, upper).unwrap(),
                    ATol::default(),
                )
                .unwrap();
                let (mut instance, request) =
                    fresh_instance(member, Some(upper_row_id()), Some(lower_row_id()));
                instance
                    .constraint_collection
                    .replace_active_row(upper_row_id(), upper_link(scale, 3.0))
                    .unwrap();
                instance
                    .constraint_collection
                    .replace_active_row(lower_row_id(), lower_link(scale, 2.0))
                    .unwrap();
                let source = instance.clone();
                instance
                    .promote_sos1_big_m_if_fully_valid(&request)
                    .unwrap();
                assert_eq!(
                    instance.decision_variables()[&member_integer_id()].bound(),
                    expected
                );
                assert_eq!(
                    instance.decision_variables()[&selector_id()].bound(),
                    Bound::new(selector_lower, 1.0).unwrap()
                );
                for value in [-2.0, 0.0, 1.0, 3.0, 4.0] {
                    let original_feasible = [0.0, 1.0].into_iter().any(|selector| {
                        source
                            .evaluate(
                                &crate::v1::State::from_iter([(1, value), (10, selector)]),
                                ATol::default(),
                            )
                            .unwrap()
                            .feasible()
                    });
                    let promoted = instance
                        .evaluate(&crate::v1::State::from_iter([(1, value)]), ATol::default())
                        .unwrap();
                    assert_eq!(promoted.feasible(), original_feasible);
                }
            }
        }
    }

    #[test]
    fn singleton_binary_domains_require_a_valid_canonical_lift() {
        let (mut instance, request) = mixed_instance();
        instance
            .clip_bounds(
                &Bounds::from([(member_binary_id(), Bound::new(1.0, 1.0).unwrap())]),
                ATol::default(),
            )
            .unwrap();
        instance
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap();

        let (mut instance, request) = mixed_instance();
        instance
            .clip_bounds(
                &Bounds::from([(selector_id(), Bound::new(1.0, 1.0).unwrap())]),
                ATol::default(),
            )
            .unwrap();
        assert_atomic_rejection(instance, &request, "canonical nonzero indicator");

        let (mut instance, request) = mixed_instance();
        instance
            .clip_bounds(
                &Bounds::from([(selector_id(), Bound::new(0.0, 0.0).unwrap())]),
                ATol::default(),
            )
            .unwrap();
        instance
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap();
        assert_eq!(
            instance.decision_variables()[&member_integer_id()].bound(),
            Bound::new(0.0, 0.0).unwrap()
        );
    }

    #[test]
    fn shared_members_combine_only_valid_link_bounds() {
        let (source, request) = shared_member_batch_instance();
        let mut variables = source.decision_variables().clone();
        variables.insert(member_integer_id(), integer(-100.0, 100.0));
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            variables,
            source.active_constraints().clone(),
        )
        .unwrap();
        instance
            .constraint_collection
            .replace_active_row(upper_row_id(), upper_link(1.0, 2.0))
            .unwrap();
        instance
            .constraint_collection
            .replace_active_row(
                201.into(),
                two_term_link_for(member_integer_id(), 11.into(), -1.0, -1.0),
            )
            .unwrap();
        // This stronger unrelated row is deliberately outside both requests.
        instance
            .add_constraint(
                Constraint::less_than_or_equal_to_zero((linear!(1) - coeff!(1.0)).unwrap().into()),
                Default::default(),
            )
            .unwrap();
        let plan = instance.plan_promote_sos1_big_m(&request);
        assert!(
            plan.is_fully_valid(),
            "{:?}",
            plan.rejections().collect::<Vec<_>>()
        );
        assert_eq!(
            plan.tightened_bounds[&member_integer_id()],
            Bound::new(-1.0, 2.0).unwrap()
        );
        let report = plan.apply();
        assert!(report.values().all(Result::is_ok));
        assert_eq!(
            instance.decision_variables()[&member_integer_id()].bound(),
            Bound::new(-1.0, 2.0).unwrap()
        );
    }

    #[test]
    fn shared_nonzero_member_domains_preserve_the_point_nearest_zero() {
        for kind in [Kind::Continuous, Kind::Integer] {
            for (original, expected) in [
                (
                    Bound::new(1.0, 100.0).unwrap(),
                    Bound::new(1.0, 2.0).unwrap(),
                ),
                (
                    Bound::new(-100.0, -1.0).unwrap(),
                    Bound::new(-1.0, -1.0).unwrap(),
                ),
            ] {
                let (source, request) = shared_member_batch_instance();
                let mut variables = source.decision_variables().clone();
                variables.insert(
                    member_integer_id(),
                    DecisionVariable::new(kind, original, ATol::default()).unwrap(),
                );
                let mut instance = Instance::new(
                    Sense::Minimize,
                    Function::Zero,
                    variables,
                    source.active_constraints().clone(),
                )
                .unwrap();
                instance
                    .constraint_collection
                    .replace_active_row(upper_row_id(), upper_link(1.0, 2.0))
                    .unwrap();
                instance
                    .constraint_collection
                    .replace_active_row(
                        201.into(),
                        two_term_link_for(member_integer_id(), 11.into(), -1.0, -1.0),
                    )
                    .unwrap();
                let before = instance.clone();
                let plan = instance.plan_promote_sos1_big_m(&request);
                assert!(
                    plan.is_fully_valid(),
                    "{:?}",
                    plan.rejections().collect::<Vec<_>>()
                );
                assert_eq!(plan.tightened_bounds[&member_integer_id()], expected);
                drop(plan);
                assert_eq!(instance, before);
                let report = instance
                    .promote_sos1_big_m_if_fully_valid(&request)
                    .unwrap();
                assert!(report.values().all(Result::is_ok));
                assert_eq!(
                    instance.decision_variables()[&member_integer_id()].bound(),
                    expected
                );
            }
        }
    }

    #[test]
    fn finite_domain_member_promoted_across_all_four_entry_points() {
        let make_instance = |values: Vec<f64>, upper_m: f64, lower_m: Option<f64>| {
            let x1 = VariableID::from(1);
            let x2 = VariableID::from(2);
            let y1 = VariableID::from(11);
            let y2 = VariableID::from(12);
            let mut rows = BTreeMap::from([
                (
                    ConstraintID::from(100),
                    canonical_sos1_big_m_cardinality([y1, y2]).unwrap(),
                ),
                (
                    ConstraintID::from(101),
                    two_term_link_for(x1, y1, 1.0, -upper_m),
                ),
                (
                    ConstraintID::from(102),
                    two_term_link_for(x2, y2, 1.0, -3.0),
                ),
            ]);
            let lower_link = lower_m.map(|m| {
                let id = ConstraintID::from(103);
                rows.insert(id, two_term_link_for(x1, y1, -1.0, -m));
                id
            });
            let instance = Instance::new(
                Sense::Minimize,
                Function::Zero,
                BTreeMap::from([
                    (x1, DecisionVariable::new_finite_domain(values).unwrap()),
                    (x2, integer(0.0, 3.0)),
                    (y1, DecisionVariable::binary()),
                    (y2, DecisionVariable::binary()),
                ]),
                rows,
            )
            .unwrap();
            let request = BTreeMap::from([(
                ConstraintID::from(100),
                BTreeMap::from([
                    (
                        x1,
                        Sos1BigMSelectorClaim::Fresh {
                            selector: y1,
                            upper_link: Some(ConstraintID::from(101)),
                            lower_link,
                        },
                    ),
                    (
                        x2,
                        Sos1BigMSelectorClaim::Fresh {
                            selector: y2,
                            upper_link: Some(ConstraintID::from(102)),
                            lower_link: None,
                        },
                    ),
                ]),
            )]);
            (instance, request)
        };

        // 1. Links do not clip: values stay unchanged across all four entry points.
        {
            let (base, request) = make_instance(vec![0.0, 2.0, 5.0], 5.0, None);
            let expected_values = &[0.0, 2.0, 5.0];

            let mut inst = base.clone();
            let report = inst.promote_sos1_big_m(&request);
            assert!(report[&ConstraintID::from(100)].is_ok());
            assert_eq!(
                inst.decision_variables()[&VariableID::from(1)]
                    .finite_domain()
                    .unwrap()
                    .values(),
                expected_values
            );

            let mut inst = base.clone();
            let report = inst.promote_sos1_big_m_if_fully_valid(&request).unwrap();
            assert!(report[&ConstraintID::from(100)].is_ok());
            assert_eq!(
                inst.decision_variables()[&VariableID::from(1)]
                    .finite_domain()
                    .unwrap()
                    .values(),
                expected_values
            );

            let mut inst = base.clone();
            let hints = inst
                .plan_promote_sos1_big_m(&request)
                .apply_bound_tightening_and_convert_to_v1_hints();
            assert!(hints[&ConstraintID::from(100)].is_ok());
            assert_eq!(
                inst.decision_variables()[&VariableID::from(1)]
                    .finite_domain()
                    .unwrap()
                    .values(),
                expected_values
            );

            let mut inst = base.clone();
            let hints = inst
                .plan_promote_sos1_big_m(&request)
                .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
                .unwrap();
            assert_eq!(hints.sos1_constraints.len(), 1);
            assert_eq!(
                inst.decision_variables()[&VariableID::from(1)]
                    .finite_domain()
                    .unwrap()
                    .values(),
                expected_values
            );

            let (inst, report) = base
                .clone()
                .reify_and_promote_sos1_big_m(&request, ATol::default())
                .unwrap();
            assert!(matches!(
                report[&ConstraintID::from(100)],
                crate::ReifiedPromotion::Promoted(_)
            ));
            assert_eq!(
                inst.decision_variables()[&VariableID::from(1)]
                    .finite_domain()
                    .unwrap()
                    .values(),
                expected_values
            );
        }

        // 2. Links clip the finite domain by filtering out {-5, 5} -> {-2, 0, 2} (hull [-2, 2]).
        {
            let (base, request) = make_instance(vec![-5.0, -2.0, 0.0, 2.0, 5.0], 3.0, Some(3.0));
            let expected_values = &[-2.0, 0.0, 2.0];
            let expected_bound = Bound::new(-2.0, 2.0).unwrap();

            let mut inst = base.clone();
            let report = inst.promote_sos1_big_m(&request);
            assert!(report[&ConstraintID::from(100)].is_ok());
            let dv = &inst.decision_variables()[&VariableID::from(1)];
            assert_eq!(dv.finite_domain().unwrap().values(), expected_values);
            assert_eq!(dv.bound(), expected_bound);

            let mut inst = base.clone();
            let report = inst.promote_sos1_big_m_if_fully_valid(&request).unwrap();
            assert!(report[&ConstraintID::from(100)].is_ok());
            let dv = &inst.decision_variables()[&VariableID::from(1)];
            assert_eq!(dv.finite_domain().unwrap().values(), expected_values);
            assert_eq!(dv.bound(), expected_bound);

            let mut inst = base.clone();
            let hints = inst
                .plan_promote_sos1_big_m(&request)
                .apply_bound_tightening_and_convert_to_v1_hints();
            assert!(hints[&ConstraintID::from(100)].is_ok());
            let dv = &inst.decision_variables()[&VariableID::from(1)];
            assert_eq!(dv.finite_domain().unwrap().values(), expected_values);
            assert_eq!(dv.bound(), expected_bound);

            let mut inst = base.clone();
            let hints = inst
                .plan_promote_sos1_big_m(&request)
                .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
                .unwrap();
            assert_eq!(hints.sos1_constraints.len(), 1);
            let dv = &inst.decision_variables()[&VariableID::from(1)];
            assert_eq!(dv.finite_domain().unwrap().values(), expected_values);
            assert_eq!(dv.bound(), expected_bound);

            let (inst, report) = base
                .clone()
                .reify_and_promote_sos1_big_m(&request, ATol::default())
                .unwrap();
            assert!(matches!(
                report[&ConstraintID::from(100)],
                crate::ReifiedPromotion::Promoted(_)
            ));
            let dv = &inst.decision_variables()[&VariableID::from(1)];
            assert_eq!(dv.finite_domain().unwrap().values(), expected_values);
            assert_eq!(dv.bound(), expected_bound);
        }

        // 3. Links empty the finite domain ({3, 5} clipped to [-inf, 2]): rejected without mutation.
        {
            let (base, request) = make_instance(vec![3.0, 5.0], 2.0, None);
            let mut inst = base.clone();
            let report = inst.promote_sos1_big_m(&request);
            assert!(report[&ConstraintID::from(100)].is_err());
            assert_eq!(inst, base);

            let mut inst = base.clone();
            assert!(inst.promote_sos1_big_m_if_fully_valid(&request).is_err());
            assert_eq!(inst, base);

            let mut inst = base.clone();
            assert!(inst
                .plan_promote_sos1_big_m(&request)
                .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
                .is_err());
            assert_eq!(inst, base);

            let (inst, report) = base
                .clone()
                .reify_and_promote_sos1_big_m(&request, ATol::default())
                .unwrap();
            assert!(matches!(
                report[&ConstraintID::from(100)],
                crate::ReifiedPromotion::Rejected(_)
            ));
            assert_eq!(inst, base);
        }

        // 4. Shared FiniteDomain {-2, 2} across two SOS1 candidates with disjoint link clips
        //    ([-3, 1] -> {-2} vs [-1, 3] -> {2}): first is promoted, second is rejected so
        //    its conflicting link stays active (no panic and no soundness loss).
        {
            let x1 = VariableID::from(1);
            let y1 = VariableID::from(11);
            let y2 = VariableID::from(12);
            let z1 = VariableID::from(21);
            let z2 = VariableID::from(22);
            let base = Instance::new(
                Sense::Minimize,
                Function::Zero,
                BTreeMap::from([
                    (
                        x1,
                        DecisionVariable::new_finite_domain(vec![-2.0, 2.0]).unwrap(),
                    ),
                    (y1, DecisionVariable::binary()),
                    (y2, DecisionVariable::binary()),
                    (z1, DecisionVariable::binary()),
                    (z2, DecisionVariable::binary()),
                ]),
                BTreeMap::from([
                    (
                        ConstraintID::from(100),
                        canonical_sos1_big_m_cardinality([y1, z1]).unwrap(),
                    ),
                    (
                        ConstraintID::from(101),
                        two_term_link_for(x1, y1, 1.0, -1.0),
                    ),
                    (
                        ConstraintID::from(102),
                        two_term_link_for(x1, y1, -1.0, -3.0),
                    ),
                    (
                        ConstraintID::from(200),
                        canonical_sos1_big_m_cardinality([y2, z2]).unwrap(),
                    ),
                    (
                        ConstraintID::from(201),
                        two_term_link_for(x1, y2, 1.0, -3.0),
                    ),
                    (
                        ConstraintID::from(202),
                        two_term_link_for(x1, y2, -1.0, -1.0),
                    ),
                ]),
            )
            .unwrap();
            let request = BTreeMap::from([
                (
                    ConstraintID::from(100),
                    BTreeMap::from([
                        (
                            x1,
                            Sos1BigMSelectorClaim::Fresh {
                                selector: y1,
                                upper_link: Some(ConstraintID::from(101)),
                                lower_link: Some(ConstraintID::from(102)),
                            },
                        ),
                        (z1, Sos1BigMSelectorClaim::Reused),
                    ]),
                ),
                (
                    ConstraintID::from(200),
                    BTreeMap::from([
                        (
                            x1,
                            Sos1BigMSelectorClaim::Fresh {
                                selector: y2,
                                upper_link: Some(ConstraintID::from(201)),
                                lower_link: Some(ConstraintID::from(202)),
                            },
                        ),
                        (z2, Sos1BigMSelectorClaim::Reused),
                    ]),
                ),
            ]);
            let mut inst = base.clone();
            let report = inst.promote_sos1_big_m(&request);
            assert!(report[&ConstraintID::from(100)].is_ok());
            assert!(report[&ConstraintID::from(200)].is_err());
            assert_eq!(
                inst.decision_variables()[&x1]
                    .finite_domain()
                    .unwrap()
                    .values(),
                &[-2.0]
            );
            assert!(inst
                .active_constraints()
                .contains_key(&ConstraintID::from(202)));
        }
    }

    fn test_inactive_metadata() -> InactiveConstraintMetadata {
        InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        }
    }
}
