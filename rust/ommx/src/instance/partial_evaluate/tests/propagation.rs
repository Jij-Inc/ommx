use super::*;
use crate::PropagationDiagnostic;

// === Unit propagation integration tests ===

#[test]
fn test_partial_evaluate_special_constraints_validate_state_before_propagation() {
    use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

    let mut instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([
            (VariableID::from(1), DecisionVariable::binary()),
            (VariableID::from(2), DecisionVariable::binary()),
        ]),
        BTreeMap::new(),
    )
    .unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            OneHotConstraint::new(
                [VariableID::from(1), VariableID::from(2)]
                    .into_iter()
                    .collect(),
            )
            .unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();

    let unknown = instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(99, 0.0), (100, 0.0)])),
            ATol::default(),
        )
        .unwrap_err();
    assert_eq!(
        unknown
            .downcast_ref::<UnknownStateEntries>()
            .map(|error| &error.ids),
        Some(&VariableIDSet::from([
            VariableID::from(99),
            VariableID::from(100),
        ]))
    );

    let non_finite = instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(1, f64::NAN)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(matches!(
        non_finite.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::NonFiniteValue { id, value })
            if *id == VariableID::from(1) && value.is_nan()
    ));

    let inconsistent = instance
        .partial_evaluate(&v1::State::from(HashMap::from([(1, 0.5)])), ATol::default())
        .unwrap_err();
    assert!(matches!(
        inconsistent.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::SubstitutedValueInconsistent { id, .. })
            if *id == VariableID::from(1)
    ));

    assert_eq!(instance.one_hot_constraint_collection.active().len(), 1);
    assert!(instance.fixed_decision_variable_values().is_empty());
}

fn sos1_with_member(member: DecisionVariable) -> Instance {
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([
            (1.into(), member),
            (2.into(), crate::DecisionVariable::continuous()),
        ]))
        .active_constraints(BTreeMap::new())
        .active_sos1_constraints(BTreeMap::from([(
            7.into(),
            crate::Sos1Constraint::new([1.into(), 2.into()].into()).unwrap(),
        )]))
        .build()
        .unwrap()
}

#[test]
fn propagated_zero_outside_domain_reports_conflict_and_preserves_instance() {
    use crate::{InfeasibilityDerivation, InfeasibleDetected};

    let atol = ATol::new(0.125).unwrap();
    let outside = (*atol).next_up();
    let state = v1::State::from_iter([(2, 1.0)]);
    for member in [
        DecisionVariable::new(Kind::Continuous, Bound::new(outside, 2.0).unwrap(), atol).unwrap(),
        DecisionVariable::new(Kind::Continuous, Bound::new(-2.0, -outside).unwrap(), atol).unwrap(),
        DecisionVariable::new_finite_domain(vec![-1.0, outside]).unwrap(),
        DecisionVariable::new_finite_domain(vec![1.0, 2.0]).unwrap(),
    ] {
        let mut instance = sos1_with_member(member.clone());
        let before = instance.clone();
        let error = instance.partial_evaluate(&state, atol).unwrap_err();
        assert_eq!(instance, before);
        let consumed = instance.into_partial_evaluated(&state, atol).unwrap_err();
        for error in [error, consumed] {
            assert!(!error.is::<DecisionVariableError>());
            assert!(
                matches!(
                    error.downcast_ref::<InfeasibleDetected>(),
                    Some(InfeasibleDetected::VariableDomain { id, value, variable, atol: tolerance })
                        if *id == 1.into() && *value == 0.0 && *variable == member && *tolerance == atol
                ),
                "{error:#}"
            );
            let Some(InfeasibilityDerivation::Propagation { trace }) =
                error.downcast_ref::<InfeasibilityDerivation>()
            else {
                panic!("missing propagation history: {error:#}");
            };
            assert_eq!(
                trace.history(),
                &[PropagationDiagnostic::Sos1 {
                    id: 7.into(),
                    premises: Box::new([(2.into(), 1.0)]),
                    fixed_to_zero: Box::new([1.into()]),
                }]
            );
            assert_eq!(trace.explain(), format!("{error:#}"));
        }
    }
}

#[test]
fn propagated_zero_respects_tolerance_and_semi_domains() {
    let atol = ATol::new(0.125).unwrap();
    let intervals = [
        (Kind::Continuous, *atol, 2.0),
        (Kind::Continuous, -2.0, -*atol),
        (Kind::SemiContinuous, 1.0, 2.0),
        (Kind::SemiInteger, 1.0, 2.0),
    ]
    .map(|(kind, lower, upper)| {
        DecisionVariable::new(kind, Bound::new(lower, upper).unwrap(), atol).unwrap()
    });
    let finite = DecisionVariable::new_finite_domain(vec![-1.0, *atol]).unwrap();
    for member in intervals.into_iter().chain([finite]) {
        let mut instance = sos1_with_member(member);
        instance
            .partial_evaluate(&v1::State::from_iter([(2, 1.0)]), atol)
            .unwrap();
        assert_eq!(instance.fixed_decision_variable_value(1.into()), Some(0.0));
    }
}

#[test]
fn test_partial_evaluate_rolls_back_changes_before_later_propagation_failure() {
    use crate::{
        DecisionVariable, OneHotConstraint, OneHotConstraintID, Sos1Constraint, Sos1ConstraintID,
    };

    let mut instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([
            (VariableID::from(1), DecisionVariable::binary()),
            (VariableID::from(2), DecisionVariable::binary()),
            (VariableID::from(3), DecisionVariable::continuous()),
        ]),
        BTreeMap::new(),
    )
    .unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            OneHotConstraint::new(
                [VariableID::from(1), VariableID::from(2)]
                    .into_iter()
                    .collect(),
            )
            .unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();
    instance
        .sos1_constraint_collection
        .insert_active_with_context(
            Sos1ConstraintID::from(1),
            Sos1Constraint::new(
                [VariableID::from(2), VariableID::from(3)]
                    .into_iter()
                    .collect(),
            )
            .unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();
    let before = instance.clone();

    let error = instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(1, 0.0), (3, 1.0)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<crate::InfeasibleDetected>(),
        Some(crate::InfeasibleDetected::Sos1MultipleNonzero { .. })
    ));
    let crate::InfeasibilityDerivation::Propagation { trace } = error
        .downcast_ref::<crate::InfeasibilityDerivation>()
        .unwrap();
    assert!(error.to_string().contains("Sos1ConstraintID(1)"));
    assert_eq!(
        trace.history(),
        &[PropagationDiagnostic::OneHotLastRemaining {
            id: 1.into(),
            premises: Box::new([(1.into(), 0.0)]),
            fixed_to_one: 2.into(),
        }]
    );

    assert_eq!(instance, before);
}

#[test]
fn test_partial_evaluate_one_hot_propagation() {
    use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};
    use maplit::btreemap;

    // Binary variables x1, x2, x3 with OneHot{x1, x2, x3}
    let decision_variables = btreemap! {
        VariableID::from(1) => DecisionVariable::binary(),
        VariableID::from(2) => DecisionVariable::binary(),
        VariableID::from(3) => DecisionVariable::binary(),
    };
    let objective = Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap());

    let mut instance = Instance::new(
        Sense::Minimize,
        objective,
        decision_variables,
        BTreeMap::new(),
    )
    .unwrap();

    let oh = OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            oh,
            crate::ConstraintContext::default(),
        )
        .unwrap();

    // Fix x2 approximately to 1. Canonicalization precedes OneHot
    // propagation, so x2 is stored as 1 and x1/x3 are fixed to 0.
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(2, 1.0625)]));
    instance.partial_evaluate(&state, atol).unwrap();

    // All three variables should be substituted
    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(1)),
        Some(0.0)
    );
    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(2)),
        Some(1.0)
    );
    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(3)),
        Some(0.0)
    );

    // OneHot constraint should be consumed (moved to inactive)
    assert!(instance.one_hot_constraint_collection.active().is_empty());
    assert_eq!(instance.one_hot_constraint_collection.inactive().len(), 1);
}

#[test]
fn test_partial_evaluate_one_hot_unit_propagation() {
    use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};
    use maplit::btreemap;

    let decision_variables = btreemap! {
        VariableID::from(1) => DecisionVariable::binary(),
        VariableID::from(2) => DecisionVariable::binary(),
        VariableID::from(3) => DecisionVariable::binary(),
    };
    let objective = Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap());

    let mut instance = Instance::new(
        Sense::Minimize,
        objective,
        decision_variables,
        BTreeMap::new(),
    )
    .unwrap();

    let oh = OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            oh,
            crate::ConstraintContext::default(),
        )
        .unwrap();

    // Fix x1=0, x2=0 → unit propagation: x3 must be 1
    let state = v1::State::from(HashMap::from([(1, 0.0), (2, 0.0)]));
    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(3)),
        Some(1.0)
    );
}

#[test]
fn test_partial_evaluate_cascade_one_hot_sos1() {
    use crate::{
        DecisionVariable, OneHotConstraint, OneHotConstraintID, Sos1Constraint, Sos1ConstraintID,
    };
    use maplit::btreemap;

    // x1, x2 in OneHot; x2, x3 in SOS1
    // Fix x1=1 → OneHot propagates x2=0 → SOS1 shrinks (x2 removed)
    let decision_variables = btreemap! {
        VariableID::from(1) => DecisionVariable::binary(),
        VariableID::from(2) => DecisionVariable::binary(),
        VariableID::from(3) => DecisionVariable::continuous(),
    };
    let objective = Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap());

    let mut instance = Instance::new(
        Sense::Minimize,
        objective,
        decision_variables,
        BTreeMap::new(),
    )
    .unwrap();

    let oh = OneHotConstraint::new([1, 2].into_iter().map(VariableID::from).collect()).unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            oh,
            crate::ConstraintContext::default(),
        )
        .unwrap();

    let sos1 = Sos1Constraint::new([2, 3].into_iter().map(VariableID::from).collect()).unwrap();
    instance
        .sos1_constraint_collection
        .insert_active_with_context(
            Sos1ConstraintID::from(1),
            sos1,
            crate::ConstraintContext::default(),
        )
        .unwrap();

    // Fix x1=1 → OneHot: x2=0 → SOS1{x2,x3} shrinks to SOS1{x3}
    let state = v1::State::from(HashMap::from([(1, 1.0)]));
    instance.partial_evaluate(&state, ATol::default()).unwrap();

    // x2 should be fixed to 0 by propagation
    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(2)),
        Some(0.0)
    );

    // OneHot consumed, SOS1 shrunk to just x3
    assert!(instance.one_hot_constraint_collection.active().is_empty());
    let sos1_active = instance.sos1_constraint_collection.active();
    assert_eq!(sos1_active.len(), 1);
    let remaining_sos1 = sos1_active.values().next().unwrap();
    assert_eq!(remaining_sos1.variables.len(), 1);
    assert!(remaining_sos1.variables.contains(&VariableID::from(3)));
}

#[test]
fn history_preserves_premises_pruned_before_a_productive_round() {
    use crate::{InfeasibilityDerivation, OneHotConstraint, Sos1Constraint};

    // The first pass drops x3 from OneHot(1,2,3) and x4 from SOS1(2,4,5).
    // SOS1(0,1) then starts a chain which needs both reduced rows.
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(
            (0..6)
                .map(|i| {
                    (
                        i.into(),
                        if i == 4 {
                            DecisionVariable::continuous()
                        } else {
                            DecisionVariable::binary()
                        },
                    )
                })
                .collect(),
        )
        .active_constraints(BTreeMap::from([(
            9.into(),
            Constraint::equal_to_zero((linear!(5) + coeff!(-1.0)).unwrap().into()),
        )]))
        .active_one_hot_constraints(BTreeMap::from([(
            8.into(),
            OneHotConstraint::new([1.into(), 2.into(), 3.into()].into()).unwrap(),
        )]))
        .active_sos1_constraints(BTreeMap::from([
            (
                7.into(),
                Sos1Constraint::new([0.into(), 1.into()].into()).unwrap(),
            ),
            (
                10.into(),
                Sos1Constraint::new([2.into(), 4.into(), 5.into()].into()).unwrap(),
            ),
        ]))
        .build()
        .unwrap();
    let input = v1::State::from_iter([(0, 1.0), (3, 0.0), (4, 0.125)]);
    let atol = ATol::new(0.125).unwrap();
    let original = instance.clone();
    let borrowed = instance.partial_evaluate(&input, atol).unwrap_err();
    assert_eq!(instance, original);
    let owned = instance.into_partial_evaluated(&input, atol).unwrap_err();
    drop(input);
    for error in [&owned, &borrowed] {
        let InfeasibilityDerivation::Propagation { trace } = error.downcast_ref().unwrap();
        assert_eq!(
            trace.history(),
            &[
                PropagationDiagnostic::Sos1 {
                    id: 7.into(),
                    premises: Box::new([(0.into(), 1.0)]),
                    fixed_to_zero: Box::new([1.into()]),
                },
                PropagationDiagnostic::OneHotLastRemaining {
                    id: 8.into(),
                    premises: Box::new([(1.into(), 0.0), (3.into(), 0.0)]),
                    fixed_to_one: 2.into(),
                },
                PropagationDiagnostic::Sos1 {
                    id: 10.into(),
                    premises: Box::new([(2.into(), 1.0), (4.into(), 0.125)]),
                    fixed_to_zero: Box::new([5.into()]),
                }
            ]
        );
        assert!(trace
            .explain()
            .contains(&original.active_constraints()[&9.into()].to_string()));
    }
    assert_eq!(format!("{owned:#}"), format!("{borrowed:#}"));
}

#[test]
fn all_zero_witness_includes_members_pruned_in_an_earlier_round() {
    use crate::{InfeasibilityDerivation, InfeasibleDetected, OneHotConstraint, Sos1Constraint};

    // OneHot drops x3 on the first pass. SOS1 then forces x1 and x2 to zero.
    // x4 is also zero, but it never belonged to the failing OneHot row.
    let members = VariableIDSet::from([1.into(), 2.into(), 3.into()]);
    let source = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(
            (0..5)
                .map(|i| (i.into(), DecisionVariable::binary()))
                .collect(),
        )
        .active_constraints(BTreeMap::new())
        .active_one_hot_constraints(BTreeMap::from([(
            8.into(),
            OneHotConstraint::new(members.clone()).unwrap(),
        )]))
        .active_sos1_constraints(BTreeMap::from([(
            7.into(),
            Sos1Constraint::new([0.into(), 1.into(), 2.into()].into()).unwrap(),
        )]))
        .build()
        .unwrap();
    let state = v1::State::from_iter([(0, 1.0), (3, 0.0), (4, 0.0)]);
    let mut borrowed = source.clone();
    let atol = ATol::default();
    let errors = [
        borrowed.partial_evaluate(&state, atol).unwrap_err(),
        source.into_partial_evaluated(&state, atol).unwrap_err(),
    ];
    drop(borrowed);
    drop(state);
    for error in errors {
        assert!(matches!(
            error.downcast_ref::<InfeasibleDetected>(),
            Some(InfeasibleDetected::OneHotAllZero { members: actual, .. }) if *actual == members
        ));
        let InfeasibilityDerivation::Propagation { trace } = error.downcast_ref().unwrap();
        assert!(trace
            .explain()
            .contains("Conflict in OneHotConstraintID(8)  OneHotConstraint(x1, x2, x3)"));
        assert_eq!(format!("{error:#}"), trace.explain());
    }
}

#[test]
fn same_family_failure_recovers_consumed_rows_before_the_collection_is_dropped() {
    use crate::{InfeasibilityDerivation, InfeasibleDetected, OneHotConstraint};
    // Both rows are rewritten in a single pass. When #8 fails, #7 has
    // already moved to the local inactive map inside the rewrite.
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(
            (0..4)
                .map(|i| (i.into(), DecisionVariable::binary()))
                .collect(),
        )
        .active_constraints(BTreeMap::new())
        .active_one_hot_constraints(BTreeMap::from([
            (
                7.into(),
                OneHotConstraint::new([0.into(), 1.into(), 2.into()].into()).unwrap(),
            ),
            (
                8.into(),
                OneHotConstraint::new([2.into(), 3.into()].into()).unwrap(),
            ),
        ]))
        .build()
        .unwrap();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from_iter([(0, 0.9375), (3, 0.0)]);
    let mut borrowed = instance.clone();
    let errors = [
        borrowed.partial_evaluate(&state, atol).unwrap_err(),
        instance.into_partial_evaluated(&state, atol).unwrap_err(),
    ];
    drop(borrowed);
    drop(state);
    for error in errors {
        assert!(matches!(
            error.downcast_ref::<InfeasibleDetected>(),
            Some(InfeasibleDetected::OneHotAllZero { .. })
        ));
        let InfeasibilityDerivation::Propagation { trace } = error.downcast_ref().unwrap();
        assert_eq!(
            trace.history(),
            &[PropagationDiagnostic::OneHotSelected {
                id: 7.into(),
                premises: Box::new([(0.into(), 1.0)]),
                fixed_to_zero: Box::new([1.into(), 2.into()]),
            }]
        );
        assert_eq!(trace.explain(), format!("{error:#}"));
        assert!(trace
            .explain()
            .contains("OneHotConstraintID(7)  x0 = 1  =>  x1 = 0, x2 = 0"));
    }
}

#[test]
fn wide_sos1_keeps_actual_premises_and_groups_only_new_fixings() {
    use crate::{InfeasibilityDerivation, Sos1Constraint};
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(
            (0..10)
                .map(|i| (i.into(), DecisionVariable::continuous()))
                .collect(),
        )
        .active_constraints(BTreeMap::from([(
            9.into(),
            Constraint::equal_to_zero((linear!(8) + coeff!(-1.0)).unwrap().into()),
        )]))
        .active_sos1_constraints(BTreeMap::from([(
            7.into(),
            Sos1Constraint::new((0..10).map(Into::into).collect()).unwrap(),
        )]))
        .build()
        .unwrap();
    let state = v1::State::from_iter([(0, -2.5), (2, 0.125)]);
    let atol = ATol::new(0.125).unwrap();
    for error in [
        instance.clone().partial_evaluate(&state, atol).unwrap_err(),
        instance.into_partial_evaluated(&state, atol).unwrap_err(),
    ] {
        let InfeasibilityDerivation::Propagation { trace } = error.downcast_ref().unwrap();
        assert!(trace.is_abbreviated());
        assert_eq!(
            trace.history(),
            &[PropagationDiagnostic::Sos1 {
                id: 7.into(),
                premises: Box::new([(0.into(), -2.5), (2.into(), 0.125)]),
                fixed_to_zero: [1, 3, 4, 5, 6, 7, 8, 9].map(VariableID::from).into(),
            }]
        );
        assert!(format!("{error:#}").contains("... (+3 more)"));
        let trace = trace.clone();
        drop(error);
        assert!(trace.explain().contains("x0 = -2.5, x2 = 0.125  =>  x1 = 0, x3 = 0, x4 = 0, x5 = 0, x6 = 0, x7 = 0, x8 = 0, x9 = 0"));
    }
}

#[test]
fn infeasibility_error_identifies_the_conflicting_constraint_or_variable() {
    use crate::{
        Bound, Equality, IndicatorTriggerValue, InfeasibilityDerivation, InfeasibilityLocation,
        OneHotConstraint, Sos1Constraint,
    };
    let bounded = DecisionVariable::new(
        Kind::Continuous,
        Bound::new(1.0, 2.0).unwrap(),
        ATol::default(),
    );
    let mut variables: BTreeMap<VariableID, _> = (0..10)
        .map(|i| (i.into(), DecisionVariable::binary()))
        .collect();
    variables.insert(9.into(), bounded.unwrap());
    let sos1 = |members: [u64; 2]| Sos1Constraint::new(members.map(Into::into).into()).unwrap();
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(variables)
        .active_constraints(BTreeMap::from([(
            1.into(),
            Constraint::equal_to_zero((linear!(0) + coeff!(-1.0)).unwrap().into()),
        )]))
        .active_indicator_constraints(BTreeMap::from([(
            2.into(),
            IndicatorConstraint::new(
                1.into(),
                Equality::EqualToZero,
                linear!(2).into(),
                IndicatorTriggerValue::One,
            ),
        )]))
        .active_one_hot_constraints(BTreeMap::from([(
            3.into(),
            OneHotConstraint::new([3.into(), 4.into()].into()).unwrap(),
        )]))
        .active_sos1_constraints(BTreeMap::from([
            (4.into(), sos1([5, 6])),
            (5.into(), sos1([0, 7])),
            (6.into(), sos1([8, 9])),
        ]))
        .build()
        .unwrap();
    let atol = ATol::default();
    for (state, location, propagated) in [
        (
            vec![(0, 0.)],
            InfeasibilityLocation::Constraint(1.into()),
            false,
        ),
        (
            vec![(7, 1.)],
            InfeasibilityLocation::Constraint(1.into()),
            true,
        ),
        (
            vec![(1, 1.), (2, 1.)],
            InfeasibilityLocation::Indicator(2.into()),
            false,
        ),
        (
            vec![(3, 0.), (4, 0.)],
            InfeasibilityLocation::OneHot(3.into()),
            false,
        ),
        (
            vec![(5, 1.), (6, 1.)],
            InfeasibilityLocation::Sos1(4.into()),
            false,
        ),
        (
            vec![(8, 1.)],
            InfeasibilityLocation::Variable(9.into()),
            true,
        ),
    ] {
        let state = v1::State::from_iter(state);
        let error = instance.clone().partial_evaluate(&state, atol).unwrap_err();
        assert_eq!(error.downcast_ref(), Some(&location), "{error:#}");
        let derivation = error.downcast_ref::<InfeasibilityDerivation>();
        assert_eq!(derivation.is_some(), propagated, "{error:#}");
        if let Some(InfeasibilityDerivation::Propagation { trace, .. }) = derivation {
            assert_eq!(trace.location(), location);
        }
    }
}
