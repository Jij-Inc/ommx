//! Promotion of OneHot and SOS1 Big-M formulations whose variables may already be fixed.

use super::{
    analysis::{decision_variable_usage_of_vars, SolverUseExcept},
    DecisionVariableUsageEntry, Instance, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim as Claim,
};
use crate::{
    v1::State, ATol, Bound, ConstraintID, Equality, InfeasibilityDerivation, InfeasibleDetected,
    Kind, Linear, LinearMonomial, OneHotConstraintID, PropagationDiagnostic, PropagationTrace,
    Result, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::{borrow::Cow, collections::BTreeMap};

type Claims = BTreeMap<VariableID, Claim>;
type FixedValues = BTreeMap<VariableID, f64>;
type SelectorUsage = BTreeMap<VariableID, DecisionVariableUsageEntry>;

/// Outcome of the promotion request for one constraint.
#[derive(Debug)]
#[non_exhaustive]
pub enum PromotionOutcome<Id> {
    /// Promoted to a special constraint.
    Promoted {
        /// The new special constraint. Fixing other variables may already have
        /// simplified or deactivated it.
        id: Id,
        /// Why the promoted constraint is weaker than the one requested, for humans
        /// to read; `None` if it was promoted as requested.
        downgrade_reason: Option<String>,
    },
    /// The fixed variables already determine all variables of the constraint whose
    /// promotion was requested, and that constraint holds, so no special constraint
    /// was created. The variables determined this way are now fixed too, unless
    /// another request is [`Self::Infeasible`].
    FixedVariablesResolveConstraint,
    /// The request contradicts the variables fixed so far or variable domains.
    ///
    /// This holds for the instance as it is now. If earlier promotions changed it, a
    /// point that satisfies the original constraints only within the tolerance may
    /// still exist.
    #[non_exhaustive]
    Infeasible {
        /// The contradicted constraint: the requested one, or a link constraint
        /// claimed for it.
        constraint_id: ConstraintID,
        reason: InfeasibleDetected,
    },
    /// The constraints could not be verified to have the claimed form, and were
    /// not promoted.
    Rejected(crate::Error),
}

/// The outcome for each requested constraint.
pub type PromotionReport<Id> = BTreeMap<ConstraintID, PromotionOutcome<Id>>;

impl Instance {
    /// Promote regular equality constraints to OneHot constraints. Variables of
    /// the requested constraints may already be fixed.
    ///
    /// For each constraint, `request` gives the binary variables that it contained
    /// originally, that is, before any of them was fixed. This includes the
    /// variables that [`crate::Evaluate::partial_evaluate`] has fixed.
    ///
    /// On `x1 + x2 + x3 - 1 = 0`, fixing `x1 = 0` leads to `OneHot({x2, x3})`,
    /// while fixing `x1 = 1` gives
    /// [`PromotionOutcome::FixedVariablesResolveConstraint`] and fixes `x2` and
    /// `x3` to 0. If none of the given variables is fixed, the constraint is
    /// promoted as by [`Self::promote_one_hot`], without checking them.
    ///
    /// If a requested constraint contradicts already-fixed values or variable
    /// domains, its outcome is [`PromotionOutcome::Infeasible`], and no further
    /// variable is fixed. Otherwise, variables whose values follow from the
    /// requested constraints may be fixed too. This may propagate to other
    /// constraints, so a promoted constraint may already have been simplified or
    /// deactivated.
    ///
    /// `atol` is how far fixed values may violate a constraint without
    /// contradicting it. Use the same value as for `partial_evaluate` and
    /// `evaluate`, so that a violation that they accept is not reported as
    /// infeasible here. If it is 0.5 or more, requests with fixed variables are
    /// [`PromotionOutcome::Rejected`].
    ///
    /// # Errors
    ///
    /// Fixing further variables after the promotion can reveal a contradiction. The
    /// error then downcasts to [`InfeasibleDetected`]. If the requests or propagation
    /// implied any values, it also downcasts to [`InfeasibilityDerivation`], which
    /// lists the steps that led to the contradiction. The contradiction
    /// holds for the promoted constraints and the variables fixed by then. As with
    /// [`Self::promote_one_hot`], promotion may exclude points that satisfy a
    /// constraint only within `atol`, so such a point may still exist. Any other
    /// error leaves feasibility open.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use ommx::{
    ///     coeff, linear, v1::State, variable_ids, ATol, Constraint, DecisionVariable, Evaluate,
    ///     Instance, PromotionOutcome, Sense,
    /// };
    /// use std::collections::BTreeMap;
    ///
    /// let vars = (1..=3).map(|i| (i.into(), DecisionVariable::binary())).collect();
    /// let row = Constraint::equal_to_zero((((linear!(1) + linear!(2))? + linear!(3))? + coeff!(-1.0))?.into());
    /// let mut instance = Instance::new(Sense::Minimize, linear!(1).into(), vars, [(10.into(), row)].into())?;
    /// let request = BTreeMap::from([(10.into(), variable_ids!(1, 2, 3))]);
    /// let atol = ATol::default();
    ///
    /// instance.partial_evaluate(&State::from_iter([(1, 1.0)]), atol)?;
    /// let (instance, report) = instance.promote_one_hot_allowing_fixed_variables(&request, atol)?;
    /// assert!(matches!(report[&10.into()], PromotionOutcome::FixedVariablesResolveConstraint));
    /// assert_eq!(instance.fixed_decision_variable_value(2.into()), Some(0.0));
    /// # Ok::<(), ommx::Error>(())
    /// ```
    pub fn promote_one_hot_allowing_fixed_variables(
        mut self,
        request: &BTreeMap<ConstraintID, VariableIDSet>,
        atol: ATol,
    ) -> Result<(Self, PromotionReport<OneHotConstraintID>)> {
        let (report, fixings) = self.promote_reduced(
            request,
            atol,
            Clone::clone,
            Self::reduce_one_hot,
            |instance, rows| instance.promote_one_hot(&rows.into_keys().collect()),
        );
        self.apply_fixings(report, fixings, atol, |id, premises, fixed| {
            PropagationDiagnostic::OneHotPromotionRequest {
                id,
                members: request[&id].clone(),
                premises,
                fixed,
            }
        })
    }

    /// Promote SOS1 Big-M formulations to SOS1 constraints. Variables of the
    /// requested formulations may already be fixed.
    ///
    /// `request` has the same form as for [`Self::promote_sos1_big_m`], and
    /// may include fixed members and selectors. When a formulation is promoted, a
    /// [`Fresh`](crate::Sos1BigMSelectorClaim::Fresh) selector takes the place of
    /// its member in the SOS1 constraint if the selector is also used outside the
    /// cardinality constraint and the links of that member. The links then stay
    /// active, and `downgrade_reason` says why. Any other `Fresh` selector whose
    /// member is fixed may be fixed too.
    ///
    /// Infeasible requests, the fixing of further variables, `atol`, and errors
    /// are handled as in [`Self::promote_one_hot_allowing_fixed_variables`]. A bound
    /// reported for an infeasible cardinality constraint counts each selector that
    /// its links force to 1 as 1.
    ///
    /// Values propagate as in an SOS1 constraint, whatever the scale of the links. A
    /// member fixed to a value `x` with `|x| > atol` turns its selector on and the others
    /// off. A member whose selector is off is fixed to exactly 0, even if it is continuous.
    /// If this leads to a contradiction, the request is infeasible, although `evaluate`
    /// may accept a point that violates the scaled links by at most `atol`.
    pub fn promote_sos1_big_m_allowing_fixed_variables(
        mut self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> Result<(Self, PromotionReport<Sos1ConstraintID>)> {
        let selectors = request.values().flatten();
        let selectors = selectors.filter_map(|(_, &claim)| linked_selector(claim));
        let selectors = selectors.map(|(selector, _)| selector).collect();
        let usage = decision_variable_usage_of_vars(&self, &selectors);
        let (report, fixings) = self.promote_reduced(
            request,
            atol,
            |claims| {
                claims
                    .iter()
                    .flat_map(|(&x, &claim)| [x, selector_id(x, claim)])
                    .collect()
            },
            |instance, id, claims, atol, fixes| {
                instance.reduce_sos1(id, claims, &usage, atol, fixes)
            },
            |instance, rows| instance.promote_sos1_big_m(&rows),
        );
        self.apply_fixings(report, fixings, atol, |id, premises, fixed| {
            PropagationDiagnostic::Sos1BigMPromotionRequest {
                id,
                claims: request[&id].clone(),
                premises,
                fixed,
            }
        })
    }

    // Promote without fixing any variable, and return the fixings that each requested row
    // leads to. `variables` gives all variables of a request.
    fn promote_reduced<R, T, Id>(
        &mut self,
        request: &BTreeMap<ConstraintID, R>,
        atol: ATol,
        variables: impl Fn(&R) -> VariableIDSet,
        reduce: impl Fn(&Self, ConstraintID, &R, ATol, &mut Fixings) -> Result<Option<Reduced<T>>>,
        promote: impl FnOnce(&mut Self, BTreeMap<ConstraintID, T>) -> BTreeMap<ConstraintID, Result<Id>>,
    ) -> (PromotionReport<Id>, BTreeMap<ConstraintID, Fixings>) {
        use PromotionOutcome::*;
        let mut report = BTreeMap::new();
        let mut fixings = BTreeMap::new();
        let mut pending = BTreeMap::new();
        let mut downgrade_reasons = BTreeMap::new();
        for (&id, original) in request {
            let mut fixes = Fixings::default();
            let outcome = match reduce(self, id, original, atol, &mut fixes) {
                Ok(reduced) => {
                    if !fixes.implied.is_empty() {
                        let fixed = |v| Some((v, self.fixed_decision_variable_value(v)?));
                        fixes.premises =
                            variables(original).into_iter().filter_map(fixed).collect();
                    }
                    fixings.insert(id, fixes);
                    if let Some(reduced) = reduced {
                        pending.insert(id, reduced.request);
                        downgrade_reasons.insert(id, reduced.downgrade_reason);
                        continue;
                    }
                    FixedVariablesResolveConstraint
                }
                Err(error) => match error.downcast::<Contradiction>() {
                    Ok(Contradiction {
                        constraint_id,
                        reason,
                    }) => Infeasible {
                        constraint_id,
                        reason,
                    },
                    Err(other) => Rejected(other),
                },
            };
            report.insert(id, outcome);
        }
        for (row, result) in promote(self, pending) {
            if result.is_err() {
                fixings.remove(&row);
            }
            let promoted = |id| Promoted {
                id,
                downgrade_reason: downgrade_reasons.remove(&row).flatten(),
            };
            report.insert(row, result.map_or_else(Rejected, promoted));
        }
        (report, fixings)
    }

    fn apply_fixings<Id>(
        self,
        report: PromotionReport<Id>,
        fixings: BTreeMap<ConstraintID, Fixings>,
        atol: ATol,
        step: impl Fn(ConstraintID, Values, Values) -> PropagationDiagnostic,
    ) -> Result<(Self, PromotionReport<Id>)> {
        let step = |(id, fixes): (ConstraintID, Fixings)| {
            step(id, fixes.premises, fixes.implied.into_iter().collect())
        };
        // Fixing could fail on an infeasible instance, and the error would replace the report.
        let infeasible = |outcome: &_| matches!(outcome, PromotionOutcome::Infeasible { .. });
        if report.values().any(infeasible) {
            return Ok((self, report));
        }
        let mut merged: BTreeMap<VariableID, (f64, ConstraintID)> = BTreeMap::new();
        for (&row, fixes) in &fixings {
            for (&id, &value) in fixes.implied.iter().chain(&fixes.unused_selectors) {
                match merged.insert(id, (value, row)) {
                    Some((first, other)) if first != value => {
                        let reason = InfeasibleDetected::ConflictingFixings {
                            id,
                            first,
                            second: value,
                        };
                        let steps = [other, row].map(|row| step((row, fixings[&row].clone())));
                        return Err(conflict_between_rows(row, steps, reason));
                    }
                    _ => {}
                }
            }
        }
        if merged.is_empty() {
            return Ok((self, report));
        }
        let state = merged
            .into_iter()
            .map(|(id, (value, _))| (id.into_inner(), value));
        let state = State::from_iter(state);
        let steps = fixings
            .into_iter()
            .filter(|(_, fixes)| !fixes.implied.is_empty());
        let steps: Vec<_> = steps.map(step).collect();
        let instance = self.into_partial_evaluated_after(&steps, &state, atol)?;
        Ok((instance, report))
    }

    fn linear_row(&self, id: ConstraintID, equality: Equality) -> Result<Cow<'_, Linear>> {
        self.active_constraints()
            .get(&id)
            .filter(|row| row.equality == equality)
            .and_then(|row| row.function().as_linear())
            .ok_or_else(
                || crate::error!({ ?id }, "Expected an active linear {equality:?} row at {id:?}"),
            )
    }

    // `implied_by` gives the constraint that implies `var = value`.
    fn fix(
        &self,
        fixes: &mut Fixings,
        var: VariableID,
        value: f64,
        atol: ATol,
        implied_by: impl FnOnce() -> ConstraintID,
    ) -> Result<()> {
        let variable = &self.decision_variables()[&var];
        if variable.check_value_consistency(var, value, atol).is_err() {
            let reason = InfeasibleDetected::VariableDomain {
                id: var,
                value,
                variable: variable.clone(),
                atol,
            };
            return Err(contradiction(implied_by(), reason));
        }
        fixes.implied.insert(var, value);
        Ok(())
    }

    // Returns `Ok(Some(_))` if the row should go to ordinary promotion, `Ok(None)`
    // if no special constraint is needed, and records implied variable fixings in `fixes`.
    fn reduce_one_hot(
        &self,
        id: ConstraintID,
        members: &VariableIDSet,
        atol: ATol,
        fixes: &mut Fixings,
    ) -> Result<Option<Reduced<()>>> {
        let fixed = self.fixed_decision_variable_values();
        if !members.iter().any(|v| fixed.contains_key(v)) {
            return Ok(Some(Reduced::as_claimed(())));
        }
        let row = self.linear_row(id, Equality::EqualToZero)?;
        let live = self.verify_unfixed_binary_support(id, &row, members, atol)?;
        let c = row.constant_term();
        let Some((_, scale)) = row.linear_terms().next() else {
            if !atol.approx_is_zero(c) {
                let reason = InfeasibleDetected::ConstantConstraint {
                    equality: Equality::EqualToZero,
                    value: c,
                    atol,
                };
                return Err(contradiction(id, reason));
            }
            return Ok(None);
        };
        let a = scale.into_inner();
        crate::ensure!(
            row.linear_terms().all(|(_, b)| b == scale),
            "Unequal OneHot coefficients in {id:?}"
        );
        let exactly_one = c == -a;
        if exactly_one && live.len() > 1 {
            return Ok(Some(Reduced::as_claimed(())));
        }
        if !atol.approx_is_zero(a) && (exactly_one || c == 0.0) {
            for v in live {
                self.fix(fixes, v, f64::from(exactly_one), atol, || id)?;
            }
            return Ok(None);
        }
        if a * c > 0.0 && !atol.approx_is_zero(c) {
            let all_on = c + a * live.len() as f64;
            let bound = Bound::new(c.min(all_on), c.max(all_on))?;
            let reason = InfeasibleDetected::EqualityConstraintBound { id, bound };
            return Err(contradiction(id, reason));
        }
        crate::bail!("Unexpected OneHot constant in {id:?}")
    }

    fn verify_unfixed_binary_support(
        &self,
        id: ConstraintID,
        row: &Linear,
        claimed: &VariableIDSet,
        atol: ATol,
    ) -> Result<VariableIDSet> {
        crate::ensure!(
            atol < 0.5,
            "Promotion with fixed variables requires atol < 0.5"
        );
        for v in claimed {
            crate::ensure!(
                self.decision_variables().get(v).map(|d| d.kind()) == Some(Kind::Binary),
                "Expected binary {v:?} in {id:?}"
            );
        }
        let fixed = self.fixed_decision_variable_values();
        let mut live = claimed.clone();
        live.retain(|v| !fixed.contains_key(v));
        let support: VariableIDSet = row.linear_terms().map(|(v, _)| v).collect();
        crate::ensure!(support == live, "Unexpected remaining variables in {id:?}");
        Ok(live)
    }

    // If a selector is on, all others are off; a member fixed to a nonzero value forces
    // its selector on, and an off selector forces a non-dependent member to zero via its
    // links. As in SOS1 constraints, `|x| > atol` means nonzero, so that the scale of the
    // links does not matter.
    fn reduce_sos1(
        &self,
        id: ConstraintID,
        claims: &Claims,
        usage: &SelectorUsage,
        atol: ATol,
        fixes: &mut Fixings,
    ) -> Result<Option<Reduced<Claims>>> {
        let fixed = |v| self.fixed_decision_variable_value(v);
        if !claims
            .iter()
            .any(|(&x, &claim)| fixed(x).is_some() || fixed(selector_id(x, claim)).is_some())
        {
            return Ok(self.replace_members(id, claims, usage, atol, fixes));
        }
        let row = self.linear_row(id, Equality::LessThanOrEqualToZero)?;
        let selectors: VariableIDSet = claims.iter().map(|(&x, &c)| selector_id(x, c)).collect();
        let live = self.verify_unfixed_binary_support(id, &row, &selectors, atol)?;
        let c = row.constant_term();
        crate::ensure!(
            (c == -1.0 || c >= 0.0) && row.linear_terms().all(|(_, a)| a.into_inner() == 1.0),
            "Unexpected SOS1 cardinality row at {id:?}"
        );
        let mut remaining = Claims::new();
        let mut forced_on = BTreeMap::new();
        let mut selectors_determined = c >= 0.0;
        let mut zero_if_selector_off = Vec::new();
        for (&x, &claim) in claims {
            let y = selector_id(x, claim);
            if live.contains(&y) {
                remaining.insert(x, claim);
            }
            let Some((_, links)) = linked_selector(claim) else {
                continue;
            };
            if let Some(value) = fixed(x) {
                for link in links.into_iter().flatten() {
                    let residual = self.linear_row(link, Equality::LessThanOrEqualToZero)?;
                    crate::ensure!(
                        residual
                            .linear_terms()
                            .all(|(v, a)| v == y && a.into_inner() < 0.0),
                        "Unexpected substituted link {link:?}"
                    );
                    let c = residual.constant_term();
                    let b = coefficient(&residual, y);
                    // When `y` is already fixed, `b` is 0 and `c` is the whole constant residual.
                    if c + b > *atol {
                        return Err(positive_inequality_contradiction(
                            link,
                            c + b,
                            c,
                            residual.linear_terms().next().is_some(),
                            atol,
                        )?);
                    }
                    let nonzero = c > 0.0 && !atol.approx_is_zero(value);
                    selectors_determined |= nonzero;
                    // A link with a large scale can need `y = 1` even if `x` counts as zero.
                    if (nonzero || c > *atol) && live.contains(&y) {
                        forced_on.insert(y, link);
                    }
                }
            } else if fixed(y) != Some(1.0) && self.off_implies_zero(x, y, links) {
                zero_if_selector_off.push((x, y, links));
            }
        }
        let min = c + forced_on.len() as f64;
        if min > *atol {
            let max = c + live.len() as f64;
            return Err(positive_inequality_contradiction(
                id,
                min,
                max,
                !live.is_empty(),
                atol,
            )?);
        }
        if selectors_determined {
            for y in live {
                let link = forced_on.get(&y);
                let value = f64::from(link.is_some());
                self.fix(fixes, y, value, atol, || *link.unwrap_or(&id))?;
            }
        }
        for (x, y, links) in zero_if_selector_off {
            if fixed(y) == Some(0.0) || (selectors_determined && !forced_on.contains_key(&y)) {
                self.fix(fixes, x, 0.0, atol, || {
                    self.link_excluding_domain(x, links).unwrap_or(id)
                })?;
            }
        }
        if selectors_determined || remaining.is_empty() {
            return Ok(None);
        }
        Ok(self.replace_members(id, &remaining, usage, atol, fixes))
    }

    // For each `Fresh` claim whose selector has active uses outside the
    // cardinality row and claimed links, claim the selector itself as a `Reused`
    // member and record why in `downgrade_reason`. Otherwise, if the member is
    // fixed, its selector has no further use, so turn it off. It is still claimed,
    // because it remains in the cardinality row until `fixes` are applied.
    fn replace_members(
        &self,
        row: ConstraintID,
        claims: &Claims,
        usage: &SelectorUsage,
        atol: ATol,
        fixes: &mut Fixings,
    ) -> Option<Reduced<Claims>> {
        let mut request = Claims::new();
        let mut reasons = Vec::new();
        for (&x, &claim) in claims {
            let Some((y, [upper, lower])) = linked_selector(claim) else {
                request.insert(x, claim);
                continue;
            };
            let own_rows = SolverUseExcept {
                regular_constraints: [Some(row), upper, lower].into_iter().flatten().collect(),
                ..Default::default()
            };
            if let Some(usage) = usage.get(&y).filter(|u| u.is_active_except(&own_rows)) {
                let uses = uses(usage, &own_rows);
                reasons.push(format!(
                    "{y:?} replaces {x:?} because {y:?} is also used in {uses}"
                ));
                request.insert(y, Claim::Reused);
            } else if self.fixed_decision_variable_value(x).is_some() {
                // This is a choice, so a selector that cannot be 0 is no contradiction.
                let selector = &self.decision_variables()[&y];
                let link_holds = |link| {
                    self.linear_row(link, Equality::LessThanOrEqualToZero)
                        .is_ok_and(|row| row.constant_term() <= *atol)
                };
                if selector.check_value_consistency(y, 0.0, atol).is_ok()
                    && [upper, lower].into_iter().flatten().all(link_holds)
                {
                    fixes.unused_selectors.insert(y, 0.0);
                }
                request.insert(y, Claim::Reused);
            } else {
                request.insert(x, claim);
            }
        }
        if !request.is_empty() && request.keys().all(|v| fixes.contains(v)) {
            return None;
        }
        Some(Reduced {
            request,
            downgrade_reason: (!reasons.is_empty()).then(|| reasons.join("; ")),
        })
    }

    // True when `y = 0` and the claimed links (together with `x`'s domain) force
    // `x = 0`. As in the propagation of SOS1 constraints, this is exact also for
    // continuous variables, which could take a nonzero value within `atol`.
    fn off_implies_zero(
        &self,
        x: VariableID,
        y: VariableID,
        links: [Option<ConstraintID>; 2],
    ) -> bool {
        let Some(var) = self.decision_variables().get(&x) else {
            return false;
        };
        if self.decision_variable_dependency().get(&x).is_some()
            || !matches!(var.kind(), Kind::Integer | Kind::Binary | Kind::Continuous)
        {
            return false;
        }
        let mut never_positive = var.bound().upper() <= 0.0;
        let mut never_negative = var.bound().lower() >= 0.0;
        if never_positive && never_negative {
            // Domain is already `{0}`, so no link here needs `x`; another requested row
            // may promote `x` to a dependent fresh selector, which `partial_evaluate` rejects.
            return false;
        }
        for link in links.into_iter().flatten() {
            let Ok(row) = self.linear_row(link, Equality::LessThanOrEqualToZero) else {
                continue;
            };
            if row.constant_term() == 0.0 && row.linear_terms().all(|(v, _)| v == x || v == y) {
                let a = coefficient(&row, x);
                never_positive |= a > 0.0;
                never_negative |= a < 0.0;
            }
        }
        never_positive && never_negative
    }

    // The link that excludes the domain of `x`, which does not contain 0, when the
    // selector is off.
    fn link_excluding_domain(
        &self,
        x: VariableID,
        links: [Option<ConstraintID>; 2],
    ) -> Option<ConstraintID> {
        let positive = self.decision_variables()[&x].bound().lower() > 0.0;
        links.into_iter().flatten().find(|&link| {
            let row = self.linear_row(link, Equality::LessThanOrEqualToZero);
            row.is_ok_and(|row| (coefficient(&row, x) > 0.0) == positive)
        })
    }
}

type Values = Box<[(VariableID, f64)]>;

/// The variables that one requested row lets us fix.
#[derive(Clone, Default)]
struct Fixings {
    /// The fixed variables of the request, if `implied` is not empty.
    premises: Values,
    implied: FixedValues,
    /// Fixed because nothing uses them any more, not because the row implies it.
    unused_selectors: FixedValues,
}

impl Fixings {
    fn contains(&self, v: &VariableID) -> bool {
        self.implied.contains_key(v) || self.unused_selectors.contains_key(v)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{reason}")]
struct Contradiction {
    constraint_id: ConstraintID,
    reason: InfeasibleDetected,
}

fn contradiction(constraint_id: ConstraintID, reason: InfeasibleDetected) -> crate::Error {
    Contradiction {
        constraint_id,
        reason,
    }
    .into()
}

// The left-hand side of the inequality row `id` lies in `[min, max]`, and `min > atol`.
fn positive_inequality_contradiction(
    id: ConstraintID,
    min: f64,
    max: f64,
    has_variables: bool,
    atol: ATol,
) -> Result<crate::Error> {
    let reason = if has_variables {
        InfeasibleDetected::inequality_constraint_bound(id, Bound::new(min, max)?)
    } else {
        InfeasibleDetected::ConstantConstraint {
            equality: Equality::LessThanOrEqualToZero,
            value: min,
            atol,
        }
    };
    Ok(contradiction(id, reason))
}

fn conflict_between_rows(
    row: ConstraintID,
    steps: [PropagationDiagnostic; 2],
    reason: InfeasibleDetected,
) -> crate::Error {
    let trace = PropagationTrace::new(steps.into(), format!("{row:?}"), None, &reason);
    crate::Error::from(reason)
        .context(InfeasibilityDerivation::Propagation {
            trace: trace.into(),
        })
        .context(format!("Partial evaluation failed at {row:?}"))
}

struct Reduced<T> {
    request: T,
    downgrade_reason: Option<String>,
}

impl<T> Reduced<T> {
    fn as_claimed(request: T) -> Self {
        Self {
            request,
            downgrade_reason: None,
        }
    }
}

fn linked_selector(claim: Claim) -> Option<(VariableID, [Option<ConstraintID>; 2])> {
    match claim {
        Claim::Reused => None,
        Claim::Fresh {
            selector,
            upper_link,
            lower_link,
        } => Some((selector, [upper_link, lower_link])),
    }
}

fn selector_id(member: VariableID, claim: Claim) -> VariableID {
    linked_selector(claim).map_or(member, |(selector, _)| selector)
}

// Formats up to three active uses outside `own_rows.regular_constraints`, plus
// `" and N more"` if any remain.
fn uses(usage: &DecisionVariableUsageEntry, own_rows: &SolverUseExcept) -> String {
    fn debug<'a, T: std::fmt::Debug + 'a>(
        ids: impl Iterator<Item = &'a T> + 'a,
    ) -> impl Iterator<Item = String> + 'a {
        ids.map(|id| format!("{id:?}"))
    }
    let own = &own_rows.regular_constraints;
    let objective = usage
        .used_in_objective()
        .then(|| "the objective".to_string());
    let mut uses = objective
        .into_iter()
        .chain(debug(usage.used_in_regular_constraints().difference(own)))
        .chain(debug(usage.used_in_indicator_constraints().iter()))
        .chain(debug(usage.used_in_one_hot_constraints().iter()))
        .chain(debug(usage.used_in_sos1_constraints().iter()));
    let shown: Vec<_> = uses.by_ref().take(3).collect();
    match uses.count() {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

fn coefficient(row: &Linear, v: VariableID) -> f64 {
    row.get(&LinearMonomial::Variable(v))
        .map_or(0.0, |a| a.into_inner())
}

#[cfg(test)]
mod tests;
