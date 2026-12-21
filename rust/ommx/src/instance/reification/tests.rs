use super::*;
use crate::{
    Bound, Coefficient, Constraint, DecisionVariable as Dv, Evaluate, Function, Kind, Linear,
    LinearMonomial, Sense, Sos1BigMSelectorClaim as Claim, VariableID,
};
use std::collections::BTreeSet;
use ReifiedPromotion::*;

fn promoted<Id: Copy>(outcome: &ReifiedPromotion<Id>) -> Id {
    let Promoted(id) = outcome else {
        panic!("expected a promotion")
    };
    *id
}

fn linear(terms: &[(u64, f64)], constant: f64) -> Function {
    let mut row = Linear::default();
    for &(id, a) in terms {
        row.add_term(
            LinearMonomial::Variable(id.into()),
            Coefficient::try_from(a).unwrap(),
        )
        .unwrap();
    }
    if constant != 0.0 {
        row.add_term(
            LinearMonomial::Constant,
            Coefficient::try_from(constant).unwrap(),
        )
        .unwrap();
    }
    row.into()
}

fn sum(ids: &[u64], c: f64) -> Function {
    linear(&ids.iter().map(|&v| (v, 1.0)).collect::<Vec<_>>(), c)
}

fn variables(ids: &[u64]) -> VariableIDSet {
    ids.iter().copied().map(Into::into).collect()
}

fn binary(rows: &[(u64, &[u64], f64)]) -> Instance {
    let vars = (1..=4).map(|id| (id.into(), Dv::binary())).collect();
    let rows = rows
        .iter()
        .map(|&(id, ids, c)| (id.into(), Constraint::equal_to_zero(sum(ids, c))))
        .collect();
    Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap()
}

fn fix(instance: Instance, entries: &[(u64, f64)], atol: ATol) -> Instance {
    instance
        .into_partial_evaluated(&State::from_iter(entries.iter().copied()), atol)
        .unwrap()
}

fn member(kind: Kind) -> Dv {
    Dv::new(kind, Bound::new(0., 10.).unwrap(), ATol::default()).unwrap()
}

fn adaptive(selector: u64, row: u64) -> Claim {
    Claim::FreshIfIsolated {
        selector: selector.into(),
        upper_link: Some(row.into()),
        lower_link: None,
    }
}

fn link(x: u64, y: u64, scale: f64) -> Constraint {
    Constraint::less_than_or_equal_to_zero(linear(&[(x, scale), (y, -10. * scale)], 0.))
}

fn big_m(kind: Kind, scale: f64) -> (Instance, Sos1BigMPromotionRequest) {
    let vars = BTreeMap::from([
        (1.into(), member(kind)),
        (2.into(), member(kind)),
        (11.into(), Dv::binary()),
        (12.into(), Dv::binary()),
    ]);
    let rows = BTreeMap::from([
        (
            100.into(),
            Constraint::less_than_or_equal_to_zero(sum(&[11, 12], -1.)),
        ),
        (101.into(), link(1, 11, scale)),
        (102.into(), link(2, 12, 1.)),
    ]);
    let claims = BTreeMap::from([(1.into(), adaptive(11, 101)), (2.into(), adaptive(12, 102))]);
    (
        Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap(),
        BTreeMap::from([(100.into(), claims)]),
    )
}

#[test]
fn untouched_requests_match_ordinary_promotion() {
    let atol = ATol::default();
    let mut original = fix(
        binary(&[(10, &[1, 2], -1.), (11, &[2, 3], 0.)]),
        &[(4, 1.)],
        atol,
    );
    let request = BTreeMap::from([
        (10.into(), variables(&[1, 2])),
        (11.into(), variables(&[2, 3])),
    ]);
    let (actual, result) = original
        .clone()
        .reify_and_promote_one_hot(&request, atol)
        .unwrap();
    let expected = original.promote_one_hot(&request.keys().copied().collect());
    assert_eq!(actual, original);
    assert_eq!(
        promoted(&result[&10.into()]),
        *expected[&10.into()].as_ref().unwrap()
    );
    assert!(matches!(result[&11.into()], Rejected(_)) && expected[&11.into()].is_err());

    let (mut original, request) = big_m(Kind::Integer, 1.);
    let (actual, result) = original
        .clone()
        .reify_and_promote_sos1_big_m(&request, atol)
        .unwrap();
    let expected = original.promote_sos1_big_m(&request);
    assert_eq!(actual, original);
    assert_eq!(
        promoted(&result[&100.into()]),
        *expected[&100.into()].as_ref().unwrap()
    );
}

#[test]
fn one_hot_shrinks_or_propagates() {
    let atol = ATol::default();
    let instance = binary(&[(10, &[1, 2, 3], -1.)]);
    let request = BTreeMap::from([(10.into(), variables(&[1, 2, 3]))]);
    let run = |entries: &[(u64, f64)]| {
        fix(instance.clone(), entries, atol).reify_and_promote_one_hot(&request, atol)
    };
    let (out, report) = run(&[(1, 0.)]).unwrap();
    let target = promoted(&report[&10.into()]);
    assert_eq!(
        out.active_one_hot_constraints()[&target].variables,
        variables(&[2, 3])
    );
    for (entries, expected) in [(vec![(1, 1.)], 0.), (vec![(1, 0.), (2, 0.)], 1.)] {
        let (out, report) = run(&entries).unwrap();
        assert!(matches!(report[&10.into()], Determined));
        assert_eq!(out.fixed_decision_variable_value(3.into()), Some(expected));
        assert!(out.active_constraints().contains_key(&10.into()));
    }
    for entries in [vec![(1, 1.), (2, 1.)], vec![(1, 0.), (2, 0.), (3, 0.)]] {
        let (_, report) = run(&entries).unwrap();
        assert!(matches!(
            report[&10.into()],
            Infeasible(InfeasibleDetected::FixedValues { .. })
        ));
    }
}

#[test]
fn impossible_counts_are_local_contradictions() {
    let atol = ATol::default();
    let model = binary(&[
        (10, &[1, 2, 3], -3.),
        (11, &[1, 2, 3], -1.5),
        (12, &[1, 2, 3], -2.),
    ]);
    let request = (10..=12)
        .map(|id| (id.into(), variables(&[1, 2, 3])))
        .collect();
    let model = fix(model, &[(1, 0.)], atol);
    let (out, report) = model
        .clone()
        .reify_and_promote_one_hot(&request, atol)
        .unwrap();
    assert!(matches!(report[&10.into()], Infeasible(_)));
    assert!(matches!(report[&11.into()], Infeasible(_)));
    assert!(matches!(report[&12.into()], Rejected(_)));
    assert_eq!(model, out);
}

#[test]
fn rounded_product_can_miss_a_feasible_count() {
    let atol = ATol::new(1e-6).unwrap();
    let a = 1_000_000_000.7;
    let c = -9_000_000_006.3;
    assert!(!atol.approx_is_zero(9. * a + c));
    let terms: Vec<_> = (1..=10).map(|id| (id, a)).collect();
    let vars = (1..=10).map(|id| (id.into(), Dv::binary())).collect();
    let rows = BTreeMap::from([(10.into(), Constraint::equal_to_zero(linear(&terms, c)))]);
    let model = Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap();
    let model = fix(model, &[(10, 0.)], atol);
    let state = State::from_iter((1..=9).map(|v| (v, 1.)));
    assert!(model.evaluate(&state, atol).unwrap().feasible());
    let request = BTreeMap::from([(10.into(), (1..=10).map(VariableID::from).collect())]);
    let (_, report) = model.reify_and_promote_one_hot(&request, atol).unwrap();
    assert!(matches!(report[&10.into()], Rejected(_)));
}

#[test]
fn claims_alone_cannot_imply_a_fix_or_contradiction() {
    let atol = ATol::default();
    let original = fix(binary(&[(10, &[1, 2, 3], -2.)]), &[(1, 1.), (2, 1.)], atol);
    let (out, report) = original
        .clone()
        .reify_and_promote_one_hot(&BTreeMap::from([(10.into(), variables(&[1, 2, 3]))]), atol)
        .unwrap();
    assert!(matches!(report[&10.into()], Rejected(_)));
    assert_eq!(out, original);
    let (instance, mut request) = big_m(Kind::Integer, 1.);
    request
        .get_mut(&100.into())
        .unwrap()
        .insert(2.into(), adaptive(12, 101));
    let (out, _) = fix(instance, &[(11, 1.)], atol)
        .reify_and_promote_sos1_big_m(&request, atol)
        .unwrap();
    assert_eq!(out.fixed_decision_variable_value(2.into()), None);
    assert_eq!(out.fixed_decision_variable_value(12.into()), Some(0.));
}

#[test]
fn propagation_through_promoted_rows_reports_a_conflict() {
    let atol = ATol::default();
    let instance = fix(
        binary(&[(10, &[1, 2, 3], -1.), (11, &[2, 3], -1.)]),
        &[(1, 1.)],
        atol,
    );
    let request = BTreeMap::from([
        (10.into(), variables(&[1, 2, 3])),
        (11.into(), variables(&[2, 3])),
    ]);
    assert!(instance
        .reify_and_promote_one_hot(&request, atol)
        .unwrap_err()
        .is::<InfeasibleDetected>());
}

#[test]
fn an_objective_use_keeps_just_that_selector_and_link() {
    let (mut instance, request) = big_m(Kind::Integer, 1.);
    instance.set_objective(sum(&[11], 0.)).unwrap();
    let id = instance.promote_sos1_big_m(&request)[&100.into()]
        .as_ref()
        .copied()
        .unwrap();
    assert_eq!(
        instance.active_sos1_constraints()[&id].variables,
        variables(&[11, 2])
    );
    assert_eq!(
        instance
            .active_constraints()
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![101.into()]
    );
    assert!(instance
        .decision_variable_dependency()
        .get(&12.into())
        .is_some());
}

#[test]
fn fixed_selector_spends_the_budget_without_fixing_its_own_member() {
    let (instance, request) = big_m(Kind::Integer, 1.);
    let atol = ATol::default();
    let (out, report) = fix(instance, &[(11, 1.)], atol)
        .reify_and_promote_sos1_big_m(&request, atol)
        .unwrap();
    assert!(matches!(report[&100.into()], LeftRegular));
    assert_eq!(out.fixed_decision_variable_value(1.into()), None);
    assert_eq!(out.fixed_decision_variable_value(2.into()), Some(0.));
    assert_eq!(out.fixed_decision_variable_value(12.into()), Some(0.));
    assert!(out
        .evaluate(&State::from_iter([(1, 7.)]), atol)
        .unwrap()
        .feasible());
}

#[test]
fn off_continuous_member_can_be_nonzero_within_tolerance() {
    for atol in [ATol::default(), ATol::new(f64::from_bits(1)).unwrap()] {
        let (instance, request) = big_m(Kind::Continuous, 1.);
        let (out, _) = fix(instance, &[(11, 1.)], atol)
            .reify_and_promote_sos1_big_m(&request, atol)
            .unwrap();
        assert_eq!(out.fixed_decision_variable_value(12.into()), Some(0.));
        assert_eq!(out.fixed_decision_variable_value(2.into()), None);
        assert!(out.active_constraints().contains_key(&102.into()));
        assert!(out
            .evaluate(&State::from_iter([(1, 7.), (2, *atol)]), atol)
            .unwrap()
            .feasible());
    }
}

#[test]
fn fixed_member_is_judged_by_the_substituted_link() {
    let atol = ATol::default();
    for scale in [1., 1000.] {
        let (instance, request) = big_m(Kind::Continuous, scale);
        let instance = fix(instance, &[(1, 5e-7)], atol);
        let (out, report) = instance
            .reify_and_promote_sos1_big_m(&request, atol)
            .unwrap();
        if scale == 1. {
            let id = promoted(&report[&100.into()]);
            assert_eq!(
                out.active_sos1_constraints()[&id].variables,
                variables(&[11, 2])
            );
            assert!(out
                .evaluate(&State::from_iter([(11, 0.), (2, 3.)]), atol)
                .unwrap()
                .feasible());
        } else {
            assert_eq!(out.fixed_decision_variable_value(11.into()), Some(1.));
            assert_eq!(out.fixed_decision_variable_value(12.into()), Some(0.));
        }
        assert!(out.active_constraints().contains_key(&101.into()));
    }
}

#[test]
fn two_required_selectors_or_an_impossible_link_are_infeasible() {
    let atol = ATol::default();
    for entries in [
        [(1, 5e-7), (2, 1.)],
        [(1, 5e-7), (11, 0.)],
        [(11, 1.), (12, 1.)],
    ] {
        let (instance, request) = big_m(Kind::Continuous, 1000.);
        let (_, report) = fix(instance, &entries, atol)
            .reify_and_promote_sos1_big_m(&request, atol)
            .unwrap();
        assert!(matches!(report[&100.into()], Infeasible(_)));
    }
}

#[test]
fn shared_member_keeps_both_dependencies_after_shrinking() {
    let mut vars = BTreeMap::from([(1.into(), member(Kind::Integer))]);
    let mut rows = BTreeMap::new();
    let mut request = BTreeMap::new();
    for i in [11, 12] {
        vars.insert(i.into(), Dv::binary());
        vars.insert((i + 10).into(), Dv::binary());
        rows.insert(
            i.into(),
            Constraint::less_than_or_equal_to_zero(sum(&[i, i + 10], -1.)),
        );
        rows.insert((i + 20).into(), link(1, i, 1.));
        request.insert(
            i.into(),
            BTreeMap::from([
                (1.into(), adaptive(i, i + 20)),
                ((i + 10).into(), Claim::Reused),
            ]),
        );
    }
    let atol = ATol::default();
    let instance = Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap();
    let instance = fix(instance, &[(21, 0.), (22, 0.)], atol);
    let (out, report) = instance
        .reify_and_promote_sos1_big_m(&request, atol)
        .unwrap();
    assert!(report.values().all(|entry| matches!(entry, Promoted(_))));
    for i in [11, 12] {
        assert!(out.decision_variable_dependency().get(&i.into()).is_some());
    }
    assert!(out
        .evaluate(&State::from_iter([(1, 3.)]), atol)
        .unwrap()
        .feasible());
}

#[test]
fn one_hot_coefficient_no_larger_than_tolerance_cannot_force_a_bit() {
    let atol = ATol::default();
    let mut model = binary(&[]);
    let row = Constraint::equal_to_zero(linear(&[(1, *atol), (2, *atol)], -*atol));
    let id = model.add_constraint(row, Default::default()).unwrap();
    let model = fix(model, &[(1, 1.)], atol);
    let (out, report) = model
        .reify_and_promote_one_hot(&BTreeMap::from([(id, variables(&[1, 2]))]), atol)
        .unwrap();
    assert!(matches!(report[&id], Rejected(_)));
    assert!(out
        .evaluate(&State::from_iter([(2, 1.)]), atol)
        .unwrap()
        .feasible());
}

#[test]
fn a_continuous_zero_outside_the_domain_does_not_prove_infeasibility() {
    let atol = ATol::default();
    let mut model = binary(&[(10, &[1, 2], -1.)]);
    let z = Dv::new(Kind::Continuous, Bound::new(1.5 * *atol, 1.).unwrap(), atol).unwrap();
    model
        .add_decision_variable(5.into(), z, Default::default())
        .unwrap();
    model
        .add_sos1_constraint(
            crate::Sos1Constraint::new(variables(&[2, 5])).unwrap(),
            Default::default(),
        )
        .unwrap();
    let model = fix(model, &[(1, 0.)], atol);
    assert!(model
        .evaluate(&State::from_iter([(2, 1.), (5, *atol)]), atol)
        .unwrap()
        .feasible());
    let error = model
        .reify_and_promote_one_hot(&BTreeMap::from([(10.into(), variables(&[1, 2]))]), atol)
        .unwrap_err();
    assert!(!error.is::<InfeasibleDetected>());
}

#[test]
fn a_scaled_reduced_request_does_not_block_unrelated_fixes() {
    let atol = ATol::default();
    let (mut model, mut request) = big_m(Kind::Integer, 2.);
    for v in [20, 21] {
        model
            .add_decision_variable(v.into(), Dv::binary(), Default::default())
            .unwrap();
    }
    let card = model
        .add_constraint(
            Constraint::less_than_or_equal_to_zero(sum(&[20, 21], -1.)),
            Default::default(),
        )
        .unwrap();
    request.insert(
        card,
        BTreeMap::from([(20.into(), Claim::Reused), (21.into(), Claim::Reused)]),
    );
    let model = fix(model, &[(12, 0.), (20, 1.)], atol);
    let (out, report) = model.reify_and_promote_sos1_big_m(&request, atol).unwrap();
    assert!(matches!(report[&100.into()], Promoted(_)));
    assert_eq!(out.fixed_decision_variable_value(2.into()), Some(0.));
    assert_eq!(out.fixed_decision_variable_value(21.into()), Some(0.));
    assert!(matches!(report[&card], Determined));
}

#[test]
fn off_selector_drops_out_but_its_link_stays_active() {
    let atol = ATol::default();
    let (model, request) = big_m(Kind::Integer, 1.);
    let model = fix(model, &[(11, 0.)], atol);
    let (out, report) = model.reify_and_promote_sos1_big_m(&request, atol).unwrap();
    let id = promoted(&report[&100.into()]);
    assert_eq!(
        out.active_sos1_constraints()[&id].variables,
        variables(&[2])
    );
    assert_eq!(out.fixed_decision_variable_value(1.into()), Some(0.));
    assert!(out.active_constraints().contains_key(&101.into()));
    assert!(out
        .evaluate(&State::from_iter([(2, 3.)]), atol)
        .unwrap()
        .feasible());
}

#[test]
fn one_hot_conflict_needs_a_coefficient_above_tolerance() {
    let atol = ATol::new(1e-6).unwrap();
    for a in [1e-7, -*atol, atol.next_up()] {
        for earlier in [false, true] {
            let vars = (1..=2).map(|id| (id.into(), Dv::binary())).collect();
            let rows = BTreeMap::from([
                (10.into(), Constraint::equal_to_zero(linear(&[(1, a)], -a))),
                (11.into(), Constraint::equal_to_zero(sum(&[1, 2], -1.))),
            ]);
            let instance = Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap();
            let mut model = fix(instance, &[(2, 1.)], atol);
            let feasible = model
                .evaluate(&State::from_iter([(1, 0.)]), atol)
                .unwrap()
                .feasible();
            assert_eq!(feasible, a.abs() <= *atol);
            let mut request = BTreeMap::from([(11.into(), variables(&[1, 2]))]);
            if earlier {
                model.promote_one_hot(&BTreeSet::from([10.into()]))[&10.into()]
                    .as_ref()
                    .unwrap();
            } else {
                request.insert(10.into(), variables(&[1]));
            }
            let err = model.reify_and_promote_one_hot(&request, atol).unwrap_err();
            assert_eq!(err.is::<InfeasibleDetected>(), !feasible, "{err}");
        }
    }
}

#[test]
fn a_tiny_sos1_link_can_admit_an_off_integer_above_zero() {
    let atol = ATol::default();
    let on = Dv::new(Kind::Binary, Bound::new(1., 1.).unwrap(), atol).unwrap();
    let positive = Dv::new(Kind::Integer, Bound::new(1., 10.).unwrap(), atol).unwrap();
    let vars = BTreeMap::from([
        (1.into(), Dv::binary()),
        (2.into(), on),
        (3.into(), Dv::binary()),
        (4.into(), positive),
    ]);
    let card = |pair: &[u64]| Constraint::less_than_or_equal_to_zero(sum(pair, -1.));
    let rows = BTreeMap::from([
        (10.into(), card(&[1, 2])),
        (11.into(), card(&[2, 3])),
        (12.into(), link(4, 3, 5e-7)),
    ]);
    let instance = Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap();
    let model = fix(instance, &[(1, 0.)], atol);
    let state = State::from_iter([(2, 1.), (3, 0.), (4, 1.)]);
    assert!(model.evaluate(&state, atol).unwrap().feasible());
    let request = BTreeMap::from([
        (
            10.into(),
            BTreeMap::from([(1.into(), Claim::Reused), (2.into(), Claim::Reused)]),
        ),
        (
            11.into(),
            BTreeMap::from([(2.into(), Claim::Reused), (4.into(), adaptive(3, 12))]),
        ),
    ]);
    let err = model
        .reify_and_promote_sos1_big_m(&request, atol)
        .unwrap_err();
    assert!(!err.is::<InfeasibleDetected>(), "{err}");
}

#[test]
fn tiny_equality_does_not_suppress_an_independent_fix() {
    let atol = ATol::default();
    let mut instance = binary(&[(10, &[1, 2], -1.)]);
    let row = Constraint::equal_to_zero(linear(&[(3, *atol), (4, *atol)], -*atol));
    let id = instance.add_constraint(row, Default::default()).unwrap();
    let model = fix(instance, &[(1, 1.), (3, 0.)], atol);
    let request = BTreeMap::from([(10.into(), variables(&[1, 2])), (id, variables(&[3, 4]))]);
    let (out, report) = model.reify_and_promote_one_hot(&request, atol).unwrap();
    assert!(matches!(report[&id], Promoted(_)));
    assert_eq!(out.fixed_decision_variable_value(2.into()), Some(0.));
}

#[test]
fn rejecting_a_trial_assignment_does_not_certify_model_infeasibility() {
    let mut model = binary(&[(10, &[1, 2], -1.)]);
    model.promote_one_hot(&BTreeSet::from([10.into()]))[&10.into()]
        .as_ref()
        .unwrap();
    let err = model
        .into_partial_evaluated(&State::from_iter([(1, 0.), (2, 0.)]), ATol::default())
        .unwrap_err();
    assert!(!err.is::<InfeasibleDetected>());
}

#[test]
fn local_conflict_discards_only_its_own_tentative_fixes() {
    let atol = ATol::default();
    let mut vars: BTreeMap<VariableID, Dv> = (1..=5).map(|i| (i.into(), Dv::binary())).collect();
    vars.insert(
        3.into(),
        Dv::new(Kind::Binary, Bound::new(1., 1.).unwrap(), atol).unwrap(),
    );
    let rows = BTreeMap::from([
        (10.into(), Constraint::equal_to_zero(sum(&[1, 2, 3], -1.))),
        (11.into(), Constraint::equal_to_zero(sum(&[4, 5], -1.))),
    ]);
    let instance = Instance::new(Sense::Minimize, Function::Zero, vars, rows).unwrap();
    let model = fix(instance, &[(1, 1.)], atol);
    let request = BTreeMap::from([
        (10.into(), variables(&[1, 2, 3])),
        (11.into(), variables(&[4, 5])),
    ]);
    let (out, report) = model.reify_and_promote_one_hot(&request, atol).unwrap();
    assert!(matches!(report[&10.into()], Infeasible(_)));
    assert!(matches!(report[&11.into()], Promoted(_)));
    assert_eq!(out.fixed_decision_variable_value(2.into()), None);
    assert!(out.active_constraints().contains_key(&10.into()));
}

#[test]
fn incompatible_fixes_from_different_requests_are_a_batch_conflict() {
    let atol = ATol::default();
    let mut instance = binary(&[(10, &[1, 2], -1.), (11, &[2, 3], -1.)]);
    let tiny = Constraint::equal_to_zero(linear(&[(4, *atol)], -*atol));
    let id = instance.add_constraint(tiny, Default::default()).unwrap();
    let model = fix(instance, &[(1, 1.), (3, 0.)], atol);
    let request = BTreeMap::from([
        (10.into(), variables(&[1, 2])),
        (11.into(), variables(&[2, 3])),
        (id, variables(&[4])),
    ]);
    let err = model.reify_and_promote_one_hot(&request, atol).unwrap_err();
    assert!(err.is::<InfeasibleDetected>());
}

proptest::proptest! {
    #[test]
    fn differential_one_hot_reification_matches_ommx_core(
        bound_modes in proptest::array::uniform5(0u8..3), // 0:[0,1], 1:[0,0], 2:[1,1]
        fixed_modes in proptest::array::uniform5(0u8..3), // 0:unfixed, 1:0, 2:1
        row1_mask in 1u8..32,
        row1_scale in proptest::sample::select(vec![-2.0_f64, -1.0, 1.0, 2.5]),
        row1_const in -3i64..=2,
        row2_mask in 1u8..32,
        row2_scale in proptest::sample::select(vec![-1.5_f64, 1.0, 2.0]),
        row2_const in -3i64..=2,
        has_existing_oh in proptest::bool::ANY,
        has_indicator in proptest::bool::ANY,
    ) {
        let atol = ATol::default();
        let core_tol = ommx_core::Tolerance::new_positive(*atol).unwrap();

        let mut ommx_dvs = BTreeMap::new();
        let mut core_dvs = ommx_core::OrderedMap::new();
        let mut user_fix_entries = Vec::new();
        let mut core_fixed = ommx_core::OrderedMap::new();
        for i in 0..5usize {
            let vid = (i + 1) as u64;
            let (lo, hi) = match bound_modes[i] {
                0 => (0.0, 1.0),
                1 => (0.0, 0.0),
                _ => (1.0, 1.0),
            };
            let dv = Dv::new(Kind::Binary, Bound::new(lo, hi).unwrap(), atol).unwrap();
            let core_dv = ommx_core::DecisionVariable::new(
                ommx_core::Kind::Binary,
                ommx_core::Bound::new(Some(lo), Some(hi)).unwrap(),
                &core_tol,
            )
            .unwrap();
            if fixed_modes[i] > 0 {
                let fval = if fixed_modes[i] == 1 { 0.0 } else { 1.0 };
                if dv.check_value_consistency(vid.into(), fval, atol).is_ok() {
                    user_fix_entries.push((vid, fval));
                    core_fixed.insert(ommx_core::VariableID::new(vid), fval);
                }
            }
            ommx_dvs.insert(vid.into(), dv);
            core_dvs.insert(ommx_core::VariableID::new(vid), core_dv);
        }

        let build_row = |mask: u8, scale: f64, c: i64| -> (VariableIDSet, ommx_core::OrderedSet<ommx_core::VariableID>, Constraint, ommx_core::Constraint<f64>) {
            let mut m = VariableIDSet::new();
            let mut cm = ommx_core::OrderedSet::new();
            let mut terms = Vec::new();
            let mut core_lin = ommx_core::Linear::constant(c as f64).unwrap();
            for i in 0..5usize {
                if (mask & (1 << i)) != 0 {
                    let vid = (i + 1) as u64;
                    m.insert(vid.into());
                    cm.insert(ommx_core::VariableID::new(vid));
                    terms.push((vid, scale));
                    core_lin
                        .add_term(
                            ommx_core::VariableID::new(vid),
                            ommx_core::Coefficient::try_new(scale).unwrap(),
                        )
                        .unwrap();
                }
            }
            let ommx_c = Constraint::equal_to_zero(linear(&terms, c as f64));
            let core_c = ommx_core::Constraint::equal_to_zero(
                core_lin.partial_evaluate(&core_fixed).unwrap(),
            );
            (m, cm, ommx_c, core_c)
        };

        let (m1, cm1, c1, cc1) = build_row(row1_mask, row1_scale, row1_const);
        let (m2, cm2, c2, cc2) = build_row(row2_mask, row2_scale, row2_const);

        let ommx_rows = BTreeMap::from([(10.into(), c1), (11.into(), c2)]);
        let mut core_rows = ommx_core::OrderedMap::new();
        core_rows.insert(ommx_core::ConstraintID::new(10), cc1);
        core_rows.insert(ommx_core::ConstraintID::new(11), cc2);

        let mut ommx_ohs = BTreeMap::new();
        let mut core_ohs = ommx_core::OrderedMap::new();
        if has_existing_oh && !core_fixed.contains_key(ommx_core::VariableID::new(4))
            && !core_fixed.contains_key(ommx_core::VariableID::new(5))
        {
            ommx_ohs.insert(
                OneHotConstraintID::from(20),
                crate::OneHotConstraint::new(variables(&[4, 5])).unwrap(),
            );
            let mut oh_set = ommx_core::OrderedSet::new();
            oh_set.insert(ommx_core::VariableID::new(4));
            oh_set.insert(ommx_core::VariableID::new(5));
            core_ohs.insert(
                ommx_core::OneHotConstraintID::new(20),
                ommx_core::OneHotConstraint::new(oh_set).unwrap(),
            );
        }

        let mut ommx_inds = BTreeMap::new();
        let mut core_inds = ommx_core::OrderedMap::new();
        if has_indicator
            && !core_fixed.contains_key(ommx_core::VariableID::new(1))
            && !core_fixed.contains_key(ommx_core::VariableID::new(2))
        {
            ommx_inds.insert(
                crate::IndicatorConstraintID::from(30),
                crate::IndicatorConstraint::new(
                    1.into(),
                    crate::Equality::LessThanOrEqualToZero,
                    linear(&[(2, 1.0)], -1.0),
                    crate::IndicatorTriggerValue::One,
                ),
            );
            let mut body = ommx_core::Linear::constant(-1.0).unwrap();
            body.add_term(
                ommx_core::VariableID::new(2),
                ommx_core::Coefficient::try_new(1.0).unwrap(),
            )
            .unwrap();
            core_inds.insert(
                ommx_core::IndicatorConstraintID::new(30),
                ommx_core::IndicatorConstraint::new(
                    ommx_core::VariableID::new(1),
                    ommx_core::IndicatorTriggerValue::One,
                    ommx_core::Equality::LessThanOrEqualToZero,
                    body,
                ),
            );
        }

        // Apply user fixes to ommx instance via partial_evaluate so active rows match core_rows.
        let mut ommx_inst = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(ommx_dvs)
            .active_constraints(ommx_rows)
            .active_one_hot_constraints(ommx_ohs)
            .active_indicator_constraints(ommx_inds)
            .build()
            .unwrap();
        if !user_fix_entries.is_empty() {
            ommx_inst = fix(ommx_inst, &user_fix_entries, atol);
        }
        let core_inst = ommx_core::Instance::from_parts(
            ommx_core::Sense::Minimize,
            ommx_core::Linear::zero(),
            core_dvs,
            core_fixed,
            core_rows,
            core_inds,
            core_ohs,
            None,
        )
        .unwrap();

        let ommx_req = BTreeMap::from([(10.into(), m1), (11.into(), m2)]);
        let mut core_req = ommx_core::OrderedMap::new();
        core_req.insert(ommx_core::ConstraintID::new(10), cm1);
        core_req.insert(ommx_core::ConstraintID::new(11), cm2);

        let ommx_res = ommx_inst.reify_and_promote_one_hot(&ommx_req, atol);
        let core_res = core_inst.reify_and_promote_one_hot(&core_req, &core_tol);

        match (ommx_res, core_res) {
            (Ok((oi, orep)), Ok((ci, crep))) => {
                // Compare per-request outcome variants and allocated target IDs.
                for raw in [10u64, 11u64] {
                    let o_tag = match &orep[&ConstraintID::from(raw)] {
                        Promoted(id) => (0u8, Some(id.into_inner())),
                        Determined => (1, None),
                        LeftRegular => (2, None),
                        Infeasible(_) => (3, None),
                        Rejected(_) => (4, None),
                    };
                    let c_tag = match crep.get(ommx_core::ConstraintID::new(raw)).unwrap() {
                        ommx_core::ReifiedPromotion::Promoted(id) => (0u8, Some(id.into_inner())),
                        ommx_core::ReifiedPromotion::Determined => (1, None),
                        ommx_core::ReifiedPromotion::LeftRegular => (2, None),
                        ommx_core::ReifiedPromotion::Infeasible(_) => (3, None),
                        ommx_core::ReifiedPromotion::Rejected(_) => (4, None),
                    };
                    proptest::prop_assert_eq!(o_tag, c_tag);
                }
                // Compare fixed values.
                let o_fixed: BTreeMap<u64, f64> = oi
                    .fixed_decision_variable_values()
                    .iter()
                    .map(|(k, &v)| (k.into_inner(), v))
                    .collect();
                proptest::prop_assert_eq!(&o_fixed, ci.fixed_values().as_raw_btreemap());
                // Compare active OneHot constraint IDs and member sets.
                let o_oh: BTreeMap<u64, BTreeSet<u64>> = oi
                    .active_one_hot_constraints()
                    .iter()
                    .map(|(k, c)| {
                        (
                            k.into_inner(),
                            c.variables.iter().map(|v| v.into_inner()).collect(),
                        )
                    })
                    .collect();
                let c_oh: BTreeMap<u64, BTreeSet<u64>> = ci
                    .one_hot_constraints()
                    .as_raw_btreemap()
                    .iter()
                    .map(|(&k, c)| (k, c.variables().as_raw_btreeset().clone()))
                    .collect();
                proptest::prop_assert_eq!(o_oh, c_oh);
                // Compare active regular constraint IDs.
                let o_cids: BTreeSet<u64> = oi
                    .active_constraints()
                    .keys()
                    .map(|k| k.into_inner())
                    .collect();
                let c_cids: BTreeSet<u64> =
                    ci.constraints().as_raw_btreemap().keys().copied().collect();
                proptest::prop_assert_eq!(o_cids, c_cids);
            }
            (Err(oe), Err(ce)) => {
                proptest::prop_assert_eq!(
                    oe.is::<InfeasibleDetected>(),
                    matches!(ce, ommx_core::ReifyBatchError::Infeasible(_))
                );
            }
            (o, c) => {
                proptest::prop_assert!(
                    false,
                    "outer outcome mismatch: ommx={} core={}",
                    o.is_ok(),
                    c.is_ok()
                );
            }
        }
    }

    #[test]
    fn differential_sos1_reification_matches_ommx_core(
        x1_lo in -2i64..=1,
        x1_span in 0i64..=3,
        x2_lo in -2i64..=1,
        x2_span in 0i64..=3,
        m1 in 1i64..=4,
        m2 in 1i64..=4,
        fix_sel in 0u8..=4,
        fix_x1 in proptest::option::of(-2i64..=3),
        use_y1_in_obj in proptest::prelude::any::<bool>(),
        use_fresh_if_isolated in proptest::prelude::any::<bool>(),
        has_existing_sos1 in proptest::prelude::any::<bool>(),
    ) {
        let atol = ATol::new(1e-6).unwrap();
        let core_tol = ommx_core::Tolerance::new_positive(1e-6).unwrap();
        let x1_hi = x1_lo + x1_span;
        let x2_hi = x2_lo + x2_span;

        let mut ommx_dvs = BTreeMap::new();
        let mut core_dvs = ommx_core::OrderedMap::new();
        ommx_dvs.insert(
            1.into(),
            Dv::new(Kind::Integer, Bound::new(x1_lo as f64, x1_hi as f64).unwrap(), atol).unwrap(),
        );
        core_dvs.insert(
            ommx_core::VariableID::new(1),
            ommx_core::DecisionVariable::integer(
                ommx_core::Bound::new(Some(x1_lo as f64), Some(x1_hi as f64)).unwrap(),
            ),
        );
        ommx_dvs.insert(2.into(), Dv::binary());
        core_dvs.insert(ommx_core::VariableID::new(2), ommx_core::DecisionVariable::binary());
        ommx_dvs.insert(
            3.into(),
            Dv::new(Kind::Integer, Bound::new(x2_lo as f64, x2_hi as f64).unwrap(), atol).unwrap(),
        );
        core_dvs.insert(
            ommx_core::VariableID::new(3),
            ommx_core::DecisionVariable::integer(
                ommx_core::Bound::new(Some(x2_lo as f64), Some(x2_hi as f64)).unwrap(),
            ),
        );
        ommx_dvs.insert(4.into(), Dv::binary());
        core_dvs.insert(ommx_core::VariableID::new(4), ommx_core::DecisionVariable::binary());
        ommx_dvs.insert(5.into(), Dv::binary());
        core_dvs.insert(ommx_core::VariableID::new(5), ommx_core::DecisionVariable::binary());

        let mut user_fix_entries: Vec<(u64, f64)> = Vec::new();
        let mut core_fixed = ommx_core::OrderedMap::new();
        match fix_sel {
            1 => {
                user_fix_entries.push((2, 0.0));
                core_fixed.insert(ommx_core::VariableID::new(2), 0.0);
            }
            2 => {
                user_fix_entries.push((2, 1.0));
                core_fixed.insert(ommx_core::VariableID::new(2), 1.0);
            }
            3 => {
                user_fix_entries.push((2, 1.0));
                user_fix_entries.push((4, 1.0));
                core_fixed.insert(ommx_core::VariableID::new(2), 1.0);
                core_fixed.insert(ommx_core::VariableID::new(4), 1.0);
            }
            4 => {
                user_fix_entries.push((4, 0.0));
                core_fixed.insert(ommx_core::VariableID::new(4), 0.0);
            }
            _ => {}
        }
        if let Some(v) = fix_x1 {
            if v >= x1_lo && v <= x1_hi {
                user_fix_entries.push((1, v as f64));
                core_fixed.insert(ommx_core::VariableID::new(1), v as f64);
            }
        }

        let mk_core_lin = |terms: &[(u64, f64)], c: f64| {
            let mut l = ommx_core::Linear::constant(c).unwrap();
            for &(vid, a) in terms {
                l.add_term(
                    ommx_core::VariableID::new(vid),
                    ommx_core::Coefficient::try_new(a).unwrap(),
                )
                .unwrap();
            }
            l.partial_evaluate(&core_fixed).unwrap()
        };

        let mut ommx_rows = BTreeMap::new();
        let mut core_rows = ommx_core::OrderedMap::new();
        type RowDef<'a> = (u64, &'a [(u64, f64)], f64);
        let defs: &[RowDef<'_>] = &[
            (10, &[(2, 1.0), (4, 1.0)], -1.0),
            (11, &[(1, 1.0), (2, -(m1 as f64))], 0.0),
            (12, &[(1, -1.0), (2, -(m1 as f64))], 0.0),
            (13, &[(3, 1.0), (4, -(m2 as f64))], 0.0),
            (14, &[(3, -1.0), (4, -(m2 as f64))], 0.0),
        ];
        for &(cid, terms, c) in defs {
            ommx_rows.insert(
                cid.into(),
                Constraint::less_than_or_equal_to_zero(linear(terms, c)),
            );
            core_rows.insert(
                ommx_core::ConstraintID::new(cid),
                ommx_core::Constraint::less_than_or_equal_to_zero(mk_core_lin(terms, c)),
            );
        }

        let ommx_obj = if use_y1_in_obj {
            linear(&[(2, 1.0)], 0.0)
        } else {
            Function::Zero
        };
        let core_obj = if use_y1_in_obj {
            mk_core_lin(&[(2, 1.0)], 0.0)
        } else {
            ommx_core::Linear::zero()
        };

        let mut ommx_sos1 = BTreeMap::new();
        let mut core_sos1 = ommx_core::OrderedMap::new();
        if has_existing_sos1 && !core_fixed.contains_key(ommx_core::VariableID::new(4)) {
            ommx_sos1.insert(
                crate::Sos1ConstraintID::from(20),
                crate::Sos1Constraint::new(BTreeSet::from([4.into(), 5.into()])).unwrap(),
            );
            let mut s = ommx_core::OrderedSet::new();
            s.insert(ommx_core::VariableID::new(4));
            s.insert(ommx_core::VariableID::new(5));
            core_sos1.insert(
                ommx_core::Sos1ConstraintID::new(20),
                ommx_core::Sos1Constraint::new(s).unwrap(),
            );
        }

        let mut ommx_inst = Instance::builder()
            .sense(Sense::Minimize)
            .objective(ommx_obj)
            .decision_variables(ommx_dvs)
            .active_constraints(ommx_rows)
            .active_sos1_constraints(ommx_sos1)
            .build()
            .unwrap();
        if !user_fix_entries.is_empty() {
            ommx_inst = fix(ommx_inst, &user_fix_entries, atol);
        }
        let core_inst = ommx_core::Instance::from_full_parts(
            ommx_core::Sense::Minimize,
            core_obj,
            core_dvs,
            core_fixed,
            ommx_core::OrderedMap::new(),
            core_rows,
            ommx_core::OrderedMap::new(),
            ommx_core::OrderedMap::new(),
            core_sos1,
            None,
        )
        .unwrap();

        let mk_ommx_claim = |sel: u64, u: u64, l: u64| {
            if use_fresh_if_isolated {
                Claim::FreshIfIsolated {
                    selector: sel.into(),
                    upper_link: Some(u.into()),
                    lower_link: Some(l.into()),
                }
            } else {
                Claim::Fresh {
                    selector: sel.into(),
                    upper_link: Some(u.into()),
                    lower_link: Some(l.into()),
                }
            }
        };
        let mk_core_claim = |sel: u64, u: u64, l: u64| {
            if use_fresh_if_isolated {
                ommx_core::Sos1BigMSelectorClaim::FreshIfIsolated {
                    selector: ommx_core::VariableID::new(sel),
                    upper_link: Some(ommx_core::ConstraintID::new(u)),
                    lower_link: Some(ommx_core::ConstraintID::new(l)),
                }
            } else {
                ommx_core::Sos1BigMSelectorClaim::Fresh {
                    selector: ommx_core::VariableID::new(sel),
                    upper_link: Some(ommx_core::ConstraintID::new(u)),
                    lower_link: Some(ommx_core::ConstraintID::new(l)),
                }
            }
        };

        let ommx_req = BTreeMap::from([(
            10.into(),
            BTreeMap::from([
                (1.into(), mk_ommx_claim(2, 11, 12)),
                (3.into(), mk_ommx_claim(4, 13, 14)),
            ]),
        )]);
        let mut core_claims = ommx_core::OrderedMap::new();
        core_claims.insert(ommx_core::VariableID::new(1), mk_core_claim(2, 11, 12));
        core_claims.insert(ommx_core::VariableID::new(3), mk_core_claim(4, 13, 14));
        let mut core_req = ommx_core::OrderedMap::new();
        core_req.insert(ommx_core::ConstraintID::new(10), core_claims);

        let ommx_res = ommx_inst.reify_and_promote_sos1_big_m(&ommx_req, atol);
        let core_res = core_inst.reify_and_promote_sos1_big_m(&core_req, &core_tol);

        match (ommx_res, core_res) {
            (Ok((oi, orep)), Ok((ci, crep))) => {
                let o_tag = match &orep[&ConstraintID::from(10)] {
                    Promoted(id) => (0u8, Some(id.into_inner())),
                    Determined => (1, None),
                    LeftRegular => (2, None),
                    Infeasible(_) => (3, None),
                    Rejected(_) => (4, None),
                };
                let c_tag = match crep.get(ommx_core::ConstraintID::new(10)).unwrap() {
                    ommx_core::ReifiedPromotion::Promoted(id) => (0u8, Some(id.into_inner())),
                    ommx_core::ReifiedPromotion::Determined => (1, None),
                    ommx_core::ReifiedPromotion::LeftRegular => (2, None),
                    ommx_core::ReifiedPromotion::Infeasible(_) => (3, None),
                    ommx_core::ReifiedPromotion::Rejected(_) => (4, None),
                };
                proptest::prop_assert_eq!(o_tag, c_tag);

                let o_fixed: BTreeMap<u64, f64> = oi
                    .fixed_decision_variable_values()
                    .iter()
                    .map(|(k, &v)| (k.into_inner(), v))
                    .collect();
                proptest::prop_assert_eq!(&o_fixed, ci.fixed_values().as_raw_btreemap());

                let o_sos1: BTreeMap<u64, BTreeSet<u64>> = oi
                    .active_sos1_constraints()
                    .iter()
                    .map(|(k, c)| {
                        (
                            k.into_inner(),
                            c.variables.iter().map(|v| v.into_inner()).collect(),
                        )
                    })
                    .collect();
                let c_sos1: BTreeMap<u64, BTreeSet<u64>> = ci
                    .sos1_constraints()
                    .as_raw_btreemap()
                    .iter()
                    .map(|(&k, c)| (k, c.variables().as_raw_btreeset().clone()))
                    .collect();
                proptest::prop_assert_eq!(o_sos1, c_sos1);

                let o_deps: BTreeSet<u64> = oi
                    .decision_variable_dependency()
                    .iter()
                    .map(|(k, _)| k.into_inner())
                    .collect();
                let c_deps: BTreeSet<u64> =
                    ci.dependencies().as_raw_btreemap().keys().copied().collect();
                proptest::prop_assert_eq!(o_deps, c_deps);
            }
            (Err(oe), Err(ce)) => {
                proptest::prop_assert_eq!(
                    oe.is::<InfeasibleDetected>(),
                    matches!(ce, ommx_core::ReifyBatchError::Infeasible(_))
                );
            }
            (o, c) => {
                proptest::prop_assert!(
                    false,
                    "outer outcome mismatch: ommx={} core={}",
                    o.is_ok(),
                    c.is_ok()
                );
            }
        }
    }
}
