use num::{BigRational, One};
use ommx_core::{
    Bound, Coefficient, Constraint, ConstraintID, DecisionVariable, DecisionVariableError,
    Equality, IndicatorConstraint, IndicatorConstraintID, IndicatorConversionError,
    IndicatorTriggerValue, Instance, InstanceError, Kind, Linear, LinearError, OrderedMap, Scalar,
    Sense, Tolerance, VariableID,
};
use proptest::prelude::*;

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

fn is_feasible_exact(
    inst: &Instance<BigRational>,
    state: &OrderedMap<VariableID, BigRational>,
) -> bool {
    let exact = Tolerance::<BigRational>::exact();
    let mut dv_it = inst.decision_variables().iter();
    while let Some((vid, dv)) = dv_it.next() {
        let Some(val) = state.get(vid) else {
            return false;
        };
        if !dv.bound().contains(val, &exact) {
            return false;
        }
        match dv.kind() {
            Kind::Binary => {
                if !val.is_zero() && !val.is_one() {
                    return false;
                }
            }
            Kind::Integer => {
                if !val.is_integer() {
                    return false;
                }
            }
            Kind::Continuous => {}
            _ => return false,
        }
    }
    let mut c_it = inst.constraints().iter();
    while let Some((_, c)) = c_it.next() {
        let val = c.function().evaluate(state).unwrap();
        match c.equality() {
            Equality::EqualToZero => {
                if !val.is_zero() {
                    return false;
                }
            }
            Equality::LessThanOrEqualToZero => {
                if val > BigRational::zero() {
                    return false;
                }
            }
        }
    }
    let mut ic_it = inst.indicator_constraints().iter();
    while let Some((_, ic)) = ic_it.next() {
        let y = state.get(ic.indicator_variable()).unwrap();
        let triggered = match ic.trigger_value() {
            IndicatorTriggerValue::Zero => y.is_zero(),
            IndicatorTriggerValue::One => y.is_one(),
        };
        if triggered {
            let val = ic.function().evaluate(state).unwrap();
            match ic.equality() {
                Equality::EqualToZero => {
                    if !val.is_zero() {
                        return false;
                    }
                }
                Equality::LessThanOrEqualToZero => {
                    if val > BigRational::zero() {
                        return false;
                    }
                }
            }
        }
    }
    true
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

#[test]
fn indicator_big_m_inequality_and_equality_both_triggers_rational_and_f64() {
    // x in [0, 5], y binary, f(x) = x - 2 => f in [-2, 3], u = 3, l = -2.
    let mut vars = OrderedMap::new();
    vars.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::new(Some(rat(0, 1)), Some(rat(5, 1))).unwrap()),
    );
    vars.insert(VariableID::new(10), DecisionVariable::binary());

    // 1) trigger = One, EqualToZero -> emits upper (x + 3y - 5 <= 0) then lower (-x + 2y <= 0)
    let mut ics = OrderedMap::new();
    let f = linear_from_terms(&[(1, rat(1, 1))], rat(-2, 1));
    ics.insert(
        IndicatorConstraintID::new(7),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::EqualToZero,
            f.clone(),
        ),
    );
    let mut inst = Instance::new(
        Sense::Minimize,
        Linear::single_term(VariableID::new(1), coeff(rat(1, 1))),
        vars.clone(),
        OrderedMap::new(),
        ics,
    )
    .unwrap();
    let (removed, ids) = inst
        .convert_indicator_to_constraint(IndicatorConstraintID::new(7))
        .unwrap();
    assert_eq!(removed.indicator_variable(), VariableID::new(10));
    assert_eq!(ids, vec![ConstraintID::new(8), ConstraintID::new(9)]);
    assert!(inst.indicator_constraints().is_empty());

    let upper = inst.constraints().get(ids[0]).unwrap();
    assert_eq!(upper.equality(), Equality::LessThanOrEqualToZero);
    assert_eq!(
        upper.function(),
        &linear_from_terms(&[(1, rat(1, 1)), (10, rat(3, 1))], rat(-5, 1))
    );
    let lower = inst.constraints().get(ids[1]).unwrap();
    assert_eq!(lower.equality(), Equality::LessThanOrEqualToZero);
    assert_eq!(
        lower.function(),
        &linear_from_terms(&[(1, rat(-1, 1)), (10, rat(2, 1))], rat(0, 1))
    );

    // 2) trigger = Zero, EqualToZero -> emits upper (x - 3y - 2 <= 0) then lower (-x - 2y + 2 <= 0)
    let mut ics_zero = OrderedMap::new();
    ics_zero.insert(
        IndicatorConstraintID::new(7),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::Zero,
            Equality::EqualToZero,
            f,
        ),
    );
    let mut inst_zero = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars,
        OrderedMap::new(),
        ics_zero,
    )
    .unwrap();
    let (_, ids_zero) = inst_zero
        .convert_indicator_to_constraint(IndicatorConstraintID::new(7))
        .unwrap();
    assert_eq!(ids_zero.len(), 2);
    assert_eq!(
        inst_zero.constraints().get(ids_zero[0]).unwrap().function(),
        &linear_from_terms(&[(1, rat(1, 1)), (10, rat(-3, 1))], rat(-2, 1))
    );
    assert_eq!(
        inst_zero.constraints().get(ids_zero[1]).unwrap().function(),
        &linear_from_terms(&[(1, rat(-1, 1)), (10, rat(-2, 1))], rat(2, 1))
    );

    // 3) f64 inequality with trigger = One: emits only upper side
    let mut vars_f64 = OrderedMap::new();
    vars_f64.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::new(Some(0.0_f64), Some(5.0_f64)).unwrap()),
    );
    vars_f64.insert(VariableID::new(10), DecisionVariable::binary());
    let mut ics_f64 = OrderedMap::new();
    ics_f64.insert(
        IndicatorConstraintID::new(3),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            linear_from_terms(&[(1, 1.0_f64)], -2.0_f64),
        ),
    );
    let mut inst_f64 = Instance::new(
        Sense::Maximize,
        Linear::zero(),
        vars_f64,
        OrderedMap::new(),
        ics_f64,
    )
    .unwrap();
    let (_, ids_f64) = inst_f64
        .convert_indicator_to_constraint(IndicatorConstraintID::new(3))
        .unwrap();
    assert_eq!(ids_f64, vec![ConstraintID::new(4)]);
    assert_eq!(
        inst_f64.constraints().get(ids_f64[0]).unwrap().function(),
        &linear_from_terms(&[(1, 1.0_f64), (10, 3.0_f64)], -5.0_f64)
    );
}

#[test]
fn indicator_big_m_redundant_sides_and_y_cancellation() {
    // x in [0, 5], y binary
    let mut vars = OrderedMap::new();
    vars.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::new(Some(rat(0, 1)), Some(rat(5, 1))).unwrap()),
    );
    vars.insert(VariableID::new(10), DecisionVariable::binary());

    // Case A: vacuous f = 0 with EqualToZero -> 0 rows emitted
    let mut ics = OrderedMap::new();
    ics.insert(
        IndicatorConstraintID::new(1),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::EqualToZero,
            Linear::zero(),
        ),
    );
    // Case B: inequality x - 10 <= 0 (u = -5 <= 0) -> 0 rows emitted
    ics.insert(
        IndicatorConstraintID::new(2),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            linear_from_terms(&[(1, rat(1, 1))], rat(-10, 1)),
        ),
    );
    // Case C: y appears inside f(x, y) = -3*y + 3 (u = 3 on y in [0, 1]) with trigger = One:
    // Upper side is (-3y + 3) + 3y - 3 = 0 (exact cancellation of y AND constant!)
    ics.insert(
        IndicatorConstraintID::new(3),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            linear_from_terms(&[(10, rat(-3, 1))], rat(3, 1)),
        ),
    );
    let mut inst = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars,
        OrderedMap::new(),
        ics,
    )
    .unwrap();
    let res = inst.convert_all_indicators_to_constraints().unwrap();
    assert!(res.get(IndicatorConstraintID::new(1)).unwrap().1.is_empty());
    assert!(res.get(IndicatorConstraintID::new(2)).unwrap().1.is_empty());
    let c3_ids = &res.get(IndicatorConstraintID::new(3)).unwrap().1;
    assert_eq!(c3_ids.len(), 1);
    assert!(inst
        .constraints()
        .get(c3_ids[0])
        .unwrap()
        .function()
        .is_zero());
}

#[test]
fn indicator_big_m_rejection_and_atomicity() {
    // 1) SemiContinuous rejection without mutation
    let mut vars = OrderedMap::new();
    vars.insert(
        VariableID::new(1),
        DecisionVariable::semi_continuous(Bound::new(Some(2.0_f64), Some(5.0_f64)).unwrap()),
    );
    vars.insert(VariableID::new(10), DecisionVariable::binary());
    let mut ics = OrderedMap::new();
    ics.insert(
        IndicatorConstraintID::new(7),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            linear_from_terms(&[(1, -1.0_f64)], 0.5_f64),
        ),
    );
    let mut inst = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars,
        OrderedMap::new(),
        ics,
    )
    .unwrap();
    let before = inst.clone();
    assert_eq!(
        inst.convert_indicator_to_constraint(IndicatorConstraintID::new(7)),
        Err(IndicatorConversionError::UnsupportedVariableKind(
            VariableID::new(1),
            Kind::SemiContinuous
        ))
    );
    assert_eq!(inst, before);

    // 2) SemiInteger rejection without mutation
    let mut vars_si = OrderedMap::new();
    vars_si.insert(
        VariableID::new(1),
        DecisionVariable::semi_integer(Bound::new(Some(2.0_f64), Some(5.0_f64)).unwrap()),
    );
    vars_si.insert(VariableID::new(10), DecisionVariable::binary());
    let mut ics_si = OrderedMap::new();
    ics_si.insert(
        IndicatorConstraintID::new(7),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            Linear::single_term(VariableID::new(1), coeff(1.0_f64)),
        ),
    );
    let mut inst_si = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars_si,
        OrderedMap::new(),
        ics_si,
    )
    .unwrap();
    assert_eq!(
        inst_si.convert_indicator_to_constraint(IndicatorConstraintID::new(7)),
        Err(IndicatorConversionError::UnsupportedVariableKind(
            VariableID::new(1),
            Kind::SemiInteger
        ))
    );

    // 3) Unbounded upper rejected; inequality with unbounded lower & finite upper accepted;
    //    equality with unbounded lower rejected!
    let mut vars_unb = OrderedMap::new();
    vars_unb.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::new(None, Some(rat(5, 1))).unwrap()),
    );
    vars_unb.insert(VariableID::new(10), DecisionVariable::binary());
    let mut ics_le = OrderedMap::new();
    ics_le.insert(
        IndicatorConstraintID::new(1),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            Linear::single_term(VariableID::new(1), coeff(rat(1, 1))),
        ),
    );
    let mut inst_le = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars_unb.clone(),
        OrderedMap::new(),
        ics_le,
    )
    .unwrap();
    assert_eq!(
        inst_le
            .convert_indicator_to_constraint(IndicatorConstraintID::new(1))
            .unwrap()
            .1
            .len(),
        1
    );

    let mut ics_eq = OrderedMap::new();
    ics_eq.insert(
        IndicatorConstraintID::new(1),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::EqualToZero,
            Linear::single_term(VariableID::new(1), coeff(rat(1, 1))),
        ),
    );
    let mut inst_eq = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars_unb,
        OrderedMap::new(),
        ics_eq,
    )
    .unwrap();
    let before_eq = inst_eq.clone();
    assert_eq!(
        inst_eq.convert_indicator_to_constraint(IndicatorConstraintID::new(1)),
        Err(IndicatorConversionError::NonFiniteLowerBound(
            IndicatorConstraintID::new(1)
        ))
    );
    assert_eq!(inst_eq, before_eq);

    // 4) f64::MAX side-arithmetic overflow rejected without mutation
    let mut vars_ovf = OrderedMap::new();
    vars_ovf.insert(VariableID::new(10), DecisionVariable::binary());
    let mut ics_ovf = OrderedMap::new();
    ics_ovf.insert(
        IndicatorConstraintID::new(7),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::EqualToZero,
            linear_from_terms(&[(10, -f64::MAX)], 1.0_f64),
        ),
    );
    let mut inst_ovf = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        vars_ovf,
        OrderedMap::new(),
        ics_ovf,
    )
    .unwrap();
    let before_ovf = inst_ovf.clone();
    assert_eq!(
        inst_ovf.convert_indicator_to_constraint(IndicatorConstraintID::new(7)),
        Err(IndicatorConversionError::ArithmeticOverflow)
    );
    assert_eq!(inst_ovf, before_ovf);
}

#[test]
fn indicator_big_m_id_exhaustion_and_bulk_atomicity() {
    let mut vars = OrderedMap::new();
    vars.insert(
        VariableID::new(1),
        DecisionVariable::continuous(Bound::new(Some(rat(-2, 1)), Some(rat(3, 1))).unwrap()),
    );
    vars.insert(VariableID::new(10), DecisionVariable::binary());

    // At reserved_max_id = u64::MAX (next = None):
    // - 1-row indicator fails atomically
    // - 0-row redundant indicator succeeds!
    let mut ics = OrderedMap::new();
    ics.insert(
        IndicatorConstraintID::new(1),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            Linear::single_term(VariableID::new(1), coeff(rat(1, 1))),
        ),
    );
    ics.insert(
        IndicatorConstraintID::new(2),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            linear_from_terms(&[(1, rat(1, 1))], rat(-10, 1)),
        ),
    );
    let mut inst = Instance::with_reserved_constraint_id(
        Sense::Minimize,
        Linear::zero(),
        vars.clone(),
        OrderedMap::new(),
        ics,
        Some(u64::MAX),
    )
    .unwrap();
    assert_eq!(inst.next_constraint_id(), None);
    let before = inst.clone();
    assert_eq!(
        inst.convert_indicator_to_constraint(IndicatorConstraintID::new(1)),
        Err(IndicatorConversionError::ConstraintIDExhausted)
    );
    assert_eq!(inst, before);

    // 0-row redundant indicator succeeds even when next_constraint_id is None!
    let (_, ids) = inst
        .convert_indicator_to_constraint(IndicatorConstraintID::new(2))
        .unwrap();
    assert!(ids.is_empty());
    assert!(!inst
        .indicator_constraints()
        .contains_key(IndicatorConstraintID::new(2)));

    // At reserved_max_id = u64::MAX - 1 (next = Some(u64::MAX)):
    // - 2-row equality fails atomically
    // - 1-row inequality allocates ConstraintID(u64::MAX) and sets next = None
    let mut ics2 = OrderedMap::new();
    ics2.insert(
        IndicatorConstraintID::new(1),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            Linear::single_term(VariableID::new(1), coeff(rat(1, 1))),
        ),
    );
    ics2.insert(
        IndicatorConstraintID::new(2),
        IndicatorConstraint::new(
            VariableID::new(10),
            IndicatorTriggerValue::One,
            Equality::EqualToZero,
            Linear::single_term(VariableID::new(1), coeff(rat(1, 1))),
        ),
    );
    let mut inst2 = Instance::with_reserved_constraint_id(
        Sense::Minimize,
        Linear::zero(),
        vars,
        OrderedMap::new(),
        ics2,
        Some(u64::MAX - 1),
    )
    .unwrap();
    assert_eq!(inst2.next_constraint_id(), Some(u64::MAX));
    let before2 = inst2.clone();
    // Bulk needs 3 IDs -> fails atomically
    assert_eq!(
        inst2.convert_all_indicators_to_constraints(),
        Err(IndicatorConversionError::ConstraintIDExhausted)
    );
    assert_eq!(inst2, before2);
    // Single 2-row fails atomically
    assert_eq!(
        inst2.convert_indicator_to_constraint(IndicatorConstraintID::new(2)),
        Err(IndicatorConversionError::ConstraintIDExhausted)
    );
    assert_eq!(inst2, before2);
    // Single 1-row succeeds with u64::MAX
    let (_, ids2) = inst2
        .convert_indicator_to_constraint(IndicatorConstraintID::new(1))
        .unwrap();
    assert_eq!(ids2, vec![ConstraintID::new(u64::MAX)]);
    assert_eq!(inst2.next_constraint_id(), None);
}

fn arb_small_rat() -> impl Strategy<Value = BigRational> {
    (-6i64..=6i64, 1i64..=4i64).prop_map(|(n, d)| rat(n, d))
}

proptest! {
    #[test]
    fn rational_indicator_big_m_preserves_feasible_region_and_objective(
        // Bounds for x0 (continuous) and x1 (integer)
        x0_lo in -4i64..=2,
        x0_w in 0i64..=6,
        x1_lo in -3i64..=2,
        x1_w in 0i64..=5,
        // Binary bound variant for y0 (id=10): 0 -> [0,1], 1 -> [0,0], 2 -> [1,1]
        y0_variant in 0u8..=2,
        // Indicator 1 params: trigger, eq, coeffs for (x0, x1, y0) + const
        trig1 in any::<bool>(),
        eq1 in any::<bool>(),
        a1 in arb_small_rat(),
        b1 in arb_small_rat(),
        c1 in arb_small_rat(),
        d1 in arb_small_rat(),
        // Indicator 2 params
        trig2 in any::<bool>(),
        eq2 in any::<bool>(),
        a2 in arb_small_rat(),
        b2 in arb_small_rat(),
        c2 in arb_small_rat(),
        d2 in arb_small_rat(),
        // Candidate assignment values (multiple points checked per instance)
        samples in prop::collection::vec((0i64..=4, 0i64..=5, any::<bool>()), 4..10),
    ) {
        let exact = Tolerance::<BigRational>::exact();
        let x0_b = Bound::new(Some(rat(x0_lo, 1)), Some(rat(x0_lo + x0_w, 1))).unwrap();
        let x1_b = Bound::new(Some(rat(x1_lo, 1)), Some(rat(x1_lo + x1_w, 1))).unwrap();
        let y0_b = match y0_variant {
            0 => Bound::of_binary(),
            1 => Bound::zero(),
            _ => Bound::one(),
        };

        let mut vars = OrderedMap::new();
        vars.insert(VariableID::new(0), DecisionVariable::continuous(x0_b));
        vars.insert(VariableID::new(1), DecisionVariable::integer(x1_b));
        vars.insert(
            VariableID::new(10),
            DecisionVariable::new(Kind::Binary, y0_b, &exact).unwrap(),
        );

        let objective = linear_from_terms(&[(0, rat(3, 2)), (1, rat(-1, 1)), (10, rat(2, 1))], rat(1, 3));

        let mut ics = OrderedMap::new();
        ics.insert(
            IndicatorConstraintID::new(1),
            IndicatorConstraint::new(
                VariableID::new(10),
                if trig1 { IndicatorTriggerValue::One } else { IndicatorTriggerValue::Zero },
                if eq1 { Equality::EqualToZero } else { Equality::LessThanOrEqualToZero },
                linear_from_terms(&[(0, a1), (1, b1), (10, c1)], d1),
            ),
        );
        ics.insert(
            IndicatorConstraintID::new(2),
            IndicatorConstraint::new(
                VariableID::new(10),
                if trig2 { IndicatorTriggerValue::One } else { IndicatorTriggerValue::Zero },
                if eq2 { Equality::EqualToZero } else { Equality::LessThanOrEqualToZero },
                linear_from_terms(&[(0, a2), (1, b2), (10, c2)], d2),
            ),
        );

        let source = Instance::new(
            Sense::Minimize,
            objective,
            vars,
            OrderedMap::new(),
            ics,
        )
        .unwrap();

        let mut target = source.clone();
        target.convert_all_indicators_to_constraints().unwrap();
        prop_assert!(target.indicator_constraints().is_empty());

        for (sx0, sx1, sy0) in samples {
            let mut state = OrderedMap::new();
            let vx0 = rat(x0_lo, 1) + rat(x0_w * sx0, 4);
            let vx1 = rat(x1_lo + (sx1 % (x1_w + 1)), 1);
            let vy0 = if sy0 { rat(1, 1) } else { rat(0, 1) };
            state.insert(VariableID::new(0), vx0);
            state.insert(VariableID::new(1), vx1);
            state.insert(VariableID::new(10), vy0);

            prop_assert_eq!(
                is_feasible_exact(&source, &state),
                is_feasible_exact(&target, &state)
            );
            prop_assert_eq!(
                source.objective().evaluate(&state).unwrap(),
                target.objective().evaluate(&state).unwrap()
            );
        }
    }
}
