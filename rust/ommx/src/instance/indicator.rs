use super::Instance;
use crate::{
    constraint::{
        ConstraintContext, ConstraintID, Equality, InactiveConstraintMetadata, Provenance,
    },
    indicator_constraint::IndicatorConstraintID,
    ATol, Bounds, Coefficient, Constraint, Evaluate, Kind, Linear, LinearMonomial,
};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// Big-M sides planned for a single indicator constraint.
#[derive(Debug, Clone)]
struct IndicatorPlan {
    generated_constraints: Vec<Constraint>,
}

impl Instance {
    #[cfg_attr(doc, katexit::katexit)]
    /// Convert an indicator constraint to regular constraints using the Big-M method.
    ///
    /// An indicator constraint `$y = 1 \Rightarrow f(x) \leq 0$` (or `$= 0$`) with
    /// binary $y$ is encoded with upper / lower Big-M sides computed from the interval
    /// bounds of $f(x)$:
    ///
    /// $$
    /// f(x) + u y - u \leq 0, \qquad -f(x) - l y + l \leq 0,
    /// $$
    ///
    /// where $u \geq \sup f(x)$ and $l \leq \inf f(x)$ are taken from
    /// [`Function::evaluate_bound`] over the decision variables' bounds.
    ///
    /// For activation at zero, the sides are `f(x) - u y <= 0` and
    /// `-f(x) + l y <= 0`.
    ///
    /// Side emission rules:
    /// - For [`Equality::LessThanOrEqualToZero`], only the upper side is considered.
    ///   It is emitted only if $u > 0$; otherwise $f(x) \leq 0$ is already implied by
    ///   the variable bounds and the constraint is redundant.
    /// - For [`Equality::EqualToZero`], both sides are considered independently.
    ///   The upper side is emitted iff $u > 0$ and the lower side iff $l < 0$.
    ///
    /// When an equality side is skipped, the remaining constraints still enforce the
    /// implication correctly because the skipped inequality is already implied by the
    /// variable bounds:
    /// - If $u \leq 0$, the bound $f(x) \leq u \leq 0$ substitutes for the skipped
    ///   upper side. If $l < 0$ is also emitted, it gives $f(x) \geq 0$ at $y = 1$,
    ///   which combined with $f(x) \leq u$ forces $f(x) = 0$ when $u = 0$ or renders
    ///   $y = 1$ infeasible when $u < 0$ (correctly reflecting that $f(x) = 0$ has no
    ///   solution under the given bounds).
    /// - Symmetrically for $l \geq 0$ with the lower side skipped.
    /// - If both $u = 0$ and $l = 0$, the interval bound says $f(x) \equiv 0$, so the
    ///   equality holds vacuously for every $y$ and nothing needs to be emitted.
    ///
    /// Returns the [`ConstraintID`]s of the newly created regular constraints in
    /// insertion order (upper side first if emitted, then lower side).
    ///
    /// Errors if the function's bound is non-finite on a side that would need to be
    /// emitted: `upper` must be finite, and additionally `lower` must be finite for
    /// equality indicators. Also errors if $f(x)$ references a variable of kind
    /// [`Kind::SemiInteger`] or [`Kind::SemiContinuous`]: their split domain
    /// $\{0\} \cup [l, u]$ is not uniformly implemented across the codebase, and
    /// [`Function::evaluate_bound`] over $[l, u]$ alone can under-bound $\sup f$
    /// when $0 \notin [l, u]$. Insufficient regular-constraint ID capacity also
    /// returns an error. The instance is not mutated on error — all validation
    /// happens before any constraints are inserted.
    ///
    /// If the indicator variable $y$ itself appears in $f(x)$, the interval bound
    /// treats it as a free binary in $[0, 1]$; the resulting Big-M is still a valid
    /// (possibly loose) over-approximation and the implication is preserved.
    /// `atol` controls zero-sensitive operations in that interval bound. The
    /// Big-M identities assume that $y$ is exactly 0 or 1; this operation does
    /// not canonicalize an approximate solver value near either endpoint.
    ///
    /// The original indicator constraint is moved to
    /// [`Instance::inactive_indicator_constraints`] with
    /// `reason = "ommx.Instance.convert_indicator_to_constraint"` and a
    /// `constraint_ids` parameter listing the new regular constraint IDs
    /// (comma-separated in insertion order; empty when nothing is emitted).
    /// To trace a generated solver row back to the original model, read its
    /// [`Provenance::IndicatorConstraint`] entry in [`Self::constraint_context`];
    /// it names the original indicator ID.
    pub fn convert_indicator_to_constraint(
        &mut self,
        id: IndicatorConstraintID,
        atol: ATol,
    ) -> Result<Vec<ConstraintID>> {
        let plan = self.plan_indicator_conversion(id, atol)?;
        self.ensure_constraint_id_capacity(plan.generated_constraints.len())?;
        self.apply_indicator_conversion(id, plan)
    }

    /// Convert every active indicator constraint to regular constraints using Big-M.
    ///
    /// See [`Self::convert_indicator_to_constraint`] for the conversion rule.
    /// `atol` has the same meaning as in the single-constraint conversion.
    ///
    /// This is atomic: every active indicator and the total generated-ID
    /// capacity are validated before any conversion. If validation fails, for
    /// example because a required bound is non-finite or the ID capacity is
    /// insufficient, the instance is left unchanged.
    ///
    /// Returns a map from each original [`IndicatorConstraintID`] to the IDs of the
    /// regular constraints it produced.
    pub fn convert_all_indicators_to_constraints(
        &mut self,
        atol: ATol,
    ) -> Result<BTreeMap<IndicatorConstraintID, Vec<ConstraintID>>> {
        let ids: Vec<_> = self
            .indicator_constraint_collection
            .active()
            .keys()
            .copied()
            .collect();
        let mut all_plans: Vec<(IndicatorConstraintID, IndicatorPlan)> =
            Vec::with_capacity(ids.len());
        for id in ids {
            let plan = self.plan_indicator_conversion(id, atol)?;
            all_plans.push((id, plan));
        }
        let generated_constraint_count =
            all_plans
                .iter()
                .try_fold(0usize, |total, (_, plan)| -> Result<usize> {
                    total
                        .checked_add(plan.generated_constraints.len())
                        .ok_or_else(|| {
                            crate::error!(
                                "Indicator conversion would generate too many regular constraints"
                            )
                        })
                })?;
        self.ensure_constraint_id_capacity(generated_constraint_count)?;
        let mut result = BTreeMap::new();
        for (id, plan) in all_plans {
            result.insert(id, self.apply_indicator_conversion(id, plan)?);
        }
        Ok(result)
    }

    /// Validate a single indicator constraint and build its conversion plan.
    ///
    /// Read-only: never mutates `self`. Errors before producing any plan if the
    /// indicator is missing or if `Function::evaluate_bound` returns a non-finite
    /// bound on a side that would need to be emitted.
    fn plan_indicator_conversion(
        &self,
        id: IndicatorConstraintID,
        atol: ATol,
    ) -> Result<IndicatorPlan> {
        let ic = self
            .indicator_constraint_collection
            .active()
            .get(&id)
            .with_context(|| format!("Indicator constraint with ID {id:?} not found"))?;
        let function = ic.function().clone();
        let equality = ic.equality;
        let indicator_variable = ic.indicator_variable;

        // Semi-continuous / semi-integer variables carry a split domain `{0} ∪ [l, u]`
        // that the rest of the codebase does not yet treat uniformly. `evaluate_bound`
        // would compute `sup/inf f` over the `[l, u]` piece only, silently missing the
        // `{0}` piece when `0 ∉ [l, u]`; this can under-bound `u` (e.g. `f = -x + 0.5`
        // with `x ∈ {0} ∪ [2, 5]` gives interval `u = -1.5` but true `sup f = 0.5`),
        // causing the upper Big-M to be wrongly skipped. Reject these kinds explicitly,
        // matching `convert_sos1_to_constraints`.
        //
        // Collect the body's bounds during validation to avoid scanning the
        // entire variable table for each indicator.
        let mut bounds = Bounds::new();
        for var_id in function.required_ids() {
            let dv = self.decision_variables.get(&var_id).with_context(|| {
                format!(
                    "Decision variable {var_id:?} referenced by indicator constraint {id:?} not found"
                )
            })?;
            if matches!(dv.kind(), Kind::SemiInteger | Kind::SemiContinuous) {
                bail!(
                    "Cannot convert indicator constraint {id:?} with Big-M: variable {var_id:?} has kind {:?}; semi-continuous / semi-integer variables are not supported",
                    dv.kind()
                );
            }
            bounds.insert(var_id, dv.bound());
        }

        let fbound = function.evaluate_bound(&bounds, atol)?;

        // Upper side is always considered. Require a finite upper bound.
        let upper_val = fbound.upper();
        if !upper_val.is_finite() {
            bail!(
                "Cannot convert indicator constraint {id:?} with Big-M: function has non-finite upper bound {upper_val}"
            );
        }
        let upper_big_m = if upper_val > 0.0 {
            Some(Coefficient::try_from(upper_val).expect("finite positive upper bound"))
        } else {
            None
        };

        // Lower side is only relevant for equality indicators.
        let lower_big_m = match equality {
            Equality::EqualToZero => {
                let lower_val = fbound.lower();
                if !lower_val.is_finite() {
                    bail!(
                        "Cannot convert indicator constraint {id:?} with Big-M: function has non-finite lower bound {lower_val}"
                    );
                }
                if lower_val < 0.0 {
                    Some(Coefficient::try_from(lower_val).expect("finite negative lower bound"))
                } else {
                    None
                }
            }
            Equality::LessThanOrEqualToZero => None,
        };

        let mut generated_constraints = Vec::new();

        if let Some(u) = upper_big_m {
            // f(x) <= u * inactive_literal, with inactive_literal = y or 1-y.
            let f = (function.clone()
                + Linear::single_term(
                    LinearMonomial::Variable(indicator_variable),
                    if ic.trigger_value == crate::IndicatorTriggerValue::Zero {
                        -u
                    } else {
                        u
                    },
                ))?;
            let f = if ic.trigger_value == crate::IndicatorTriggerValue::Zero {
                f
            } else {
                (f + Linear::from(-u))?
            };
            generated_constraints.push(Constraint::less_than_or_equal_to_zero(f));
        }

        if let Some(l) = lower_big_m {
            // -f(x) <= -l * inactive_literal.
            let neg_l = -l;
            let f = (-function.clone()
                + Linear::single_term(
                    LinearMonomial::Variable(indicator_variable),
                    if ic.trigger_value == crate::IndicatorTriggerValue::Zero {
                        l
                    } else {
                        neg_l
                    },
                ))?;
            let f = if ic.trigger_value == crate::IndicatorTriggerValue::Zero {
                f
            } else {
                (f + Linear::from(l))?
            };
            generated_constraints.push(Constraint::less_than_or_equal_to_zero(f));
        }

        Ok(IndicatorPlan {
            generated_constraints,
        })
    }

    /// Apply a pre-validated indicator conversion plan.
    ///
    fn apply_indicator_conversion(
        &mut self,
        id: IndicatorConstraintID,
        plan: IndicatorPlan,
    ) -> Result<Vec<ConstraintID>> {
        let mut new_ids: Vec<ConstraintID> = Vec::with_capacity(plan.generated_constraints.len());

        for constraint in plan.generated_constraints {
            let new_id = self.insert_indicator_generated_constraint(id, constraint);
            new_ids.push(new_id);
        }

        let mut parameters = fnv::FnvHashMap::default();
        let constraint_ids_str = new_ids
            .iter()
            .map(|id| id.into_inner().to_string())
            .collect::<Vec<_>>()
            .join(",");
        parameters.insert("constraint_ids".to_string(), constraint_ids_str);
        self.indicator_constraint_collection
            .deactivate(
                id,
                InactiveConstraintMetadata {
                    skip_feasibility_check: false,
                    reason: "ommx.Instance.convert_indicator_to_constraint".to_string(),
                    parameters,
                },
            )
            .expect(
                "indicator id was present when the plan was built and hasn't been touched since",
            );

        Ok(new_ids)
    }

    fn insert_indicator_generated_constraint(
        &mut self,
        indicator_id: IndicatorConstraintID,
        constraint: Constraint,
    ) -> ConstraintID {
        let new_id = self
            .next_constraint_number()
            .expect("batch ID capacity was validated before mutation")
            .into();
        let context = ConstraintContext {
            provenance: vec![Provenance::IndicatorConstraint(indicator_id)],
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
    use crate::{
        coeff, indicator_constraint::IndicatorConstraint, linear, v1::State, Bound,
        DecisionVariable, Function, Kind, Sense, VariableID,
    };
    use ::approx::assert_abs_diff_eq;
    use maplit::btreemap;
    use std::collections::BTreeMap;

    /// Build an instance with one binary indicator `y` (id=10) and a continuous
    /// `x` (id=1) with the given bound, plus a single indicator constraint
    /// `y = 1 → f(x) <equality> 0` (function provided by the caller).
    fn single_indicator_instance(
        x_bound: Bound,
        equality: Equality,
        function: Function,
    ) -> Instance {
        let x = DecisionVariable::new(Kind::Continuous, x_bound, crate::ATol::default()).unwrap();
        let y = DecisionVariable::binary();

        let ic = IndicatorConstraint::new(
            VariableID::from(10),
            equality,
            function,
            crate::IndicatorTriggerValue::One,
        );

        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(btreemap! {
                VariableID::from(1) => x,
                VariableID::from(10) => y,
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(IndicatorConstraintID::from(7), ic)]))
            .build()
            .unwrap()
    }

    #[test]
    fn inequality_emits_only_upper_bigm() {
        // y=1 → (x - 2) <= 0, with x in [0, 5]: upper bound of f = x - 2 is 3, lower is -2.
        // Inequality only considers the upper side → emit 1 constraint `f + 3 y - 3 <= 0`.
        let f = Function::from(linear!(1) + coeff!(-2.0));
        let mut instance = single_indicator_instance(
            Bound::new(0.0, 5.0).unwrap(),
            Equality::LessThanOrEqualToZero,
            f,
        );

        let new_ids = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), ATol::default())
            .unwrap();
        assert_eq!(new_ids.len(), 1);

        let c = instance.active_constraints().get(&new_ids[0]).unwrap();
        assert_eq!(c.equality, Equality::LessThanOrEqualToZero);
        let expected = Function::from(
            ((linear!(1)
                + Linear::single_term(
                    LinearMonomial::Variable(VariableID::from(10)),
                    coeff!(3.0),
                ))
            .unwrap()
                + coeff!(-5.0))
            .unwrap(), // (-2) [original] + (-3) [big-M constant] = -5
        );
        assert_abs_diff_eq!(c.function(), &expected);
        assert_eq!(
            instance
                .constraint_collection()
                .context()
                .provenance(new_ids[0]),
            &[Provenance::IndicatorConstraint(
                IndicatorConstraintID::from(7)
            )]
        );

        // Original indicator moved to inactive with expected reason + constraint_ids.
        assert!(instance.active_indicator_constraints().is_empty());
        let (_, reason) = instance
            .inactive_indicator_constraints()
            .get(&IndicatorConstraintID::from(7))
            .expect("indicator retained as inactive");
        assert_eq!(
            reason.reason,
            "ommx.Instance.convert_indicator_to_constraint"
        );
        assert_eq!(
            reason.parameters.get("constraint_ids").map(String::as_str),
            Some(new_ids[0].into_inner().to_string().as_str())
        );
    }

    #[test]
    fn equality_emits_both_sides_when_bounds_straddle_zero() {
        // y=1 → (x - 2) = 0, with x in [0, 5]: upper = 3, lower = -2.
        // Equality emits upper (u=3) and lower (l=-2) sides in that order.
        let f = Function::from(linear!(1) + coeff!(-2.0));
        let mut instance =
            single_indicator_instance(Bound::new(0.0, 5.0).unwrap(), Equality::EqualToZero, f);

        let new_ids = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), ATol::default())
            .unwrap();
        assert_eq!(new_ids.len(), 2);

        // Upper: (x - 2) + 3 y - 3 = x + 3 y - 5
        let upper = instance.active_constraints().get(&new_ids[0]).unwrap();
        assert_eq!(upper.equality, Equality::LessThanOrEqualToZero);
        let expected_upper = Function::from(
            ((linear!(1)
                + Linear::single_term(
                    LinearMonomial::Variable(VariableID::from(10)),
                    coeff!(3.0),
                ))
            .unwrap()
                + coeff!(-5.0))
            .unwrap(),
        );
        assert_abs_diff_eq!(upper.function(), &expected_upper);

        // Lower: -(x - 2) - (-2) y + (-2) = -x + 2 + 2 y - 2 = -x + 2 y
        let lower = instance.active_constraints().get(&new_ids[1]).unwrap();
        assert_eq!(lower.equality, Equality::LessThanOrEqualToZero);
        let expected_lower = Function::from(
            Linear::single_term(LinearMonomial::Variable(VariableID::from(1)), coeff!(-1.0))
                + Linear::single_term(LinearMonomial::Variable(VariableID::from(10)), coeff!(2.0)),
        );
        assert_abs_diff_eq!(lower.function(), &expected_lower);
    }

    #[test]
    fn indicator_bounds_include_the_trigger_when_used_in_the_body() {
        // y = 1 implies |x| + y <= 2. With x in [-3, 2] the upper bound is
        // 3 + 1 - 2 = 2, since y is a free binary during interval evaluation.
        let body = (Function::from(linear!(1)).abs() + Function::from(linear!(10))).unwrap();
        let body = (body - coeff!(2.0)).unwrap();
        let mut instance = single_indicator_instance(
            Bound::new(-3.0, 2.0).unwrap(),
            Equality::LessThanOrEqualToZero,
            body,
        );
        let atol = ATol::default();
        let ids = instance
            .convert_all_indicators_to_constraints(atol)
            .unwrap();
        let rows = &ids[&IndicatorConstraintID::from(7)];
        assert_eq!(rows.len(), 1);
        let lowered = instance.active_constraints()[&rows[0]].function();
        for (y, expected) in [(0.0, -1.0), (1.0, 2.0)] {
            let state = State::from_iter([(1, -3.0), (10, y)]);
            assert_abs_diff_eq!(lowered.evaluate(&state, atol).unwrap(), expected);
        }
    }

    #[test]
    fn equality_bound_uses_the_same_atol_as_evaluation() {
        // With this tolerance, signum(1e-8) is zero and the Indicator body is
        // -0.5. The lower Big-M side must therefore be emitted. Computing the
        // bound with exact-zero signum semantics would emit only the upper side,
        // which accepts this state after evaluation classifies signum(1e-8) as 0.
        let atol = ATol::new(1e-6).unwrap();
        let f = (Function::from(linear!(1)).signum() + coeff!(-0.5)).unwrap();
        let mut instance =
            single_indicator_instance(Bound::new(1e-8, 1e-8).unwrap(), Equality::EqualToZero, f);

        let new_ids = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), atol)
            .unwrap();
        assert_eq!(new_ids.len(), 1);

        let state = State::from_iter([(1, 1e-8), (10, 1.0)]);
        let evaluated = instance
            .active_constraints()
            .get(&new_ids[0])
            .unwrap()
            .evaluate(&state, atol)
            .unwrap();
        assert!(!evaluated.is_feasible(atol));
    }

    #[test]
    fn redundant_side_is_skipped() {
        // y=1 → x - 10 <= 0 with x in [0, 5]: upper = -5 <= 0, so constraint is
        // always satisfied by bounds. No big-M emitted; indicator simply deactivated.
        let f = Function::from(linear!(1) + coeff!(-10.0));
        let mut instance = single_indicator_instance(
            Bound::new(0.0, 5.0).unwrap(),
            Equality::LessThanOrEqualToZero,
            f,
        );
        let before_constraints = instance.active_constraints().clone();

        let new_ids = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), ATol::default())
            .unwrap();
        assert!(
            new_ids.is_empty(),
            "redundant indicator should emit nothing"
        );
        assert_eq!(
            instance.active_constraints(),
            &before_constraints,
            "no new constraints added for redundant indicator"
        );
        let (_, reason) = instance
            .inactive_indicator_constraints()
            .get(&IndicatorConstraintID::from(7))
            .unwrap();
        assert_eq!(
            reason.parameters.get("constraint_ids").map(String::as_str),
            Some(""),
            "constraint_ids should be empty when no big-M was emitted"
        );
    }

    #[test]
    fn infinite_bound_is_rejected_without_mutation() {
        // Continuous x with default (infinite) bound → upper side bound = +∞.
        // Conversion must bail before any mutation.
        let x = DecisionVariable::continuous();
        let y = DecisionVariable::binary();
        let ic = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1)),
            crate::IndicatorTriggerValue::One,
        );
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(btreemap! {
                VariableID::from(1) => x,
                VariableID::from(10) => y,
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(IndicatorConstraintID::from(7), ic)]))
            .build()
            .unwrap();
        let before_vars = instance.decision_variables.clone();
        let before_constraints = instance.active_constraints().clone();
        let before_indicators = instance.active_indicator_constraints().clone();

        let err = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), ATol::default())
            .unwrap_err();
        assert!(err.to_string().contains("non-finite"));

        assert_eq!(instance.decision_variables, before_vars);
        assert_eq!(instance.active_constraints(), &before_constraints);
        assert_eq!(instance.active_indicator_constraints(), &before_indicators);
    }

    #[test]
    fn side_arithmetic_overflow_is_rejected_without_mutation() {
        // y=1 → -f64::MAX * y + 1 = 0 has finite bounds, so planning reaches
        // side construction. The upper side is finite, but the lower side tries
        // to combine f64::MAX*y with f64::MAX*y and must fail before insertion.
        let y = VariableID::from(10);
        let huge_negative = Coefficient::try_from(-f64::MAX).unwrap();
        let f = (Function::from(Linear::single_term(
            LinearMonomial::Variable(y),
            huge_negative,
        )) + coeff!(1.0))
        .unwrap();
        let mut instance =
            single_indicator_instance(Bound::new(0.0, 1.0).unwrap(), Equality::EqualToZero, f);
        let before_constraints = instance.active_constraints().clone();
        let before_indicators = instance.active_indicator_constraints().clone();

        let err = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), ATol::default())
            .unwrap_err();
        assert!(err.to_string().contains("Coefficient must be finite"));

        assert_eq!(instance.active_constraints(), &before_constraints);
        assert_eq!(instance.active_indicator_constraints(), &before_indicators);
        assert!(instance.inactive_indicator_constraints().is_empty());
    }

    #[test]
    fn semi_continuous_variables_in_function_are_rejected() {
        // Regression for an issue flagged in review: semi-continuous / semi-integer
        // variables have a split domain `{0} ∪ [l, u]`. Computing `evaluate_bound`
        // over `[l, u]` alone can under-bound `sup f`, silently dropping the upper
        // Big-M. Example from the review: `x ∈ {0} ∪ [2, 5]`, `f = -x + 0.5`.
        // Interval bound gives `f ∈ [-4.5, -1.5]` (upper ≤ 0 → upper side skipped),
        // but the true `sup f = 0.5` at `x = 0` means the upper Big-M is needed.
        // Since this is unsafe, planner must reject semi kinds before using
        // `evaluate_bound`, matching `convert_sos1_to_constraints`.
        let x_semi = DecisionVariable::new(
            Kind::SemiContinuous,
            Bound::new(2.0, 5.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let y = DecisionVariable::binary();
        let ic = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            (Function::from(Linear::single_term(
                LinearMonomial::Variable(VariableID::from(1)),
                coeff!(-1.0),
            )) + coeff!(0.5))
            .unwrap(),
            crate::IndicatorTriggerValue::One,
        );
        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(btreemap! {
                VariableID::from(1) => x_semi,
                VariableID::from(10) => y,
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([(IndicatorConstraintID::from(7), ic)]))
            .build()
            .unwrap();
        let before_constraints = instance.active_constraints().clone();

        let err = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(7), ATol::default())
            .unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("semi-continuous") && msg.contains("not supported"),
            "expected semi-not-supported error, got: {msg}"
        );
        // No mutation on error.
        assert!(instance
            .active_indicator_constraints()
            .contains_key(&IndicatorConstraintID::from(7)));
        assert_eq!(instance.active_constraints(), &before_constraints);
    }

    #[test]
    fn missing_id_errors_without_mutating_state() {
        let f = Function::from(linear!(1) + coeff!(-2.0));
        let mut instance = single_indicator_instance(
            Bound::new(0.0, 5.0).unwrap(),
            Equality::LessThanOrEqualToZero,
            f,
        );
        let before_indicators = instance.active_indicator_constraints().clone();
        let before_constraints = instance.active_constraints().clone();

        let err = instance
            .convert_indicator_to_constraint(IndicatorConstraintID::from(999), ATol::default())
            .unwrap_err();
        assert!(err.to_string().contains("999"));

        assert_eq!(instance.active_indicator_constraints(), &before_indicators);
        assert_eq!(instance.active_constraints(), &before_constraints);
    }

    #[test]
    fn bulk_conversion_returns_per_indicator_ids() {
        // Two indicators on the same indicator variable, both convertible:
        // #1: y=1 → x - 2 <= 0   → 1 big-M upper
        // #2: y=1 → x - 2 = 0    → 2 big-M (upper + lower)
        let x = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(0.0, 5.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let y = DecisionVariable::binary();
        let f = || Function::from(linear!(1) + coeff!(-2.0));
        let ic_le = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            f(),
            crate::IndicatorTriggerValue::One,
        );
        let ic_eq = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::EqualToZero,
            f(),
            crate::IndicatorTriggerValue::One,
        );

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(btreemap! {
                VariableID::from(1) => x,
                VariableID::from(10) => y,
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([
                (IndicatorConstraintID::from(1), ic_le),
                (IndicatorConstraintID::from(2), ic_eq),
            ]))
            .build()
            .unwrap();

        let result = instance
            .convert_all_indicators_to_constraints(ATol::default())
            .unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[&IndicatorConstraintID::from(1)].len(), 1);
        assert_eq!(result[&IndicatorConstraintID::from(2)].len(), 2);
        assert!(instance.active_indicator_constraints().is_empty());
        assert_eq!(instance.inactive_indicator_constraints().len(), 2);
    }

    #[test]
    fn bulk_conversion_is_atomic_on_error() {
        // Two indicators: first is convertible (bounded x), second has an unbounded
        // variable in its function. The bulk call must fail without applying the
        // first one either.
        let x1 = DecisionVariable::new(
            Kind::Continuous,
            Bound::new(0.0, 5.0).unwrap(),
            crate::ATol::default(),
        )
        .unwrap();
        let x2 = DecisionVariable::continuous(); // infinite bound
        let y = DecisionVariable::binary();
        let ic_ok = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1) + coeff!(-2.0)),
            crate::IndicatorTriggerValue::One,
        );
        let ic_bad = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(2)),
            crate::IndicatorTriggerValue::One,
        );

        let mut instance = Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::from(linear!(1)))
            .decision_variables(btreemap! {
                VariableID::from(1) => x1,
                VariableID::from(2) => x2,
                VariableID::from(10) => y,
            })
            .active_constraints(BTreeMap::new())
            .active_indicator_constraints(BTreeMap::from([
                (IndicatorConstraintID::from(1), ic_ok),
                (IndicatorConstraintID::from(2), ic_bad),
            ]))
            .build()
            .unwrap();
        let before_indicators = instance.active_indicator_constraints().clone();
        let before_constraints = instance.active_constraints().clone();

        let err = instance
            .convert_all_indicators_to_constraints(ATol::default())
            .unwrap_err();
        assert!(err.to_string().contains("non-finite"));

        assert_eq!(instance.active_indicator_constraints(), &before_indicators);
        assert_eq!(instance.active_constraints(), &before_constraints);
        assert!(instance.inactive_indicator_constraints().is_empty());
    }

    fn indicator_instance_with_constraint_id(
        regular_id: u64,
        regular_is_inactive: bool,
        indicators: BTreeMap<IndicatorConstraintID, IndicatorConstraint>,
    ) -> Instance {
        let constraint_id = ConstraintID::from(regular_id);
        let constraint = Constraint::equal_to_zero(Function::Zero);
        let (constraints, inactive_constraints) = if regular_is_inactive {
            (
                BTreeMap::new(),
                BTreeMap::from([(
                    constraint_id,
                    (
                        constraint,
                        InactiveConstraintMetadata {
                            skip_feasibility_check: false,
                            reason: "test".to_string(),
                            parameters: Default::default(),
                        },
                    ),
                )]),
            )
        } else {
            (
                BTreeMap::from([(constraint_id, constraint)]),
                BTreeMap::new(),
            )
        };
        Instance::builder()
            .sense(Sense::Minimize)
            .objective(Function::Zero)
            .decision_variables(btreemap! {
                VariableID::from(1) => DecisionVariable::new(
                    Kind::Continuous,
                    Bound::new(-1.0, 1.0).unwrap(),
                    ATol::default(),
                ).unwrap(),
                VariableID::from(10) => DecisionVariable::binary(),
            })
            .active_constraints(constraints)
            .inactive_constraints(inactive_constraints)
            .active_indicator_constraints(indicators)
            .build()
            .unwrap()
    }

    #[test]
    fn equality_conversion_is_atomic_when_only_one_constraint_id_remains() {
        let id = IndicatorConstraintID::from(7);
        let indicator = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::EqualToZero,
            Function::from(linear!(1)),
            crate::IndicatorTriggerValue::One,
        );
        let mut instance = indicator_instance_with_constraint_id(
            u64::MAX - 1,
            false,
            BTreeMap::from([(id, indicator)]),
        );
        let before = instance.clone();

        let error = instance
            .convert_indicator_to_constraint(id, ATol::default())
            .unwrap_err();

        assert!(error.to_string().contains("Cannot allocate"));
        assert_eq!(instance, before);
    }

    #[test]
    fn bulk_conversion_is_atomic_when_combined_constraint_ids_do_not_fit() {
        let indicator = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::LessThanOrEqualToZero,
            Function::from(linear!(1)),
            crate::IndicatorTriggerValue::One,
        );
        let mut instance = indicator_instance_with_constraint_id(
            u64::MAX - 1,
            false,
            BTreeMap::from([
                (IndicatorConstraintID::from(7), indicator.clone()),
                (IndicatorConstraintID::from(8), indicator),
            ]),
        );
        let before = instance.clone();

        let error = instance
            .convert_all_indicators_to_constraints(ATol::default())
            .unwrap_err();

        assert!(error.to_string().contains("Cannot allocate"));
        assert_eq!(instance, before);
    }

    #[test]
    fn conversion_rejects_exhausted_active_and_inactive_constraint_ids_without_mutation() {
        let id = IndicatorConstraintID::from(7);
        for regular_is_inactive in [false, true] {
            let indicator = IndicatorConstraint::new(
                VariableID::from(10),
                Equality::LessThanOrEqualToZero,
                Function::from(linear!(1)),
                crate::IndicatorTriggerValue::One,
            );
            let mut instance = indicator_instance_with_constraint_id(
                u64::MAX,
                regular_is_inactive,
                BTreeMap::from([(id, indicator)]),
            );
            let before = instance.clone();

            let error = instance
                .convert_indicator_to_constraint(id, ATol::default())
                .unwrap_err();

            assert!(error.to_string().contains("Cannot allocate"));
            assert_eq!(instance, before);
        }
    }

    #[test]
    fn equality_conversion_can_use_the_last_two_constraint_ids() {
        let id = IndicatorConstraintID::from(7);
        let indicator = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::EqualToZero,
            Function::from(linear!(1)),
            crate::IndicatorTriggerValue::One,
        );
        let mut instance = indicator_instance_with_constraint_id(
            u64::MAX - 2,
            false,
            BTreeMap::from([(id, indicator)]),
        );

        let generated = instance
            .convert_indicator_to_constraint(id, ATol::default())
            .unwrap();

        assert_eq!(
            generated,
            vec![
                ConstraintID::from(u64::MAX - 1),
                ConstraintID::from(u64::MAX)
            ],
        );
        assert!(instance.active_indicator_constraints().is_empty());
        assert!(instance.inactive_indicator_constraints().contains_key(&id));
    }

    #[test]
    fn redundant_conversion_needs_no_constraint_ids_even_when_exhausted() {
        let id = IndicatorConstraintID::from(7);
        let indicator = IndicatorConstraint::new(
            VariableID::from(10),
            Equality::EqualToZero,
            Function::Zero,
            crate::IndicatorTriggerValue::One,
        );
        let mut instance = indicator_instance_with_constraint_id(
            u64::MAX,
            false,
            BTreeMap::from([(id, indicator)]),
        );
        let before_constraints = instance.active_constraints().clone();

        let generated = instance
            .convert_indicator_to_constraint(id, ATol::default())
            .unwrap();

        assert!(generated.is_empty());
        assert_eq!(instance.active_constraints(), &before_constraints);
        assert!(instance.active_indicator_constraints().is_empty());
        assert!(instance.inactive_indicator_constraints().contains_key(&id));
    }

    #[test]
    fn empty_bulk_conversion_needs_no_constraint_ids_even_when_exhausted() {
        let mut instance = indicator_instance_with_constraint_id(u64::MAX, false, BTreeMap::new());
        let before = instance.clone();

        let generated = instance
            .convert_all_indicators_to_constraints(ATol::default())
            .unwrap();

        assert!(generated.is_empty());
        assert_eq!(instance, before);
    }
}
