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

use super::Instance;
use crate::{
    Coefficient, ConstraintContext, ConstraintID, Equality, InactiveConstraintMetadata, Kind,
    LinearMonomial, OneHotConstraint, OneHotConstraintID, VariableID, VariableIDSet,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const PROMOTION_REASON: &str = "promoted validated one-hot equality";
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
}
