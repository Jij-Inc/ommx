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
    /// Tolerance-sensitive cases: no feasible model is reported as infeasible.
    NoFalseInfeasibility,
}
use Expect::*;

fn implied_fixed_values<Id>(report: &PromotionReport<Id>) -> impl Iterator<Item = (u64, f64)> + '_ {
    let fixes = report
        .values()
        .filter_map(PromotionOutcome::implied_fixed_values);
    fixes.flatten().map(|(id, &value)| (id.into_inner(), value))
}

/// Run a request under every way of fixing the variables.
fn check<Id: std::fmt::Debug>(
    model: &Instance,
    expect: Expect,
    run: impl Fn(&mut Instance, ATol) -> PromotionReport<Id>,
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
        let before = model.clone().into_partial_evaluated(&state, atol).unwrap();
        let expected = solutions(&before, &points, atol);
        let mut promoted = before;
        let report = run(&mut promoted, atol);
        let context = format!("{fixing:?} {report:?}");
        let mut infeasible = report.values().any(|entry| matches!(entry, Infeasible(_)));
        assert!(!infeasible || expected.is_empty(), "{context}");
        if expect == NoFalseInfeasibility {
            continue;
        }
        assert_eq!(expected, solutions(&promoted, &points, atol), "{context}");
        // Applying implied fixes keeps the solutions, or fails only when there are none.
        let fixes = State::from_iter(implied_fixed_values(&report));
        let Ok(after) = promoted.into_partial_evaluated(&fixes, atol) else {
            assert!(expected.is_empty(), "{context}");
            continue;
        };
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
                if matches!(entry, NoPromotionNeeded { .. }) {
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
        model.promote_one_hot_after_partial_evaluation(&request, atol)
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
        model.promote_sos1_big_m_after_partial_evaluation(&request, atol)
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
fn a_model_feasible_within_tolerance_is_not_reported_as_infeasible() {
    let t = *ATol::default();
    for scales in [[t, 1., 1.], [1., t, 1.], [-t, t, 2. * t]] {
        check_one_hot(one_hot(&one_hot_rows(scales), 0.), NoFalseInfeasibility);
    }
    for (kind, bound, scale) in [
        (Kind::Integer, [1., 2.], t),
        (Kind::Continuous, [0., 1.], 1.),
        (Kind::Continuous, [0., 1.], 1000.),
        (Kind::Continuous, [1.5 * t, 1.], 0.5),
    ] {
        check_sos1(
            sos1(kind, bound, &sos1_rows(bound, scale), &MEMBER_COSTS),
            NoFalseInfeasibility,
        );
    }
}

#[test]
fn fixes_implied_by_both_promotions_can_be_applied_together() {
    let rows = sos1_rows([0., 1.], 1.);
    let (mut model, sos1_request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    let selectors = Constraint::equal_to_zero(linear(&[(11, 1.), (13, 1.)], -1.));
    let one_hot_row = model.add_constraint(selectors, Default::default()).unwrap();
    let one_hot_request = [(one_hot_row, [11.into(), 13.into()].into())].into();
    check(&model, SameSolutions, |model, atol| {
        let one_hot = model.promote_one_hot_after_partial_evaluation(&one_hot_request, atol);
        let sos1 = model.promote_sos1_big_m_after_partial_evaluation(&sos1_request, atol);
        without_ids(one_hot).chain(without_ids(sos1)).collect()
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

    // Member 3 has the domain {1}, so member 1 of the same row cannot be 1.
    let (model, request) = one_hot(&one_hot_rows([1.; 3]), 1.);
    let report = fix(model, &[(1, 1.)]).promote_one_hot_after_partial_evaluation(&request, atol);
    assert!(matches!(report[&10.into()], Infeasible(_)), "{report:?}");

    // Selector 13 is off, so its link forces member 1 to 0; member 3 is still promoted.
    let rows = sos1_rows([0., 1.], 1.);
    let (model, request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    let report =
        fix(model.clone(), &[(13, 0.)]).promote_sos1_big_m_after_partial_evaluation(&request, atol);
    let entry = &report[&200.into()];
    assert!(matches!(entry, Promoted { .. }), "{report:?}");
    assert_eq!(entry.implied_fixed_values(), Some(&[(1.into(), 0.)].into()));

    // Fixed member 2 is replaced by selector 12; using selector 11 in the
    // objective also downgrades member 1 to selector 11.
    let reason = |model: Instance| {
        let model = fix(model, &[(2, 0.)]);
        let report = model
            .clone()
            .promote_sos1_big_m_after_partial_evaluation(&request, atol);
        match &report[&100.into()] {
            Promoted {
                downgrade_reason, ..
            } => downgrade_reason.clone().unwrap(),
            other => panic!("{other:?}"),
        }
    };
    let fixed = "VariableID(12) replaces VariableID(2) because VariableID(2) is fixed";
    assert_eq!(reason(model.clone()), fixed);
    let mut shared = model.clone();
    shared.set_objective(linear(&[(11, 1.)], 0.)).unwrap();
    let used = "VariableID(11) replaces VariableID(1) because VariableID(11) is also used in the objective";
    assert_eq!(reason(shared), format!("{used}; {fixed}"));

    // Members 1 and 2 need both selectors of the first row.
    let report =
        fix(model, &[(1, 1.), (2, 1.)]).promote_sos1_big_m_after_partial_evaluation(&request, atol);
    assert!(matches!(report[&100.into()], Infeasible(_)), "{report:?}");
}

fn without_ids<Id>(
    report: PromotionReport<Id>,
) -> impl Iterator<Item = (ConstraintID, PromotionOutcome<()>)> {
    report.into_iter().map(|(row, entry)| {
        let entry = match entry {
            Promoted {
                implied_fixed_values,
                downgrade_reason,
                ..
            } => Promoted {
                id: (),
                implied_fixed_values,
                downgrade_reason,
            },
            NoPromotionNeeded {
                implied_fixed_values,
            } => NoPromotionNeeded {
                implied_fixed_values,
            },
            Infeasible(reason) => Infeasible(reason),
            Rejected(error) => Rejected(error),
        };
        (row, entry)
    })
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
    let mut actual = model.clone();
    let report = actual.promote_one_hot_after_partial_evaluation(&request, atol);
    assert_eq!(implied_fixed_values(&report).count(), 0);
    let expected = model.promote_one_hot(&request.keys().copied().collect());
    assert_eq!(actual, model);
    assert_eq!(
        promoted(&report),
        expected.into_iter().map(|(id, r)| (id, r.ok())).collect()
    );

    // With selectors private to their claimed rows, SOS1 matches ordinary promotion too.
    let rows = sos1_rows([0., 1.], 1.);
    let (mut model, request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBER_COSTS);
    let mut actual = model.clone();
    let report = actual.promote_sos1_big_m_after_partial_evaluation(&request, atol);
    assert_eq!(implied_fixed_values(&report).count(), 0);
    let expected = model.promote_sos1_big_m(&request);
    assert_eq!(actual, model);
    assert_eq!(
        promoted(&report),
        expected.into_iter().map(|(id, r)| (id, r.ok())).collect()
    );
}
