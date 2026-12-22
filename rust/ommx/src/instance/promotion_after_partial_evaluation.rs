//! Promote OneHot and SOS1 Big-M formulations after [`crate::Evaluate::partial_evaluate`].

use super::{
    sos1_promotion::{linked_selector, selector_id},
    Instance, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim as Claim,
};
use crate::{
    v1::State, ATol, ConstraintID, Equality, InfeasibleDetected, Kind, Linear, LinearMonomial,
    OneHotConstraintID, Result, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::{borrow::Cow, collections::BTreeMap};

type Claims = BTreeMap<VariableID, Claim>;

/// Outcome for one requested constraint in [`PromotionReport`].
///
/// An entry that is not [`Self::Promoted`] deactivates no rows itself (though
/// another promoted entry in the same call may consume a row it mentions).
#[derive(Debug)]
#[non_exhaustive]
pub enum PromotionOutcome<Id> {
    /// The formulation was promoted to special constraint `Id`, and its consumed
    /// regular rows moved to inactive constraints.
    Promoted(Id),
    /// The request matched the active rows and fixed values, and what remains
    /// needs no special constraint.
    NoPromotionNeeded,
    /// The active rows, variable domains, and fixed values — possibly including
    /// fixes derived from other entries in the same call — prove that the input
    /// instance has no point feasible within `atol`.
    Infeasible(InfeasibleDetected),
    /// The claimed formulation could not be verified against the active rows and
    /// variable domains; no infeasibility is claimed.
    Rejected(crate::Error),
}

/// Per-constraint outcomes returned by post-partial-evaluation promotion.
pub type PromotionReport<Id> = BTreeMap<ConstraintID, PromotionOutcome<Id>>;

impl Instance {
    /// Promote regular equality rows to OneHot constraints after [`crate::Evaluate::partial_evaluate`].
    ///
    /// Unlike [`Self::promote_one_hot`], `request` supplies each row's original
    /// binary members from before `partial_evaluate` substituted fixed variables out.
    /// On `x1 + x2 + x3 - 1 = 0`, fixing `x1 = 0` leaves `x2 + x3 - 1 = 0` and
    /// promotes `OneHot({x2, x3})`; fixing `x1 = 1` leaves `x2 + x3 = 0`, fixes
    /// `x2 = 0` and `x3 = 0`, and reports [`PromotionOutcome::NoPromotionNeeded`].
    ///
    /// An entry that ordinary promotion would have accepted before the fixing is not
    /// rejected, provided that fixed binaries are exactly 0 or 1 and the row's
    /// coefficients exceed `atol` in magnitude.
    ///
    /// Pass the `atol` used in `partial_evaluate` and later evaluation
    /// ([`PromotionOutcome::Infeasible`] certifies that no point is feasible within
    /// `atol`). Any entry touching a fixed variable requires `atol < 0.5` (else
    /// [`PromotionOutcome::Rejected`]). Without fixed variables the result matches
    /// [`Self::promote_one_hot`]; as in ordinary promotion, promoting a row with a
    /// coefficient within `atol` of zero can drop points feasible only within
    /// tolerance. Further variables may be fixed whatever an entry's outcome,
    /// because every fix follows from the active rows and fixed values alone.
    ///
    /// # Errors
    ///
    /// An `Err` consumes `self`; it only occurs if applying derived fixes fails on
    /// special constraints already in the instance before the call. An error that
    /// downcasts to [`InfeasibleDetected`] certifies that the input instance has no
    /// point feasible within `atol`; any other error says nothing about feasibility.
    pub fn promote_one_hot_after_partial_evaluation(
        self,
        request: &BTreeMap<ConstraintID, VariableIDSet>,
        atol: ATol,
    ) -> Result<(Self, PromotionReport<OneHotConstraintID>)> {
        self.promote_reduced(request, atol, Self::reduce_one_hot, |model, rows| {
            model.promote_one_hot(&rows.into_keys().collect())
        })
    }

    /// Promote SOS1 Big-M formulations to SOS1 constraints after [`crate::Evaluate::partial_evaluate`].
    ///
    /// Unlike [`Self::promote_sos1_big_m`], `request` may mention members or
    /// selectors fixed by `partial_evaluate` (matching it when none are fixed).
    /// Link rows of fixed members or selectors stay active regular constraints.
    /// When a selector is fixed to zero, only non-dependent integer or binary
    /// members forced to zero by bounds or links are fixed directly; continuous
    /// members stay under their regular links.
    ///
    /// Shares the tolerance, variable-fixing, and error contract of
    /// [`Self::promote_one_hot_after_partial_evaluation`].
    pub fn promote_sos1_big_m_after_partial_evaluation(
        self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> Result<(Self, PromotionReport<Sos1ConstraintID>)> {
        self.promote_reduced(request, atol, Self::reduce_sos1, |model, rows| {
            model.promote_sos1_big_m(&rows)
        })
    }

    fn promote_reduced<R, T, Id>(
        mut self,
        request: &BTreeMap<ConstraintID, R>,
        atol: ATol,
        reduce: impl Fn(&Self, ConstraintID, &R, ATol, &mut State) -> Result<Option<T>>,
        promote: impl FnOnce(&mut Self, BTreeMap<ConstraintID, T>) -> BTreeMap<ConstraintID, Result<Id>>,
    ) -> Result<(Self, PromotionReport<Id>)> {
        use PromotionOutcome::*;
        let mut report = BTreeMap::new();
        // Fixes from one row can shorten another or contradict it, so repeat until there are none.
        let pending = loop {
            let mut pending = BTreeMap::new();
            let mut fixes = State::default();
            for (&id, original) in request {
                if matches!(report.get(&id), Some(Infeasible(_) | Rejected(_))) {
                    continue;
                }
                match reduce(&self, id, original, atol, &mut fixes) {
                    Ok(Some(reduced)) => {
                        pending.insert(id, reduced);
                    }
                    Ok(None) => {
                        report.insert(id, NoPromotionNeeded);
                    }
                    Err(error) => {
                        let outcome = match error.downcast::<InfeasibleDetected>() {
                            Ok(reason) => Infeasible(reason),
                            Err(other) => Rejected(other),
                        };
                        report.insert(id, outcome);
                    }
                }
            }
            if fixes.entries.is_empty() {
                break pending;
            }
            self = self.into_partial_evaluated(&fixes, atol)?;
        };
        for (id, result) in promote(&mut self, pending) {
            report.insert(id, result.map_or_else(Rejected, Promoted));
        }
        Ok((self, report))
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

    fn fix(&self, fixes: &mut State, var: VariableID, value: f64, atol: ATol) -> Result<()> {
        let dv = &self.decision_variables()[&var];
        if dv.check_value_consistency(var, value, atol).is_err() {
            crate::bail!(InfeasibleDetected::fixed_values(format!(
                "{var:?} = {value} is outside its domain"
            )));
        }
        fixes.entries.insert(var.into_inner(), value);
        Ok(())
    }

    // Returns `Ok(Some(()))` if the row should go to ordinary promotion, `Ok(None)`
    // if no special constraint is needed, and records implied variable fixings in `fixes`.
    fn reduce_one_hot(
        &self,
        id: ConstraintID,
        members: &VariableIDSet,
        atol: ATol,
        fixes: &mut State,
    ) -> Result<Option<()>> {
        let fixed = self.fixed_decision_variable_values();
        if !members.iter().any(|v| fixed.contains_key(v)) {
            return Ok(Some(()));
        }
        let row = self.linear_row(id, Equality::EqualToZero)?;
        let live = self.unfixed_binaries(id, &row, members, atol)?;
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
            return Ok(Some(()));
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

    fn unfixed_binaries(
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

    // Returns `Ok(Some(reduced))` for ordinary promotion, `Ok(None)` if no special
    // constraint is needed, and records implied variable fixings in `fixes`.
    fn reduce_sos1(
        &self,
        id: ConstraintID,
        claims: &Claims,
        atol: ATol,
        fixes: &mut State,
    ) -> Result<Option<Claims>> {
        let fixed = |v| self.fixed_decision_variable_value(v);
        if !claims
            .iter()
            .any(|(&x, &claim)| fixed(x).is_some() || fixed(selector_id(x, claim)).is_some())
        {
            return Ok(Some(claims.clone()));
        }
        let row = self.linear_row(id, Equality::LessThanOrEqualToZero)?;
        let selectors: VariableIDSet = claims.iter().map(|(&x, &c)| selector_id(x, c)).collect();
        let live = self.unfixed_binaries(id, &row, &selectors, atol)?;
        let c = row.constant_term();
        crate::ensure!(
            (c == -1.0 || c >= 0.0) && row.linear_terms().all(|(_, a)| a.into_inner() == 1.0),
            "Unexpected SOS1 cardinality row at {id:?}"
        );
        if c > *atol {
            return Err(contradiction(id));
        }
        let another_is_on = c >= 0.0;
        let mut reduced = BTreeMap::new();
        let mut forced = VariableIDSet::new();
        let mut off_members = Vec::new();
        for (&x, &claim) in claims {
            let y = selector_id(x, claim);
            if live.contains(&y) {
                let (key, role) = if fixed(x).is_some() {
                    (y, Claim::Reused)
                } else {
                    (x, claim)
                };
                reduced.insert(key, role);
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
                        forced.insert(y);
                    }
                }
            } else if fixed(y) != Some(1.0) && self.off_implies_zero(x, y, links, atol) {
                off_members.push((x, y));
            }
        }
        let full = another_is_on || !forced.is_empty();
        if full {
            for y in live {
                self.fix(fixes, y, f64::from(forced.contains(&y)), atol)?;
            }
        }
        for (x, y) in off_members {
            if fixed(y) == Some(0.0) || (full && !forced.contains(&y)) {
                self.fix(fixes, x, 0.0, atol)?;
            }
        }
        Ok((!full && !reduced.is_empty()).then_some(reduced))
    }

    // True when `y = 0`, the claimed links, and `x`'s domain force `x = 0`.
    // Continuous variables are excluded because at positive `atol` they can still
    // take a nonzero value within tolerance.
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
        let mut positive = var.bound().upper() <= 0.0;
        let mut negative = var.bound().lower() >= 0.0;
        for link in links.into_iter().flatten() {
            let Ok(row) = self.linear_row(link, Equality::LessThanOrEqualToZero) else {
                continue;
            };
            if row.constant_term() == 0.0 && row.linear_terms().all(|(v, _)| v == x || v == y) {
                let residual = coefficient(&row, x);
                positive |= residual > *atol;
                negative |= -residual > *atol;
            }
        }
        positive && negative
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
