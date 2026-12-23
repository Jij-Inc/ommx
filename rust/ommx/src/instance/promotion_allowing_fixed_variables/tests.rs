use super::*;
use crate::{
    v1::State, Bound, Coefficient, Constraint, DecisionVariable as Dv, Evaluate, Function, Sense,
};
use PromotionOutcome::*;

type Point = BTreeMap<u64, f64>;

/// IDs of the separate selectors, which a promotion may eliminate.
const SELECTORS: std::ops::RangeInclusive<u64> = 11..=13;

fn linear(terms: &[(u64, f64)], constant: f64) -> Function {
    let mut row = Linear::default();
    for &(id, a) in terms {
        let id = LinearMonomial::Variable(id.into());
        row.add_term(id, Coefficient::try_from(a).unwrap()).unwrap();
    }
    if let Ok(c) = Coefficient::try_from(constant) {
        row.add_term(LinearMonomial::Constant, c).unwrap();
    }
    row.into()
}

/// Sample values in the domain: all integers, plus a small nonzero value
/// (`atol`, or the lower bound if larger) for continuous variables.
fn values(variable: &Dv, atol: ATol) -> Vec<f64> {
    let bound = variable.bound();
    let integers = (bound.lower().ceil() as i32..=bound.upper() as i32).map(f64::from);
    let tiny = (variable.kind() == Kind::Continuous).then_some(bound.lower().max(*atol));
    integers.chain(tiny).collect()
}

fn product(choices: impl IntoIterator<Item = (u64, Vec<Option<f64>>)>) -> Vec<Point> {
    choices
        .into_iter()
        .fold(vec![Point::new()], |points, (id, options)| {
            points
                .iter()
                .flat_map(|point| {
                    options.iter().map(move |option| {
                        let mut point = point.clone();
                        point.extend(option.map(|value| (id, value)));
                        point
                    })
                })
                .collect()
        })
}

/// The members' values and the objective of every feasible point.
fn solutions(model: &Instance, points: &[Point], atol: ATol) -> BTreeMap<String, Point> {
    let fixed = model.fixed_decision_variable_values();
    let dependent = |v| model.decision_variable_dependency().get(&v).is_some();
    points
        .iter()
        .filter(|point| {
            fixed
                .iter()
                .all(|(v, value)| point[&v.into_inner()] == *value)
        })
        .filter_map(|point| {
            let input = point.iter().map(|(&v, &x)| (v, x));
            let input =
                input.filter(|&(v, _)| !fixed.contains_key(&v.into()) && !dependent(v.into()));
            let solution = model.evaluate(&State::from_iter(input), atol).ok()?;
            let mut members = point.clone();
            members.retain(|v, _| !SELECTORS.contains(v));
            let feasible = solution.feasible();
            feasible.then(|| (format!("{members:?} -> {}", solution.objective()), members))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    /// The request is right: every consequence for the members is found.
    Complete,
    /// The request may be wrong: the solutions stay the same.
    SameSolutions,
    /// Tolerance-sensitive cases: no request on a feasible model is `Infeasible`.
    NoFalseInfeasibility,
}
use Expect::*;

/// Run a request under every way of fixing the variables.
fn check<Id: std::fmt::Debug>(
    model: &Instance,
    expect: Expect,
    run: impl Fn(Instance, ATol) -> Result<(Instance, PromotionReport<Id>)>,
) {
    let atol = ATol::default();
    let domains = || {
        model.decision_variables().iter().map(|(id, variable)| {
            let domain = values(variable, atol).into_iter().map(Some);
            (id.into_inner(), domain.collect::<Vec<_>>())
        })
    };
    let points = product(domains());
    let fixings = product(domains().map(|(id, mut domain)| {
        domain.push(None);
        (id, domain)
    }));
    for fixing in fixings {
        let state = State::from_iter(fixing.clone());
        let before = match model.clone().into_partial_evaluated(&state, atol) {
            Ok(before) => before,
            Err(error) => {
                let reason = error.downcast_ref();
                let constant =
                    matches!(reason, Some(InfeasibleDetected::ConstantConstraint { .. }));
                assert!(constant, "{fixing:?} {error:#}");
                let agrees = |point: &&Point| fixing.iter().all(|(v, value)| point[v] == *value);
                let points: Vec<_> = points.iter().filter(agrees).cloned().collect();
                assert!(solutions(model, &points, atol).is_empty(), "{fixing:?}");
                continue;
            }
        };
        let expected = solutions(&before, &points, atol);
        let (after, report) = match run(before, atol) {
            Ok(result) => result,
            Err(error) => {
                // An error holds for the promoted constraints, which can be stricter.
                let within_tolerance = expect == NoFalseInfeasibility;
                assert!(
                    within_tolerance || expected.is_empty(),
                    "{fixing:?} {error:#}"
                );
                continue;
            }
        };
        let context = format!("{fixing:?} {report:?}");
        let mut infeasible = report
            .values()
            .any(|entry| matches!(entry, Infeasible { .. }));
        assert!(!infeasible || expected.is_empty(), "{context}");
        if expect == NoFalseInfeasibility {
            continue;
        }
        assert_eq!(expected, solutions(&after, &points, atol), "{context}");
        infeasible |= after.active_constraints().values().any(|row| {
            let constant = row.function().required_ids().is_empty();
            constant
                && !row
                    .evaluate(&State::default(), atol)
                    .unwrap()
                    .is_feasible(atol)
        });
        if expect == Complete {
            assert_eq!(infeasible, expected.is_empty(), "{context}");
            let rejected = |entry| matches!(entry, &Rejected(_));
            assert!(!report.values().any(rejected), "{context}");
            for (id, entry) in &report {
                if !infeasible && matches!(entry, FixedVariablesResolveConstraint) {
                    let row = &after.active_constraints()[id];
                    assert!(row.function().required_ids().is_empty(), "{context}");
                }
            }
            // A promoted constraint can imply more together with the domains.
            if report
                .values()
                .any(|entry| matches!(entry, Promoted { .. }))
            {
                continue;
            }
            for member in model.decision_variables().keys().map(|id| id.into_inner()) {
                let mut values = expected.values().filter_map(|point| point.get(&member));
                let first = values.next();
                if first.is_some() && values.all(|value| Some(value) == first) {
                    let fixed = after.fixed_decision_variable_value(member.into());
                    assert_eq!(fixed.as_ref(), first, "{context}");
                }
            }
        }
    }
}

type Row = (u64, Vec<(u64, f64)>, f64);

fn unused(row: &Row) -> u64 {
    (1..)
        .find(|id| row.1.iter().all(|term| term.0 != *id))
        .unwrap()
}

/// Every way to change one row slightly.
fn corrupted(rows: &[Row]) -> Vec<Vec<Row>> {
    let edits: [fn(&mut Row); 6] = [
        |row| row.2 += 1.,
        |row| row.2 -= 1.,
        |row| row.1[0].1 *= -1.,
        |row| row.1.truncate(1),
        |row| row.1.push((unused(row), 1.)),
        |row| row.1.push((unused(row), -1.)),
    ];
    (0..rows.len())
        .flat_map(|i| {
            edits.map(|edit| {
                let mut rows = rows.to_vec();
                edit(&mut rows[i]);
                rows
            })
        })
        .collect()
}

fn instance(
    objective: &[(u64, f64)],
    vars: impl IntoIterator<Item = (u64, Dv)>,
    rows: &[Row],
    row: fn(Function) -> Constraint,
) -> Instance {
    let vars = vars.into_iter().map(|(id, var)| (id.into(), var)).collect();
    let rows = rows
        .iter()
        .map(|(id, terms, c)| ((*id).into(), row(linear(terms, *c))))
        .collect();
    Instance::new(Sense::Minimize, linear(objective, 0.), vars, rows).unwrap()
}

const ONE_HOTS: [(u64, &[u64]); 3] = [(10, &[1, 2, 3]), (11, &[1, 4]), (12, &[2, 5])];

fn one_hot_rows(scales: [f64; 3]) -> Vec<Row> {
    let row = |((id, members), a): ((u64, &[u64]), f64)| {
        (id, members.iter().map(|&v| (v, a)).collect(), -a)
    };
    ONE_HOTS.into_iter().zip(scales).map(row).collect()
}

type OneHotRequest = BTreeMap<ConstraintID, VariableIDSet>;

fn one_hot(rows: &[Row], shared_lower: f64) -> (Instance, OneHotRequest) {
    let shared = Bound::new(shared_lower, 1.).unwrap();
    let shared = Dv::new(Kind::Binary, shared, ATol::default()).unwrap();
    let mut vars: BTreeMap<_, _> = (1..=5).map(|v| (v, Dv::binary())).collect();
    vars.insert(3, shared);
    let objective = [(1, 1.), (2, 2.), (3, 4.), (4, 8.), (5, 16.)];
    let model = instance(&objective, vars, rows, Constraint::equal_to_zero);
    let members = |ids: &[u64]| ids.iter().copied().map(VariableID::from).collect();
    let request = ONE_HOTS.map(|(id, ids)| (id.into(), members(ids))).into();
    (model, request)
}

fn check_one_hot((model, request): (Instance, OneHotRequest), expect: Expect) {
    check(&model, expect, |model, atol| {
        model.promote_one_hot_allowing_fixed_variables(&request, atol)
    });
}

/// Two rows that share member 1, with selectors 11 and 13. Member 2 has selector 12 and
/// member 3 is its own selector.
fn sos1_rows([lower, upper]: [f64; 2], scale: f64) -> Vec<Row> {
    let link = |id, x, bound: f64, y| {
        (
            id,
            vec![(x, scale * bound.signum()), (y, -scale * bound.abs())],
            0.,
        )
    };
    let mut rows = vec![
        (100, vec![(11, 1.), (12, 1.)], -1.),
        (200, vec![(3, 1.), (13, 1.)], -1.),
        link(101, 1, upper, 11),
        link(102, 2, 1., 12),
        link(201, 1, upper, 13),
    ];
    if lower < 0. {
        rows.extend([link(103, 1, lower, 11), link(203, 1, lower, 13)]);
    }
    rows
}

fn sos1(
    kind: Kind,
    bound: [f64; 2],
    rows: &[Row],
    objective: &[(u64, f64)],
) -> (Instance, Sos1BigMPromotionRequest) {
    let member = |[lower, upper]: [f64; 2]| {
        Dv::new(kind, Bound::new(lower, upper).unwrap(), ATol::default()).unwrap()
    };
    let binaries = [3, 11, 12, 13].map(|id| (id, Dv::binary()));
    let vars = [(1, member(bound)), (2, member([0., 1.]))]
        .into_iter()
        .chain(binaries);
    let model = instance(
        objective,
        vars,
        rows,
        Constraint::less_than_or_equal_to_zero,
    );
    let linked = |selector: u64, upper_link: u64, lower_link: Option<u64>| Claim::Fresh {
        selector: selector.into(),
        upper_link: Some(upper_link.into()),
        lower_link: lower_link.map(Into::into),
    };
    let lower_link = |id| (bound[0] < 0.).then_some(id);
    let first = [
        (1, linked(11, 101, lower_link(103))),
        (2, linked(12, 102, None)),
    ];
    let second = [(1, linked(13, 201, lower_link(203))), (3, Claim::Reused)];
    let request = [(100, first), (200, second)]
        .map(|(id, claims)| (id.into(), claims.map(|(x, claim)| (x.into(), claim)).into()))
        .into();
    (model, request)
}

fn check_sos1((model, request): (Instance, Sos1BigMPromotionRequest), expect: Expect) {
    check(&model, expect, |model, atol| {
        model.promote_sos1_big_m_allowing_fixed_variables(&request, atol)
    });
}

const MEMBER_COSTS: [(u64, f64); 3] = [(1, 1.), (2, 8.), (3, 32.)];

#[test]
fn a_valid_request_keeps_the_solutions_and_finds_their_consequences() {
    for shared_lower in [0., 1.] {
        check_one_hot(one_hot(&one_hot_rows([1.; 3]), shared_lower), Complete);
    }
    let with_selector = [&MEMBER_COSTS[..], &[(11, 64.)]].concat();
    for bound in [[0., 2.], [-1., 1.], [1., 2.]] {
        for objective in [&MEMBER_COSTS[..], &with_selector] {
            check_sos1(
                sos1(Kind::Integer, bound, &sos1_rows(bound, 2.), objective),
                Complete,
            );
        }
    }
}

#[test]
fn a_wrong_request_keeps_the_solutions() {
    for rows in corrupted(&one_hot_rows([1.; 3])) {
        check_one_hot(one_hot(&rows, 0.), SameSolutions);
    }
    for rows in corrupted(&sos1_rows([0., 1.], 1.)) {
        check_sos1(
            sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS),
            SameSolutions,
        );
    }
}

#[test]
fn requests_on_a_model_feasible_within_tolerance_are_not_infeasible() {
    let t = *ATol::default();
    for scales in [[t, 1., 1.], [1., t, 1.], [-t, t, 2. * t]] {
        check_one_hot(one_hot(&one_hot_rows(scales), 0.), NoFalseInfeasibility);
    }
    for (kind, bound, scale) in [
        (Kind::Integer, [0., 2.], t),
        (Kind::Continuous, [0., 1.], 1.),
        (Kind::Continuous, [0., 1.], 1000.),
    ] {
        check_sos1(
            sos1(kind, bound, &sos1_rows(bound, scale), &MEMBER_COSTS),
            NoFalseInfeasibility,
        );
    }
}

#[test]
fn an_off_selector_contradicts_a_positive_lower_bound_within_tolerance() {
    let atol = ATol::default();
    let t = *atol;
    for (kind, bound, scale) in [
        (Kind::Continuous, [1.5 * t, 1.], 0.5),
        (Kind::Integer, [1., 2.], t),
    ] {
        let rows = sos1_rows(bound, scale);
        let (model, request) = sos1(kind, bound, &rows, &MEMBER_COSTS);
        let mut point = State::from_iter([2, 3, 11, 12, 13].map(|v| (v, 0.)));
        point.entries.insert(1, bound[0]);
        assert!(model.evaluate(&point, atol).unwrap().feasible());
        let (_, report) = model
            .into_partial_evaluated(&State::from_iter([(11, 0.)]), atol)
            .unwrap()
            .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
            .unwrap();
        assert!(
            matches!(&report[&100.into()], Infeasible {
                constraint_id,
                reason: InfeasibleDetected::VariableDomain { id, value: 0., .. },
            } if constraint_id.into_inner() == 101 && id.into_inner() == 1),
            "{kind:?} {report:?}"
        );
    }
}

/// `scale * (x - 8 y) <= 0` for members `x` = 1, 2, 3 and selectors `y` = 11, 12, 13.
#[test]
fn an_sos1_request_fixes_the_members_as_partial_evaluation_after_the_promotion_does() {
    let atol = ATol::default();
    let t = *atol;
    let linked = |x: u64| {
        let claim = Claim::Fresh {
            selector: (10 + x).into(),
            upper_link: Some((100 + x).into()),
            lower_link: None,
        };
        (x.into(), claim)
    };
    let members = [1, 2, 3].map(linked);
    let first_selector = [(11.into(), Claim::Reused), linked(2), linked(3)];
    let others_are_zero = [(2, 0.), (3, 0.)];
    // The fixed variable, the other members' fixings, and the SOS1 constraint to compare with.
    let cases = [
        ((11, 1.), &others_are_zero[..], first_selector),
        ((1, 1.), &others_are_zero[..], members),
        ((1, 2. * t), &others_are_zero[..], members),
        ((1, t), &[][..], members),
    ];
    for kind in [Kind::Continuous, Kind::Integer] {
        for scale in [1e-3 * t, t, 2. * t, 1., 1000.] {
            let member = || Dv::new(kind, Bound::new(0., 8.).unwrap(), atol).unwrap();
            let vars = [1, 2, 3].map(|x| (x, member()));
            let selectors = [11, 12, 13].map(|y| (y, Dv::binary()));
            let mut rows = vec![(100, vec![(11, 1.), (12, 1.), (13, 1.)], -1.)];
            rows.extend([1, 2, 3].map(|x| (100 + x, vec![(x, scale), (10 + x, -8. * scale)], 0.)));
            let model = instance(
                &MEMBER_COSTS,
                vars.into_iter().chain(selectors),
                &rows,
                Constraint::less_than_or_equal_to_zero,
            );
            let promote_after_fixing = |fixing| {
                let (model, report) = model
                    .clone()
                    .into_partial_evaluated(&State::from_iter([fixing]), atol)
                    .unwrap()
                    .promote_sos1_big_m_allowing_fixed_variables(
                        &[(100.into(), members.into())].into(),
                        atol,
                    )
                    .unwrap();
                let outcome = &report[&100.into()];
                assert!(
                    matches!(outcome, Promoted { .. } | FixedVariablesResolveConstraint),
                    "{kind:?} {scale} {fixing:?} {outcome:?}"
                );
                model
            };
            for (fixing, others, sos1) in cases {
                if fixing.0 == 1 && scale != 1. {
                    continue;
                }
                if kind == Kind::Integer && fixing.1.fract() != 0. {
                    continue;
                }
                let context = format!("{kind:?} {scale} {fixing:?}");
                let requested = promote_after_fixing(fixing);
                let mut promoted = model.clone();
                let report = promoted.promote_sos1_big_m(&[(100.into(), sos1.into())].into());
                assert!(report[&100.into()].is_ok(), "{context} {report:?}");
                let promoted = promoted
                    .into_partial_evaluated(&State::from_iter([fixing]), atol)
                    .unwrap();
                let expected: BTreeMap<_, _> = others.iter().copied().chain([fixing]).collect();
                for x in [1, 2, 3] {
                    let expected = expected.get(&x).copied();
                    for model in [&requested, &promoted] {
                        let value = model.fixed_decision_variable_value(x.into());
                        assert_eq!(value, expected, "{context} {x}");
                    }
                }
            }
            // The link forces its selector on only if it would be violated by more than `atol`.
            let member_on = promote_after_fixing((1, 1.));
            let forced = (scale > t).then_some(0.);
            for x in [2, 3] {
                let value = member_on.fixed_decision_variable_value(x.into());
                assert_eq!(value, forced, "{kind:?} {scale}");
            }
            let off = promote_after_fixing((11, 0.));
            let fixed = BTreeMap::from_iter(assignments(&[(1, 0.), (11, 0.)]));
            assert_eq!(
                off.fixed_decision_variable_values(),
                &fixed,
                "{kind:?} {scale}"
            );
        }
    }
}

/// The request pairs each member with the selector and link of the other member.
#[test]
fn a_request_with_swapped_links_is_no_contradiction() {
    let atol = ATol::default();
    let rows = [
        (100, vec![(11, 1.), (12, 1.)], -1.),
        (101, vec![(1, 1.), (11, -1.)], 0.),
        (102, vec![(2, 1.), (12, -1.)], 0.),
    ];
    let member = || Dv::new(Kind::Continuous, Bound::new(0., 1.).unwrap(), atol).unwrap();
    let model = instance(
        &[],
        [
            (1, member()),
            (2, member()),
            (11, Dv::binary()),
            (12, Dv::binary()),
        ],
        &rows,
        Constraint::less_than_or_equal_to_zero,
    )
    .into_partial_evaluated(&State::from_iter([(1, 1.), (2, *atol)]), atol)
    .unwrap();
    let point = State::from_iter([(11, 1.), (12, 0.)]);
    assert!(model.evaluate(&point, atol).unwrap().feasible());
    for links in [[1, 2], [2, 1]] {
        let claims = [1, 2].into_iter().zip(links).map(|(x, link): (u64, u64)| {
            let claim = Claim::Fresh {
                selector: (10 + link).into(),
                upper_link: Some((100 + link).into()),
                lower_link: None,
            };
            (x.into(), claim)
        });
        let request = [(100.into(), claims.collect())].into();
        let (after, report) = model
            .clone()
            .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
            .unwrap();
        assert!(
            matches!(report[&100.into()], FixedVariablesResolveConstraint),
            "{links:?} {report:?}"
        );
        let fixed = BTreeMap::from_iter(assignments(&[(1, 1.), (2, *atol), (11, 1.), (12, 0.)]));
        assert_eq!(after.fixed_decision_variable_values(), &fixed, "{links:?}");
    }
}

#[test]
fn both_promotions_can_be_used_in_turn() {
    let rows = sos1_rows([0., 1.], 1.);
    let (mut model, sos1_request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    let selectors = Constraint::equal_to_zero(linear(&[(11, 1.), (13, 1.)], -1.));
    let one_hot_row = model.add_constraint(selectors, Default::default()).unwrap();
    let one_hot_request = [(one_hot_row, [11.into(), 13.into()].into())].into();
    check(&model, SameSolutions, |model, atol| {
        let (model, _) = model.promote_one_hot_allowing_fixed_variables(&one_hot_request, atol)?;
        model.promote_sos1_big_m_allowing_fixed_variables(&sos1_request, atol)
    });
}

/// Member 1 of the first row is the selector of member 2 in the second row.
#[test]
fn a_member_can_be_the_selector_of_another_member() {
    let linked = |selector: u64, link: Option<u64>| Claim::Fresh {
        selector: selector.into(),
        upper_link: link.map(Into::into),
        lower_link: None,
    };
    for (upper, link) in [(1., Some(101)), (0., None)] {
        let member = Dv::new(Kind::Integer, Bound::new(0., 1.).unwrap(), ATol::default());
        let selector = Dv::new(
            Kind::Binary,
            Bound::new(0., upper).unwrap(),
            ATol::default(),
        );
        let vars = [(1, selector.unwrap()), (2, member.unwrap())]
            .into_iter()
            .chain([3, 4, 11].map(|id| (id, Dv::binary())));
        let mut rows = vec![
            (100, vec![(11, 1.), (3, 1.), (4, 1.)], -1.),
            (200, vec![(1, 1.), (4, 1.)], -1.),
            (201, vec![(2, 1.), (1, -1.)], 0.),
        ];
        rows.extend(link.map(|id| (id, vec![(1, 1.), (11, -1.)], 0.)));
        let model = instance(
            &[(2, 1.)],
            vars,
            &rows,
            Constraint::less_than_or_equal_to_zero,
        );
        let request = [
            (
                100.into(),
                [
                    (1.into(), linked(11, link)),
                    (3.into(), Claim::Reused),
                    (4.into(), Claim::Reused),
                ]
                .into(),
            ),
            (
                200.into(),
                [(2.into(), linked(1, Some(201))), (4.into(), Claim::Reused)].into(),
            ),
        ]
        .into();
        check_sos1((model, request), SameSolutions);
    }
}

#[test]
fn an_entry_reports_what_its_own_rows_imply() {
    let atol = ATol::default();
    let fix = |model: Instance, values: &[(u64, f64)]| {
        let state = State::from_iter(values.iter().copied());
        model.into_partial_evaluated(&state, atol).unwrap()
    };

    // Selector 13 is off, so its link forces member 1 to 0; member 3 is still promoted.
    let rows = sos1_rows([0., 1.], 1.);
    let (model, request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    let (after, report) = fix(model.clone(), &[(13, 0.)])
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    let entry = &report[&200.into()];
    assert!(matches!(entry, Promoted { .. }), "{report:?}");
    assert_eq!(after.fixed_decision_variable_value(1.into()), Some(0.));

    // Member 2 is fixed to 0, so its selector 12 is turned off and leaves the SOS1
    // constraint. Using selector 11 in the objective keeps it in place of member 1.
    let promote = |model: Instance| {
        let (after, report) = fix(model, &[(2, 0.)])
            .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
            .unwrap();
        let Promoted {
            id,
            downgrade_reason,
        } = &report[&100.into()]
        else {
            panic!("{report:?}")
        };
        let members = after.sos1_constraints().active()[id].variables.clone();
        assert_eq!(after.fixed_decision_variable_value(12.into()), Some(0.));
        (members, downgrade_reason.clone())
    };
    assert_eq!(promote(model.clone()), ([1.into()].into(), None));
    let mut shared = model.clone();
    shared.set_objective(linear(&[(11, 1.)], 0.)).unwrap();
    let used = "VariableID(11) replaces VariableID(1) because VariableID(11) is also used in the objective";
    let expected = ([11.into()].into(), Some(used.to_string()));
    assert_eq!(promote(shared), expected);
}

#[test]
fn a_rejected_request_fixes_nothing() {
    let atol = ATol::default();
    // Member 1 can be negative, but no link forces it to 0 from below.
    let rows = sos1_rows([0., 1.], 1.);
    let (model, mut request) = sos1(Kind::Integer, [-1., 1.], &rows, &MEMBER_COSTS);
    request.retain(|&row, _| row == 100.into());
    let state = State::from_iter([(2, 0.)]);
    let model = model.into_partial_evaluated(&state, atol).unwrap();
    let (after, report) = model
        .clone()
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    assert!(matches!(report[&100.into()], Rejected(_)), "{report:?}");
    assert_eq!(after, model);
}

#[test]
fn an_unused_selector_that_cannot_be_off_is_no_contradiction() {
    let atol = ATol::default();
    let rows = sos1_rows([0., 1.], 1.);
    let (mut model, mut request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    request.retain(|&row, _| row == 100.into());
    let on = Bound::new(1., 1.).unwrap();
    model.clip_bounds(&[(12.into(), on)].into(), atol).unwrap();
    let state = State::from_iter([(2, 0.)]);
    let model = model.into_partial_evaluated(&state, atol).unwrap();
    // Selector 12 is on and all others are off.
    let point = State::from_iter([(1, 0.), (2, 0.), (3, 0.), (11, 0.), (12, 1.), (13, 0.)]);
    assert!(model.evaluate(&point, atol).unwrap().feasible());
    let (after, report) = model
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    assert!(
        !matches!(report[&100.into()], Infeasible { .. }),
        "{report:?}"
    );
    assert!(
        after.evaluate(&point, atol).unwrap().feasible(),
        "{report:?}"
    );
}

#[test]
fn a_contradicted_request_reports_the_constraint_and_the_reason() {
    use InfeasibleDetected::*;
    fn contradiction<Id: std::fmt::Debug>(
        report: &PromotionReport<Id>,
        request: u64,
    ) -> (u64, &InfeasibleDetected) {
        match &report[&request.into()] {
            Infeasible {
                constraint_id,
                reason,
            } => (constraint_id.into_inner(), reason),
            _ => panic!("{report:?}"),
        }
    }
    let atol = ATol::default();
    let promote_one_hot = |rows: &[Row], lower, values: &[(u64, f64)], promotion_atol| {
        let (model, request) = one_hot(rows, lower);
        let state = State::from_iter(values.iter().copied());
        let model = model.into_partial_evaluated(&state, atol).unwrap();
        let result = model.promote_one_hot_allowing_fixed_variables(&request, promotion_atol);
        result.unwrap().1
    };
    let promote_sos1 = |bound, values: &[(u64, f64)]| {
        let (model, request) = sos1(
            Kind::Integer,
            bound,
            &sos1_rows([0., 1.], 1.),
            &MEMBER_COSTS,
        );
        let state = State::from_iter(values.iter().copied());
        let model = model.into_partial_evaluated(&state, atol).unwrap();
        let result = model.promote_sos1_big_m_allowing_fixed_variables(&request, atol);
        result.unwrap().1
    };
    let rows = one_hot_rows([1.; 3]);

    // Two members are 1, which leaves `x1 + 1 = 0`.
    let report = promote_one_hot(&rows, 0., &[(2, 1.), (3, 1.)], atol);
    let (at, reason) = contradiction(&report, 10);
    assert!(
        matches!(reason, EqualityConstraintBound { id, bound } if id.into_inner() == 10
            && *bound == Bound::new(1., 2.).unwrap()),
        "{reason:?}"
    );
    assert_eq!(at, 10);

    // Member 3 has the domain {1}, so member 1 of the same row cannot be 1.
    let report = promote_one_hot(&rows, 1., &[(1, 1.)], atol);
    let (at, reason) = contradiction(&report, 10);
    assert!(
        matches!(reason, VariableDomain { id, value, variable, atol: used }
            if id.into_inner() == 3 && *value == 0. && variable.bound().lower() == 1. && *used == atol),
        "{reason:?}"
    );
    assert_eq!(at, 10);

    // Partial evaluation accepts the constant `-atol / 2`, but this promotion is stricter.
    let strict = ATol::new(*atol / 4.).unwrap();
    let rows = one_hot_rows([1., *atol / 2., 1.]);
    let report = promote_one_hot(&rows, 0., &[(1, 0.), (4, 0.)], strict);
    let (at, reason) = contradiction(&report, 11);
    assert!(
        matches!(reason, ConstantConstraint { equality: Equality::EqualToZero, value, atol: used }
            if *value == -*atol / 2. && *used == strict),
        "{reason:?}"
    );
    assert_eq!(at, 11);

    // Members 1 and 2 need both selectors of row 100.
    let report = promote_sos1([0., 1.], &[(1, 1.), (2, 1.)]);
    let (at, reason) = contradiction(&report, 100);
    assert!(
        matches!(reason, InequalityConstraintBound { id, bound } if id.into_inner() == 100
            && *bound == Bound::new(1., 1.).unwrap()),
        "{reason:?}"
    );
    assert_eq!(at, 100);

    // Link 101 is `x1 - x11 <= 0`, which `x1 = 2` contradicts.
    let report = promote_sos1([0., 2.], &[(1, 2.)]);
    let (at, reason) = contradiction(&report, 100);
    assert!(
        matches!(reason, InequalityConstraintBound { id, bound } if id.into_inner() == 101
            && *bound == Bound::new(1., 2.).unwrap()),
        "{reason:?}"
    );
    assert_eq!(at, 101);

    // Selector 11 is off, so link 101 forces member 1 to 0, which is outside its domain.
    let (model, request) = sos1(
        Kind::Integer,
        [1., 2.],
        &sos1_rows([1., 2.], 1.),
        &MEMBER_COSTS,
    );
    let model = model
        .into_partial_evaluated(&State::from_iter([(12, 1.)]), atol)
        .unwrap();
    let (_, report) = model
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    let (at, reason) = contradiction(&report, 100);
    assert!(
        matches!(reason, VariableDomain { id, value, .. } if id.into_inner() == 1 && *value == 0.),
        "{reason:?}"
    );
    assert_eq!(at, 101);
}

/// OneHot rows with coefficient `scale`, and their promotion requests.
fn scaled_one_hots(rows: &[(u64, &[u64], f64)]) -> (Vec<Row>, OneHotRequest) {
    let row = |&(id, members, scale): &(u64, &[u64], f64)| {
        (id, members.iter().map(|&v| (v, scale)).collect(), -scale)
    };
    let request = |&(id, members, _): &(u64, &[u64], f64)| {
        (id.into(), members.iter().map(|&v| v.into()).collect())
    };
    (
        rows.iter().map(row).collect(),
        rows.iter().map(request).collect(),
    )
}

fn binary_instance(rows: &[Row]) -> Instance {
    let vars = (1..=5).map(|id| (id, Dv::binary()));
    instance(&[], vars, rows, Constraint::equal_to_zero)
}

fn trace(error: &crate::Error) -> &PropagationTrace {
    let Some(InfeasibilityDerivation::Propagation { trace }) = error.downcast_ref() else {
        panic!("{error:#}")
    };
    trace
}

fn assignments(values: &[(u64, f64)]) -> Box<[(VariableID, f64)]> {
    values.iter().map(|&(id, v)| (id.into(), v)).collect()
}

fn one_hot_step(
    request: &BTreeMap<ConstraintID, VariableIDSet>,
    id: u64,
    premises: &[(u64, f64)],
    fixed: &[(u64, f64)],
) -> PropagationDiagnostic {
    PropagationDiagnostic::OneHotPromotionRequest {
        id: id.into(),
        members: request[&id.into()].clone(),
        premises: assignments(premises),
        fixed: assignments(fixed),
    }
}

fn sos1_step(
    request: &Sos1BigMPromotionRequest,
    id: u64,
    premises: &[(u64, f64)],
    fixed: &[(u64, f64)],
) -> PropagationDiagnostic {
    PropagationDiagnostic::Sos1BigMPromotionRequest {
        id: id.into(),
        claims: request[&id.into()].clone(),
        premises: assignments(premises),
        fixed: assignments(fixed),
    }
}

#[test]
fn the_trace_starts_at_the_values_that_a_request_implies() {
    let atol = ATol::default();
    let (mut rows, request) = scaled_one_hots(&[(10, &[1, 2, 3], 1.), (11, &[2, 4], 1.)]);
    rows.push((12, vec![(4, 1.)], 0.));
    let model = binary_instance(&rows)
        .into_partial_evaluated(&State::from_iter([(1, 1.)]), atol)
        .unwrap();
    let error = model
        .promote_one_hot_allowing_fixed_variables(&request, atol)
        .unwrap_err();
    assert!(
        matches!(error.downcast_ref(), Some(InfeasibleDetected::ConstantConstraint {
            equality: Equality::EqualToZero, value, ..
        }) if *value == 1.),
        "{error:#}"
    );
    let trace = trace(&error);
    let [first, PropagationDiagnostic::OneHotLastRemaining {
        premises,
        fixed_to_one,
        ..
    }] = trace.history()
    else {
        panic!("{trace}")
    };
    assert_eq!(
        first,
        &one_hot_step(&request, 10, &[(1, 1.)], &[(2, 0.), (3, 0.)])
    );
    assert_eq!(**premises, [(2.into(), 0.)]);
    assert_eq!(*fixed_to_one, 4.into());
    insta::assert_snapshot!(trace, @r"
    Propagation: 3 additional fixings
      1. OneHot request ConstraintID(10)  x1 = 1  =>  x2 = 0, x3 = 0
      2. OneHotConstraintID(13)  x2 = 0  =>  x4 = 1
      Conflict in ConstraintID(12)  Constraint(x4 == 0)
    ");
}

#[test]
fn an_sos1_step_has_the_request_and_all_implied_values_but_no_unused_selector() {
    let atol = ATol::default();
    // `member >= 1` contradicts what the requests imply.
    let failure = |member: u64, values: &[(u64, f64)]| {
        let mut rows = sos1_rows([0., 1.], 1.);
        rows.push((300, vec![(member, -1.)], 1.));
        let (model, request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
        let state = State::from_iter(values.iter().copied());
        let model = model.into_partial_evaluated(&state, atol).unwrap();
        let error = model
            .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
            .unwrap_err();
        assert!(error.is::<InfeasibleDetected>(), "{error:#}");
        (error, request)
    };
    let (error, request) = failure(2, &[(1, 1.)]);
    assert_eq!(
        trace(&error).history(),
        [
            sos1_step(&request, 100, &[(1, 1.)], &[(2, 0.), (11, 1.), (12, 0.)]),
            sos1_step(&request, 200, &[(1, 1.)], &[(3, 0.), (13, 1.)]),
        ]
    );
    insta::assert_snapshot!(trace(&error), @r"
    Propagation: 5 additional fixings
      1. SOS1 Big-M request ConstraintID(100) with links 101, 102  x1 = 1  =>  x2 = 0, x11 = 1, x12 = 0
      2. SOS1 Big-M request ConstraintID(200) with links 201  x1 = 1  =>  x3 = 0, x13 = 1
      Conflict in ConstraintID(300)  Constraint(-x2 + 1 <= 0)
    ");
    // Selector 12 of the fixed member 2 is fixed too, but no constraint implies that.
    let (error, request) = failure(1, &[(2, 0.), (13, 0.)]);
    assert_eq!(
        trace(&error).history(),
        [sos1_step(&request, 200, &[(13, 0.)], &[(1, 0.)])]
    );
}

#[test]
fn requests_that_imply_different_values_are_both_in_the_trace() {
    let atol = ATol::default();
    let (model, request) = one_hot(&one_hot_rows([1.; 3]), 0.);
    let state = State::from_iter([(2, 1.), (4, 0.)]);
    let model = model.into_partial_evaluated(&state, atol).unwrap();
    let error = model
        .promote_one_hot_allowing_fixed_variables(&request, atol)
        .unwrap_err();
    assert!(
        matches!(error.downcast_ref(), Some(InfeasibleDetected::ConflictingFixings {
            id, first, second
        }) if id.into_inner() == 1 && (*first, *second) == (0., 1.)),
        "{error:#}"
    );
    assert_eq!(error.downcast_ref(), Some(&trace(&error).location()));
    assert_eq!(
        trace(&error).location(),
        InfeasibilityLocation::Constraint(11.into())
    );
    assert_eq!(
        trace(&error).history(),
        [
            one_hot_step(&request, 10, &[(2, 1.)], &[(1, 0.), (3, 0.)]),
            one_hot_step(&request, 11, &[(4, 0.)], &[(1, 1.)]),
        ]
    );
}

/// The first row is satisfied within `atol` even if all its members are 0, but the
/// promoted constraint is not.
#[test]
fn infeasibility_holds_for_the_promoted_constraints() {
    let atol = ATol::default();
    let (rows, request) = scaled_one_hots(&[
        (10, &[1, 2, 3], *atol),
        (11, &[2, 4], 1.),
        (12, &[3, 5], 1.),
    ]);
    let model = binary_instance(&rows);
    let point = State::from_iter([(1, 0.), (2, 0.), (3, 0.), (4, 1.), (5, 1.)]);
    assert!(model.evaluate(&point, atol).unwrap().feasible());
    let state = State::from_iter([(1, 0.), (4, 1.), (5, 1.)]);
    let error = model
        .into_partial_evaluated(&state, atol)
        .unwrap()
        .promote_one_hot_allowing_fixed_variables(&request, atol)
        .unwrap_err();
    assert!(
        matches!(
            error.downcast_ref(),
            Some(InfeasibleDetected::OneHotAllZero { .. })
        ),
        "{error:#}"
    );
}

/// Which requests were promoted, and to which ID.
fn promoted<Id: Copy>(report: &PromotionReport<Id>) -> BTreeMap<ConstraintID, Option<Id>> {
    let id = |entry: &_| {
        if let Promoted { id, .. } = entry {
            Some(*id)
        } else {
            None
        }
    };
    report
        .iter()
        .map(|(&row, entry)| (row, id(entry)))
        .collect()
}

#[test]
fn without_fixed_variables_the_result_is_that_of_ordinary_promotion() {
    let atol = ATol::default();
    let (mut model, request) = one_hot(&one_hot_rows([1.; 3]), 0.);
    let (actual, report) = model
        .clone()
        .promote_one_hot_allowing_fixed_variables(&request, atol)
        .unwrap();
    let expected = model.promote_one_hot(&request.keys().copied().collect());
    assert_eq!(actual, model);
    assert_eq!(
        promoted(&report),
        expected.into_iter().map(|(id, r)| (id, r.ok())).collect()
    );

    // With selectors private to their claimed rows, SOS1 matches ordinary promotion too.
    let rows = sos1_rows([0., 1.], 1.);
    let (mut model, request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    let (actual, report) = model
        .clone()
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    let expected = model.promote_sos1_big_m(&request);
    assert_eq!(actual, model);
    assert_eq!(
        promoted(&report),
        expected.into_iter().map(|(id, r)| (id, r.ok())).collect()
    );
}

// Selecting member 1 forces selector 12 off. The two links then force member 2
// to zero, which may be missing from the finite domain even if it spans zero.
fn compare_finite_member(values: Vec<f64>, accepts_zero: bool) {
    let atol = ATol::default();
    let member = Dv::new_finite_domain(values).unwrap();
    let vars = [(1, Dv::binary()), (2, member.clone()), (12, Dv::binary())];
    let rows = [
        (100, vec![(1, 1.), (12, 1.)], -1.),
        (102, vec![(2, 1.), (12, -1.)], 0.),
        (103, vec![(2, -1.), (12, -1.)], 0.),
    ];
    let model = instance(
        &[(2, 1.)],
        vars,
        &rows,
        Constraint::less_than_or_equal_to_zero,
    );
    let linked = Claim::Fresh {
        selector: 12.into(),
        upper_link: Some(102.into()),
        lower_link: Some(103.into()),
    };
    let request = [(
        100.into(),
        [(1.into(), Claim::Reused), (2.into(), linked)].into(),
    )]
    .into();
    let state = State::from_iter([(1, 1.)]);
    let mut ordinary = model.clone();
    let report = ordinary.promote_sos1_big_m(&request);
    assert!(report[&100.into()].is_ok(), "{report:?}");
    let ordinary = ordinary.into_partial_evaluated(&state, atol);
    let (after, report) = model
        .into_partial_evaluated(&state, atol)
        .unwrap()
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    if accepts_zero {
        assert!(matches!(
            report[&100.into()],
            FixedVariablesResolveConstraint
        ));
        for model in [ordinary.unwrap(), after] {
            assert_eq!(model.fixed_decision_variable_value(2.into()), Some(0.));
        }
    } else {
        let error = ordinary.unwrap_err();
        let Infeasible {
            constraint_id,
            reason,
        } = &report[&100.into()]
        else {
            panic!("{report:?}");
        };
        assert_eq!(constraint_id.into_inner(), 103);
        for reason in [error.downcast_ref::<InfeasibleDetected>().unwrap(), reason] {
            assert!(
                matches!(reason, InfeasibleDetected::VariableDomain {
                    id, value: 0., variable, atol: used,
                } if id.into_inner() == 2 && *variable == member && *used == atol),
                "{reason:?}"
            );
        }
        assert_eq!(
            after.fixed_decision_variable_values(),
            &BTreeMap::from_iter(assignments(&[(1, 1.)]))
        );
    }
}

#[test]
fn an_off_selector_fixes_a_finite_domain_member_to_zero() {
    compare_finite_member(vec![-1., 0., 1.], true);
    compare_finite_member(vec![-1., *ATol::default()], true);
}

#[test]
fn an_off_selector_detects_a_hole_at_zero_in_a_finite_domain() {
    compare_finite_member(vec![-1., 1.], false);
    compare_finite_member(vec![-1., (*ATol::default()).next_up()], false);
}

#[test]
fn an_unrelated_upper_link_cannot_explain_a_negative_domain_conflict() {
    let atol = ATol::default();
    // The upper link belongs to member 3. Only the lower link can rule out member 1.
    let rows = [
        (100, vec![(11, 1.), (12, 1.)], -1.),
        (101, vec![(3, 1.), (11, -1.)], 0.),
        (102, vec![(2, 1.), (12, -1.)], 0.),
        (103, vec![(1, -1.), (11, -2.)], 0.),
    ];
    let (model, mut request) = sos1(Kind::Integer, [-2., -1.], &rows, &MEMBER_COSTS);
    request.retain(|&row, _| row == 100.into());
    let (_, report) = model
        .into_partial_evaluated(&State::from_iter([(11, 0.)]), atol)
        .unwrap()
        .promote_sos1_big_m_allowing_fixed_variables(&request, atol)
        .unwrap();
    assert!(
        matches!(&report[&100.into()], Infeasible {
            constraint_id,
            reason: InfeasibleDetected::VariableDomain { id, value: 0., .. }
        } if constraint_id.into_inner() == 103 && id.into_inner() == 1),
        "{report:?}"
    );
}
