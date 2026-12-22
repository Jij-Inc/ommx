use super::*;
use crate::{PropagatedFixing, PropagationReason};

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
    use crate::{InfeasibilityDerivation, InfeasibleDetected, PropagationReason};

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
            let Some(InfeasibilityDerivation::Propagation { history, .. }) =
                error.downcast_ref::<InfeasibilityDerivation>()
            else {
                panic!("missing propagation history: {error:#}");
            };
            assert_eq!(history.len(), 1);
            assert_eq!(history[0].variable_id, 1.into());
            assert_eq!(history[0].value, 0.0);
            assert_eq!(history[0].reason, PropagationReason::Sos1(7.into()));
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
    let crate::InfeasibilityDerivation::Propagation { history, .. } = error
        .downcast_ref::<crate::InfeasibilityDerivation>()
        .unwrap();
    assert!(error.to_string().contains("Sos1ConstraintID(1)"));
    assert_eq!(
        history.as_slice(),
        &[PropagatedFixing {
            variable_id: 2.into(),
            value: 1.0,
            reason: PropagationReason::OneHot(1.into()),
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
