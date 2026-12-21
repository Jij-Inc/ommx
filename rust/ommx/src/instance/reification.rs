//! Reconcile claims made before substitution with the active regular rows.

use super::{
    sos1_promotion::{linked_selector, selector_id},
    Instance, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim as Claim,
};
use crate::{
    v1::State, ATol, ConstraintID, Equality, InfeasibleDetected, Kind, Linear, LinearMonomial,
    OneHotConstraintID, Result, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

type Claims = BTreeMap<VariableID, Claim>;

/// Each source maps to its promoted ID, `Ok(None)` if left regular, or a rejection.
/// An ID records a promotion even if propagation then deactivated the new row.
/// Reduced requests have the same projection and tolerance limits as native promotion.
/// Propagation conflicts concern the instance after this and earlier promotions,
/// whose original rows may admit more points at the same tolerance.
pub type ReifiedPromotion<ID> = BTreeMap<ConstraintID, Result<Option<ID>>>;

impl Instance {
    /// Promote OneHot equalities using the member IDs from before substitution.
    /// Use the same tolerance for substitution, promotion, and evaluation.
    ///
    /// This consumes the instance even on failure. Downcast the outer error to
    /// [`InfeasibleDetected`] to distinguish contradictory fixes from other errors.
    pub fn reify_and_promote_one_hot(
        mut self,
        request: &BTreeMap<ConstraintID, VariableIDSet>,
        atol: ATol,
    ) -> Result<(Self, ReifiedPromotion<OneHotConstraintID>)> {
        let mut pending = BTreeSet::new();
        let mut report = BTreeMap::new();
        let mut fixes = State::default();
        for (&id, members) in request {
            let outcome = self.reify_one_hot(id, members, atol, &mut fixes);
            if pending_request(&mut report, id, outcome)?.is_some() {
                pending.insert(id);
            }
        }
        let promoted = self.promote_one_hot(&pending);
        self.finish_reification(atol, fixes, report, promoted)
    }

    /// Promote SOS1 formulations using the claims made before substitution.
    /// Links of fixed members and selectors remain regular constraints.
    /// As in native promotion, retained checks can observe reconstructed selectors.
    /// Only discrete off members are fixed directly. Native SOS1 propagation can
    /// still set a continuous member to zero.
    /// Use the same tolerance for substitution, promotion, and evaluation.
    ///
    /// This consumes the instance even on failure. Downcast the outer error to
    /// [`InfeasibleDetected`] to distinguish contradictory fixes from other errors.
    pub fn reify_and_promote_sos1_big_m(
        mut self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> Result<(Self, ReifiedPromotion<Sos1ConstraintID>)> {
        let mut pending = BTreeMap::new();
        let mut report = BTreeMap::new();
        let mut fixes = State::default();
        for (&id, claims) in request {
            let outcome = self.reify_sos1(id, claims, atol, &mut fixes);
            if let Some(reduced) = pending_request(&mut report, id, outcome)? {
                pending.insert(id, reduced);
            }
        }
        let promoted = self.promote_sos1_big_m(&pending);
        self.finish_reification(atol, fixes, report, promoted)
    }

    fn finish_reification<ID>(
        self,
        atol: ATol,
        fixes: State,
        mut report: ReifiedPromotion<ID>,
        promoted: BTreeMap<ConstraintID, Result<ID>>,
    ) -> Result<(Self, ReifiedPromotion<ID>)> {
        report.extend(
            promoted
                .into_iter()
                .map(|(id, result)| (id, result.map(Some))),
        );
        let instance = if fixes.entries.is_empty() {
            self
        } else {
            self.into_partial_evaluated(&fixes, atol).map_err(|e| {
                match e.downcast::<crate::infeasibility::PropagationConflict>() {
                    Ok(conflict) => InfeasibleDetected::fixed_values(conflict.0).into(),
                    Err(other) => other,
                }
            })?
        };
        Ok((instance, report))
    }

    fn residual(&self, id: ConstraintID, equality: Equality) -> Result<Cow<'_, Linear>> {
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
        let old = fixes.entries.insert(var.into_inner(), value);
        if dv.check_value_consistency(var, value, atol).is_err() || old.is_some_and(|v| v != value)
        {
            crate::bail!(InfeasibleDetected::fixed_values(format!(
                "Conflicting fixing {var:?} = {value}"
            )));
        }
        Ok(())
    }

    fn reify_one_hot(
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
        let row = self.residual(id, Equality::EqualToZero)?;
        let (live, ones) = self.check_cardinality(id, &row, members, atol)?;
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
        if c.signum() == a.signum() && !atol.approx_is_zero(c) {
            return Err(contradiction(id));
        }
        if c == -a && (live.len() > 1 || atol.approx_is_zero(a)) {
            return Ok(Some(()));
        }
        match ones {
            _ if c == -a => {
                self.fix(fixes, *live.first().unwrap(), 1.0, atol)?;
                Ok(None)
            }
            1 if c == 0.0 && !atol.approx_is_zero(a) => {
                for v in live {
                    self.fix(fixes, v, 0.0, atol)?;
                }
                Ok(None)
            }
            _ => crate::bail!("Unexpected OneHot constant in {id:?}"),
        }
    }

    fn check_cardinality(
        &self,
        id: ConstraintID,
        row: &Linear,
        selectors: &VariableIDSet,
        atol: ATol,
    ) -> Result<(VariableIDSet, usize)> {
        crate::ensure!(atol < 0.5, "Binary reification requires atol < 0.5");
        let mut live = VariableIDSet::new();
        let mut ones = 0;
        for &v in selectors {
            let kind = self.decision_variables().get(&v).map(|d| d.kind());
            crate::ensure!(
                kind == Some(Kind::Binary),
                "Expected binary {v:?} in {id:?}"
            );
            match self.fixed_decision_variable_value(v) {
                None => {
                    live.insert(v);
                }
                Some(0.0) => {}
                Some(1.0) => ones += 1,
                Some(_) => crate::bail!("Noncanonical fixed value for {v:?}"),
            }
        }
        let support: VariableIDSet = row.linear_terms().map(|(v, _)| v).collect();
        crate::ensure!(support == live, "Unexpected remaining variables in {id:?}");
        Ok((live, ones))
    }

    fn reify_sos1(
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
        let row = self.residual(id, Equality::LessThanOrEqualToZero)?;
        let selectors: VariableIDSet = claims.iter().map(|(&x, &c)| selector_id(x, c)).collect();
        crate::ensure!(
            selectors.len() == claims.len(),
            "Repeated selector in {id:?}"
        );
        let (live, ones) = self.check_cardinality(id, &row, &selectors, atol)?;
        crate::ensure!(
            row.constant_term() == ones as f64 - 1.0
                && row.linear_terms().all(|(_, a)| a.into_inner() == 1.0),
            "Unexpected SOS1 cardinality row at {id:?}"
        );

        if ones > 1 {
            return Err(contradiction(id));
        }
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
                crate::ensure!(
                    reduced.insert(key, role).is_none(),
                    "Duplicate member {key:?}"
                );
                if self.decision_variables()[&y].bound().lower() == 1.0 {
                    forced.insert(y);
                }
            }
            let Some((_, links)) = linked_selector(claim) else {
                continue;
            };
            if fixed(x).is_some() {
                for link in links.into_iter().flatten() {
                    let residual = self.residual(link, Equality::LessThanOrEqualToZero)?;
                    crate::ensure!(
                        residual
                            .linear_terms()
                            .all(|(v, a)| v == y && a.into_inner() < 0.0),
                        "Unexpected substituted link {link:?}"
                    );
                    let c = residual.constant_term();
                    let b = coefficient(&residual, y);
                    // With a fixed selector the entire link is constant.
                    if c + b > *atol {
                        return Err(contradiction(link));
                    }
                    if c > *atol {
                        forced.insert(y);
                    }
                }
            } else if fixed(y) != Some(1.0) && self.off_implies_zero(x, y, links, atol) {
                off_members.push((x, y));
                let member = &self.decision_variables()[&x];
                if member.check_value_consistency(x, 0.0, atol).is_err() {
                    if fixed(y) == Some(0.0) {
                        return Err(contradiction(id));
                    }
                    forced.insert(y);
                }
            }
        }
        if ones + forced.len() > 1 {
            return Err(contradiction(id));
        }
        let full = ones == 1 || !forced.is_empty();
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

    // Exclude each sign by the domain or by a link at the nearest nonzero
    // value. At positive tolerance an off continuous member can still be tiny.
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
            let Ok(row) = self.residual(link, Equality::LessThanOrEqualToZero) else {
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

fn pending_request<T, ID>(
    report: &mut ReifiedPromotion<ID>,
    id: ConstraintID,
    outcome: Result<Option<T>>,
) -> Result<Option<T>> {
    let result = match outcome {
        Ok(Some(request)) => return Ok(Some(request)),
        Ok(None) => Ok(None),
        Err(error) if error.is::<InfeasibleDetected>() => return Err(error),
        Err(error) => Err(error),
    };
    report.insert(id, result);
    Ok(None)
}

#[cfg(test)]
mod tests;
