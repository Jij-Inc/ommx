//! Promote OneHot and SOS1 Big-M formulations after [`crate::Evaluate::partial_evaluate`].

use super::{
    analysis::{decision_variable_usage_of_vars, SolverUseExcept},
    DecisionVariableUsageEntry, Instance, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim as Claim,
};
use crate::{
    ATol, ConstraintID, Equality, InfeasibleDetected, Kind, Linear, LinearMonomial,
    OneHotConstraintID, Result, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::{borrow::Cow, collections::BTreeMap};

type Claims = BTreeMap<VariableID, Claim>;
type ImpliedFixedValues = BTreeMap<VariableID, f64>;
type SelectorUsage = BTreeMap<VariableID, DecisionVariableUsageEntry>;

/// Outcome for one requested constraint in [`PromotionReport`].
///
/// Each entry is judged on its own against the input instance, before any
/// entry is promoted. Promotion never fixes variables or substitutes values;
/// only [`Self::Promoted`] deactivates consumed regular rows.
#[derive(Debug)]
#[non_exhaustive]
pub enum PromotionOutcome<Id> {
    /// Promoted to special constraint `id`; consumed regular rows are
    /// deactivated.
    Promoted {
        /// The new special constraint.
        id: Id,
        /// See [`Self::implied_fixed_values`].
        implied_fixed_values: BTreeMap<VariableID, f64>,
        /// Human-readable text (not for parsing) when an SOS1 promotion is
        /// weaker than claimed: names each selector that replaced a member
        /// (leaving that member's links active) and why, e.g. `"VariableID(11)
        /// replaces VariableID(1) because VariableID(11) is also used in the
        /// objective"`. Callers can use it to spot extra uses whose removal
        /// would allow a stronger promotion. `None` if promoted as claimed;
        /// always `None` for OneHot.
        downgrade_reason: Option<String>,
    },
    /// No special constraint needed; no rows are deactivated. For SOS1,
    /// claimed links of unfixed members are not necessarily checked.
    NoPromotionNeeded {
        /// See [`Self::implied_fixed_values`].
        implied_fixed_values: BTreeMap<VariableID, f64>,
    },
    /// The entry's own active rows, domains, and fixed values prove that no
    /// point is feasible within `atol`.
    Infeasible(InfeasibleDetected),
    /// The claimed formulation could not be verified against the active rows
    /// and domains; no infeasibility is claimed.
    Rejected(crate::Error),
}

impl<Id> PromotionOutcome<Id> {
    /// Unfixed variable values forced by the entry's own active rows, domains,
    /// and fixed values.
    ///
    /// Returns `Some` for [`Self::Promoted`] and [`Self::NoPromotionNeeded`],
    /// and `None` for [`Self::Infeasible`] and [`Self::Rejected`].
    pub fn implied_fixed_values(&self) -> Option<&BTreeMap<VariableID, f64>> {
        match self {
            Self::Promoted {
                implied_fixed_values,
                ..
            }
            | Self::NoPromotionNeeded {
                implied_fixed_values,
            } => Some(implied_fixed_values),
            Self::Infeasible(_) | Self::Rejected(_) => None,
        }
    }
}

/// Per-constraint outcomes returned by post-partial-evaluation promotion.
pub type PromotionReport<Id> = BTreeMap<ConstraintID, PromotionOutcome<Id>>;

impl Instance {
    /// Promote regular equality rows to OneHot constraints after
    /// [`crate::Evaluate::partial_evaluate`].
    ///
    /// Unlike [`Self::promote_one_hot`], `request` maps each row to its
    /// pre-fixing binary members. On `x1 + x2 + x3 - 1 = 0`, fixing `x1 = 0`
    /// promotes `OneHot({x2, x3})`; fixing `x1 = 1` gives
    /// [`PromotionOutcome::NoPromotionNeeded`] with `implied_fixed_values`
    /// `{x2: 0.0, x3: 0.0}`. Without fixed variables, an entry delegates to
    /// [`Self::promote_one_hot`] (claimed members are not checked against the
    /// row) with no implied fixes.
    ///
    /// Each entry is judged alone against the input instance without fixing
    /// variables; contradictions from its own rows, domains, and fixed values
    /// yield [`PromotionOutcome::Infeasible`].
    ///
    /// Intended use:
    /// 1. Run `partial_evaluate` with known fixed values.
    /// 2. Call the promotion methods (e.g. OneHot then SOS1).
    /// 3. Merge [`PromotionOutcome::implied_fixed_values`] from all reports
    ///    and pass them to `partial_evaluate`.
    ///
    /// Check for conflicts while merging: different values for one variable
    /// prove infeasibility, whereas collecting into a `State` silently keeps
    /// one. Step 3 propagates consequences; contradictions then appear as an
    /// error or an active violated constant row (e.g. `1 = 0`). Step 3 is
    /// optional: rows implying values stay active, preserving the feasible set.
    ///
    /// Pass the `atol` used in `partial_evaluate` and evaluation (`Infeasible`
    /// means no point is feasible within `atol`). Entries with fixed variables
    /// need `atol < 0.5` (else [`PromotionOutcome::Rejected`]). Promotion can
    /// drop points feasible only within tolerance (e.g. with small
    /// coefficients), and step 3 can then fail despite such points.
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
    /// let mut model = Instance::new(Sense::Minimize, linear!(1).into(), vars, [(10.into(), row)].into())?;
    /// let request = BTreeMap::from([(10.into(), variable_ids!(1, 2, 3))]);
    /// let atol = ATol::default();
    ///
    /// model.partial_evaluate(&State::from_iter([(1, 1.0)]), atol)?; // 1. fix known values
    /// let report = model.promote_one_hot_after_partial_evaluation(&request, atol); // 2. promote
    /// let implied: State = report.values().filter_map(PromotionOutcome::implied_fixed_values)
    ///     .flatten().map(|(id, &v)| (id.into_inner(), v)).collect();
    /// model.partial_evaluate(&implied, atol)?; // 3. apply implied fixes
    /// assert_eq!(model.fixed_decision_variable_value(2.into()), Some(0.0));
    /// # Ok::<(), ommx::Error>(())
    /// ```
    pub fn promote_one_hot_after_partial_evaluation(
        &mut self,
        request: &BTreeMap<ConstraintID, VariableIDSet>,
        atol: ATol,
    ) -> PromotionReport<OneHotConstraintID> {
        self.promote_reduced(request, atol, Self::reduce_one_hot, |model, rows| {
            model.promote_one_hot(&rows.into_keys().collect())
        })
    }

    /// Promote SOS1 Big-M formulations to SOS1 constraints after
    /// [`crate::Evaluate::partial_evaluate`].
    ///
    /// Unlike [`Self::promote_sos1_big_m`], `request` may mention fixed members
    /// or selectors. For [`crate::Sos1BigMSelectorClaim::Fresh`], if the member
    /// is fixed or the selector is also used outside the cardinality row and
    /// claimed links, the selector itself becomes the SOS1 member, the claimed
    /// links stay active, and `downgrade_reason` on
    /// [`PromotionOutcome::Promoted`] explains why (ordinary
    /// [`Self::promote_sos1_big_m`] rejects a `Fresh` selector used elsewhere).
    /// Without fixed variables, results match [`Self::promote_sos1_big_m`] with
    /// no implied fixes, except that such claims are promoted instead of
    /// rejected.
    ///
    /// Links of fixed selectors also stay active. When a selector is fixed or
    /// forced to zero, an unfixed, non-dependent integer or binary member is
    /// implied `0.0` only when a claimed link helps force it (domain `{0}`
    /// alone is not reported; continuous members stay under their links).
    /// Needing two selectors on at once yields [`PromotionOutcome::Infeasible`].
    ///
    /// Shares the evaluation model, workflow, and tolerance limits of
    /// [`Self::promote_one_hot_after_partial_evaluation`].
    pub fn promote_sos1_big_m_after_partial_evaluation(
        &mut self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> PromotionReport<Sos1ConstraintID> {
        let selectors = request.values().flatten();
        let selectors = selectors.filter_map(|(_, &claim)| linked_selector(claim));
        let selectors = selectors.map(|(selector, _)| selector).collect();
        let usage = decision_variable_usage_of_vars(self, &selectors);
        self.promote_reduced(
            request,
            atol,
            |model, id, claims, atol, fixes| model.reduce_sos1(id, claims, &usage, atol, fixes),
            |model, rows| model.promote_sos1_big_m(&rows),
        )
    }

    fn promote_reduced<R, T, Id>(
        &mut self,
        request: &BTreeMap<ConstraintID, R>,
        atol: ATol,
        reduce: impl Fn(
            &Self,
            ConstraintID,
            &R,
            ATol,
            &mut ImpliedFixedValues,
        ) -> Result<Option<Reduced<T>>>,
        promote: impl FnOnce(&mut Self, BTreeMap<ConstraintID, T>) -> BTreeMap<ConstraintID, Result<Id>>,
    ) -> PromotionReport<Id> {
        use PromotionOutcome::*;
        let mut report = BTreeMap::new();
        let mut pending = BTreeMap::new();
        let mut pending_details = BTreeMap::new();
        for (&id, original) in request {
            let mut implied_fixed_values = ImpliedFixedValues::new();
            let outcome = match reduce(self, id, original, atol, &mut implied_fixed_values) {
                Ok(Some(reduced)) => {
                    pending.insert(id, reduced.request);
                    pending_details.insert(id, (implied_fixed_values, reduced.downgrade_reason));
                    continue;
                }
                Ok(None) => NoPromotionNeeded {
                    implied_fixed_values,
                },
                Err(error) => match error.downcast::<InfeasibleDetected>() {
                    Ok(reason) => Infeasible(reason),
                    Err(other) => Rejected(other),
                },
            };
            report.insert(id, outcome);
        }
        for (row, result) in promote(self, pending) {
            let (implied_fixed_values, downgrade_reason) = pending_details
                .remove(&row)
                .expect("only pending rows are promoted");
            let promoted = |id| Promoted {
                id,
                implied_fixed_values,
                downgrade_reason,
            };
            report.insert(row, result.map_or_else(Rejected, promoted));
        }
        report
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

    fn fix(
        &self,
        fixes: &mut ImpliedFixedValues,
        var: VariableID,
        value: f64,
        atol: ATol,
    ) -> Result<()> {
        let dv = &self.decision_variables()[&var];
        if dv.check_value_consistency(var, value, atol).is_err() {
            crate::bail!(InfeasibleDetected::fixed_values(format!(
                "{var:?} = {value} is outside its domain"
            )));
        }
        fixes.insert(var, value);
        Ok(())
    }

    // Returns `Ok(Some(_))` if the row should go to ordinary promotion, `Ok(None)`
    // if no special constraint is needed, and records implied variable fixings in `fixes`.
    fn reduce_one_hot(
        &self,
        id: ConstraintID,
        members: &VariableIDSet,
        atol: ATol,
        fixes: &mut ImpliedFixedValues,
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
                return Err(contradiction(id));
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
                self.fix(fixes, v, f64::from(exactly_one), atol)?;
            }
            return Ok(None);
        }
        if a * c > 0.0 && !atol.approx_is_zero(c) {
            return Err(contradiction(id));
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
            "Promotion after partial evaluation requires atol < 0.5"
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

    // If a selector is on, all others are off; a fixed member's link can force its
    // selector on, and an off selector forces a non-dependent integer or binary member
    // to zero via its links. Returns `Ok(Some(reduced))` to promote or `Ok(None)`
    // otherwise; appends to `fixes`.
    fn reduce_sos1(
        &self,
        id: ConstraintID,
        claims: &Claims,
        usage: &SelectorUsage,
        atol: ATol,
        fixes: &mut ImpliedFixedValues,
    ) -> Result<Option<Reduced<Claims>>> {
        let fixed = |v| self.fixed_decision_variable_value(v);
        if !claims
            .iter()
            .any(|(&x, &claim)| fixed(x).is_some() || fixed(selector_id(x, claim)).is_some())
        {
            return Ok(Some(self.replace_members(id, claims, usage)));
        }
        let row = self.linear_row(id, Equality::LessThanOrEqualToZero)?;
        let selectors: VariableIDSet = claims.iter().map(|(&x, &c)| selector_id(x, c)).collect();
        let live = self.verify_unfixed_binary_support(id, &row, &selectors, atol)?;
        let c = row.constant_term();
        crate::ensure!(
            (c == -1.0 || c >= 0.0) && row.linear_terms().all(|(_, a)| a.into_inner() == 1.0),
            "Unexpected SOS1 cardinality row at {id:?}"
        );
        let already_selected = c >= 0.0;
        let mut remaining = Claims::new();
        let mut forced_on = VariableIDSet::new();
        let mut zero_if_selector_off = Vec::new();
        for (&x, &claim) in claims {
            let y = selector_id(x, claim);
            if live.contains(&y) {
                remaining.insert(x, claim);
            }
            let Some((_, links)) = linked_selector(claim) else {
                continue;
            };
            if fixed(x).is_some() {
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
                        return Err(contradiction(link));
                    }
                    if c > *atol {
                        forced_on.insert(y);
                    }
                }
            } else if fixed(y) != Some(1.0) && self.off_implies_zero(x, y, links, atol) {
                zero_if_selector_off.push((x, y));
            }
        }
        if c + forced_on.len() as f64 > *atol {
            return Err(contradiction(id));
        }
        let selectors_determined = already_selected || !forced_on.is_empty();
        if selectors_determined {
            for y in live {
                self.fix(fixes, y, f64::from(forced_on.contains(&y)), atol)?;
            }
        }
        for (x, y) in zero_if_selector_off {
            if fixed(y) == Some(0.0) || (selectors_determined && !forced_on.contains(&y)) {
                self.fix(fixes, x, 0.0, atol)?;
            }
        }
        Ok((!selectors_determined && !remaining.is_empty())
            .then(|| self.replace_members(id, &remaining, usage)))
    }

    // For each `Fresh` claim whose member is fixed or whose selector has active
    // uses outside the cardinality row and claimed links, claim the selector
    // itself as a `Reused` member and record why in `downgrade_reason`.
    fn replace_members(
        &self,
        row: ConstraintID,
        claims: &Claims,
        usage: &SelectorUsage,
    ) -> Reduced<Claims> {
        let mut request = Claims::new();
        let mut reasons = Vec::new();
        for (&x, &claim) in claims {
            let cause = linked_selector(claim).and_then(|(y, [upper, lower])| {
                if self.fixed_decision_variable_value(x).is_some() {
                    return Some((y, format!("{x:?} is fixed")));
                }
                let own_rows = SolverUseExcept {
                    regular_constraints: [Some(row), upper, lower].into_iter().flatten().collect(),
                    ..Default::default()
                };
                let usage = usage.get(&y).filter(|u| u.is_active_except(&own_rows))?;
                Some((
                    y,
                    format!("{y:?} is also used in {}", uses(usage, &own_rows)),
                ))
            });
            if let Some((y, cause)) = cause {
                reasons.push(format!("{y:?} replaces {x:?} because {cause}"));
                request.insert(y, Claim::Reused);
            } else {
                request.insert(x, claim);
            }
        }
        Reduced {
            request,
            downgrade_reason: (!reasons.is_empty()).then(|| reasons.join("; ")),
        }
    }

    // True when `y = 0` and a claimed link (together with `x`'s domain) force
    // `x = 0`. Continuous variables are excluded because at positive `atol`
    // they can still take a nonzero value within tolerance.
    fn off_implies_zero(
        &self,
        x: VariableID,
        y: VariableID,
        links: [Option<ConstraintID>; 2],
        atol: ATol,
    ) -> bool {
        let Some(var) = self.decision_variables().get(&x) else {
            return false;
        };
        if self.decision_variable_dependency().get(&x).is_some()
            || !matches!(var.kind(), Kind::Integer | Kind::Binary)
        {
            return false;
        }
        let mut never_positive = var.bound().upper() <= 0.0;
        let mut never_negative = var.bound().lower() >= 0.0;
        if never_positive && never_negative {
            // Domain is already `{0}`, so no link here needs `x`; another entry
            // may promote `x` to a dependent fresh selector, which `partial_evaluate` rejects.
            return false;
        }
        for link in links.into_iter().flatten() {
            let Ok(row) = self.linear_row(link, Equality::LessThanOrEqualToZero) else {
                continue;
            };
            if row.constant_term() == 0.0 && row.linear_terms().all(|(v, _)| v == x || v == y) {
                let residual = coefficient(&row, x);
                never_positive |= residual > *atol;
                never_negative |= -residual > *atol;
            }
        }
        never_positive && never_negative
    }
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

fn contradiction(id: ConstraintID) -> crate::Error {
    InfeasibleDetected::fixed_values(format!("Fixed values contradict the formulation at {id:?}"))
        .into()
}

#[cfg(test)]
mod tests;
