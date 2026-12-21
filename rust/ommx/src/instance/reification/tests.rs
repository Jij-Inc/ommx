use super::*;
use crate::{Bound, Coefficient, Constraint, DecisionVariable as Dv, Evaluate, Function, Sense};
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
