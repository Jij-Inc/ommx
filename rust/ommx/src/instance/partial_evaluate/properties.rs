//! Properties and regression cases for partial evaluation.
use crate::instance::fixtures::binary_chain;
use crate::{
    coeff, linear, quadratic, random::arbitrary_split_state, v1::State, ATol, Constraint,
    DecisionVariable, Evaluate, InfeasibilityDerivation, InfeasibleDetected, Instance,
    OneHotConstraint, PropagationDiagnostic, Sense, Sos1Constraint,
};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn polynomial_instance() -> Instance {
    Instance::builder()
        .sense(Sense::Minimize)
        .objective((quadratic!(0, 1) + quadratic!(2)).unwrap().into())
        .decision_variables(
            (0..3)
                .map(|i| (i.into(), DecisionVariable::continuous()))
                .collect(),
        )
        .active_constraints(BTreeMap::from([
            (
                0.into(),
                Constraint::equal_to_zero((linear!(0) + linear!(2)).unwrap().into()),
            ),
            (
                1.into(),
                Constraint::less_than_or_equal_to_zero(
                    (quadratic!(1, 2) + quadratic!(0)).unwrap().into(),
                ),
            ),
        ]))
        .build()
        .unwrap()
}

// Split a complete assignment s into disjoint restrictions u and v. For each
// objective or constraint polynomial f, substituting u gives f_u(v) = f(s)
// because each monomial factors into products over the two sets of variables.
// Equal row values give equal feasibility decisions at the same tolerance.
// Substitution can reorder floating-point operations, so we use small multiples
// of 1/4 to keep all products and sums in this quadratic model exact.
fn exact_state_split() -> impl Strategy<Value = (State, (State, State))> {
    prop::array::uniform3(-16_i32..=16).prop_flat_map(|values| {
        let state = State::from_iter((0..).zip(values.map(|x| f64::from(x) / 4.0)));
        let split = arbitrary_split_state(&state);
        (Just(state), split)
    })
}

proptest! {
    #[test]
    fn partial_evaluation_preserves_exact_polynomial_values(
        (state, (u, v)) in exact_state_split(),
    ) {
        let instance = polynomial_instance();
        let atol = ATol::new(1e-6).unwrap();
        let direct = instance.evaluate(&state, atol).unwrap();
        let result = instance.clone().into_partial_evaluated(&u, atol);

        // x0 + x2 and x0 + x1*x2 become constants precisely when each
        // summand is fixed. A single zero factor also fixes the product.
        let fixed = |i| u.entries.contains_key(&i);
        let product_fixed = (fixed(1) && fixed(2))
            || u.entries.get(&1) == Some(&0.0) || u.entries.get(&2) == Some(&0.0);
        let contradiction = fixed(0) && (
            (fixed(2) && direct.get_constraint_value(0.into()).unwrap().abs() > *atol)
            || (product_fixed && direct.get_constraint_value(1.into()).unwrap() > *atol)
        );
        if contradiction {
            let error = result.unwrap_err();
            prop_assert!(error.is::<InfeasibleDetected>());
            prop_assert!(!direct.feasible_relaxed());
            return Ok(());
        }
        let split = result.unwrap().evaluate(&v, atol).unwrap();

        prop_assert_eq!(split.state(), direct.state());
        prop_assert_eq!(split.objective(), direct.objective());
        for &id in instance.active_constraints().keys() {
            prop_assert_eq!(
                split.get_constraint_value(id).unwrap(),
                direct.get_constraint_value(id).unwrap(),
            );
        }
        prop_assert_eq!(split.feasible(), direct.feasible());
        prop_assert_eq!(split.feasible_relaxed(), direct.feasible_relaxed());
    }
}

#[derive(Debug)]
struct Sos1Case {
    instance: Instance,
    atol: ATol,
    state: State,
    split: (State, State),
    expected_fixed: State,
    expected_feasible: bool,
}

// Derive both inputs from the same complete assignment, including propagated
// coordinates in v so an inconsistent fixing cannot go unnoticed.
fn split_at(state: &State, first_remaining_id: u64) -> (State, State) {
    let mut v = state.clone();
    let u =
        State::from_iter((0..first_remaining_id).map(|id| (id, v.entries.remove(&id).unwrap())));
    (u, v)
}

// Removing members with |u_i| <= atol preserves the count of members above
// this threshold. The SOS1 violation is the second-largest magnitude, which
// can decrease. For example, (atol, 1) and (1) are both feasible here, with
// violations atol and 0. A tighter tolerance would distinguish them.
fn sos1_without_additional_fixings() -> impl Strategy<Value = Sos1Case> {
    (1e-12_f64..1.0).prop_flat_map(|tol| {
        let small = prop_oneof![
            Just(0.0),
            Just(tol),
            Just(-tol),
            Just(tol.next_down()),
            Just(-tol.next_down()),
            -tol..tol,
        ];
        let candidate = prop_oneof![
            3 => small.clone(),
            1 => Just(tol.next_up()),
            1 => Just(-tol.next_up()),
            1 => -10.0..10.0,
        ];
        (
            prop::collection::vec(small, 1..=6),
            prop::collection::vec(candidate, 0..=8),
        )
            .prop_map(move |(fixed, remaining)| {
                let split = fixed.len() as u64;
                let state = State::from_iter((0..).zip(fixed.into_iter().chain(remaining)));
                let size = state.entries.len() as u64;
                let instance = Instance::builder()
                    .sense(Sense::Minimize)
                    .objective(crate::Function::Zero)
                    .decision_variables(
                        (0..size)
                            .map(|i| (i.into(), DecisionVariable::continuous()))
                            .collect(),
                    )
                    .active_constraints(BTreeMap::new())
                    .active_sos1_constraints(BTreeMap::from([(
                        0.into(),
                        Sos1Constraint::new((0..size).map(Into::into).collect()).unwrap(),
                    )]))
                    .build()
                    .unwrap();
                let split = split_at(&state, split);
                let expected_feasible =
                    state.entries.values().filter(|x| x.abs() > tol).count() <= 1;
                Sos1Case {
                    instance,
                    atol: ATol::new(tol).unwrap(),
                    state,
                    expected_fixed: split.0.clone(),
                    split,
                    expected_feasible,
                }
            })
    })
}

fn sos1_with_additional_fixings() -> impl Strategy<Value = Sos1Case> {
    // SOS1(x0, x1) forces x1 = 0. In the cascade, OneHot(x1, x2)
    // then forces x2 = 1 and SOS1(x2, x3) forces x3 = 0.
    // The independent x4 controls whether the regular inequality holds.
    (1e-12_f64..0.5, any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
        |(tol, negative, cascade, feasible)| {
            let trigger = if negative {
                -tol.next_up()
            } else {
                tol.next_up()
            };
            let mut state = State::from_iter([
                (0, trigger),
                (1, 0.0),
                (4, if feasible { -1.0 } else { 1.0 }),
            ]);
            let mut variables = BTreeMap::from([
                (0.into(), DecisionVariable::continuous()),
                (1.into(), DecisionVariable::binary()),
                (4.into(), DecisionVariable::continuous()),
            ]);
            let mut sos1 = BTreeMap::from([(
                0.into(),
                Sos1Constraint::new([0.into(), 1.into()].into()).unwrap(),
            )]);
            let mut one_hot = BTreeMap::new();
            let last = if cascade {
                variables.insert(2.into(), DecisionVariable::binary());
                variables.insert(3.into(), DecisionVariable::continuous());
                one_hot.insert(
                    1.into(),
                    OneHotConstraint::new([1.into(), 2.into()].into()).unwrap(),
                );
                sos1.insert(
                    2.into(),
                    Sos1Constraint::new([2.into(), 3.into()].into()).unwrap(),
                );
                state.entries.extend([(2, 1.0), (3, 0.0)]);
                3
            } else {
                1
            };
            let instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(linear!(0).into())
                .decision_variables(variables)
                .active_constraints(BTreeMap::from([(
                    3.into(),
                    Constraint::less_than_or_equal_to_zero(
                        (linear!(last) + linear!(4)).unwrap().into(),
                    ),
                )]))
                .active_sos1_constraints(sos1)
                .active_one_hot_constraints(one_hot)
                .build()
                .unwrap();
            let split = split_at(&state, 1);
            let mut expected_fixed = state.clone();
            expected_fixed.entries.remove(&4);
            Sos1Case {
                instance,
                atol: ATol::new(tol).unwrap(),
                state,
                split,
                expected_fixed,
                expected_feasible: feasible,
            }
        },
    )
}

// Let p be the additional fixings implied by propagation from u. We generate
// v with v_i = p_i for every propagated coordinate, including each step of
// a cascade. Substitution of u and p then reconstructs the same assignment
// as direct evaluation of u ∪ v. The remaining rows may still be infeasible.
//
// Agreement within atol alone is insufficient, as the next property shows.
proptest! {
    #[test]
    fn partial_evaluation_preserves_feasibility_for_sos1_consistent_splits(
        case in prop_oneof![sos1_without_additional_fixings(), sos1_with_additional_fixings()],
    ) {
        let Sos1Case { instance, atol, state, split: (u, v), expected_fixed, expected_feasible } = case;
        let direct = instance.evaluate(&state, atol).unwrap();
        let partial = instance.clone().into_partial_evaluated(&u, atol).unwrap();
        let split = partial.evaluate(&v, atol).unwrap();

        prop_assert_eq!(split.state(), direct.state());
        prop_assert_eq!(split.objective(), direct.objective());
        prop_assert_eq!(split.feasible(), direct.feasible());
        prop_assert_eq!(split.feasible_relaxed(), direct.feasible_relaxed());

        // Guard against both paths agreeing on an incorrect result, or a
        // missing propagation being masked by the values supplied in v.
        prop_assert_eq!(direct.state(), state);
        prop_assert_eq!(direct.feasible(), expected_feasible);
        prop_assert_eq!(direct.feasible_relaxed(), expected_feasible);
        prop_assert_eq!(partial.fixed_decision_variable_values().len(), expected_fixed.entries.len());
        for (id, value) in expected_fixed.entries {
            prop_assert_eq!(partial.fixed_decision_variable_value(id.into()), Some(value));
        }
        let mut borrowed = instance;
        borrowed.partial_evaluate(&u, atol).unwrap();
        prop_assert_eq!(borrowed, partial);
    }
}

// For SOS1(z, w) and 4w = b, direct evaluation accepts (1, b/4) whenever
// |b| <= 4*atol. Fixing only z = 1 propagates w = 0 exactly. This leaves
// the constant residual -b, so the operation must report a contradiction
// precisely when |b| > atol, just as if the caller had supplied w = 0.
// Scaling by powers of two keeps the comparison exact across the boundary.
proptest! {
    #[test]
    fn propagated_continuous_zero_matches_explicit_zero(
        tol in 1e-12_f64..0.5,
        negative in any::<bool>(),
        offset in 0..4,
    ) {
        let atol = ATol::new(tol).unwrap();
        let magnitude = match offset {
            0 => tol.next_down(),
            1 => tol,
            2 => tol.next_up(),
            _ => 2.0 * tol,
        };
        let b = if negative { -magnitude } else { magnitude };
        let residual = ((coeff!(4.0) * linear!(1)).unwrap() - coeff!(b)).unwrap();
        let source = Instance::builder()
            .sense(Sense::Minimize)
            .objective(crate::Function::Zero)
            .decision_variables(BTreeMap::from([
                (0.into(), DecisionVariable::binary()),
                (1.into(), DecisionVariable::continuous()),
            ]))
            .active_constraints(BTreeMap::from([(
                3.into(), Constraint::equal_to_zero(residual.into()),
            )]))
            .active_sos1_constraints(BTreeMap::from([(
                7.into(), Sos1Constraint::new([0.into(), 1.into()].into()).unwrap(),
            )]))
            .build().unwrap();

        let candidate = State::from_iter([(0, 1.0), (1, b / 4.0)]);
        prop_assert!(source.evaluate(&candidate, atol).unwrap().feasible());
        for fixed in [State::from_iter([(0, 1.0)]), State::from_iter([(0, 1.0), (1, 0.0)])] {
            let mut borrowed = source.clone();
            let result = borrowed.partial_evaluate(&fixed, atol);
            let consumed = source.clone().into_partial_evaluated(&fixed, atol);
            if b.abs() > tol {
                prop_assert_eq!(&borrowed, &source);
                for error in [result.unwrap_err(), consumed.unwrap_err()] {
                    let reason = error.downcast_ref::<InfeasibleDetected>();
                    let Some(InfeasibleDetected::ConstantConstraint { value, .. }) = reason else {
                        return Err(TestCaseError::fail(format!("unexpected error: {error:#}")));
                    };
                    prop_assert_eq!(*value, -b);
                    prop_assert!(error.to_string().contains("ConstraintID(3)"));
                    let derivation = error.downcast_ref::<InfeasibilityDerivation>();
                    if fixed.entries.contains_key(&1) {
                        prop_assert!(derivation.is_none());
                    } else {
                        let Some(InfeasibilityDerivation::Propagation { trace }) = derivation else {
                            return Err(TestCaseError::fail("missing SOS1 propagation"));
                        };
                        prop_assert_eq!(trace.history(), &[PropagationDiagnostic::Sos1 {
                            id: 7.into(),
                            premises: Box::new([(0.into(), 1.0)]),
                            fixed_to_zero: Box::new([1.into()]),
                        }]);
                    }
                }
            } else {
                result.unwrap();
                prop_assert_eq!(borrowed.fixed_decision_variable_value(1.into()), Some(0.0));
                prop_assert!(borrowed.evaluate(&State::default(), atol).unwrap().feasible());
                prop_assert_eq!(borrowed, consumed.unwrap());
            }
        }
    }
}

#[test]
fn abbreviated_trace_preserves_the_full_conflict_on_both_paths() {
    let source = Instance::builder()
        .sense(Sense::Minimize)
        .objective(crate::Function::Zero)
        .decision_variables(
            (0..=11)
                .map(|i| (i.into(), DecisionVariable::binary()))
                .collect(),
        )
        .active_constraints(BTreeMap::from([(
            77.into(),
            Constraint::equal_to_zero(linear!(0).into()),
        )]))
        .active_one_hot_constraints(
            (0..11)
                .map(|i| {
                    (
                        i.into(),
                        OneHotConstraint::new([i.into(), (i + 1).into()].into()).unwrap(),
                    )
                })
                .collect(),
        )
        .build()
        .unwrap();
    // Propagate backwards from x11 = 0 to x0 = 1 so the omitted steps
    // cannot be reconstructed by simply sorting the history by variable ID.
    let fixed = State::from_iter([(11, 0.0)]);
    let mut borrowed = source.clone();
    let atol = ATol::default();
    for error in [
        borrowed.partial_evaluate(&fixed, atol).unwrap_err(),
        source
            .clone()
            .into_partial_evaluated(&fixed, atol)
            .unwrap_err(),
    ] {
        let InfeasibilityDerivation::Propagation { trace } =
            error.downcast_ref::<InfeasibilityDerivation>().unwrap();
        assert!(error.is::<InfeasibleDetected>());
        let summary = format!("{error:#}");
        assert!(trace.is_abbreviated());
        let history = trace.history();
        let full = trace.explain();
        assert!(summary.contains("... 3 steps omitted ..."));
        assert!(!full.contains("omitted"));
        assert_eq!(history.len(), 11);
        for (i, fixing) in history.iter().enumerate() {
            let id = 10 - i;
            let variable = (id as u64).into();
            let previous = ((id + 1) as u64).into();
            let row = (id as u64).into();
            let expected = if i % 2 == 0 {
                PropagationDiagnostic::OneHotLastRemaining {
                    id: row,
                    premises: Box::new([(previous, 0.0)]),
                    fixed_to_one: variable,
                }
            } else {
                PropagationDiagnostic::OneHotSelected {
                    id: row,
                    premises: Box::new([(previous, 1.0)]),
                    fixed_to_zero: Box::new([variable]),
                }
            };
            assert_eq!(fixing, &expected);
            let step = format!("  {}. OneHotConstraintID({id})", i + 1);
            assert!(full.contains(&step));
            assert_eq!(summary.contains(&step), !(3..6).contains(&i));
        }
        assert_eq!(summary.lines().last(), full.lines().last());
        assert!(full.contains("Conflict in ConstraintID(77)"));
    }
    assert_eq!(borrowed, source);
}

// Replay only the reported fixings, starting from the caller's state. The
// reason for each new bit must already hold at that point in the derivation.
fn replay_binary_chain(u: &State, error: &crate::Error) -> State {
    let mut state = u.clone();
    let Some(InfeasibilityDerivation::Propagation { trace }) = error.downcast_ref() else {
        return state;
    };
    assert!(!trace.history().is_empty());
    for step in trace.history() {
        let (id, premises, value) = match step {
            PropagationDiagnostic::OneHotPromotionRequest { .. }
            | PropagationDiagnostic::Sos1BigMPromotionRequest { .. } => {
                unreachable!("nothing was promoted")
            }
            PropagationDiagnostic::Sos1 {
                id,
                premises,
                fixed_to_zero,
            } => {
                assert_eq!(*id, 7.into());
                assert_eq!(fixed_to_zero.len(), 1);
                let output = fixed_to_zero[0].into_inner();
                assert!(output <= 1);
                assert_eq!(premises.as_ref(), &[((1 - output).into(), 1.0)]);
                (output, premises, 0.0)
            }
            PropagationDiagnostic::OneHotSelected {
                id,
                premises,
                fixed_to_zero,
            } => {
                assert_eq!(*id, 8.into());
                assert_eq!(fixed_to_zero.len(), 1);
                let output = fixed_to_zero[0].into_inner();
                assert!((1..=2).contains(&output));
                assert_eq!(premises.as_ref(), &[((3 - output).into(), 1.0)]);
                (output, premises, 0.0)
            }
            PropagationDiagnostic::OneHotLastRemaining {
                id,
                premises,
                fixed_to_one,
            } => {
                assert_eq!(*id, 8.into());
                let output = fixed_to_one.into_inner();
                assert!((1..=2).contains(&output));
                assert_eq!(premises.as_ref(), &[((3 - output).into(), 0.0)]);
                (output, premises, 1.0)
            }
        };
        for &(input, expected) in premises.iter() {
            assert_eq!(state.entries[&input.into_inner()], expected);
        }
        assert!(state.entries.insert(id, value).is_none());
    }
    state
}

#[test]
fn contradictions_have_no_binary_completion() {
    let atol = ATol::new(0.125).unwrap();
    for equality in [false, true] {
        let source = binary_chain(equality);
        // Each coordinate of u is absent, 0 or 1. Independently enumerate
        // every complete binary s extending u and evaluate the original rows.
        for code in 0..27 {
            let u = State::from_iter((0..3).filter_map(|i| match (code / 3_i32.pow(i)) % 3 {
                0 => None,
                d => Some((u64::from(i), f64::from(d - 1))),
            }));
            let has_completion = (0..8).any(|bits| {
                let s = State::from_iter((0..3).map(|i| (i, f64::from((bits >> i) & 1))));
                u.entries.iter().all(|(i, v)| s.entries[i] == *v)
                    && source.evaluate(&s, atol).unwrap().feasible_relaxed()
            });
            let mut borrowed = source.clone();
            let result = borrowed.partial_evaluate(&u, atol);
            let consumed = source.clone().into_partial_evaluated(&u, atol);
            // In this particular chain, propagation detects all conflicts.
            // Only (0, 1, 0) is feasible and any other fixed bit rules it out.
            if has_completion {
                result.unwrap();
                assert_eq!(borrowed, consumed.unwrap());
                continue;
            }
            assert_eq!(borrowed, source);
            for error in [result.unwrap_err(), consumed.unwrap_err()] {
                let signal = error.downcast_ref::<InfeasibleDetected>().unwrap();
                let replay = replay_binary_chain(&u, &error);
                let x = &replay.entries;
                let id = match signal {
                    InfeasibleDetected::Sos1MultipleNonzero { .. } => {
                        assert_eq!((x[&0], x[&1]), (1.0, 1.0));
                        "Sos1ConstraintID(7)"
                    }
                    InfeasibleDetected::OneHotAllZero { .. } => {
                        assert_eq!((x[&1], x[&2]), (0.0, 0.0));
                        "OneHotConstraintID(8)"
                    }
                    InfeasibleDetected::OneHotMultipleOnes { .. } => {
                        assert_eq!((x[&1], x[&2]), (1.0, 1.0));
                        "OneHotConstraintID(8)"
                    }
                    InfeasibleDetected::ConstantConstraint { value, .. } => {
                        assert_eq!(x[&2], *value);
                        assert_eq!(*value, 1.0);
                        "ConstraintID(9)"
                    }
                    reason => panic!("unexpected reason: {reason:?}"),
                };
                assert!(error.to_string().contains(id));
            }
        }
    }
}

#[test]
fn closed_expressions_use_atol_without_changing_the_stored_function() {
    let atol = ATol::new(0.125).unwrap();
    let x = crate::Function::from(linear!(0));
    let source = Instance::new(
        Sense::Minimize,
        crate::Function::Zero,
        BTreeMap::from([(0.into(), DecisionVariable::continuous())]),
        BTreeMap::from([(9.into(), Constraint::equal_to_zero(x.signum()))]),
    )
    .unwrap();
    let mut instance = source.clone();
    // An unassigned variable must not be evaluated as zero.
    instance.partial_evaluate(&State::default(), atol).unwrap();
    let outside = State::from_iter([(0, (*atol).next_up())]);
    for error in [
        instance.partial_evaluate(&outside, atol).unwrap_err(),
        source
            .clone()
            .into_partial_evaluated(&outside, atol)
            .unwrap_err(),
    ] {
        assert!(matches!(
            error.downcast_ref::<InfeasibleDetected>(),
            Some(InfeasibleDetected::ConstantConstraint { value: 1.0, .. })
        ));
        assert!(error.to_string().contains("ConstraintID(9)"));
    }
    assert_eq!(instance, source);
    let boundary = State::from_iter([(0, *atol)]);
    instance.partial_evaluate(&boundary, atol).unwrap();
    assert_eq!(
        instance,
        source.into_partial_evaluated(&boundary, atol).unwrap()
    );
    assert!(matches!(
        instance.active_constraints()[&9.into()].function(),
        crate::Function::Expression(_)
    ));
    assert!(instance
        .evaluate(&State::default(), atol)
        .unwrap()
        .feasible());
}

#[test]
fn constant_conflicts_take_precedence_over_undefined_residuals_in_either_order() {
    let atol = ATol::new(0.125).unwrap();
    let x = crate::Function::from(linear!(0));
    let x_minus_one = (x.clone() - coeff!(1.0)).unwrap();
    for inverse_id in [0, 2] {
        // x = 1 conflicts at zero, where x^-1 is undefined. With x = 0
        // as the equality instead, the undefined residual is the only error.
        for (value, equality, conflict_id) in [
            (0.0, x_minus_one.clone(), Some(1)),
            (0.0, x.clone(), None),
            (1.0, x_minus_one.clone(), Some(inverse_id)),
            // Both rows conflict. Keep the first in constraint ID order.
            (1.0, x.clone(), Some(inverse_id.min(1))),
        ] {
            let source = Instance::new(
                Sense::Minimize,
                crate::Function::Zero,
                BTreeMap::from([(0.into(), DecisionVariable::continuous())]),
                BTreeMap::from([
                    (1.into(), Constraint::equal_to_zero(equality)),
                    (
                        inverse_id.into(),
                        Constraint::less_than_or_equal_to_zero(x.clone().powi(-1)),
                    ),
                ]),
            )
            .unwrap();
            let mut instance = source.clone();
            let state = State::from_iter([(0, value)]);
            for error in [
                instance.partial_evaluate(&state, atol).unwrap_err(),
                source
                    .clone()
                    .into_partial_evaluated(&state, atol)
                    .unwrap_err(),
            ] {
                if let Some(id) = conflict_id {
                    assert!(matches!(
                        error.downcast_ref::<InfeasibleDetected>(),
                        Some(InfeasibleDetected::ConstantConstraint { .. })
                    ));
                    assert!(error.to_string().contains(&format!("ConstraintID({id})")));
                    assert!(!error.is::<crate::FunctionEvaluationError>());
                } else {
                    assert!(error.is::<crate::FunctionEvaluationError>());
                    assert!(!error.is::<InfeasibleDetected>());
                }
            }
            assert_eq!(instance, source);
        }
    }
}

#[test]
fn first_undefined_residual_wins_when_no_constant_conflicts() {
    let x = crate::Function::from(linear!(0));
    let mut instance = Instance::new(
        Sense::Minimize,
        crate::Function::Zero,
        BTreeMap::from([(0.into(), DecisionVariable::continuous())]),
        BTreeMap::from([
            (0.into(), Constraint::equal_to_zero(x.clone().powi(-2))),
            (1.into(), Constraint::equal_to_zero(x.powi(-1))),
        ]),
    )
    .unwrap();
    let state = State::from_iter([(0, 0.0)]);
    let atol = ATol::new(0.125).unwrap();
    for error in [
        instance.partial_evaluate(&state, atol).unwrap_err(),
        instance.into_partial_evaluated(&state, atol).unwrap_err(),
    ] {
        assert!(matches!(
            error.downcast_ref::<crate::FunctionEvaluationError>(),
            Some(crate::FunctionEvaluationError::ZeroToNegativeIntegerPower { exponent: -2 })
        ));
    }
}

#[test]
fn constant_residuals_use_the_inclusive_boundary_on_both_paths() {
    let atol = ATol::new(0.125).unwrap();
    for equality in [false, true] {
        let x = linear!(0).into();
        let row = if equality {
            Constraint::equal_to_zero(x)
        } else {
            Constraint::less_than_or_equal_to_zero(x)
        };
        let mut instance = Instance::new(
            Sense::Minimize,
            crate::Function::Zero,
            BTreeMap::from([(0.into(), DecisionVariable::continuous())]),
            BTreeMap::from([(6.into(), row)]),
        )
        .unwrap();
        let before = instance.clone();
        let sign = if equality { -1.0 } else { 1.0 };
        let outside = sign * atol.next_up();
        let state = State::from_iter([(0, outside)]);
        for error in [
            instance.partial_evaluate(&state, atol).unwrap_err(),
            instance
                .clone()
                .into_partial_evaluated(&state, atol)
                .unwrap_err(),
        ] {
            assert!(matches!(error.downcast_ref::<InfeasibleDetected>(),
                Some(InfeasibleDetected::ConstantConstraint { value, .. }) if *value == outside));
            assert!(error.to_string().contains("ConstraintID(6)"));
        }
        assert_eq!(instance, before);
        let boundary = State::from_iter([(0, sign * *atol)]);
        let consumed = before.into_partial_evaluated(&boundary, atol).unwrap();
        instance.partial_evaluate(&boundary, atol).unwrap();
        assert_eq!(instance, consumed);
        assert!(instance
            .evaluate(&State::default(), atol)
            .unwrap()
            .feasible_relaxed());
    }
}
