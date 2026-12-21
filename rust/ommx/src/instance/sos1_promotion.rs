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
    reified_promotion::{
        fresh_selector_assignment, BatchPromotionEffects, BatchSpecialInsert,
        PreparedReifiedCommit, ReifiedPromotionOutcome,
    },
    Instance,
};
use crate::{
    ATol, Bound, Bounds, Constraint, ConstraintContext, ConstraintID, DecisionVariable, Equality,
    Evaluate, Function, InactiveConstraintMetadata, InfeasibleDetected, Kind, Linear,
    LinearMonomial, Sos1Constraint, Sos1ConstraintID, VariableID, VariableIDSet,
};
use num::ToPrimitive;
use std::collections::{BTreeMap, BTreeSet};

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
    /// A separate private binary selector is claimed when `selector` is
    /// isolated to this formulation's claimed rows (and neither fixed nor
    /// dependent); otherwise this resolves to [`Self::Reused`] of `selector`
    /// and its link rows stay ordinary active rows.
    FreshIfIsolated {
        /// Binary selector associated with the member.
        selector: VariableID,
        /// Upper link whose positive normalization is
        /// `member - M * selector <= 0`, when resolved as fresh.
        upper_link: Option<ConstraintID>,
        /// Lower link whose positive normalization is
        /// `-member - M * selector <= 0`, when resolved as fresh.
        lower_link: Option<ConstraintID>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResolvedSos1BigMSelectorClaim {
    Reused,
    Fresh {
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

/// Result of a batch of reified SOS1 Big-M promotions against fixed values.
pub type ReifiedSos1BigMPromotion =
    BTreeMap<ConstraintID, ReifiedPromotionOutcome<Sos1ConstraintID>>;

#[derive(Debug, Clone, PartialEq)]
enum PromotableSos1Reification {
    Active {
        tightened_bounds: Bounds,
        /// Isolated fresh selector assignments keyed by `selector -> member`.
        fresh_selectors: BTreeMap<VariableID, VariableID>,
        fixed_zero_selectors: BTreeSet<VariableID>,
        relaxed_constraint_ids: BTreeSet<ConstraintID>,
        sos1_constraint: Sos1Constraint,
    },
    Consumed {
        tightened_bounds: Bounds,
        derived_member_fixings: BTreeMap<VariableID, f64>,
        derived_selector_fixings: BTreeMap<VariableID, f64>,
        relaxed_constraint_ids: BTreeSet<ConstraintID>,
        inactive_sos1_constraint: Sos1Constraint,
    },
}

impl PromotableSos1Reification {
    fn relaxed_constraint_ids(&self) -> &BTreeSet<ConstraintID> {
        match self {
            Self::Active {
                relaxed_constraint_ids,
                ..
            }
            | Self::Consumed {
                relaxed_constraint_ids,
                ..
            } => relaxed_constraint_ids,
        }
    }

    fn tightened_bounds(&self) -> &Bounds {
        match self {
            Self::Active {
                tightened_bounds, ..
            }
            | Self::Consumed {
                tightened_bounds, ..
            } => tightened_bounds,
        }
    }
}

/// Pure per-request SOS1 reification decision before batch reconciliation,
/// target ID allocation, or mutation.
#[derive(Debug, Clone, PartialEq)]
enum Sos1ReificationDecision {
    Promotable(PromotableSos1Reification),
    Infeasible(InfeasibleDetected),
}

impl Sos1ReificationDecision {
    fn relaxed_constraint_ids(&self) -> Option<&BTreeSet<ConstraintID>> {
        match self {
            Self::Promotable(reification) => Some(reification.relaxed_constraint_ids()),
            Self::Infeasible(_) => None,
        }
    }

    fn tightened_bounds(&self) -> Option<&Bounds> {
        match self {
            Self::Promotable(reification) => Some(reification.tightened_bounds()),
            Self::Infeasible(_) => None,
        }
    }
}

#[derive(Debug)]
enum PlannedReifiedSos1 {
    Promoted {
        sos1_constraint_id: Sos1ConstraintID,
        reification: PromotableSos1Reification,
    },
    Infeasible(InfeasibleDetected),
    Rejected(crate::Error),
}

/// Checked reified SOS1 Big-M promotion plan bound to its source [`Instance`].
///
/// Construct with [`Instance::plan_reify_and_promote_sos1_big_m`]. Inspect
/// [`Self::infeasible`] and [`Self::rejections`] without mutating the instance,
/// then call [`Self::apply`] to commit promotions and unit-propagate derived
/// fixings in place without cloning the [`Instance`], or drop the plan to
/// change nothing.
///
/// # Invariants
///
/// - `instance` is exclusively borrowed and unchanged since planning;
/// - `entries` has the exact cardinality-constraint keys of the request;
/// - surviving `Promoted` entries consume pairwise-disjoint regular rows and
///   have pairwise-distinct unused [`Sos1ConstraintID`]s;
/// - `tightened_bounds` is the validated joint bound intersection of surviving
///   `Promoted` entries; and
/// - `atol` is the exact tolerance used during candidate reification.
#[must_use = "inspect the plan and either apply it or deliberately drop it"]
#[derive(Debug)]
pub struct ReifiedSos1BigMPromotionPlan<'a> {
    instance: &'a mut Instance,
    entries: BTreeMap<ConstraintID, PlannedReifiedSos1>,
    tightened_bounds: Bounds,
    first_id: Option<u64>,
    survivor_count: usize,
    atol: ATol,
}

impl<'a> ReifiedSos1BigMPromotionPlan<'a> {
    fn new(instance: &'a mut Instance, request: &Sos1BigMPromotionRequest, atol: ATol) -> Self {
        let usage = instance.decision_variable_usage();
        let mut candidates = request
            .iter()
            .map(|(&cardinality, claims)| {
                (
                    cardinality,
                    instance.reify_sos1_big_m_candidate(cardinality, claims, &usage, atol),
                )
            })
            .collect::<BTreeMap<_, _>>();
        drop(usage);

        // Reconcile overlapping consumed rows across individually promotable
        // (`Active` or `Consumed`) candidates.
        for (cardinality, regular_constraint_ids) in find_sos1_big_m_promotion_conflicts(
            &candidates,
            Sos1ReificationDecision::relaxed_constraint_ids,
        ) {
            candidates.insert(
                cardinality,
                Err(sos1_big_m_promotion_conflict_error(
                    cardinality,
                    regular_constraint_ids,
                )),
            );
        }

        let survivor_count = candidates
            .values()
            .filter(|entry| matches!(entry, Ok(Sos1ReificationDecision::Promotable(_))))
            .count();

        if let Err(error) = instance.ensure_constraint_id_capacity(survivor_count) {
            let message = error.to_string();
            let entries = candidates
                .into_iter()
                .map(|(cardinality, candidate)| {
                    let planned = match candidate {
                        Ok(Sos1ReificationDecision::Promotable(_)) => {
                            PlannedReifiedSos1::Rejected(crate::error!(
                                { ?cardinality, survivor_count },
                                "Cannot allocate SOS1 constraint IDs for the compatible promotion batch: {message}"
                            ))
                        }
                        Ok(Sos1ReificationDecision::Infeasible(infeasible)) => {
                            PlannedReifiedSos1::Infeasible(infeasible)
                        }
                        Err(error) => PlannedReifiedSos1::Rejected(error),
                    };
                    (cardinality, planned)
                })
                .collect();
            return Self {
                instance,
                entries,
                tightened_bounds: Bounds::new(),
                first_id: None,
                survivor_count: 0,
                atol,
            };
        }

        let mut tightened_bounds = Bounds::new();
        for decision in candidates.values().filter_map(|entry| entry.as_ref().ok()) {
            if let Some(bounds) = decision.tightened_bounds() {
                tightened_bounds
                    .intersect_with(bounds)
                    .expect("validated SOS1 bound intersections are nonempty");
            }
        }

        let first_id = (survivor_count > 0).then(|| {
            instance
                .next_constraint_number()
                .expect("batch ID capacity was validated")
        });
        let mut offset = 0_u64;
        let entries = candidates
            .into_iter()
            .map(|(cardinality, candidate)| {
                let planned = match candidate {
                    Ok(Sos1ReificationDecision::Promotable(reification)) => {
                        let sos1_constraint_id = Sos1ConstraintID::from(
                            first_id
                                .expect("non-empty batch has a first SOS1 ID")
                                .checked_add(offset)
                                .expect("batch ID capacity was validated"),
                        );
                        offset += 1;
                        PlannedReifiedSos1::Promoted {
                            sos1_constraint_id,
                            reification,
                        }
                    }
                    Ok(Sos1ReificationDecision::Infeasible(infeasible)) => {
                        PlannedReifiedSos1::Infeasible(infeasible)
                    }
                    Err(error) => PlannedReifiedSos1::Rejected(error),
                };
                (cardinality, planned)
            })
            .collect();

        Self {
            instance,
            entries,
            tightened_bounds,
            first_id,
            survivor_count,
            atol,
        }
    }

    /// Whether every requested cardinality ID will be promoted (`Promoted`).
    pub fn is_fully_promotable(&self) -> bool {
        self.entries
            .values()
            .all(|entry| matches!(entry, PlannedReifiedSos1::Promoted { .. }))
    }

    /// Whether at least one requested formulation was proven infeasible.
    pub fn has_infeasible(&self) -> bool {
        self.entries
            .values()
            .any(|entry| matches!(entry, PlannedReifiedSos1::Infeasible(_)))
    }

    /// Cardinality IDs proven infeasible during reification, in ID order.
    pub fn infeasible(&self) -> impl Iterator<Item = (ConstraintID, &InfeasibleDetected)> + '_ {
        self.entries.iter().filter_map(|(&id, entry)| match entry {
            PlannedReifiedSos1::Infeasible(infeasible) => Some((id, infeasible)),
            PlannedReifiedSos1::Promoted { .. } | PlannedReifiedSos1::Rejected(_) => None,
        })
    }

    /// Rejected cardinality IDs and their validation or conflict errors, in ID order.
    pub fn rejections(&self) -> impl Iterator<Item = (ConstraintID, &crate::Error)> + '_ {
        self.entries.iter().filter_map(|(&id, entry)| match entry {
            PlannedReifiedSos1::Rejected(error) => Some((id, error)),
            PlannedReifiedSos1::Promoted { .. } | PlannedReifiedSos1::Infeasible(_) => None,
        })
    }

    /// Commit independent promotable formulations and unit-propagate derived fixings.
    ///
    /// Locally `Infeasible` and `Rejected` entries leave their regular rows
    /// untouched in the instance and are returned under their keys. Cross-constraint
    /// propagation conflicts are detected by a read-only planning pass before
    /// any mutation, leaving the borrowed [`Instance`] unchanged and returning
    /// [`InfeasibleDetected`] in the outer [`crate::Error`] without cloning the
    /// instance.
    pub fn apply(self) -> crate::Result<ReifiedSos1BigMPromotion> {
        let Self {
            instance,
            entries,
            tightened_bounds,
            first_id,
            survivor_count,
            atol,
        } = self;

        let mut regular_deactivations = BTreeMap::new();
        let mut batch_sos1s = BTreeMap::new();
        let mut batch_fresh_selectors = BTreeMap::new();
        let mut isolated_fixed_selectors = BTreeMap::new();
        let mut derived_member_fixings = Vec::new();
        let mut outcomes = BTreeMap::new();

        for (cardinality, entry) in entries {
            match entry {
                PlannedReifiedSos1::Promoted {
                    sos1_constraint_id,
                    reification,
                } => {
                    let relaxed_ids = match reification {
                        PromotableSos1Reification::Active {
                            fresh_selectors,
                            fixed_zero_selectors,
                            relaxed_constraint_ids,
                            sos1_constraint,
                            ..
                        } => {
                            for (selector, member) in fresh_selectors {
                                let previous = batch_fresh_selectors.insert(selector, member);
                                assert!(
                                    previous.is_none(),
                                    "surviving fresh SOS1 selectors must be pairwise distinct"
                                );
                            }
                            isolated_fixed_selectors
                                .extend(fixed_zero_selectors.into_iter().map(|s| (s, 0.0)));
                            batch_sos1s.insert(
                                sos1_constraint_id,
                                BatchSpecialInsert::Active {
                                    constraint: sos1_constraint,
                                    context: ConstraintContext::default(),
                                },
                            );
                            relaxed_constraint_ids
                        }
                        PromotableSos1Reification::Consumed {
                            derived_member_fixings: member_fixings,
                            derived_selector_fixings,
                            relaxed_constraint_ids,
                            inactive_sos1_constraint,
                            ..
                        } => {
                            derived_member_fixings.extend(member_fixings);
                            isolated_fixed_selectors.extend(derived_selector_fixings);
                            batch_sos1s.insert(
                                sos1_constraint_id,
                                BatchSpecialInsert::Consumed {
                                    inactive_constraint: inactive_sos1_constraint,
                                    context: ConstraintContext::default(),
                                },
                            );
                            relaxed_constraint_ids
                        }
                    };

                    for id in relaxed_ids {
                        regular_deactivations.insert(
                            id,
                            InactiveConstraintMetadata {
                                skip_feasibility_check: false,
                                reason: "promoted validated SOS1 Big-M formulation".to_string(),
                                parameters: [(
                                    "sos1_constraint_id".to_string(),
                                    sos1_constraint_id.to_string(),
                                )]
                                .into_iter()
                                .collect(),
                            },
                        );
                    }
                    outcomes.insert(
                        cardinality,
                        ReifiedPromotionOutcome::Promoted(sos1_constraint_id),
                    );
                }
                PlannedReifiedSos1::Infeasible(infeasible) => {
                    outcomes.insert(cardinality, ReifiedPromotionOutcome::Infeasible(infeasible));
                }
                PlannedReifiedSos1::Rejected(error) => {
                    outcomes.insert(cardinality, ReifiedPromotionOutcome::Rejected(error));
                }
            }
        }

        let commit = PreparedReifiedCommit::prepare(
            instance,
            BatchPromotionEffects {
                first_allocated_id: first_id,
                allocated_count: survivor_count,
                tightened_bounds,
                regular_deactivations,
                batch_one_hots: BTreeMap::new(),
                batch_sos1s,
                batch_fresh_selectors,
                isolated_fixed_selectors,
                derived_member_fixings,
            },
            atol,
        )?;
        commit.commit(instance, atol);

        Ok(outcomes)
    }
}

fn canonical_sos1_link(
    member: VariableID,
    selector: VariableID,
    member_coefficient: f64,
    selector_coefficient: f64,
) -> crate::Result<Constraint> {
    let function = (Linear::single_term(
        LinearMonomial::Variable(member),
        crate::Coefficient::try_from(member_coefficient)?,
    ) + Linear::single_term(
        LinearMonomial::Variable(selector),
        crate::Coefficient::try_from(selector_coefficient)?,
    ))?;
    Ok(Constraint::less_than_or_equal_to_zero(Function::from(
        function,
    )))
}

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

/// Instance-validated SOS1 Big-M promotion candidate before batch reconciliation.
///
/// This value is deliberately incomplete. Multiple candidates may consume the
/// same regular row, and target SOS1 IDs have not yet been allocated. Only
/// [`Sos1BigMPromotionPlan::new`] reconciles candidates and finalizes the
/// survivors into [`PlannedSos1BigMPromotion`] values.
///
/// # Invariants
///
/// Only [`Instance::build_sos1_big_m_promotion_candidate`] constructs this
/// value. Its SOS1 has a non-empty set of registered, finite-domain members
/// that are neither fixed nor existing assignment targets. Each fresh selector
/// is a registered, unfixed binary variable whose domain contains every
/// canonical nonzero indicator of its member. It is not an existing
/// assignment target, and is distinct from every member and other fresh
/// selector in this candidate. The consumed rows are active, have the verified
/// link/cardinality shapes, and contain every active solver use of its fresh
/// selectors. These facts hold for the source instance at construction time;
/// the enclosing plan supplies the exclusive borrow and cross-candidate checks.
#[derive(Debug)]
struct Sos1BigMPromotionCandidate {
    tightened_bounds: Bounds,
    /// Isolated fresh selector assignments keyed by `selector -> member`.
    fresh_selectors: BTreeMap<VariableID, VariableID>,
    relaxed_constraint_ids: BTreeSet<ConstraintID>,
    sos1_constraint: Sos1Constraint,
}

/// Fully validated effect for one SOS1 Big-M promotion.
///
/// # Invariants
///
/// This value is constructed only by [`Sos1BigMPromotionPlan::new`] and
/// can be applied only through that instance-bound aggregate plan.
/// For every `(selector, member)` in `candidate.fresh_selectors`:
///
/// - `selector` is distinct from every promoted member and every other fresh
///   selector;
/// - neither `member` nor `selector` is a target in the existing
///   `decision_variable_dependency` table;
/// - the only assignment added during commit is
///   `selector <- abs(signum(member))`.
///
/// Consequently, every new dependency edge starts at a fresh assignment target
/// and ends at a variable with no outgoing assignment edge. Existing assignment
/// right-hand sides may reference members or selectors, but those incoming edges
/// cannot close a cycle. Rebuilding `decision_variable_dependency` from the
/// existing and prepared assignments during commit therefore cannot fail; an
/// error there means this aggregate invariant was broken and is handled as a
/// panic rather than an invalid-request result.
#[derive(Debug)]
struct PlannedSos1BigMPromotion {
    sos1_constraint_id: Sos1ConstraintID,
    candidate: Sos1BigMPromotionCandidate,
}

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
/// - `instance` is the exact [`Instance`] against which `entries` was prepared;
/// - the exclusive borrow prevents that instance from changing before Apply;
/// - `entries` has exactly the same cardinality-constraint keys as the request;
/// - every successful effect consumes active regular rows disjoint from those
///   of every other successful effect;
/// - successful target SOS1 IDs are pairwise distinct and absent from both
///   the active and inactive SOS1 collections;
/// - every successful SOS1 member and fresh selector is registered;
/// - no successful SOS1 member is an existing assignment target;
/// - the existing assignments are acyclic, and every new assignment has the
///   exact form `selector <- abs(signum(member))`;
/// - successful fresh-selector assignment targets are pairwise distinct,
///   absent from the existing assignment targets, and never a member of any
///   successful promotion; therefore the combined assignments preserve an
///   acyclic dependency graph; and
/// - rejected entries have no storage effect.
/// - prepared bounds preserve the mathematical projection of the claimed links,
///   and their joint intersection has been validated against the source domains.
///
/// Apply consumes the plan and cannot introduce a new recoverable rejection
/// under these invariants. An `expect` reached while applying a successful
/// entry therefore identifies an internal invariant violation.
#[must_use = "inspect the plan and either apply it or deliberately drop it"]
#[derive(Debug)]
pub struct Sos1BigMPromotionPlan<'a> {
    instance: &'a mut Instance,
    entries: BTreeMap<ConstraintID, crate::Result<PlannedSos1BigMPromotion>>,
    tightened_bounds: Bounds,
}

fn find_sos1_big_m_promotion_conflicts<T>(
    candidates: &BTreeMap<ConstraintID, crate::Result<T>>,
    relaxed_ids: impl Fn(&T) -> Option<&BTreeSet<ConstraintID>>,
) -> BTreeMap<ConstraintID, BTreeSet<ConstraintID>> {
    // Each candidate's selector-isolation check rejects a fresh selector used
    // by any active solver row outside that candidate's claimed formulation.
    // Consequently, two individually valid candidates can share a fresh
    // selector, or use another candidate's fresh selector as a member, only if
    // they also share at least one claimed regular row. Rejecting every
    // claimant of an overlapping row therefore establishes the complete
    // cross-candidate selector and dependency invariant.
    let mut regular_claimants = BTreeMap::<ConstraintID, Vec<ConstraintID>>::new();
    for (&cardinality, candidate) in candidates {
        let Ok(candidate) = candidate else {
            continue;
        };
        let Some(relaxed) = relaxed_ids(candidate) else {
            continue;
        };
        for &id in relaxed {
            regular_claimants.entry(id).or_default().push(cardinality);
        }
    }

    let mut conflicts = BTreeMap::<ConstraintID, BTreeSet<ConstraintID>>::new();
    for (id, claimants) in regular_claimants {
        if claimants.len() > 1 {
            for cardinality in claimants {
                conflicts.entry(cardinality).or_default().insert(id);
            }
        }
    }
    conflicts
}

fn sos1_big_m_promotion_conflict_error(
    cardinality: ConstraintID,
    regular_constraint_ids: BTreeSet<ConstraintID>,
) -> crate::Error {
    crate::error!(
        {
            ?cardinality,
            ?regular_constraint_ids
        },
        "SOS1 Big-M formulation with cardinality constraint {cardinality} conflicts with another individually valid request: consumed regular rows {regular_constraint_ids:?}"
    )
}

#[derive(Debug, Clone, Copy)]
enum Sos1LinkSide {
    Upper,
    Lower,
}

impl Sos1LinkSide {
    fn name(self) -> &'static str {
        match self {
            Self::Upper => "upper",
            Self::Lower => "lower",
        }
    }

    fn is_required(self, bound: Bound) -> bool {
        match self {
            Self::Upper => bound.upper() > 0.0,
            Self::Lower => bound.lower() < 0.0,
        }
    }

    fn member_coefficient_has_expected_sign(self, coefficient: f64) -> bool {
        match self {
            Self::Upper => coefficient > 0.0,
            Self::Lower => coefficient < 0.0,
        }
    }
}

fn canonical_sos1_big_m_cardinality(
    selectors: impl IntoIterator<Item = VariableID>,
) -> crate::Result<Constraint> {
    let function =
        selectors
            .into_iter()
            .try_fold(Linear::from(crate::coeff!(-1.0)), |sum, selector| {
                sum + Linear::single_term(LinearMonomial::Variable(selector), crate::coeff!(1.0))
            })?;
    Ok(Constraint::less_than_or_equal_to_zero(Function::from(
        function,
    )))
}

impl<'a> Sos1BigMPromotionPlan<'a> {
    fn new(instance: &'a mut Instance, request: &Sos1BigMPromotionRequest) -> Self {
        let usage = instance.decision_variable_usage();
        let mut candidates = request
            .iter()
            .map(|(&cardinality, claims)| {
                (
                    cardinality,
                    instance.build_sos1_big_m_promotion_candidate(cardinality, claims, &usage),
                )
            })
            .collect::<BTreeMap<_, _>>();
        drop(usage);

        // Only individually valid formulations participate in compatibility
        // checks. Invalid requests must not make a valid request look
        // conflicting.
        for (cardinality, regular_constraint_ids) in
            find_sos1_big_m_promotion_conflicts(&candidates, |c| Some(&c.relaxed_constraint_ids))
        {
            candidates.insert(
                cardinality,
                Err(sos1_big_m_promotion_conflict_error(
                    cardinality,
                    regular_constraint_ids,
                )),
            );
        }

        let survivor_count = candidates.values().filter(|entry| entry.is_ok()).count();
        if let Err(error) = instance.ensure_constraint_id_capacity(survivor_count) {
            let message = error.to_string();
            let entries = candidates
                .into_iter()
                .map(|(cardinality, candidate)| (cardinality, match candidate {
                    Ok(_) => Err(crate::error!(
                        { ?cardinality, survivor_count },
                        "Cannot allocate SOS1 constraint IDs for the compatible promotion batch: {message}"
                    )),
                    Err(error) => Err(error),
                }))
                .collect();
            return Self {
                instance,
                entries,
                tightened_bounds: Bounds::new(),
            };
        }

        // Valid positive-M links only cut member domains towards zero. Each
        // candidate retains the original domain point nearest zero, so shared
        // members have a nonempty intersection. Fresh selectors are disjoint
        // after row-conflict reconciliation and cannot be another member.
        // Candidate bounds have already been clipped to their variable kinds;
        // a nonempty intersection preserves that consistency as well.
        let mut tightened_bounds = Bounds::new();
        for candidate in candidates.values().filter_map(|entry| entry.as_ref().ok()) {
            tightened_bounds
                .intersect_with(&candidate.tightened_bounds)
                .expect("validated SOS1 bound intersections are nonempty");
        }

        let first_id = (survivor_count > 0).then(|| {
            instance
                .next_constraint_number()
                .expect("batch ID capacity was validated")
        });
        let mut offset = 0_u64;
        let entries = candidates
            .into_iter()
            .map(|(cardinality, candidate)| {
                (
                    cardinality,
                    candidate.map(|candidate| {
                        let sos1_constraint_id = Sos1ConstraintID::from(
                            first_id
                                .expect("a non-empty compatible batch has a first SOS1 ID")
                                .checked_add(offset)
                                .expect("batch ID capacity was validated before allocation"),
                        );
                        offset += 1;
                        PlannedSos1BigMPromotion {
                            sos1_constraint_id,
                            candidate,
                        }
                    }),
                )
            })
            .collect();

        Self {
            instance,
            entries,
            tightened_bounds,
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
                    let candidate = planned.candidate;
                    let hint = crate::v1::Sos1 {
                        binary_constraint_id: cardinality.into_inner(),
                        big_m_constraint_ids: candidate
                            .relaxed_constraint_ids
                            .into_iter()
                            .filter(|id| *id != cardinality)
                            .map(|id| id.into_inner())
                            .collect(),
                        decision_variables: candidate
                            .sos1_constraint
                            .variables
                            .into_iter()
                            .map(|id| id.into_inner())
                            .collect(),
                    };
                    // V1 omits selector-role mappings. Ensure the wire form retains
                    // enough information to reconstruct the checked formulation.
                    instance.sos1_big_m_promotion_request_from_v1_hint(&hint)?;
                    tightened_bounds
                        .intersect_with(&candidate.tightened_bounds)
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
        instance
            .clip_bounds_exact(&tightened_bounds)
            .expect("bound updates were validated against the exclusively borrowed instance");
        if entries.values().any(Result::is_ok) {
            let inactive_metadata = entries
                .values()
                .filter_map(|entry| entry.as_ref().ok())
                .flat_map(|planned| {
                    planned.candidate.relaxed_constraint_ids.iter().map(|&id| {
                        (
                            id,
                            InactiveConstraintMetadata {
                                skip_feasibility_check: false,
                                reason: "promoted validated SOS1 Big-M formulation".to_string(),
                                parameters: [(
                                    "sos1_constraint_id".to_string(),
                                    planned.sos1_constraint_id.to_string(),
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
            instance
                .constraint_collection
                .move_active_rows_to_inactive_with_reasons(inactive_metadata)
                .expect("regular row availability is a Sos1BigMPromotionPlan invariant");

            let dependencies =
                std::mem::take(&mut instance.decision_variable_dependency)
                    .into_iter()
                    .chain(
                        entries
                            .values()
                            .filter_map(|entry| entry.as_ref().ok())
                            .flat_map(|planned| {
                                planned.candidate.fresh_selectors.iter().map(
                                    |(&selector, &member)| {
                                        (selector, fresh_selector_assignment(member))
                                    },
                                )
                            }),
                    );
            instance.decision_variable_dependency = crate::AcyclicAssignments::new(dependencies)
                .expect("acyclic dependencies are a Sos1BigMPromotionPlan invariant");
        }

        entries
            .into_iter()
            .map(|(cardinality, entry)| {
                (
                    cardinality,
                    entry.map(|planned| {
                        let PlannedSos1BigMPromotion {
                            sos1_constraint_id,
                            candidate,
                        } = planned;
                        let Sos1BigMPromotionCandidate {
                            sos1_constraint, ..
                        } = candidate;
                        instance
                            .sos1_constraint_collection
                            .insert_active_with_context(
                                sos1_constraint_id,
                                sos1_constraint,
                                ConstraintContext::default(),
                            )
                            .expect("fresh SOS1 IDs are a Sos1BigMPromotionPlan invariant");
                        sos1_constraint_id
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

    fn is_selector_isolated_for_sos1_promotion(
        &self,
        usage: &super::analysis::DecisionVariableUsage<'_>,
        selector: VariableID,
        cardinality_constraint: ConstraintID,
        upper_link: Option<ConstraintID>,
        lower_link: Option<ConstraintID>,
    ) -> bool {
        let used_outside = usage.get(selector).is_some_and(|entry| {
            super::analysis::used_outside_regular_constraints(entry, |c| {
                c == cardinality_constraint || Some(c) == upper_link || Some(c) == lower_link
            })
        });
        !used_outside
            && self.decision_variable_dependency.get(&selector).is_none()
            && !self
                .fixed_decision_variable_values()
                .contains_key(&selector)
    }

    fn resolve_sos1_big_m_selector_claims(
        &self,
        cardinality_constraint: ConstraintID,
        selector_claims: &BTreeMap<VariableID, Sos1BigMSelectorClaim>,
        usage: &super::analysis::DecisionVariableUsage<'_>,
    ) -> crate::Result<BTreeMap<VariableID, ResolvedSos1BigMSelectorClaim>> {
        let mut resolved = BTreeMap::new();
        for (&member, &claim) in selector_claims {
            let (resolved_member, resolved_claim) = match claim {
                Sos1BigMSelectorClaim::Reused => (member, ResolvedSos1BigMSelectorClaim::Reused),
                Sos1BigMSelectorClaim::Fresh {
                    selector,
                    upper_link,
                    lower_link,
                } => (
                    member,
                    ResolvedSos1BigMSelectorClaim::Fresh {
                        selector,
                        upper_link,
                        lower_link,
                    },
                ),
                Sos1BigMSelectorClaim::FreshIfIsolated {
                    selector,
                    upper_link,
                    lower_link,
                } => {
                    if self.is_selector_isolated_for_sos1_promotion(
                        usage,
                        selector,
                        cardinality_constraint,
                        upper_link,
                        lower_link,
                    ) {
                        (
                            member,
                            ResolvedSos1BigMSelectorClaim::Fresh {
                                selector,
                                upper_link,
                                lower_link,
                            },
                        )
                    } else {
                        (selector, ResolvedSos1BigMSelectorClaim::Reused)
                    }
                }
            };
            if resolved.insert(resolved_member, resolved_claim).is_some() {
                crate::bail!(
                    { ?resolved_member },
                    "Resolved SOS1 member {resolved_member:?} is claimed more than once"
                );
            }
        }
        Ok(resolved)
    }

    /// Derive the mathematical domain projection of the claimed links without
    /// changing the source instance. When `skip_fixed_members` is set, fixed
    /// members keep their table-owned values and skip Big-M bound tightening.
    fn prepare_sos1_link_bounds(
        &self,
        claims: &BTreeMap<VariableID, ResolvedSos1BigMSelectorClaim>,
        skip_fixed_members: bool,
    ) -> crate::Result<Bounds> {
        let mut link_bounds = Bounds::new();
        let mut selectors = VariableIDSet::new();
        for (&member, &claim) in claims {
            let ResolvedSos1BigMSelectorClaim::Fresh {
                selector,
                upper_link,
                lower_link,
            } = claim
            else {
                continue;
            };
            if claims.contains_key(&selector) {
                crate::bail!({ ?member, ?selector }, "Fresh SOS1 selector {selector:?} collides with a promoted member");
            }
            if !selectors.insert(selector) {
                crate::bail!({ ?member, ?selector }, "Fresh SOS1 selector {selector:?} is assigned to more than one member");
            }
            let variable = self.decision_variables().get(&member).ok_or_else(||
                crate::error!({ ?member }, "SOS1 Big-M promotion member {member:?} is not registered"))?;
            let selector_variable = self.decision_variables().get(&selector).ok_or_else(||
                crate::error!({ ?selector }, "Fresh SOS1 selector {selector:?} is not registered"))?;
            if selector_variable.kind() != Kind::Binary {
                crate::bail!({ ?selector }, "Fresh SOS1 selector {selector:?} is not binary");
            }
            if skip_fixed_members && self.fixed_decision_variable_values().contains_key(&member) {
                continue;
            }
            let mut lower = variable.bound().lower();
            let mut upper = variable.bound().upper();
            for (id, side) in [
                (upper_link, Sos1LinkSide::Upper),
                (lower_link, Sos1LinkSide::Lower),
            ] {
                let Some(id) = id else { continue };
                let (a, b) = self.sos1_link_coefficients(id, member, selector, side)?;
                let rational =
                    |value| num::BigRational::from_float(value).expect("finite link data");
                let mut endpoint =
                    rational(-b) * rational(selector_variable.bound().upper()) / rational(a.abs());
                if variable.kind() == Kind::Integer {
                    endpoint = endpoint.floor();
                }
                let mut outward = endpoint
                    .to_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(
                        || crate::error!({ ?id }, "SOS1 link has no finite representable bound"),
                    )?;
                if rational(outward) < endpoint {
                    outward = outward.next_up();
                }
                match side {
                    Sos1LinkSide::Upper => upper = upper.min(outward),
                    Sos1LinkSide::Lower => lower = lower.max(-outward),
                }
            }
            let bound = Bound::new(lower, upper).map_err(|error|
                crate::error!({ ?member, %error }, "SOS1 links are infeasible over member {member:?}'s domain: {error}"))?;
            link_bounds.insert(member, bound);
            // A member that cannot be zero requires selector=1. Otherwise
            // either selector value is possible, subject to its original domain.
            let selector_lower = if lower <= 0.0 && upper >= 0.0 {
                selector_variable.bound().lower()
            } else {
                1.0
            };
            link_bounds.insert(
                selector,
                Bound::new(selector_lower, selector_variable.bound().upper())?,
            );
        }
        let mut prepared = Bounds::new();
        for (id, bound) in link_bounds {
            let original = &self.decision_variables()[&id];
            let mut updated = original.clone();
            updated.clip_bound_exact(id, bound)?;
            if updated.bound() != original.bound() {
                prepared.insert(id, updated.bound());
            }
        }
        Ok(prepared)
    }

    #[allow(clippy::too_many_arguments)]
    fn validate_unfixed_sos1_member(
        &self,
        member: VariableID,
        variable: &DecisionVariable,
        claim: ResolvedSos1BigMSelectorClaim,
        tightened_bounds: &Bounds,
        fresh_selectors: &mut BTreeMap<VariableID, VariableID>,
        fresh_selector_ids: &mut VariableIDSet,
        relaxed_constraint_ids: &mut BTreeSet<ConstraintID>,
    ) -> crate::Result<()> {
        let bound = tightened_bounds
            .get(&member)
            .copied()
            .unwrap_or(variable.bound());
        let is_binary = variable.kind() == Kind::Binary;
        match claim {
            ResolvedSos1BigMSelectorClaim::Reused => {
                if !is_binary {
                    crate::bail!(
                        { ?member, kind = ?variable.kind(), ?bound },
                        "Reused SOS1 selector {member:?} is not binary"
                    );
                }
            }
            ResolvedSos1BigMSelectorClaim::Fresh {
                selector,
                upper_link,
                lower_link,
            } => {
                if is_binary {
                    crate::bail!(
                        { ?member, ?bound },
                        "Binary SOS1 member {member:?} must be reused"
                    );
                }
                fresh_selector_ids.insert(selector);
                let selector_variable =
                    self.decision_variables().get(&selector).ok_or_else(|| {
                        crate::error!(
                            { ?member, ?selector },
                            "Fresh SOS1 selector {selector:?} is not registered"
                        )
                    })?;
                if selector_variable.kind() != Kind::Binary {
                    crate::bail!(
                        {
                            ?member,
                            ?selector,
                            kind = ?selector_variable.kind(),
                            bound = ?selector_variable.bound()
                        },
                        "Fresh SOS1 selector {selector:?} is not binary"
                    );
                }
                let selector_bound = tightened_bounds
                    .get(&selector)
                    .copied()
                    .unwrap_or(selector_variable.bound());
                let can_be_zero = bound.lower() <= 0.0 && bound.upper() >= 0.0;
                let can_be_nonzero = bound.lower() < 0.0 || bound.upper() > 0.0;
                if (can_be_zero && selector_bound.lower() > 0.0)
                    || (can_be_nonzero && selector_bound.upper() < 1.0)
                {
                    crate::bail!(
                        { ?member, ?selector, ?bound, ?selector_bound },
                        "Fresh SOS1 selector {selector:?} cannot represent the member's canonical nonzero indicator"
                    );
                }
                self.validate_optional_sos1_link(
                    member,
                    selector,
                    upper_link,
                    bound,
                    Sos1LinkSide::Upper,
                    relaxed_constraint_ids,
                )?;
                self.validate_optional_sos1_link(
                    member,
                    selector,
                    lower_link,
                    bound,
                    Sos1LinkSide::Lower,
                    relaxed_constraint_ids,
                )?;
                fresh_selectors.insert(selector, member);
            }
        }
        Ok(())
    }

    fn build_resolved_sos1_big_m_candidate(
        &self,
        cardinality_constraint: ConstraintID,
        resolved_claims: &BTreeMap<VariableID, ResolvedSos1BigMSelectorClaim>,
        usage: &super::analysis::DecisionVariableUsage<'_>,
    ) -> crate::Result<Sos1BigMPromotionCandidate> {
        let tightened_bounds = self.prepare_sos1_link_bounds(resolved_claims, false)?;
        let members = resolved_claims.keys().copied().collect::<VariableIDSet>();
        let mut fresh_selectors = BTreeMap::new();
        let mut fresh_selector_ids = VariableIDSet::new();
        let mut relaxed_constraint_ids = BTreeSet::new();

        for (&member, &claim) in resolved_claims {
            let variable = self.decision_variables().get(&member).ok_or_else(|| {
                crate::error!(
                    { ?member },
                    "SOS1 Big-M promotion member {member:?} is not registered"
                )
            })?;
            let bound = tightened_bounds
                .get(&member)
                .copied()
                .unwrap_or(variable.bound());
            if !bound.is_finite() {
                crate::bail!(
                    { ?member, ?bound },
                    "SOS1 Big-M promotion member {member:?} does not have finite bounds"
                );
            }
            if matches!(variable.kind(), Kind::SemiContinuous | Kind::SemiInteger) {
                crate::bail!(
                    { ?member, kind = ?variable.kind() },
                    "SOS1 Big-M promotion member {member:?} has an unsupported semi-variable kind"
                );
            }
            if self.fixed_decision_variable_values().contains_key(&member) {
                crate::bail!(
                    { ?member },
                    "SOS1 Big-M promotion member {member:?} is fixed"
                );
            }
            if self.decision_variable_dependency.get(&member).is_some() {
                crate::bail!(
                    { ?member },
                    "SOS1 Big-M promotion member {member:?} is a dependency target"
                );
            }

            self.validate_unfixed_sos1_member(
                member,
                variable,
                claim,
                &tightened_bounds,
                &mut fresh_selectors,
                &mut fresh_selector_ids,
                &mut relaxed_constraint_ids,
            )?;
        }

        if !relaxed_constraint_ids.insert(cardinality_constraint) {
            crate::bail!(
                { ?cardinality_constraint },
                "SOS1 cardinality constraint is also claimed as a member link"
            );
        }
        let selector_ids = resolved_claims.iter().map(|(&member, claim)| match claim {
            ResolvedSos1BigMSelectorClaim::Reused => member,
            ResolvedSos1BigMSelectorClaim::Fresh { selector, .. } => *selector,
        });
        let expected_cardinality = canonical_sos1_big_m_cardinality(selector_ids)?;
        self.ensure_exact_sos1_formulation_row(
            cardinality_constraint,
            &expected_cardinality,
            "cardinality",
        )?;

        self.ensure_variables_isolated_for_sos1_promotion(
            usage,
            &fresh_selector_ids,
            &relaxed_constraint_ids,
        )?;

        let sos1_constraint = Sos1Constraint::new(members)?;

        Ok(Sos1BigMPromotionCandidate {
            tightened_bounds,
            fresh_selectors,
            relaxed_constraint_ids,
            sos1_constraint,
        })
    }

    fn build_sos1_big_m_promotion_candidate(
        &self,
        cardinality_constraint: ConstraintID,
        selector_claims: &BTreeMap<VariableID, Sos1BigMSelectorClaim>,
        usage: &super::analysis::DecisionVariableUsage<'_>,
    ) -> crate::Result<Sos1BigMPromotionCandidate> {
        if selector_claims.is_empty() {
            crate::bail!("SOS1 Big-M promotion request must contain at least one member");
        }
        let resolved_claims = self.resolve_sos1_big_m_selector_claims(
            cardinality_constraint,
            selector_claims,
            usage,
        )?;
        self.build_resolved_sos1_big_m_candidate(cardinality_constraint, &resolved_claims, usage)
    }

    #[allow(clippy::too_many_arguments)]
    fn validate_optional_sos1_link(
        &self,
        member: VariableID,
        selector: VariableID,
        actual_id: Option<ConstraintID>,
        bound: Bound,
        side: Sos1LinkSide,
        relaxed: &mut BTreeSet<ConstraintID>,
    ) -> crate::Result<()> {
        let side_name = side.name();
        match actual_id {
            None if !side.is_required(bound) => Ok(()),
            None => crate::bail!(
                { ?member, ?selector, side = side_name },
                "SOS1 member {member:?} is missing its required {side_name} link"
            ),
            Some(id) => {
                if !relaxed.insert(id) {
                    crate::bail!(
                        { ?member, ?selector, ?id, side = side_name },
                        "Regular constraint {id:?} is claimed for more than one SOS1 formulation role"
                    );
                }
                self.ensure_sufficient_sos1_link(id, member, selector, bound, side)
            }
        }
    }

    fn sos1_link_coefficients(
        &self,
        id: ConstraintID,
        member: VariableID,
        selector: VariableID,
        side: Sos1LinkSide,
    ) -> crate::Result<(f64, f64)> {
        let side_name = side.name();
        let actual = self.active_constraints().get(&id).ok_or_else(|| {
            crate::error!(
                { ?id, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} is not active"
            )
        })?;
        if actual.equality != Equality::LessThanOrEqualToZero {
            crate::bail!(
                { ?id, side = side_name, equality = ?actual.equality },
                "Claimed SOS1 {side_name} link constraint {id:?} is not a less-than-or-equal-to-zero row"
            );
        }
        let linear = actual.function().as_linear().ok_or_else(|| {
            crate::error!(
                { ?id, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} is not linear"
            )
        })?;
        let member_monomial = LinearMonomial::Variable(member);
        let selector_monomial = LinearMonomial::Variable(selector);
        let (Some(member_coefficient), Some(selector_coefficient)) =
            (linear.get(&member_monomial), linear.get(&selector_monomial))
        else {
            crate::bail!(
                { ?id, ?member, ?selector, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} must contain exactly the member and selector terms with no constant"
            );
        };
        if linear.num_terms() != 2 {
            crate::bail!(
                { ?id, ?member, ?selector, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} must contain exactly the member and selector terms with no constant"
            );
        }

        let member_coefficient = member_coefficient.into_inner();
        if !side.member_coefficient_has_expected_sign(member_coefficient) {
            crate::bail!(
                { ?id, ?member, member_coefficient, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} has the wrong member-coefficient sign"
            );
        }
        let selector_coefficient = selector_coefficient.into_inner();
        if selector_coefficient >= 0.0 {
            crate::bail!(
                { ?id, ?selector, selector_coefficient, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} must have a negative selector coefficient"
            );
        }

        let scale = member_coefficient.abs();
        let big_m = -selector_coefficient / scale;
        if !big_m.is_finite() || big_m <= 0.0 {
            crate::bail!(
                { ?id, member_coefficient, selector_coefficient, big_m, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} does not have a finite positive Big-M after normalization"
            );
        }

        Ok((member_coefficient, selector_coefficient))
    }

    fn ensure_sufficient_sos1_link(
        &self,
        id: ConstraintID,
        member: VariableID,
        selector: VariableID,
        bound: Bound,
        side: Sos1LinkSide,
    ) -> crate::Result<()> {
        let (member_coefficient, selector_coefficient) =
            self.sos1_link_coefficients(id, member, selector, side)?;
        let side_name = side.name();
        let scale = member_coefficient.abs();
        let big_m = -selector_coefficient / scale;

        // Compare the original binary floating-point coefficients as exact
        // rationals. Dividing by the scale first can round an undersized M up
        // to the domain endpoint and incorrectly accept a stronger row.
        let rational = |value| {
            num::BigRational::from_float(value)
                .expect("member bounds and row coefficients are finite")
        };
        let endpoint = match side {
            Sos1LinkSide::Upper => bound.upper(),
            Sos1LinkSide::Lower => -bound.lower(),
        };
        if rational(scale) * rational(endpoint) > rational(-selector_coefficient) {
            crate::bail!(
                { ?id, ?member, scale, big_m, endpoint, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} does not cover the member domain"
            );
        }

        // Keep evaluation defined at both endpoints as well. Mathematical
        // equivalence does not promise equal residuals or finite-ATol results.
        for value in [bound.lower(), bound.upper()] {
            for selector_value in [0.0, 1.0] {
                let residual = member_coefficient * value + selector_coefficient * selector_value;
                if !residual.is_finite() {
                    crate::bail!(
                        { ?id, ?member, value, selector_value, residual, side = side_name },
                        "Claimed SOS1 {side_name} link constraint {id:?} has a non-finite residual on the member domain"
                    );
                }
            }
        }
        Ok(())
    }

    fn ensure_exact_sos1_formulation_row(
        &self,
        id: ConstraintID,
        expected: &Constraint,
        role: &'static str,
    ) -> crate::Result<()> {
        let actual = self.active_constraints().get(&id).ok_or_else(|| {
            crate::error!(
                { ?id, role },
                "Claimed SOS1 {role} constraint {id:?} is not active"
            )
        })?;
        if !same_linear_constraint(actual, expected) {
            crate::bail!(
                { ?id, role },
                "Claimed SOS1 {role} constraint {id:?} does not match the canonical row exactly"
            );
        }
        Ok(())
    }

    /// Prove that fresh selectors occur in active solver input only in the
    /// regular formulation rows claimed by the request.
    ///
    /// [`Instance::decision_variable_usage`] is built once per plan from the
    /// active-formulation traversal. The output objective, inactive rows, named
    /// functions, and dependency RHS expressions are intentionally outside the
    /// traversal; they may retain references and observe the canonical
    /// dependent-selector value during evaluation.
    fn ensure_variables_isolated_for_sos1_promotion(
        &self,
        usage: &super::analysis::DecisionVariableUsage<'_>,
        private_ids: &VariableIDSet,
        excluded_regular_constraints: &BTreeSet<ConstraintID>,
    ) -> crate::Result<()> {
        for &id in private_ids {
            let used_outside = usage.get(id).is_some_and(|entry| {
                super::analysis::used_outside_regular_constraints(entry, |constraint_id| {
                    excluded_regular_constraints.contains(&constraint_id)
                })
            });
            if used_outside {
                crate::bail!(
                    { ?id },
                    "Fresh SOS1 selector {id:?} is used by active solver input outside the claimed formulation rows"
                );
            }

            if self.decision_variable_dependency.get(&id).is_some() {
                crate::bail!(
                    { ?id },
                    "Fresh SOS1 selector {id:?} is a dependency target"
                );
            }
            if self.fixed_decision_variable_values().contains_key(&id) {
                crate::bail!({ ?id }, "Fresh SOS1 selector {id:?} is fixed");
            }
        }
        Ok(())
    }

    /// Plan reification and promotion of SOS1 Big-M formulations that may touch
    /// fixed decision variables, without mutating this instance.
    pub fn plan_reify_and_promote_sos1_big_m(
        &mut self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> ReifiedSos1BigMPromotionPlan<'_> {
        ReifiedSos1BigMPromotionPlan::new(self, request, atol)
    }

    /// Reify SOS1 Big-M requests against [`Self::fixed_decision_variable_values`],
    /// promote valid candidates, and unit-propagate derived fixings across this
    /// instance without cloning it.
    ///
    /// - [`Sos1BigMSelectorClaim::FreshIfIsolated`] resolves to `Fresh` when its
    ///   selector is isolated to the claimed formulation rows and unfixed, and
    ///   otherwise reuses `selector` as a binary member while keeping its links
    ///   active. Fixedness enters selector resolution only through this
    ///   isolation check.
    /// - **Per-batch coincidence:** When no request in `request` touches a fixed
    ///   variable, the batch produces the exact same instance transformation and
    ///   outcomes as [`Self::promote_sos1_big_m`] (in a mixed batch, unit
    ///   propagation from a fixed-touched request may rewrite or consume sibling
    ///   requests).
    /// - **Substituted-row residual tolerance rule:** Every tolerance judgement
    ///   uses the residual of the actual substituted formulation rows in `self`
    ///   — the same quantity checked by [`crate::Solution::feasible`] before the
    ///   call — rather than unscaled member values alone, coinciding with exact
    ///   arithmetic as `atol -> 0`:
    ///   - A fixed `Fresh` member counts as zero iff all of its substituted
    ///     link rows `c + b * y <= 0` hold at `y = 0` within `atol` (`c <= atol`)
    ///     and `0` is in the selector's domain; otherwise its link forces `y = 1`.
    ///   - A substituted link is infeasible only when its minimum residual over
    ///     the selector domain exceeds `atol` (`c + b * y_max > atol`).
    ///   - The formulation is reported [`ReifiedPromotionOutcome::Infeasible`]
    ///     with [`InfeasibleDetected::Sos1FixedValues`] only when no
    ///     domain-consistent assignment satisfies the substituted link and
    ///     cardinality rows within `atol`, leaving the regular rows active.
    /// - Fixed members that count as zero (with `|v| <= atol`) are dropped from
    ///   the active SOS1 set; when one member forces its selector to `1`,
    ///   remaining unfixed members are unit-propagated to `0.0` and the
    ///   constraint is retained in [`Self::inactive_sos1_constraints`].
    /// - Invalid, tiny-scaled, or row-conflicting requests return
    ///   [`ReifiedPromotionOutcome::Rejected`] without mutating their rows.
    ///
    /// Cross-constraint propagation failures during batch commit leave `self`
    /// unchanged and return [`InfeasibleDetected::PromotionPropagation`] in the
    /// outer [`crate::Result`].
    pub fn reify_and_promote_sos1_big_m(
        &mut self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> crate::Result<ReifiedSos1BigMPromotion> {
        self.plan_reify_and_promote_sos1_big_m(request, atol)
            .apply()
    }

    #[allow(clippy::too_many_arguments)]
    fn validate_reified_sos1_fixed_member_link(
        &self,
        id: ConstraintID,
        member: VariableID,
        fixed_value: f64,
        selector: VariableID,
        selector_bound: Bound,
        side: Sos1LinkSide,
        atol: ATol,
    ) -> crate::Result<(bool, bool)> {
        let side_name = side.name();
        let actual = self.active_constraints().get(&id).ok_or_else(|| {
            crate::error!(
                { ?id, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} is not active"
            )
        })?;
        if actual.equality != Equality::LessThanOrEqualToZero {
            crate::bail!(
                { ?id, side = side_name, equality = ?actual.equality },
                "Claimed SOS1 {side_name} link constraint {id:?} is not a less-than-or-equal-to-zero row"
            );
        }
        let actual_linear = actual.function().as_linear().ok_or_else(|| {
            crate::error!(
                { ?id, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} is not linear"
            )
        })?;
        let Some(selector_coeff) = actual_linear.get(&LinearMonomial::Variable(selector)) else {
            crate::bail!(
                { ?id, ?member, ?selector, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} is missing selector {selector:?}"
            );
        };
        let selector_coefficient = selector_coeff.into_inner();
        if selector_coefficient >= 0.0 {
            crate::bail!(
                { ?id, ?selector, selector_coefficient, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} must have a negative selector coefficient"
            );
        }

        let member_coefficient = if fixed_value == 0.0 {
            match side {
                Sos1LinkSide::Upper => 1.0,
                Sos1LinkSide::Lower => -1.0,
            }
        } else {
            let Some(constant_coeff) = actual_linear.get(&LinearMonomial::Constant) else {
                crate::bail!(
                    { ?id, ?member, fixed_value, side = side_name },
                    "Claimed SOS1 {side_name} link constraint {id:?} is missing the substituted constant for fixed member {member:?}"
                );
            };
            let c = constant_coeff.into_inner();
            let base = c / fixed_value;
            let Some(recovered_a) =
                [base, base.next_down(), base.next_up()]
                    .into_iter()
                    .find(|&candidate| {
                        candidate.is_finite() && candidate != 0.0 && candidate * fixed_value == c
                    })
            else {
                crate::bail!(
                    { ?id, ?member, fixed_value, constant = c, side = side_name },
                    "Claimed SOS1 {side_name} link constraint {id:?} constant cannot arise from substituting fixed member {member:?}"
                );
            };
            if !side.member_coefficient_has_expected_sign(recovered_a) {
                crate::bail!(
                    { ?id, ?member, member_coefficient = recovered_a, side = side_name },
                    "Claimed SOS1 {side_name} link constraint {id:?} has the wrong member-coefficient sign"
                );
            }
            recovered_a
        };

        let scale = member_coefficient.abs();
        let big_m = -selector_coefficient / scale;
        if !big_m.is_finite() || big_m <= 0.0 {
            crate::bail!(
                { ?id, member_coefficient, selector_coefficient, big_m, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} does not have a finite positive Big-M after normalization"
            );
        }

        // Build the canonical unsubstituted link `a * member + b * selector <= 0`,
        // substitute `member := fixed_value`, and compare exact linear rows.
        let mut expected =
            canonical_sos1_link(member, selector, member_coefficient, selector_coefficient)?;
        expected.partial_evaluate(
            &crate::v1::State::from_iter([(member.into_inner(), fixed_value)]),
            atol,
        )?;
        if !same_linear_constraint(actual, &expected) {
            crate::bail!(
                { ?id, ?member, ?selector, side = side_name },
                "Claimed SOS1 {side_name} link constraint {id:?} does not match the canonical substituted link"
            );
        }

        let constant = actual_linear
            .get(&LinearMonomial::Constant)
            .map_or(0.0, |c| c.into_inner());
        for selector_value in [0.0, 1.0] {
            let residual = constant + selector_coefficient * selector_value;
            if !residual.is_finite() {
                crate::bail!(
                    { ?id, ?member, fixed_value, selector_value, residual, side = side_name },
                    "Claimed SOS1 {side_name} link constraint {id:?} has a non-finite residual"
                );
            }
        }

        let rational = |value: f64| {
            num::BigRational::from_float(value).expect("link coefficients and tolerance are finite")
        };
        let holds_at_zero = rational(constant) <= rational(*atol);
        let min_residual =
            rational(constant) + rational(selector_coefficient) * rational(selector_bound.upper());
        Ok((holds_at_zero, min_residual > rational(*atol)))
    }

    fn unfixed_sos1_member_can_have_zero_selector(
        &self,
        member: VariableID,
        claim: ResolvedSos1BigMSelectorClaim,
        tightened_bounds: &Bounds,
        atol: ATol,
    ) -> crate::Result<bool> {
        let orig_dv = &self.decision_variables()[&member];
        let mut tightened_dv = orig_dv.clone();
        if let Some(&b) = tightened_bounds.get(&member) {
            tightened_dv.clip_bound_exact(member, b)?;
        }
        match claim {
            ResolvedSos1BigMSelectorClaim::Reused => Ok(tightened_dv
                .check_value_consistency(member, 0.0, atol)
                .is_ok()),
            ResolvedSos1BigMSelectorClaim::Fresh {
                selector,
                upper_link,
                lower_link,
            } => {
                if self.decision_variables()[&selector].bound().lower() > 0.0 {
                    return Ok(false);
                }
                if tightened_dv
                    .check_value_consistency(member, 0.0, atol)
                    .is_ok()
                {
                    return Ok(true);
                }
                // `0.0` is outside `member`'s domain even within `atol`. Check
                // whether the closest domain-consistent value to `0.0` still
                // satisfies the supplied links at `selector = 0` within `atol`.
                let orig_bound = orig_dv.bound();
                let m_near = match orig_dv.kind() {
                    Kind::Continuous => {
                        if orig_bound.lower() > 0.0 {
                            orig_bound.lower() - *atol
                        } else {
                            orig_bound.upper() + *atol
                        }
                    }
                    _ => {
                        if orig_bound.lower() > 0.0 {
                            orig_bound.lower()
                        } else {
                            orig_bound.upper()
                        }
                    }
                };
                let rat =
                    |v: f64| num::BigRational::from_float(v).expect("finite link data and atol");
                for (id, side) in [
                    (upper_link, Sos1LinkSide::Upper),
                    (lower_link, Sos1LinkSide::Lower),
                ] {
                    let Some(id) = id else { continue };
                    let (a, _) = self.sos1_link_coefficients(id, member, selector, side)?;
                    if rat(a) * rat(m_near) > rat(*atol) {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
        }
    }

    /// Pure per-request SOS1 reification against `self`'s rows, bounds, and
    /// fixed decision-variable values. Performs no mutation.
    fn reify_sos1_big_m_candidate(
        &self,
        cardinality_constraint: ConstraintID,
        selector_claims: &BTreeMap<VariableID, Sos1BigMSelectorClaim>,
        usage: &super::analysis::DecisionVariableUsage<'_>,
        atol: ATol,
    ) -> crate::Result<Sos1ReificationDecision> {
        if selector_claims.is_empty() {
            crate::bail!("SOS1 Big-M promotion request must contain at least one member");
        }

        let resolved_claims = self.resolve_sos1_big_m_selector_claims(
            cardinality_constraint,
            selector_claims,
            usage,
        )?;

        let touches_fixed_member = resolved_claims
            .keys()
            .any(|m| self.fixed_decision_variable_values().contains_key(m));
        if !touches_fixed_member {
            let candidate = self.build_resolved_sos1_big_m_candidate(
                cardinality_constraint,
                &resolved_claims,
                usage,
            )?;
            return Ok(Sos1ReificationDecision::Promotable(
                PromotableSos1Reification::Active {
                    tightened_bounds: candidate.tightened_bounds,
                    fresh_selectors: candidate.fresh_selectors,
                    fixed_zero_selectors: BTreeSet::new(),
                    relaxed_constraint_ids: candidate.relaxed_constraint_ids,
                    sos1_constraint: candidate.sos1_constraint,
                },
            ));
        }

        let tightened_bounds = self.prepare_sos1_link_bounds(&resolved_claims, true)?;

        let mut unfixed_members = VariableIDSet::new();
        let mut fresh_selectors = BTreeMap::new();
        let mut fresh_selector_ids = VariableIDSet::new();
        let mut fixed_zero_selectors = BTreeSet::new();
        let mut forced_one_fresh_selectors = Vec::new();
        let mut relaxed_constraint_ids = BTreeSet::new();
        let mut fixed_reused_state = crate::v1::State::default();
        let mut any_link_infeasible = false;
        let mut has_scaled_zero_nonzero_member = false;

        for (&member, &claim) in &resolved_claims {
            let variable = self.decision_variables().get(&member).ok_or_else(|| {
                crate::error!(
                    { ?member },
                    "SOS1 Big-M promotion member {member:?} is not registered"
                )
            })?;
            let fixed_value = self.fixed_decision_variable_values().get(&member).copied();
            let bound = tightened_bounds
                .get(&member)
                .copied()
                .unwrap_or(variable.bound());
            if fixed_value.is_none() && !bound.is_finite() {
                crate::bail!(
                    { ?member, ?bound },
                    "SOS1 Big-M promotion member {member:?} does not have finite bounds"
                );
            }
            if matches!(variable.kind(), Kind::SemiContinuous | Kind::SemiInteger) {
                crate::bail!(
                    { ?member, kind = ?variable.kind() },
                    "SOS1 Big-M promotion member {member:?} has an unsupported semi-variable kind"
                );
            }
            if self.decision_variable_dependency.get(&member).is_some() {
                crate::bail!(
                    { ?member },
                    "SOS1 Big-M promotion member {member:?} is a dependency target"
                );
            }

            match fixed_value {
                None => {
                    self.validate_unfixed_sos1_member(
                        member,
                        variable,
                        claim,
                        &tightened_bounds,
                        &mut fresh_selectors,
                        &mut fresh_selector_ids,
                        &mut relaxed_constraint_ids,
                    )?;
                    unfixed_members.insert(member);
                }
                Some(value) => match claim {
                    ResolvedSos1BigMSelectorClaim::Reused => {
                        if variable.kind() != Kind::Binary {
                            crate::bail!(
                                { ?member, kind = ?variable.kind(), ?bound },
                                "Reused SOS1 selector {member:?} is not binary"
                            );
                        }
                        if variable
                            .check_value_consistency(member, value, atol)
                            .is_err()
                        {
                            crate::bail!(
                                { ?member, value },
                                "Fixed reused SOS1 selector {member:?} must have binary value 0 or 1, got {value}"
                            );
                        }
                        fixed_reused_state
                            .entries
                            .insert(member.into_inner(), value);
                    }
                    ResolvedSos1BigMSelectorClaim::Fresh {
                        selector,
                        upper_link,
                        lower_link,
                    } => {
                        if variable.kind() == Kind::Binary {
                            crate::bail!(
                                { ?member, ?bound },
                                "Binary SOS1 member {member:?} must be reused"
                            );
                        }
                        fresh_selector_ids.insert(selector);
                        let selector_variable = &self.decision_variables()[&selector];

                        let mut member_holds_at_y0 = true;
                        let mut member_link_infeasible = false;
                        for (actual_id, side) in [
                            (upper_link, Sos1LinkSide::Upper),
                            (lower_link, Sos1LinkSide::Lower),
                        ] {
                            let side_name = side.name();
                            match actual_id {
                                None if !side.is_required(variable.bound()) => {}
                                None => crate::bail!(
                                    { ?member, ?selector, side = side_name },
                                    "SOS1 member {member:?} is missing its required {side_name} link"
                                ),
                                Some(id) => {
                                    if !relaxed_constraint_ids.insert(id) {
                                        crate::bail!(
                                            { ?member, ?selector, ?id, side = side_name },
                                            "Regular constraint {id:?} is claimed for more than one SOS1 formulation role"
                                        );
                                    }
                                    let (holds_at_y0, link_infeasible) = self
                                        .validate_reified_sos1_fixed_member_link(
                                            id,
                                            member,
                                            value,
                                            selector,
                                            selector_variable.bound(),
                                            side,
                                            atol,
                                        )?;
                                    member_holds_at_y0 &= holds_at_y0;
                                    member_link_infeasible |= link_infeasible;
                                }
                            }
                        }

                        let orig_can_be_zero =
                            variable.bound().lower() <= 0.0 && variable.bound().upper() >= 0.0;
                        if orig_can_be_zero && selector_variable.bound().lower() > 0.0 {
                            crate::bail!(
                                { ?member, ?selector, value, selector_bound = ?selector_variable.bound() },
                                "Fresh SOS1 selector {selector:?} cannot represent the member's canonical nonzero indicator"
                            );
                        }

                        any_link_infeasible |= member_link_infeasible;
                        if member_holds_at_y0 && selector_variable.bound().lower() == 0.0 {
                            if !atol.approx_is_zero(value) {
                                has_scaled_zero_nonzero_member = true;
                            }
                            fixed_zero_selectors.insert(selector);
                        } else {
                            forced_one_fresh_selectors.push(selector);
                        }
                    }
                },
            }
        }

        if !relaxed_constraint_ids.insert(cardinality_constraint) {
            crate::bail!(
                { ?cardinality_constraint },
                "SOS1 cardinality constraint is also claimed as a member link"
            );
        }
        let selector_ids = resolved_claims.iter().map(|(&member, claim)| match claim {
            ResolvedSos1BigMSelectorClaim::Reused => member,
            ResolvedSos1BigMSelectorClaim::Fresh { selector, .. } => *selector,
        });
        let mut expected_cardinality = canonical_sos1_big_m_cardinality(selector_ids)?;
        if !fixed_reused_state.entries.is_empty() {
            expected_cardinality.partial_evaluate(&fixed_reused_state, atol)?;
        }
        self.ensure_exact_sos1_formulation_row(
            cardinality_constraint,
            &expected_cardinality,
            "cardinality",
        )?;

        self.ensure_variables_isolated_for_sos1_promotion(
            usage,
            &fresh_selector_ids,
            &relaxed_constraint_ids,
        )?;

        if any_link_infeasible {
            return Ok(Sos1ReificationDecision::Infeasible(
                InfeasibleDetected::sos1_fixed_values(cardinality_constraint),
            ));
        }

        let rat = |v: f64| num::BigRational::from_float(v).expect("finite row data and atol");
        let d_card = expected_cardinality
            .function()
            .as_linear()
            .and_then(|lin| lin.get(&LinearMonomial::Constant))
            .map_or(0.0, |c| c.into_inner());
        let fixed_forced_sum = rat(d_card) + rat(forced_one_fresh_selectors.len() as f64);

        let mut unfixed_forced_one_count = 0_usize;
        for &m in &unfixed_members {
            if !self.unfixed_sos1_member_can_have_zero_selector(
                m,
                resolved_claims[&m],
                &tightened_bounds,
                atol,
            )? {
                unfixed_forced_one_count += 1;
            }
        }
        if fixed_forced_sum.clone() + rat(unfixed_forced_one_count as f64) > rat(*atol) {
            return Ok(Sos1ReificationDecision::Infeasible(
                InfeasibleDetected::sos1_fixed_values(cardinality_constraint),
            ));
        }

        if *atol >= 1.0 {
            crate::bail!(
                { ?cardinality_constraint, atol = *atol },
                "Cannot reify SOS1 cardinality constraint {cardinality_constraint:?} with fixed members at atol={} >= 1",
                *atol
            );
        }
        if has_scaled_zero_nonzero_member {
            crate::bail!(
                { ?cardinality_constraint, atol = *atol },
                "Substituted SOS1 Big-M link is scaled below tolerance for a nonzero fixed member; cannot promote to unscaled SOS1 at atol={}",
                *atol
            );
        }

        let resolved_members: VariableIDSet = resolved_claims.keys().copied().collect();
        if fixed_forced_sum + rat(1.0) > rat(*atol) {
            for &m in &unfixed_members {
                let mut dv = self.decision_variables()[&m].clone();
                if let Some(&b) = tightened_bounds.get(&m) {
                    dv.clip_bound_exact(m, b)?;
                }
                if dv.check_value_consistency(m, 0.0, atol).is_err() {
                    crate::bail!(
                        { ?cardinality_constraint, ?m, atol = *atol },
                        "Substituted SOS1 Big-M link for {m:?} is scaled below tolerance and does not force 0 at atol={}",
                        *atol
                    );
                }
            }
            let derived_member_fixings = unfixed_members.into_iter().map(|m| (m, 0.0)).collect();
            let mut derived_selector_fixings = BTreeMap::new();
            for sel in fixed_zero_selectors {
                derived_selector_fixings.insert(sel, 0.0);
            }
            for &sel in fresh_selectors.keys() {
                derived_selector_fixings.insert(sel, 0.0);
            }
            for sel in forced_one_fresh_selectors {
                derived_selector_fixings.insert(sel, 1.0);
            }
            let inactive_sos1_constraint = Sos1Constraint::new(resolved_members)?;
            return Ok(Sos1ReificationDecision::Promotable(
                PromotableSos1Reification::Consumed {
                    tightened_bounds,
                    derived_member_fixings,
                    derived_selector_fixings,
                    relaxed_constraint_ids,
                    inactive_sos1_constraint,
                },
            ));
        }

        if unfixed_members.is_empty() {
            let derived_selector_fixings = fixed_zero_selectors
                .into_iter()
                .map(|sel| (sel, 0.0))
                .collect();
            let inactive_sos1_constraint = Sos1Constraint::new(resolved_members)?;
            return Ok(Sos1ReificationDecision::Promotable(
                PromotableSos1Reification::Consumed {
                    tightened_bounds,
                    derived_member_fixings: BTreeMap::new(),
                    derived_selector_fixings,
                    relaxed_constraint_ids,
                    inactive_sos1_constraint,
                },
            ));
        }

        let sos1_constraint = Sos1Constraint::new(unfixed_members)?;
        Ok(Sos1ReificationDecision::Promotable(
            PromotableSos1Reification::Active {
                tightened_bounds,
                fresh_selectors,
                fixed_zero_selectors,
                relaxed_constraint_ids,
                sos1_constraint,
            },
        ))
    }
}

fn same_linear_constraint(actual: &Constraint, expected: &Constraint) -> bool {
    if actual.equality != Equality::LessThanOrEqualToZero
        || expected.equality != Equality::LessThanOrEqualToZero
    {
        return false;
    }
    let Some(actual) = actual.function().as_linear() else {
        return false;
    };
    let Some(expected) = expected.function().as_linear() else {
        return false;
    };
    actual.as_ref() == expected.as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        coeff, linear, quadratic, ATol, AcyclicAssignments, DecisionVariable, DecisionVariableRole,
        Evaluate, Function, InactiveConstraintMetadata, IndicatorConstraint, ModelingLabel,
        NamedFunction, OneHotConstraint, Sense,
    };
    use crate::{EvaluatedConstraintBehavior, SampledConstraintBehavior};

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
        let (instance, request) = mixed_instance();
        let build = || {
            instance
                .build_sos1_big_m_promotion_candidate(
                    cardinality_row_id(),
                    &request[&cardinality_row_id()],
                    &instance.decision_variable_usage(),
                )
                .unwrap()
        };
        // Isolate reconciliation from candidate validation: current selector
        // isolation already rejects duplicate formulations with distinct
        // cardinality rows. This directly guards the aggregate row invariant
        // even if candidate validation is extended in the future.
        let mut first = build();
        first.relaxed_constraint_ids = BTreeSet::from([ConstraintID::from(1)]);
        let mut middle = build();
        middle.relaxed_constraint_ids =
            BTreeSet::from([ConstraintID::from(1), ConstraintID::from(2)]);
        let mut last = build();
        last.relaxed_constraint_ids = BTreeSet::from([ConstraintID::from(2)]);
        let candidates = BTreeMap::from([
            (ConstraintID::from(10), Ok(first)),
            (ConstraintID::from(20), Ok(middle)),
            (ConstraintID::from(30), Ok(last)),
            (ConstraintID::from(40), Ok(build())),
            (ConstraintID::from(50), Err(crate::error!("invalid claim"))),
        ]);

        assert_eq!(
            find_sos1_big_m_promotion_conflicts(&candidates, |c| Some(&c.relaxed_constraint_ids)),
            BTreeMap::from([
                (
                    ConstraintID::from(10),
                    BTreeSet::from([ConstraintID::from(1)])
                ),
                (
                    ConstraintID::from(20),
                    BTreeSet::from([ConstraintID::from(1), ConstraintID::from(2)])
                ),
                (
                    ConstraintID::from(30),
                    BTreeSet::from([ConstraintID::from(2)])
                ),
            ])
        );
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

    fn test_inactive_metadata() -> InactiveConstraintMetadata {
        InactiveConstraintMetadata {
            skip_feasibility_check: false,
            reason: "test".to_string(),
            parameters: Default::default(),
        }
    }

    #[test]
    fn fresh_if_isolated_promotes_isolated_selector_as_fresh() {
        let member = integer(0.0, 10.0);
        let constraints = BTreeMap::from([
            (upper_row_id(), upper_link(1.0, 4.0)),
            (
                cardinality_row_id(),
                canonical_sos1_big_m_cardinality([selector_id()]).unwrap(),
            ),
        ]);
        let base = Instance::builder()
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
                Sos1BigMSelectorClaim::FreshIfIsolated {
                    selector: selector_id(),
                    upper_link: Some(upper_row_id()),
                    lower_link: None,
                },
            )]),
        )]);

        let mut native = base.clone();
        let sos1_id = promote_one(&mut native, &request).unwrap();
        assert_eq!(
            native.active_sos1_constraints()[&sos1_id].variables,
            VariableIDSet::from([member_integer_id()])
        );
        assert_eq!(
            native.decision_variable_role(selector_id()),
            Some(DecisionVariableRole::Dependent)
        );
        assert!(native.active_constraints().is_empty());
        assert_eq!(
            native.decision_variables()[&member_integer_id()].bound(),
            Bound::new(0.0, 4.0).unwrap()
        );

        let mut v1_instance = base;
        let hints = v1_instance
            .plan_promote_sos1_big_m(&request)
            .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
            .unwrap();
        assert_eq!(hints.sos1_constraints.len(), 1);
        let hint = &hints.sos1_constraints[0];
        assert_eq!(hint.binary_constraint_id, cardinality_row_id().into_inner());
        assert_eq!(
            hint.decision_variables,
            vec![member_integer_id().into_inner()]
        );
        assert_eq!(hint.big_m_constraint_ids, vec![upper_row_id().into_inner()]);
        assert_eq!(
            v1_instance.decision_variables()[&member_integer_id()].bound(),
            Bound::new(0.0, 4.0).unwrap()
        );
    }

    #[test]
    fn fresh_if_isolated_promotes_selector_used_in_another_row_as_reused() {
        let fixing_row_id = ConstraintID::from(150);
        let fixing_row = Constraint::equal_to_zero(Function::from(
            (linear!(selector_id().into_inner()) + coeff!(-1.0)).unwrap(),
        ));
        let constraints = BTreeMap::from([
            (upper_row_id(), upper_link(1.0, 4.0)),
            (
                cardinality_row_id(),
                canonical_sos1_big_m_cardinality([selector_id()]).unwrap(),
            ),
            (fixing_row_id, fixing_row),
        ]);
        let base = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (member_integer_id(), integer(0.0, 10.0)),
                (selector_id(), DecisionVariable::binary()),
            ]))
            .active_constraints(constraints)
            .build()
            .unwrap();
        let request = BTreeMap::from([(
            cardinality_row_id(),
            BTreeMap::from([(
                member_integer_id(),
                Sos1BigMSelectorClaim::FreshIfIsolated {
                    selector: selector_id(),
                    upper_link: Some(upper_row_id()),
                    lower_link: None,
                },
            )]),
        )]);

        let mut native = base.clone();
        let sos1_id = promote_one(&mut native, &request).unwrap();
        assert_eq!(
            native.active_sos1_constraints()[&sos1_id].variables,
            VariableIDSet::from([selector_id()])
        );
        assert_eq!(
            native.decision_variable_role(selector_id()),
            Some(DecisionVariableRole::Active)
        );
        assert!(native.decision_variable_dependency().is_empty());
        assert_eq!(
            native
                .active_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([upper_row_id(), fixing_row_id])
        );
        assert_eq!(
            native
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([cardinality_row_id()])
        );
        assert_eq!(
            native.decision_variables()[&member_integer_id()].bound(),
            Bound::new(0.0, 10.0).unwrap()
        );

        let mut v1_instance = base;
        let hints = v1_instance
            .plan_promote_sos1_big_m(&request)
            .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
            .unwrap();
        assert_eq!(hints.sos1_constraints.len(), 1);
        let hint = &hints.sos1_constraints[0];
        assert_eq!(hint.binary_constraint_id, cardinality_row_id().into_inner());
        assert_eq!(hint.decision_variables, vec![selector_id().into_inner()]);
        assert!(hint.big_m_constraint_ids.is_empty());
        assert_eq!(
            v1_instance.decision_variables()[&member_integer_id()].bound(),
            Bound::new(0.0, 10.0).unwrap()
        );
    }

    #[test]
    fn fresh_if_isolated_handles_mixed_isolated_and_non_isolated_selectors() {
        let m1 = VariableID::from(1);
        let m2 = VariableID::from(2);
        let s1 = VariableID::from(11);
        let s2 = VariableID::from(12);
        let link1 = ConstraintID::from(101);
        let link2 = ConstraintID::from(102);
        let fixing2 = ConstraintID::from(103);
        let card = ConstraintID::from(100);

        let base = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (m1, integer(0.0, 10.0)),
                (m2, integer(0.0, 10.0)),
                (s1, DecisionVariable::binary()),
                (s2, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([
                (link1, two_term_link_for(m1, s1, 1.0, -4.0)),
                (link2, two_term_link_for(m2, s2, 1.0, -5.0)),
                (
                    fixing2,
                    Constraint::equal_to_zero(Function::from(
                        (linear!(s2.into_inner()) + coeff!(-1.0)).unwrap(),
                    )),
                ),
                (card, canonical_sos1_big_m_cardinality([s1, s2]).unwrap()),
            ]))
            .build()
            .unwrap();
        let request = BTreeMap::from([(
            card,
            BTreeMap::from([
                (
                    m1,
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: s1,
                        upper_link: Some(link1),
                        lower_link: None,
                    },
                ),
                (
                    m2,
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: s2,
                        upper_link: Some(link2),
                        lower_link: None,
                    },
                ),
            ]),
        )]);

        let mut native = base.clone();
        let sos1_id = promote_one(&mut native, &request).unwrap();
        assert_eq!(
            native.active_sos1_constraints()[&sos1_id].variables,
            VariableIDSet::from([m1, s2])
        );
        assert_eq!(
            native.decision_variable_role(s1),
            Some(DecisionVariableRole::Dependent)
        );
        assert_eq!(
            native.decision_variable_role(s2),
            Some(DecisionVariableRole::Active)
        );
        assert_eq!(
            native
                .active_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([link2, fixing2])
        );
        assert_eq!(
            native
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([card, link1])
        );
        assert_eq!(
            native.decision_variables()[&m1].bound(),
            Bound::new(0.0, 4.0).unwrap()
        );
        assert_eq!(
            native.decision_variables()[&m2].bound(),
            Bound::new(0.0, 10.0).unwrap()
        );

        let mut v1_instance = base;
        let hints = v1_instance
            .plan_promote_sos1_big_m(&request)
            .apply_bound_tightening_and_convert_to_v1_hints_if_fully_valid()
            .unwrap();
        assert_eq!(hints.sos1_constraints.len(), 1);
        let hint = &hints.sos1_constraints[0];
        assert_eq!(hint.binary_constraint_id, card.into_inner());
        assert_eq!(
            hint.decision_variables,
            vec![m1.into_inner(), s2.into_inner()]
        );
        assert_eq!(hint.big_m_constraint_ids, vec![link1.into_inner()]);
        assert_eq!(
            v1_instance.decision_variables()[&m1].bound(),
            Bound::new(0.0, 4.0).unwrap()
        );
        assert_eq!(
            v1_instance.decision_variables()[&m2].bound(),
            Bound::new(0.0, 10.0).unwrap()
        );
    }

    #[test]
    fn fresh_if_isolated_rejects_duplicate_resolved_members_and_non_binary_fallback() {
        let m1 = VariableID::from(1);
        let m2 = VariableID::from(2);
        let s = VariableID::from(11);
        let link1 = ConstraintID::from(101);
        let link2 = ConstraintID::from(102);
        let fixing = ConstraintID::from(103);
        let card = ConstraintID::from(100);

        let duplicate_instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (m1, integer(0.0, 5.0)),
                (m2, integer(0.0, 5.0)),
                (s, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([
                (link1, two_term_link_for(m1, s, 1.0, -5.0)),
                (link2, two_term_link_for(m2, s, 1.0, -5.0)),
                (
                    fixing,
                    Constraint::equal_to_zero(Function::from(
                        (linear!(s.into_inner()) + coeff!(-1.0)).unwrap(),
                    )),
                ),
                (card, canonical_sos1_big_m_cardinality([s]).unwrap()),
            ]))
            .build()
            .unwrap();
        let duplicate_request = BTreeMap::from([(
            card,
            BTreeMap::from([
                (
                    m1,
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: s,
                        upper_link: Some(link1),
                        lower_link: None,
                    },
                ),
                (s, Sos1BigMSelectorClaim::Reused),
            ]),
        )]);
        assert_atomic_rejection(
            duplicate_instance,
            &duplicate_request,
            "claimed more than once",
        );

        let non_binary_instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (m1, integer(0.0, 5.0)),
                (s, integer(0.0, 1.0)),
            ]))
            .active_constraints(BTreeMap::from([
                (link1, two_term_link_for(m1, s, 1.0, -5.0)),
                (
                    fixing,
                    Constraint::equal_to_zero(Function::from(
                        (linear!(s.into_inner()) + coeff!(-1.0)).unwrap(),
                    )),
                ),
                (card, canonical_sos1_big_m_cardinality([s]).unwrap()),
            ]))
            .build()
            .unwrap();
        let non_binary_request = BTreeMap::from([(
            card,
            BTreeMap::from([(
                m1,
                Sos1BigMSelectorClaim::FreshIfIsolated {
                    selector: s,
                    upper_link: Some(link1),
                    lower_link: None,
                },
            )]),
        )]);
        assert_atomic_rejection(non_binary_instance, &non_binary_request, "is not binary");
    }

    #[test]
    fn fresh_if_isolated_allows_shared_selector_across_batch_candidates_as_reused() {
        let m1 = VariableID::from(1);
        let m2 = VariableID::from(2);
        let s_shared = VariableID::from(10);
        let s1 = VariableID::from(11);
        let s2 = VariableID::from(12);
        let link_shared = ConstraintID::from(101);
        let link1 = ConstraintID::from(102);
        let link2 = ConstraintID::from(103);
        let card1 = ConstraintID::from(100);
        let card2 = ConstraintID::from(200);

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (m1, integer(0.0, 5.0)),
                (m2, integer(0.0, 5.0)),
                (s_shared, DecisionVariable::binary()),
                (s1, DecisionVariable::binary()),
                (s2, DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([
                (link_shared, two_term_link_for(m1, s_shared, 1.0, -5.0)),
                (link1, two_term_link_for(m1, s1, 1.0, -5.0)),
                (link2, two_term_link_for(m2, s2, 1.0, -5.0)),
                (
                    card1,
                    canonical_sos1_big_m_cardinality([s_shared, s1]).unwrap(),
                ),
                (
                    card2,
                    canonical_sos1_big_m_cardinality([s_shared, s2]).unwrap(),
                ),
            ]))
            .build()
            .unwrap();
        let request = BTreeMap::from([
            (
                card1,
                BTreeMap::from([
                    (
                        m1,
                        Sos1BigMSelectorClaim::FreshIfIsolated {
                            selector: s1,
                            upper_link: Some(link1),
                            lower_link: None,
                        },
                    ),
                    (
                        m2,
                        Sos1BigMSelectorClaim::FreshIfIsolated {
                            selector: s_shared,
                            upper_link: Some(link_shared),
                            lower_link: None,
                        },
                    ),
                ]),
            ),
            (
                card2,
                BTreeMap::from([
                    (
                        m2,
                        Sos1BigMSelectorClaim::FreshIfIsolated {
                            selector: s2,
                            upper_link: Some(link2),
                            lower_link: None,
                        },
                    ),
                    (
                        m1,
                        Sos1BigMSelectorClaim::FreshIfIsolated {
                            selector: s_shared,
                            upper_link: Some(link_shared),
                            lower_link: None,
                        },
                    ),
                ]),
            ),
        ]);
        let outcomes = instance
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap();
        assert_eq!(
            instance.active_sos1_constraints()[outcomes[&card1].as_ref().unwrap()].variables,
            VariableIDSet::from([m1, s_shared])
        );
        assert_eq!(
            instance.active_sos1_constraints()[outcomes[&card2].as_ref().unwrap()].variables,
            VariableIDSet::from([m2, s_shared])
        );
        assert_eq!(
            instance
                .active_constraints()
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([link_shared])
        );
    }

    fn three_member_big_m_instance() -> Instance {
        let mut decision_variables = BTreeMap::new();
        let mut constraints = BTreeMap::new();
        for i in 1u64..=3 {
            let x = VariableID::from(i);
            let d = VariableID::from(10 + i);
            let link = ConstraintID::from(100 + i);
            decision_variables.insert(x, integer(0.0, 10.0));
            decision_variables.insert(d, DecisionVariable::binary());
            constraints.insert(link, two_term_link_for(x, d, 1.0, -10.0));
        }
        constraints.insert(
            ConstraintID::from(100),
            canonical_sos1_big_m_cardinality([11, 12, 13].map(VariableID::from)).unwrap(),
        );
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(
                ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
            ))
            .decision_variables(decision_variables)
            .active_constraints(constraints)
            .build()
            .unwrap()
    }

    fn three_member_big_m_request(fresh_if_isolated: bool) -> Sos1BigMPromotionRequest {
        let claims = (1u64..=3)
            .map(|i| {
                let claim = if fresh_if_isolated {
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: VariableID::from(10 + i),
                        upper_link: Some(ConstraintID::from(100 + i)),
                        lower_link: None,
                    }
                } else {
                    Sos1BigMSelectorClaim::Fresh {
                        selector: VariableID::from(10 + i),
                        upper_link: Some(ConstraintID::from(100 + i)),
                        lower_link: None,
                    }
                };
                (VariableID::from(i), claim)
            })
            .collect();
        BTreeMap::from([(ConstraintID::from(100), claims)])
    }

    #[test]
    fn reify_sos1_kory_example_fixed_selector_reuses_and_propagates() {
        // Brief example: SOS1(x0, x1, x2) with x_i <= 4 * d_i, d0 + d1 + d2 <= 1, d0 fixed to 1.
        // Matches prior-claim-kind-report.md §2.1 table exactly!
        let mut dvars = BTreeMap::new();
        for d in 0u64..3 {
            dvars.insert(VariableID::from(d), DecisionVariable::binary());
        }
        for x in 3u64..6 {
            dvars.insert(
                VariableID::from(x),
                DecisionVariable::new(
                    Kind::Continuous,
                    Bound::new(0.0, 4.0).unwrap(),
                    ATol::default(),
                )
                .unwrap(),
            );
        }
        let constraints = BTreeMap::from([
            (
                ConstraintID::from(0),
                two_term_link_for(3.into(), 0.into(), 1.0, -4.0),
            ),
            (
                ConstraintID::from(1),
                two_term_link_for(4.into(), 1.into(), 1.0, -4.0),
            ),
            (
                ConstraintID::from(2),
                two_term_link_for(5.into(), 2.into(), 1.0, -4.0),
            ),
            (
                ConstraintID::from(3),
                canonical_sos1_big_m_cardinality([0, 1, 2].map(VariableID::from)).unwrap(),
            ),
        ]);
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(
                ((linear!(3) + linear!(4)).unwrap() + linear!(5)).unwrap(),
            ))
            .decision_variables(dvars)
            .active_constraints(constraints)
            .build()
            .unwrap();

        instance
            .partial_evaluate(&crate::v1::State::from_iter([(0, 1.0)]), ATol::default())
            .unwrap();

        let request = BTreeMap::from([(
            ConstraintID::from(3),
            BTreeMap::from([
                (
                    VariableID::from(3),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: VariableID::from(0),
                        upper_link: Some(ConstraintID::from(0)),
                        lower_link: None,
                    },
                ),
                (
                    VariableID::from(4),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: VariableID::from(1),
                        upper_link: Some(ConstraintID::from(1)),
                        lower_link: None,
                    },
                ),
                (
                    VariableID::from(5),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: VariableID::from(2),
                        upper_link: Some(ConstraintID::from(2)),
                        lower_link: None,
                    },
                ),
            ]),
        )]);

        let outcomes = instance
            .reify_and_promote_sos1_big_m(&request, ATol::default())
            .unwrap();
        let sos1_id = outcomes[&ConstraintID::from(3)].promoted_id().unwrap();
        assert_eq!(sos1_id, Sos1ConstraintID::from(4));
        assert_eq!(
            instance.fixed_decision_variables(),
            BTreeMap::from([
                (VariableID::from(0), 1.0),
                (VariableID::from(1), 0.0),
                (VariableID::from(2), 0.0),
                (VariableID::from(4), 0.0),
                (VariableID::from(5), 0.0),
            ])
        );
        assert!(instance.dependent_decision_variable_ids().is_empty());
        assert_eq!(
            instance
                .active_constraints()
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![ConstraintID::from(0)]
        );
        assert!(instance.active_sos1_constraints().is_empty());
        assert_eq!(
            instance.inactive_sos1_constraints()[&sos1_id].0.variables,
            VariableIDSet::from([0.into(), 4.into(), 5.into()])
        );
        assert_eq!(
            instance
                .inactive_constraints()
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![
                ConstraintID::from(1),
                ConstraintID::from(2),
                ConstraintID::from(3)
            ]
        );
        assert_eq!(instance.objective(), &Function::from(linear!(3)));
    }

    #[test]
    fn reify_sos1_task3_matrix_binary_and_big_m_member_and_selector_fixings() {
        // 1. Binary SOS1 ({1, 2, 3} Reused)
        let binary_sos1_base = || {
            Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::from((linear!(2) + linear!(3)).unwrap()))
                .decision_variables(BTreeMap::from([
                    (1.into(), DecisionVariable::binary()),
                    (2.into(), DecisionVariable::binary()),
                    (3.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([(
                    100.into(),
                    canonical_sos1_big_m_cardinality([1, 2, 3].map(VariableID::from)).unwrap(),
                )]))
                .build()
                .unwrap()
        };
        let binary_req = BTreeMap::from([(
            ConstraintID::from(100),
            BTreeMap::from([
                (1.into(), Sos1BigMSelectorClaim::Reused),
                (2.into(), Sos1BigMSelectorClaim::Reused),
                (3.into(), Sos1BigMSelectorClaim::Reused),
            ]),
        )]);

        // Binary SOS1: x1 = 0 -> active SOS1({2, 3})
        {
            let mut inst = binary_sos1_base();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 0.0)]), ATol::default())
                .unwrap();
            let out = inst
                .reify_and_promote_sos1_big_m(&binary_req, ATol::default())
                .unwrap();
            let id = out[&100.into()].promoted_id().unwrap();
            assert_eq!(
                inst.active_sos1_constraints()[&id].variables,
                VariableIDSet::from([2.into(), 3.into()])
            );
        }
        // Binary SOS1: x1 = 1 -> consumed SOS1({1, 2, 3}), fixes x2 = 0, x3 = 0
        {
            let mut inst = binary_sos1_base();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();
            let out = inst
                .reify_and_promote_sos1_big_m(&binary_req, ATol::default())
                .unwrap();
            let id = out[&100.into()].promoted_id().unwrap();
            assert!(inst.active_sos1_constraints().is_empty());
            assert_eq!(
                inst.inactive_sos1_constraints()[&id].0.variables,
                VariableIDSet::from([1.into(), 2.into(), 3.into()])
            );
            assert_eq!(
                inst.fixed_decision_variables(),
                BTreeMap::from([(1.into(), 1.0), (2.into(), 0.0), (3.into(), 0.0)])
            );
            assert_eq!(inst.objective(), &Function::Zero);
        }
        // Binary SOS1: x1 = 1, x2 = 1 -> Infeasible(Sos1FixedValues)
        {
            let mut inst = binary_sos1_base();
            inst.partial_evaluate(
                &crate::v1::State::from_iter([(1, 1.0), (2, 1.0)]),
                ATol::default(),
            )
            .unwrap();
            let before = inst.clone();
            let out = inst
                .reify_and_promote_sos1_big_m(&binary_req, ATol::default())
                .unwrap();
            assert_eq!(
                out[&100.into()].infeasible(),
                Some(&InfeasibleDetected::Sos1FixedValues {
                    cardinality_constraint_id: 100.into()
                })
            );
            assert_eq!(inst, before);
        }

        // 2. Big-M SOS1 fixing member x1 = 0 or x1 = 3 (both Fresh and FreshIfIsolated succeed!)
        for fresh_if_isolated in [false, true] {
            let req = three_member_big_m_request(fresh_if_isolated);

            // x1 = 0 -> active SOS1({2, 3}), d1 fixed to 0, d2/d3 dependent.
            let mut inst0 = three_member_big_m_instance();
            inst0
                .partial_evaluate(&crate::v1::State::from_iter([(1, 0.0)]), ATol::default())
                .unwrap();
            let out0 = inst0
                .reify_and_promote_sos1_big_m(&req, ATol::default())
                .unwrap();
            let id0 = out0[&100.into()].promoted_id().unwrap();
            assert_eq!(
                inst0.active_sos1_constraints()[&id0].variables,
                VariableIDSet::from([2.into(), 3.into()])
            );
            assert!(inst0.active_constraints().is_empty());
            assert_eq!(inst0.fixed_decision_variable_value(11.into()), Some(0.0));
            assert_eq!(
                inst0.dependent_decision_variable_ids(),
                VariableIDSet::from([12.into(), 13.into()])
            );

            // x1 = 3 -> consumed SOS1({1, 2, 3}), fixes x2 = x3 = 0, d1 = 1, d2 = d3 = 0.
            let mut inst3 = three_member_big_m_instance();
            inst3
                .partial_evaluate(&crate::v1::State::from_iter([(1, 3.0)]), ATol::default())
                .unwrap();
            let out3 = inst3
                .reify_and_promote_sos1_big_m(&req, ATol::default())
                .unwrap();
            let id3 = out3[&100.into()].promoted_id().unwrap();
            assert!(inst3.active_sos1_constraints().is_empty());
            assert_eq!(
                inst3.inactive_sos1_constraints()[&id3].0.variables,
                VariableIDSet::from([1.into(), 2.into(), 3.into()])
            );
            assert_eq!(
                inst3.fixed_decision_variables(),
                BTreeMap::from([
                    (1.into(), 3.0),
                    (2.into(), 0.0),
                    (3.into(), 0.0),
                    (11.into(), 1.0),
                    (12.into(), 0.0),
                    (13.into(), 0.0),
                ])
            );
            assert_eq!(inst3.objective(), &Function::from(coeff!(3.0)));

            // x1 = 3, x2 = 4 -> Infeasible(Sos1FixedValues)
            let mut inst_inf = three_member_big_m_instance();
            inst_inf
                .partial_evaluate(
                    &crate::v1::State::from_iter([(1, 3.0), (2, 4.0)]),
                    ATol::default(),
                )
                .unwrap();
            let before = inst_inf.clone();
            let out_inf = inst_inf
                .reify_and_promote_sos1_big_m(&req, ATol::default())
                .unwrap();
            assert!(out_inf[&100.into()].is_infeasible());
            assert_eq!(inst_inf, before);
        }

        // 3. Big-M SOS1 fixing selector d1 = 0 or d1 = 1
        {
            let req_fii = three_member_big_m_request(true);
            let req_fresh = three_member_big_m_request(false);

            // Explicit Fresh rejects fixed selector d1 = 0.
            let mut inst_fresh = three_member_big_m_instance();
            inst_fresh
                .partial_evaluate(&crate::v1::State::from_iter([(11, 0.0)]), ATol::default())
                .unwrap();
            let out_fresh = inst_fresh
                .reify_and_promote_sos1_big_m(&req_fresh, ATol::default())
                .unwrap();
            assert!(out_fresh[&100.into()].is_rejected());

            // FreshIfIsolated with d1 = 0 -> active SOS1({2, 3}), link1 (x1 <= 0) stays active!
            let mut inst_d0 = three_member_big_m_instance();
            inst_d0
                .partial_evaluate(&crate::v1::State::from_iter([(11, 0.0)]), ATol::default())
                .unwrap();
            let out_d0 = inst_d0
                .reify_and_promote_sos1_big_m(&req_fii, ATol::default())
                .unwrap();
            let id_d0 = out_d0[&100.into()].promoted_id().unwrap();
            assert_eq!(
                inst_d0.active_sos1_constraints()[&id_d0].variables,
                VariableIDSet::from([2.into(), 3.into()])
            );
            assert_eq!(
                inst_d0
                    .active_constraints()
                    .keys()
                    .copied()
                    .collect::<Vec<_>>(),
                vec![ConstraintID::from(101)]
            );

            // FreshIfIsolated with d1 = 1 and x2 = 4 -> mixed Reused(d1=1) + Fresh(x2=4) -> Infeasible!
            let mut inst_mix_inf = three_member_big_m_instance();
            inst_mix_inf
                .partial_evaluate(
                    &crate::v1::State::from_iter([(11, 1.0), (2, 4.0)]),
                    ATol::default(),
                )
                .unwrap();
            let out_mix = inst_mix_inf
                .reify_and_promote_sos1_big_m(&req_fii, ATol::default())
                .unwrap();
            assert!(out_mix[&100.into()].is_infeasible());
        }
    }

    #[test]
    fn reify_sos1_respects_atol_margin_and_rejects_invalid_formulations() {
        let coarse = ATol::new(1e-6).unwrap();

        // 1. Sub-tolerance continuous member z = 5e-7 with M = 2e-7 (c + b = 3e-7 <= 1e-6):
        //    Accepted at coarse ATol (1e-6), Infeasible at ATol::zero()!
        let make_margin_instance = || {
            let z = DecisionVariable::new(
                Kind::Continuous,
                Bound::new(0.0, 10.0).unwrap(),
                ATol::default(),
            )
            .unwrap();
            let w = DecisionVariable::new(
                Kind::Continuous,
                Bound::new(0.0, 10.0).unwrap(),
                ATol::default(),
            )
            .unwrap();
            Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), z),
                    (2.into(), w),
                    (11.into(), DecisionVariable::binary()),
                    (12.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        101.into(),
                        two_term_link_for(1.into(), 11.into(), 1.0, -2e-7),
                    ),
                    (
                        102.into(),
                        two_term_link_for(2.into(), 12.into(), 1.0, -10.0),
                    ),
                    (
                        100.into(),
                        canonical_sos1_big_m_cardinality([11, 12].map(VariableID::from)).unwrap(),
                    ),
                ]))
                .build()
                .unwrap()
        };
        let margin_req = BTreeMap::from([(
            ConstraintID::from(100),
            BTreeMap::from([
                (
                    1.into(),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: 11.into(),
                        upper_link: Some(101.into()),
                        lower_link: None,
                    },
                ),
                (
                    2.into(),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: 12.into(),
                        upper_link: Some(102.into()),
                        lower_link: None,
                    },
                ),
            ]),
        )]);

        {
            let mut inst_coarse = make_margin_instance();
            inst_coarse
                .partial_evaluate(&crate::v1::State::from_iter([(1, 5e-7)]), coarse)
                .unwrap();
            let out = inst_coarse
                .reify_and_promote_sos1_big_m(&margin_req, coarse)
                .unwrap();
            let id = out[&100.into()].promoted_id().unwrap();
            assert_eq!(
                inst_coarse.active_sos1_constraints()[&id].variables,
                VariableIDSet::from([2.into()])
            );
            assert_eq!(
                inst_coarse.fixed_decision_variable_value(11.into()),
                Some(0.0)
            );
        }
        {
            let mut inst_boundary = make_margin_instance();
            let boundary = ATol::new(3e-7).unwrap();
            inst_boundary
                .partial_evaluate(&crate::v1::State::from_iter([(1, 5e-7)]), boundary)
                .unwrap();
            let out = inst_boundary
                .reify_and_promote_sos1_big_m(&margin_req, boundary)
                .unwrap();
            assert!(out[&100.into()].is_promoted());
        }
        {
            let mut inst_fine = make_margin_instance();
            let fine = ATol::new((3e-7_f64).next_down()).unwrap();
            inst_fine
                .partial_evaluate(&crate::v1::State::from_iter([(1, 5e-7)]), fine)
                .unwrap();
            let out = inst_fine
                .reify_and_promote_sos1_big_m(&margin_req, fine)
                .unwrap();
            assert!(out[&100.into()].is_infeasible());
        }

        // 2. Non-exact IEEE-754 scale recovery (a_orig = (1.0 / 49.0).next_up(), v = 49.0 -> c = 1.0)
        //    and negative fixed value with both upper & lower links!
        {
            let a_orig = (1.0_f64 / 49.0).next_up();
            assert_eq!(a_orig * 49.0, 1.0);
            assert_ne!((1.0_f64 / 49.0) * 49.0, 1.0);
            let m1 = DecisionVariable::new(
                Kind::Continuous,
                Bound::new(-50.0, 50.0).unwrap(),
                ATol::default(),
            )
            .unwrap();
            let mut inst = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), m1),
                    (2.into(), DecisionVariable::binary()),
                    (11.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        101.into(),
                        two_term_link_for(1.into(), 11.into(), a_orig, -2.0),
                    ),
                    (
                        102.into(),
                        two_term_link_for(1.into(), 11.into(), -a_orig, -2.0),
                    ),
                    (
                        100.into(),
                        canonical_sos1_big_m_cardinality([2, 11].map(VariableID::from)).unwrap(),
                    ),
                ]))
                .build()
                .unwrap();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 49.0)]), ATol::default())
                .unwrap();
            let req = BTreeMap::from([(
                100.into(),
                BTreeMap::from([
                    (2.into(), Sos1BigMSelectorClaim::Reused),
                    (
                        1.into(),
                        Sos1BigMSelectorClaim::FreshIfIsolated {
                            selector: 11.into(),
                            upper_link: Some(101.into()),
                            lower_link: Some(102.into()),
                        },
                    ),
                ]),
            )]);
            let out = inst
                .reify_and_promote_sos1_big_m(&req, ATol::default())
                .unwrap();
            assert!(out[&100.into()].is_promoted());
            assert_eq!(inst.fixed_decision_variable_value(2.into()), Some(0.0));
            assert_eq!(inst.fixed_decision_variable_value(11.into()), Some(1.0));
        }

        // 3. 2-cardinality row d1 + d2 + d3 - 2 <= 0 with x1 = 3, x2 = 4 -> Rejected, NOT Infeasible!
        {
            let mut inst = three_member_big_m_instance();
            let two_card = Constraint::less_than_or_equal_to_zero(Function::from(
                (((linear!(11) + linear!(12)).unwrap() + linear!(13)).unwrap() + coeff!(-2.0))
                    .unwrap(),
            ));
            inst.constraint_collection
                .replace_active_row(100.into(), two_card)
                .unwrap();
            inst.partial_evaluate(
                &crate::v1::State::from_iter([(1, 3.0), (2, 4.0)]),
                ATol::default(),
            )
            .unwrap();
            let out = inst
                .reify_and_promote_sos1_big_m(&three_member_big_m_request(true), ATol::default())
                .unwrap();
            assert!(out[&100.into()].is_rejected());
        }

        // 4. Forced-zero unfixed member whose tightened bound [2, 5] excludes 0 -> Infeasible!
        {
            let mut inst = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), DecisionVariable::binary()),
                    (2.into(), integer(2.0, 5.0)),
                    (12.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        102.into(),
                        two_term_link_for(2.into(), 12.into(), 1.0, -5.0),
                    ),
                    (
                        100.into(),
                        canonical_sos1_big_m_cardinality([1, 12].map(VariableID::from)).unwrap(),
                    ),
                ]))
                .build()
                .unwrap();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();
            let req = BTreeMap::from([(
                100.into(),
                BTreeMap::from([
                    (1.into(), Sos1BigMSelectorClaim::Reused),
                    (
                        2.into(),
                        Sos1BigMSelectorClaim::FreshIfIsolated {
                            selector: 12.into(),
                            upper_link: Some(102.into()),
                            lower_link: None,
                        },
                    ),
                ]),
            )]);
            let out = inst
                .reify_and_promote_sos1_big_m(&req, ATol::default())
                .unwrap();
            assert!(out[&100.into()].is_infeasible());
        }
    }

    /// Release-mode postcondition check: for every promoted SOS1 request, every
    /// fresh selector (explicit `Fresh`, or `FreshIfIsolated` whose Big-M links
    /// were deactivated as part of promotion) must end up `Fixed` or `Dependent`.
    fn assert_promoted_fresh_selectors_covered(
        inst: &Instance,
        request: &Sos1BigMPromotionRequest,
        outcomes: &ReifiedSos1BigMPromotion,
    ) {
        for (cid, outcome) in outcomes {
            if !outcome.is_promoted() {
                continue;
            }
            for (&member, &claim) in &request[cid] {
                let is_promoted_fresh_selector = match claim {
                    Sos1BigMSelectorClaim::Reused => None,
                    Sos1BigMSelectorClaim::Fresh { selector, .. } => Some(selector),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector,
                        upper_link,
                        lower_link,
                    } => {
                        let link_deactivated = match (upper_link, lower_link) {
                            (Some(id), _) | (None, Some(id)) => {
                                inst.inactive_constraints().contains_key(&id)
                            }
                            (None, None) => {
                                let sos1_id = outcome.promoted_id().unwrap();
                                let vars = inst
                                    .active_sos1_constraints()
                                    .get(&sos1_id)
                                    .or_else(|| {
                                        inst.inactive_sos1_constraints()
                                            .get(&sos1_id)
                                            .map(|(c, _)| c)
                                    })
                                    .map(|c| &c.variables)
                                    .unwrap();
                                !vars.contains(&selector)
                            }
                        };
                        link_deactivated.then_some(selector)
                    }
                };
                if let Some(selector) = is_promoted_fresh_selector {
                    let role = inst.decision_variable_role(selector);
                    assert!(
                        matches!(
                            role,
                            Some(DecisionVariableRole::Fixed | DecisionVariableRole::Dependent)
                        ),
                        "promoted SOS1 {cid:?} member {member:?} left fresh selector {selector:?} with role {role:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn reify_sos1_shared_member_across_batch_preserves_all_selector_dependencies() {
        // x4 integer in [-1, 2] shared across SOS1{x4} (selector y20) and SOS1{x1, x4} (selector y21).
        let build_shared = || {
            let inst = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), DecisionVariable::binary()),
                    (4.into(), integer(-1.0, 2.0)),
                    (20.into(), DecisionVariable::binary()),
                    (21.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        100.into(),
                        two_term_link_for(4.into(), 20.into(), 1.0, -2.0),
                    ),
                    (
                        101.into(),
                        two_term_link_for(4.into(), 20.into(), -1.0, -1.0),
                    ),
                    (
                        102.into(),
                        two_term_link_for(4.into(), 21.into(), 1.0, -2.0),
                    ),
                    (
                        103.into(),
                        two_term_link_for(4.into(), 21.into(), -1.0, -1.0),
                    ),
                    (
                        200.into(),
                        canonical_sos1_big_m_cardinality([20].map(VariableID::from)).unwrap(),
                    ),
                    (
                        201.into(),
                        canonical_sos1_big_m_cardinality([1, 21].map(VariableID::from)).unwrap(),
                    ),
                ]))
                .build()
                .unwrap();
            let req = BTreeMap::from([
                (
                    200.into(),
                    BTreeMap::from([(
                        4.into(),
                        Sos1BigMSelectorClaim::Fresh {
                            selector: 20.into(),
                            upper_link: Some(100.into()),
                            lower_link: Some(101.into()),
                        },
                    )]),
                ),
                (
                    201.into(),
                    BTreeMap::from([
                        (1.into(), Sos1BigMSelectorClaim::Reused),
                        (
                            4.into(),
                            Sos1BigMSelectorClaim::Fresh {
                                selector: 21.into(),
                                upper_link: Some(102.into()),
                                lower_link: Some(103.into()),
                            },
                        ),
                    ]),
                ),
            ]);
            (inst, req)
        };

        let atol = ATol::default();
        let (base, req) = build_shared();
        assert!(base
            .evaluate(
                &crate::v1::State::from_iter([(1, 0.0), (4, -1.0), (20, 1.0), (21, 1.0)]),
                atol
            )
            .unwrap()
            .feasible());

        let mut plain = base.clone();
        let plain_out = plain.promote_sos1_big_m(&req);

        let mut reified = base;
        let reified_out = reified.reify_and_promote_sos1_big_m(&req, atol).unwrap();

        assert_eq!(reified, plain);
        assert_eq!(
            plain_out
                .values()
                .map(|r| *r.as_ref().unwrap())
                .collect::<Vec<_>>(),
            reified_out
                .values()
                .map(|o| o.promoted_id().unwrap())
                .collect::<Vec<_>>()
        );
        assert_promoted_fresh_selectors_covered(&reified, &req, &reified_out);
        assert_eq!(
            reified.decision_variable_role(20.into()),
            Some(DecisionVariableRole::Dependent)
        );
        assert_eq!(
            reified.decision_variable_role(21.into()),
            Some(DecisionVariableRole::Dependent)
        );

        let sol = reified
            .evaluate(&crate::v1::State::from_iter([(1, 0.0), (4, -1.0)]), atol)
            .unwrap();
        assert!(sol.feasible());
        assert!(sol.feasible_relaxed());
        assert_eq!(sol.state().entries.get(&20), Some(&1.0));
        assert_eq!(sol.state().entries.get(&21), Some(&1.0));
    }

    #[test]
    fn reify_sos1_scaled_links_use_substituted_row_residual() {
        let cont = |l: f64, u: f64| {
            DecisionVariable::new(Kind::Continuous, Bound::new(l, u).unwrap(), ATol::default())
                .unwrap()
        };
        let make_scaled = |a: f64| {
            Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), cont(0.0, 10.0)),
                    (2.into(), cont(0.0, 10.0)),
                    (11.into(), DecisionVariable::binary()),
                    (12.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        101.into(),
                        two_term_link_for(1.into(), 11.into(), a, -a * 10.0),
                    ),
                    (
                        102.into(),
                        two_term_link_for(2.into(), 12.into(), 1.0, -10.0),
                    ),
                    (
                        100.into(),
                        canonical_sos1_big_m_cardinality([11, 12].map(VariableID::from)).unwrap(),
                    ),
                ]))
                .build()
                .unwrap()
        };
        let req = BTreeMap::from([(
            ConstraintID::from(100),
            BTreeMap::from([
                (
                    1.into(),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: 11.into(),
                        upper_link: Some(101.into()),
                        lower_link: None,
                    },
                ),
                (
                    2.into(),
                    Sos1BigMSelectorClaim::FreshIfIsolated {
                        selector: 12.into(),
                        upper_link: Some(102.into()),
                        lower_link: None,
                    },
                ),
            ]),
        )]);
        let atol = ATol::default();

        // 1. Large scale (1000x): x1 = 5e-7 gives substituted link 0.0005 - 10000*y1 <= 0,
        //    whose residual at y1 = 0 is 0.0005 > 1e-6, forcing y1 = 1, y2 = 0, x2 = 0.
        {
            let mut inst = make_scaled(1000.0);
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 5e-7)]), atol)
                .unwrap();
            assert!(!inst
                .evaluate(
                    &crate::v1::State::from_iter([(2, 5.0), (11, 0.0), (12, 1.0)]),
                    atol
                )
                .unwrap()
                .feasible());
            assert!(inst
                .evaluate(
                    &crate::v1::State::from_iter([(2, 0.0), (11, 1.0), (12, 0.0)]),
                    atol
                )
                .unwrap()
                .feasible());

            let out = inst.reify_and_promote_sos1_big_m(&req, atol).unwrap();
            assert!(out[&100.into()].is_promoted());
            assert_promoted_fresh_selectors_covered(&inst, &req, &out);
            assert_eq!(inst.fixed_decision_variable_value(11.into()), Some(1.0));
            assert_eq!(inst.fixed_decision_variable_value(12.into()), Some(0.0));
            assert_eq!(inst.fixed_decision_variable_value(2.into()), Some(0.0));
            let after = inst.evaluate(&crate::v1::State::default(), atol).unwrap();
            assert!(after.feasible());
            assert!(after.feasible_relaxed());
        }

        // 2. Unit scale (1x): x1 = 5e-7 gives 5e-7 - 10*y1 <= 0, which holds at y1 = 0 within 1e-6.
        {
            let mut inst = make_scaled(1.0);
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 5e-7)]), atol)
                .unwrap();
            assert!(inst
                .evaluate(
                    &crate::v1::State::from_iter([(2, 5.0), (11, 0.0), (12, 1.0)]),
                    atol
                )
                .unwrap()
                .feasible());
            let out = inst.reify_and_promote_sos1_big_m(&req, atol).unwrap();
            assert!(out[&100.into()].is_promoted());
            assert_promoted_fresh_selectors_covered(&inst, &req, &out);
            let after = inst
                .evaluate(&crate::v1::State::from_iter([(2, 5.0)]), atol)
                .unwrap();
            assert!(after.feasible());
            assert!(after.feasible_relaxed());
        }

        // 3. Tiny scale (1e-7x) on both links with x1 = x2 = 5.0:
        //    At atol = 1e-6, y1 = y2 = 0 has link residuals 5e-7 <= 1e-6 (feasible!), so must NOT
        //    report Infeasible; at atol = 1e-8, residuals 5e-7 > 1e-8 force y1 = y2 = 1 -> Infeasible.
        let make_tiny_both = || {
            Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), cont(0.0, 10.0)),
                    (2.into(), cont(0.0, 10.0)),
                    (11.into(), DecisionVariable::binary()),
                    (12.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        101.into(),
                        two_term_link_for(1.into(), 11.into(), 1e-7, -1e-6),
                    ),
                    (
                        102.into(),
                        two_term_link_for(2.into(), 12.into(), 1e-7, -1e-6),
                    ),
                    (
                        100.into(),
                        canonical_sos1_big_m_cardinality([11, 12].map(VariableID::from)).unwrap(),
                    ),
                ]))
                .build()
                .unwrap()
        };
        {
            let mut inst = make_tiny_both();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 5.0), (2, 5.0)]), atol)
                .unwrap();
            assert!(inst
                .evaluate(&crate::v1::State::from_iter([(11, 0.0), (12, 0.0)]), atol)
                .unwrap()
                .feasible());
            let snap = inst.clone();
            let out = inst.reify_and_promote_sos1_big_m(&req, atol).unwrap();
            assert!(out[&100.into()].is_rejected());
            assert_eq!(inst, snap);
        }
        {
            let tight = ATol::new(1e-8).unwrap();
            let mut inst = make_tiny_both();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 5.0), (2, 5.0)]), tight)
                .unwrap();
            let snap = inst.clone();
            let out = inst.reify_and_promote_sos1_big_m(&req, tight).unwrap();
            assert!(out[&100.into()].is_infeasible());
            assert_eq!(inst, snap);
        }
    }

    #[test]
    fn reify_sos1_bruteforce_batch_preserves_feasible_set_and_selector_roles() {
        struct Rng(u64);
        impl Rng {
            fn next(&mut self) -> u64 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                self.0
            }
            fn pick(&mut self, n: u64) -> u64 {
                self.next() % n
            }
        }

        fn domain(inst: &Instance, id: VariableID) -> Vec<f64> {
            let b = inst.decision_variables()[&id].bound();
            ((b.lower().ceil() as i64)..=(b.upper().floor() as i64))
                .map(|v| v as f64)
                .collect()
        }

        fn enumerate_member_sets(
            inst: &Instance,
            members: &[VariableID],
            atol: ATol,
        ) -> (BTreeSet<Vec<i64>>, BTreeSet<Vec<i64>>) {
            let active: Vec<VariableID> = inst.active_decision_variable_ids().into_iter().collect();
            let doms: Vec<Vec<f64>> = active.iter().map(|&id| domain(inst, id)).collect();
            let mut full = BTreeSet::new();
            let mut relaxed = BTreeSet::new();
            let mut idx = vec![0_usize; active.len()];
            loop {
                let st = crate::v1::State::from_iter(
                    active
                        .iter()
                        .zip(&idx)
                        .zip(&doms)
                        .map(|((&id, &i), d)| (id.into_inner(), d[i])),
                );
                let sol = inst.evaluate(&st, atol).unwrap();
                let s = sol.state();
                let key: Vec<i64> = members
                    .iter()
                    .map(|m| s.entries[&m.into_inner()].round() as i64)
                    .collect();
                if sol.feasible() {
                    full.insert(key.clone());
                }
                if sol.feasible_relaxed() {
                    relaxed.insert(key);
                }
                let mut k = 0;
                loop {
                    if k == idx.len() {
                        return (full, relaxed);
                    }
                    idx[k] += 1;
                    if idx[k] < doms[k].len() {
                        break;
                    }
                    idx[k] = 0;
                    k += 1;
                }
            }
        }

        let atol = ATol::default();
        let mut rng = Rng(0xDEAD_BEEF_CAFE_F00D);
        let bounds = [(0.0, 2.0), (-1.0, 2.0), (1.0, 2.0), (-1.0, 0.0), (0.0, 0.0)];
        for case in 0..1500 {
            let mut dvars = BTreeMap::new();
            for b in [1_u64, 2] {
                dvars.insert(VariableID::from(b), DecisionVariable::binary());
            }
            for i in [3_u64, 4] {
                let (l, u) = bounds[rng.pick(bounds.len() as u64) as usize];
                dvars.insert(VariableID::from(i), integer(l, u));
            }
            let members: Vec<VariableID> = [1_u64, 2, 3, 4].map(VariableID::from).to_vec();
            let mut rows = BTreeMap::new();
            let mut request = Sos1BigMPromotionRequest::new();
            let mut fix = Vec::new();
            let mut next_y = 20_u64;
            let mut next_row = 100_u64;
            let ngroups = 1 + rng.pick(2);
            for g in 0..ngroups {
                let mut claims = BTreeMap::new();
                let mut card = Vec::new();
                for &m in &members {
                    if rng.pick(2) == 0 {
                        continue;
                    }
                    if m.into_inner() <= 2 {
                        claims.insert(m, Sos1BigMSelectorClaim::Reused);
                        card.push(m);
                    } else {
                        let y = VariableID::from(next_y);
                        next_y += 1;
                        dvars.insert(y, DecisionVariable::binary());
                        card.push(y);
                        let b = dvars[&m].bound();
                        let (l, u) = (b.lower(), b.upper());
                        let scale = [1.0, 2.0, 0.5, 1000.0][rng.pick(4) as usize];
                        let slack = rng.pick(2) as f64;
                        let up = if u > 0.0 {
                            let id = ConstraintID::from(next_row);
                            next_row += 1;
                            rows.insert(id, two_term_link_for(m, y, scale, -scale * (u + slack)));
                            Some(id)
                        } else {
                            None
                        };
                        let lo = if l < 0.0 {
                            let id = ConstraintID::from(next_row);
                            next_row += 1;
                            rows.insert(id, two_term_link_for(m, y, -scale, -scale * (-l + slack)));
                            Some(id)
                        } else {
                            None
                        };
                        let claim = if rng.pick(2) == 0 {
                            Sos1BigMSelectorClaim::FreshIfIsolated {
                                selector: y,
                                upper_link: up,
                                lower_link: lo,
                            }
                        } else {
                            Sos1BigMSelectorClaim::Fresh {
                                selector: y,
                                upper_link: up,
                                lower_link: lo,
                            }
                        };
                        claims.insert(m, claim);
                        if rng.pick(5) == 0 {
                            fix.push((y.into_inner(), rng.pick(2) as f64));
                        }
                    }
                }
                if claims.is_empty() {
                    continue;
                }
                let cid = ConstraintID::from(200 + g);
                rows.insert(cid, canonical_sos1_big_m_cardinality(card).unwrap());
                request.insert(cid, claims);
            }
            for &m in &members {
                if rng.pick(4) == 0 {
                    let b = dvars[&m].bound();
                    let d: Vec<i64> = ((b.lower() as i64)..=(b.upper() as i64)).collect();
                    fix.push((m.into_inner(), d[rng.pick(d.len() as u64) as usize] as f64));
                }
            }

            let mut builder = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero);
            if rng.pick(2) == 0 {
                dvars.insert(VariableID::from(5), DecisionVariable::binary());
                builder = builder.active_one_hot_constraints(BTreeMap::from([(
                    crate::OneHotConstraintID::from(900),
                    OneHotConstraint::new(
                        [1_u64, 2, 5].map(VariableID::from).into_iter().collect(),
                    )
                    .unwrap(),
                )]));
            }
            if rng.pick(2) == 0 {
                dvars.insert(VariableID::from(800), integer(-5.0, 5.0));
                builder = builder.decision_variable_dependency(
                    AcyclicAssignments::new([(
                        VariableID::from(800),
                        Function::from((linear!(3) + coeff!(1.0)).unwrap()),
                    )])
                    .unwrap(),
                );
            }

            let mut inst = builder
                .decision_variables(dvars)
                .active_constraints(rows)
                .build()
                .unwrap();
            if inst
                .partial_evaluate(&crate::v1::State::from_iter(fix.clone()), atol)
                .is_err()
            {
                continue;
            }
            let (before, _) = enumerate_member_sets(&inst, &members, atol);
            let snapshot = inst.clone();
            match inst.reify_and_promote_sos1_big_m(&request, atol) {
                Err(e) => {
                    assert_eq!(inst, snapshot, "case {case}: Err mutated instance");
                    assert!(
                        before.is_empty(),
                        "case {case}: Err {e:#} despite feasible points {before:?} (fix={fix:?})"
                    );
                }
                Ok(out) => {
                    assert_promoted_fresh_selectors_covered(&inst, &request, &out);
                    for (cid, o) in &out {
                        if o.is_infeasible() {
                            assert!(
                                before.is_empty(),
                                "case {case}: false Infeasible on {cid:?} (fix={fix:?}, before={before:?})"
                            );
                        }
                    }
                    if !out.values().any(|o| o.is_promoted()) {
                        assert_eq!(inst, snapshot, "case {case}: mutated without promotion");
                    }
                    let (after_full, after_relaxed) = enumerate_member_sets(&inst, &members, atol);
                    assert_eq!(
                        after_full, before,
                        "case {case}: full feasible set mismatch (fix={fix:?}, req={request:?})"
                    );
                    assert_eq!(
                        after_relaxed, before,
                        "case {case}: relaxed feasible set mismatch (fix={fix:?}, req={request:?})"
                    );
                }
            }
        }
    }

    mod reified_coincidence_proptests {
        use super::*;
        use proptest::prelude::*;

        #[derive(Debug, Clone)]
        enum PoolClaimSpec {
            ReusedBinary {
                slot: u64,
            },
            SharedInt {
                slot: usize,
                claim_fii: bool,
                scale: f64,
                extra_slack: f64,
                use_sel_in_obj: bool,
            },
            InvalidNonBinaryReused,
        }

        fn pool_claim_spec_strategy() -> impl Strategy<Value = PoolClaimSpec> {
            prop_oneof![
                (1_u64..=3).prop_map(|slot| PoolClaimSpec::ReusedBinary { slot }),
                (
                    0_usize..3,
                    any::<bool>(),
                    prop_oneof![Just(1.0), Just(0.25), Just(3.0)],
                    prop_oneof![Just(0.0), Just(4.0)],
                    any::<bool>(),
                )
                    .prop_map(
                        |(slot, claim_fii, scale, extra_slack, use_sel_in_obj)| {
                            PoolClaimSpec::SharedInt {
                                slot,
                                claim_fii,
                                scale,
                                extra_slack,
                                use_sel_in_obj,
                            }
                        }
                    ),
                Just(PoolClaimSpec::InvalidNonBinaryReused),
            ]
        }

        proptest! {
            #[test]
            fn no_fixed_values_coincides_with_promote_sos1_big_m(
                int_bounds in proptest::array::uniform3(prop_oneof![
                    Just((0.0, 3.0)),
                    Just((-2.0, 3.0)),
                    Just((-2.0, 0.0)),
                    Just((1.0, 3.0)),
                    Just((0.0, 0.0)),
                ]),
                groups in proptest::collection::vec(
                    proptest::collection::vec(pool_claim_spec_strategy(), 1..=3),
                    0..=4,
                ),
                fix_unrelated in any::<bool>(),
                has_existing_dep in any::<bool>(),
            ) {
                let mut dvars = BTreeMap::new();
                for b in 1_u64..=3 {
                    dvars.insert(VariableID::from(b), DecisionVariable::binary());
                }
                for (idx, (l, u)) in int_bounds.into_iter().enumerate() {
                    dvars.insert(VariableID::from(4 + idx as u64), integer(l, u));
                }
                dvars.insert(VariableID::from(7), integer(0.0, 3.0));

                let mut constraints = BTreeMap::new();
                let mut request = Sos1BigMPromotionRequest::new();
                let mut obj_terms: Vec<VariableID> = Vec::new();
                let mut next_sel = 20_u64;
                let mut next_link_id = 200_u64;

                for (g_idx, group) in groups.into_iter().enumerate() {
                    let card_id = ConstraintID::from(100 + g_idx as u64);
                    let mut claims = BTreeMap::new();
                    let mut card_selectors = Vec::new();

                    for spec in group {
                        match spec {
                            PoolClaimSpec::ReusedBinary { slot } => {
                                let m = VariableID::from(slot);
                                if claims.contains_key(&m) {
                                    continue;
                                }
                                card_selectors.push(m);
                                claims.insert(m, Sos1BigMSelectorClaim::Reused);
                            }
                            PoolClaimSpec::SharedInt {
                                slot,
                                claim_fii,
                                scale,
                                extra_slack,
                                use_sel_in_obj,
                            } => {
                                let m = VariableID::from(4 + slot as u64);
                                if claims.contains_key(&m) {
                                    continue;
                                }
                                let s = VariableID::from(next_sel);
                                next_sel += 1;
                                dvars.insert(s, DecisionVariable::binary());
                                let b = dvars[&m].bound();
                                let u_id = (b.upper() > 0.0).then(|| {
                                    let id = ConstraintID::from(next_link_id);
                                    next_link_id += 1;
                                    constraints.insert(
                                        id,
                                        two_term_link_for(
                                            m,
                                            s,
                                            scale,
                                            -scale * (b.upper() + extra_slack),
                                        ),
                                    );
                                    id
                                });
                                let l_id = (b.lower() < 0.0).then(|| {
                                    let id = ConstraintID::from(next_link_id);
                                    next_link_id += 1;
                                    constraints.insert(
                                        id,
                                        two_term_link_for(
                                            m,
                                            s,
                                            -scale,
                                            -scale * (-b.lower() + extra_slack),
                                        ),
                                    );
                                    id
                                });
                                if use_sel_in_obj {
                                    obj_terms.push(s);
                                }
                                card_selectors.push(s);
                                let claim = if claim_fii {
                                    Sos1BigMSelectorClaim::FreshIfIsolated {
                                        selector: s,
                                        upper_link: u_id,
                                        lower_link: l_id,
                                    }
                                } else {
                                    Sos1BigMSelectorClaim::Fresh {
                                        selector: s,
                                        upper_link: u_id,
                                        lower_link: l_id,
                                    }
                                };
                                claims.insert(m, claim);
                            }
                            PoolClaimSpec::InvalidNonBinaryReused => {
                                let m = VariableID::from(7);
                                if claims.contains_key(&m) {
                                    continue;
                                }
                                card_selectors.push(m);
                                claims.insert(m, Sos1BigMSelectorClaim::Reused);
                            }
                        }
                    }

                    if claims.is_empty() {
                        continue;
                    }
                    constraints.insert(
                        card_id,
                        canonical_sos1_big_m_cardinality(card_selectors).unwrap(),
                    );
                    request.insert(card_id, claims);
                }

                let unrelated = VariableID::from(9999);
                dvars.insert(unrelated, DecisionVariable::binary());
                let mut fixed = BTreeMap::new();
                if fix_unrelated {
                    fixed.insert(unrelated, 0.0);
                }

                let mut deps = AcyclicAssignments::default();
                if has_existing_dep {
                    let dep_var = VariableID::from(8888);
                    dvars.insert(dep_var, integer(-10.0, 10.0));
                    deps = AcyclicAssignments::new([(
                        dep_var,
                        Function::from((linear!(4) + coeff!(1.0)).unwrap()),
                    )])
                    .unwrap();
                }

                let objective = obj_terms.into_iter().fold(Function::Zero, |acc, v| {
                    (acc + Function::from(linear!(v.into_inner()))).unwrap()
                });

                let base = Instance::builder()
                    .sense(Sense::Minimize)
                    .objective(objective)
                    .decision_variables(dvars)
                    .fixed_decision_variable_values(fixed)
                    .decision_variable_dependency(deps)
                    .active_constraints(constraints)
                    .build()
                    .unwrap();

                let mut plain_inst = base.clone();
                let plain_out = plain_inst.promote_sos1_big_m(&request);

                let mut reified_inst = base;
                let reified_out = reified_inst
                    .reify_and_promote_sos1_big_m(&request, ATol::default())
                    .unwrap();

                assert_promoted_fresh_selectors_covered(&reified_inst, &request, &reified_out);
                prop_assert_eq!(&reified_inst, &plain_inst);
                prop_assert_eq!(reified_out.len(), plain_out.len());
                for (cid, plain_res) in plain_out {
                    let reified_res = &reified_out[&cid];
                    match plain_res {
                        Ok(id) => prop_assert_eq!(reified_res.promoted_id(), Some(id)),
                        Err(_) => prop_assert!(reified_res.is_rejected()),
                    }
                }
            }
        }
    }
}
