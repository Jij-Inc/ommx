use num::BigRational;
use ommx_core::*;

fn rat(value: i64) -> BigRational {
    BigRational::from_integer(value.into())
}

fn linear(terms: &[(u64, i64)], constant: i64) -> Linear<BigRational> {
    let mut coefficients = OrderedMap::new();
    for &(variable, coefficient) in terms {
        coefficients.insert(
            VariableID::new(variable),
            Coefficient::try_new(rat(coefficient)).unwrap(),
        );
    }
    Linear::from_terms_and_constant(coefficients, rat(constant)).unwrap()
}

#[test]
fn one_hot_candidate_matches_scaled_equality() {
    let mut variables = OrderedMap::new();
    variables.insert(VariableID::new(0), DecisionVariable::binary());
    variables.insert(VariableID::new(1), DecisionVariable::binary());
    let mut rows = OrderedMap::new();
    rows.insert(
        ConstraintID::new(0),
        Constraint::new(Equality::EqualToZero, linear(&[(0, -2), (1, -2)], 2)),
    );
    rows.insert(
        ConstraintID::new(1),
        Constraint::new(Equality::EqualToZero, linear(&[(0, -2), (1, -2)], 1)),
    );
    let instance = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        variables,
        rows,
        OrderedMap::new(),
    )
    .unwrap();
    let candidate = build_one_hot_promotion_candidate(&instance, ConstraintID::new(0)).unwrap();
    assert_eq!(candidate.variables().len(), 2);
    for x in 0..=1 {
        for y in 0..=1 {
            assert_eq!(
                -2 * x - 2 * y + 2 == 0,
                [x, y].into_iter().filter(|&v| v == 1).count() == 1
            );
        }
    }
    assert!(matches!(
        build_one_hot_promotion_candidate(&instance, ConstraintID::new(1)),
        Err(OneHotPromotionError::UnexpectedConstant { .. })
    ));
}

#[test]
fn sos1_candidate_preserves_integer_projection_and_canonical_lift() {
    let mut variables = OrderedMap::new();
    variables.insert(
        VariableID::new(0),
        DecisionVariable::integer(Bound::new(Some(rat(-3)), Some(rat(4))).unwrap()),
    );
    variables.insert(VariableID::new(1), DecisionVariable::binary());
    variables.insert(VariableID::new(10), DecisionVariable::binary());
    let mut rows = OrderedMap::new();
    rows.insert(
        ConstraintID::new(0),
        Constraint::new(
            Equality::LessThanOrEqualToZero,
            linear(&[(1, 1), (10, 1)], -1),
        ),
    );
    rows.insert(
        ConstraintID::new(1),
        Constraint::new(
            Equality::LessThanOrEqualToZero,
            linear(&[(0, 2), (10, -3)], 0),
        ),
    );
    rows.insert(
        ConstraintID::new(2),
        Constraint::new(
            Equality::LessThanOrEqualToZero,
            linear(&[(0, -2), (10, -5)], 0),
        ),
    );
    let instance = Instance::new(
        Sense::Minimize,
        Linear::zero(),
        variables,
        rows,
        OrderedMap::new(),
    )
    .unwrap();
    let mut claims = OrderedMap::new();
    claims.insert(
        VariableID::new(0),
        Sos1BigMSelectorClaim::Fresh {
            selector: VariableID::new(10),
            upper_link: Some(ConstraintID::new(1)),
            lower_link: Some(ConstraintID::new(2)),
        },
    );
    claims.insert(VariableID::new(1), Sos1BigMSelectorClaim::Reused);
    let candidate = build_sos1_candidate(&instance, ConstraintID::new(0), &claims).unwrap();
    let bound = candidate.tightened_bounds.get(VariableID::new(0)).unwrap();
    assert_eq!(bound, &Bound::new(Some(rat(-2)), Some(rat(1))).unwrap());
    assert_eq!(
        candidate.fresh_selectors.get(VariableID::new(0)),
        Some(&VariableID::new(10))
    );
    assert_eq!(candidate.relaxed_constraint_ids.len(), 3);
    assert_eq!(candidate.sos1_constraint.variables().len(), 2);
    for x in -3..=4 {
        for b in 0..=1 {
            let promoted = (-2..=1).contains(&x) && (x == 0 || b == 0);
            let source =
                |selector| b + selector <= 1 && 2 * x <= 3 * selector && -2 * x <= 5 * selector;
            assert_eq!(promoted, (0..=1).any(source));
            if promoted {
                assert!(source(i64::from(x != 0)));
            }
        }
    }
}
