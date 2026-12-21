//! Checked promotion of exact regular equalities to one-hot constraints.
//!
//! A promotion request carries only stable regular-constraint IDs. The current
//! [`Instance`] remains the source of truth for the row, its inferred one-hot
//! membership, and the decision-variable domains. Promotion is allowed only
//! when the active source is exactly a non-zero scalar multiple of
//! `sum(variables) - 1 = 0` over binary variables.
//! This preserves the exact feasible set over binary assignments. It does not
//! promise identical approximate-feasibility classification: regular rows test
//! one scaled residual, while OneHot constraints classify each member as zero
//! or one under the caller's [`crate::ATol`].
//!
//! The public API is batch-oriented. All candidates are checked against one
//! unchanged source instance before target IDs are allocated. The batch plan
//! proves that every aggregate storage effect must succeed, so applying it
//! never clones the [`Instance`] and cannot return a recoverable error.

use super::{
    reified_promotion::{
        BatchPromotionEffects, BatchSpecialInsert, PreparedReifiedCommit, ReifiedPromotionOutcome,
    },
    Instance,
};
use crate::{
    ATol, Coefficient, Constraint, ConstraintContext, ConstraintID, Equality, Evaluate, Function,
    InactiveConstraintMetadata, InfeasibleDetected, Kind, Linear, LinearMonomial, OneHotConstraint,
    OneHotConstraintID, VariableID, VariableIDSet,
};
use std::collections::{BTreeMap, BTreeSet};

const PROMOTION_REASON: &str = "promoted validated one-hot equality";
const TARGET_ID_PARAMETER: &str = "one_hot_constraint_id";

/// Stable regular-constraint IDs requested for one best-effort promotion batch.
///
/// Each ID selects an active regular constraint to inspect. The current
/// [`Instance`] determines the member set from the row itself and validates its
/// relation, coefficients, and current variable domains before mutation.
///
/// The set representation makes duplicate source claims unrepresentable. No
/// target IDs are supplied; fresh [`OneHotConstraintID`] values are allocated
/// together only after every source has been inspected.
pub type OneHotPromotionRequest = BTreeSet<ConstraintID>;

/// Result of one best-effort OneHot promotion batch, keyed by requested source.
///
/// The map has exactly the same keys as its [`OneHotPromotionRequest`]. Each
/// value is either the allocated [`OneHotConstraintID`] or that source's
/// rejection reason.
pub type OneHotPromotion = BTreeMap<ConstraintID, crate::Result<OneHotConstraintID>>;

/// V1 hint export outcomes, keyed by every requested source constraint ID.
///
/// Produced by [`OneHotPromotionPlan::into_v1_hints`]. Each value is
/// either the checked hint for that unchanged regular equality or its original
/// planning error. An empty request produces an empty map. Successful hints are
/// mutable protobuf data and must be revalidated by [`Instance::into_v1_with_hints`]
/// when attached to the final instance.
pub type OneHotPromotionV1Hints = BTreeMap<ConstraintID, crate::Result<crate::v1::OneHot>>;

/// Rejections from fully-valid OneHot application or V1 hint export.
///
/// Every rejected source ID and its error is retained. No changes were applied
/// to the instance: callers can repair or remove the rejected requests and retry.
/// Constructed only by the instance-bound plan, with a nonempty rejection map
/// whose keys are a subset of the original request.
#[derive(Debug)]
#[non_exhaustive]
pub struct OneHotPromotionBatchRejected {
    request_count: usize,
    rejections: BTreeMap<ConstraintID, crate::Error>,
}

impl OneHotPromotionBatchRejected {
    /// Number of requested source rows, including successful candidates.
    pub fn request_count(&self) -> usize {
        self.request_count
    }

    /// Rejected source IDs and their original errors, in ID order.
    pub fn rejections(&self) -> impl Iterator<Item = (ConstraintID, &crate::Error)> + '_ {
        self.rejections.iter().map(|(&id, error)| (id, error))
    }
}

impl std::fmt::Display for OneHotPromotionBatchRejected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "OneHot promotion rejected {} of {} requests",
            self.rejections.len(),
            self.request_count
        )?;
        for (id, error) in &self.rejections {
            write!(formatter, "\nsource constraint {id}: {error:#}")?;
        }
        Ok(())
    }
}

impl std::error::Error for OneHotPromotionBatchRejected {}

/// Convert one legacy v1 one-hot hint into an untrusted request.
///
/// This conversion is independent of any [`Instance`] and uses only the
/// referenced regular constraint ID. Legacy `decision_variables` are advisory
/// data rather than a certificate; membership is re-derived from the current
/// source row by [`Instance::promote_one_hot`]. Constraint ID `0` is a valid
/// stable ID.
impl From<&crate::v1::OneHot> for OneHotPromotionRequest {
    fn from(hint: &crate::v1::OneHot) -> Self {
        BTreeSet::from([ConstraintID::from(hint.constraint_id)])
    }
}

/// Untrusted request for reifying and promoting one-hot equalities that may
/// reference fixed decision variables.
///
/// Maps each active regular source constraint ID to the non-empty set of binary
/// member IDs claimed in the model before fixed-variable substitution.
pub type ReifiedOneHotPromotionRequest = BTreeMap<ConstraintID, VariableIDSet>;

/// Result of one best-effort reified OneHot promotion batch, keyed by source ID.
pub type ReifiedOneHotPromotion =
    BTreeMap<ConstraintID, ReifiedPromotionOutcome<OneHotConstraintID>>;

#[derive(Debug, Clone, PartialEq)]
enum PromotableOneHotReification {
    Active {
        one_hot_constraint: OneHotConstraint,
    },
    Consumed {
        inactive_one_hot_constraint: OneHotConstraint,
        derived_fixings: BTreeMap<VariableID, f64>,
    },
}

/// Pure per-request reification decision before target ID allocation or mutation.
#[derive(Debug, Clone, PartialEq)]
enum OneHotReificationDecision {
    Promotable(PromotableOneHotReification),
    Infeasible(InfeasibleDetected),
}

#[derive(Debug)]
enum PlannedReifiedOneHot {
    Promoted {
        one_hot_constraint_id: OneHotConstraintID,
        insert: BatchSpecialInsert<OneHotConstraint>,
        derived_fixings: BTreeMap<VariableID, f64>,
    },
    Infeasible(InfeasibleDetected),
    Rejected(crate::Error),
}

/// Checked reified OneHot promotion plan bound to its source [`Instance`].
///
/// Construct with [`Instance::plan_reify_and_promote_one_hot`]. Inspect
/// [`Self::infeasible`] and [`Self::rejections`] without mutating the instance,
/// then call [`Self::apply`] to commit promotions and unit-propagate derived
/// fixings in place without cloning the [`Instance`], or drop the plan to
/// change nothing.
///
/// # Invariants
///
/// - `instance` is exclusively borrowed and unchanged since planning;
/// - `plans` has the exact keys of the [`ReifiedOneHotPromotionRequest`];
/// - every `Promoted` entry's source row is active in `instance`, its target
///   [`OneHotConstraintID`] is distinct and unused across all constraint
///   collections, and its active or inactive [`OneHotConstraint`] is non-empty
///   over registered Binary variables; and
/// - `atol` is the exact tolerance used during candidate reification.
#[must_use = "inspect the plan and either apply it or deliberately drop it"]
#[derive(Debug)]
pub struct ReifiedOneHotPromotionPlan<'a> {
    instance: &'a mut Instance,
    plans: BTreeMap<ConstraintID, PlannedReifiedOneHot>,
    first_id: Option<u64>,
    promotion_count: usize,
    atol: ATol,
}

impl<'a> ReifiedOneHotPromotionPlan<'a> {
    fn new(
        instance: &'a mut Instance,
        request: &ReifiedOneHotPromotionRequest,
        atol: ATol,
    ) -> Self {
        let checked: BTreeMap<_, _> = request
            .iter()
            .map(|(&source_id, members)| {
                (
                    source_id,
                    instance.reify_one_hot_candidate(source_id, members, atol),
                )
            })
            .collect();

        let promotion_count = checked
            .values()
            .filter(|res| matches!(res, Ok(OneHotReificationDecision::Promotable(_))))
            .count();

        if let Err(error) = instance.ensure_constraint_id_capacity(promotion_count) {
            let message = error.to_string();
            let plans = checked
                .into_iter()
                .map(|(source_constraint_id, result)| {
                    let entry = match result {
                        Ok(OneHotReificationDecision::Promotable(_)) => {
                            PlannedReifiedOneHot::Rejected(crate::error!(
                                { ?source_constraint_id, promotion_count },
                                "Cannot allocate OneHot constraint IDs for the compatible promotion batch: {message}"
                            ))
                        }
                        Ok(OneHotReificationDecision::Infeasible(infeasible)) => {
                            PlannedReifiedOneHot::Infeasible(infeasible)
                        }
                        Err(error) => PlannedReifiedOneHot::Rejected(error),
                    };
                    (source_constraint_id, entry)
                })
                .collect();
            return Self {
                instance,
                plans,
                first_id: None,
                promotion_count: 0,
                atol,
            };
        }

        let first_id = (promotion_count > 0).then(|| {
            instance
                .next_constraint_number()
                .expect("batch ID capacity was validated")
        });
        let mut offset = 0_u64;
        let plans = checked
            .into_iter()
            .map(|(source_constraint_id, result)| {
                let entry = match result {
                    Ok(OneHotReificationDecision::Promotable(promotable)) => {
                        let one_hot_constraint_id = OneHotConstraintID::from(
                            first_id
                                .expect("non-empty batch has a first OneHot ID")
                                .checked_add(offset)
                                .expect("batch ID capacity was validated"),
                        );
                        offset += 1;
                        let context = instance
                            .constraint_collection
                            .context()
                            .collect_for(source_constraint_id);
                        let (insert, derived_fixings) = match promotable {
                            PromotableOneHotReification::Active { one_hot_constraint } => (
                                BatchSpecialInsert::Active {
                                    constraint: one_hot_constraint,
                                    context,
                                },
                                BTreeMap::new(),
                            ),
                            PromotableOneHotReification::Consumed {
                                inactive_one_hot_constraint,
                                derived_fixings,
                            } => (
                                BatchSpecialInsert::Consumed {
                                    inactive_constraint: inactive_one_hot_constraint,
                                    context,
                                },
                                derived_fixings,
                            ),
                        };
                        PlannedReifiedOneHot::Promoted {
                            one_hot_constraint_id,
                            insert,
                            derived_fixings,
                        }
                    }
                    Ok(OneHotReificationDecision::Infeasible(infeasible)) => {
                        PlannedReifiedOneHot::Infeasible(infeasible)
                    }
                    Err(error) => PlannedReifiedOneHot::Rejected(error),
                };
                (source_constraint_id, entry)
            })
            .collect();

        Self {
            instance,
            plans,
            first_id,
            promotion_count,
            atol,
        }
    }

    /// Whether every requested source will be promoted (`Promoted`).
    pub fn is_fully_promotable(&self) -> bool {
        self.plans
            .values()
            .all(|entry| matches!(entry, PlannedReifiedOneHot::Promoted { .. }))
    }

    /// Whether at least one requested source was proven infeasible.
    pub fn has_infeasible(&self) -> bool {
        self.plans
            .values()
            .any(|entry| matches!(entry, PlannedReifiedOneHot::Infeasible(_)))
    }

    /// Source IDs proven infeasible during reification, in ID order.
    pub fn infeasible(&self) -> impl Iterator<Item = (ConstraintID, &InfeasibleDetected)> + '_ {
        self.plans.iter().filter_map(|(&id, entry)| match entry {
            PlannedReifiedOneHot::Infeasible(infeasible) => Some((id, infeasible)),
            PlannedReifiedOneHot::Promoted { .. } | PlannedReifiedOneHot::Rejected(_) => None,
        })
    }

    /// Rejected source IDs and their validation errors, in ID order.
    pub fn rejections(&self) -> impl Iterator<Item = (ConstraintID, &crate::Error)> + '_ {
        self.plans.iter().filter_map(|(&id, entry)| match entry {
            PlannedReifiedOneHot::Rejected(error) => Some((id, error)),
            PlannedReifiedOneHot::Promoted { .. } | PlannedReifiedOneHot::Infeasible(_) => None,
        })
    }

    /// Commit independent promotable entries and unit-propagate derived fixings.
    ///
    /// Locally `Infeasible` and `Rejected` entries leave their regular rows
    /// untouched in the instance and are returned under their keys. Cross-constraint
    /// propagation conflicts are detected by a read-only planning pass before
    /// any mutation, leaving the borrowed [`Instance`] unchanged and returning
    /// [`InfeasibleDetected`] in the outer [`crate::Error`] without cloning the
    /// instance.
    pub fn apply(self) -> crate::Result<ReifiedOneHotPromotion> {
        crate::one_hot_constraint::validate_atol(self.atol)?;
        let Self {
            instance,
            plans,
            first_id,
            promotion_count,
            atol,
        } = self;

        let mut regular_deactivations = BTreeMap::new();
        let mut batch_one_hots = BTreeMap::new();
        let mut derived_member_fixings = Vec::new();
        let mut outcomes = BTreeMap::new();

        for (source_id, entry) in plans {
            match entry {
                PlannedReifiedOneHot::Promoted {
                    one_hot_constraint_id,
                    insert,
                    derived_fixings,
                } => {
                    regular_deactivations.insert(
                        source_id,
                        InactiveConstraintMetadata {
                            skip_feasibility_check: false,
                            reason: PROMOTION_REASON.to_string(),
                            parameters: [(
                                TARGET_ID_PARAMETER.to_string(),
                                one_hot_constraint_id.into_inner().to_string(),
                            )]
                            .into_iter()
                            .collect(),
                        },
                    );
                    batch_one_hots.insert(one_hot_constraint_id, insert);
                    derived_member_fixings.extend(derived_fixings);
                    outcomes.insert(
                        source_id,
                        ReifiedPromotionOutcome::Promoted(one_hot_constraint_id),
                    );
                }
                PlannedReifiedOneHot::Infeasible(infeasible) => {
                    outcomes.insert(source_id, ReifiedPromotionOutcome::Infeasible(infeasible));
                }
                PlannedReifiedOneHot::Rejected(error) => {
                    outcomes.insert(source_id, ReifiedPromotionOutcome::Rejected(error));
                }
            }
        }

        let commit = PreparedReifiedCommit::prepare(
            instance,
            BatchPromotionEffects {
                first_allocated_id: first_id,
                allocated_count: promotion_count,
                tightened_bounds: Default::default(),
                regular_deactivations,
                batch_one_hots,
                batch_sos1s: BTreeMap::new(),
                batch_fresh_selectors: BTreeMap::new(),
                isolated_fixed_selectors: BTreeMap::new(),
                derived_member_fixings,
            },
            atol,
        )?;
        commit.commit(instance, atol);

        Ok(outcomes)
    }
}

fn canonical_one_hot_equality(
    members: &VariableIDSet,
    coefficient: Coefficient,
) -> crate::Result<Constraint> {
    let linear = members.iter().copied().try_fold(
        Linear::single_term(LinearMonomial::Constant, -coefficient),
        |sum, id| sum + Linear::single_term(LinearMonomial::Variable(id), coefficient),
    )?;
    Ok(Constraint::equal_to_zero(Function::from(linear)))
}

fn same_linear_equality(actual: &Constraint, expected: &Constraint) -> bool {
    if actual.equality != Equality::EqualToZero || expected.equality != Equality::EqualToZero {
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

/// Fully planned OneHot insertion for one validated source row.
#[derive(Debug)]
struct PlannedOneHot {
    one_hot_constraint_id: OneHotConstraintID,
    one_hot_constraint: OneHotConstraint,
    context: ConstraintContext,
}

/// Checked OneHot promotion plan bound to its source [`Instance`].
///
/// Construct with [`Instance::plan_promote_one_hot`]. Inspect rejections, then
/// apply the plan or export V1 hints while retaining the original formulation.
/// Dropping the plan changes nothing. Its exclusive borrow prevents the source
/// from changing before either consuming operation.
///
/// ```compile_fail,E0499
/// use ommx::{Function, Instance, OneHotPromotionRequest};
/// let mut instance = Instance::default();
/// let plan = instance.plan_promote_one_hot(&OneHotPromotionRequest::new());
/// instance.set_objective(Function::Zero).unwrap();
/// let _ = plan.apply();
/// ```
///
/// # Invariants
///
/// - `instance` is the exact [`Instance`] against which every request was
///   validated, and its exclusive borrow prevents any mutation before Apply;
/// - `plans` has exactly one entry for every requested source ID;
/// - every successful plan's source row remains active in that instance;
/// - successful target OneHot IDs are pairwise distinct and absent from both
///   active and inactive OneHot collections;
/// - every successful structural constraint is non-empty and all of its
///   members are registered Binary variables; and
/// - every successful source context was captured before mutation.
///
/// Apply consumes the plan. It cannot be applied to another
/// instance or become stale between checking and mutation, so every aggregate
/// storage effect is infallible under these invariants.
#[derive(Debug)]
pub struct OneHotPromotionPlan<'a> {
    instance: &'a mut Instance,
    plans: BTreeMap<ConstraintID, crate::Result<PlannedOneHot>>,
}

impl<'a> OneHotPromotionPlan<'a> {
    fn new(instance: &'a mut Instance, request: &OneHotPromotionRequest) -> Self {
        let checked: BTreeMap<_, _> = request
            .iter()
            .copied()
            .map(|source_constraint_id| {
                (
                    source_constraint_id,
                    instance.build_one_hot_promotion_candidate(source_constraint_id),
                )
            })
            .collect();

        let promotion_count = checked.values().filter(|result| result.is_ok()).count();
        if let Err(error) = instance.ensure_constraint_id_capacity(promotion_count) {
            let message = error.to_string();
            let plans = checked
                .into_iter()
                .map(|(source_constraint_id, result)| {
                    let plan = match result {
                        Ok(_) => Err(crate::error!(
                            { ?source_constraint_id, promotion_count },
                            "Cannot allocate OneHot constraint IDs for the compatible promotion batch: {message}"
                        )),
                        Err(error) => Err(error),
                    };
                    (source_constraint_id, plan)
                })
                .collect();
            return Self { instance, plans };
        }

        let first_id = (promotion_count > 0).then(|| {
            instance
                .next_constraint_number()
                .expect("batch ID capacity was validated")
        });
        let mut offset = 0_u64;
        let plans = checked
            .into_iter()
            .map(|(source_constraint_id, result)| {
                let plan = result.map(|(one_hot_constraint, context)| {
                    let one_hot_constraint_id = OneHotConstraintID::from(
                        first_id
                            .expect("a non-empty compatible batch has a first OneHot ID")
                            .checked_add(offset)
                            .expect("batch ID capacity was validated before allocation"),
                    );
                    offset += 1;
                    PlannedOneHot {
                        one_hot_constraint_id,
                        one_hot_constraint,
                        context,
                    }
                });
                (source_constraint_id, plan)
            })
            .collect();

        Self { instance, plans }
    }

    /// Whether every requested source is valid. Empty plans are fully valid.
    pub fn is_fully_valid(&self) -> bool {
        self.plans.values().all(Result::is_ok)
    }

    /// Rejected source IDs and their errors, in ID order.
    pub fn rejections(&self) -> impl Iterator<Item = (ConstraintID, &crate::Error)> + '_ {
        self.plans
            .iter()
            .filter_map(|(&id, entry)| entry.as_ref().err().map(|error| (id, error)))
    }

    fn require_fully_valid(self) -> crate::Result<Self> {
        if self.is_fully_valid() {
            return Ok(self);
        }
        Err(OneHotPromotionBatchRejected {
            request_count: self.plans.len(),
            rejections: self
                .plans
                .into_iter()
                .filter_map(|(id, result)| result.err().map(|error| (id, error)))
                .collect(),
        }
        .into())
    }

    /// Apply every request, or reject the whole batch without mutation.
    ///
    /// Rejections are returned as [`OneHotPromotionBatchRejected`].
    pub fn apply_if_fully_valid(self) -> crate::Result<OneHotPromotion> {
        Ok(self.require_fully_valid()?.apply())
    }

    /// Export V1 hints only when every requested source is valid.
    ///
    /// Releases the source borrow without moving rows, allocating IDs, or
    /// applying promotion. Every entry must be valid; otherwise returns
    /// [`OneHotPromotionBatchRejected`]. Empty plans return empty hints.
    /// The resulting mutable protobuf data must be checked again when attached
    /// with [`Instance::into_v1_with_hints`].
    pub fn into_v1_hints_if_fully_valid(self) -> crate::Result<crate::v1::ConstraintHints> {
        let plan = self.require_fully_valid()?;
        let one_hot_constraints = plan
            .into_v1_hints()
            .into_values()
            .collect::<crate::Result<_>>()?;
        Ok(crate::v1::ConstraintHints {
            one_hot_constraints,
            ..Default::default()
        })
    }

    /// Export independent successful sources as V1 hints and retain rejections.
    ///
    /// The result has exactly the request's keys. Each value is either a hint
    /// or the original planning error for that source. This consumes the plan
    /// and releases the instance borrow without changing rows, variables,
    /// dependencies, or metadata. An empty batch returns an empty map.
    /// Unlike SOS1 hints, every successfully planned OneHot is representable in
    /// V1. Use [`Self::into_v1_hints_if_fully_valid`] to require success for the
    /// whole batch.
    /// Revalidate the successful hints with [`Instance::into_v1_with_hints`]
    /// when attaching them to the final instance.
    ///
    /// ```
    /// use ommx::{ConstraintID, Instance, OneHotPromotionRequest, v1};
    /// use std::collections::BTreeMap;
    /// fn collect_hints(instance: &mut Instance, request: &OneHotPromotionRequest)
    ///     -> (v1::ConstraintHints, BTreeMap<ConstraintID, ommx::Error>)
    /// {
    ///     let mut hints = v1::ConstraintHints::default();
    ///     let mut rejected = BTreeMap::new();
    ///     for (id, outcome) in instance.plan_promote_one_hot(request)
    ///         .into_v1_hints()
    ///     {
    ///         match outcome {
    ///             Ok(hint) => hints.one_hot_constraints.push(hint),
    ///             Err(reason) => { rejected.insert(id, reason); }
    ///         }
    ///     }
    ///     (hints, rejected)
    /// }
    /// ```
    #[must_use = "each requested source has a hint or rejection result"]
    pub fn into_v1_hints(self) -> OneHotPromotionV1Hints {
        self.plans
            .into_iter()
            .map(|(id, planned)| {
                let hint = planned.map(|planned| crate::v1::OneHot {
                    constraint_id: id.into_inner(),
                    decision_variables: planned
                        .one_hot_constraint
                        .variables
                        .into_iter()
                        .map(|id| id.into_inner())
                        .collect(),
                });
                (id, hint)
            })
            .collect()
    }

    /// Apply independent successful entries and retain every rejection.
    ///
    /// Every storage effect was checked during planning. A panic during Apply
    /// indicates an SDK invariant violation, rather than rejected caller input.
    #[must_use = "each requested source has a success or rejection result"]
    pub fn apply(self) -> OneHotPromotion {
        let Self { instance, plans } = self;

        let inactive_metadata = plans
            .iter()
            .filter_map(|(&source_constraint_id, result)| {
                let planned = result.as_ref().ok()?;
                Some((
                    source_constraint_id,
                    InactiveConstraintMetadata {
                        skip_feasibility_check: false,
                        reason: PROMOTION_REASON.to_string(),
                        parameters: [(
                            TARGET_ID_PARAMETER.to_string(),
                            planned.one_hot_constraint_id.into_inner().to_string(),
                        )]
                        .into_iter()
                        .collect(),
                    },
                ))
            })
            .collect();
        instance
            .constraint_collection
            .move_active_rows_to_inactive_with_reasons(inactive_metadata)
            .expect("source rows and bound Instance were validated by OneHotPromotionPlan");

        plans
            .into_iter()
            .map(|(source_constraint_id, result)| {
                let result = result.map(|planned| {
                    instance
                        .one_hot_constraint_collection
                        .insert_active_with_context(
                            planned.one_hot_constraint_id,
                            planned.one_hot_constraint,
                            planned.context,
                        )
                        .expect(
                            "target IDs, member IDs, and bound Instance were validated by OneHotPromotionPlan",
                        );
                    planned.one_hot_constraint_id
                });
                (source_constraint_id, result)
            })
            .collect()
    }
}

impl Instance {
    /// Check OneHot source rows without applying promotion.
    ///
    /// All checks and planned IDs refer to this exact, exclusively borrowed
    /// instance. Choose [`OneHotPromotionPlan::apply_if_fully_valid`] for strict
    /// promotion, [`OneHotPromotionPlan::apply`] for best effort, or
    /// [`OneHotPromotionPlan::into_v1_hints`] for best-effort V1 hints or
    /// [`OneHotPromotionPlan::into_v1_hints_if_fully_valid`] for all-or-nothing
    /// V1 hints. Both exports preserve the ordinary rows.
    pub fn plan_promote_one_hot(
        &mut self,
        request: &OneHotPromotionRequest,
    ) -> OneHotPromotionPlan<'_> {
        OneHotPromotionPlan::new(self, request)
    }

    /// Promote compatible exact regular equalities to one-hot constraints as a
    /// single batch.
    ///
    /// The request IDs are untrusted. This method verifies each source against
    /// the current instance, requiring that:
    ///
    /// - the source is an active regular equality;
    /// - its function is exactly linear;
    /// - its support is non-empty and every member is a binary decision
    ///   variable; and
    /// - for one common non-zero coefficient `c`, the row is exactly
    ///   `c * (sum(variables) - 1) = 0`.
    ///
    /// This preserves the exact feasible set over binary assignments. At a
    /// nonzero [`crate::ATol`], the regular row's scaled-residual check and the
    /// OneHot constraint's per-variable zero/one classification can differ for
    /// approximate assignments.
    ///
    /// The returned map has exactly one entry per requested source ID. Each
    /// value is either the allocated OneHot ID or that source's rejection
    /// reason. An invalid source does not prevent independent valid sources in
    /// the same request from being promoted.
    ///
    /// On each successful entry the source moves to `inactive_constraints`, its
    /// context is copied to the new active one-hot constraint, and the deactivation
    /// reason records the allocated target ID. Planning is atomic: rejected
    /// requests leave their rows unchanged. The plan exclusively
    /// borrows this instance until its infallible Apply consumes the plan.
    #[must_use = "each requested source has a success or rejection result"]
    pub fn promote_one_hot(&mut self, request: &OneHotPromotionRequest) -> OneHotPromotion {
        self.plan_promote_one_hot(request).apply()
    }

    fn build_one_hot_promotion_candidate(
        &self,
        source_constraint_id: ConstraintID,
    ) -> crate::Result<(OneHotConstraint, ConstraintContext)> {
        let source = self
            .constraint_collection
            .active()
            .get(&source_constraint_id)
            .ok_or_else(|| {
                crate::error!(
                    { ?source_constraint_id },
                    "Active regular constraint {:?} was not found",
                    source_constraint_id
                )
            })?;
        if source.equality != Equality::EqualToZero {
            crate::bail!(
                { ?source_constraint_id },
                "Regular constraint {:?} is not an equality-to-zero constraint",
                source_constraint_id
            );
        }

        let linear = source.function().as_linear().ok_or_else(|| {
            crate::error!(
                { ?source_constraint_id },
                "Regular constraint {:?} is not exactly linear",
                source_constraint_id
            )
        })?;
        let coefficients: BTreeMap<VariableID, Coefficient> = linear.linear_terms().collect();
        let support: VariableIDSet = coefficients.keys().copied().collect();
        if support.is_empty() {
            crate::bail!(
                { ?source_constraint_id },
                "Regular constraint {source_constraint_id:?} has no one-hot members"
            );
        }

        for &variable_id in &support {
            let variable = self.decision_variables.get(&variable_id).ok_or_else(|| {
                crate::error!(
                    { ?variable_id },
                    "One-hot promotion member {variable_id:?} is not a decision variable"
                )
            })?;
            if variable.kind() != Kind::Binary {
                crate::bail!(
                    { ?variable_id, kind = ?variable.kind() },
                    "One-hot promotion member {variable_id:?} must be binary"
                );
            }
        }

        let common_coefficient = coefficients
            .values()
            .next()
            .copied()
            .expect("non-empty verified support has a coefficient");
        if coefficients
            .values()
            .any(|&coefficient| coefficient != common_coefficient)
        {
            crate::bail!(
                { ?source_constraint_id },
                "Regular constraint {:?} does not use one common coefficient for all one-hot members",
                source_constraint_id
            );
        }

        let constant = linear.get(&LinearMonomial::Constant);
        if constant != Some(-common_coefficient) {
            crate::bail!(
                {
                    ?source_constraint_id,
                    ?constant,
                    expected = ?(-common_coefficient)
                },
                "Regular constraint {:?} has constant coefficient {constant:?}, expected {:?}",
                source_constraint_id,
                -common_coefficient
            );
        }

        let one_hot_constraint = OneHotConstraint::new(support)
            .expect("candidate support was checked as non-empty before construction");
        let context = self
            .constraint_collection
            .context()
            .collect_for(source_constraint_id);

        Ok((one_hot_constraint, context))
    }

    /// Plan reification and promotion of OneHot equalities that may touch fixed
    /// decision variables, without mutating this instance.
    pub fn plan_reify_and_promote_one_hot(
        &mut self,
        request: &ReifiedOneHotPromotionRequest,
        atol: ATol,
    ) -> ReifiedOneHotPromotionPlan<'_> {
        ReifiedOneHotPromotionPlan::new(self, request, atol)
    }

    /// Reify OneHot requests against [`Self::fixed_decision_variable_values`],
    /// promote valid candidates, and unit-propagate derived fixings across this
    /// instance without cloning it.
    ///
    /// Each entry in `request` maps an active regular source constraint ID to
    /// the binary member set claimed in the unsubstituted model:
    ///
    /// - **Per-batch coincidence:** When no request in `request` touches a fixed
    ///   variable, the batch produces the exact same instance transformation and
    ///   outcomes as [`Self::promote_one_hot`] (in a mixed batch, unit propagation
    ///   from a fixed-touched request may rewrite or consume sibling requests).
    /// - Fixed-zero members are dropped; if a single unfixed member remains and
    ///   the substituted row forces it to `1.0` under `atol`, it is unit-propagated
    ///   to `1.0` and the constraint is retained in
    ///   [`Self::inactive_one_hot_constraints`].
    /// - When one member is fixed to `1.0` and the substituted row forces
    ///   remaining unfixed members to `0.0` under `atol`, they are unit-propagated
    ///   to `0.0` and the constraint is retained in
    ///   [`Self::inactive_one_hot_constraints`].
    /// - **Substituted-row residual tolerance rule:** Every tolerance judgement
    ///   uses the residual of the actual substituted row in `self`—the same
    ///   quantity checked by [`crate::Solution::feasible`] before the call—rather
    ///   than unscaled member counts alone, coinciding with exact arithmetic as
    ///   `atol -> 0`. [`ReifiedPromotionOutcome::Infeasible`] with
    ///   [`InfeasibleDetected::OneHotFixedValues`] is reported only when no
    ///   domain-consistent binary assignment satisfies the substituted row
    ///   within `atol`, leaving the source row active.
    /// - Invalid claims (or tiny-scaled rows whose residual is already within
    ///   `atol` without enforcing OneHot) return
    ///   [`ReifiedPromotionOutcome::Rejected`] without mutating their rows.
    ///
    /// Cross-constraint propagation failures during batch commit leave `self`
    /// unchanged and return [`InfeasibleDetected::PromotionPropagation`] in the
    /// outer [`crate::Result`].
    pub fn reify_and_promote_one_hot(
        &mut self,
        request: &ReifiedOneHotPromotionRequest,
        atol: ATol,
    ) -> crate::Result<ReifiedOneHotPromotion> {
        self.plan_reify_and_promote_one_hot(request, atol).apply()
    }

    /// Pure per-request OneHot reification against `self`'s rows, bounds, and
    /// fixed decision-variable values. Performs no mutation.
    fn reify_one_hot_candidate(
        &self,
        source_constraint_id: ConstraintID,
        claimed_members: &VariableIDSet,
        atol: ATol,
    ) -> crate::Result<OneHotReificationDecision> {
        let touches_fixed_member = claimed_members
            .iter()
            .any(|m| self.fixed_decision_variable_values().contains_key(m));
        if !touches_fixed_member {
            let (one_hot_constraint, _context) =
                self.build_one_hot_promotion_candidate(source_constraint_id)?;
            if &one_hot_constraint.variables != claimed_members {
                crate::bail!(
                    { ?source_constraint_id },
                    "Regular constraint {source_constraint_id:?} does not match a one-hot equality over the claimed members"
                );
            }
            return Ok(OneHotReificationDecision::Promotable(
                PromotableOneHotReification::Active { one_hot_constraint },
            ));
        }

        let source = self
            .constraint_collection
            .active()
            .get(&source_constraint_id)
            .ok_or_else(|| {
                crate::error!(
                    { ?source_constraint_id },
                    "Active regular constraint {:?} was not found",
                    source_constraint_id
                )
            })?;
        if source.equality != Equality::EqualToZero {
            crate::bail!(
                { ?source_constraint_id },
                "Regular constraint {:?} is not an equality-to-zero constraint",
                source_constraint_id
            );
        }
        let actual_linear = source.function().as_linear().ok_or_else(|| {
            crate::error!(
                { ?source_constraint_id },
                "Regular constraint {:?} is not exactly linear",
                source_constraint_id
            )
        })?;
        if claimed_members.is_empty() {
            crate::bail!(
                { ?source_constraint_id },
                "Regular constraint {source_constraint_id:?} has no one-hot members"
            );
        }

        let mut unfixed = VariableIDSet::new();
        let mut fixed_state = crate::v1::State::default();
        let mut fixed_one_count = 0_usize;

        for &variable_id in claimed_members {
            let variable = self.decision_variables.get(&variable_id).ok_or_else(|| {
                crate::error!(
                    { ?variable_id },
                    "One-hot promotion member {variable_id:?} is not a decision variable"
                )
            })?;
            if variable.kind() != Kind::Binary {
                crate::bail!(
                    { ?variable_id, kind = ?variable.kind() },
                    "One-hot promotion member {variable_id:?} must be binary"
                );
            }
            if self
                .decision_variable_dependency
                .get(&variable_id)
                .is_some()
            {
                crate::bail!(
                    { ?variable_id },
                    "One-hot promotion member {variable_id:?} is a dependency target"
                );
            }

            match self
                .fixed_decision_variable_values()
                .get(&variable_id)
                .copied()
            {
                None => {
                    unfixed.insert(variable_id);
                }
                Some(value) => {
                    if variable
                        .check_value_consistency(variable_id, value, atol)
                        .is_err()
                    {
                        crate::bail!(
                            { ?variable_id, value },
                            "Fixed one-hot promotion member {variable_id:?} must have binary value 0 or 1, got {value}"
                        );
                    }
                    fixed_state.entries.insert(variable_id.into_inner(), value);
                    if atol.approx_eq(value, 1.0) {
                        fixed_one_count += 1;
                    }
                }
            }
        }

        // Verify `source` by building the canonical unsubstituted one-hot
        // equality `c * (sum(claimed_members) - 1) = 0`, substituting the
        // fixed members, and comparing exact linear rows.
        let candidate_scales: Vec<Coefficient> = if let Some(&first_unfixed) = unfixed.iter().next()
        {
            let Some(c) = actual_linear.get(&LinearMonomial::Variable(first_unfixed)) else {
                crate::bail!(
                    { ?source_constraint_id, ?first_unfixed },
                    "Regular constraint {source_constraint_id:?} is missing unfixed one-hot member {first_unfixed:?}"
                );
            };
            vec![c]
        } else {
            if actual_linear.linear_terms().next().is_some() {
                crate::bail!(
                    { ?source_constraint_id },
                    "Regular constraint {source_constraint_id:?} contains variables outside the claimed one-hot members"
                );
            }
            if fixed_one_count == 1 {
                vec![crate::coeff!(1.0)]
            } else {
                let Some(d) = actual_linear.get(&LinearMonomial::Constant) else {
                    crate::bail!(
                        { ?source_constraint_id, fixed_one_count },
                        "Regular constraint {source_constraint_id:?} has zero constant, inconsistent with {fixed_one_count} fixed-to-1 one-hot members"
                    );
                };
                if fixed_one_count == 0 {
                    vec![-d]
                } else {
                    let base = d.into_inner() / (fixed_one_count as f64 - 1.0);
                    [base, base.next_down(), base.next_up()]
                        .into_iter()
                        .filter_map(|v| Coefficient::try_from(v).ok())
                        .collect()
                }
            }
        };

        let mut matched_scale = None;
        for scale in candidate_scales {
            let Ok(mut expected) = canonical_one_hot_equality(claimed_members, scale) else {
                continue;
            };
            if expected.partial_evaluate(&fixed_state, atol).is_err() {
                continue;
            }
            if same_linear_equality(source, &expected) {
                matched_scale = Some(scale.into_inner());
                break;
            }
        }
        let Some(c_val) = matched_scale else {
            crate::bail!(
                { ?source_constraint_id },
                "Regular constraint {source_constraint_id:?} does not match a substituted one-hot equality over the claimed members"
            );
        };

        // Evaluate the actual substituted row's residual over domain-consistent
        // binary assignments to `unfixed`.
        let rat = |v: f64| num::BigRational::from_float(v).expect("finite row data and atol");
        let d_val = actual_linear
            .get(&LinearMonomial::Constant)
            .map_or(0.0, |c| c.into_inner());
        let s_min = unfixed
            .iter()
            .filter(|&&u| {
                self.decision_variables()[&u]
                    .check_value_consistency(u, 0.0, atol)
                    .is_err()
            })
            .count();
        let s_max = unfixed
            .iter()
            .filter(|&&u| {
                self.decision_variables()[&u]
                    .check_value_consistency(u, 1.0, atol)
                    .is_ok()
            })
            .count();

        let abs_res_at = |s: usize| {
            let res = if unfixed.is_empty() {
                rat(d_val)
            } else {
                rat(d_val) + rat(s as f64) * rat(c_val)
            };
            if res < rat(0.0) {
                -res
            } else {
                res
            }
        };
        let mut min_abs_res = abs_res_at(s_min).min(abs_res_at(s_max));
        if fixed_one_count <= 1 {
            let s_star = 1 - fixed_one_count;
            if s_min <= s_star && s_star <= s_max {
                min_abs_res = min_abs_res.min(abs_res_at(s_star));
            }
        }

        if min_abs_res > rat(*atol) {
            return Ok(OneHotReificationDecision::Infeasible(
                InfeasibleDetected::one_hot_fixed_values(source_constraint_id),
            ));
        }

        if fixed_one_count >= 2 || (fixed_one_count == 0 && unfixed.is_empty()) {
            crate::bail!(
                { ?source_constraint_id, fixed_one_count, atol = *atol },
                "Substituted one-hot equality {source_constraint_id:?} is within tolerance of zero due to small scaling and cannot be promoted at atol={}",
                *atol
            );
        }

        if fixed_one_count == 1 {
            if s_min > 0 || (s_max >= 1 && abs_res_at(1) <= rat(*atol)) {
                crate::bail!(
                    { ?source_constraint_id, atol = *atol },
                    "Substituted one-hot equality {source_constraint_id:?} does not uniquely force unfixed members to 0 at atol={}",
                    *atol
                );
            }
            let derived_fixings = unfixed.into_iter().map(|u| (u, 0.0)).collect();
            let inactive_one_hot_constraint = OneHotConstraint::new(claimed_members.clone())
                .expect("claimed_members was validated as non-empty");
            return Ok(OneHotReificationDecision::Promotable(
                PromotableOneHotReification::Consumed {
                    inactive_one_hot_constraint,
                    derived_fixings,
                },
            ));
        }

        if unfixed.len() == 1 {
            let u = *unfixed.iter().next().expect("checked singleton unfixed");
            if s_max == 0 || (s_min == 0 && abs_res_at(0) <= rat(*atol)) {
                crate::bail!(
                    { ?source_constraint_id, ?u, atol = *atol },
                    "Substituted one-hot equality {source_constraint_id:?} does not uniquely force {u:?} to 1 at atol={}",
                    *atol
                );
            }
            let inactive_one_hot_constraint = OneHotConstraint::new(claimed_members.clone())
                .expect("claimed_members was validated as non-empty");
            return Ok(OneHotReificationDecision::Promotable(
                PromotableOneHotReification::Consumed {
                    inactive_one_hot_constraint,
                    derived_fixings: BTreeMap::from([(u, 1.0)]),
                },
            ));
        }

        if rat(c_val.abs()) <= rat(*atol) {
            crate::bail!(
                { ?source_constraint_id, scale = c_val, atol = *atol },
                "Substituted one-hot equality {source_constraint_id:?} has scale |{c_val}| <= atol={} and cannot be promoted",
                *atol
            );
        }

        let one_hot_constraint =
            OneHotConstraint::new(unfixed).expect("unfixed support is non-empty");
        Ok(OneHotReificationDecision::Promotable(
            PromotableOneHotReification::Active { one_hot_constraint },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        coeff, linear, quadratic, Constraint, ConstraintContext, DecisionVariable, Function,
        Linear, ModelingLabel, Sense,
    };

    fn variables(ids: impl IntoIterator<Item = u64>) -> VariableIDSet {
        ids.into_iter().map(VariableID::from).collect()
    }

    fn exact_scaled_one_hot(ids: &[u64], coefficient: f64) -> Function {
        let coefficient = Coefficient::try_from(coefficient).unwrap();
        let linear = ids.iter().copied().fold(
            Linear::single_term(LinearMonomial::Constant, -coefficient),
            |sum, id| (sum + Linear::single_term(LinearMonomial::from(id), coefficient)).unwrap(),
        );
        Function::from(linear)
    }

    fn instance_with_source(source: Constraint) -> Instance {
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::binary()),
                (VariableID::from(4), DecisionVariable::integer()),
            ]))
            .active_constraints(BTreeMap::from([(ConstraintID::from(10), source)]))
            .build()
            .unwrap()
    }

    fn batch_instance() -> (Instance, OneHotPromotionRequest) {
        let request = BTreeSet::from([ConstraintID::from(10), ConstraintID::from(20)]);
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::from([
                (
                    ConstraintID::from(10),
                    Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2], 1.0)),
                ),
                (
                    ConstraintID::from(20),
                    Constraint::equal_to_zero(exact_scaled_one_hot(&[2, 3], -2.0)),
                ),
            ]))
            .build()
            .unwrap();
        (instance, request)
    }

    fn request(ids: impl IntoIterator<Item = u64>) -> OneHotPromotionRequest {
        ids.into_iter().map(ConstraintID::from).collect()
    }

    fn assert_atomic_rejection(
        mut instance: Instance,
        source_constraint_id: ConstraintID,
        message: &str,
    ) {
        let regular_before = instance.constraint_collection.clone();
        let one_hot_before = instance.one_hot_constraint_collection.clone();
        let results = instance.promote_one_hot(&BTreeSet::from([source_constraint_id]));
        assert_eq!(results.len(), 1);
        let error = results[&source_constraint_id].as_ref().unwrap_err();
        assert!(
            error.to_string().contains(message),
            "unexpected error: {error:#}"
        );
        assert_eq!(instance.constraint_collection, regular_before);
        assert_eq!(instance.one_hot_constraint_collection, one_hot_before);
    }

    #[test]
    fn converts_v1_hint_to_a_singleton_request_without_using_claimed_members() {
        for (constraint_id, members) in [(0, vec![]), (7, vec![]), (7, vec![2, 1]), (7, vec![1, 1])]
        {
            let request = OneHotPromotionRequest::from(&crate::v1::OneHot {
                constraint_id,
                decision_variables: members,
            });
            assert_eq!(request, BTreeSet::from([ConstraintID::from(constraint_id)]));
        }
    }

    #[test]
    fn promotes_exact_scaled_equality_and_preserves_history_and_context() {
        for coefficient in [1.0, 2.5, -3.0] {
            let mut instance = instance_with_source(Constraint::equal_to_zero(
                exact_scaled_one_hot(&[1, 2, 3], coefficient),
            ));
            let context = ConstraintContext {
                label: ModelingLabel {
                    name: Some("choose".to_string()),
                    subscripts: vec![4, 2],
                    description: Some("exactly one".to_string()),
                    ..Default::default()
                },
                provenance: vec![crate::Provenance::Sos1Constraint(
                    crate::Sos1ConstraintID::from(9),
                )],
            };
            instance
                .set_constraint_context(ConstraintID::from(10), context.clone())
                .unwrap();

            let results = instance.promote_one_hot(&request([10]));

            assert_eq!(
                results[&ConstraintID::from(10)].as_ref().unwrap(),
                &OneHotConstraintID::from(11)
            );
            assert_eq!(results.len(), 1);
            assert!(instance.active_constraints().is_empty());
            assert_eq!(
                instance.active_one_hot_constraints()[&OneHotConstraintID::from(11)].variables,
                variables([1, 2, 3])
            );

            let (_, reason) = &instance.inactive_constraints()[&ConstraintID::from(10)];
            assert_eq!(reason.reason, PROMOTION_REASON);
            assert_eq!(
                reason
                    .parameters
                    .get(TARGET_ID_PARAMETER)
                    .map(String::as_str),
                Some("11")
            );
            assert_eq!(
                instance
                    .constraint_collection()
                    .context()
                    .collect_for(ConstraintID::from(10)),
                context
            );
            assert_eq!(
                instance
                    .one_hot_constraint_context()
                    .collect_for(OneHotConstraintID::from(11)),
                context
            );
        }
    }

    #[test]
    fn batch_promotes_disjoint_rows_with_a_shared_member() {
        let (mut instance, request) = batch_instance();

        let results = instance.promote_one_hot(&request);

        assert_eq!(
            results[&ConstraintID::from(10)].as_ref().unwrap(),
            &OneHotConstraintID::from(21)
        );
        assert_eq!(
            results[&ConstraintID::from(20)].as_ref().unwrap(),
            &OneHotConstraintID::from(22)
        );
        assert_eq!(results.len(), 2);
        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints().len(), 2);
        assert_eq!(instance.active_one_hot_constraints().len(), 2);
        assert_eq!(
            instance.active_one_hot_constraints()[&OneHotConstraintID::from(21)].variables,
            variables([1, 2])
        );
        assert_eq!(
            instance.active_one_hot_constraints()[&OneHotConstraintID::from(22)].variables,
            variables([2, 3])
        );
    }

    #[test]
    fn request_deduplicates_source_ids_by_construction() {
        let request: OneHotPromotionRequest = [
            ConstraintID::from(10),
            ConstraintID::from(10),
            ConstraintID::from(20),
        ]
        .into_iter()
        .collect();

        assert_eq!(
            request,
            BTreeSet::from([ConstraintID::from(10), ConstraintID::from(20)])
        )
    }

    #[test]
    fn empty_request_is_a_no_op() {
        let (mut instance, _) = batch_instance();
        let regular_before = instance.constraint_collection.clone();
        let one_hot_before = instance.one_hot_constraint_collection.clone();

        let results = instance.promote_one_hot(&OneHotPromotionRequest::new());

        assert!(results.is_empty());
        assert_eq!(instance.constraint_collection, regular_before);
        assert_eq!(instance.one_hot_constraint_collection, one_hot_before);
    }

    #[test]
    fn batch_promotes_valid_requests_while_rejecting_individually_invalid_requests() {
        let (mut instance, _) = batch_instance();
        let request = BTreeSet::from([ConstraintID::from(99), ConstraintID::from(20)]);

        let results = instance.promote_one_hot(&request);

        assert_eq!(results.keys().copied().collect::<BTreeSet<_>>(), request);
        assert_eq!(
            results[&ConstraintID::from(20)].as_ref().unwrap(),
            &OneHotConstraintID::from(21)
        );
        assert!(results[&ConstraintID::from(99)]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("was not found"));
        assert_eq!(results.len(), 2);
        assert!(instance
            .active_constraints()
            .contains_key(&ConstraintID::from(10)));
        assert!(!instance
            .active_constraints()
            .contains_key(&ConstraintID::from(20)));
        assert!(instance
            .inactive_constraints()
            .contains_key(&ConstraintID::from(20)));
        assert_eq!(instance.active_one_hot_constraints().len(), 1);
    }

    #[test]
    fn batch_leaves_an_existing_rejected_row_active_while_promoting_a_valid_row() {
        let (mut instance, request) = batch_instance();
        let rejected = Constraint::less_than_or_equal_to_zero(exact_scaled_one_hot(&[1, 2], 1.0));
        instance
            .insert_constraint(ConstraintID::from(10), rejected.clone())
            .unwrap();

        let results = instance.promote_one_hot(&request);

        assert!(results[&ConstraintID::from(10)]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("not an equality-to-zero"));
        assert_eq!(
            results[&ConstraintID::from(20)].as_ref().unwrap(),
            &OneHotConstraintID::from(21)
        );
        assert_eq!(
            instance.active_constraints()[&ConstraintID::from(10)],
            rejected
        );
        assert!(!instance
            .inactive_constraints()
            .contains_key(&ConstraintID::from(10)));
        assert!(instance
            .inactive_constraints()
            .contains_key(&ConstraintID::from(20)));
    }

    #[test]
    fn batch_keeps_individual_rejections_when_id_exhaustion_rejects_valid_rows() {
        let (mut instance, mut request) = batch_instance();
        request.insert(ConstraintID::from(99));
        instance
            .one_hot_constraint_collection
            .insert_active_with_context(
                OneHotConstraintID::from(u64::MAX),
                OneHotConstraint::new(variables([1])).unwrap(),
                ConstraintContext::default(),
            )
            .unwrap();
        let regular_before = instance.constraint_collection.clone();
        let one_hot_before = instance.one_hot_constraint_collection.clone();

        let results = instance.promote_one_hot(&request);

        assert_eq!(results.keys().copied().collect::<BTreeSet<_>>(), request);
        for source_constraint_id in [ConstraintID::from(10), ConstraintID::from(20)] {
            assert!(results[&source_constraint_id]
                .as_ref()
                .unwrap_err()
                .to_string()
                .contains("Cannot allocate OneHot constraint IDs"));
        }
        assert!(results[&ConstraintID::from(99)]
            .as_ref()
            .unwrap_err()
            .to_string()
            .contains("was not found"));
        assert_eq!(instance.constraint_collection, regular_before);
        assert_eq!(instance.one_hot_constraint_collection, one_hot_before);
    }

    #[test]
    fn rejects_missing_wrong_relation_support_or_variable_domain_atomically() {
        let exact = Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2, 3], 1.0));
        assert_atomic_rejection(
            instance_with_source(exact.clone()),
            ConstraintID::from(99),
            "was not found",
        );
        assert_atomic_rejection(
            instance_with_source(Constraint::less_than_or_equal_to_zero(
                exact_scaled_one_hot(&[1, 2, 3], 1.0),
            )),
            ConstraintID::from(10),
            "not an equality-to-zero",
        );
        assert_atomic_rejection(
            instance_with_source(Constraint::equal_to_zero(exact_scaled_one_hot(
                &[1, 2, 4],
                1.0,
            ))),
            ConstraintID::from(10),
            "must be binary",
        );

        let constant_only = Function::from(Linear::single_term(
            LinearMonomial::Constant,
            Coefficient::try_from(-1.0).unwrap(),
        ));
        assert_atomic_rejection(
            instance_with_source(Constraint::equal_to_zero(constant_only)),
            ConstraintID::from(10),
            "has no one-hot members",
        );
    }

    #[test]
    fn rejects_non_exact_coefficients_constant_and_nonlinear_function_atomically() {
        let unequal = Function::from(
            ((linear!(1) + (coeff!(2.0) * linear!(2)).unwrap()).unwrap() + coeff!(-1.0)).unwrap(),
        );
        assert_atomic_rejection(
            instance_with_source(Constraint::equal_to_zero(unequal)),
            ConstraintID::from(10),
            "common coefficient",
        );

        let wrong_constant =
            Function::from(((linear!(1) + linear!(2)).unwrap() + coeff!(-2.0)).unwrap());
        assert_atomic_rejection(
            instance_with_source(Constraint::equal_to_zero(wrong_constant)),
            ConstraintID::from(10),
            "constant coefficient",
        );

        let nonlinear = Function::from(
            (((quadratic!(1) + quadratic!(2)).unwrap() + quadratic!(1, 2)).unwrap() + coeff!(-1.0))
                .unwrap(),
        );
        assert_atomic_rejection(
            instance_with_source(Constraint::equal_to_zero(nonlinear)),
            ConstraintID::from(10),
            "not exactly linear",
        );
    }

    #[test]
    fn reify_and_promote_one_hot_handles_fixed_zero_and_fixed_one_members() {
        let claim = BTreeMap::from([(ConstraintID::from(10), variables([1, 2, 3]))]);

        // x1 = 0 -> promotes to active OneHot({2, 3}).
        {
            let mut instance = instance_with_source(Constraint::equal_to_zero(
                exact_scaled_one_hot(&[1, 2, 3], 2.5),
            ));
            instance
                .partial_evaluate(&crate::v1::State::from_iter([(1, 0.0)]), ATol::default())
                .unwrap();
            let outcomes = instance
                .reify_and_promote_one_hot(&claim, ATol::default())
                .unwrap();
            let id = outcomes[&ConstraintID::from(10)].promoted_id().unwrap();
            assert_eq!(
                instance.active_one_hot_constraints()[&id].variables,
                variables([2, 3])
            );
            assert!(instance.inactive_one_hot_constraints().is_empty());
        }

        // x1 = 0, x3 = 0 -> singleton remainder {2} unit-propagates x2 = 1.0 and consumes OneHot.
        {
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::from(linear!(2)))
                .decision_variables(BTreeMap::from([
                    (VariableID::from(1), DecisionVariable::binary()),
                    (VariableID::from(2), DecisionVariable::binary()),
                    (VariableID::from(3), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([(
                    ConstraintID::from(10),
                    Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2, 3], -3.0)),
                )]))
                .build()
                .unwrap();
            instance
                .partial_evaluate(
                    &crate::v1::State::from_iter([(1, 0.0), (3, 0.0)]),
                    ATol::default(),
                )
                .unwrap();
            let outcomes = instance
                .reify_and_promote_one_hot(&claim, ATol::default())
                .unwrap();
            let id = outcomes[&ConstraintID::from(10)].promoted_id().unwrap();
            assert!(instance.active_one_hot_constraints().is_empty());
            assert_eq!(
                instance.inactive_one_hot_constraints()[&id].0.variables,
                variables([1, 2, 3])
            );
            assert_eq!(
                instance.inactive_one_hot_constraints()[&id].1.reason,
                "ommx.Instance.partial_evaluate"
            );
            assert_eq!(
                instance.fixed_decision_variable_value(VariableID::from(2)),
                Some(1.0)
            );
            assert_eq!(instance.objective(), &Function::from(coeff!(1.0)));
        }

        // x1 = 1 -> unit-propagates x2 = 0.0, x3 = 0.0, substitutes into objective & other rows.
        {
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::from((linear!(2) + linear!(3)).unwrap()))
                .decision_variables(BTreeMap::from([
                    (VariableID::from(1), DecisionVariable::binary()),
                    (VariableID::from(2), DecisionVariable::binary()),
                    (VariableID::from(3), DecisionVariable::binary()),
                    (VariableID::from(4), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        ConstraintID::from(10),
                        Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2, 3], 1.0)),
                    ),
                    (
                        ConstraintID::from(20),
                        Constraint::less_than_or_equal_to_zero(Function::from(
                            ((linear!(2) + linear!(4)).unwrap() + coeff!(-1.0)).unwrap(),
                        )),
                    ),
                ]))
                .build()
                .unwrap();

            let mut reference = instance.clone();
            reference
                .promote_one_hot(&BTreeSet::from([ConstraintID::from(10)]))
                .into_values()
                .next()
                .unwrap()
                .unwrap();
            reference
                .partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();

            instance
                .partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();
            let outcomes = instance
                .reify_and_promote_one_hot(&claim, ATol::default())
                .unwrap();
            let id = outcomes[&ConstraintID::from(10)].promoted_id().unwrap();
            assert_eq!(id, OneHotConstraintID::from(21));
            assert_eq!(
                instance.fixed_decision_variables(),
                reference.fixed_decision_variables()
            );
            assert_eq!(
                instance.active_constraints(),
                reference.active_constraints()
            );
            assert_eq!(
                instance.active_one_hot_constraints(),
                reference.active_one_hot_constraints()
            );
            assert_eq!(
                instance.inactive_one_hot_constraints(),
                reference.inactive_one_hot_constraints()
            );
            assert_eq!(instance.objective(), reference.objective());
            let sol = instance
                .evaluate(&crate::v1::State::from_iter([(4, 1.0)]), ATol::default())
                .unwrap();
            assert!(sol.feasible());
        }

        // All fixed validly (x1 = 1, x2 = 0, x3 = 0 -> 0 == 0) -> Consumed.
        {
            let mut instance = instance_with_source(Constraint::equal_to_zero(
                exact_scaled_one_hot(&[1, 2, 3], 0.5),
            ));
            instance
                .partial_evaluate(
                    &crate::v1::State::from_iter([(1, 1.0), (2, 0.0), (3, 0.0)]),
                    ATol::default(),
                )
                .unwrap();
            let outcomes = instance
                .reify_and_promote_one_hot(&claim, ATol::default())
                .unwrap();
            let id = outcomes[&ConstraintID::from(10)].promoted_id().unwrap();
            assert_eq!(
                instance.inactive_one_hot_constraints()[&id].0.variables,
                variables([1, 2, 3])
            );
        }
    }

    #[test]
    fn reify_and_promote_one_hot_distinguishes_infeasible_and_invalid_requests() {
        let claim = BTreeMap::from([(ConstraintID::from(10), variables([1, 2, 3]))]);

        // All fixed to 0 -> Infeasible(OneHotFixedValues), row kept active.
        {
            let mut instance = instance_with_source(Constraint::equal_to_zero(
                exact_scaled_one_hot(&[1, 2, 3], 0.1),
            ));
            instance
                .partial_evaluate(
                    &crate::v1::State::from_iter([(1, 0.0), (2, 0.0), (3, 0.0)]),
                    ATol::default(),
                )
                .unwrap();
            let before = instance.clone();
            let outcomes = instance
                .reify_and_promote_one_hot(&claim, ATol::default())
                .unwrap();
            assert_eq!(
                outcomes[&ConstraintID::from(10)].infeasible(),
                Some(&InfeasibleDetected::OneHotFixedValues {
                    constraint_id: ConstraintID::from(10),
                })
            );
            assert_eq!(instance, before);
        }

        // Two fixed to 1 with unfixed x3, and all three fixed to 1 with non-dyadic scale 0.1.
        for fixed in [vec![(1, 1.0), (2, 1.0)], vec![(1, 1.0), (2, 1.0), (3, 1.0)]] {
            let mut instance = instance_with_source(Constraint::equal_to_zero(
                exact_scaled_one_hot(&[1, 2, 3], 0.1),
            ));
            instance
                .partial_evaluate(&crate::v1::State::from_iter(fixed), ATol::default())
                .unwrap();
            let before = instance.clone();
            let outcomes = instance
                .reify_and_promote_one_hot(&claim, ATol::default())
                .unwrap();
            assert!(outcomes[&ConstraintID::from(10)].is_infeasible());
            assert_eq!(instance, before);
        }

        // User-written x2 + x3 == 0 (even when unrelated x1 = 1 is fixed!) claimed over {2, 3} -> Rejected.
        {
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (VariableID::from(1), DecisionVariable::binary()),
                    (VariableID::from(2), DecisionVariable::binary()),
                    (VariableID::from(3), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([(
                    ConstraintID::from(10),
                    Constraint::equal_to_zero(Function::from((linear!(2) + linear!(3)).unwrap())),
                )]))
                .build()
                .unwrap();
            instance
                .partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();
            let outcomes = instance
                .reify_and_promote_one_hot(
                    &BTreeMap::from([(ConstraintID::from(10), variables([2, 3]))]),
                    ATol::default(),
                )
                .unwrap();
            assert!(outcomes[&ConstraintID::from(10)].is_rejected());
        }

        // User-written 2-hot x1 + x2 - 2 == 0 with (1, 1) -> 0 == 0 or (1, 0) -> -1 == 0 -> Rejected (never Infeasible!).
        for (v1, v2) in [(1.0, 1.0), (1.0, 0.0)] {
            let two_hot =
                Function::from(((linear!(1) + linear!(2)).unwrap() + coeff!(-2.0)).unwrap());
            let mut instance = instance_with_source(Constraint::equal_to_zero(two_hot));
            instance
                .partial_evaluate(
                    &crate::v1::State::from_iter([(1, v1), (2, v2)]),
                    ATol::default(),
                )
                .unwrap();
            let outcomes = instance
                .reify_and_promote_one_hot(
                    &BTreeMap::from([(ConstraintID::from(10), variables([1, 2]))]),
                    ATol::default(),
                )
                .unwrap();
            assert!(
                outcomes[&ConstraintID::from(10)].is_rejected(),
                "expected Rejected for 2-hot at ({v1}, {v2}), got {:?}",
                outcomes[&ConstraintID::from(10)]
            );
        }
    }

    #[test]
    fn reify_and_promote_one_hot_cascades_and_reports_propagation_conflicts_without_cloning() {
        // Valid cascade: {1, 2} with x1 = 1 fixes x2 = 0 -> {2, 3} fixes x3 = 1 -> indicator triggers.
        {
            let ind_id = crate::IndicatorConstraintID::from(30);
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (VariableID::from(1), DecisionVariable::binary()),
                    (VariableID::from(2), DecisionVariable::binary()),
                    (VariableID::from(3), DecisionVariable::binary()),
                    (VariableID::from(4), DecisionVariable::continuous()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        ConstraintID::from(10),
                        Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2], 1.0)),
                    ),
                    (
                        ConstraintID::from(20),
                        Constraint::equal_to_zero(exact_scaled_one_hot(&[2, 3], 1.0)),
                    ),
                ]))
                .active_indicator_constraints(BTreeMap::from([(
                    ind_id,
                    crate::IndicatorConstraint::new(
                        VariableID::from(3),
                        Equality::LessThanOrEqualToZero,
                        Function::from((linear!(4) + coeff!(-5.0)).unwrap()),
                        crate::IndicatorTriggerValue::One,
                    ),
                )]))
                .build()
                .unwrap();
            instance
                .partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), ATol::default())
                .unwrap();

            let request = BTreeMap::from([
                (ConstraintID::from(10), variables([1, 2])),
                (ConstraintID::from(20), variables([2, 3])),
            ]);
            let outcomes = instance
                .reify_and_promote_one_hot(&request, ATol::default())
                .unwrap();
            assert!(outcomes.values().all(|o| o.is_promoted()));
            assert_eq!(
                instance.fixed_decision_variables(),
                BTreeMap::from([
                    (VariableID::from(1), 1.0),
                    (VariableID::from(2), 0.0),
                    (VariableID::from(3), 1.0),
                ])
            );
            assert!(instance.active_indicator_constraints().is_empty());
            assert_eq!(instance.active_constraints().len(), 1);
        }

        // Conflicting cascade: {1, 2} with x1 = 1 forces x2 = 0; {2, 3} with x3 = 0 forces x2 = 1.
        {
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (VariableID::from(1), DecisionVariable::binary()),
                    (VariableID::from(2), DecisionVariable::binary()),
                    (VariableID::from(3), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([
                    (
                        ConstraintID::from(10),
                        Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2], 1.0)),
                    ),
                    (
                        ConstraintID::from(20),
                        Constraint::equal_to_zero(exact_scaled_one_hot(&[2, 3], 1.0)),
                    ),
                ]))
                .build()
                .unwrap();
            instance
                .partial_evaluate(
                    &crate::v1::State::from_iter([(1, 1.0), (3, 0.0)]),
                    ATol::default(),
                )
                .unwrap();
            let before = instance.clone();
            let request = BTreeMap::from([
                (ConstraintID::from(10), variables([1, 2])),
                (ConstraintID::from(20), variables([2, 3])),
            ]);
            let err = instance
                .reify_and_promote_one_hot(&request, ATol::default())
                .unwrap_err();
            let signal = err.downcast_ref::<InfeasibleDetected>().unwrap();
            let InfeasibleDetected::PromotionPropagation { reason, .. } = signal else {
                panic!("expected PromotionPropagation, got {signal:?}");
            };
            assert!(reason.contains("VariableID(2)"), "reason={reason}");
            assert_eq!(instance, before);
        }
    }

    mod proptests {
        use super::*;
        use proptest::prelude::*;

        #[derive(Debug, Clone)]
        enum RowSpec {
            ValidOneHot { members: Vec<u64>, scale: f64 },
            WrongConstant { members: Vec<u64> },
            Inequality { members: Vec<u64> },
            IncludesInteger { members: Vec<u64> },
        }

        fn row_spec_strategy() -> impl Strategy<Value = RowSpec> {
            let subset = proptest::collection::btree_set(1u64..=5, 1..=4)
                .prop_map(|s| s.into_iter().collect::<Vec<_>>());
            let scale = prop_oneof![Just(1.0), Just(-1.0), Just(2.5), Just(-0.25)];
            prop_oneof![
                (subset.clone(), scale)
                    .prop_map(|(members, scale)| RowSpec::ValidOneHot { members, scale }),
                subset
                    .clone()
                    .prop_map(|members| RowSpec::WrongConstant { members }),
                subset
                    .clone()
                    .prop_map(|members| RowSpec::Inequality { members }),
                subset.prop_map(|mut members| {
                    members.push(6);
                    RowSpec::IncludesInteger { members }
                }),
            ]
        }

        proptest! {
            #[test]
            fn no_fixed_values_coincides_with_promote_one_hot(
                specs in proptest::collection::vec(row_spec_strategy(), 0..=6),
                fix_unrelated in any::<bool>(),
            ) {
                let mut dvars = BTreeMap::new();
                for id in 1u64..=5 {
                    dvars.insert(VariableID::from(id), DecisionVariable::binary());
                }
                dvars.insert(VariableID::from(6), DecisionVariable::integer());
                dvars.insert(VariableID::from(99), DecisionVariable::binary());

                let mut active_constraints = BTreeMap::new();
                let mut plain_req = OneHotPromotionRequest::new();
                let mut reified_req = ReifiedOneHotPromotionRequest::new();

                for (idx, spec) in specs.into_iter().enumerate() {
                    let cid = ConstraintID::from(10 + idx as u64);
                    let (constraint, claimed) = match spec {
                        RowSpec::ValidOneHot { members, scale } => (
                            Constraint::equal_to_zero(exact_scaled_one_hot(&members, scale)),
                            variables(members),
                        ),
                        RowSpec::WrongConstant { members } => {
                            let f = members.iter().copied().fold(
                                Linear::single_term(LinearMonomial::Constant, coeff!(-2.0)),
                                |acc, m| (acc + Linear::single_term(LinearMonomial::from(m), coeff!(1.0))).unwrap(),
                            );
                            (Constraint::equal_to_zero(Function::from(f)), variables(members))
                        }
                        RowSpec::Inequality { members } => (
                            Constraint::less_than_or_equal_to_zero(exact_scaled_one_hot(&members, 1.0)),
                            variables(members),
                        ),
                        RowSpec::IncludesInteger { members } => (
                            Constraint::equal_to_zero(exact_scaled_one_hot(&members, 1.0)),
                            variables(members),
                        ),
                    };
                    active_constraints.insert(cid, constraint);
                    plain_req.insert(cid);
                    reified_req.insert(cid, claimed);
                }

                let mut fixed = BTreeMap::new();
                if fix_unrelated {
                    fixed.insert(VariableID::from(99), 1.0);
                }

                let base = Instance::builder()
                    .sense(Sense::Minimize)
                    .objective(Function::from(linear!(1)))
                    .decision_variables(dvars)
                    .fixed_decision_variable_values(fixed)
                    .active_constraints(active_constraints)
                    .build()
                    .unwrap();

                let mut plain_inst = base.clone();
                let plain_out = plain_inst.promote_one_hot(&plain_req);

                let mut reified_inst = base;
                let reified_out = reified_inst
                    .reify_and_promote_one_hot(&reified_req, ATol::default())
                    .unwrap();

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

    #[test]
    fn reify_one_hot_tiny_scale_uses_substituted_row_residual() {
        // 1e-7 * (x1 + x2 + x3 - 1) = 0 with x1 = 1, x2 = 1 -> substituted row 1e-7 * x3 + 1e-7 = 0.
        let make_tiny_three = || {
            Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), DecisionVariable::binary()),
                    (2.into(), DecisionVariable::binary()),
                    (3.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([(
                    100.into(),
                    Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2, 3], 1e-7)),
                )]))
                .build()
                .unwrap()
        };
        let req3 = BTreeMap::from([(ConstraintID::from(100), variables([1, 2, 3]))]);

        // At atol = 1e-6, x3 = 0 has residual 1e-7 <= 1e-6 (feasible), so must NOT report Infeasible.
        {
            let atol = ATol::new(1e-6).unwrap();
            let mut inst = make_tiny_three();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 1.0), (2, 1.0)]), atol)
                .unwrap();
            assert!(inst
                .evaluate(&crate::v1::State::from_iter([(3, 0.0)]), atol)
                .unwrap()
                .feasible());
            let snap = inst.clone();
            let out = inst.reify_and_promote_one_hot(&req3, atol).unwrap();
            assert!(out[&100.into()].is_rejected());
            assert_eq!(inst, snap);
        }

        // At atol = 1e-8, min |residual| is 1e-7 > 1e-8 (genuinely infeasible), so reports Infeasible.
        {
            let tight = ATol::new(1e-8).unwrap();
            let mut inst = make_tiny_three();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 1.0), (2, 1.0)]), tight)
                .unwrap();
            assert!(!inst
                .evaluate(&crate::v1::State::from_iter([(3, 0.0)]), tight)
                .unwrap()
                .feasible());
            let snap = inst.clone();
            let out = inst.reify_and_promote_one_hot(&req3, tight).unwrap();
            assert!(out[&100.into()].is_infeasible());
            assert_eq!(inst, snap);
        }

        // 1e-7 * (x1 + x2 - 1) = 0 with x1 = 1 -> 1e-7 * x2 = 0 accepts both x2 = 0 and x2 = 1 at 1e-6.
        {
            let atol = ATol::new(1e-6).unwrap();
            let mut inst = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero)
                .decision_variables(BTreeMap::from([
                    (1.into(), DecisionVariable::binary()),
                    (2.into(), DecisionVariable::binary()),
                ]))
                .active_constraints(BTreeMap::from([(
                    100.into(),
                    Constraint::equal_to_zero(exact_scaled_one_hot(&[1, 2], 1e-7)),
                )]))
                .build()
                .unwrap();
            inst.partial_evaluate(&crate::v1::State::from_iter([(1, 1.0)]), atol)
                .unwrap();
            assert!(inst
                .evaluate(&crate::v1::State::from_iter([(2, 1.0)]), atol)
                .unwrap()
                .feasible());
            let snap = inst.clone();
            let out = inst
                .reify_and_promote_one_hot(
                    &BTreeMap::from([(ConstraintID::from(100), variables([1, 2]))]),
                    atol,
                )
                .unwrap();
            assert!(out[&100.into()].is_rejected());
            assert_eq!(inst, snap);
        }
    }

    #[test]
    fn reify_one_hot_bruteforce_preserves_feasible_set() {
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

        fn enumerate_sets(
            inst: &Instance,
            n: u64,
            atol: ATol,
        ) -> (BTreeSet<Vec<i64>>, BTreeSet<Vec<i64>>) {
            let active: Vec<VariableID> = inst.active_decision_variable_ids().into_iter().collect();
            let mut full = BTreeSet::new();
            let mut relaxed = BTreeSet::new();
            for mask in 0..(1_u64 << active.len()) {
                let st = crate::v1::State::from_iter(
                    active
                        .iter()
                        .enumerate()
                        .map(|(i, id)| (id.into_inner(), ((mask >> i) & 1) as f64)),
                );
                let sol = inst.evaluate(&st, atol).unwrap();
                let s = sol.state();
                let key: Vec<i64> = (1..=n).map(|m| s.entries[&m].round() as i64).collect();
                if sol.feasible() {
                    full.insert(key.clone());
                }
                if sol.feasible_relaxed() {
                    relaxed.insert(key);
                }
            }
            (full, relaxed)
        }

        let atol = ATol::default();
        let mut rng = Rng(0x1234_5678_9ABC_DEF1);
        let n = 6_u64;
        for case in 0..1500 {
            let dvars: BTreeMap<VariableID, DecisionVariable> = (1..=n)
                .map(|i| (VariableID::from(i), DecisionVariable::binary()))
                .collect();
            let mut rows = BTreeMap::new();
            let mut req = ReifiedOneHotPromotionRequest::new();
            for r in 0..(1 + rng.pick(3)) {
                let mut ms = VariableIDSet::new();
                for i in 1..=n {
                    if rng.pick(3) == 0 {
                        ms.insert(i.into());
                    }
                }
                if ms.is_empty() {
                    continue;
                }
                let c = [1.0, 2.0, -3.0, 1e-7][rng.pick(4) as usize];
                let rhs_k = if rng.pick(6) == 0 { 2.0 } else { 1.0 };
                let f = ms.iter().fold(
                    Linear::single_term(
                        LinearMonomial::Constant,
                        Coefficient::try_from(-c * rhs_k).unwrap(),
                    ),
                    |s, &id| {
                        (s + Linear::single_term(
                            LinearMonomial::Variable(id),
                            Coefficient::try_from(c).unwrap(),
                        ))
                        .unwrap()
                    },
                );
                let cid = ConstraintID::from(100 + r);
                rows.insert(cid, Constraint::equal_to_zero(Function::from(f)));
                req.insert(cid, ms);
            }
            let mut builder = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::Zero);
            if rng.pick(2) == 0 {
                let mut s = BTreeSet::new();
                for i in 1..=n {
                    if rng.pick(2) == 0 {
                        s.insert(VariableID::from(i));
                    }
                }
                if !s.is_empty() {
                    builder = builder.active_sos1_constraints(BTreeMap::from([(
                        crate::Sos1ConstraintID::from(900),
                        crate::Sos1Constraint::new(s).unwrap(),
                    )]));
                }
            }
            let mut inst = builder
                .decision_variables(dvars)
                .active_constraints(rows)
                .build()
                .unwrap();
            let fix: Vec<(u64, f64)> = (1..=n)
                .filter_map(|i| match rng.pick(5) {
                    0 => Some((i, 0.0)),
                    1 => Some((i, 1.0)),
                    _ => None,
                })
                .collect();
            if fix.is_empty() && req.values().any(|ms| ms.len() >= 2) {
                // Skip pure unfixed tiny-scale rows where plain promote_one_hot intentionally
                // changes approximate tolerance classification (documented on module).
                let has_tiny = inst.active_constraints().values().any(|c| {
                    c.function()
                        .as_linear()
                        .and_then(|l| l.linear_terms().next())
                        .is_some_and(|(_, coeff)| coeff.into_inner().abs() <= *atol)
                });
                if has_tiny {
                    continue;
                }
            }
            if inst
                .partial_evaluate(&crate::v1::State::from_iter(fix.clone()), atol)
                .is_err()
            {
                continue;
            }
            // Also skip mixed batches where an untouched tiny-scale row sits alongside a fixed row.
            let has_untouched_tiny = req.iter().any(|(cid, ms)| {
                !ms.iter()
                    .any(|m| inst.fixed_decision_variable_values().contains_key(m))
                    && inst
                        .active_constraints()
                        .get(cid)
                        .and_then(|c| c.function().as_linear())
                        .and_then(|l| l.linear_terms().next())
                        .is_some_and(|(_, coeff)| coeff.into_inner().abs() <= *atol)
            });
            if has_untouched_tiny {
                continue;
            }

            let (before, _) = enumerate_sets(&inst, n, atol);
            let snap = inst.clone();
            match inst.reify_and_promote_one_hot(&req, atol) {
                Err(e) => {
                    assert_eq!(inst, snap, "case {case}: Err mutated instance");
                    assert!(
                        before.is_empty(),
                        "case {case}: Err {e:#} despite feasible points {before:?} (fix={fix:?})"
                    );
                }
                Ok(out) => {
                    for (cid, o) in &out {
                        if o.is_infeasible() {
                            assert!(
                                before.is_empty(),
                                "case {case}: false Infeasible on {cid:?} (fix={fix:?}, before={before:?})"
                            );
                        }
                    }
                    if !out.values().any(|o| o.is_promoted()) {
                        assert_eq!(inst, snap, "case {case}: mutated without promotion");
                    }
                    let (full, relaxed) = enumerate_sets(&inst, n, atol);
                    assert_eq!(full, before, "case {case}: full feasible set mismatch");
                    assert_eq!(
                        relaxed, before,
                        "case {case}: relaxed feasible set mismatch"
                    );
                }
            }
        }
    }
}
