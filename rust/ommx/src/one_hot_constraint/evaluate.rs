use super::*;
use crate::{ATol, Evaluate, Propagate, PropagateOutcome, VariableIDSet};

impl Propagate for OneHotConstraint<Created> {
    type Transformed = std::convert::Infallible;

    fn propagate(
        self,
        state: &crate::v1::State,
        atol: ATol,
    ) -> crate::Result<(PropagateOutcome<Self>, crate::v1::State)> {
        self.propagate_recording_removals(state, atol, |_| {})
    }
}

impl OneHotConstraint<Created> {
    /// Instance propagation can revisit a reduced row. Report the exact zeros
    /// removed here so a consuming caller can reconstruct an all-zero witness.
    pub(crate) fn propagate_recording_removals(
        mut self,
        state: &crate::v1::State,
        atol: ATol,
        mut removed: impl FnMut(VariableID),
    ) -> crate::Result<(PropagateOutcome<Self>, crate::v1::State)> {
        validate_atol(atol)?;
        let mut fixed_to_one = None;
        let mut conflict = None;
        let mut unfixed = BTreeSet::new();
        let mut fixed_deviation = 0.0_f64;

        for &var_id in &self.variables {
            let Some(&value) = state.entries.get(&var_id.into_inner()) else {
                unfixed.insert(var_id);
                continue;
            };

            if value >= 0.5 && atol.approx_eq(value, 1.0) {
                fixed_deviation = fixed_deviation.max((value - 1.0).abs());
                if let Some(first) = fixed_to_one {
                    // A later invalid value must still be reported as invalid input.
                    conflict.get_or_insert(crate::InfeasibleDetected::OneHotMultipleOnes {
                        first,
                        second: var_id,
                        atol,
                    });
                } else {
                    fixed_to_one = Some(var_id);
                }
            } else if value < 0.5 && atol.approx_is_zero(value) {
                fixed_deviation = fixed_deviation.max(value.abs());
            } else {
                crate::bail!(
                    "Variable {:?} in one-hot constraint fixed to invalid value {} (must be 0 or 1)",
                    var_id,
                    value
                );
            }
        }

        crate::ensure!(
            crate::constraint_type::violation_is_feasible(fixed_deviation, atol),
            "Fixed one-hot values exceed the constraint tolerance: violation={fixed_deviation}"
        );

        if let Some(reason) = conflict {
            return Err(reason.into());
        }

        if fixed_to_one.is_some() {
            // One variable is 1 → constraint satisfied, fix remaining unfixed to 0
            let mut additional = crate::v1::State::default();
            for var_id in &unfixed {
                additional.entries.insert(var_id.into_inner(), 0.0);
            }
            Ok((PropagateOutcome::Consumed(self), additional))
        } else if unfixed.is_empty() {
            // All variables fixed to 0 → infeasible
            Err(crate::InfeasibleDetected::OneHotAllZero {
                members: self.variables,
                atol,
            }
            .into())
        } else if unfixed.len() == 1 {
            // Unit propagation: exactly one unfixed variable → must be 1
            let var_id = *unfixed.iter().next().unwrap();
            let mut additional = crate::v1::State::default();
            additional.entries.insert(var_id.into_inner(), 1.0);
            Ok((PropagateOutcome::Consumed(self), additional))
        } else {
            // Multiple unfixed variables remain — modify and stay active
            // Keep approximate zeros: their contributions still belong to this
            // constraint's violation. Only exact zeros can be eliminated.
            self.variables.retain(|id| {
                if state.entries.get(&id.into_inner()) == Some(&0.0) {
                    removed(*id);
                    false
                } else {
                    true
                }
            });
            Ok((PropagateOutcome::Active(self), crate::v1::State::default()))
        }
    }
}

impl Evaluate for OneHotConstraint<Created> {
    type Output = EvaluatedOneHotConstraint;
    type SampledOutput = SampledOneHotConstraint;

    fn evaluate(&self, state: &crate::v1::State, atol: ATol) -> crate::Result<Self::Output> {
        let used_decision_variable_ids = self.required_ids();
        let (violation, selected_variable) =
            self.evaluate_members(|id| state.entries.get(&id.into_inner()).copied(), atol)?;

        Ok(OneHotConstraint {
            variables: self.variables.clone(),
            stage: OneHotEvaluatedData {
                activation_atol: atol,
                violation,
                selected_variable,
                used_decision_variable_ids,
            },
        })
    }

    fn evaluate_samples(
        &self,
        samples: &crate::Sampled<crate::v1::State>,
        atol: ATol,
    ) -> crate::Result<Self::SampledOutput> {
        validate_atol(atol)?;
        let mut violations = crate::Sampled::default();
        let mut selected_variable = BTreeMap::new();

        for (sample_id, state) in samples.iter() {
            let (violation, selected) =
                self.evaluate_members(|id| state.entries.get(&id.into_inner()).copied(), atol)?;
            violations.append([*sample_id], violation)?;
            selected_variable.insert(*sample_id, selected);
        }

        Ok(OneHotConstraint {
            variables: self.variables.clone(),
            stage: OneHotSampledData {
                activation_atol: atol,
                violations,
                selected_variable,
                used_decision_variable_ids: self.required_ids(),
            },
        })
    }

    fn partial_evaluate(&mut self, state: &crate::v1::State, atol: ATol) -> crate::Result<()> {
        validate_atol(atol)?;
        for var_id in &self.variables {
            if state.entries.contains_key(&var_id.into_inner()) {
                crate::bail!(
                    "Cannot partially evaluate variable {:?} of one-hot constraint. \
                     Fixing a one-hot variable would change the constraint type.",
                    var_id
                );
            }
        }
        Ok(())
    }

    fn required_ids(&self) -> VariableIDSet {
        self.variables.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Evaluate, Propagate, PropagateOutcome};
    use crate::{EvaluatedConstraintBehavior, SampledConstraintBehavior};
    use std::collections::HashMap;

    #[test]
    fn maximum_member_error_includes_the_atol_boundary() {
        let constraint = make_one_hot(1, &[1, 2]);
        let atol = ATol::new(0.125).unwrap();
        let outside = f64::from_bits(0.125_f64.to_bits() + 1);
        let boundary = crate::v1::State::from(HashMap::from([(1, 1.0 + *atol), (2, *atol)]));

        let evaluated = constraint.evaluate(&boundary, atol).unwrap();
        assert!(evaluated.is_feasible(atol));
        assert_eq!(evaluated.stage.selected_variable, Some(VariableID::from(1)));
        assert_eq!(evaluated.violation(), *atol);

        let outside_state = crate::v1::State::from(HashMap::from([(1, 1.0), (2, outside)]));
        let mut samples = crate::Sampled::default();
        let boundary_sample_id = crate::SampleID::from(0);
        let outside_sample_id = crate::SampleID::from(1);
        samples
            .append([boundary_sample_id], boundary.clone())
            .unwrap();
        samples
            .append([outside_sample_id], outside_state.clone())
            .unwrap();
        let sampled = constraint.evaluate_samples(&samples, atol).unwrap();
        assert!(sampled.is_feasible_for(boundary_sample_id, atol).unwrap());
        assert_eq!(
            sampled.stage.selected_variable[&boundary_sample_id],
            Some(VariableID::from(1))
        );
        assert!(!sampled.is_feasible_for(outside_sample_id, atol).unwrap());
        assert_eq!(sampled.stage.selected_variable[&outside_sample_id], None);

        let zero_boundary = crate::v1::State::from(HashMap::from([(2, *atol)]));
        let (outcome, additional) = constraint.clone().propagate(&zero_boundary, atol).unwrap();
        assert!(matches!(outcome, PropagateOutcome::Consumed(_)));
        assert_eq!(additional.entries.get(&1), Some(&1.0));

        assert!(!constraint
            .evaluate(&outside_state, atol)
            .unwrap()
            .is_feasible(atol));
        assert!(constraint
            .propagate(&crate::v1::State::from(HashMap::from([(2, outside)])), atol)
            .is_err());
    }

    fn make_one_hot(_id: u64, var_ids: &[u64]) -> OneHotConstraint {
        let vars = var_ids.iter().copied().map(VariableID::from).collect();
        OneHotConstraint::new(vars).unwrap()
    }

    #[test]
    fn evaluation_and_propagation_reject_overlapping_tolerances() {
        let constraint = make_one_hot(0, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 1.0), (3, 0.0)]));
        let samples = crate::Sampled::from((7.into(), state.clone()));
        for tolerance in [0.5, 0.5_f64.next_up(), 1.0, 2.0, f64::INFINITY] {
            let atol = ATol::new(tolerance).unwrap();
            for error in [
                constraint.evaluate(&state, atol).unwrap_err(),
                constraint.evaluate_samples(&samples, atol).unwrap_err(),
                constraint
                    .evaluate_samples(&crate::Sampled::default(), atol)
                    .unwrap_err(),
                constraint.clone().propagate(&state, atol).unwrap_err(),
                constraint
                    .clone()
                    .propagate(&crate::v1::State::default(), atol)
                    .unwrap_err(),
                constraint
                    .clone()
                    .partial_evaluate(&crate::v1::State::default(), atol)
                    .unwrap_err(),
            ] {
                assert!(error.to_string().contains("require atol < 0.5"), "{error}");
            }
        }

        let atol = ATol::new(0.5_f64.next_down()).unwrap();
        let evaluated = constraint.evaluate(&state, atol).unwrap();
        assert!(evaluated.is_feasible(atol));
        assert_eq!(evaluated.stage.selected_variable, Some(2.into()));
        assert!(constraint.evaluate_samples(&samples, atol).is_ok());
        assert!(constraint
            .evaluate_samples(&crate::Sampled::default(), atol)
            .is_ok());
        let (outcome, _) = constraint.propagate(&state, atol).unwrap();
        assert!(matches!(outcome, PropagateOutcome::Consumed(_)));
    }

    proptest::proptest! {
        #[test]
        fn fully_fixed_propagation_agrees_with_evaluation_within_supported_tolerances(
            values in proptest::collection::vec(-16_i16..=16, 1..8),
            tolerance in 1_u16..=31,
        ) {
            let constraint = OneHotConstraint::new((0..values.len() as u64).map(Into::into).collect()).unwrap();
            let state = crate::v1::State::from_iter(values.into_iter().enumerate().map(|(id, x)| (id as u64, f64::from(x) / 8.0)));
            let atol = ATol::new(f64::from(tolerance) / 64.0).unwrap();
            let feasible = constraint.evaluate(&state, atol).unwrap().is_feasible(atol);
            proptest::prop_assert_eq!(constraint.propagate(&state, atol).is_ok(), feasible);
        }
    }

    #[test]
    fn test_evaluate_feasible() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // x1=0, x2=1, x3=0 → feasible, selected=x2
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 1.0), (3, 0.0)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(result.is_feasible(crate::ATol::default()));
        assert_eq!(result.stage.selected_variable, Some(VariableID::from(2)));
    }

    #[test]
    fn test_evaluate_infeasible_multiple_ones() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // x1=1, x2=1, x3=0 → infeasible
        let state = crate::v1::State::from(HashMap::from([(1, 1.0), (2, 1.0), (3, 0.0)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(!result.is_feasible(crate::ATol::default()));
        assert_eq!(result.stage.selected_variable, None);
    }

    #[test]
    fn test_evaluate_infeasible_all_zeros() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // x1=0, x2=0, x3=0 → infeasible (one-hot requires exactly one)
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 0.0), (3, 0.0)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(!result.is_feasible(crate::ATol::default()));
        assert_eq!(result.stage.selected_variable, None);
    }

    #[test]
    fn test_evaluate_infeasible_non_binary() {
        let c = make_one_hot(1, &[1, 2]);
        // x1=0.5, x2=0.5 → infeasible
        let state = crate::v1::State::from(HashMap::from([(1, 0.5), (2, 0.5)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(!result.is_feasible(crate::ATol::default()));
    }

    #[test]
    fn test_partial_evaluate_error() {
        let mut c = make_one_hot(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(2, 1.0)]));
        let result = c.partial_evaluate(&state, ATol::default());
        assert!(result.is_err());
    }

    #[test]
    fn test_partial_evaluate_no_overlap() {
        let mut c = make_one_hot(1, &[1, 2, 3]);
        // Fixing a variable NOT in the one-hot set is fine
        let state = crate::v1::State::from(HashMap::from([(99, 1.0)]));
        let result = c.partial_evaluate(&state, ATol::default());
        assert!(result.is_ok());
    }

    #[test]
    fn test_required_ids() {
        let c = make_one_hot(1, &[1, 2, 3]);
        let ids = c.required_ids();
        assert!(ids.contains(&VariableID::from(1)));
        assert!(ids.contains(&VariableID::from(2)));
        assert!(ids.contains(&VariableID::from(3)));
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn test_evaluate_samples() {
        let c = make_one_hot(1, &[1, 2, 3]);

        let mut samples = crate::Sampled::<crate::v1::State>::default();
        // Sample 0: x1=1, x2=0, x3=0 → feasible, selected=x1
        samples
            .append(
                [crate::SampleID::from(0)],
                crate::v1::State::from(HashMap::from([(1, 1.0), (2, 0.0), (3, 0.0)])),
            )
            .unwrap();
        // Sample 1: x1=1, x2=1, x3=0 → infeasible
        samples
            .append(
                [crate::SampleID::from(1)],
                crate::v1::State::from(HashMap::from([(1, 1.0), (2, 1.0), (3, 0.0)])),
            )
            .unwrap();
        // Sample 2: x1=0, x2=0, x3=0 → infeasible (all zeros)
        samples
            .append(
                [crate::SampleID::from(2)],
                crate::v1::State::from(HashMap::from([(1, 0.0), (2, 0.0), (3, 0.0)])),
            )
            .unwrap();

        let result = c.evaluate_samples(&samples, ATol::default()).unwrap();

        let s0 = crate::SampleID::from(0);
        let s1 = crate::SampleID::from(1);
        let s2 = crate::SampleID::from(2);

        assert!(result.is_feasible_for(s0, crate::ATol::default()).unwrap());
        assert!(!result.is_feasible_for(s1, crate::ATol::default()).unwrap());
        assert!(!result.is_feasible_for(s2, crate::ATol::default()).unwrap());

        assert_eq!(
            result.stage.selected_variable[&s0],
            Some(VariableID::from(1))
        );
        assert_eq!(result.stage.selected_variable[&s1], None);
        assert_eq!(result.stage.selected_variable[&s2], None);
    }

    // === Propagate tests ===

    #[test]
    fn test_propagate_var_one_fixes_rest() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // x2=1 → Consumed, fix x1=0, x3=0
        let state = crate::v1::State::from(HashMap::from([(2, 1.0)]));
        let (outcome, additional) = c.propagate(&state, ATol::default()).unwrap();
        match outcome {
            PropagateOutcome::Consumed(original) => {
                assert_eq!(original.variables.len(), 3);
            }
            _ => panic!("Expected Consumed"),
        }
        assert_eq!(additional.entries.get(&1), Some(&0.0));
        assert_eq!(additional.entries.get(&3), Some(&0.0));
        assert_eq!(additional.entries.len(), 2);
    }

    #[test]
    fn test_propagate_var_zero_shrinks() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // x1=0 → Active (shrunk to {x2, x3})
        let state = crate::v1::State::from(HashMap::from([(1, 0.0)]));
        let (outcome, additional) = c.propagate(&state, ATol::default()).unwrap();
        match outcome {
            PropagateOutcome::Active(c) => {
                assert_eq!(c.variables.len(), 2);
                assert!(c.variables.contains(&VariableID::from(2)));
                assert!(c.variables.contains(&VariableID::from(3)));
            }
            _ => panic!("Expected Active"),
        }
        assert!(additional.entries.is_empty());
    }

    #[test]
    fn test_propagate_unit_clause() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // x1=0, x2=0 → only x3 unfixed → unit propagation: x3=1, constraint consumed
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 0.0)]));
        let (outcome, additional) = c.propagate(&state, ATol::default()).unwrap();
        assert!(matches!(outcome, PropagateOutcome::Consumed(_)));
        assert_eq!(additional.entries.get(&3), Some(&1.0));
        assert_eq!(additional.entries.len(), 1);
    }

    #[test]
    fn test_propagate_all_zeros_error() {
        let c = make_one_hot(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 0.0), (3, 0.0)]));
        let error = c.propagate(&state, ATol::default()).unwrap_err();
        assert!(matches!(
            error.downcast_ref::<crate::InfeasibleDetected>(),
            Some(crate::InfeasibleDetected::OneHotAllZero { members, .. })
                if members == &VariableIDSet::from([1.into(), 2.into(), 3.into()])
        ));
    }

    #[test]
    fn test_propagate_multiple_ones_error() {
        let c = make_one_hot(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(1, 1.0), (2, 1.0)]));
        let error = c.propagate(&state, ATol::default()).unwrap_err();
        assert!(matches!(
            error.downcast_ref::<crate::InfeasibleDetected>(),
            Some(crate::InfeasibleDetected::OneHotMultipleOnes { .. })
        ));
    }

    #[test]
    fn invalid_member_takes_priority_over_multiple_ones() {
        let row = make_one_hot(1, &[1, 2, 3]);
        let state = crate::v1::State::from_iter([(1, 1.0), (2, 1.0), (3, 0.5)]);
        let error = row.propagate(&state, ATol::default()).unwrap_err();
        assert!(!error.is::<crate::InfeasibleDetected>());
        assert!(error.to_string().contains("invalid value"));
    }

    #[test]
    fn test_propagate_no_overlap() {
        let c = make_one_hot(1, &[1, 2, 3]);
        // No variables in state overlap → Active (unchanged)
        let state = crate::v1::State::from(HashMap::from([(99, 5.0)]));
        let (outcome, additional) = c.propagate(&state, ATol::default()).unwrap();
        match outcome {
            PropagateOutcome::Active(c) => {
                assert_eq!(c.variables.len(), 3);
            }
            _ => panic!("Expected Active"),
        }
        assert!(additional.entries.is_empty());
    }
}
