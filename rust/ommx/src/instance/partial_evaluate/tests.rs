mod indicator;
mod propagation;

use super::PartialEvaluatePlan;
use crate::instance::fixtures::{
    dependent_instance_y_eq_2x, fixed_and_dependent_canonicalization_instance,
    state_canonicalization_instance,
};
use crate::instance::*;
use crate::{
    coeff, constraint::InactiveConstraintMetadata, linear, random::arbitrary_split_state, ATol,
    Bound, DecisionVariableError, InconsistentDependentValue, Kind, UnknownStateEntries,
    UnverifiableDependentAssertion,
};
use ::approx::AbsDiffEq;
use proptest::prelude::*;
use std::collections::HashMap;

fn polynomial_regular_parameters() -> crate::InstanceParameters {
    let function =
        crate::FunctionParameters::polynomial_only(crate::PolynomialParameters::default());
    crate::InstanceParameters {
        objective: function,
        constraint: function,
        named_function: function,
        ..crate::InstanceParameters::regular_only()
    }
}

proptest! {
    #[test]
    fn partial_evaluate(
        (instance, state, (u, v)) in Instance::arbitrary_with(polynomial_regular_parameters())
            .prop_flat_map(|instance| {
                let state = instance.arbitrary_state();
                (Just(instance), state).prop_flat_map(|(instance, state)| {
                    let split = arbitrary_split_state(&state);
                    (Just(instance), Just(state), split)
                })
            })
    ) {
        let s1 = instance.evaluate(&state, ATol::default()).unwrap();
        let mut borrowed = instance.clone();
        let borrowed_result = borrowed.partial_evaluate(&u, ATol::default());
        let consumed_result = instance.clone().into_partial_evaluated(&u, ATol::default());
        if let Err(error) = borrowed_result {
            for err in [error, consumed_result.unwrap_err()] {
                let signal = err.downcast_ref::<crate::InfeasibleDetected>();
                let Some(crate::InfeasibleDetected::ConstantConstraint { equality, value, atol, .. }) = signal else {
                    return Err(TestCaseError::fail(format!("unexpected error: {err:#}")));
                };
                prop_assert!(!err.is::<crate::InfeasibilityDerivation>());
                prop_assert!(!equality.is_satisfied(*value, *atol));
            }
            prop_assert_eq!(borrowed, instance);
            prop_assert!(!s1.feasible_constraints_relaxed());
            return Ok(());
        }
        let consumed = consumed_result.unwrap();
        prop_assert_eq!(&borrowed, &consumed);

        let s2 = consumed.evaluate(&v, ATol::default()).unwrap();
        prop_assert!(s1.state().abs_diff_eq(&s2.state(), ATol::default()));
    }
}

#[test]
fn partial_evaluate_matches_direct_canonical_evaluation() {
    let mut instance = state_canonicalization_instance();
    // Keep this fixture on the fallback path: canonicalization must happen
    // before a special constraint consumes the supplied discrete value.
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            crate::OneHotConstraintID::from(1),
            crate::OneHotConstraint::new(std::collections::BTreeSet::from([VariableID::from(1)]))
                .unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([
        (1, 1.0625),
        (2, -2.0625),
        (3, -1.9375),
        (4, 2.125),
        (5, -2.125),
    ]));

    assert!(PartialEvaluatePlan::prepare(&instance, &state, atol)
        .unwrap()
        .is_none());
    let direct = instance.evaluate(&state, atol).unwrap();

    let mut rewritten = instance.clone();
    rewritten.partial_evaluate(&state, atol).unwrap();
    let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();

    assert_eq!(rewritten_solution.state(), direct.state());
    assert_eq!(rewritten_solution.objective(), direct.objective());
    assert_eq!(
        rewritten.fixed_decision_variable_values(),
        &BTreeMap::from([
            (VariableID::from(1), 1.0),
            (VariableID::from(2), -2.0),
            (VariableID::from(3), -2.0),
            (VariableID::from(4), 2.125),
            (VariableID::from(5), -2.125),
        ])
    );
}

#[test]
fn partial_evaluate_rejects_values_outside_atol_and_is_atomic() {
    let mut instance = state_canonicalization_instance();
    let before = instance.clone();
    let atol = ATol::new(0.125).unwrap();
    let outside = f64::from_bits(1.125_f64.to_bits() + 1);
    let state = v1::State::from(HashMap::from([(1, outside)]));

    let error = instance.partial_evaluate(&state, atol).unwrap_err();

    assert!(matches!(
        error.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::SubstitutedValueInconsistent {
            id,
            substituted_value,
            ..
        }) if *id == VariableID::from(1) && *substituted_value == outside
    ));
    assert_eq!(instance, before);
}

#[test]
fn partial_evaluate_propagates_canonical_values_through_dependencies() {
    let instance = fixed_and_dependent_canonicalization_instance();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 1.0625), (10, 2.0), (20, 4.125)]));

    let direct = instance.evaluate(&state, atol).unwrap();
    let mut rewritten = instance.clone();
    rewritten.partial_evaluate(&state, atol).unwrap();
    let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();

    assert_eq!(rewritten_solution.state(), direct.state());
    assert_eq!(rewritten_solution.objective(), direct.objective());
    assert_eq!(
        rewritten.fixed_decision_variable_values(),
        &BTreeMap::from([
            (VariableID::from(1), 1.0),
            (VariableID::from(10), 2.0),
            (VariableID::from(11), 2_000_000.0),
            (VariableID::from(20), 4.0),
            (VariableID::from(30), 8.0),
            (VariableID::from(40), 5.0 + 5e-7),
        ])
    );
    assert!(rewritten.decision_variable_dependency.is_empty());
}

#[test]
fn partial_evaluate_checks_dependent_assertion_before_target_canonicalization() {
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(10), crate::DecisionVariable::integer()),
        ]))
        .decision_variable_dependency(crate::assign! {
            10 <- coeff!(2.1) * linear!(1)
        })
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();
    let before = instance.clone();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 1.0), (10, 1.9)]));

    let error = instance.partial_evaluate(&state, atol).unwrap_err();

    assert!(matches!(
        error.downcast_ref::<InconsistentDependentValue>(),
        Some(InconsistentDependentValue {
            id,
            state_value,
            dependency_value,
        }) if *id == VariableID::from(10)
            && *state_value == 1.9
            && *dependency_value == 2.1
    ));
    assert_eq!(instance, before);
}

#[test]
fn test_partial_evaluate_accepts_existing_fixed_value_at_atol_boundary() {
    let decision_variables = BTreeMap::from([
        (VariableID::from(1), crate::DecisionVariable::continuous()),
        (VariableID::from(2), crate::DecisionVariable::continuous()),
    ]);
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(decision_variables)
        .fixed_decision_variable_values(BTreeMap::from([(VariableID::from(2), 0.0)]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();

    let atol = ATol::default();
    let state = v1::State::from(HashMap::from([(2, *atol)]));
    instance.partial_evaluate(&state, atol).unwrap();

    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(2)),
        Some(0.0)
    );
}

fn inactive_only_instance(fixed_values: BTreeMap<VariableID, f64>) -> (Instance, ConstraintID) {
    let constraint_id = ConstraintID::from(1);
    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "test".to_string(),
        parameters: Default::default(),
    };
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(2), crate::DecisionVariable::continuous()),
        ]))
        .fixed_decision_variable_values(fixed_values)
        .active_constraints(BTreeMap::new())
        .inactive_constraints(BTreeMap::from([(
            constraint_id,
            (
                Constraint::equal_to_zero(Function::from(linear!(1) + linear!(2))),
                inactive_metadata,
            ),
        )]))
        .build()
        .unwrap();
    (instance, constraint_id)
}

#[test]
fn test_partial_evaluate_inactive_only_fast_path_does_not_revalidate_existing_fixed_values() {
    let var_id = VariableID::from(1);
    let existing_value = 1.0000005;
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([(
            var_id,
            crate::DecisionVariable::integer(),
        )]))
        .fixed_decision_variable_values(BTreeMap::from([(var_id, existing_value)]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();

    instance
        .partial_evaluate(&v1::State::default(), ATol::new(1e-9).unwrap())
        .unwrap();

    assert_eq!(
        instance.fixed_decision_variable_value(var_id),
        Some(existing_value)
    );
}

#[test]
fn test_partial_evaluate_fixed_values_only_fast_path_canonicalizes_new_values() {
    let var_id = VariableID::from(1);
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([(
            var_id,
            crate::DecisionVariable::binary(),
        )]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 1.0625)]));

    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, atol).unwrap(),
        Some(PartialEvaluatePlan::FixedValuesOnly { .. })
    ));
    instance.partial_evaluate(&state, atol).unwrap();

    assert_eq!(instance.fixed_decision_variable_value(var_id), Some(1.0));
}

#[test]
fn test_partial_evaluate_inactive_only_fast_path_preserves_activation_semantics() {
    let (mut instance, constraint_id) = inactive_only_instance(BTreeMap::new());
    let inactive_before = instance.inactive_constraints().clone();

    let state = v1::State::from(HashMap::from([(1, 3.0), (2, 4.0)]));
    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert!(instance.active_constraints().is_empty());
    assert_eq!(instance.inactive_constraints(), &inactive_before);
    assert_eq!(
        instance.fixed_decision_variable_values(),
        &BTreeMap::from([(VariableID::from(1), 3.0), (VariableID::from(2), 4.0)])
    );

    instance.activate_constraint(constraint_id).unwrap();
    let activated = instance.active_constraints().get(&constraint_id).unwrap();
    assert!(activated.required_ids().is_empty());
}

#[test]
fn test_into_partial_evaluated_inactive_only_fast_path_preserves_activation_semantics() {
    let (instance, constraint_id) = inactive_only_instance(BTreeMap::new());
    let inactive_before = instance.inactive_constraints().clone();

    let state = v1::State::from(HashMap::from([(1, 3.0), (2, 4.0)]));
    let mut instance = instance
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();

    assert!(instance.active_constraints().is_empty());
    assert_eq!(instance.inactive_constraints(), &inactive_before);
    assert_eq!(
        instance.fixed_decision_variable_values(),
        &BTreeMap::from([(VariableID::from(1), 3.0), (VariableID::from(2), 4.0)])
    );

    instance.activate_constraint(constraint_id).unwrap();
    let activated = instance.active_constraints().get(&constraint_id).unwrap();
    assert!(activated.required_ids().is_empty());
}

#[test]
fn test_partial_evaluate_inactive_only_fast_path_rejects_conflict_atomically() {
    let (mut instance, _constraint_id) =
        inactive_only_instance(BTreeMap::from([(VariableID::from(2), 0.0)]));
    let fixed_before = instance.fixed_decision_variable_values().clone();
    let inactive_before = instance.inactive_constraints().clone();

    let state = v1::State::from(HashMap::from([(1, 1.0), (2, 2.0)]));
    let err = instance
        .partial_evaluate(&state, ATol::default())
        .unwrap_err();

    assert!(matches!(
        err.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::SubstitutedValueOverwrite {
            id,
            previous_value,
            new_value,
            ..
        }) if *id == VariableID::from(2)
            && *previous_value == 0.0
            && *new_value == 2.0
    ));
    assert_eq!(instance.fixed_decision_variable_values(), &fixed_before);
    assert_eq!(instance.inactive_constraints(), &inactive_before);
}

#[test]
fn test_partial_evaluate_fixed_values_only_fast_path_allows_inactive_special_rows() {
    use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), DecisionVariable::binary()),
            (VariableID::from(2), DecisionVariable::binary()),
            (VariableID::from(3), DecisionVariable::binary()),
            (VariableID::from(4), DecisionVariable::continuous()),
        ]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();
    instance
        .partial_evaluate(&v1::State::from(HashMap::from([(2, 1.0)])), ATol::default())
        .unwrap();

    let inactive_before = instance.inactive_one_hot_constraints().clone();
    let state = v1::State::from(HashMap::from([(4, 2.0)]));
    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
        Some(PartialEvaluatePlan::FixedValuesOnly { .. })
    ));

    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(4)),
        Some(2.0)
    );
    assert_eq!(instance.inactive_one_hot_constraints(), &inactive_before);
}

#[test]
fn test_partial_evaluate_regular_plan_allows_inactive_special_rows() {
    use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), DecisionVariable::binary()),
            (VariableID::from(2), DecisionVariable::binary()),
            (VariableID::from(3), DecisionVariable::binary()),
            (VariableID::from(4), DecisionVariable::continuous()),
        ]))
        .active_constraints(BTreeMap::from([(
            ConstraintID::from(10),
            Constraint::equal_to_zero(Function::from(linear!(4))),
        )]))
        .build()
        .unwrap();
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();
    instance
        .partial_evaluate(&v1::State::from(HashMap::from([(2, 1.0)])), ATol::default())
        .unwrap();

    let inactive_before = instance.inactive_one_hot_constraints().clone();
    let state = v1::State::from(HashMap::from([(4, 2.0)]));
    let err = instance
        .clone()
        .partial_evaluate(&state, ATol::default())
        .unwrap_err();
    assert!(err.is::<crate::InfeasibleDetected>());
    let state = v1::State::from(HashMap::from([(4, 0.0)]));
    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));

    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(instance.inactive_one_hot_constraints(), &inactive_before);
    assert!(instance
        .active_constraints()
        .get(&ConstraintID::from(10))
        .unwrap()
        .required_ids()
        .is_empty());
}

fn regular_plan_instance() -> Instance {
    let named_function_id = crate::NamedFunctionID::from(1);
    let constraint_id = ConstraintID::from(1);
    let remaining_constraint_id = ConstraintID::from(2);
    let inactive_constraint_id = ConstraintID::from(10);
    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "test".to_string(),
        parameters: Default::default(),
    };
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from((linear!(1) + linear!(3)).unwrap()))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::integer()),
            (VariableID::from(2), crate::DecisionVariable::continuous()),
            (VariableID::from(3), crate::DecisionVariable::continuous()),
        ]))
        .fixed_decision_variable_values(BTreeMap::from([(VariableID::from(2), 3.0)]))
        .active_constraints(BTreeMap::from([
            (
                constraint_id,
                Constraint::equal_to_zero(Function::from((linear!(1) + linear!(3)).unwrap())),
            ),
            (
                remaining_constraint_id,
                Constraint::equal_to_zero(Function::from(linear!(3))),
            ),
        ]))
        .inactive_constraints(BTreeMap::from([(
            inactive_constraint_id,
            (
                Constraint::equal_to_zero(Function::from(linear!(2))),
                inactive_metadata,
            ),
        )]))
        .named_functions(BTreeMap::from([(
            named_function_id,
            crate::NamedFunction {
                function: Function::from(
                    ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
                ),
            },
        )]))
        .build()
        .unwrap()
}

#[test]
fn partial_evaluate_preserves_reporting_context_in_every_path() {
    use crate::{OneHotConstraint, OneHotConstraintID};
    for path in ["fixed_only", "regular", "dependent", "one_hot"] {
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(if path == "fixed_only" {
                Function::Zero
            } else {
                Function::from((linear!(1) + linear!(2)).unwrap())
            })
            .decision_variables(BTreeMap::from([
                (VariableID::from(1), DecisionVariable::binary()),
                (VariableID::from(2), DecisionVariable::binary()),
                (VariableID::from(3), DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(
                ConstraintID::from(7),
                (
                    Constraint::equal_to_zero(Function::from(
                        ((linear!(1) + linear!(2)).unwrap() + coeff!(-1.0)).unwrap(),
                    )),
                    InactiveConstraintMetadata {
                        skip_feasibility_check: false,
                        reason: "source".into(),
                        ..Default::default()
                    },
                ),
            )]))
            .named_functions(BTreeMap::from([(
                NamedFunctionID::from(9),
                NamedFunction {
                    function: Function::from(
                        ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
                    ),
                },
            )]))
            .build()
            .unwrap();
        instance
            .set_named_function_label(
                NamedFunctionID::from(9),
                crate::ModelingLabel {
                    name: Some("source_metric".into()),
                    subscripts: vec![4],
                    ..Default::default()
                },
            )
            .unwrap();
        if path == "dependent" {
            instance.decision_variable_dependency =
                crate::assign! { 3 <- coeff!(2.0) * linear!(1) };
        } else if path == "one_hot" {
            instance
                .one_hot_constraint_collection
                .insert_active_with_context(
                    OneHotConstraintID::from(8),
                    OneHotConstraint::new([1, 2].into_iter().map(VariableID::from).collect())
                        .unwrap(),
                    crate::ConstraintContext::default(),
                )
                .unwrap();
        }
        let state = v1::State::from_iter([(1, 1.0)]);
        let atol = ATol::default();
        let plan = PartialEvaluatePlan::prepare(&instance, &state, atol).unwrap();
        match path {
            "fixed_only" => assert!(matches!(
                plan,
                Some(PartialEvaluatePlan::FixedValuesOnly { .. })
            )),
            "regular" => assert!(matches!(
                plan,
                Some(PartialEvaluatePlan::Replacement { .. })
            )),
            _ => assert!(plan.is_none()),
        }
        let mut borrowed = instance.clone();
        borrowed.partial_evaluate(&state, atol).unwrap();
        let consumed = instance
            .clone()
            .into_partial_evaluated(&state, atol)
            .unwrap();
        assert_eq!(borrowed, consumed);
        assert_eq!(
            borrowed.named_function_table(),
            instance.named_function_table()
        );
        assert_eq!(
            borrowed.inactive_constraints(),
            instance.inactive_constraints()
        );
        assert_eq!(borrowed.constraint_context(), instance.constraint_context());
        if path == "one_hot" {
            assert_eq!(
                borrowed.fixed_decision_variable_value(VariableID::from(2)),
                Some(0.0)
            );
        }
        if path == "dependent" {
            assert_eq!(
                borrowed.fixed_decision_variable_value(VariableID::from(3)),
                Some(2.0)
            );
        }
        let expected = instance
            .evaluate(&v1::State::from_iter([(1, 1.0), (2, 0.0), (3, 2.0)]), atol)
            .unwrap();
        let actual = borrowed
            .evaluate(&v1::State::from_iter([(2, 0.0), (3, 2.0)]), atol)
            .unwrap();
        assert_eq!(
            actual.evaluated_named_function_table(),
            expected.evaluated_named_function_table()
        );
        assert_eq!(actual.objective(), expected.objective());
    }
}

#[test]
fn test_partial_evaluate_active_regular_shape_uses_replacement_plan() {
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::Zero)
        .decision_variables(BTreeMap::from([(
            VariableID::from(1),
            crate::DecisionVariable::continuous(),
        )]))
        .active_constraints(BTreeMap::from([(
            ConstraintID::from(1),
            Constraint::equal_to_zero(Function::from(linear!(1))),
        )]))
        .build()
        .unwrap();
    let state = v1::State::from(HashMap::from([(1, 2.0)]));
    let err = instance
        .clone()
        .partial_evaluate(&state, ATol::default())
        .unwrap_err();
    assert!(err.is::<crate::InfeasibleDetected>());
    let state = v1::State::from(HashMap::from([(1, 0.0)]));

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
}

#[test]
fn test_partial_evaluate_regular_plan_matches_consuming_path() {
    let instance = regular_plan_instance();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 2.0625)]));

    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, atol).unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));

    let mut borrowed = instance.clone();
    borrowed.partial_evaluate(&state, atol).unwrap();
    let consumed = instance
        .clone()
        .into_partial_evaluated(&state, atol)
        .unwrap();

    assert_eq!(borrowed, consumed);
    assert_eq!(
        borrowed.fixed_decision_variable_values(),
        &BTreeMap::from([(VariableID::from(1), 2.0), (VariableID::from(2), 3.0)])
    );
    assert_eq!(
        borrowed.objective().required_ids(),
        VariableIDSet::from([VariableID::from(3)])
    );
    assert_eq!(
        borrowed
            .active_constraints()
            .get(&ConstraintID::from(1))
            .unwrap()
            .required_ids(),
        VariableIDSet::from([VariableID::from(3)])
    );

    let original_solution = instance
        .evaluate(
            &v1::State::from(HashMap::from([(1, 2.0625), (3, 5.0)])),
            atol,
        )
        .unwrap();
    let rewritten_solution = borrowed
        .evaluate(&v1::State::from(HashMap::from([(3, 5.0)])), atol)
        .unwrap();
    assert_eq!(
        original_solution.objective(),
        rewritten_solution.objective()
    );
    assert_eq!(
        original_solution
            .evaluated_named_functions()
            .get(&crate::NamedFunctionID::from(1))
            .unwrap()
            .evaluated_value(),
        rewritten_solution
            .evaluated_named_functions()
            .get(&crate::NamedFunctionID::from(1))
            .unwrap()
            .evaluated_value()
    );
}

#[test]
fn test_partial_evaluate_regular_plan_replaces_only_overlapping_functions() {
    let changed_constraint_id = ConstraintID::from(1);
    let unchanged_constraint_id = ConstraintID::from(2);
    let overlapping_named_function_id = NamedFunctionID::from(1);
    let unchanged_named_function_id = NamedFunctionID::from(2);
    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "test".to_string(),
        parameters: Default::default(),
    };
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(3)))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(2), crate::DecisionVariable::continuous()),
            (VariableID::from(3), crate::DecisionVariable::continuous()),
        ]))
        .active_constraints(BTreeMap::from([
            (
                changed_constraint_id,
                Constraint::less_than_or_equal_to_zero(Function::from(
                    (linear!(1) + linear!(3)).unwrap(),
                )),
            ),
            (
                unchanged_constraint_id,
                Constraint::equal_to_zero(Function::from(linear!(3))),
            ),
        ]))
        .inactive_constraints(BTreeMap::from([(
            ConstraintID::from(10),
            (
                Constraint::equal_to_zero(Function::from(linear!(2))),
                inactive_metadata,
            ),
        )]))
        .named_functions(BTreeMap::from([
            (
                overlapping_named_function_id,
                NamedFunction {
                    function: Function::from((linear!(1) + linear!(3)).unwrap()),
                },
            ),
            (
                unchanged_named_function_id,
                NamedFunction {
                    function: Function::from(linear!(3)),
                },
            ),
        ]))
        .build()
        .unwrap();
    let state = v1::State::from(HashMap::from([(1, 2.0)]));

    let Some(PartialEvaluatePlan::Replacement {
        objective,
        active_constraint_replacements,
        ..
    }) = PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap()
    else {
        panic!("regular-only shape with inactive rows must use replacement planning");
    };

    assert!(objective.is_none());
    assert_eq!(
        active_constraint_replacements
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![changed_constraint_id]
    );

    let original_objective = instance.objective().clone();
    let original_unchanged_constraint = instance
        .active_constraints()
        .get(&unchanged_constraint_id)
        .unwrap()
        .clone();
    let original_named_functions = instance.named_function_table().clone();
    let mut rewritten = instance;
    rewritten.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(rewritten.objective(), &original_objective);
    assert_eq!(
        rewritten.active_constraints().get(&unchanged_constraint_id),
        Some(&original_unchanged_constraint)
    );
    assert_eq!(rewritten.named_function_table(), &original_named_functions);
    assert_eq!(
        rewritten
            .active_constraints()
            .get(&changed_constraint_id)
            .unwrap()
            .equality,
        crate::Equality::LessThanOrEqualToZero
    );
}

#[test]
fn test_partial_evaluate_regular_plan_error_leaves_original_unchanged() {
    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "test".to_string(),
        parameters: Default::default(),
    };
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()))
        .decision_variables(BTreeMap::from([(
            VariableID::from(1),
            crate::DecisionVariable::continuous(),
        )]))
        .active_constraints(BTreeMap::new())
        .inactive_constraints(BTreeMap::from([(
            ConstraintID::from(1),
            (
                Constraint::equal_to_zero(Function::from(linear!(1))),
                inactive_metadata,
            ),
        )]))
        .build()
        .unwrap();
    assert!(matches!(
        PartialEvaluatePlan::prepare(
            &instance,
            &v1::State::from(HashMap::from([(1, 1.0)])),
            ATol::default(),
        )
        .unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));
    let before = instance.clone();

    let err = instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(1, f64::MAX)])),
            ATol::default(),
        )
        .unwrap_err();

    assert!(
        err.to_string().contains("finite"),
        "unexpected error: {err}"
    );
    assert_eq!(instance, before);
}

#[test]
fn test_partial_evaluate_active_special_constraint_stays_on_fallback_path() {
    use crate::{DecisionVariable, OneHotConstraint, OneHotConstraintID};

    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "test".to_string(),
        parameters: Default::default(),
    };
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(
            ((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap(),
        ))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), DecisionVariable::binary()),
            (VariableID::from(2), DecisionVariable::binary()),
            (VariableID::from(3), DecisionVariable::binary()),
        ]))
        .active_constraints(BTreeMap::new())
        .inactive_constraints(BTreeMap::from([(
            ConstraintID::from(10),
            (
                Constraint::equal_to_zero(Function::from(linear!(1))),
                inactive_metadata,
            ),
        )]))
        .build()
        .unwrap();
    let state = v1::State::from(HashMap::from([(2, 1.0)]));
    assert!(matches!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default()).unwrap(),
        Some(PartialEvaluatePlan::Replacement { .. })
    ));
    instance
        .one_hot_constraint_collection
        .insert_active_with_context(
            OneHotConstraintID::from(1),
            OneHotConstraint::new([1, 2, 3].into_iter().map(VariableID::from).collect()).unwrap(),
            crate::ConstraintContext::default(),
        )
        .unwrap();

    assert!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default())
            .unwrap()
            .is_none()
    );

    let mut with_output = instance.clone();
    assert!(with_output.convert_active_objective(Sense::Maximize));
    let output = with_output.output_objective().cloned().unwrap();

    let mut borrowed = instance.clone();
    borrowed.partial_evaluate(&state, ATol::default()).unwrap();
    let consumed = instance
        .into_partial_evaluated(&state, ATol::default())
        .unwrap();

    assert_eq!(borrowed, consumed);
    assert!(borrowed.one_hot_constraint_collection.active().is_empty());
    assert_eq!(borrowed.one_hot_constraint_collection.inactive().len(), 1);
    assert_eq!(
        borrowed.fixed_decision_variable_values(),
        &BTreeMap::from([
            (VariableID::from(1), 0.0),
            (VariableID::from(2), 1.0),
            (VariableID::from(3), 0.0),
        ])
    );

    with_output
        .partial_evaluate(&state, ATol::default())
        .unwrap();
    assert_eq!(with_output.output_objective(), Some(&output));
    let solution = with_output
        .evaluate(&v1::State::default(), ATol::default())
        .unwrap();
    assert_eq!(*solution.sense(), Some(Sense::Minimize));
    assert_eq!(*solution.objective(), 1.0);
}

#[test]
fn test_partial_evaluate_normalizes_constant_dependency_from_input() {
    let mut instance = dependent_instance_y_eq_2x();

    let state = v1::State::from(HashMap::from([(1, 2.0)]));
    assert!(
        PartialEvaluatePlan::prepare(&instance, &state, ATol::default())
            .unwrap()
            .is_none()
    );

    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(
        instance.fixed_decision_variable_values(),
        &BTreeMap::from([(VariableID::from(1), 2.0), (VariableID::from(10), 4.0)])
    );
    assert!(instance.decision_variable_dependency.is_empty());
    assert_eq!(
        instance
            .populate_state(v1::State::default(), ATol::default())
            .unwrap()
            .entries,
        HashMap::from([(1, 2.0), (10, 4.0)])
    );
}

#[test]
fn test_partial_evaluate_dependency_overflow_is_unclassified_and_atomic() {
    let mut instance = dependent_instance_y_eq_2x();
    instance.decision_variable_dependency = crate::assign! {
        10 <- coeff!(f64::MAX) * linear!(1)
    };
    let before = instance.clone();

    let error = instance
        .partial_evaluate(
            &v1::State::from(HashMap::from([(1, f64::MAX)])),
            ATol::default(),
        )
        .unwrap_err();

    assert!(!error.is::<crate::CoefficientError>());
    assert!(error
        .to_string()
        .contains("failed to normalize dependent variable"));
    assert_eq!(instance, before);
}

#[test]
fn test_partial_evaluate_accepts_consistent_dependent_assertion() {
    let mut instance = dependent_instance_y_eq_2x();

    let state = v1::State::from(HashMap::from([(1, 2.0), (10, 4.0)]));
    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(
        instance.fixed_decision_variable_values(),
        &BTreeMap::from([(VariableID::from(1), 2.0), (VariableID::from(10), 4.0)])
    );
    assert!(instance.decision_variable_dependency.is_empty());
}

#[test]
fn test_partial_evaluate_rejects_inconsistent_dependent_assertion_atomically() {
    let mut instance = dependent_instance_y_eq_2x();

    let state = v1::State::from(HashMap::from([(1, 2.0), (10, 5.0)]));
    let err = instance
        .partial_evaluate(&state, ATol::default())
        .unwrap_err();

    assert!(matches!(
        err.downcast_ref::<InconsistentDependentValue>(),
        Some(InconsistentDependentValue {
            id,
            state_value,
            dependency_value,
        }) if *id == VariableID::from(10)
            && *state_value == 5.0
            && *dependency_value == 4.0
    ));
    assert!(
        err.to_string()
            .contains("state value for dependent variable VariableID(10) is inconsistent"),
        "unexpected error: {err}"
    );
    assert!(instance.fixed_decision_variable_values().is_empty());
    assert!(instance
        .decision_variable_dependency
        .get(&VariableID::from(10))
        .is_some());
}

#[test]
fn test_partial_evaluate_rejects_unverifiable_dependent_assertion_atomically() {
    let mut instance = dependent_instance_y_eq_2x();

    let state = v1::State::from(HashMap::from([(10, 4.0)]));
    let err = instance
        .partial_evaluate(&state, ATol::default())
        .unwrap_err();

    assert_eq!(
        err.downcast_ref::<UnverifiableDependentAssertion>()
            .map(|error| (error.id, &error.required_ids)),
        Some((
            VariableID::from(10),
            &VariableIDSet::from([VariableID::from(1)]),
        ))
    );
    assert!(
        err.to_string()
            .contains("Dependent variable (ID=10) cannot be asserted"),
        "unexpected error: {err}"
    );
    assert!(instance.fixed_decision_variable_values().is_empty());
    assert_eq!(
        instance.fixed_decision_variable_value(VariableID::from(10)),
        None
    );
    assert!(instance
        .decision_variable_dependency
        .get(&VariableID::from(10))
        .is_some());
}

#[test]
fn test_partial_evaluate_normalizes_dependency_chain_in_order() {
    let decision_variables = BTreeMap::from([
        (VariableID::from(1), crate::DecisionVariable::continuous()),
        (VariableID::from(10), crate::DecisionVariable::continuous()),
        (VariableID::from(11), crate::DecisionVariable::continuous()),
    ]);
    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(decision_variables)
        .active_constraints(BTreeMap::new())
        .decision_variable_dependency(crate::assign! {
            10 <- coeff!(2.0) * linear!(1),
            11 <- linear!(10) + coeff!(1.0)
        })
        .build()
        .unwrap();

    let state = v1::State::from(HashMap::from([(1, 2.0)]));
    instance.partial_evaluate(&state, ATol::default()).unwrap();

    assert_eq!(
        instance.fixed_decision_variable_values(),
        &BTreeMap::from([
            (VariableID::from(1), 2.0),
            (VariableID::from(10), 4.0),
            (VariableID::from(11), 5.0),
        ])
    );
    assert!(instance.decision_variable_dependency.is_empty());
}
