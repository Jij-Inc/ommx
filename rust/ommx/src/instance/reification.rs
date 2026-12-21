//! Reconcile claims made before substitution with the active regular rows.

use super::{
    promotion_view::{
        format_batch_infeasibility, format_one_hot_reify_error, to_core_tolerance_for_reify,
        to_core_var_set, OmmxPromotionView,
    },
    sos1_promotion::{linked_selector, selector_id},
    Instance, Sos1BigMPromotionRequest, Sos1BigMSelectorClaim as Claim,
};
use crate::{
    v1::State, ATol, ConstraintID, Equality, InfeasibleDetected, Kind, Linear, LinearMonomial,
    OneHotConstraintID, Result, Sos1ConstraintID, VariableID, VariableIDSet,
};
use std::{borrow::Cow, collections::BTreeMap};

type Claims = BTreeMap<VariableID, Claim>;

/// Outcome for one source row after substitution.
#[derive(Debug)]
pub enum ReifiedPromotion<Id> {
    /// Propagation may already have deactivated the new constraint.
    Promoted(Id),
    /// All claimed members and selectors are fixed.
    Determined,
    /// The row stays regular and at least one claimed variable is still unfixed.
    LeftRegular,
    /// The source rows and fixed values alone prove a contradiction.
    Infeasible(InfeasibleDetected),
    /// The claimed formulation could not be verified.
    Rejected(crate::Error),
}

/// One outcome per requested regular constraint ID.
pub type ReificationReport<Id> = BTreeMap<ConstraintID, ReifiedPromotion<Id>>;

impl Instance {
    /// Promote OneHot equalities using the member IDs from before substitution.
    /// Use the same tolerance for substitution, promotion, and evaluation.
    ///
    /// A local contradiction is a [`ReifiedPromotion::Infeasible`] outcome.
    /// Failure to apply the combined fixes consumes the instance. Only an
    /// outer [`InfeasibleDetected`] certifies a conflict. Directly conflicting
    /// fixes qualify. For conflicts during propagation, we withhold the
    /// certificate if a retained OneHot or SOS1 promotion source has a
    /// coefficient with `|a| <= atol`. Dropping source rows or their metadata
    /// removes this safeguard.
    pub fn reify_and_promote_one_hot(
        mut self,
        request: &BTreeMap<ConstraintID, VariableIDSet>,
        atol: ATol,
    ) -> Result<(Self, ReificationReport<OneHotConstraintID>)> {
        let core_request = ommx_core::OrderedMap::from_raw_btreemap(
            request
                .iter()
                .map(|(cid, members)| (cid.into_inner(), to_core_var_set(members)))
                .collect(),
        );
        let core_tol = to_core_tolerance_for_reify(atol);
        let plan = ommx_core::plan_reify_and_promote_one_hot(
            &OmmxPromotionView::new(&self),
            &core_request,
            &core_tol,
        )
        .map_err(format_batch_infeasibility)?;

        self.commit_core_one_hot_promotions(&plan.promotions);

        if !plan.derived_fixes.is_empty() {
            let fixes = State::from_iter(
                plan.derived_fixes
                    .as_raw_btreemap()
                    .iter()
                    .map(|(&raw_vid, &val)| (raw_vid, val)),
            );
            self = self.apply_derived_fixes(&fixes, atol)?;
        }

        let view = OmmxPromotionView::new(&self);
        let report = plan
            .outcomes
            .into_raw_btreemap()
            .into_iter()
            .map(|(raw_id, outcome)| {
                let cid = ConstraintID::from(raw_id);
                let mapped = match outcome {
                    ommx_core::ReifiedPromotion::Promoted(target) => {
                        ReifiedPromotion::Promoted(OneHotConstraintID::from(target.into_inner()))
                    }
                    ommx_core::ReifiedPromotion::Determined => ReifiedPromotion::Determined,
                    ommx_core::ReifiedPromotion::LeftRegular => {
                        if let Some(members) =
                            core_request.get(ommx_core::ConstraintID::new(raw_id))
                        {
                            if ommx_core::is_one_hot_determined(&view, members) {
                                ReifiedPromotion::Determined
                            } else {
                                ReifiedPromotion::LeftRegular
                            }
                        } else {
                            ReifiedPromotion::LeftRegular
                        }
                    }
                    ommx_core::ReifiedPromotion::Infeasible(conflict_id) => {
                        ReifiedPromotion::Infeasible(InfeasibleDetected::fixed_values(format!(
                            "Fixed values contradict the formulation at {:?}",
                            ConstraintID::from(conflict_id.into_inner())
                        )))
                    }
                    ommx_core::ReifiedPromotion::Rejected(err) => {
                        ReifiedPromotion::Rejected(format_one_hot_reify_error(err))
                    }
                };
                (cid, mapped)
            })
            .collect();

        Ok((self, report))
    }

    /// Promote SOS1 formulations using the claims made before substitution.
    /// Links of fixed members and selectors remain regular constraints.
    /// As in [`Self::promote_sos1_big_m`], retained checks can observe reconstructed selectors.
    /// Only discrete off members are fixed directly. Native SOS1 propagation can
    /// still set a continuous member to zero.
    ///
    /// The tolerance and instance-consuming error contract is the same as for
    /// [`Self::reify_and_promote_one_hot`].
    pub fn reify_and_promote_sos1_big_m(
        self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> Result<(Self, ReificationReport<Sos1ConstraintID>)> {
        self.reify_batch(
            request,
            atol,
            Self::reify_sos1,
            |model, rows| model.promote_sos1_big_m(&rows),
            |model, claims| {
                let fixed = model.fixed_decision_variable_values();
                claims.iter().all(|(&x, &c)| {
                    fixed.contains_key(&x) && fixed.contains_key(&selector_id(x, c))
                })
            },
        )
    }

    fn reify_batch<R, T, Id>(
        mut self,
        request: &BTreeMap<ConstraintID, R>,
        atol: ATol,
        reify: impl Fn(&Self, ConstraintID, &R, ATol, &mut State) -> Result<Option<T>>,
        promote: impl FnOnce(&mut Self, BTreeMap<ConstraintID, T>) -> BTreeMap<ConstraintID, Result<Id>>,
        determined: impl Fn(&Self, &R) -> bool,
    ) -> Result<(Self, ReificationReport<Id>)> {
        use ReifiedPromotion::*;
        let mut pending = BTreeMap::new();
        let mut report = BTreeMap::new();
        let mut derived = Vec::new();
        for (&id, original) in request {
            // Keep tentative fixes private until the whole request has passed.
            let mut local = State::default();
            match reify(&self, id, original, atol, &mut local) {
                Ok(Some(reduced)) => {
                    pending.insert(id, reduced);
                }
                Ok(None) => {
                    report.insert(id, LeftRegular);
                }
                Err(error) => {
                    let outcome = match error.downcast::<InfeasibleDetected>() {
                        Ok(reason) => Infeasible(reason),
                        Err(other) => Rejected(other),
                    };
                    report.insert(id, outcome);
                    continue;
                }
            }
            if !local.entries.is_empty() {
                derived.push((id, local));
            }
        }
        for (id, result) in promote(&mut self, pending) {
            report.insert(id, result.map_or_else(Rejected, Promoted));
        }
        let mut fixes = State::default();
        for (id, local) in derived {
            if matches!(report[&id], Rejected(_)) {
                continue;
            }
            for (v, value) in local.entries {
                self.fix(&mut fixes, v.into(), value, atol)?;
            }
        }
        if !fixes.entries.is_empty() {
            self = self.apply_derived_fixes(&fixes, atol)?;
        }
        for (&id, outcome) in &mut report {
            if matches!(outcome, LeftRegular) && determined(&self, &request[&id]) {
                *outcome = Determined;
            }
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
        if let Some(old) = fixes.entries.insert(var.into_inner(), value) {
            if old != value {
                crate::bail!(InfeasibleDetected::fixed_values(format!(
                    "Requests derive both {old} and {value} for {var:?}"
                )));
            }
        }
        Ok(())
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
        let row = self.linear_row(id, Equality::LessThanOrEqualToZero)?;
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
                    let residual = self.linear_row(link, Equality::LessThanOrEqualToZero)?;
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
