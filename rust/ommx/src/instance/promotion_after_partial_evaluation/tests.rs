use super::*;
use crate::{Bound, Coefficient, Constraint, DecisionVariable as Dv, Evaluate, Function, Sense};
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

/// The integers in the domain and, for a continuous variable, a value that when
/// the lower bound is 0 only the tolerance accepts as zero.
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
    /// Coefficients are close to the tolerance: no feasible model is reported as infeasible.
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
        let before = model.clone().into_partial_evaluated(&state, atol).unwrap();
        let expected = solutions(&before, &points, atol);
        let result = run(before, atol);
        let context = format!("{fixing:?} {result:?}");
        let infeasible = match &result {
            Ok((_, report)) => report.values().any(|entry| matches!(entry, Infeasible(_))),
            Err(error) => error.is::<InfeasibleDetected>(),
        };
        assert!(!infeasible || expected.is_empty(), "{context}");
        if expect == NoFalseInfeasibility {
            continue;
        }
        if let Ok((after, _)) = &result {
            assert_eq!(expected, solutions(after, &points, atol), "{context}");
        } else {
            assert!(infeasible, "{context}");
        }
        if expect == Complete {
            assert_eq!(infeasible, expected.is_empty(), "{context}");
            let Ok((after, report)) = &result else {
                continue;
            };
            assert!(
                !report.values().any(|entry| matches!(entry, Rejected(_))),
                "{context}"
            );
            // What a promoted constraint implies is left to its own propagation.
            if !infeasible
                && report
                    .values()
                    .all(|entry| matches!(entry, NoPromotionNeeded))
            {
                for member in expected.values().next().unwrap().keys() {
                    let mut values = expected.values().map(|point| point[member]);
                    let first = values.next();
                    if values.all(|value| Some(value) == first) {
                        let fixed = after.fixed_decision_variable_value((*member).into());
                        assert_eq!(fixed, first, "{context}");
                    }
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
        |row| row.1[0].1 *= 2.,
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

/// Two rows that share member 3.
fn one_hot_rows(scales: [f64; 2]) -> Vec<Row> {
    let row = |id, members: [u64; 3], a: f64| (id, members.map(|v| (v, a)).to_vec(), -a);
    vec![row(10, [1, 2, 3], scales[0]), row(11, [3, 4, 5], scales[1])]
}

type OneHotRequest = BTreeMap<ConstraintID, VariableIDSet>;

fn one_hot(rows: &[Row], shared_lower: f64) -> (Instance, OneHotRequest) {
    let shared = Bound::new(shared_lower, 1.).unwrap();
    let shared = Dv::new(Kind::Binary, shared, ATol::default()).unwrap();
    let mut vars: BTreeMap<_, _> = (1..=5).map(|v| (v, Dv::binary())).collect();
    vars.insert(3, shared);
    let objective = [(1, 1.), (2, 2.), (3, 4.), (4, 8.), (5, 16.)];
    let model = instance(&objective, vars, rows, Constraint::equal_to_zero);
    let request = [(10, [1, 2, 3]), (11, [3, 4, 5])]
        .map(|(id, members)| (id.into(), members.map(VariableID::from).into()))
        .into();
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
    let linked = |selector: u64, upper_link: u64, lower_link: Option<u64>| {
        Claim::FreshOrSelectorIfUsedElsewhere {
            selector: selector.into(),
            upper_link: Some(upper_link.into()),
            lower_link: lower_link.map(Into::into),
        }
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

const MEMBERS: [(u64, f64); 3] = [(1, 1.), (2, 8.), (3, 32.)];

#[test]
fn a_valid_request_keeps_the_solutions_and_finds_their_consequences() {
    for shared_lower in [0., 1.] {
        check_one_hot(one_hot(&one_hot_rows([1., 1.]), shared_lower), Complete);
    }
    let with_selector = [&MEMBERS[..], &[(11, 64.)]].concat();
    for bound in [[0., 2.], [-1., 1.], [1., 2.]] {
        for objective in [&MEMBERS[..], &with_selector] {
            check_sos1(
                sos1(Kind::Integer, bound, &sos1_rows(bound, 2.), objective),
                Complete,
            );
        }
    }
}

#[test]
fn a_wrong_one_hot_request_keeps_the_solutions() {
    for rows in corrupted(&one_hot_rows([1., 1.])) {
        check_one_hot(one_hot(&rows, 0.), SameSolutions);
    }
}

#[test]
fn a_wrong_sos1_request_keeps_the_solutions() {
    for rows in corrupted(&sos1_rows([0., 1.], 1.)) {
        check_sos1(
            sos1(Kind::Integer, [0., 1.], &rows, &MEMBERS),
            SameSolutions,
        );
    }
}

#[test]
fn a_model_feasible_within_tolerance_is_not_reported_as_infeasible() {
    let t = *ATol::default();
    for scales in [[t, 1.], [1., t], [-t, t], [2. * t, 1.]] {
        check_one_hot(one_hot(&one_hot_rows(scales), 0.), NoFalseInfeasibility);
    }
    for (kind, bound, scale) in [
        (Kind::Integer, [1., 2.], t),
        (Kind::Continuous, [0., 1.], 1.),
        (Kind::Continuous, [0., 1.], 1000.),
        (Kind::Continuous, [1.5 * t, 1.], 0.5),
    ] {
        check_sos1(
            sos1(kind, bound, &sos1_rows(bound, scale), &MEMBERS),
            NoFalseInfeasibility,
        );
    }
}

/// Which requests were promoted, and to which ID.
fn promoted<Id: Copy>(report: &PromotionReport<Id>) -> BTreeMap<ConstraintID, Option<Id>> {
    let id = |entry: &_| {
        if let Promoted(id) = entry {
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
    let rows = one_hot_rows([1., 1.]);
    for rows in [vec![rows.clone()], corrupted(&rows)].concat() {
        let (mut model, request) = one_hot(&rows, 0.);
        let (actual, report) = model
            .clone()
            .promote_one_hot_after_partial_evaluation(&request, atol)
            .unwrap();
        let expected = model.promote_one_hot(&request.keys().copied().collect());
        assert_eq!(actual, model);
        assert_eq!(
            promoted(&report),
            expected.into_iter().map(|(id, r)| (id, r.ok())).collect()
        );
    }
    let rows = sos1_rows([0., 1.], 1.);
    for rows in [vec![rows.clone()], corrupted(&rows)].concat() {
        let (mut model, request) = sos1(Kind::Integer, [0., 1.], &rows, &MEMBERS);
        let (actual, report) = model
            .clone()
            .promote_sos1_big_m_after_partial_evaluation(&request, atol)
            .unwrap();
        let expected = model.promote_sos1_big_m(&request);
        assert_eq!(actual, model);
        assert_eq!(
            promoted(&report),
            expected.into_iter().map(|(id, r)| (id, r.ok())).collect()
        );
    }
}

#[test]
fn a_rejected_trial_assignment_does_not_make_the_model_infeasible() {
    let (mut model, request) = one_hot(&one_hot_rows([1., 1.]), 0.);
    let promoted = model.promote_one_hot(&request.keys().copied().collect());
    assert!(promoted.values().all(|result| result.is_ok()));
    let trial = State::from_iter([(1, 0.), (2, 0.), (3, 0.)]);
    let error = model
        .into_partial_evaluated(&trial, ATol::default())
        .unwrap_err();
    assert!(!error.is::<InfeasibleDetected>());
}
