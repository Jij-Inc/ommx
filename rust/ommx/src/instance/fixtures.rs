//! Fixtures shared by evaluation, partial evaluation and propagation tests.
use crate::{
    coeff, constraint::InactiveConstraintMetadata, linear, Constraint, ConstraintID, Function,
    Instance, Sense, VariableID,
};
use std::collections::BTreeMap;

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
