use num::{BigInt, BigRational};
use ommx_core::{
    may_satisfy_binary_sum, Bound, Coefficient, Constraint, ConstraintID, DecisionVariable,
    Equality, IndicatorConstraint, IndicatorConstraintID, IndicatorTriggerValue, Instance, Kind,
    Linear, OneHotConstraint, OneHotPropagateError, OneHotPropagateOutcome, OrderedMap, OrderedSet,
    ReifiedPromotion, ReifyBatchError, Scalar, Sense, Tolerance, VariableID,
};
use proptest::prelude::*;

fn rat(n: i64, d: i64) -> BigRational {
    BigRational::new(BigInt::from(n), BigInt::from(d))
}

fn make_linear<N: Scalar>(terms: &[(u64, N)], constant: N) -> Linear<N> {
    let mut expr = Linear::constant(constant).unwrap();
    for (v, c) in terms {
        expr.add_term(
            VariableID::new(*v),
            Coefficient::try_new(c.clone()).unwrap(),
        )
        .unwrap();
    }
    expr
}

fn var_set(ids: &[u64]) -> OrderedSet<VariableID> {
    let mut set = OrderedSet::new();
    for &id in ids {
        set.insert(VariableID::new(id));
    }
    set
}

fn exact_feasible(
    inst: &Instance<BigRational>,
    assign: &OrderedMap<VariableID, BigRational>,
) -> bool {
    let mut dv_it = inst.decision_variables().iter();
    while let Some((vid, dv)) = dv_it.next() {
        let Some(val) = assign.get(vid) else {
            return false;
        };
        if !dv.check_value_consistency(val, &Tolerance::exact()) {
            return false;
        }
    }
    let mut fix_it = inst.fixed_values().iter();
    while let Some((vid, fval)) = fix_it.next() {
        if assign.get(vid) != Some(fval) {
            return false;
        }
    }
    let mut c_it = inst.constraints().iter();
    while let Some((_, c)) = c_it.next() {
        let v = c.function().evaluate(assign).unwrap();
        let ok = match c.equality() {
            Equality::EqualToZero => v.is_zero(),
            Equality::LessThanOrEqualToZero => v.le_ref(&BigRational::zero()),
        };
        if !ok {
            return false;
        }
    }
    let mut ic_it = inst.indicator_constraints().iter();
    while let Some((_, ic)) = ic_it.next() {
        let y = assign.get(ic.indicator_variable()).unwrap();
        let active = match ic.trigger_value() {
            IndicatorTriggerValue::Zero => y.is_zero(),
            IndicatorTriggerValue::One => y.eq_ref(&BigRational::one()),
        };
        if active {
            let v = ic.function().evaluate(assign).unwrap();
            let ok = match ic.equality() {
                Equality::EqualToZero => v.is_zero(),
                Equality::LessThanOrEqualToZero => v.le_ref(&BigRational::zero()),
            };
            if !ok {
                return false;
            }
        }
    }
    let mut oh_it = inst.one_hot_constraints().iter();
    while let Some((_, oh)) = oh_it.next() {
        let mut ones = 0usize;
        let mut m_it = oh.variables().iter();
        while let Some(vid) = m_it.next() {
            let v = assign.get(vid).unwrap();
            if v.eq_ref(&BigRational::one()) {
                ones += 1;
            } else if !v.is_zero() {
                return false;
            }
        }
        if ones != 1 {
            return false;
        }
    }
    true
}

#[test]
fn one_hot_propagate_covers_unit_consume_shrink_and_conflicts() {
    let oh = OneHotConstraint::new(var_set(&[1, 2, 3])).unwrap();
    let tol = Tolerance::new_positive(1e-6_f64).unwrap();

    // Fixing x2 = 1 consumes and fixes x1 = 0, x3 = 0.
    let mut st = OrderedMap::new();
    st.insert(VariableID::new(2), 1.0);
    let (outcome, extra) = oh.clone().propagate(&st, &tol).unwrap();
    assert!(matches!(outcome, OneHotPropagateOutcome::Consumed(_)));
    assert_eq!(extra.get(VariableID::new(1)), Some(&0.0));
    assert_eq!(extra.get(VariableID::new(3)), Some(&0.0));
    assert_eq!(extra.len(), 2);

    // Fixing x1 = 0 shrinks to {2, 3}.
    let mut st = OrderedMap::new();
    st.insert(VariableID::new(1), 0.0);
    let (outcome, extra) = oh.clone().propagate(&st, &tol).unwrap();
    match outcome {
        OneHotPropagateOutcome::Active(rem) => {
            assert_eq!(rem.variables(), &var_set(&[2, 3]));
        }
        _ => panic!("expected Active"),
    }
    assert!(extra.is_empty());

    // Fixing x1 = 0, x2 = 0 derives x3 = 1.
    let mut st = OrderedMap::new();
    st.insert(VariableID::new(1), 0.0);
    st.insert(VariableID::new(2), 0.0);
    let (outcome, extra) = oh.clone().propagate(&st, &tol).unwrap();
    assert!(matches!(outcome, OneHotPropagateOutcome::Consumed(_)));
    assert_eq!(extra.get(VariableID::new(3)), Some(&1.0));

    // All zeros -> AllFixedToZero conflict.
    st.insert(VariableID::new(3), 0.0);
    let err = oh.clone().propagate(&st, &tol).unwrap_err();
    assert!(matches!(err, OneHotPropagateError::AllFixedToZero));
    assert!(err.is_conflict());

    // Two ones -> MultipleFixedToOne conflict.
    let mut st = OrderedMap::new();
    st.insert(VariableID::new(1), 1.0);
    st.insert(VariableID::new(2), 1.0);
    let err = oh.clone().propagate(&st, &tol).unwrap_err();
    assert!(matches!(
        err,
        OneHotPropagateError::MultipleFixedToOne(_, _)
    ));
    assert!(err.is_conflict());

    // Tolerance >= 0.5 rejected as non-conflict operational error.
    let big_tol = Tolerance::new_positive(0.5_f64).unwrap();
    let err = oh.propagate(&OrderedMap::new(), &big_tol).unwrap_err();
    assert!(matches!(err, OneHotPropagateError::ToleranceTooLarge));
    assert!(!err.is_conflict());
}

#[test]
fn may_satisfy_binary_sum_handles_nine_ones_f64_regression_and_exact_rat() {
    let tol = Tolerance::new_positive(1e-6_f64).unwrap();
    let a = 1_000_000_000.7_f64;
    let c = -9_000_000_006.3_f64;
    assert!(!tol.approx_is_zero(&(9.0 * a + c)));
    assert!(may_satisfy_binary_sum(&a, &c, 9, &tol));

    // Exact rational: 2*k - 5 = 0 has no integer solution in 0..=4.
    assert!(!may_satisfy_binary_sum(
        &rat(2, 1),
        &rat(-5, 1),
        4,
        &Tolerance::exact()
    ));
    // Exact rational: 2*k - 6 = 0 has solution k = 3 in 0..=4.
    assert!(may_satisfy_binary_sum(
        &rat(2, 1),
        &rat(-6, 1),
        4,
        &Tolerance::exact()
    ));
}

#[test]
fn reify_and_promote_one_hot_end_to_end_rational_and_f64() {
    let mut dvs = OrderedMap::new();
    for v in 1..=3 {
        dvs.insert(VariableID::new(v), DecisionVariable::binary());
    }
    let mut fixed = OrderedMap::new();
    fixed.insert(VariableID::new(1), rat(1, 1));
    let mut cons = OrderedMap::new();
    // Row 10 was x1 + x2 + x3 - 1 = 0, after x1 = 1 becomes x2 + x3 = 0.
    cons.insert(
        ConstraintID::new(10),
        Constraint::equal_to_zero(make_linear(&[(2, rat(1, 1)), (3, rat(1, 1))], rat(0, 1))),
    );
    // Row 11 is x2 + x3 - 1 = 0 (untouched).
    cons.insert(
        ConstraintID::new(11),
        Constraint::equal_to_zero(make_linear(&[(2, rat(1, 1)), (3, rat(1, 1))], rat(-1, 1))),
    );

    let inst = Instance::from_parts(
        Sense::Minimize,
        Linear::zero(),
        dvs,
        fixed,
        cons,
        OrderedMap::new(),
        OrderedMap::new(),
        None,
    )
    .unwrap();

    let mut req = OrderedMap::new();
    req.insert(ConstraintID::new(10), var_set(&[1, 2, 3]));
    req.insert(ConstraintID::new(11), var_set(&[2, 3]));

    // Combining x2=x3=0 (from row 10) with promoted OneHot{2,3} (row 11) must
    // certify ReifyBatchError::Infeasible.
    let err = inst
        .reify_and_promote_one_hot(&req, &Tolerance::exact())
        .unwrap_err();
    assert!(matches!(err, ReifyBatchError::Infeasible(_)));
}

#[test]
fn indicator_propagates_during_derived_fix_application() {
    let mut dvs = OrderedMap::new();
    for v in 1..=3 {
        dvs.insert(VariableID::new(v), DecisionVariable::binary());
    }
    dvs.insert(
        VariableID::new(4),
        DecisionVariable::continuous(Bound::new(Some(rat(0, 1)), Some(rat(10, 1))).unwrap()),
    );
    let mut fixed = OrderedMap::new();
    fixed.insert(VariableID::new(1), rat(0, 1));
    fixed.insert(VariableID::new(2), rat(0, 1));
    let mut cons = OrderedMap::new();
    // x1+x2+x3-1=0 after x1=x2=0 becomes x3 - 1 = 0 -> forces x3 = 1.
    cons.insert(
        ConstraintID::new(10),
        Constraint::equal_to_zero(make_linear(&[(3, rat(1, 1))], rat(-1, 1))),
    );
    let mut inds = OrderedMap::new();
    inds.insert(
        IndicatorConstraintID::new(20),
        IndicatorConstraint::new(
            VariableID::new(3),
            IndicatorTriggerValue::One,
            Equality::LessThanOrEqualToZero,
            make_linear(&[(4, rat(1, 1))], rat(-5, 1)),
        ),
    );
    let inst = Instance::from_parts(
        Sense::Minimize,
        make_linear(&[(4, rat(2, 1))], rat(0, 1)),
        dvs,
        fixed,
        cons,
        inds,
        OrderedMap::new(),
        None,
    )
    .unwrap();
    let mut req = OrderedMap::new();
    req.insert(ConstraintID::new(10), var_set(&[1, 2, 3]));
    let (after, report) = inst
        .reify_and_promote_one_hot(&req, &Tolerance::exact())
        .unwrap();
    assert!(matches!(
        report.get(ConstraintID::new(10)),
        Some(ReifiedPromotion::Determined)
    ));
    assert_eq!(
        after.fixed_values().get(VariableID::new(3)),
        Some(&rat(1, 1))
    );
    assert!(after.indicator_constraints().is_empty());
    // Indicator 20 promoted to regular constraint x4 - 5 <= 0.
    assert!(after.constraints().len() == 2);
}

proptest! {
    #[test]
    fn rational_one_hot_reification_soundness_and_infeasibility_honesty(
        // 4 binary variables (1..=4), with random narrowed bounds and optional fixed values.
        bound_modes in prop::array::uniform4(0u8..3), // 0:[0,1], 1:[0,0], 2:[1,1]
        fixed_modes in prop::array::uniform4(0u8..3), // 0:unfixed, 1:0, 2:1
        // 2 rows with random subset of variables, scale, and constant.
        row1_mask in 1u8..16,
        row1_scale in prop::sample::select(vec![-3i64, -1, 1, 2]),
        row1_const in -3i64..=2,
        row2_mask in 1u8..16,
        row2_scale in prop::sample::select(vec![-2i64, 1, 3]),
        row2_const in -3i64..=2,
        obj_coeffs in prop::array::uniform4(-2i64..=2),
    ) {
        let mut dvs = OrderedMap::new();
        let mut fixed = OrderedMap::new();
        for i in 0..4usize {
            let vid = VariableID::new((i + 1) as u64);
            let b = match bound_modes[i] {
                0 => Bound::of_binary(),
                1 => Bound::zero(),
                _ => Bound::one(),
            };
            let dv = DecisionVariable::new(Kind::Binary, b, &Tolerance::exact()).unwrap();
            if fixed_modes[i] > 0 {
                let fval = if fixed_modes[i] == 1 { rat(0, 1) } else { rat(1, 1) };
                if dv.check_value_consistency(&fval, &Tolerance::exact()) {
                    fixed.insert(vid, fval);
                }
            }
            dvs.insert(vid, dv);
        }

        let build_row = |mask: u8, scale: i64, constant: i64| -> (OrderedSet<VariableID>, Constraint<BigRational>) {
            let mut members = OrderedSet::new();
            let mut terms = Vec::new();
            for i in 0..4usize {
                if (mask & (1 << i)) != 0 {
                    let vid = (i + 1) as u64;
                    members.insert(VariableID::new(vid));
                    terms.push((vid, rat(scale, 1)));
                }
            }
            let raw = make_linear(&terms, rat(constant, 1));
            let subst = raw.partial_evaluate(&fixed).unwrap();
            (members, Constraint::equal_to_zero(subst))
        };

        let (m1, c1) = build_row(row1_mask, row1_scale, row1_const);
        let (m2, c2) = build_row(row2_mask, row2_scale, row2_const);
        let mut cons = OrderedMap::new();
        cons.insert(ConstraintID::new(10), c1);
        cons.insert(ConstraintID::new(11), c2);

        let mut obj_terms = Vec::new();
        for (i, &c) in obj_coeffs.iter().enumerate() {
            if c != 0 {
                obj_terms.push(((i + 1) as u64, rat(c, 1)));
            }
        }
        let obj = make_linear(&obj_terms, rat(0, 1)).partial_evaluate(&fixed).unwrap();

        let inst = Instance::from_parts(
            Sense::Minimize,
            obj,
            dvs,
            fixed,
            cons,
            OrderedMap::new(),
            OrderedMap::new(),
            None,
        ).unwrap();

        let mut req = OrderedMap::new();
        req.insert(ConstraintID::new(10), m1.clone());
        req.insert(ConstraintID::new(11), m2.clone());

        // Enumerate all 16 binary assignments.
        let mut feasible_before = Vec::new();
        for bits in 0u8..16 {
            let mut assign = OrderedMap::new();
            for i in 0..4usize {
                let v = if (bits & (1 << i)) != 0 { rat(1, 1) } else { rat(0, 1) };
                assign.insert(VariableID::new((i + 1) as u64), v);
            }
            if exact_feasible(&inst, &assign) {
                let obj_val = inst.objective().evaluate(&assign).unwrap();
                feasible_before.push((bits, assign, obj_val));
            }
        }

        match inst.clone().reify_and_promote_one_hot(&req, &Tolerance::exact()) {
            Ok((after, report)) => {
                // Theorem (c): per-request Infeasible implies no feasible solution.
                for cid in [ConstraintID::new(10), ConstraintID::new(11)] {
                    if matches!(report.get(cid), Some(ReifiedPromotion::Infeasible(_))) {
                        prop_assert!(feasible_before.is_empty());
                    }
                    if matches!(report.get(cid), Some(ReifiedPromotion::Determined)) {
                        let members = if cid == ConstraintID::new(10) { &m1 } else { &m2 };
                        let mut it = members.iter();
                        while let Some(v) = it.next() {
                            prop_assert!(after.fixed_values().contains_key(v));
                        }
                    }
                }
                // Theorem (a): exact feasible set and objective preservation.
                for bits in 0u8..16 {
                    let mut assign = OrderedMap::new();
                    for i in 0..4usize {
                        let v = if (bits & (1 << i)) != 0 { rat(1, 1) } else { rat(0, 1) };
                        assign.insert(VariableID::new((i + 1) as u64), v);
                    }
                    let bef = exact_feasible(&inst, &assign);
                    let aft = exact_feasible(&after, &assign);
                    prop_assert_eq!(bef, aft);
                    if bef {
                        prop_assert_eq!(
                            inst.objective().evaluate(&assign).unwrap(),
                            after.objective().evaluate(&assign).unwrap()
                        );
                    }
                }
            }
            Err(ReifyBatchError::Infeasible(_)) => {
                // Theorem (c): outer Infeasible implies no feasible solution.
                prop_assert!(feasible_before.is_empty());
            }
            Err(ReifyBatchError::Operational(e)) => {
                prop_assert!(false, "unexpected operational error on exact rational: {e:?}");
            }
        }
    }
}
