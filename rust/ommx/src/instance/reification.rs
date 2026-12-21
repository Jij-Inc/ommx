//! Reconcile claims made before substitution with the active regular rows.

use super::{
    promotion_view::{
        format_batch_infeasibility, format_one_hot_reify_error, format_sos1_reify_error,
        from_core_bounds, to_core_sos1_request, to_core_tolerance_for_reify, to_core_var_set,
        OmmxPromotionView,
    },
    Instance, Sos1BigMPromotionRequest,
};
use crate::{
    v1::State, ATol, ConstraintID, InfeasibleDetected, OneHotConstraintID, Result,
    Sos1ConstraintID, VariableIDSet,
};
use std::collections::BTreeMap;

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
        mut self,
        request: &Sos1BigMPromotionRequest,
        atol: ATol,
    ) -> Result<(Self, ReificationReport<Sos1ConstraintID>)> {
        let core_request = to_core_sos1_request(request);
        let core_tol = to_core_tolerance_for_reify(atol);
        let plan = ommx_core::plan_reify_and_promote_sos1_big_m(
            &OmmxPromotionView::new(&self),
            &core_request,
            &core_tol,
        )
        .map_err(format_batch_infeasibility)?;

        let tightened_bounds = from_core_bounds(&plan.tightened_bounds);
        self.commit_core_sos1_promotions(&plan.promotions, &tightened_bounds);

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
                        ReifiedPromotion::Promoted(Sos1ConstraintID::from(target.into_inner()))
                    }
                    ommx_core::ReifiedPromotion::Determined => ReifiedPromotion::Determined,
                    ommx_core::ReifiedPromotion::LeftRegular => {
                        if let Some(claims) = core_request.get(ommx_core::ConstraintID::new(raw_id))
                        {
                            if ommx_core::is_sos1_determined(&view, claims) {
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
                        ReifiedPromotion::Rejected(format_sos1_reify_error(err))
                    }
                };
                (cid, mapped)
            })
            .collect();

        Ok((self, report))
    }
}

#[cfg(test)]
mod tests;
