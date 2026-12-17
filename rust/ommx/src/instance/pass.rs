use super::*;
use crate::ATol;
use anyhow::Result;

fn normalize_activation_error<ID: std::fmt::Debug>(
    kind: &'static str,
    id: ID,
    error: crate::Error,
) -> crate::Error {
    let coefficient_error = error.is::<crate::CoefficientError>()
        || matches!(
            error.downcast_ref::<crate::SubstitutionError>(),
            Some(crate::SubstitutionError::Coefficient(_))
        );
    if !coefficient_error {
        return error;
    }

    // Activation applies table-owned dependencies and fixed values. Coefficient
    // arithmetic here is an Instance implementation detail, not a signal that
    // the caller can recover from by changing the constraint ID.
    crate::error!(
        { kind, id = ?id, cause = %error },
        "failed to normalize inactive {kind} {id:?} for activation: {error:#}",
    )
}

macro_rules! impl_constraint_role {
    ($host:ty) => {
impl $host {
    pub fn deactivate_constraint(
        &mut self,
        id: ConstraintID,
        reason: String,
        parameters: impl IntoIterator<Item = (String, String)>,
        skip_feasibility_check: bool,
    ) -> Result<()> {
        self.constraint_collection.deactivate(
            id,
            crate::constraint::InactiveConstraintMetadata {
                reason,
                parameters: parameters.into_iter().collect(),
                skip_feasibility_check,
            },
        )?;

        Ok(())
    }

    pub fn activate_constraint(&mut self, id: ConstraintID) -> Result<()> {
        let dependency = &self.decision_variable_dependency;
        let mut constraint = self
            .constraint_collection
            .inactive()
            .get(&id)
            .ok_or_else(|| crate::error!("Inactive constraint with ID {:?} not found", id))?
            .0
            .clone();

        if !dependency.is_empty() {
            crate::substitute_acyclic(&mut constraint.stage.function, dependency)
                .map_err(|error| normalize_activation_error("constraint", id, error.into()))?;
        }
        let fixed_values = self.fixed_decision_variable_values();
        if !fixed_values.is_empty() {
            // Expanding dependencies can introduce new fixed IDs. Look up only
            // the IDs in the expanded row, even when the model has many more.
            let fixed_state: v1::State = constraint
                .required_ids()
                .into_iter()
                .filter_map(|var| {
                    fixed_values.get(&var).map(|&value| (var.into_inner(), value))
                })
                .collect();
            // Even an empty projection can trigger closed-expression folding.
            constraint
                .partial_evaluate(&fixed_state, ATol::default())
                .map_err(|error| normalize_activation_error("constraint", id, error))?;
        }
        self.constraint_collection
            .activate_row(id, constraint)?;
        Ok(())
    }

    pub fn deactivate_indicator_constraint(
        &mut self,
        id: crate::IndicatorConstraintID,
        reason: String,
        parameters: impl IntoIterator<Item = (String, String)>,
        skip_feasibility_check: bool,
    ) -> Result<()> {
        self.indicator_constraint_collection.deactivate(
            id,
            crate::constraint::InactiveConstraintMetadata {
                reason,
                parameters: parameters.into_iter().collect(),
                skip_feasibility_check,
            },
        )?;
        Ok(())
    }

    pub fn activate_indicator_constraint(&mut self, id: crate::IndicatorConstraintID) -> Result<()> {
        // Check before activating: if dependency contains the indicator variable, reject
        let mut ic = self
            .indicator_constraint_collection
            .inactive()
            .get(&id)
            .ok_or_else(
                || crate::error!({ ?id }, "Inactive indicator constraint with ID {id:?} not found"),
            )?
            .0
            .clone();
        let indicator_variable = ic.indicator_variable;

        if self
            .decision_variable_dependency
            .get(&indicator_variable)
            .is_some()
        {
            crate::bail!(
                { ?id, ?indicator_variable },
                "Cannot activate indicator constraint {id:?}: indicator variable {indicator_variable:?} has been substituted",
            );
        }

        if self
            .fixed_decision_variable_values()
            .contains_key(&indicator_variable)
        {
            crate::bail!(
                { ?id, ?indicator_variable },
                "Cannot activate indicator constraint {id:?}: indicator variable {indicator_variable:?} has been fixed",
            );
        }

        let fixed_state = self.fixed_state();
        let dependency = &self.decision_variable_dependency;
        if !dependency.is_empty() {
            crate::substitute_acyclic(&mut ic.stage.function, dependency).map_err(|error| {
                normalize_activation_error("indicator constraint", id, error.into())
            })?;
        }
        if !fixed_state.entries.is_empty() {
            ic.partial_evaluate(&fixed_state, ATol::default())
                .map_err(|error| normalize_activation_error("indicator constraint", id, error))?;
        }
        self.indicator_constraint_collection
            .activate_row(id, ic)?;
        Ok(())
    }


    /// Retain a structural constraint without imposing it on the solver.
    pub fn deactivate_one_hot_constraint(&mut self, id: crate::OneHotConstraintID, reason: String, parameters: impl IntoIterator<Item=(String,String)>, skip_feasibility_check: bool) -> Result<()> {
        self.one_hot_constraint_collection.deactivate(id, crate::InactiveConstraintMetadata { reason, parameters: parameters.into_iter().collect(), skip_feasibility_check })
    }

    /// Activate a retained structural constraint against the current variables.
    /// Fixed or substituted members require a different formulation and are rejected atomically.
    pub fn activate_one_hot_constraint(&mut self, id: crate::OneHotConstraintID) -> Result<()> {
        let row = self.one_hot_constraint_collection.inactive().get(&id)
            .ok_or_else(|| crate::error!("Inactive one_hot constraint {id:?} not found"))?.0.clone();
        for variable in &row.variables {
            if self.decision_variable_dependency.get(variable).is_some() || self.fixed_decision_variable_values().contains_key(variable) {
                crate::bail!("Cannot activate one_hot constraint {id:?}: member {variable:?} has been fixed or substituted");
            }
        }
        self.one_hot_constraint_collection.activate_row(id, row)?;
        Ok(())
    }

    /// Retain a structural constraint without imposing it on the solver.
    pub fn deactivate_sos1_constraint(&mut self, id: crate::Sos1ConstraintID, reason: String, parameters: impl IntoIterator<Item=(String,String)>, skip_feasibility_check: bool) -> Result<()> {
        self.sos1_constraint_collection.deactivate(id, crate::InactiveConstraintMetadata { reason, parameters: parameters.into_iter().collect(), skip_feasibility_check })
    }

    /// Activate a retained structural constraint against the current variables.
    /// Fixed or substituted members require a different formulation and are rejected atomically.
    pub fn activate_sos1_constraint(&mut self, id: crate::Sos1ConstraintID) -> Result<()> {
        let row = self.sos1_constraint_collection.inactive().get(&id)
            .ok_or_else(|| crate::error!("Inactive sos1 constraint {id:?} not found"))?.0.clone();
        for variable in &row.variables {
            if self.decision_variable_dependency.get(variable).is_some() || self.fixed_decision_variable_values().contains_key(variable) {
                crate::bail!("Cannot activate sos1 constraint {id:?}: member {variable:?} has been fixed or substituted");
            }
        }
        self.sos1_constraint_collection.activate_row(id, row)?;
        Ok(())
    }

    /// Change the default check policy of an inactive constraint, preserving its reason and context.
    pub fn set_constraint_skip_feasibility_check(&mut self, id: crate::ConstraintID, skip: bool) -> Result<()> {
        self.constraint_collection.set_skip_feasibility_check(id, skip)
    }

    /// Change the default check policy of an inactive constraint, preserving its reason and context.
    pub fn set_indicator_constraint_skip_feasibility_check(&mut self, id: crate::IndicatorConstraintID, skip: bool) -> Result<()> {
        self.indicator_constraint_collection.set_skip_feasibility_check(id, skip)
    }

    /// Change the default check policy of an inactive constraint, preserving its reason and context.
    pub fn set_one_hot_constraint_skip_feasibility_check(&mut self, id: crate::OneHotConstraintID, skip: bool) -> Result<()> {
        self.one_hot_constraint_collection.set_skip_feasibility_check(id, skip)
    }

    /// Change the default check policy of an inactive constraint, preserving its reason and context.
    pub fn set_sos1_constraint_skip_feasibility_check(&mut self, id: crate::Sos1ConstraintID, skip: bool) -> Result<()> {
        self.sos1_constraint_collection.set_skip_feasibility_check(id, skip)
    }

    /// Build a State containing all table-owned fixed variable values.
    fn fixed_state(&self) -> v1::State {
        v1::State {
            entries: self
                .fixed_decision_variable_values()
                .iter()
                .map(|(id, value)| (id.into_inner(), *value))
                .collect(),
        }
    }
}

    };
}
impl_constraint_role!(Instance);
impl_constraint_role!(ParametricInstance);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{coeff, constraint::Equality, linear, DecisionVariable, Sense, Substitute};
    use std::collections::BTreeMap;

    proptest::proptest! {
        #[test]
        fn activation_matches_partial_evaluation_with_all_fixed_values(function: Function) {
            let id = ConstraintID::from(1);
            let mut variables: BTreeMap<_, _> = function
                .required_ids()
                .into_iter()
                .map(|var| (var, DecisionVariable::continuous()))
                .collect();
            // Always include a fixed value outside the generated function.
            variables.insert(VariableID::from(100), DecisionVariable::continuous());
            let state: v1::State = variables
                .keys()
                .filter(|var| var.into_inner() % 2 == 0)
                .map(|var| (var.into_inner(), var.into_inner() as f64))
                .collect();
            let mut row = Constraint::equal_to_zero(function);
            let mut instance = Instance::new(
                Sense::Minimize,
                Function::Zero,
                variables,
                BTreeMap::from([(id, row.clone())]),
            )
            .unwrap();
            instance
                .deactivate_constraint(id, "test".into(), [], true)
                .unwrap();
            instance.partial_evaluate(&state, ATol::default()).unwrap();
            let mut expected = instance.clone();
            let result = row.partial_evaluate(&state, ATol::default());
            let actual = instance.activate_constraint(id);
            match result {
                Ok(()) => {
                    actual.unwrap();
                    expected.constraint_collection.activate_row(id, row).unwrap();
                }
                Err(error) => {
                    let error = normalize_activation_error("constraint", id, error);
                    assert_eq!(actual.unwrap_err().to_string(), error.to_string());
                }
            }
            assert_eq!(instance, expected);
        }
    }

    #[test]
    fn parametric_activation_keeps_parameters_introduced_by_dependencies() {
        let id = ConstraintID::from(1);
        let row = Constraint::equal_to_zero(Function::from(linear!(3)));
        let dependency =
            crate::AcyclicAssignments::new([(3.into(), Function::from(linear!(1) + linear!(2)))])
                .unwrap();
        let mut instance = ParametricInstance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(BTreeMap::from([
                (1.into(), DecisionVariable::continuous()),
                (3.into(), DecisionVariable::continuous()),
            ]))
            .parameters(crate::ParameterTable::from_ids([2.into()].into()))
            .fixed_decision_variable_values(BTreeMap::from([(1.into(), 3.0)]))
            .decision_variable_dependency(dependency)
            .active_constraints(BTreeMap::new())
            .inactive_constraints(BTreeMap::from([(id, (row, Default::default()))]))
            .build()
            .unwrap();

        instance.activate_constraint(id).unwrap();
        assert_eq!(
            instance.active_constraints()[&id].function(),
            &Function::from(linear!(2) + coeff!(3.0)),
        );
    }

    #[test]
    fn activation_folds_closed_expressions_only_when_the_model_has_fixed_values() {
        let id = ConstraintID::from(1);
        let overflow = Function::try_from(f64::MAX).unwrap().powi(2);
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([(1.into(), DecisionVariable::continuous())]),
            BTreeMap::from([(id, Constraint::equal_to_zero(overflow))]),
        )
        .unwrap();
        instance
            .deactivate_constraint(id, "test".into(), [], true)
            .unwrap();
        instance.clone().activate_constraint(id).unwrap();

        instance
            .partial_evaluate(&v1::State::from_iter([(1, 0.0)]), ATol::default())
            .unwrap();
        let before = instance.clone();
        let error = instance.activate_constraint(id).unwrap_err();
        assert!(matches!(
            error.downcast_ref::<crate::FunctionEvaluationError>(),
            Some(crate::FunctionEvaluationError::NonFiniteResult { .. })
        ));
        assert_eq!(instance, before);
    }

    #[test]
    fn test_activate_constraint_with_fixed_variable() {
        let mut decision_variables = BTreeMap::new();
        decision_variables.insert(VariableID::from(1), DecisionVariable::continuous());
        decision_variables.insert(VariableID::from(2), DecisionVariable::continuous());

        let constraint_function =
            Function::from(((linear!(1) + linear!(2)).unwrap() + coeff!(-10.0)).unwrap());
        let mut constraints = BTreeMap::new();
        let constraint = Constraint {
            equality: Equality::LessThanOrEqualToZero,
            stage: crate::constraint::CreatedData {
                function: constraint_function,
            },
        };
        constraints.insert(ConstraintID::from(1), constraint);

        let objective = Function::from(linear!(1) + linear!(2));
        let mut instance =
            Instance::new(Sense::Minimize, objective, decision_variables, constraints).unwrap();

        instance
            .deactivate_constraint(ConstraintID::from(1), "test".to_string(), [], false)
            .unwrap();
        assert!(instance.active_constraints().is_empty());
        assert_eq!(instance.inactive_constraints().len(), 1);

        let fix_state = v1::State {
            entries: [(1, 3.0)].into_iter().collect(),
        };
        instance
            .partial_evaluate(&fix_state, ATol::default())
            .unwrap();

        instance.activate_constraint(ConstraintID::from(1)).unwrap();
        assert_eq!(instance.active_constraints().len(), 1);
        assert!(instance.inactive_constraints().is_empty());

        // Original: x1 + x2 - 10, after x1=3: x2 - 7
        let activated = instance
            .active_constraints()
            .get(&ConstraintID::from(1))
            .unwrap();
        assert!(!activated.required_ids().contains(&VariableID::from(1)));
        assert!(activated.required_ids().contains(&VariableID::from(2)));
    }

    #[test]
    fn test_activate_constraint_fixed_value_overflow_is_unclassified_and_atomic() {
        let constraint_id = ConstraintID::from(1);
        let constraint = Constraint {
            equality: Equality::LessThanOrEqualToZero,
            stage: crate::constraint::CreatedData {
                function: Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()),
            },
        };
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([(VariableID::from(1), DecisionVariable::continuous())]),
            BTreeMap::from([(constraint_id, constraint)]),
        )
        .unwrap();

        instance
            .deactivate_constraint(constraint_id, "test".to_string(), [], false)
            .unwrap();
        instance
            .partial_evaluate(&v1::State::from_iter([(1, f64::MAX)]), ATol::default())
            .unwrap();
        let before = instance.clone();

        let error = instance.activate_constraint(constraint_id).unwrap_err();

        assert!(!error.is::<crate::CoefficientError>());
        assert!(
            error
                .to_string()
                .contains("failed to normalize inactive constraint"),
            "unexpected error: {error:#}",
        );
        assert_eq!(instance, before);
    }

    #[test]
    fn test_activate_constraint_dependency_overflow_is_unclassified_and_atomic() {
        let constraint_id = ConstraintID::from(1);
        let constraint = Constraint {
            equality: Equality::LessThanOrEqualToZero,
            stage: crate::constraint::CreatedData {
                function: Function::from((coeff!(f64::MAX) * linear!(2)).unwrap()),
            },
        };
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([
                (VariableID::from(1), DecisionVariable::continuous()),
                (VariableID::from(2), DecisionVariable::continuous()),
            ]),
            BTreeMap::from([(constraint_id, constraint)]),
        )
        .unwrap();

        instance
            .deactivate_constraint(constraint_id, "test".to_string(), [], false)
            .unwrap();
        instance = instance
            .substitute_one(
                VariableID::from(2),
                &Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()),
            )
            .unwrap();
        let before = instance.clone();

        let error = instance.activate_constraint(constraint_id).unwrap_err();

        assert!(!error.is::<crate::CoefficientError>());
        assert!(!error.is::<crate::SubstitutionError>());
        assert!(
            error
                .to_string()
                .contains("failed to normalize inactive constraint"),
            "unexpected error: {error:#}",
        );
        assert_eq!(instance, before);
    }

    #[test]
    fn test_activate_constraint_with_dependent_variable() {
        let mut decision_variables = BTreeMap::new();
        for i in 1..=3 {
            decision_variables.insert(VariableID::from(i), DecisionVariable::continuous());
        }

        let mut constraints = BTreeMap::new();
        constraints.insert(
            ConstraintID::from(1),
            Constraint {
                equality: Equality::LessThanOrEqualToZero,
                stage: crate::constraint::CreatedData {
                    function: Function::from(linear!(3) + coeff!(-10.0)),
                },
            },
        );

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap()),
            decision_variables,
            constraints,
        )
        .unwrap();

        instance
            .deactivate_constraint(ConstraintID::from(1), "test".to_string(), [], false)
            .unwrap();

        let substitution = Function::from(linear!(1) + linear!(2));
        instance = instance
            .substitute_one(VariableID::from(3), &substitution)
            .unwrap();

        instance.activate_constraint(ConstraintID::from(1)).unwrap();

        // x3 substituted with x1 + x2
        let activated = instance
            .active_constraints()
            .get(&ConstraintID::from(1))
            .unwrap();
        assert!(!activated.required_ids().contains(&VariableID::from(3)));
        assert!(activated.required_ids().contains(&VariableID::from(1)));
        assert!(activated.required_ids().contains(&VariableID::from(2)));
    }

    #[test]
    fn test_activate_constraint_with_fixed_variable_in_dependency() {
        let mut decision_variables = BTreeMap::new();
        for i in 1..=3 {
            decision_variables.insert(VariableID::from(i), DecisionVariable::continuous());
        }

        let mut constraints = BTreeMap::new();
        constraints.insert(
            ConstraintID::from(1),
            Constraint {
                equality: Equality::LessThanOrEqualToZero,
                stage: crate::constraint::CreatedData {
                    function: Function::from(linear!(3) + coeff!(-10.0)),
                },
            },
        );

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(((linear!(1) + linear!(2)).unwrap() + linear!(3)).unwrap()),
            decision_variables,
            constraints,
        )
        .unwrap();

        instance
            .deactivate_constraint(ConstraintID::from(1), "test".to_string(), [], false)
            .unwrap();

        let fix_state = v1::State {
            entries: [(1, 3.0)].into_iter().collect(),
        };
        instance
            .partial_evaluate(&fix_state, ATol::default())
            .unwrap();

        let substitution = Function::from(linear!(1) + linear!(2));
        instance = instance
            .substitute_one(VariableID::from(3), &substitution)
            .unwrap();

        instance.activate_constraint(ConstraintID::from(1)).unwrap();

        // x3 = x1 + x2, x1 = 3 → x2 - 7
        let activated = instance
            .active_constraints()
            .get(&ConstraintID::from(1))
            .unwrap();
        assert_eq!(
            activated.stage.function,
            Function::from(linear!(2) + coeff!(-7.0))
        );
        assert!(!activated.required_ids().contains(&VariableID::from(3)));
        assert!(!activated.required_ids().contains(&VariableID::from(1)));
        assert!(activated.required_ids().contains(&VariableID::from(2)));
    }

    #[test]
    fn test_deactivate_activate_indicator_constraint() {
        use crate::IndicatorConstraintID;

        let mut decision_variables = BTreeMap::new();
        decision_variables.insert(VariableID::from(1), DecisionVariable::continuous());
        decision_variables.insert(VariableID::from(10), DecisionVariable::binary());

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        let ic = crate::IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1) + coeff!(-5.0)),
            crate::IndicatorTriggerValue::One,
        );
        instance
            .indicator_constraint_collection
            .insert_active_with_context(
                IndicatorConstraintID::from(1),
                ic,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        assert_eq!(instance.active_indicator_constraints().len(), 1);
        assert!(instance.inactive_indicator_constraints().is_empty());

        instance
            .deactivate_indicator_constraint(
                IndicatorConstraintID::from(1),
                "test".to_string(),
                [],
                false,
            )
            .unwrap();
        assert!(instance.active_indicator_constraints().is_empty());
        assert_eq!(instance.inactive_indicator_constraints().len(), 1);

        instance
            .activate_indicator_constraint(IndicatorConstraintID::from(1))
            .unwrap();
        assert_eq!(instance.active_indicator_constraints().len(), 1);
        assert!(instance.inactive_indicator_constraints().is_empty());
    }

    #[test]
    fn test_activate_indicator_constraint_fixed_value_overflow_is_unclassified_and_atomic() {
        use crate::IndicatorConstraintID;

        let constraint_id = IndicatorConstraintID::from(1);
        let mut instance = Instance::new(
            Sense::Minimize,
            Function::Zero,
            BTreeMap::from([
                (VariableID::from(1), DecisionVariable::continuous()),
                (VariableID::from(10), DecisionVariable::binary()),
            ]),
            BTreeMap::new(),
        )
        .unwrap();
        instance
            .indicator_constraint_collection
            .insert_active_with_context(
                constraint_id,
                crate::IndicatorConstraint::new(
                    VariableID::from(10),
                    Equality::LessThanOrEqualToZero,
                    Function::from((coeff!(f64::MAX) * linear!(1)).unwrap()),
                    crate::IndicatorTriggerValue::One,
                ),
                crate::ConstraintContext::default(),
            )
            .unwrap();

        instance
            .deactivate_indicator_constraint(constraint_id, "test".to_string(), [], false)
            .unwrap();
        instance
            .partial_evaluate(&v1::State::from_iter([(1, f64::MAX)]), ATol::default())
            .unwrap();
        let before = instance.clone();

        let error = instance
            .activate_indicator_constraint(constraint_id)
            .unwrap_err();

        assert!(!error.is::<crate::CoefficientError>());
        assert!(error
            .to_string()
            .contains("failed to normalize inactive indicator constraint"));
        assert_eq!(instance, before);
    }

    /// Restoring an indicator constraint fails if the indicator variable was fixed.
    #[test]
    fn test_activate_indicator_constraint_fails_when_indicator_fixed() {
        use crate::IndicatorConstraintID;

        let mut decision_variables = BTreeMap::new();
        decision_variables.insert(VariableID::from(1), DecisionVariable::continuous());
        decision_variables.insert(VariableID::from(10), DecisionVariable::binary());

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        let ic = crate::IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1) + coeff!(-5.0)),
            crate::IndicatorTriggerValue::One,
        );
        instance
            .indicator_constraint_collection
            .insert_active_with_context(
                IndicatorConstraintID::from(1),
                ic,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        instance
            .deactivate_indicator_constraint(
                IndicatorConstraintID::from(1),
                "test".to_string(),
                [],
                false,
            )
            .unwrap();

        // Fix the indicator variable
        let fix_state = v1::State {
            entries: [(10, 1.0)].into_iter().collect(),
        };
        instance
            .partial_evaluate(&fix_state, ATol::default())
            .unwrap();

        // Activate should fail
        let result = instance.activate_indicator_constraint(IndicatorConstraintID::from(1));
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("indicator variable"));
    }

    /// Restoring an indicator constraint applies pending substitutions to the function
    /// but not to the indicator variable.
    #[test]
    fn test_activate_indicator_constraint_with_fixed_function_variable() {
        use crate::IndicatorConstraintID;

        let mut decision_variables = BTreeMap::new();
        decision_variables.insert(VariableID::from(1), DecisionVariable::continuous());
        decision_variables.insert(VariableID::from(2), DecisionVariable::continuous());
        decision_variables.insert(VariableID::from(10), DecisionVariable::binary());

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        // x10 = 1 → x1 + x2 - 5 <= 0
        let ic = crate::IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(((linear!(1) + linear!(2)).unwrap() + coeff!(-5.0)).unwrap()),
            crate::IndicatorTriggerValue::One,
        );
        instance
            .indicator_constraint_collection
            .insert_active_with_context(
                IndicatorConstraintID::from(1),
                ic,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        instance
            .deactivate_indicator_constraint(
                IndicatorConstraintID::from(1),
                "test".to_string(),
                [],
                false,
            )
            .unwrap();

        // Fix x1 (function variable, not indicator)
        let fix_state = v1::State {
            entries: [(1, 3.0)].into_iter().collect(),
        };
        instance
            .partial_evaluate(&fix_state, ATol::default())
            .unwrap();

        instance
            .activate_indicator_constraint(IndicatorConstraintID::from(1))
            .unwrap();

        let activated = instance
            .active_indicator_constraints()
            .get(&IndicatorConstraintID::from(1))
            .unwrap();
        // x1 substituted, x2 remains
        assert!(!activated
            .stage
            .function
            .required_ids()
            .contains(&VariableID::from(1)));
        assert!(activated
            .stage
            .function
            .required_ids()
            .contains(&VariableID::from(2)));
        assert_eq!(activated.indicator_variable, VariableID::from(10));
    }

    /// Restoring an indicator constraint fails if the indicator variable
    /// was substituted (via dependency) while the constraint was inactive.
    #[test]
    fn test_activate_indicator_constraint_fails_when_indicator_substituted() {
        use crate::IndicatorConstraintID;

        let mut decision_variables = BTreeMap::new();
        decision_variables.insert(VariableID::from(1), DecisionVariable::continuous());
        decision_variables.insert(VariableID::from(10), DecisionVariable::binary());
        decision_variables.insert(VariableID::from(20), DecisionVariable::binary());

        let mut instance = Instance::new(
            Sense::Minimize,
            Function::from(linear!(1)),
            decision_variables,
            BTreeMap::new(),
        )
        .unwrap();

        // x10 = 1 → x1 - 5 <= 0
        let ic = crate::IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1) + coeff!(-5.0)),
            crate::IndicatorTriggerValue::One,
        );
        instance
            .indicator_constraint_collection
            .insert_active_with_context(
                IndicatorConstraintID::from(1),
                ic,
                crate::ConstraintContext::default(),
            )
            .unwrap();

        // Deactivate, then substitute indicator variable x10 = x20
        instance
            .deactivate_indicator_constraint(
                IndicatorConstraintID::from(1),
                "test".to_string(),
                [],
                false,
            )
            .unwrap();
        instance = instance
            .substitute_one(VariableID::from(10), &Function::from(linear!(20)))
            .unwrap();

        // Activate should fail because indicator variable x10 has been substituted
        let result = instance.activate_indicator_constraint(IndicatorConstraintID::from(1));
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("indicator variable"));
    }
}
