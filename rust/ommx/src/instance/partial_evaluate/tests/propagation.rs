use super::*;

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

#[test]
fn test_partial_evaluate_derived_value_failure_is_unclassified_and_atomic() {
    use crate::{DecisionVariable, Sos1Constraint, Sos1ConstraintID};

    let bounded = DecisionVariable::new(
        Kind::Continuous,
        Bound::new(1.0, 2.0).unwrap(),
        ATol::default(),
    )
    .unwrap();
    let mut instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([
            (VariableID::from(1), bounded),
            (VariableID::from(2), DecisionVariable::continuous()),
        ]),
        BTreeMap::new(),
    )
    .unwrap();
    instance
        .sos1_constraint_collection
        .insert_active_with_context(
            Sos1ConstraintID::from(1),
            Sos1Constraint::new(
                [VariableID::from(1), VariableID::from(2)]
                    .into_iter()
                    .collect(),
            )
            .unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();
    let before = instance.clone();

    let error = instance
        .partial_evaluate(&v1::State::from(HashMap::from([(2, 1.0)])), ATol::default())
        .unwrap_err();

    assert!(error.downcast_ref::<DecisionVariableError>().is_none());
    assert!(error
        .to_string()
        .contains("special-constraint propagation produced an invalid value"));
    assert_eq!(instance, before);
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

    instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(1, 0.0), (3, 1.0)])),
            ATol::default(),
        )
        .unwrap_err();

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
