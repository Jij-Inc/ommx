use super::*;

#[test]
fn indicators_use_the_final_fixings_in_indicator_id_order() {
    use crate::{Equality, IndicatorTriggerValue, OneHotConstraint, Sos1Constraint};

    // SOS1 fixes x1 in the first round. Only the next OneHot pass fixes x2.
    // The lower-ID indicator thus triggers later than the one using x0.
    let indicator = |trigger: u64| {
        IndicatorConstraint::new(
            trigger.into(),
            Equality::EqualToZero,
            linear!(1).into(),
            IndicatorTriggerValue::One,
        )
    };
    let source = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([
            (0.into(), DecisionVariable::binary()),
            (1.into(), DecisionVariable::binary()),
            (2.into(), DecisionVariable::binary()),
            (3.into(), DecisionVariable::continuous()),
        ]))
        .active_constraints(BTreeMap::new())
        .active_sos1_constraints(BTreeMap::from([(
            7.into(),
            Sos1Constraint::new([0.into(), 1.into()].into()).unwrap(),
        )]))
        .active_one_hot_constraints(BTreeMap::from([(
            8.into(),
            OneHotConstraint::new([1.into(), 2.into()].into()).unwrap(),
        )]))
        .active_indicator_constraints(BTreeMap::from([
            (9.into(), indicator(2)),
            (10.into(), indicator(0)),
            // Substituting x3 before learning x2 = 1 would overflow. The
            // final trigger is off, so this body must never be substituted.
            (
                11.into(),
                IndicatorConstraint::new(
                    2.into(),
                    Equality::EqualToZero,
                    (coeff!(f64::MAX) * linear!(3)).unwrap().into(),
                    IndicatorTriggerValue::Zero,
                ),
            ),
        ]))
        .build()
        .unwrap();
    let state = v1::State::from_iter([(0, 1.0), (3, 2.0)]);
    let mut borrowed = source.clone();
    borrowed.partial_evaluate(&state, ATol::default()).unwrap();
    let consumed = source
        .clone()
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();
    assert_eq!(borrowed, consumed);
    assert!(borrowed.active_indicator_constraints().is_empty());
    assert_eq!(borrowed.active_constraints().len(), 2);
    for (&id, original) in source.active_indicator_constraints() {
        assert_eq!(&borrowed.inactive_indicator_constraints()[&id].0, original);
    }
    for (id, promoted_id) in [(9, 12), (10, 13)] {
        let row = &borrowed.active_constraints()[&promoted_id.into()];
        assert!(row.required_ids().is_empty());
        assert_eq!(
            borrowed.constraint_context().provenance(promoted_id.into()),
            &[crate::constraint::Provenance::IndicatorConstraint(
                id.into()
            )]
        );
    }
}

#[test]
fn test_partial_evaluate_indicator_promotion() {
    use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
    use maplit::btreemap;

    // x10 (indicator), x1, x2 (function variables)
    let decision_variables = btreemap! {
        VariableID::from(1) => DecisionVariable::continuous(),
        VariableID::from(2) => DecisionVariable::continuous(),
        VariableID::from(10) => DecisionVariable::binary(),
    };
    let objective = Function::from(linear!(1) + linear!(2));

    let mut indicator_constraints = BTreeMap::new();
    indicator_constraints.insert(
        IndicatorConstraintID::from(100),
        crate::IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(((linear!(1) + linear!(2)).unwrap() + coeff!(-5.0)).unwrap()),
            crate::IndicatorTriggerValue::One,
        ),
    );

    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(objective)
        .decision_variables(decision_variables)
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(indicator_constraints)
        .build()
        .unwrap();

    let mut instance = instance;

    // Fix x10=1 → indicator promoted to regular constraint via PartialEvaluatePlan
    let state = v1::State::from(HashMap::from([(10, 1.0)]));
    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));
    let consumed = instance
        .clone()
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();
    instance.partial_evaluate(&state, ATol::default()).unwrap();
    assert_eq!(instance, consumed);

    // Indicator constraint should be inactive with reason pointing to the new regular constraint
    assert!(instance.indicator_constraint_collection.active().is_empty());
    assert_eq!(instance.indicator_constraint_collection.inactive().len(), 1);

    // A new regular constraint should be added, and its provenance
    // should reference the original IndicatorConstraintID so that the
    // transformation lineage is preserved.
    assert_eq!(instance.constraint_collection.active().len(), 1);
    let (cid, _promoted) = instance
        .constraint_collection
        .active()
        .iter()
        .next()
        .unwrap();
    assert_eq!(*cid, ConstraintID::from(101));
    let (_inactive_ic, inactive_metadata) = instance
        .indicator_constraint_collection
        .inactive()
        .get(&IndicatorConstraintID::from(100))
        .unwrap();
    assert_eq!(inactive_metadata.reason, "ommx.Instance.partial_evaluate");
    assert!(!inactive_metadata.skip_feasibility_check);
    assert_eq!(
        inactive_metadata
            .parameters
            .get("constraint_id")
            .map(String::as_str),
        Some("101")
    );
    assert_eq!(
        instance.constraint_collection.context().provenance(*cid),
        &[crate::constraint::Provenance::IndicatorConstraint(
            IndicatorConstraintID::from(100)
        )]
    );
}

#[test]
fn test_partial_evaluate_indicator_promotion_uses_canonical_state() {
    use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
    use maplit::btreemap;

    let decision_variables = btreemap! {
        VariableID::from(1) => DecisionVariable::integer(),
        VariableID::from(10) => DecisionVariable::binary(),
    };
    let scaled_x = (coeff!(1_000_000.0) * linear!(1)).unwrap();
    let inner_function = Function::from((scaled_x + coeff!(-2_000_000.0)).unwrap());
    let indicator_id = IndicatorConstraintID::from(100);
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(decision_variables)
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(BTreeMap::from([(
            indicator_id,
            crate::IndicatorConstraint::new(
                VariableID::from(10),
                Equality::LessThanOrEqualToZero,
                inner_function,
                crate::IndicatorTriggerValue::One,
            ),
        )]))
        .build()
        .unwrap();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 2.0625), (10, 1.0625)]));

    let direct = instance.evaluate(&state, atol).unwrap();
    assert_eq!(direct.state().entries.get(&1), Some(&2.0));
    assert_eq!(direct.state().entries.get(&10), Some(&1.0));
    assert_eq!(
        direct
            .evaluated_indicator_constraints()
            .get(&indicator_id)
            .unwrap()
            .stage
            .evaluated_value,
        0.0
    );
    assert!(direct.feasible_constraints());

    let mut rewritten = instance.clone();
    rewritten.partial_evaluate(&state, atol).unwrap();
    let promoted_id = *rewritten
        .constraint_collection
        .active()
        .keys()
        .next()
        .unwrap();
    let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();

    assert_eq!(rewritten_solution.state(), direct.state());
    assert_eq!(rewritten_solution.objective(), direct.objective());
    assert_eq!(
        rewritten_solution
            .evaluated_constraints()
            .get(&promoted_id)
            .unwrap()
            .stage
            .evaluated_value,
        0.0
    );
    assert!(rewritten_solution.feasible_constraints());
}

#[test]
fn test_partial_evaluate_indicator_inactive() {
    use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
    use maplit::btreemap;

    let decision_variables = btreemap! {
        VariableID::from(1) => DecisionVariable::continuous(),
        VariableID::from(10) => DecisionVariable::binary(),
    };
    let objective = Function::from(linear!(1));

    let mut indicator_constraints = BTreeMap::new();
    indicator_constraints.insert(
        IndicatorConstraintID::from(1),
        crate::IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1) + coeff!(-5.0)),
            crate::IndicatorTriggerValue::One,
        ),
    );

    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(objective)
        .decision_variables(decision_variables)
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(indicator_constraints)
        .build()
        .unwrap();

    // Fix x10=0 → indicator inactive (vacuously satisfied)
    let state = v1::State::from(HashMap::from([(10, 0.0)]));
    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));
    let consumed = instance
        .clone()
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();
    instance.partial_evaluate(&state, ATol::default()).unwrap();
    assert_eq!(instance, consumed);

    assert!(instance.indicator_constraint_collection.active().is_empty());
    assert_eq!(instance.indicator_constraint_collection.inactive().len(), 1);
    let (_inactive_ic, inactive_metadata) = instance
        .indicator_constraint_collection
        .inactive()
        .get(&IndicatorConstraintID::from(1))
        .unwrap();
    assert_eq!(inactive_metadata.reason, "ommx.Instance.partial_evaluate");
    assert!(inactive_metadata.parameters.is_empty());
    // No new regular constraint should be added
    assert!(instance.constraint_collection.active().is_empty());
}

#[test]
fn test_partial_evaluate_indicator_plan_both_trigger_values_and_body_fixing() {
    use crate::{
        constraint::{Equality, Provenance},
        DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue, ModelingLabel,
    };
    use maplit::btreemap;

    for trigger_value in [IndicatorTriggerValue::One, IndicatorTriggerValue::Zero] {
        for equality in [Equality::LessThanOrEqualToZero, Equality::EqualToZero] {
            let indicator_id = IndicatorConstraintID::from(50);
            // Body references x1, x2, and the indicator variable x10 itself:
            // 2*x1 + x2 + 3*x10 - 5 {<=, ==} 0
            let body = Function::from(
                (((((coeff!(2.0) * linear!(1)).unwrap() + linear!(2)).unwrap())
                    + (coeff!(3.0) * linear!(10)).unwrap())
                .unwrap()
                    + coeff!(-5.0))
                .unwrap(),
            );
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::from(linear!(2)))
                .decision_variables(btreemap! {
                    VariableID::from(1) => DecisionVariable::continuous(),
                    VariableID::from(2) => DecisionVariable::continuous(),
                    VariableID::from(10) => DecisionVariable::binary(),
                })
                .active_constraints(BTreeMap::new())
                .active_indicator_constraints(BTreeMap::from([(
                    indicator_id,
                    IndicatorConstraint::new(
                        VariableID::from(10),
                        equality,
                        body.clone(),
                        trigger_value,
                    ),
                )]))
                .build()
                .unwrap();
            let label = ModelingLabel {
                name: Some("cap".to_string()),
                subscripts: vec![1, 2],
                parameters: [("kind".to_string(), "flow".to_string())]
                    .into_iter()
                    .collect(),
                description: Some("capacity bound".to_string()),
            };
            instance
                .set_indicator_constraint_context(
                    indicator_id,
                    crate::ConstraintContext {
                        label: label.clone(),
                        provenance: vec![],
                    },
                )
                .unwrap();

            let on_value = f64::from(u8::from(trigger_value));
            let off_value = 1.0 - on_value;

            // Triggered: x10 fixed to trigger_value AND x1 fixed to 1.5 simultaneously.
            let on_state = v1::State::from(HashMap::from([(10, on_value), (1, 1.5)]));
            assert!(matches!(
                PartialEvaluatePlan::prepare(&instance, &on_state, ATol::default()).unwrap(),
                Some(PartialEvaluatePlan::Replacement { .. })
            ));
            let mut promoted = instance.clone();
            promoted
                .partial_evaluate(&on_state, ATol::default())
                .unwrap();
            let promoted_consumed = instance
                .clone()
                .into_partial_evaluated(&on_state, ATol::default())
                .unwrap();
            assert_eq!(promoted, promoted_consumed);

            assert!(promoted.indicator_constraint_collection.active().is_empty());
            let (inactive_ic, inactive_meta) = promoted
                .indicator_constraint_collection
                .inactive()
                .get(&indicator_id)
                .unwrap();
            assert_eq!(inactive_ic.trigger_value, trigger_value);
            assert_eq!(inactive_ic.function(), &body);
            assert_eq!(inactive_meta.reason, "ommx.Instance.partial_evaluate");
            let new_id = ConstraintID::from(51);
            assert_eq!(
                inactive_meta
                    .parameters
                    .get("constraint_id")
                    .map(String::as_str),
                Some("51")
            );

            let regular = promoted
                .constraint_collection
                .active()
                .get(&new_id)
                .expect("promoted regular constraint must exist under new ID");
            assert_eq!(regular.equality, equality);
            assert_eq!(
                regular.required_ids(),
                VariableIDSet::from([VariableID::from(2)])
            );
            let regular_ctx = promoted.constraint_collection.context().collect_for(new_id);
            assert_eq!(regular_ctx.label, label);
            assert_eq!(
                regular_ctx.provenance,
                vec![Provenance::IndicatorConstraint(indicator_id)]
            );

            // Verify evaluation equivalence against the original instance.
            for x2 in [-5.0, 2.0 - 3.0 * on_value, 10.0] {
                let direct = instance
                    .evaluate(
                        &v1::State::from(HashMap::from([(10, on_value), (1, 1.5), (2, x2)])),
                        ATol::default(),
                    )
                    .unwrap();
                let actual = promoted
                    .evaluate(&v1::State::from(HashMap::from([(2, x2)])), ATol::default())
                    .unwrap();
                assert_eq!(actual.feasible(), direct.feasible());
                assert_eq!(actual.feasible_relaxed(), direct.feasible());
                assert_eq!(actual.objective(), direct.objective());
                assert_eq!(actual.state(), direct.state());
            }

            // Non-triggered: x10 fixed to 1 - trigger_value AND x1 fixed to 1.5.
            let off_state = v1::State::from(HashMap::from([(10, off_value), (1, 1.5)]));
            assert!(matches!(
                PartialEvaluatePlan::prepare(&instance, &off_state, ATol::default()).unwrap(),
                Some(PartialEvaluatePlan::Replacement { .. })
            ));
            let mut deactivated = instance.clone();
            deactivated
                .partial_evaluate(&off_state, ATol::default())
                .unwrap();
            let deactivated_consumed = instance
                .clone()
                .into_partial_evaluated(&off_state, ATol::default())
                .unwrap();
            assert_eq!(deactivated, deactivated_consumed);

            assert!(deactivated
                .indicator_constraint_collection
                .active()
                .is_empty());
            assert!(deactivated.constraint_collection.active().is_empty());
            let (inactive_ic, inactive_meta) = deactivated
                .indicator_constraint_collection
                .inactive()
                .get(&indicator_id)
                .unwrap();
            assert_eq!(inactive_ic.trigger_value, trigger_value);
            assert_eq!(inactive_ic.function(), &body);
            assert_eq!(inactive_meta.reason, "ommx.Instance.partial_evaluate");
            assert!(inactive_meta.parameters.is_empty());

            let actual = deactivated
                .evaluate(
                    &v1::State::from(HashMap::from([(2, 100.0)])),
                    ATol::default(),
                )
                .unwrap();
            assert!(actual.feasible());
            assert!(actual.feasible_relaxed());
        }
    }
}

#[test]
fn test_partial_evaluate_indicator_plan_body_only_keeps_indicator_active() {
    use crate::{constraint::Equality, DecisionVariable, IndicatorConstraintID};
    use maplit::btreemap;

    let changed_id = IndicatorConstraintID::from(10);
    let unchanged_id = IndicatorConstraintID::from(20);
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(2)))
        .decision_variables(btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(2) => DecisionVariable::continuous(),
            VariableID::from(3) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
            VariableID::from(11) => DecisionVariable::binary(),
        })
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(BTreeMap::from([
            (
                changed_id,
                IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    Function::from((linear!(1) + linear!(2)).unwrap()),
                    crate::IndicatorTriggerValue::One,
                ),
            ),
            (
                unchanged_id,
                IndicatorConstraint::new(
                    VariableID::from(11),
                    Equality::EqualToZero,
                    Function::from(linear!(3)),
                    crate::IndicatorTriggerValue::Zero,
                ),
            ),
        ]))
        .build()
        .unwrap();

    let state = v1::State::from(HashMap::from([(1, 4.0)]));
    let Some(PartialEvaluatePlan::Replacement { indicators, .. }) =
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap()
    else {
        panic!("indicator-only shape must use PartialEvaluatePlan::Replacement");
    };
    assert_eq!(
        indicators.replacements.keys().copied().collect::<Vec<_>>(),
        vec![changed_id]
    );
    assert!(indicators.deactivations.is_empty());
    assert!(indicators.promotions.is_empty());

    let mut borrowed = instance.clone();
    borrowed.partial_evaluate(&state, ATol::default()).unwrap();
    let consumed = instance
        .clone()
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();
    assert_eq!(borrowed, consumed);

    assert!(borrowed.constraint_collection.active().is_empty());
    assert!(borrowed
        .indicator_constraint_collection
        .inactive()
        .is_empty());
    let updated = borrowed
        .indicator_constraint_collection
        .active()
        .get(&changed_id)
        .unwrap();
    assert_eq!(updated.indicator_variable, VariableID::from(10));
    assert_eq!(
        updated.function().required_ids(),
        VariableIDSet::from([VariableID::from(2)])
    );
    assert_eq!(
        borrowed
            .indicator_constraint_collection
            .active()
            .get(&unchanged_id),
        instance
            .indicator_constraint_collection
            .active()
            .get(&unchanged_id)
    );
}

#[test]
fn test_partial_evaluate_indicator_plan_mixed_batch_allocates_sequential_ids() {
    use crate::{
        constraint::{Equality, Provenance},
        DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue,
    };
    use maplit::btreemap;

    let id_promote_1 = IndicatorConstraintID::from(10);
    let id_deactivate = IndicatorConstraintID::from(20);
    let id_body_only = IndicatorConstraintID::from(30);
    let id_promote_2 = IndicatorConstraintID::from(40);
    let id_unchanged = IndicatorConstraintID::from(50);

    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from((linear!(1) + linear!(2)).unwrap()))
        .decision_variables(btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(2) => DecisionVariable::continuous(),
            VariableID::from(3) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
            VariableID::from(11) => DecisionVariable::binary(),
            VariableID::from(12) => DecisionVariable::binary(),
            VariableID::from(13) => DecisionVariable::binary(),
            VariableID::from(14) => DecisionVariable::binary(),
        })
        .active_constraints(BTreeMap::from([(
            ConstraintID::from(5),
            Constraint::less_than_or_equal_to_zero(Function::from(
                (linear!(1) + linear!(2)).unwrap(),
            )),
        )]))
        .active_indicator_constraints(BTreeMap::from([
            (
                id_promote_1,
                IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    Function::from((linear!(1) + linear!(2)).unwrap()),
                    IndicatorTriggerValue::One,
                ),
            ),
            (
                id_deactivate,
                IndicatorConstraint::new(
                    VariableID::from(11),
                    Equality::LessThanOrEqualToZero,
                    Function::from(linear!(2)),
                    IndicatorTriggerValue::Zero,
                ),
            ),
            (
                id_body_only,
                IndicatorConstraint::new(
                    VariableID::from(12),
                    Equality::EqualToZero,
                    Function::from((linear!(1) + linear!(3)).unwrap()),
                    IndicatorTriggerValue::One,
                ),
            ),
            (
                id_promote_2,
                IndicatorConstraint::new(
                    VariableID::from(13),
                    Equality::EqualToZero,
                    Function::from((linear!(1) + linear!(3)).unwrap()),
                    IndicatorTriggerValue::Zero,
                ),
            ),
            (
                id_unchanged,
                IndicatorConstraint::new(
                    VariableID::from(14),
                    Equality::LessThanOrEqualToZero,
                    Function::from(linear!(3)),
                    IndicatorTriggerValue::One,
                ),
            ),
        ]))
        .build()
        .unwrap();

    let state = v1::State::from(HashMap::from([
        (1, 2.0),
        (10, 1.0), // triggers id_promote_1
        (11, 1.0), // deactivates id_deactivate (trigger=Zero)
        (13, 0.0), // triggers id_promote_2 (trigger=Zero)
    ]));
    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));

    let mut borrowed = instance.clone();
    borrowed.partial_evaluate(&state, ATol::default()).unwrap();
    let consumed = instance
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();
    assert_eq!(borrowed, consumed);

    // Promoted IDs start after max existing constraint number (50): 51 and 52.
    assert_eq!(
        borrowed
            .constraint_collection
            .active()
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![
            ConstraintID::from(5),
            ConstraintID::from(51),
            ConstraintID::from(52),
        ]
    );
    assert_eq!(
        borrowed
            .indicator_constraint_collection
            .active()
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![id_body_only, id_unchanged]
    );
    assert_eq!(
        borrowed
            .indicator_constraint_collection
            .inactive()
            .get(&id_promote_1)
            .unwrap()
            .1
            .parameters
            .get("constraint_id")
            .map(String::as_str),
        Some("51")
    );
    assert_eq!(
        borrowed
            .indicator_constraint_collection
            .inactive()
            .get(&id_promote_2)
            .unwrap()
            .1
            .parameters
            .get("constraint_id")
            .map(String::as_str),
        Some("52")
    );
    assert!(borrowed
        .indicator_constraint_collection
        .inactive()
        .get(&id_deactivate)
        .unwrap()
        .1
        .parameters
        .is_empty());
    assert_eq!(
        borrowed
            .constraint_collection
            .context()
            .provenance(ConstraintID::from(51)),
        &[Provenance::IndicatorConstraint(id_promote_1)]
    );
    assert_eq!(
        borrowed
            .constraint_collection
            .context()
            .provenance(ConstraintID::from(52)),
        &[Provenance::IndicatorConstraint(id_promote_2)]
    );
}

#[test]
fn test_partial_evaluate_indicator_plan_errors_leave_instance_unchanged() {
    use crate::{
        constraint::Equality, DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue,
    };
    use maplit::btreemap;

    // 1. Body coefficient overflow when indicator is triggered AND when indicator is free.
    let mut overflow_instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
            VariableID::from(11) => DecisionVariable::binary(),
        })
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(BTreeMap::from([
            (
                IndicatorConstraintID::from(1),
                IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    Function::from(linear!(1)),
                    IndicatorTriggerValue::One,
                ),
            ),
            (
                IndicatorConstraintID::from(2),
                IndicatorConstraint::new(
                    VariableID::from(11),
                    Equality::LessThanOrEqualToZero,
                    Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()),
                    IndicatorTriggerValue::One,
                ),
            ),
        ]))
        .build()
        .unwrap();
    let before = overflow_instance.clone();

    // Trigger both indicators while x1 causes overflow in the second indicator's body.
    let err = overflow_instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(10, 1.0), (11, 1.0), (1, f64::MAX)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(
        err.to_string().contains("finite"),
        "unexpected error: {err}"
    );
    assert_eq!(overflow_instance, before);

    // Leave second indicator free while x1 causes overflow in its body.
    let err = overflow_instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(10, 1.0), (1, f64::MAX)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(
        err.to_string().contains("finite"),
        "unexpected error: {err}"
    );
    assert_eq!(overflow_instance, before);

    // Invalid binary value for indicator preserves DecisionVariableError signal atomically.
    let err = overflow_instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(10, 0.5)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::SubstitutedValueInconsistent { id, .. })
            if *id == VariableID::from(10)
    ));
    assert_eq!(overflow_instance, before);

    // 2. Constraint ID exhaustion during indicator promotion leaves instance untouched.
    let mut max_id_instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
        })
        .active_constraints(BTreeMap::new())
        .active_indicator_constraints(BTreeMap::from([(
            IndicatorConstraintID::from(u64::MAX),
            IndicatorConstraint::new(
                VariableID::from(10),
                Equality::LessThanOrEqualToZero,
                Function::from(linear!(1)),
                IndicatorTriggerValue::One,
            ),
        )]))
        .build()
        .unwrap();
    let before_max = max_id_instance.clone();
    let err = max_id_instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(10, 1.0)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(
        err.to_string().contains("Cannot allocate"),
        "unexpected error: {err}"
    );
    assert_eq!(max_id_instance, before_max);
}

#[test]
fn test_partial_evaluate_one_hot_propagating_indicator_records_constraint_id() {
    use crate::{
        constraint::{Equality, Provenance},
        DecisionVariable, IndicatorConstraintID, IndicatorTriggerValue, OneHotConstraint,
        OneHotConstraintID,
    };
    use maplit::btreemap;

    let indicator_id = IndicatorConstraintID::from(10);
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(btreemap! {
            VariableID::from(1) => DecisionVariable::continuous(),
            VariableID::from(10) => DecisionVariable::binary(),
            VariableID::from(11) => DecisionVariable::binary(),
        })
        .active_constraints(BTreeMap::new())
        .active_one_hot_constraints(BTreeMap::from([(
            OneHotConstraintID::from(1),
            OneHotConstraint::new([VariableID::from(10), VariableID::from(11)].into()).unwrap(),
        )]))
        .active_indicator_constraints(BTreeMap::from([(
            indicator_id,
            IndicatorConstraint::new(
                VariableID::from(10),
                Equality::LessThanOrEqualToZero,
                Function::from(linear!(1) + coeff!(-5.0)),
                IndicatorTriggerValue::One,
            ),
        )]))
        .build()
        .unwrap();

    // Fix x11=0 → OneHot propagates x10=1 → IndicatorConstraint(10) promoted to Constraint(11).
    let state = v1::State::from(HashMap::from([(11, 0.0)]));
    assert!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default())
            .unwrap()
            .is_none()
    );

    let mut borrowed = instance.clone();
    borrowed.partial_evaluate(&state, ATol::default()).unwrap();
    let consumed = instance
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();
    assert_eq!(borrowed, consumed);

    let promoted_id = ConstraintID::from(11);
    assert!(borrowed
        .constraint_collection
        .active()
        .contains_key(&promoted_id));
    let (_inactive_ic, inactive_meta) = borrowed
        .indicator_constraint_collection
        .inactive()
        .get(&indicator_id)
        .unwrap();
    assert_eq!(inactive_meta.reason, "ommx.Instance.partial_evaluate");
    assert_eq!(
        inactive_meta
            .parameters
            .get("constraint_id")
            .map(String::as_str),
        Some("11")
    );
    assert_eq!(
        borrowed
            .constraint_collection
            .context()
            .provenance(promoted_id),
        &[Provenance::IndicatorConstraint(indicator_id)]
    );
}
