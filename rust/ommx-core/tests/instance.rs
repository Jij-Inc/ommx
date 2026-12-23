use num::BigRational;
use ommx_core::{
    Bound, Coefficient, Constraint, ConstraintID, DecisionVariable, DecisionVariableError,
    Equality, IndicatorConstraint, IndicatorConstraintID, IndicatorTriggerValue, Instance,
    InstanceError, Kind, Linear, LinearError, OrderedMap, Scalar, Sense, Tolerance, VariableID,
};

fn rat(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

fn coeff<N: Scalar>(v: N) -> Coefficient<N> {
    Coefficient::try_new(v).unwrap()
}

fn linear_from_terms<N: Scalar>(terms: &[(u64, N)], constant: N) -> Linear<N> {
    let mut f = Linear::constant(constant).unwrap();
    for (id, c) in terms {
        if !c.is_zero() {
            f.add_term(VariableID::new(*id), coeff(c.clone())).unwrap();
        }
    }
    f
}

#[test]
fn decision_variable_binary_normalization() {
    let exact = Tolerance::<BigRational>::exact();

    let both = DecisionVariable::new(
        Kind::Binary,
        Bound::new(Some(rat(-2, 1)), Some(rat(5, 1))).unwrap(),
        &exact,
    )
    .unwrap();
    assert_eq!(both.bound(), &Bound::of_binary());

    let only_zero = DecisionVariable::new(
        Kind::Binary,
        Bound::new(Some(rat(-1, 1)), Some(rat(1, 2))).unwrap(),
        &exact,
    )
    .unwrap();
    assert_eq!(only_zero.bound(), &Bound::zero());

    let only_one = DecisionVariable::new(
        Kind::Binary,
        Bound::new(Some(rat(1, 2)), Some(rat(3, 2))).unwrap(),
        &exact,
    )
    .unwrap();
    assert_eq!(only_one.bound(), &Bound::one());

    let empty = DecisionVariable::new(
        Kind::Binary,
        Bound::new(Some(rat(2, 1)), Some(rat(5, 1))).unwrap(),
        &exact,
    );
    assert_eq!(empty, Err(DecisionVariableError::BoundInconsistentWithKind));

    // Tolerance-aware binary check on f64
    let tol = Tolerance::new_positive(1e-6_f64).unwrap();
    let near_zero = DecisionVariable::new(
        Kind::Binary,
        Bound::new(Some(5e-7_f64), Some(0.5_f64)).unwrap(),
        &tol,
    )
    .unwrap();
    assert_eq!(near_zero.bound(), &Bound::zero());
}

#[test]
fn linear_algebra_eval_and_bounds() {
    // Exact cancellation and overflow atomicity
    let mut f = linear_from_terms(&[(1, 2.0_f64), (3, -1.0_f64)], 5.0);
    f.add_term(VariableID::new(1), coeff(-2.0_f64)).unwrap();
    assert!(!f.terms().contains_key(VariableID::new(1)));
    assert_eq!(f.terms().len(), 1);

    let mut huge = Linear::single_term(VariableID::new(1), coeff(f64::MAX));
    let before = huge.clone();
    assert_eq!(
        huge.add_term(VariableID::new(1), coeff(f64::MAX)),
        Err(LinearError::NonFinite)
    );
    assert_eq!(huge, before);

    assert_eq!(Linear::constant(f64::NAN), Err(LinearError::NonFinite));
    assert_eq!(f.scale_ref(&0.0).unwrap(), Linear::zero());
    assert_eq!(f.scale_ref(&f64::INFINITY), Err(LinearError::NonFinite));

    // Exact rational evaluate & evaluate_bound
    let g = linear_from_terms(&[(1, rat(2, 3)), (2, rat(-3, 2))], rat(1, 6));
    let mut state = OrderedMap::new();
    state.insert(VariableID::new(1), rat(3, 1));
    state.insert(VariableID::new(2), rat(2, 1));
    // (2/3)*3 + (-3/2)*2 + 1/6 = 2 - 3 + 1/6 = -5/6
    assert_eq!(g.evaluate(&state).unwrap(), rat(-5, 6));

    let empty_state: OrderedMap<VariableID, BigRational> = OrderedMap::new();
    assert_eq!(
        g.evaluate(&empty_state),
        Err(LinearError::MissingVariable(VariableID::new(1)))
    );

    let mut vars = OrderedMap::new();
    vars.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::new(Some(rat(0, 1)), Some(rat(6, 1))).unwrap()),
    );
    vars.insert(
        VariableID::new(2),
        DecisionVariable::continuous(Bound::new(Some(rat(-2, 1)), Some(rat(4, 1))).unwrap()),
    );
    // 1/6 + (2/3)*[0, 6] + (-3/2)*[-2, 4] = [1/6, 1/6] + [0, 4] + [-6, 3] = [-35/6, 43/6]
    assert_eq!(
        g.evaluate_bound(&vars).unwrap(),
        Bound::new(Some(rat(-35, 6)), Some(rat(43, 6))).unwrap()
    );
}

#[test]
fn instance_invariants_enforced_at_construction() {
    let mut vars = OrderedMap::new();
    vars.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::of_binary()),
    );
    vars.insert(VariableID::new(2), DecisionVariable::binary());

    // Missing variable in objective
    let err = Instance::new(
        Sense::Minimize,
        Linear::single_term(VariableID::new(99), coeff(1.0_f64)),
        vars.clone(),
        OrderedMap::new(),
        OrderedMap::new(),
    );
    assert_eq!(
        err,
        Err(InstanceError::MissingVariable(VariableID::new(99)))
    );

    // Non-binary indicator variable
    let mut ics = OrderedMap::new();
    ics.insert(
        IndicatorConstraintID::new(5),
        IndicatorConstraint::new(
            VariableID::new(1),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            Linear::zero(),
        ),
    );
    let err = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars.clone(),
        OrderedMap::new(),
        ics,
    );
    assert_eq!(
        err,
        Err(InstanceError::IndicatorVariableNotBinary(
            IndicatorConstraintID::new(5),
            VariableID::new(1),
        ))
    );

    // Duplicate numeric constraint ID across regular & indicator maps
    let mut cs = OrderedMap::new();
    cs.insert(
        ConstraintID::new(5),
        Constraint::equal_to_zero(Linear::zero()),
    );
    let mut ics = OrderedMap::new();
    ics.insert(
        IndicatorConstraintID::new(5),
        IndicatorConstraint::new(
            VariableID::new(2),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            Linear::zero(),
        ),
    );
    let err = Instance::new(Sense::Minimize, Linear::zero(), vars, cs, ics);
    assert_eq!(err, Err(InstanceError::DuplicateConstraintID(5)));
}
