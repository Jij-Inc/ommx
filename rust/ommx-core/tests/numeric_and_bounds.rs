use num::BigRational;
use ommx_core::{
    Bound, BoundError, Coefficient, CoefficientError, ConstraintID, IdKey, IndicatorConstraintID,
    OrderedMap, OrderedSet, Scalar, Tolerance, ToleranceError, VariableID,
};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

fn rat(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

fn arb_rational() -> impl Strategy<Value = BigRational> {
    (-1000i64..=1000i64, 1i64..=50i64).prop_map(|(n, d)| rat(n, d))
}

fn arb_rational_bound() -> impl Strategy<Value = Bound<BigRational>> {
    (
        prop::option::of(arb_rational()),
        prop::option::of(arb_rational()),
    )
        .prop_map(|(a, b)| match (a, b) {
            (Some(x), Some(y)) => {
                if x <= y {
                    Bound::new(Some(x), Some(y)).unwrap()
                } else {
                    Bound::new(Some(y), Some(x)).unwrap()
                }
            }
            (l, u) => Bound::new(l, u).unwrap(),
        })
}

fn sample_in_bound(b: &Bound<BigRational>) -> impl Strategy<Value = BigRational> {
    match (b.lower().cloned(), b.upper().cloned()) {
        (None, None) => arb_rational().boxed(),
        (Some(l), None) => (0i64..=500i64, 1i64..=20i64)
            .prop_map(move |(n, d)| &l + rat(n, d))
            .boxed(),
        (None, Some(u)) => (0i64..=500i64, 1i64..=20i64)
            .prop_map(move |(n, d)| &u - rat(n, d))
            .boxed(),
        (Some(l), Some(u)) => (0i64..=100i64)
            .prop_map(move |t| &l + (&u - &l) * rat(t, 100))
            .boxed(),
    }
}

#[test]
fn scalar_basic_laws_f64_f32_and_rational() {
    fn check_ring<N: Scalar>(a: N, b: N) {
        assert!(N::zero().is_zero());
        assert!(N::zero().is_finite());
        assert!(!N::one().is_zero());
        assert!(N::one().is_finite());
        assert!(a.add_ref(&N::zero()).eq_ref(&a));
        assert!(a.mul_ref(&N::one()).eq_ref(&a));
        assert!(a.sub_ref(&a).is_zero());
        assert!(a.add_ref(&a.neg_ref()).is_zero());
        assert!(a.mul_ref(&b).eq_ref(&b.mul_ref(&a)));
        assert!(N::zero().le_ref(&a.abs_ref()));
    }

    check_ring(3.5_f64, -2.25_f64);
    check_ring(3.5_f32, -2.25_f32);
    check_ring(rat(7, 3), rat(-5, 11));
}

#[test]
fn tolerance_validation_and_f64_edge_cases() {
    assert_eq!(Tolerance::<f64>::exact().eps(), &0.0_f64);
    assert_eq!(Tolerance::new(0.0_f64).unwrap().eps(), &0.0_f64);
    assert_eq!(Tolerance::new(-1e-9_f64), Err(ToleranceError::Negative));
    assert_eq!(Tolerance::new(f64::NAN), Err(ToleranceError::NonFinite));
    assert_eq!(
        Tolerance::new(f64::INFINITY),
        Err(ToleranceError::NonFinite)
    );
    assert_eq!(
        Tolerance::new(f64::NEG_INFINITY),
        Err(ToleranceError::NonFinite)
    );

    assert_eq!(
        Tolerance::new_positive(0.0_f64),
        Err(ToleranceError::NonPositive)
    );
    assert_eq!(
        Tolerance::new_positive(-1.0_f64),
        Err(ToleranceError::NonPositive)
    );
    assert_eq!(
        Tolerance::new_positive(f64::NAN),
        Err(ToleranceError::NonFinite)
    );
    assert_eq!(
        Tolerance::new_positive(f64::INFINITY),
        Err(ToleranceError::NonFinite)
    );

    let tol = Tolerance::new_positive(0.125_f64).unwrap();
    // Inclusive boundary
    assert!(tol.approx_eq(&1.0, &1.125));
    assert!(tol.approx_eq(&1.125, &1.0));
    assert!(!tol.approx_eq(&1.0, &1.1250000000000002));

    assert!(tol.approx_is_zero(&0.125));
    assert!(tol.approx_is_zero(&-0.125));
    assert!(!tol.approx_is_zero(&0.12500000000000003));

    assert!(tol.approx_le(&1.125, &1.0));
    assert!(tol.approx_le(&0.5, &1.0));
    assert!(!tol.approx_le(&1.1250000000000002, &1.0));

    // Non-finite operands and overflowing difference always return false
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!tol.approx_eq(&v, &v));
        assert!(!tol.approx_eq(&v, &0.0));
        assert!(!tol.approx_eq(&0.0, &v));
        assert!(!tol.approx_is_zero(&v));
        assert!(!tol.approx_le(&v, &v));
        assert!(!tol.approx_le(&v, &0.0));
        assert!(!tol.approx_le(&0.0, &v));
    }
    assert!(!tol.approx_eq(&f64::MAX, &-f64::MAX));
    assert!(tol.approx_le(&-f64::MAX, &f64::MAX));
    assert!(!tol.approx_le(&f64::MAX, &-f64::MAX));
}

#[test]
fn tolerance_exact_rational() {
    let exact = Tolerance::<BigRational>::exact();
    assert_eq!(exact.eps(), &rat(0, 1));
    assert!(exact.approx_is_zero(&rat(0, 1)));
    assert!(!exact.approx_is_zero(&rat(1, 1_000_000_000)));
    assert!(exact.approx_eq(&rat(2, 6), &rat(1, 3)));
    assert!(!exact.approx_eq(&rat(1, 3), &rat(1, 4)));
    assert!(exact.approx_le(&rat(1, 4), &rat(1, 3)));
    assert!(exact.approx_le(&rat(1, 3), &rat(1, 3)));
    assert!(!exact.approx_le(&rat(1, 3), &rat(1, 4)));
}

#[test]
fn coefficient_f64_invariants_and_arithmetic() {
    assert_eq!(Coefficient::try_new(0.0_f64), Err(CoefficientError::Zero));
    assert_eq!(Coefficient::try_new(-0.0_f64), Err(CoefficientError::Zero));
    assert_eq!(
        Coefficient::try_new(f64::NAN),
        Err(CoefficientError::NonFinite)
    );
    assert_eq!(
        Coefficient::try_new(f64::INFINITY),
        Err(CoefficientError::NonFinite)
    );
    assert_eq!(
        Coefficient::try_new(f64::NEG_INFINITY),
        Err(CoefficientError::NonFinite)
    );

    // Subnormal values are accepted as finite and non-zero
    let tiny = Coefficient::try_new(f64::from_bits(1)).unwrap();
    let min_pos = Coefficient::try_new(f64::MIN_POSITIVE).unwrap();
    assert_eq!(tiny.value(), &f64::from_bits(1));
    assert_eq!(min_pos.value(), &f64::MIN_POSITIVE);

    // Underflow to zero returns Ok(None)
    assert_eq!(tiny.mul_ref(&tiny), Ok(None));

    // Exact cancellation returns Ok(None)
    let one = Coefficient::<f64>::one();
    let neg_one = one.neg_ref();
    assert_eq!(one.add_ref(&neg_one), Ok(None));
    assert_eq!(one.clone() + neg_one.clone(), Ok(None));
    assert_eq!(one.clone() - one.clone(), Ok(None));
    assert_eq!((-one).into_inner(), -1.0);

    // Overflow returns Err(NonFinite)
    let huge = Coefficient::try_new(f64::MAX).unwrap();
    assert_eq!(huge.add_ref(&huge), Err(CoefficientError::NonFinite));
    assert_eq!(huge.mul_ref(&huge), Err(CoefficientError::NonFinite));
}

#[test]
fn coefficient_rational_invariants_and_arithmetic() {
    assert_eq!(Coefficient::try_new(rat(0, 1)), Err(CoefficientError::Zero));
    let a = Coefficient::try_new(rat(2, 3)).unwrap();
    let b = Coefficient::try_new(rat(-2, 3)).unwrap();
    assert_eq!(a.add_ref(&b), Ok(None));
    assert_eq!(a.sub_ref(&a), Ok(None));
    assert_eq!(b.abs_ref(), a);
    assert_eq!(
        (a.clone() * b.clone()).unwrap().unwrap().into_inner(),
        rat(-4, 9)
    );
}

#[test]
fn bound_f64_validation_contains_and_overflow() {
    assert_eq!(
        Bound::new(Some(f64::NAN), None),
        Err(BoundError::NonFiniteEndpoint)
    );
    assert_eq!(
        Bound::new(None, Some(f64::INFINITY)),
        Err(BoundError::NonFiniteEndpoint)
    );
    assert_eq!(
        Bound::new(Some(f64::NEG_INFINITY), Some(1.0)),
        Err(BoundError::NonFiniteEndpoint)
    );
    assert_eq!(
        Bound::new(Some(2.0), Some(1.0)),
        Err(BoundError::UpperSmallerThanLower)
    );
    assert_eq!(Bound::point(f64::NAN), Err(BoundError::NonFiniteEndpoint));

    let b = Bound::new(Some(1.0_f64), Some(3.0_f64)).unwrap();
    assert!(b.is_finite());
    assert!(!Bound::<f64>::unbounded().is_finite());
    assert_eq!(
        Bound::<f64>::of_binary(),
        Bound::new(Some(0.0), Some(1.0)).unwrap()
    );

    let tol = Tolerance::new_positive(0.125_f64).unwrap();
    assert!(b.contains(&1.0, &tol));
    assert!(b.contains(&0.875, &tol));
    assert!(b.contains(&3.125, &tol));
    assert!(!b.contains(&0.874, &tol));
    assert!(!b.contains(&3.126, &tol));
    assert!(!b.contains(&f64::NAN, &tol));
    assert!(!b.contains(&f64::INFINITY, &tol));

    // Wide interval [-f64::MAX, f64::MAX] must contain f64::MAX without subtraction overflow
    let wide = Bound::new(Some(-f64::MAX), Some(f64::MAX)).unwrap();
    assert!(wide.contains(&f64::MAX, &tol));
    assert!(wide.contains(&-f64::MAX, &tol));

    // Extreme out-of-bounds value is still rejected
    let hi = Bound::new(Some(f64::MAX), None).unwrap();
    assert!(!hi.contains(&-f64::MAX, &tol));

    // Minkowski sum & scale overflow detection
    let max_pt = Bound::point(f64::MAX).unwrap();
    assert_eq!(max_pt.add_ref(&max_pt), Err(BoundError::NonFiniteEndpoint));
    assert_eq!(max_pt.scale_ref(&2.0), Err(BoundError::NonFiniteEndpoint));
    assert_eq!(b.scale_ref(&f64::NAN), Err(BoundError::NonFiniteEndpoint));
    assert_eq!(
        b.scale_ref(&f64::INFINITY),
        Err(BoundError::NonFiniteEndpoint)
    );

    // Zero scale collapses unbounded interval to [0, 0]
    assert_eq!(
        Bound::<f64>::unbounded().scale_ref(&0.0).unwrap(),
        Bound::zero()
    );

    // Negative scale flips endpoints and unboundedness
    let lb = Bound::new(Some(2.0_f64), None).unwrap();
    assert_eq!(
        lb.scale_ref(&-3.0).unwrap(),
        Bound::new(None, Some(-6.0)).unwrap()
    );
}

#[test]
fn id_keys_roundtrip() {
    let v = VariableID::from(42);
    assert_eq!(v.raw_id(), 42);
    assert_eq!(u64::from(v), 42);
    assert_eq!(v.into_inner(), 42);

    let c = ConstraintID::new(7);
    assert_eq!(c.raw_id(), 7);
    assert_eq!(u64::from(c), 7);

    let ic = IndicatorConstraintID::new(99);
    assert_eq!(ic.raw_id(), 99);
    assert_eq!(u64::from(ic), 99);
}

proptest! {
    #[test]
    fn rational_bound_add_is_sound(
        (b1, x1) in arb_rational_bound().prop_flat_map(|b| (Just(b.clone()), sample_in_bound(&b))),
        (b2, x2) in arb_rational_bound().prop_flat_map(|b| (Just(b.clone()), sample_in_bound(&b))),
    ) {
        let exact = Tolerance::<BigRational>::exact();
        prop_assert!(b1.contains(&x1, &exact));
        prop_assert!(b2.contains(&x2, &exact));
        let sum_bound = b1.add_ref(&b2).unwrap();
        prop_assert!(sum_bound.contains(&(&x1 + &x2), &exact));
    }

    #[test]
    fn rational_bound_scale_is_sound(
        (b, x) in arb_rational_bound().prop_flat_map(|b| (Just(b.clone()), sample_in_bound(&b))),
        s in arb_rational(),
    ) {
        let exact = Tolerance::<BigRational>::exact();
        prop_assert!(b.contains(&x, &exact));
        let scaled = b.scale_ref(&s).unwrap();
        prop_assert!(scaled.contains(&(&s * &x), &exact));
    }

    #[test]
    fn rational_coefficient_arithmetic_matches_exact_rat(
        a in arb_rational(),
        b in arb_rational(),
    ) {
        if a.is_zero() {
            prop_assert_eq!(Coefficient::try_new(a), Err(CoefficientError::Zero));
        } else if !b.is_zero() {
            let ca = Coefficient::try_new(a.clone()).unwrap();
            let cb = Coefficient::try_new(b.clone()).unwrap();
            let sum = &a + &b;
            match ca.add_ref(&cb).unwrap() {
                None => prop_assert!(sum.is_zero()),
                Some(c) => prop_assert_eq!(c.value(), &sum),
            }
            let diff = &a - &b;
            match ca.sub_ref(&cb).unwrap() {
                None => prop_assert!(diff.is_zero()),
                Some(c) => prop_assert_eq!(c.value(), &diff),
            }
            let prod = &a * &b;
            let cprod = ca.mul_ref(&cb).unwrap().unwrap();
            prop_assert_eq!(cprod.value(), &prod);
        }
    }

    #[test]
    fn ordered_map_matches_btreemap(
        ops in prop::collection::vec((0u64..20, 0u8..3, -100i32..=100), 0..80)
    ) {
        let mut map: OrderedMap<VariableID, i32> = OrderedMap::new();
        let mut oracle: BTreeMap<VariableID, i32> = BTreeMap::new();

        for (raw, kind, v) in ops {
            let key = VariableID::new(raw);
            match kind {
                0 => {
                    prop_assert_eq!(map.insert(key, v), oracle.insert(key, v));
                }
                1 => {
                    prop_assert_eq!(map.remove(key), oracle.remove(&key));
                }
                _ => {
                    let got_mut = map.get_mut(key).map(|slot| {
                        let old = *slot;
                        *slot = v;
                        old
                    });
                    let oracle_mut = oracle.get_mut(&key).map(|slot| {
                        let old = *slot;
                        *slot = v;
                        old
                    });
                    prop_assert_eq!(got_mut, oracle_mut);
                }
            }

            prop_assert_eq!(map.len(), oracle.len());
            prop_assert_eq!(map.is_empty(), oracle.is_empty());
            prop_assert_eq!(map.last_key(), oracle.keys().next_back().copied());

            let expected_keys: Vec<VariableID> = oracle.keys().copied().collect();
            prop_assert_eq!(map.keys(), expected_keys);

            let mut iter_entries = Vec::new();
            let mut it = map.iter();
            while let Some((k, val)) = it.next() {
                iter_entries.push((k, *val));
            }
            for w in iter_entries.windows(2) {
                prop_assert!(w[0].0.raw_id() < w[1].0.raw_id());
            }
            let expected: Vec<(VariableID, i32)> = oracle.iter().map(|(&k, &val)| (k, val)).collect();
            prop_assert_eq!(iter_entries, expected);

            for probe in 0u64..20 {
                let pk = VariableID::new(probe);
                prop_assert_eq!(map.get(pk), oracle.get(&pk));
                prop_assert_eq!(map.contains_key(pk), oracle.contains_key(&pk));
            }
        }
    }

    #[test]
    fn ordered_set_matches_btreeset(
        ops in prop::collection::vec((0u64..20, any::<bool>()), 0..80)
    ) {
        let mut set: OrderedSet<VariableID> = OrderedSet::new();
        let mut oracle: BTreeSet<VariableID> = BTreeSet::new();

        for (raw, is_insert) in ops {
            let key = VariableID::new(raw);
            if is_insert {
                prop_assert_eq!(set.insert(key), oracle.insert(key));
            } else {
                prop_assert_eq!(set.remove(key), oracle.remove(&key));
            }

            prop_assert_eq!(set.len(), oracle.len());
            prop_assert_eq!(set.is_empty(), oracle.is_empty());
            prop_assert_eq!(set.last(), oracle.iter().next_back().copied());

            let mut iter_keys = Vec::new();
            let mut it = set.iter();
            while let Some(k) = it.next() {
                iter_keys.push(k);
            }
            for w in iter_keys.windows(2) {
                prop_assert!(w[0].raw_id() < w[1].raw_id());
            }
            let expected: Vec<VariableID> = oracle.iter().copied().collect();
            prop_assert_eq!(iter_keys, expected);

            for probe in 0u64..20 {
                let pk = VariableID::new(probe);
                prop_assert_eq!(set.contains(pk), oracle.contains(&pk));
            }
        }
    }
}

fn ref_f64_div_outward_upper(a: f64, b: f64, floor_to_int: bool) -> Option<f64> {
    use num::ToPrimitive;
    if !a.is_finite() || !b.is_finite() || b <= 0.0 {
        return None;
    }
    if a == 0.0 {
        return Some(0.0);
    }
    let num = BigRational::from_float(a)?;
    let den = BigRational::from_float(b)?;
    let mut endpoint = num / den;
    if floor_to_int {
        endpoint = endpoint.floor();
    }
    let mut outward = endpoint.to_f64().filter(|v| v.is_finite())?;
    if !floor_to_int && a > 0.0 && outward <= 0.0 {
        return None;
    }
    if BigRational::from_float(outward)? < endpoint {
        outward = outward.next_up();
        if !outward.is_finite() {
            return None;
        }
    }
    Some(if outward == 0.0 { 0.0 } else { outward })
}

fn ref_f64_product_le(a: f64, b: f64, c: f64) -> bool {
    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return false;
    }
    let (Some(ra), Some(rb), Some(rc)) = (
        BigRational::from_float(a),
        BigRational::from_float(b),
        BigRational::from_float(c),
    ) else {
        return false;
    };
    ra * rb <= rc
}

#[test]
fn f64_fast_paths_match_bigrational_on_extremes_and_ulp_boundaries() {
    let specials = [
        0.0_f64,
        -0.0,
        1.0,
        -1.0,
        3.0,
        -3.0,
        4.0,
        -4.0,
        7.0,
        0.1,
        0.3,
        1.0 / 3.0,
        1.0 + f64::EPSILON,
        1.0 - f64::EPSILON / 2.0,
        1.0e-290,
        -1.0e-290,
        1.0e-290_f64.next_down(),
        f64::MIN_POSITIVE,
        -f64::MIN_POSITIVE,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MAX,
        -f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ];
    for &a in &specials {
        for &b in &specials {
            for floor_to_int in [false, true] {
                let got = a.div_outward_upper(&b, floor_to_int);
                let exp = ref_f64_div_outward_upper(a, b, floor_to_int);
                assert_eq!(
                    got.map(f64::to_bits),
                    exp.map(f64::to_bits),
                    "div_outward_upper({a:?}, {b:?}, {floor_to_int}) mismatch: got={got:?} exp={exp:?}"
                );
            }
            let p = a * b;
            for c in [p, p.next_down(), p.next_up(), 0.0, -0.0, 1.0, -1.0] {
                assert_eq!(
                    a.product_le(&b, &c),
                    ref_f64_product_le(a, b, c),
                    "product_le({a:?}, {b:?}, {c:?}) mismatch"
                );
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn f64_div_outward_upper_and_product_le_match_bigrational(
        a in prop::num::f64::ANY,
        b in prop::num::f64::ANY,
        c_delta in -2i8..=2,
        floor_to_int in any::<bool>(),
    ) {
        let got_div = a.div_outward_upper(&b, floor_to_int);
        let exp_div = ref_f64_div_outward_upper(a, b, floor_to_int);
        prop_assert_eq!(got_div.map(f64::to_bits), exp_div.map(f64::to_bits));

        let mut c = a * b;
        if c.is_finite() {
            if c_delta < 0 {
                for _ in 0..(-c_delta) {
                    c = c.next_down();
                }
            } else {
                for _ in 0..c_delta {
                    c = c.next_up();
                }
            }
        }
        prop_assert_eq!(a.product_le(&b, &c), ref_f64_product_le(a, b, c));
    }
}
