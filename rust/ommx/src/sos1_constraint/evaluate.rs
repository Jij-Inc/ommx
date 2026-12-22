use super::*;
use crate::{ATol, Evaluate, Propagate, PropagateOutcome, VariableIDSet};

impl Propagate for Sos1Constraint<Created> {
    type Transformed = std::convert::Infallible;

    fn propagate(
        mut self,
        state: &crate::v1::State,
        atol: ATol,
    ) -> crate::Result<(PropagateOutcome<Self>, crate::v1::State)> {
        // Project `state` onto `self.variables` in O(|self.variables|).
        let mut core_state = ommx_core::OrderedMap::new();
        for &var_id in &self.variables {
            if let Some(&value) = state.entries.get(&var_id.into_inner()) {
                core_state.insert(ommx_core::VariableID::new(var_id.into_inner()), value);
            }
        }
        // Zero-allocation fast path when no member of this SOS1 is in `state`
        // (must run before finite-tolerance conversion so untouched SOS1 rows
        // succeed under `ATol = +inf`).
        if core_state.is_empty() {
            return Ok((PropagateOutcome::Active(self), crate::v1::State::default()));
        }
        // Under `ATol = +inf`, every finite member value is approximately zero,
        // so fixed finite members shrink (or consume) the SOS1 without conflict.
        let Ok(core_tol) = ommx_core::Tolerance::new_positive(*atol) else {
            let mut unfixed = BTreeSet::new();
            for &var_id in &self.variables {
                if let Some(&value) = state.entries.get(&var_id.into_inner()) {
                    if !value.is_finite() {
                        crate::bail!(
                            "Variable {:?} in SOS1 constraint must be finite (value={})",
                            var_id,
                            value
                        );
                    }
                } else {
                    unfixed.insert(var_id);
                }
            }
            return if unfixed.is_empty() {
                Ok((
                    PropagateOutcome::Consumed(self),
                    crate::v1::State::default(),
                ))
            } else {
                self.variables = unfixed;
                Ok((PropagateOutcome::Active(self), crate::v1::State::default()))
            };
        };
        let core_vars = ommx_core::OrderedSet::from_raw_btreeset(
            self.variables.iter().map(|v| v.into_inner()).collect(),
        );
        let core_sos = ommx_core::Sos1Constraint::new(core_vars)
            .expect("valid ommx::Sos1Constraint is non-empty");

        match core_sos.propagate(&core_state, &core_tol) {
            Ok((outcome, additional)) => {
                let extra = crate::v1::State::from_iter(additional.into_raw_btreemap());
                match outcome {
                    ommx_core::Sos1PropagateOutcome::Active(rem) => {
                        self.variables = rem
                            .variables()
                            .as_raw_btreeset()
                            .iter()
                            .map(|&raw| VariableID::from(raw))
                            .collect();
                        Ok((PropagateOutcome::Active(self), extra))
                    }
                    ommx_core::Sos1PropagateOutcome::Consumed(_) => {
                        Ok((PropagateOutcome::Consumed(self), extra))
                    }
                }
            }
            Err(ommx_core::Sos1PropagateError::MultipleNonzero(first, second)) => {
                crate::bail!(crate::infeasibility::PropagationConflict(format!(
                    "Multiple variables fixed to non-zero in SOS1 constraint: {:?} and {:?}",
                    VariableID::from(first.into_inner()),
                    VariableID::from(second.into_inner())
                )));
            }
            Err(ommx_core::Sos1PropagateError::NonFiniteValue(var_id, value)) => {
                crate::bail!(
                    "Variable {:?} in SOS1 constraint must be finite (value={})",
                    VariableID::from(var_id.into_inner()),
                    value
                );
            }
            Err(other) => {
                crate::bail!("SOS1 propagation failed: {other:?}");
            }
        }
    }
}

impl Evaluate for Sos1Constraint<Created> {
    type Output = EvaluatedSos1Constraint;
    type SampledOutput = SampledSos1Constraint;

    fn evaluate(&self, state: &crate::v1::State, atol: ATol) -> crate::Result<Self::Output> {
        let used_decision_variable_ids = self.required_ids();
        let (violation, selected_variable) =
            self.evaluate_members(|id| state.entries.get(&id.into_inner()).copied(), atol)?;

        Ok(Sos1Constraint {
            variables: self.variables.clone(),
            stage: Sos1EvaluatedData {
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
        let mut violations = crate::Sampled::default();
        let mut selected_variable = BTreeMap::new();

        for (sample_id, state) in samples.iter() {
            let (violation, selected) =
                self.evaluate_members(|id| state.entries.get(&id.into_inner()).copied(), atol)?;
            violations.append([*sample_id], violation)?;
            selected_variable.insert(*sample_id, selected);
        }

        Ok(Sos1Constraint {
            variables: self.variables.clone(),
            stage: Sos1SampledData {
                activation_atol: atol,
                violations,
                selected_variable,
                used_decision_variable_ids: self.required_ids(),
            },
        })
    }

    fn partial_evaluate(&mut self, state: &crate::v1::State, _atol: ATol) -> crate::Result<()> {
        for var_id in &self.variables {
            if state.entries.contains_key(&var_id.into_inner()) {
                crate::bail!(
                    "Cannot partially evaluate variable {:?} of SOS1 constraint. \
                     Fixing a SOS1 variable would change the constraint type.",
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
    use proptest::prelude::*;
    use std::collections::HashMap;

    #[test]
    fn zero_classification_includes_the_atol_boundary() {
        let constraint = make_sos1(1, &[1, 2]);
        let atol = ATol::new(0.125).unwrap();
        let outside = f64::from_bits(0.125_f64.to_bits() + 1);

        let boundary = crate::v1::State::from(HashMap::from([(1, *atol), (2, 1.0)]));
        let evaluated = constraint.evaluate(&boundary, atol).unwrap();
        assert!(evaluated.is_feasible(atol));
        assert_eq!(evaluated.stage.selected_variable, Some(VariableID::from(2)));

        let outside_state = crate::v1::State::from(HashMap::from([(1, outside), (2, 1.0)]));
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
            Some(VariableID::from(2))
        );
        assert!(!sampled.is_feasible_for(outside_sample_id, atol).unwrap());
        assert_eq!(sampled.stage.selected_variable[&outside_sample_id], None);

        let (boundary_outcome, _) = constraint
            .clone()
            .propagate(&crate::v1::State::from(HashMap::from([(1, *atol)])), atol)
            .unwrap();
        let PropagateOutcome::Active(remaining) = boundary_outcome else {
            panic!("Expected the unfixed member to remain active");
        };
        assert_eq!(remaining.variables, BTreeSet::from([VariableID::from(2)]));

        assert!(!constraint
            .evaluate(&outside_state, atol)
            .unwrap()
            .is_feasible(atol));
        let (outside_outcome, _) = constraint
            .propagate(&crate::v1::State::from(HashMap::from([(1, outside)])), atol)
            .unwrap();
        assert!(matches!(outside_outcome, PropagateOutcome::Consumed(_)));
    }

    fn make_sos1(_id: u64, var_ids: &[u64]) -> Sos1Constraint {
        let vars = var_ids.iter().copied().map(VariableID::from).collect();
        Sos1Constraint::new(vars).unwrap()
    }

    #[test]
    fn test_evaluate_feasible_one_nonzero() {
        let c = make_sos1(1, &[1, 2, 3]);
        // x1=0, x2=5.0, x3=0 → feasible, selected=x2
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 5.0), (3, 0.0)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(result.is_feasible(crate::ATol::default()));
        assert_eq!(result.stage.selected_variable, Some(VariableID::from(2)));
    }

    #[test]
    fn test_evaluate_feasible_all_zeros() {
        let c = make_sos1(1, &[1, 2, 3]);
        // All zeros → feasible for SOS1 (unlike one-hot)
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 0.0), (3, 0.0)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(result.is_feasible(crate::ATol::default()));
        assert_eq!(result.stage.selected_variable, None);
    }

    #[test]
    fn test_evaluate_infeasible_multiple_nonzero() {
        let c = make_sos1(1, &[1, 2, 3]);
        // x1=1, x2=2, x3=0 → infeasible
        let state = crate::v1::State::from(HashMap::from([(1, 1.0), (2, 2.0), (3, 0.0)]));
        let result = c.evaluate(&state, ATol::default()).unwrap();
        assert!(!result.is_feasible(crate::ATol::default()));
        assert_eq!(result.stage.selected_variable, None);
    }

    #[test]
    fn test_evaluate_rejects_non_finite_value() {
        let c = make_sos1(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(1, f64::NAN), (2, 0.0), (3, 0.0)]));

        let err = c.evaluate(&state, ATol::default()).unwrap_err();
        assert!(err.to_string().contains("must be finite"));
    }

    #[test]
    fn test_partial_evaluate_error() {
        let mut c = make_sos1(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(2, 1.0)]));
        let result = c.partial_evaluate(&state, ATol::default());
        assert!(result.is_err());
    }

    #[test]
    fn test_partial_evaluate_no_overlap() {
        let mut c = make_sos1(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(99, 1.0)]));
        let result = c.partial_evaluate(&state, ATol::default());
        assert!(result.is_ok());
    }

    #[test]
    fn test_required_ids() {
        let c = make_sos1(1, &[1, 2, 3]);
        let ids = c.required_ids();
        assert_eq!(ids.len(), 3);
        assert!(ids.contains(&VariableID::from(1)));
        assert!(ids.contains(&VariableID::from(2)));
        assert!(ids.contains(&VariableID::from(3)));
    }

    #[test]
    fn test_evaluate_samples() {
        let c = make_sos1(1, &[1, 2, 3]);

        let mut samples = crate::Sampled::<crate::v1::State>::default();
        // Sample 0: x1=0, x2=5.0, x3=0 → feasible, selected=x2
        samples
            .append(
                [crate::SampleID::from(0)],
                crate::v1::State::from(HashMap::from([(1, 0.0), (2, 5.0), (3, 0.0)])),
            )
            .unwrap();
        // Sample 1: x1=1, x2=2, x3=0 → infeasible
        samples
            .append(
                [crate::SampleID::from(1)],
                crate::v1::State::from(HashMap::from([(1, 1.0), (2, 2.0), (3, 0.0)])),
            )
            .unwrap();
        // Sample 2: all zeros → feasible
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
        assert!(result.is_feasible_for(s2, crate::ATol::default()).unwrap());

        assert_eq!(
            result.stage.selected_variable[&s0],
            Some(VariableID::from(2))
        );
        assert_eq!(result.stage.selected_variable[&s1], None);
        assert_eq!(result.stage.selected_variable[&s2], None);
    }

    // === Propagate tests ===

    fn member_fixings() -> impl Strategy<Value = (ATol, Vec<Option<f64>>)> {
        (1e-12_f64..1.0).prop_flat_map(|tol| {
            let magnitude = prop_oneof![
                Just(0.0),
                Just(tol.next_down()),
                Just(tol),
                Just(tol.next_up()),
                0.0..10.0,
            ];
            let signed = (magnitude, any::<bool>()).prop_map(|(x, neg)| if neg { -x } else { x });
            (
                Just(ATol::new(tol).unwrap()),
                prop::collection::vec(prop::option::of(signed), 1..=12),
            )
        })
    }

    // Write N(x) = #{i : |x_i| > atol}. For fixed members u and remaining
    // members v, SOS1 feasibility is exactly N(u) + N(v) <= 1.
    // If N(u) = 0, the same SOS1 condition remains on v (vacuous if empty).
    // If N(u) = 1, every |v_i| must be <= atol. Propagation fixes each v_i
    // to exact zero, which is stronger than the tolerance-based condition.
    // If N(u) >= 2, no completion can satisfy the row.
    proptest! {
        #[test]
        fn sos1_propagation_follows_the_number_of_nonzero_fixings(
            (atol, members) in member_fixings(),
        ) {
            let ids: Vec<_> = (0..members.len() as u64).collect();
            let row = make_sos1(0, &ids);
            let mut fixed = crate::v1::State::default();
            let mut unfixed = BTreeSet::new();
            for (id, value) in ids.into_iter().zip(members) {
                if let Some(value) = value {
                    fixed.entries.insert(id, value);
                } else {
                    unfixed.insert(VariableID::from(id));
                }
            }

            let nonzero = fixed.entries.values().filter(|x| x.abs() > *atol).count();
            let result = row.clone().propagate(&fixed, atol);
            if nonzero > 1 {
                prop_assert!(result.is_err());
                return Ok(());
            }
            let (outcome, additional) = result.unwrap();
            if nonzero == 0 && !unfixed.is_empty() {
                let PropagateOutcome::Active(reduced) = outcome else {
                    return Err(TestCaseError::fail("expected a reduced active SOS1"));
                };
                prop_assert_eq!(reduced.variables, unfixed);
                prop_assert!(additional.entries.is_empty());
            } else {
                let PropagateOutcome::Consumed(original) = outcome else {
                    return Err(TestCaseError::fail("expected a fully determined SOS1"));
                };
                prop_assert_eq!(original, row);
                let zeros = crate::v1::State::from_iter(unfixed.iter().map(|id| (id.into_inner(), 0.0)));
                prop_assert_eq!(additional, zeros);
            }
        }
    }

    #[test]
    fn test_propagate_nonzero_fixes_rest() {
        let c = make_sos1(1, &[1, 2, 3]);
        // x2=5.0 → Consumed, fix x1=0, x3=0
        let state = crate::v1::State::from(HashMap::from([(2, 5.0)]));
        let (outcome, additional) = c.propagate(&state, ATol::default()).unwrap();
        match outcome {
            PropagateOutcome::Consumed(original) => {
                assert_eq!(original.variables.len(), 3); // preserved
            }
            _ => panic!("Expected Consumed"),
        }
        assert_eq!(additional.entries.get(&1), Some(&0.0));
        assert_eq!(additional.entries.get(&3), Some(&0.0));
        assert_eq!(additional.entries.len(), 2);
    }

    #[test]
    fn test_propagate_zero_shrinks() {
        let c = make_sos1(1, &[1, 2, 3]);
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
    fn test_propagate_all_zeros_satisfied() {
        let c = make_sos1(1, &[1, 2, 3]);
        // All zeros → Consumed (vacuously satisfied)
        let state = crate::v1::State::from(HashMap::from([(1, 0.0), (2, 0.0), (3, 0.0)]));
        let (outcome, additional) = c.propagate(&state, ATol::default()).unwrap();
        assert!(matches!(outcome, PropagateOutcome::Consumed(_)));
        assert!(additional.entries.is_empty());
    }

    #[test]
    fn test_propagate_multiple_nonzero_error() {
        let c = make_sos1(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(1, 1.0), (2, 2.0)]));
        let result = c.propagate(&state, ATol::default());
        assert!(result.is_err());
    }

    #[test]
    fn test_propagate_rejects_non_finite_value() {
        let c = make_sos1(1, &[1, 2, 3]);
        let state = crate::v1::State::from(HashMap::from([(1, f64::INFINITY)]));

        let err = c.propagate(&state, ATol::default()).unwrap_err();
        assert!(err.to_string().contains("must be finite"));
    }

    #[test]
    fn test_propagate_no_overlap() {
        let c = make_sos1(1, &[1, 2, 3]);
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

    #[test]
    fn test_propagate_and_partial_evaluate_infinite_atol() {
        let inf_atol = ATol::new(f64::INFINITY).unwrap();

        // Untouched SOS1 under ATol = +inf stays active without error.
        let c = make_sos1(1, &[1, 2]);
        let (outcome, additional) = c
            .clone()
            .propagate(&crate::v1::State::from(HashMap::from([(9, 1.0)])), inf_atol)
            .unwrap();
        assert!(matches!(outcome, PropagateOutcome::Active(rem) if rem.variables.len() == 2));
        assert!(additional.entries.is_empty());

        // Touched SOS1 with finite values under ATol = +inf treats finite values as ~0.
        let (outcome, additional) = c
            .clone()
            .propagate(&crate::v1::State::from(HashMap::from([(1, 3.0)])), inf_atol)
            .unwrap();
        match outcome {
            PropagateOutcome::Active(rem) => {
                assert_eq!(rem.variables, BTreeSet::from([VariableID::from(2)]));
            }
            _ => panic!("Expected Active"),
        }
        assert!(additional.entries.is_empty());

        let (outcome, additional) = c
            .clone()
            .propagate(
                &crate::v1::State::from(HashMap::from([(1, 3.0), (2, 4.0)])),
                inf_atol,
            )
            .unwrap();
        assert!(matches!(outcome, PropagateOutcome::Consumed(_)));
        assert!(additional.entries.is_empty());

        // Touched SOS1 with non-finite value still errors.
        let err = c
            .propagate(
                &crate::v1::State::from(HashMap::from([(1, f64::NAN)])),
                inf_atol,
            )
            .unwrap_err();
        assert!(err.to_string().contains("must be finite"));

        // Instance::partial_evaluate with ATol = +inf succeeds with an active untouched SOS1.
        let vars = BTreeMap::from([
            (
                VariableID::from(1),
                crate::DecisionVariable::new(
                    crate::Kind::Integer,
                    crate::Bound::new(0.0, 3.0).unwrap(),
                    ATol::default(),
                )
                .unwrap(),
            ),
            (
                VariableID::from(2),
                crate::DecisionVariable::new(
                    crate::Kind::Integer,
                    crate::Bound::new(0.0, 3.0).unwrap(),
                    ATol::default(),
                )
                .unwrap(),
            ),
            (
                VariableID::from(9),
                crate::DecisionVariable::new(
                    crate::Kind::Continuous,
                    crate::Bound::new(0.0, 5.0).unwrap(),
                    ATol::default(),
                )
                .unwrap(),
            ),
        ]);
        let mut inst = crate::Instance::builder()
            .sense(crate::Sense::Minimize)
            .objective(crate::Function::Zero)
            .decision_variables(vars)
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(
                crate::Sos1ConstraintID::from(50),
                make_sos1(50, &[1, 2]),
            )]))
            .build()
            .unwrap();
        inst.partial_evaluate(&crate::v1::State::from(HashMap::from([(9, 1.0)])), inf_atol)
            .unwrap();
        assert_eq!(inst.active_sos1_constraints().len(), 1);
    }
}
