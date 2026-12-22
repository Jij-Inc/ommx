use super::*;
use crate::instance::fixtures::{
    dependent_instance_y_eq_2x, fixed_and_dependent_canonicalization_instance,
    state_canonicalization_instance,
};
use crate::{
    coeff, constraint::InactiveConstraintMetadata, linear, UnverifiableDependentAssertion,
};
use proptest::prelude::*;
use std::collections::HashMap;

proptest! {
    #[test]
    fn test_evaluate_instance(
        (instance, state) in Instance::arbitrary()
            .prop_flat_map(|instance| {
                let state = instance.arbitrary_state();
                (Just(instance), state)
            })
    ) {
        match instance.evaluate(&state, ATol::default()) {
            Ok(solution) => {
                // A successfully evaluated solution must contain the fully populated state.
                let ids: VariableIDSet = solution
                    .state()
                    .entries
                    .keys()
                    .map(|id| VariableID::from(*id))
                    .collect();
                let all: VariableIDSet =
                    instance.decision_variables().keys().copied().collect();
                prop_assert_eq!(ids, all);
            }
            Err(error) => {
                prop_assert!(
                    error.is::<crate::FunctionEvaluationError>(),
                    "arbitrary valid state produced a non-function evaluation error: {error:#}",
                );
            }
        }
    }
}

fn state_validation_instance() -> Instance {
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from((linear!(1) + linear!(2)).unwrap()))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::continuous()),
            (VariableID::from(2), crate::DecisionVariable::continuous()),
        ]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap()
}

#[test]
fn populate_state_canonicalizes_discrete_values_within_atol() {
    let instance = state_canonicalization_instance();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([
        (1, 1.0625),
        (2, -2.0625),
        (3, -1.9375),
        (4, 2.125),
        (5, -2.125),
    ]));

    let populated = instance.populate_state(state.clone(), atol).unwrap();
    assert_eq!(
        populated.entries,
        HashMap::from([(1, 1.0), (2, -2.0), (3, -2.0), (4, 2.125), (5, -2.125),])
    );

    let solution = instance.evaluate(&state, atol).unwrap();
    assert_eq!(solution.state(), populated);
    assert_eq!(*solution.objective(), 1.0);
    assert!(solution.feasible_decision_variables());
}

#[test]
fn populate_state_canonicalizes_discrete_values_at_the_atol_boundary() {
    let instance = state_canonicalization_instance();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 1.125), (2, -2.125), (3, -1.875)]));

    let populated = instance.populate_state(state.clone(), atol).unwrap();
    assert_eq!(populated.entries.get(&1), Some(&1.0));
    assert_eq!(populated.entries.get(&2), Some(&-2.0));
    assert_eq!(populated.entries.get(&3), Some(&-2.0));

    let solution = instance.evaluate(&state, atol).unwrap();
    assert_eq!(solution.state(), populated);
    assert!(solution.feasible_decision_variables());
}

#[test]
fn canonicalization_boundary_is_separate_from_solution_feasibility() {
    let instance = state_canonicalization_instance();
    let atol = ATol::new(1.0).unwrap();
    let state = v1::State::from(HashMap::from([(1, 2.0)]));

    let populated = instance.populate_state(state.clone(), atol).unwrap();
    assert_eq!(populated.entries.get(&1), Some(&1.0));

    // Canonicalization includes the boundary relative to the selected
    // Binary value. Solution feasibility still applies kind and bound
    // checks under the same deliberately large tolerance.
    let solution = instance.evaluate(&state, atol).unwrap();
    assert!(solution.feasible_decision_variables());

    let mut rewritten = instance.clone();
    rewritten.partial_evaluate(&state, atol).unwrap();
    assert_eq!(
        rewritten.fixed_decision_variable_value(VariableID::from(1)),
        Some(1.0)
    );
    let rewritten_solution = rewritten.evaluate(&v1::State::default(), atol).unwrap();
    assert_eq!(rewritten_solution.state(), populated);
    assert!(rewritten_solution.feasible_decision_variables());
}

#[test]
fn populate_state_preserves_finite_values_outside_discrete_tolerance() {
    let instance = state_canonicalization_instance();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 0.5), (2, -2.25), (3, 1.5)]));

    let populated = instance.populate_state(state.clone(), atol).unwrap();
    assert_eq!(populated.entries.get(&1), Some(&0.5));
    assert_eq!(populated.entries.get(&2), Some(&-2.25));
    assert_eq!(populated.entries.get(&3), Some(&1.5));

    let solution = instance.evaluate(&state, atol).unwrap();
    assert_eq!(solution.state().entries.get(&1), Some(&0.5));
    assert_eq!(solution.state().entries.get(&2), Some(&-2.25));
    assert_eq!(solution.state().entries.get(&3), Some(&1.5));
    assert!(!solution.feasible_decision_variables());
}

#[test]
fn populate_state_rejects_non_finite_solver_values() {
    let instance = state_canonicalization_instance();

    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let error = instance
            .populate_state(
                v1::State::from(HashMap::from([(1, value)])),
                ATol::default(),
            )
            .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<DecisionVariableError>(),
            Some(DecisionVariableError::NonFiniteValue { id, value })
                if *id == VariableID::from(1) && !value.is_finite()
        ));
    }
}

#[test]
fn evaluate_samples_normalizes_negative_zero_and_regroups_sample_ids() {
    let instance = state_canonicalization_instance();
    let atol = ATol::new(0.5).unwrap();
    let negative = v1::State::from(HashMap::from([(1, 0.0), (2, -0.25)]));
    let positive = v1::State::from(HashMap::from([(1, 0.0), (2, 0.25)]));

    let populated = instance.populate_state(negative.clone(), atol).unwrap();
    assert_eq!(populated.entries[&2].to_bits(), 0.0_f64.to_bits());

    let samples = crate::Sampled::new(
        [
            vec![crate::SampleID::from(7)],
            vec![crate::SampleID::from(8)],
        ],
        [negative, positive],
    )
    .unwrap();
    let sample_set = instance.evaluate_samples(&samples, atol).unwrap();
    let integer_samples = sample_set
        .decision_variables()
        .get(&VariableID::from(2))
        .unwrap()
        .samples();

    for sample_id in [crate::SampleID::from(7), crate::SampleID::from(8)] {
        assert_eq!(
            integer_samples.get(sample_id).unwrap().to_bits(),
            0.0_f64.to_bits()
        );
    }
    let chunks = integer_samples.clone().chunk();
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].0.to_bits(), 0.0_f64.to_bits());
    assert_eq!(chunks[0].1.len(), 2);
}

#[test]
fn populate_state_uses_authoritative_fixed_and_canonical_dependent_values() {
    let instance = fixed_and_dependent_canonicalization_instance();
    let atol = ATol::new(0.125).unwrap();
    let state = v1::State::from(HashMap::from([(1, 1.0625), (10, 2.0), (20, 4.125)]));

    let populated = instance.populate_state(state, atol).unwrap();
    assert_eq!(
        populated.entries,
        HashMap::from([
            (1, 1.0),
            (10, 2.0),
            (11, 2_000_000.0),
            (20, 4.0),
            (30, 8.0),
            (40, 5.0 + 5e-7),
        ])
    );

    let fixed_error = instance
        .populate_state(v1::State::from(HashMap::from([(1, 1.0), (20, 4.25)])), atol)
        .unwrap_err();
    assert!(matches!(
        fixed_error.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::SubstitutedValueOverwrite {
            id,
            previous_value,
            new_value,
            ..
        }) if *id == VariableID::from(20)
            && *previous_value == 4.0
            && *new_value == 4.25
    ));

    let dependent_error = instance
        .populate_state(v1::State::from(HashMap::from([(1, 1.0), (10, 3.0)])), atol)
        .unwrap_err();
    assert!(matches!(
        dependent_error.downcast_ref::<InconsistentDependentValue>(),
        Some(InconsistentDependentValue {
            id,
            state_value,
            dependency_value,
        }) if *id == VariableID::from(10)
            && *state_value == 3.0
            && *dependency_value == 2.0 + 5e-7
    ));
}

#[test]
fn evaluate_samples_canonicalizes_values_and_preserves_sample_ids() {
    let instance = fixed_and_dependent_canonicalization_instance();
    let atol = ATol::new(0.125).unwrap();
    let samples = crate::Sampled::new(
        [
            vec![crate::SampleID::from(7), crate::SampleID::from(9)],
            vec![crate::SampleID::from(8)],
        ],
        [
            v1::State::from(HashMap::from([(1, 1.0625), (10, 2.0), (20, 4.125)])),
            v1::State::from(HashMap::from([(1, 1.9375), (10, 4.0), (20, 3.875)])),
        ],
    )
    .unwrap();

    let sample_set = instance.evaluate_samples(&samples, atol).unwrap();
    assert_eq!(
        sample_set.sample_ids(),
        crate::SampleIDSet::from([
            crate::SampleID::from(7),
            crate::SampleID::from(8),
            crate::SampleID::from(9),
        ])
    );
    assert_eq!(
        sample_set.objectives().get(crate::SampleID::from(7)),
        Some(&1.0)
    );
    assert_eq!(
        sample_set.objectives().get(crate::SampleID::from(9)),
        Some(&1.0)
    );
    assert_eq!(
        sample_set.objectives().get(crate::SampleID::from(8)),
        Some(&2.0)
    );

    for (id, shared_value, distinct_value) in [
        (1, 1.0, 2.0),
        (10, 2.0, 4.0),
        (11, 2_000_000.0, 4_000_000.0),
        (20, 4.0, 4.0),
        (30, 8.0, 8.0),
        (40, 5.0 + 5e-7, 5.0 + 5e-7),
    ] {
        let sampled = sample_set
            .decision_variables()
            .get(&VariableID::from(id))
            .unwrap()
            .samples();
        assert_eq!(sampled.get(crate::SampleID::from(7)), Some(&shared_value));
        assert_eq!(sampled.get(crate::SampleID::from(9)), Some(&shared_value));
        assert_eq!(sampled.get(crate::SampleID::from(8)), Some(&distinct_value));

        let chunks = sampled.clone().chunk();
        if shared_value == distinct_value {
            assert_eq!(chunks.len(), 1);
            assert_eq!(chunks[0].0, shared_value);
            assert_eq!(chunks[0].1.len(), 3);
        } else {
            assert_eq!(chunks.len(), 2);
            let shared_ids = &chunks
                .iter()
                .find(|(value, _)| *value == shared_value)
                .unwrap()
                .1;
            assert_eq!(shared_ids.len(), 2);
            assert!(shared_ids.contains(&crate::SampleID::from(7)));
            assert!(shared_ids.contains(&crate::SampleID::from(9)));

            let distinct_ids = &chunks
                .iter()
                .find(|(value, _)| *value == distinct_value)
                .unwrap()
                .1;
            assert_eq!(distinct_ids.len(), 1);
            assert!(distinct_ids.contains(&crate::SampleID::from(8)));
        }
    }
}

#[test]
fn evaluate_defaults_omitted_irrelevant_values_but_respects_explicit_values() {
    for (kind, lower, upper, default, explicit) in [
        (Kind::Binary, 0.0, 1.0, 0.0, 1.0),
        (Kind::Integer, 2.0, 5.0, 2.0, 4.0),
        (Kind::Continuous, -5.0, -2.0, -2.0, -3.0),
        (Kind::SemiInteger, 2.0, 5.0, 0.0, 3.0),
        (Kind::SemiContinuous, 2.0, 5.0, 0.0, 3.5),
    ] {
        let irrelevant = crate::DecisionVariable::new(
            kind,
            crate::Bound::new(lower, upper).unwrap(),
            ATol::default(),
        )
        .unwrap();
        let instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            BTreeMap::from([
                (VariableID::from(1), crate::DecisionVariable::binary()),
                (VariableID::from(2), irrelevant),
            ]),
            BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            instance.decision_variable_role(VariableID::from(2)),
            Some(crate::DecisionVariableRole::Irrelevant),
        );

        let defaulted = instance
            .evaluate(&v1::State::from_iter([(1, 1.0)]), ATol::default())
            .unwrap();
        assert_eq!(defaulted.state().entries[&2], default);

        let supplied = instance
            .evaluate(
                &v1::State::from_iter([(1, 1.0), (2, explicit)]),
                ATol::default(),
            )
            .unwrap();
        assert_eq!(supplied.state().entries[&2], explicit);
        assert_eq!(supplied.objective(), defaulted.objective());
    }
}

#[test]
fn evaluate_defaults_omitted_irrelevant_finite_domain_to_a_member() {
    let instance = Instance::new(
        Sense::Minimize,
        Function::Zero,
        BTreeMap::from([(
            VariableID::from(1),
            DecisionVariable::new_finite_domain(vec![-3.0, 2.0, 4.0]).unwrap(),
        )]),
        BTreeMap::new(),
    )
    .unwrap();
    let defaulted = instance
        .evaluate(&v1::State::default(), ATol::default())
        .unwrap();
    assert_eq!(defaulted.state().entries[&1], 2.0);
    let supplied = instance
        .evaluate(&v1::State::from_iter([(1, -3.0)]), ATol::default())
        .unwrap();
    assert_eq!(supplied.state().entries[&1], -3.0);
}

#[test]
fn test_populate_state_preserves_individual_state_shape_signals() {
    let instance = state_validation_instance();

    let missing = instance
        .populate_state(v1::State::default(), ATol::default())
        .unwrap_err();
    assert_eq!(
        missing
            .downcast_ref::<MissingStateEntries>()
            .map(|error| &error.ids),
        Some(&VariableIDSet::from([
            VariableID::from(1),
            VariableID::from(2),
        ]))
    );

    let unknown = instance
        .populate_state(
            v1::State::from(HashMap::from([(1, 0.0), (99, 0.0)])),
            ATol::default(),
        )
        .unwrap_err();
    assert_eq!(
        unknown
            .downcast_ref::<UnknownStateEntries>()
            .map(|error| &error.ids),
        Some(&VariableIDSet::from([VariableID::from(99)]))
    );
}

#[test]
fn test_populate_state_rejects_non_finite_fixed_value_from_state() {
    let decision_variables = BTreeMap::from([
        (VariableID::from(1), crate::DecisionVariable::continuous()),
        (VariableID::from(2), crate::DecisionVariable::continuous()),
    ]);
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(decision_variables)
        .fixed_decision_variable_values(BTreeMap::from([(VariableID::from(2), 3.0)]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();
    let state = v1::State::from(HashMap::from([(1, 1.0), (2, f64::NAN)]));

    let err = instance.populate_state(state, ATol::default()).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::NonFiniteValue { id, value })
            if *id == VariableID::from(2) && value.is_nan()
    ));
    assert!(err.to_string().contains("must be finite"));

    let error = instance
        .populate_state(
            v1::State::from(HashMap::from([(1, 1.0), (2, 4.0)])),
            ATol::default(),
        )
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<DecisionVariableError>(),
        Some(DecisionVariableError::SubstitutedValueOverwrite {
            id,
            previous_value,
            new_value,
            ..
        }) if *id == VariableID::from(2)
            && *previous_value == 3.0
            && *new_value == 4.0
    ));
}

#[test]
fn inactive_constraint_evaluation_uses_populated_values() {
    let x = VariableID::from(1);
    let y = VariableID::from(2);
    let constraint_id = ConstraintID::from(1);
    let atol = ATol::default();
    for skip_feasibility_check in [false, true] {
        let instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(BTreeMap::from([
                (x, crate::DecisionVariable::binary()),
                (y, crate::DecisionVariable::binary()),
            ]))
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(
                constraint_id,
                (
                    Constraint::equal_to_zero(Function::from((linear!(2) + coeff!(-1.0)).unwrap())),
                    InactiveConstraintMetadata {
                        skip_feasibility_check,
                        reason: "report".into(),
                        parameters: Default::default(),
                    },
                ),
            )]))
            .build()
            .unwrap();

        assert_eq!(instance.required_ids(), VariableIDSet::from([x]));
        assert_eq!(
            instance.constraint_collection().required_ids(),
            VariableIDSet::from([y]),
        );
        let state = v1::State::from(HashMap::from([(1, 1.0)]));
        let populated = instance.populate_state(state.clone(), atol).unwrap();
        assert_eq!(populated.entries, HashMap::from([(1, 1.0), (2, 0.0)]));
        let solution = instance.evaluate(&state, atol).unwrap();
        assert_eq!(solution.state(), populated);
        assert_eq!(
            solution.evaluated_constraints()[&constraint_id].violation(),
            1.0,
        );
        assert_eq!(solution.feasible(), skip_feasibility_check);
        assert!(solution.feasible_relaxed());

        let supplied = v1::State::from(HashMap::from([(1, 1.0), (2, 1.0)]));
        let solution = instance.evaluate(&supplied, atol).unwrap();
        assert_eq!(solution.state(), supplied);
        assert_eq!(
            solution.evaluated_constraints()[&constraint_id].violation(),
            0.0,
        );
        assert!(solution.feasible());
    }
}

#[test]
fn test_evaluate_samples_preserves_sample_groups_for_decision_variables() {
    let instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(BTreeMap::from([(
            VariableID::from(1),
            crate::DecisionVariable::continuous(),
        )]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap();
    let samples = crate::Sampled::new(
        [
            vec![crate::SampleID::from(0)],
            vec![crate::SampleID::from(1)],
            vec![crate::SampleID::from(2)],
        ],
        [
            v1::State::from(HashMap::from([(1, 2.0)])),
            v1::State::from(HashMap::from([(1, 7.0)])),
            v1::State::from(HashMap::from([(1, 2.0)])),
        ],
    )
    .unwrap();

    let sample_set = instance
        .evaluate_samples(&samples, ATol::default())
        .unwrap();
    let sampled = sample_set
        .decision_variables()
        .get(&VariableID::from(1))
        .unwrap()
        .samples();

    assert_eq!(sampled.get(crate::SampleID::from(0)), Some(&2.0));
    assert_eq!(sampled.get(crate::SampleID::from(1)), Some(&7.0));
    assert_eq!(sampled.get(crate::SampleID::from(2)), Some(&2.0));

    let chunks = sampled.clone().chunk();
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].0, 2.0);
    assert_eq!(chunks[0].1.len(), 2);
    assert!(chunks[0].1.contains(&crate::SampleID::from(0)));
    assert!(chunks[0].1.contains(&crate::SampleID::from(2)));
    assert_eq!(chunks[1].0, 7.0);
    assert_eq!(chunks[1].1.len(), 1);
    assert!(chunks[1].1.contains(&crate::SampleID::from(1)));
}

#[test]
fn test_populate_state_preserves_inconsistent_dependent_value_payload() {
    let instance = dependent_instance_y_eq_2x();
    let state = v1::State::from(HashMap::from([(1, 2.0), (10, 5.0)]));

    let err = instance.populate_state(state, ATol::default()).unwrap_err();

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
}

#[test]
fn test_populate_state_rejects_non_finite_existing_dependent_value() {
    let decision_variables = BTreeMap::from([
        (VariableID::from(1), crate::DecisionVariable::continuous()),
        (VariableID::from(10), crate::DecisionVariable::continuous()),
    ]);
    let mut instance = Instance::new(
        Sense::Minimize,
        Function::from(linear!(1)),
        decision_variables,
        BTreeMap::new(),
    )
    .unwrap();
    instance.decision_variable_dependency = crate::assign! {
        10 <- linear!(1)
    };
    let state = v1::State::from(HashMap::from([(1, 1.0), (10, f64::INFINITY)]));

    let err = instance.populate_state(state, ATol::default()).unwrap_err();
    assert!(err.to_string().contains("must be finite"));
}

#[test]
fn test_populate_state_rejects_non_finite_dependent_evaluation() {
    let decision_variables = BTreeMap::from([
        (VariableID::from(1), crate::DecisionVariable::continuous()),
        (VariableID::from(10), crate::DecisionVariable::continuous()),
    ]);
    let mut instance = Instance::new(
        Sense::Minimize,
        Function::from(linear!(1)),
        decision_variables,
        BTreeMap::new(),
    )
    .unwrap();
    instance.decision_variable_dependency = crate::assign! {
        10 <- coeff!(f64::MAX) * linear!(1)
    };
    let state = v1::State::from(HashMap::from([(1, f64::MAX)]));

    let err = instance.populate_state(state, ATol::default()).unwrap_err();
    assert!(!err.is::<MissingStateEntries>());
    assert!(!err.is::<UnknownStateEntries>());
    assert!(!err.is::<InconsistentDependentValue>());
    assert!(!err.is::<UnverifiableDependentAssertion>());
    assert!(!err.is::<DecisionVariableError>());
    assert!(err
        .to_string()
        .contains("failed to evaluate dependent variable VariableID(10)"));
    assert!(!err.is::<crate::FunctionEvaluationError>());
}

/// Test that named functions can reference fixed, dependent, and irrelevant variables
#[test]
fn test_evaluate_named_function_with_fixed_dependent_irrelevant_variables() {
    use crate::{DecisionVariable, NamedFunction, NamedFunctionID};
    use maplit::btreemap;

    // Create decision variables:
    // x1 (id=1): used in objective
    // x2 (id=2): fixed variable (value = 3.0)
    // x3 (id=3): dependent on x4 (x3 = 2 * x4)
    // x4 (id=4): irrelevant (not used in objective/constraints)
    // x5 (id=5): only used in named_functions

    let x1 = DecisionVariable::continuous();
    let x2 = DecisionVariable::continuous();
    let x3 = DecisionVariable::continuous();
    let x4 = DecisionVariable::continuous();
    let x5 = DecisionVariable::continuous();

    let decision_variables = btreemap! {
        VariableID::from(1) => x1,
        VariableID::from(2) => x2,
        VariableID::from(3) => x3,
        VariableID::from(4) => x4,
        VariableID::from(5) => x5,
    };

    // Objective: minimize x1 (only x1 is "active")
    let objective = Function::from(linear!(1));

    // Create instance with dependency: x3 = 2 * x4
    let decision_variable_dependency = crate::AcyclicAssignments::new(vec![(
        VariableID::from(3),
        Function::from(coeff!(2.0) * linear!(4)),
    )])
    .unwrap();

    // Named function: f = x2 + x3 + x4 + x5
    // This references:
    // - x2: fixed variable
    // - x3: dependent variable
    // - x4: irrelevant variable
    // - x5: only used in named function
    let named_function = NamedFunction {
        function: Function::from(
            (((linear!(2) + linear!(3)).unwrap() + linear!(4)).unwrap() + linear!(5)).unwrap(),
        ),
    };

    let named_functions = btreemap! {
        NamedFunctionID::from(1) => named_function,
    };

    let mut instance = Instance::builder()
        .sense(Sense::Minimize)
        .objective(objective)
        .decision_variables(decision_variables)
        .fixed_decision_variable_values(btreemap! {
            VariableID::from(2) => 3.0,
        })
        .active_constraints(BTreeMap::new()) // No constraints
        .named_functions(named_functions)
        .build()
        .unwrap();
    instance.decision_variable_dependency = decision_variable_dependency;

    // Verify the roles: x1 is active, x2 is fixed, x3 is dependent,
    // x4 and x5 should be irrelevant (named_functions do not contribute to "active")
    let usage = instance.decision_variable_usage();
    assert!(usage.active().contains(&VariableID::from(1)));
    assert!(usage.fixed().contains_key(&VariableID::from(2)));
    assert!(usage.dependent().contains(&VariableID::from(3)));
    assert!(usage.irrelevant().contains(&VariableID::from(4)));
    assert!(usage.irrelevant().contains(&VariableID::from(5)));

    // Create state: x1=1.0, x4=2.0, x5=10.0
    // x2 is fixed to 3.0
    // x3 is dependent: x3 = 2 * x4 = 4.0
    let state = v1::State::from(HashMap::from([(1, 1.0), (4, 2.0), (5, 10.0)]));

    let solution = instance.evaluate(&state, ATol::default()).unwrap();

    // Check objective value
    assert_eq!(*solution.objective(), 1.0);

    // Check named function evaluation
    // f = x2 + x3 + x4 + x5 = 3.0 + 4.0 + 2.0 + 10.0 = 19.0
    let evaluated_nf = solution
        .evaluated_named_functions()
        .get(&NamedFunctionID::from(1))
        .unwrap();
    assert_eq!(evaluated_nf.evaluated_value(), 19.0);

    // Check used_decision_variable_ids of the evaluated named function
    // It contains the variable IDs referenced in the named function's expression,
    // which are x2, x3, x4, x5 (dependency substitution is done at the state level,
    // not at the expression level)
    let used_ids = evaluated_nf.used_decision_variable_ids();
    assert!(used_ids.contains(&VariableID::from(2)));
    assert!(used_ids.contains(&VariableID::from(3)));
    assert!(used_ids.contains(&VariableID::from(4)));
    assert!(used_ids.contains(&VariableID::from(5)));
    // x1 is not used in the named function
    assert!(!used_ids.contains(&VariableID::from(1)));
}
