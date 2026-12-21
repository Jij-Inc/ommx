use ommx::{
    coeff, Bound, Constraint, ConstraintID, DecisionVariable, Function, Instance, Kind, Linear,
    LinearMonomial, Sense, Sos1BigMPromotion, Sos1BigMPromotionBatchRejected,
    Sos1BigMPromotionPlan, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim, Sos1ConstraintID,
    VariableID,
};
use std::collections::BTreeMap;

fn term(id: u64, coefficient: f64) -> Linear {
    Linear::single_term(
        LinearMonomial::Variable(VariableID::from(id)),
        ommx::Coefficient::try_from(coefficient).unwrap(),
    )
}

#[test]
fn public_api_promotes_a_checked_mixed_selector_formulation() {
    let upper_id = ConstraintID::from(100);
    let lower_id = ConstraintID::from(101);
    let cardinality_id = ConstraintID::from(102);
    let upper = Constraint::less_than_or_equal_to_zero(Function::from(
        (term(1, 1.0) + term(10, -3.0)).unwrap(),
    ));
    let lower = Constraint::less_than_or_equal_to_zero(Function::from(
        (term(10, -2.0) + term(1, -1.0)).unwrap(),
    ));
    let cardinality = Constraint::less_than_or_equal_to_zero(Function::from(
        ((term(0, 1.0) + term(10, 1.0)).unwrap() + Linear::from(coeff!(-1.0))).unwrap(),
    ));

    let mut instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([
            (VariableID::from(0), DecisionVariable::binary()),
            (
                VariableID::from(1),
                DecisionVariable::new(
                    Kind::Integer,
                    Bound::new(-2.0, 3.0).unwrap(),
                    Default::default(),
                )
                .unwrap(),
            ),
            (VariableID::from(10), DecisionVariable::binary()),
        ]),
        BTreeMap::from([
            (upper_id, upper),
            (lower_id, lower),
            (cardinality_id, cardinality),
        ]),
    )
    .unwrap();
    let request: Sos1BigMPromotionRequest = BTreeMap::from([(
        cardinality_id,
        BTreeMap::from([
            (VariableID::from(0), Sos1BigMSelectorClaim::Reused),
            (
                VariableID::from(1),
                Sos1BigMSelectorClaim::Fresh {
                    selector: VariableID::from(10),
                    upper_link: Some(upper_id),
                    lower_link: Some(lower_id),
                },
            ),
        ]),
    )]);
    assert_eq!(request[&cardinality_id].len(), 2);

    let plan: Sos1BigMPromotionPlan<'_> = instance.plan_promote_sos1_big_m(&request);
    assert!(plan.is_fully_valid());
    assert_eq!(plan.rejections().count(), 0);
    let outcomes: Sos1BigMPromotion = plan.apply();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(
        *outcomes[&cardinality_id].as_ref().unwrap(),
        Sos1ConstraintID::from(103)
    );
    assert_eq!(instance.inactive_constraints().len(), 3);

    let restored = Instance::from_v2_bytes(&instance.to_v2_bytes()).unwrap();
    assert_eq!(restored, instance);
}

#[test]
fn public_api_promotes_independent_requests_with_a_shared_member() {
    let member = VariableID::from(1);
    let selectors = [VariableID::from(10), VariableID::from(11)];
    let row_ids = [
        [
            ConstraintID::from(100),
            ConstraintID::from(101),
            ConstraintID::from(102),
        ],
        [
            ConstraintID::from(200),
            ConstraintID::from(201),
            ConstraintID::from(202),
        ],
    ];
    let mut constraints = BTreeMap::new();
    let mut request = Sos1BigMPromotionRequest::new();
    for (selector, [upper, lower, cardinality]) in selectors.into_iter().zip(row_ids) {
        constraints.insert(
            upper,
            Constraint::less_than_or_equal_to_zero(Function::from(
                (term(member.into_inner(), 1.0) + term(selector.into_inner(), -3.0)).unwrap(),
            )),
        );
        constraints.insert(
            lower,
            Constraint::less_than_or_equal_to_zero(Function::from(
                (term(member.into_inner(), -1.0) + term(selector.into_inner(), -2.0)).unwrap(),
            )),
        );
        constraints.insert(
            cardinality,
            Constraint::less_than_or_equal_to_zero(Function::from(
                (term(selector.into_inner(), 1.0) + Linear::from(coeff!(-1.0))).unwrap(),
            )),
        );
        request.insert(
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
    let mut instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([
            (
                member,
                DecisionVariable::new(
                    Kind::Integer,
                    Bound::new(-2.0, 3.0).unwrap(),
                    Default::default(),
                )
                .unwrap(),
            ),
            (selectors[0], DecisionVariable::binary()),
            (selectors[1], DecisionVariable::binary()),
        ]),
        constraints,
    )
    .unwrap();

    let before = instance.clone();
    let mut invalid_request = request.clone();
    invalid_request.insert(ConstraintID::from(0), BTreeMap::new());
    invalid_request.insert(ConstraintID::from(u64::MAX), BTreeMap::new());
    let error = instance
        .promote_sos1_big_m_if_fully_valid(&invalid_request)
        .unwrap_err();
    let rejected = error
        .downcast_ref::<Sos1BigMPromotionBatchRejected>()
        .expect("the public signal remains downcastable");
    assert_eq!(rejected.request_count(), 4);
    assert_eq!(
        rejected.rejections().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![ConstraintID::from(0), ConstraintID::from(u64::MAX)]
    );
    assert_eq!(instance, before);

    let promotions: Sos1BigMPromotion = instance
        .promote_sos1_big_m_if_fully_valid(&request)
        .unwrap();

    assert_eq!(
        promotions.keys().collect::<Vec<_>>(),
        request.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        promotions
            .values()
            .map(|result| *result.as_ref().unwrap())
            .collect::<Vec<_>>(),
        vec![Sos1ConstraintID::from(203), Sos1ConstraintID::from(204)]
    );
    assert!(instance.active_constraints().is_empty());
    assert_eq!(instance.inactive_constraints().len(), 6);
    assert_eq!(instance.active_sos1_constraints().len(), 2);
}

#[test]
fn public_reify_and_promote_apis_cascade_and_detect_infeasibility() {
    use ommx::{ATol, Evaluate, InfeasibleDetected, ReifiedOneHotPromotionRequest};

    // Promote OneHot({0, 2}) first, then fix selector 10 = 1 and 0 = 0 via partial_evaluate,
    // then reify_and_promote_sos1_big_m on SOS1(x1, x2) where x2 = 2 is binary Reused:
    // SOS1(10=1, 2) forces 2 = 0, which conflicts with OneHot({2}) (all fixed to 0)!
    let mut instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([
            (VariableID::from(0), DecisionVariable::binary()),
            (
                VariableID::from(1),
                DecisionVariable::new(
                    Kind::Integer,
                    Bound::new(0.0, 5.0).unwrap(),
                    ATol::default(),
                )
                .unwrap(),
            ),
            (VariableID::from(2), DecisionVariable::binary()),
            (VariableID::from(10), DecisionVariable::binary()),
        ]),
        BTreeMap::from([
            (
                ConstraintID::from(50),
                Constraint::equal_to_zero(Function::from(
                    ((term(0, 1.0) + term(2, 1.0)).unwrap() + Linear::from(coeff!(-1.0))).unwrap(),
                )),
            ),
            (
                ConstraintID::from(100),
                Constraint::less_than_or_equal_to_zero(Function::from(
                    (term(1, 1.0) + term(10, -5.0)).unwrap(),
                )),
            ),
            (
                ConstraintID::from(102),
                Constraint::less_than_or_equal_to_zero(Function::from(
                    ((term(10, 1.0) + term(2, 1.0)).unwrap() + Linear::from(coeff!(-1.0))).unwrap(),
                )),
            ),
        ]),
    )
    .unwrap();

    instance
        .partial_evaluate(&ommx::v1::State::from_iter([(10, 1.0)]), ATol::default())
        .unwrap();

    // First promote OneHot({0, 2}) via public reify_and_promote_one_hot -> active OneHot({0, 2}).
    let oh_req: ReifiedOneHotPromotionRequest = BTreeMap::from([(
        ConstraintID::from(50),
        [VariableID::from(0), VariableID::from(2)]
            .into_iter()
            .collect(),
    )]);
    let oh_out = instance
        .reify_and_promote_one_hot(&oh_req, ATol::default())
        .unwrap();
    let oh_id = oh_out[&ConstraintID::from(50)].promoted_id().unwrap();
    assert_eq!(instance.active_one_hot_constraints().len(), 1);

    // Next reify_and_promote_sos1_big_m: 10=1 forces 2=0, cascading into OneHot({0, 2}) -> fixes 0=1!
    let sos1_req: Sos1BigMPromotionRequest = BTreeMap::from([(
        ConstraintID::from(102),
        BTreeMap::from([
            (
                VariableID::from(1),
                Sos1BigMSelectorClaim::FreshIfIsolated {
                    selector: VariableID::from(10),
                    upper_link: Some(ConstraintID::from(100)),
                    lower_link: None,
                },
            ),
            (VariableID::from(2), Sos1BigMSelectorClaim::Reused),
        ]),
    )]);
    let mut conflict_case = instance.clone();
    // Fix 0 = 0 on conflict_case? Note 0 is in OneHot({0, 2}), so partial_evaluate({0: 0}) fixes 2 = 1;
    // instead add a second SOS1 forcing 0 = 0 in the same batch to trigger OneHot({0, 2}) emptiness!
    conflict_case
        .insert_constraint(
            ConstraintID::from(202),
            Constraint::less_than_or_equal_to_zero(Function::from(term(0, 1.0))),
        )
        .unwrap();
    let mut conflict_sos1_req = sos1_req.clone();
    conflict_sos1_req.insert(
        ConstraintID::from(202),
        BTreeMap::from([
            (VariableID::from(10), Sos1BigMSelectorClaim::Reused),
            (VariableID::from(0), Sos1BigMSelectorClaim::Reused),
        ]),
    );
    let snapshot = conflict_case.clone();
    let err = conflict_case
        .reify_and_promote_sos1_big_m(&conflict_sos1_req, ATol::default())
        .unwrap_err();
    let signal = err.downcast_ref::<InfeasibleDetected>().unwrap();
    let InfeasibleDetected::PromotionPropagation { reason, .. } = signal else {
        panic!("expected PromotionPropagation, got {signal:?}");
    };
    assert!(
        reason.contains(&format!("{oh_id:?}")),
        "expected emptied OneHot ID in reason, got: {reason}"
    );
    assert_eq!(conflict_case, snapshot);

    // Valid cascade on `instance`: SOS1 fixes 2 = 0, OneHot({0, 2}) unit-propagates 0 = 1!
    let sos1_out = instance
        .reify_and_promote_sos1_big_m(&sos1_req, ATol::default())
        .unwrap();
    assert!(sos1_out[&ConstraintID::from(102)].is_promoted());
    assert_eq!(
        instance.fixed_decision_variables(),
        BTreeMap::from([
            (VariableID::from(0), 1.0),
            (VariableID::from(2), 0.0),
            (VariableID::from(10), 1.0),
        ])
    );
    assert!(instance.active_one_hot_constraints().is_empty());
    assert!(instance.inactive_one_hot_constraints().contains_key(&oh_id));
}
