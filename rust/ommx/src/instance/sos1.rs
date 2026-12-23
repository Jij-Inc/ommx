use super::Instance;
use crate::{
    coeff,
    constraint::{ConstraintContext, ConstraintID, InactiveConstraintMetadata, Provenance},
    linear,
    sos1_constraint::Sos1ConstraintID,
    Bound, Coefficient, Constraint, Function, Kind, Linear, LinearMonomial, VariableID,
};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// Plan for each SOS1 variable: reuse it as its own indicator, or allocate a fresh one.
#[derive(Debug)]
enum IndicatorPlan {
    /// Variable is binary with bound `[0, 1]` — reuse it as its own indicator.
    Reuse,
    /// Variable requires a fresh binary indicator and Big-M constraints using these bounds.
    Fresh { bound: Bound },
}

fn sos1_generated_constraint_count(plans: &[(VariableID, IndicatorPlan)]) -> Result<usize> {
    plans
        .iter()
        .try_fold(usize::from(!plans.is_empty()), |count, (_, plan)| {
            let additional = match plan {
                IndicatorPlan::Reuse => 0,
                IndicatorPlan::Fresh { bound } => {
                    usize::from(bound.upper() > 0.0) + usize::from(bound.lower() < 0.0)
                }
            };
            count.checked_add(additional).ok_or_else(|| {
                crate::error!("SOS1 conversion would generate too many regular constraints")
            })
        })
}

impl Instance {
    #[cfg_attr(doc, katexit::katexit)]
    /// Convert a SOS1 constraint to regular constraints using the Big-M method.
    ///
    /// A SOS1 constraint over $\{x_1, \ldots, x_n\}$ with each $x_i \in [l_i, u_i]$ asserts
    /// that at most one $x_i$ is non-zero. This method encodes it with binary indicator
    /// variables $y_i$ and the constraints
    ///
    /// $$
    /// x_i \leq u_i y_i, \quad l_i y_i \leq x_i, \quad \sum_i y_i \leq 1.
    /// $$
    ///
    /// Per SOS1 variable $x_i$:
    /// - If $x_i$ is binary with bound $[0, 1]$, $y_i \coloneqq x_i$ is reused (no new
    ///   variable, no Big-M pair — only the cardinality sum references it).
    /// - Otherwise, a fresh binary $y_i$ is introduced with the upper and lower Big-M
    ///   constraints. Trivial bounds $u_i = 0$ (upper) or $l_i = 0$ (lower) are skipped.
    ///
    /// Errors if any $x_i$ has a non-binary bound that is not finite, whose domain
    /// excludes $0$ (so that $y_i = 0 \Rightarrow x_i = 0$ would be infeasible), or whose
    /// kind is [`Kind::SemiInteger`] or [`Kind::SemiContinuous`] (the split domain
    /// $\{0\} \cup [l, u]$ is not uniformly implemented across the codebase, so Big-M
    /// conversion of these kinds is not supported yet), or if the decision-variable
    /// or regular-constraint ID space cannot hold every generated row.
    /// All validation happens before any mutation, so a failed call leaves the instance
    /// unchanged.
    ///
    /// The original SOS1 constraint is moved to [`Instance::inactive_sos1_constraints`]
    /// with `reason = "ommx.Instance.convert_sos1_to_constraints"` and a
    /// `constraint_ids` parameter listing the new regular constraint IDs
    /// (comma-separated in insertion order).
    /// To trace a generated solver row back to the original model, read its
    /// [`Provenance::Sos1Constraint`] entry in [`Self::constraint_context`]; it
    /// names the original SOS1 ID.
    ///
    /// Returns the [`ConstraintID`]s of the newly created regular constraints in
    /// insertion order: Big-M upper/lower pairs per non-binary variable (sorted by
    /// variable ID), followed by the single cardinality sum constraint.
    pub fn convert_sos1_to_constraints(
        &mut self,
        id: Sos1ConstraintID,
    ) -> Result<Vec<ConstraintID>> {
        let plans = self.plan_sos1_conversion(id)?;
        let fresh_indicator_count = plans
            .iter()
            .filter(|(_, plan)| matches!(plan, IndicatorPlan::Fresh { .. }))
            .count();
        let generated_constraint_count = sos1_generated_constraint_count(&plans)?;
        self.ensure_new_decision_variable_capacity(fresh_indicator_count)?;
        self.ensure_constraint_id_capacity(generated_constraint_count)?;
        self.apply_sos1_conversion(id, plans)
    }

    /// Convert every active SOS1 constraint to regular constraints using Big-M.
    ///
    /// See [`Self::convert_sos1_to_constraints`] for the conversion rule.
    ///
    /// This is atomic: every active SOS1 and the total generated-ID capacity are
    /// validated up front, and only once all validations succeed are the
    /// conversions applied. If validation fails (unsupported kind, non-finite
    /// bound, domain excludes 0, ID exhaustion, etc.), no mutation happens and
    /// the instance is left untouched.
    ///
    /// Returns a map from each original [`Sos1ConstraintID`] to the IDs of the
    /// regular constraints it produced.
    pub fn convert_all_sos1_to_constraints(
        &mut self,
    ) -> Result<BTreeMap<Sos1ConstraintID, Vec<ConstraintID>>> {
        let ids: Vec<_> = self
            .sos1_constraint_collection
            .active()
            .keys()
            .copied()
            .collect();
        // Phase 1: plan every SOS1 up front. Bail on the first validation failure
        // before any mutation has happened.
        let mut all_plans: Vec<(Sos1ConstraintID, Vec<(VariableID, IndicatorPlan)>)> =
            Vec::with_capacity(ids.len());
        for id in ids {
            let plans = self.plan_sos1_conversion(id)?;
            all_plans.push((id, plans));
        }
        let fresh_indicator_count = all_plans
            .iter()
            .flat_map(|(_, plans)| plans)
            .filter(|(_, plan)| matches!(plan, IndicatorPlan::Fresh { .. }))
            .count();
        let generated_constraint_count =
            all_plans
                .iter()
                .try_fold(0usize, |total, (_, plans)| -> Result<usize> {
                    total
                        .checked_add(sos1_generated_constraint_count(plans)?)
                        .ok_or_else(|| {
                            crate::error!(
                                "SOS1 conversion would generate too many regular constraints"
                            )
                        })
                })?;
        self.ensure_new_decision_variable_capacity(fresh_indicator_count)?;
        self.ensure_constraint_id_capacity(generated_constraint_count)?;
        // Phase 2: apply. Planned state only references variables that existed at
        // plan time; `apply_sos1_conversion` only adds fresh variables / constraints
        // and deactivates its own SOS1, so earlier applications cannot invalidate later
        // plans.
        let mut result = BTreeMap::new();
        for (id, plans) in all_plans {
            result.insert(id, self.apply_sos1_conversion(id, plans)?);
        }
        Ok(result)
    }

    /// Validate a single SOS1 and build its per-variable conversion plan.
    ///
    /// Read-only: never mutates `self`. Errors before producing any plan if the
    /// SOS1 references an unknown variable, or if a variable has an unsupported
    /// kind (semi-*), a non-finite bound, or a bound that excludes 0.
    fn plan_sos1_conversion(
        &self,
        id: Sos1ConstraintID,
    ) -> Result<Vec<(VariableID, IndicatorPlan)>> {
        let sos1 = self
            .sos1_constraint_collection
            .active()
            .get(&id)
            .with_context(|| format!("SOS1 constraint with ID {id:?} not found"))?;

        let mut plans: Vec<(VariableID, IndicatorPlan)> = Vec::with_capacity(sos1.variables.len());
        for &var_id in &sos1.variables {
            let dv = self.decision_variables.get(&var_id).with_context(|| {
                format!(
                    "Decision variable {var_id:?} referenced by SOS1 constraint {id:?} not found"
                )
            })?;
            let bound = dv.bound();
            if dv.kind() == Kind::Binary && bound == Bound::of_binary() {
                plans.push((var_id, IndicatorPlan::Reuse));
                continue;
            }
            // Semi-continuous / semi-integer variables carry a split domain `{0} ∪ [l, u]`
            // that the rest of the codebase does not yet treat uniformly (the bound field
            // does not always contain 0, while `check_value_consistency` and many
            // transformations assume it does). Converting them via Big-M would silently
            // paper over that inconsistency, so reject them until the semi semantics are
            // resolved project-wide.
            if matches!(dv.kind(), Kind::SemiInteger | Kind::SemiContinuous) {
                bail!(
                    "Cannot convert SOS1 constraint {id:?} with Big-M: variable {var_id:?} has kind {:?}; semi-continuous / semi-integer variables are not supported",
                    dv.kind()
                );
            }
            if !bound.is_finite() {
                bail!(
                    "Cannot convert SOS1 constraint {id:?} with Big-M: variable {var_id:?} has non-finite bound {bound:?}"
                );
            }
            if bound.lower() > 0.0 || bound.upper() < 0.0 {
                // TODO: This rejection (and the narrowed `[1, 1]` binary rejection above)
                // may be lifted in a future change; the SOS1 Big-M soundness theorem does
                // not depend on `0 ∈ [l_i, u_i]`.
                bail!(
                    "Cannot convert SOS1 constraint {id:?} with Big-M: variable {var_id:?} bound {bound:?} excludes 0"
                );
            }
            plans.push((var_id, IndicatorPlan::Fresh { bound }));
        }
        Ok(plans)
    }

    fn apply_sos1_conversion(
        &mut self,
        id: Sos1ConstraintID,
        plans: Vec<(VariableID, IndicatorPlan)>,
    ) -> Result<Vec<ConstraintID>> {
        // Allocate fresh binary indicators first.
        let mut indicators: BTreeMap<VariableID, VariableID> = BTreeMap::new();
        for (x_id, plan) in &plans {
            let y_id = match plan {
                IndicatorPlan::Reuse => *x_id,
                IndicatorPlan::Fresh { .. } => self.new_binary(
                    Bound::of_binary(),
                    crate::ModelingLabel {
                        name: Some("ommx.sos1_indicator".to_string()),
                        subscripts: vec![id.into_inner() as i64, x_id.into_inner() as i64],
                        ..Default::default()
                    },
                    None,
                    crate::ATol::default(),
                )?,
            };
            indicators.insert(*x_id, y_id);
        }

        // Big-M pair per Fresh variable (plans iterated in SOS1-variable-ID order
        // because `sos1.variables` is a `BTreeSet`).
        let mut new_constraint_ids: Vec<ConstraintID> = Vec::new();
        for (x_id, plan) in &plans {
            let IndicatorPlan::Fresh { bound } = plan else {
                continue;
            };
            let y_id = indicators[x_id];

            // Upper Big-M: x_i - u_i y_i <= 0. Skip when u_i == 0 (trivial with l_i <= 0).
            if bound.upper() > 0.0 {
                let neg_u = Coefficient::try_from(-bound.upper())
                    .expect("planner guaranteed finite non-zero upper bound");
                let f = (Linear::zero() + linear!(x_id.into_inner()))?;
                let f = (f + Linear::single_term(LinearMonomial::Variable(y_id), neg_u))?;
                let new_id = self.insert_sos1_generated_constraint(
                    id,
                    Constraint::less_than_or_equal_to_zero(Function::from(f)),
                );
                new_constraint_ids.push(new_id);
            }

            // Lower Big-M: l_i y_i - x_i <= 0. Skip when l_i == 0 (trivial with u_i >= 0).
            if bound.lower() < 0.0 {
                let l = Coefficient::try_from(bound.lower())
                    .expect("planner guaranteed finite non-zero lower bound");
                let f = (Linear::single_term(LinearMonomial::Variable(y_id), l)
                    + Linear::single_term(LinearMonomial::Variable(*x_id), coeff!(-1.0)))?;
                let new_id = self.insert_sos1_generated_constraint(
                    id,
                    Constraint::less_than_or_equal_to_zero(Function::from(f)),
                );
                new_constraint_ids.push(new_id);
            }
        }

        // Cardinality sum: sum_i y_i - 1 <= 0.
        //
        // Skip emitting it for an empty SOS1, since `0 + (-1) <= 0` is the trivially
        // satisfied tautology `-1 <= 0` and would only inflate the constraint count.
        // Empty SOS1 constraints are rejected at `Instance::build` time, so this
        // branch is defensive: it covers callers that bypass the builder (e.g.
        // future preprocessing that shrinks a SOS1 to empty).
        if !indicators.is_empty() {
            let sum = indicators
                .values()
                .try_fold(Linear::zero(), |acc, v| acc + linear!(v.into_inner()))?;
            let cardinality = Function::from((sum + Linear::from(coeff!(-1.0)))?);
            let new_id = self.insert_sos1_generated_constraint(
                id,
                Constraint::less_than_or_equal_to_zero(cardinality),
            );
            new_constraint_ids.push(new_id);
        }

        // Move SOS1 to inactive with a listing of the new constraint IDs.
        let mut parameters = fnv::FnvHashMap::default();
        let constraint_ids_str = new_constraint_ids
            .iter()
            .map(|id| id.into_inner().to_string())
            .collect::<Vec<_>>()
            .join(",");
        parameters.insert("constraint_ids".to_string(), constraint_ids_str);
        self.sos1_constraint_collection
            .deactivate(
                id,
                InactiveConstraintMetadata {
                    skip_feasibility_check: false,
                    reason: "ommx.Instance.convert_sos1_to_constraints".to_string(),
                    parameters,
                },
            )
            .expect("SOS1 id was present when the plan was built and hasn't been touched since");

        Ok(new_constraint_ids)
    }

    fn insert_sos1_generated_constraint(
        &mut self,
        sos1_id: Sos1ConstraintID,
        constraint: Constraint,
    ) -> ConstraintID {
        let new_id = self
            .next_constraint_number()
            .expect("batch ID capacity was validated before mutation")
            .into();
        let context = ConstraintContext {
            provenance: vec![Provenance::Sos1Constraint(sos1_id)],
            ..Default::default()
        };
        self.constraint_collection
            .insert_active_with_context(new_id, constraint, context)
            .expect("new_id was allocated by the instance");
        new_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{constraint::Equality, sos1_constraint::Sos1Constraint, DecisionVariable, Sense};
    use ::approx::assert_abs_diff_eq;
    use maplit::btreemap;
    use std::collections::{BTreeMap, BTreeSet};

    /// Build an instance with binary x0, x1 and a SOS1 over {x0, x1}.
    fn binary_sos1_instance() -> Instance {
        let decision_variables = btreemap! {
            VariableID::from(0) => DecisionVariable::binary(),
            VariableID::from(1) => DecisionVariable::binary(),
        };
        let vars: BTreeSet<_> = [0u64, 1].into_iter().map(VariableID::from).collect();
        let sos1 = Sos1Constraint::new(vars).unwrap();

        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0) + linear!(1)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(5), sos1)]))
            .build()
            .unwrap()
    }

    /// Build an instance with a single integer x0 in [-2, 3] and a SOS1 over just {x0}.
    fn integer_sos1_instance(lower: f64, upper: f64) -> Instance {
        let dv = DecisionVariable::new(
            Kind::Integer,
            Bound::new(lower, upper).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let vars: BTreeSet<_> = [VariableID::from(0)].into_iter().collect();
        let sos1 = Sos1Constraint::new(vars).unwrap();
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(9), sos1)]))
            .build()
            .unwrap()
    }

    #[test]
    fn binary_sos1_reuses_variables_and_emits_only_cardinality() {
        // All-binary SOS1 reduces to `sum(x_i) - 1 <= 0` with no new variables and no Big-M pair.
        let mut instance = binary_sos1_instance();
        let before_var_count = instance.decision_variables.len();

        let new_ids = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(5))
            .unwrap();

        assert_eq!(new_ids.len(), 1, "binary SOS1 should emit only cardinality");
        assert_eq!(
            instance.decision_variables.len(),
            before_var_count,
            "no new indicators for binary reuse"
        );

        let cardinality = instance.active_constraints().get(&new_ids[0]).unwrap();
        assert_eq!(cardinality.equality, Equality::LessThanOrEqualToZero);
        let expected = Function::from(
            ((linear!(0) + linear!(1)).unwrap() + Linear::from(coeff!(-1.0))).unwrap(),
        );
        assert_abs_diff_eq!(cardinality.function(), &expected);
        assert_eq!(
            instance
                .constraint_collection()
                .context()
                .provenance(new_ids[0]),
            &[Provenance::Sos1Constraint(Sos1ConstraintID::from(5))]
        );

        // Original SOS1 is recorded as inactive with the new constraint ID.
        assert!(instance.active_sos1_constraints().is_empty());
        let (_, reason) = instance
            .inactive_sos1_constraints()
            .get(&Sos1ConstraintID::from(5))
            .expect("SOS1 should be retained as inactive");
        assert_eq!(reason.reason, "ommx.Instance.convert_sos1_to_constraints");
        assert_eq!(
            reason.parameters.get("constraint_ids").map(String::as_str),
            Some(new_ids[0].into_inner().to_string().as_str())
        );
    }

    #[test]
    fn integer_sos1_generates_bigm_pair_and_cardinality() {
        // x0 in [-2, 3]: both upper (u=3) and lower (l=-2) Big-M emitted.
        // Expected order: upper, lower, cardinality.
        let mut instance = integer_sos1_instance(-2.0, 3.0);
        let new_ids = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap();
        assert_eq!(new_ids.len(), 3);

        // A fresh binary indicator was added. Its ID is the next available after x0.
        let y_id = VariableID::from(1);
        let y = instance
            .decision_variables
            .get(&y_id)
            .expect("fresh indicator should exist");
        assert_eq!(y.kind(), Kind::Binary);
        assert_eq!(
            instance.variable_labels().name(y_id),
            Some("ommx.sos1_indicator")
        );

        // Upper Big-M: x0 - 3 y == x0 + (-3) y <= 0
        let upper = instance.active_constraints().get(&new_ids[0]).unwrap();
        let expected_upper = Function::from(
            ((Linear::zero() + linear!(0)).unwrap()
                + Linear::single_term(LinearMonomial::Variable(y_id), coeff!(-3.0)))
            .unwrap(),
        );
        assert_abs_diff_eq!(upper.function(), &expected_upper);

        // Lower Big-M: -2 y - x0 <= 0
        let lower = instance.active_constraints().get(&new_ids[1]).unwrap();
        let expected_lower = Function::from(
            Linear::single_term(LinearMonomial::Variable(y_id), coeff!(-2.0))
                + Linear::single_term(LinearMonomial::Variable(VariableID::from(0)), coeff!(-1.0)),
        );
        assert_abs_diff_eq!(lower.function(), &expected_lower);

        // Cardinality: y - 1 <= 0
        let card = instance.active_constraints().get(&new_ids[2]).unwrap();
        let expected_card = Function::from(
            ((Linear::zero() + linear!(y_id.into_inner())).unwrap() + Linear::from(coeff!(-1.0)))
                .unwrap(),
        );
        assert_abs_diff_eq!(card.function(), &expected_card);

        // `constraint_ids` parameter on inactive reason lists all three in insertion order.
        let (_, reason) = instance
            .inactive_sos1_constraints()
            .get(&Sos1ConstraintID::from(9))
            .unwrap();
        let expected_ids = new_ids
            .iter()
            .map(|id| id.into_inner().to_string())
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            reason.parameters.get("constraint_ids").map(String::as_str),
            Some(expected_ids.as_str())
        );
    }

    #[test]
    fn trivial_bigm_sides_are_skipped() {
        // x0 in [0, 3]: lower l=0 skips the lower Big-M constraint; only upper + cardinality.
        let mut instance = integer_sos1_instance(0.0, 3.0);
        let new_ids = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap();
        assert_eq!(
            new_ids.len(),
            2,
            "l=0 should skip lower Big-M and emit only upper + cardinality"
        );
    }

    #[test]
    fn infinite_bound_is_rejected_without_mutation() {
        // Continuous x0 with default (infinite) bound cannot be Big-M converted.
        let dv = DecisionVariable::continuous();
        let vars: BTreeSet<_> = [VariableID::from(0)].into_iter().collect();
        let sos1 = Sos1Constraint::new(vars).unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(9), sos1)]))
            .build()
            .unwrap();
        let before_vars = instance.decision_variables.clone();
        let before_constraints = instance.active_constraints().clone();

        let err = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap_err();
        assert!(err.to_string().contains("non-finite"));

        // State unchanged: no new variables or constraints were allocated on the failure path.
        assert_eq!(instance.decision_variables, before_vars);
        assert_eq!(instance.active_constraints(), &before_constraints);
        assert!(!instance.active_sos1_constraints().is_empty());
    }

    #[test]
    fn bound_excluding_zero_is_rejected() {
        // x0 in [1, 3]: y=0 -> x0=0 is infeasible; bail.
        let mut instance = integer_sos1_instance(1.0, 3.0);
        let err = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap_err();
        assert!(err.to_string().contains("excludes 0"));
    }

    #[test]
    fn semi_variables_are_rejected() {
        // Kind::SemiInteger / SemiContinuous carry a split {0} ∪ [l, u] domain that
        // isn't uniformly implemented across the codebase; Big-M conversion is
        // explicitly not supported for them and must error before mutation.
        for dv in [
            DecisionVariable::semi_integer(),
            DecisionVariable::semi_continuous(),
        ] {
            let kind = dv.kind();
            let sos1 =
                Sos1Constraint::new([VariableID::from(0)].into_iter().collect::<BTreeSet<_>>())
                    .unwrap();
            let mut instance = Instance::builder()
                .sense(Sense::Minimize)
                .objective(Function::from(linear!(0)))
                .decision_variables(btreemap! { VariableID::from(0) => dv })
                .active_constraints(BTreeMap::new())
                .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(9), sos1)]))
                .build()
                .unwrap();
            let before_constraints = instance.active_constraints().clone();

            let err = instance
                .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
                .unwrap_err();
            let msg = err.to_string();
            assert!(
                msg.contains("semi-continuous") && msg.contains("not supported"),
                "expected not-supported error for {kind:?}, got: {msg}"
            );
            // Error is raised before any mutation: active SOS1 still present, no new constraints.
            assert!(instance
                .active_sos1_constraints()
                .contains_key(&Sos1ConstraintID::from(9)));
            assert_eq!(instance.active_constraints(), &before_constraints);
        }
    }

    #[test]
    fn missing_id_errors_without_mutating_state() {
        let mut instance = binary_sos1_instance();
        let before_sos1 = instance.active_sos1_constraints().clone();
        let before_constraints = instance.active_constraints().clone();

        let err = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(999))
            .unwrap_err();
        assert!(err.to_string().contains("999"));

        assert_eq!(instance.active_sos1_constraints(), &before_sos1);
        assert_eq!(instance.active_constraints(), &before_constraints);
    }

    #[test]
    fn bulk_conversion_returns_per_sos1_ids() {
        // Two disjoint SOS1 constraints, both binary — bulk call produces one entry each.
        let decision_variables = btreemap! {
            VariableID::from(0) => DecisionVariable::binary(),
            VariableID::from(1) => DecisionVariable::binary(),
            VariableID::from(2) => DecisionVariable::binary(),
            VariableID::from(3) => DecisionVariable::binary(),
        };
        let a = Sos1Constraint::new(
            [VariableID::from(0), VariableID::from(1)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let b = Sos1Constraint::new(
            [VariableID::from(2), VariableID::from(3)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0) + linear!(2)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([
                (Sos1ConstraintID::from(1), a),
                (Sos1ConstraintID::from(2), b),
            ]))
            .build()
            .unwrap();

        let result = instance.convert_all_sos1_to_constraints().unwrap();
        assert_eq!(result.len(), 2);
        for new_ids in result.values() {
            assert_eq!(new_ids.len(), 1); // all-binary: only cardinality
            assert!(instance.active_constraints().contains_key(&new_ids[0]));
        }
        assert!(instance.active_sos1_constraints().is_empty());
        assert_eq!(instance.inactive_sos1_constraints().len(), 2);
    }

    #[test]
    fn empty_sos1_constraint_is_rejected_at_build() {
        // An empty Sos1Constraint carries no variables to constrain, so the
        // Big-M cardinality constraint would degenerate to the tautology `-1 <= 0`.
        // The builder should reject empty SOS1 instead of letting it through.
        let dv = DecisionVariable::binary();
        let empty_sos1 = Sos1Constraint {
            variables: BTreeSet::new(),
            stage: crate::Sos1CreatedData,
        };
        let err = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0)))
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(42), empty_sos1)]))
            .build()
            .unwrap_err();
        let msg = err.to_string();
        assert!(matches!(
            err.downcast_ref::<crate::Sos1ConstraintError>(),
            Some(crate::Sos1ConstraintError::EmptyVariables)
        ));
        assert!(
            msg.contains("no variables") && msg.contains("42"),
            "expected EmptySos1Constraint error mentioning the id, got: {msg}"
        );
    }

    #[test]
    fn bulk_conversion_is_atomic_on_error() {
        // Two SOS1 constraints: the first valid (binary reuse), the second invalid
        // (continuous with default, infinite bound). The bulk call must fail
        // without applying the valid one either.
        let decision_variables = btreemap! {
            VariableID::from(0) => DecisionVariable::binary(),
            VariableID::from(1) => DecisionVariable::binary(),
            VariableID::from(2) => DecisionVariable::continuous(),
        };
        let valid = Sos1Constraint::new(
            [VariableID::from(0), VariableID::from(1)]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let invalid =
            Sos1Constraint::new([VariableID::from(2)].into_iter().collect::<BTreeSet<_>>())
                .unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(0) + linear!(2)))
            .decision_variables(decision_variables)
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([
                (Sos1ConstraintID::from(1), valid),
                (Sos1ConstraintID::from(2), invalid),
            ]))
            .build()
            .unwrap();
        let before_sos1 = instance.active_sos1_constraints().clone();
        let before_vars = instance.decision_variables.clone();
        let before_constraints = instance.active_constraints().clone();

        let err = instance.convert_all_sos1_to_constraints().unwrap_err();
        assert!(err.to_string().contains("non-finite"));

        // Atomicity: the earlier valid SOS1 must not have been converted either.
        assert_eq!(instance.active_sos1_constraints(), &before_sos1);
        assert_eq!(instance.decision_variables, before_vars);
        assert_eq!(instance.active_constraints(), &before_constraints);
        assert!(instance.inactive_sos1_constraints().is_empty());
    }

    #[test]
    fn conversion_is_atomic_when_fresh_indicator_ids_are_exhausted() {
        let dv = DecisionVariable::new(
            Kind::Integer,
            Bound::new(-1.0, 1.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let last_existing_id = VariableID::from(u64::MAX - 1);
        let sos1 = Sos1Constraint::new(
            [VariableID::from(0), last_existing_id]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! {
                VariableID::from(0) => dv.clone(),
                last_existing_id => dv,
            })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(9), sos1)]))
            .build()
            .unwrap();
        let before = instance.clone();

        let err = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap_err();

        assert!(matches!(
            err.downcast_ref::<crate::DecisionVariableError>(),
            Some(crate::DecisionVariableError::NoAvailableID)
        ));
        assert_eq!(instance, before);
    }

    #[test]
    fn bulk_conversion_is_atomic_when_fresh_indicator_ids_are_exhausted() {
        let dv = DecisionVariable::new(
            Kind::Integer,
            Bound::new(-1.0, 1.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let last_existing_id = VariableID::from(u64::MAX - 1);
        let first = Sos1Constraint::new([VariableID::from(0)].into_iter().collect()).unwrap();
        let second = Sos1Constraint::new([last_existing_id].into_iter().collect()).unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! {
                VariableID::from(0) => dv.clone(),
                last_existing_id => dv,
            })
            .active_constraints(BTreeMap::new())
            .active_sos1_constraints(BTreeMap::from([
                (Sos1ConstraintID::from(8), first),
                (Sos1ConstraintID::from(9), second),
            ]))
            .build()
            .unwrap();
        let before = instance.clone();

        let err = instance.convert_all_sos1_to_constraints().unwrap_err();

        assert!(matches!(
            err.downcast_ref::<crate::DecisionVariableError>(),
            Some(crate::DecisionVariableError::NoAvailableID)
        ));
        assert_eq!(instance, before);
    }

    #[test]
    fn conversion_can_use_the_last_regular_constraint_ids() {
        let dv = DecisionVariable::new(
            Kind::Integer,
            Bound::new(-1.0, 1.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let sos1 = Sos1Constraint::new([VariableID::from(0)].into_iter().collect()).unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::from([(
                ConstraintID::from(u64::MAX - 3),
                Constraint::equal_to_zero(Function::Zero),
            )]))
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(9), sos1)]))
            .build()
            .unwrap();

        let ids = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap();

        assert_eq!(
            ids,
            vec![
                ConstraintID::from(u64::MAX - 2),
                ConstraintID::from(u64::MAX - 1),
                ConstraintID::from(u64::MAX),
            ]
        );
    }

    #[test]
    fn conversion_is_atomic_when_regular_constraint_ids_are_exhausted() {
        let dv = DecisionVariable::new(
            Kind::Integer,
            Bound::new(-1.0, 1.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let sos1 = Sos1Constraint::new([VariableID::from(0)].into_iter().collect()).unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! { VariableID::from(0) => dv })
            .active_constraints(BTreeMap::from([(
                ConstraintID::from(u64::MAX),
                Constraint::equal_to_zero(Function::Zero),
            )]))
            .active_sos1_constraints(BTreeMap::from([(Sos1ConstraintID::from(9), sos1)]))
            .build()
            .unwrap();
        let before = instance.clone();

        let err = instance
            .convert_sos1_to_constraints(Sos1ConstraintID::from(9))
            .unwrap_err();

        assert!(err.to_string().contains("Cannot allocate"));
        assert_eq!(instance, before);
    }

    #[test]
    fn bulk_conversion_is_atomic_when_regular_constraint_ids_are_exhausted() {
        let integer_variable = DecisionVariable::new(
            Kind::Integer,
            Bound::new(-1.0, 1.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let binary_sos1 = Sos1Constraint::new([VariableID::from(0)].into_iter().collect()).unwrap();
        let integer_sos1 =
            Sos1Constraint::new([VariableID::from(1)].into_iter().collect()).unwrap();
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! {
                VariableID::from(0) => DecisionVariable::binary(),
                VariableID::from(1) => integer_variable,
            })
            .active_constraints(BTreeMap::from([(
                ConstraintID::from(u64::MAX),
                Constraint::equal_to_zero(Function::Zero),
            )]))
            .active_sos1_constraints(BTreeMap::from([
                (Sos1ConstraintID::from(8), binary_sos1),
                (Sos1ConstraintID::from(9), integer_sos1),
            ]))
            .build()
            .unwrap();
        let before = instance.clone();

        let err = instance.convert_all_sos1_to_constraints().unwrap_err();

        assert!(err.to_string().contains("Cannot allocate"));
        assert_eq!(instance, before);
    }
}
