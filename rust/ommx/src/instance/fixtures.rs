//! Fixtures shared by evaluation, partial evaluation and propagation tests.
use crate::{
    coeff, constraint::InactiveConstraintMetadata, linear, Constraint, ConstraintID,
    DecisionVariable, Function, Instance, OneHotConstraint, Sense, Sos1Constraint, VariableID,
};
use std::collections::BTreeMap;

// x0 = 1 forces x1 = 0 via SOS1, then x2 = 1 via OneHot. These are exact
// implications for canonical binary values at atol < 1/2. The regular row
// x2 = 0 (or x2 <= 0) can therefore contradict even a single supplied fixing.
pub fn binary_chain(equality: bool) -> Instance {
    let x2 = linear!(2).into();
    let row = if equality {
        Constraint::equal_to_zero(x2)
    } else {
        Constraint::less_than_or_equal_to_zero(x2)
    };
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(crate::Function::Zero)
        .decision_variables(
            (0..3)
                .map(|i| (i.into(), DecisionVariable::binary()))
                .collect(),
        )
        .active_constraints(BTreeMap::from([(9.into(), row)]))
        .active_sos1_constraints(BTreeMap::from([(
            7.into(),
            Sos1Constraint::new([0.into(), 1.into()].into()).unwrap(),
        )]))
        .active_one_hot_constraints(BTreeMap::from([(
            8.into(),
            OneHotConstraint::new([1.into(), 2.into()].into()).unwrap(),
        )]))
        .build()
        .unwrap()
}

pub fn state_canonicalization_instance() -> Instance {
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::binary()),
            (VariableID::from(2), crate::DecisionVariable::integer()),
            (VariableID::from(3), crate::DecisionVariable::semi_integer()),
            (VariableID::from(4), crate::DecisionVariable::continuous()),
            (
                VariableID::from(5),
                crate::DecisionVariable::semi_continuous(),
            ),
        ]))
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap()
}

pub fn fixed_and_dependent_canonicalization_instance() -> Instance {
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(BTreeMap::from([
            (VariableID::from(1), crate::DecisionVariable::integer()),
            (VariableID::from(10), crate::DecisionVariable::integer()),
            (VariableID::from(11), crate::DecisionVariable::continuous()),
            (VariableID::from(20), crate::DecisionVariable::continuous()),
            (VariableID::from(30), crate::DecisionVariable::continuous()),
            (VariableID::from(40), crate::DecisionVariable::integer()),
        ]))
        .fixed_decision_variable_values(BTreeMap::from([
            (VariableID::from(20), 4.0),
            (VariableID::from(40), 5.0 + 5e-7),
        ]))
        .decision_variable_dependency(crate::assign! {
            10 <- coeff!(2.0 + 5e-7) * linear!(1),
            11 <- coeff!(1_000_000.0) * linear!(10),
            30 <- coeff!(2.0) * linear!(20)
        })
        .active_constraints(BTreeMap::new())
        .build()
        .unwrap()
}

pub fn dependent_instance_y_eq_2x() -> Instance {
    let decision_variables = BTreeMap::from([
        (VariableID::from(1), crate::DecisionVariable::continuous()),
        (VariableID::from(10), crate::DecisionVariable::continuous()),
    ]);
    let inactive_metadata = InactiveConstraintMetadata {
        skip_feasibility_check: false,
        reason: "test".to_string(),
        parameters: Default::default(),
    };
    Instance::builder()
        .sense(Sense::Minimize)
        .objective(Function::from(linear!(1)))
        .decision_variables(decision_variables)
        .active_constraints(BTreeMap::new())
        .inactive_constraints(BTreeMap::from([(
            ConstraintID::from(1),
            (
                Constraint::equal_to_zero(Function::from(linear!(1))),
                inactive_metadata,
            ),
        )]))
        .decision_variable_dependency(crate::assign! {
            10 <- coeff!(2.0) * linear!(1)
        })
        .build()
        .unwrap()
}
