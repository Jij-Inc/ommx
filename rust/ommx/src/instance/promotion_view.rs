//! Read-only conversion of queried instance rows and domains for native promotion.

use super::{
    analysis::SolverUseExcept, DecisionVariableUsageEntry, Instance, Sos1BigMSelectorClaim,
};
use crate::{
    Bound, Bounds, ConstraintID, DecisionVariable, Equality, Function, Kind, Linear,
    LinearMonomial, VariableID, VariableIDSet,
};
use ommx_core::{OrderedMap, OrderedSet, PromotionView, RegularRowLookup};
use std::collections::BTreeMap;

/// Read-only view of an instance with usage indexed only for requested selectors.
pub struct OmmxPromotionView<'a> {
    instance: &'a Instance,
    usage: &'a BTreeMap<VariableID, DecisionVariableUsageEntry>,
}

impl<'a> OmmxPromotionView<'a> {
    /// `usage` must be collected from this instance; omitted IDs are not certified isolated.
    pub fn new(
        instance: &'a Instance,
        usage: &'a BTreeMap<VariableID, DecisionVariableUsageEntry>,
    ) -> Self {
        Self { instance, usage }
    }
}

#[inline]
pub fn to_core_equality(equality: Equality) -> ommx_core::Equality {
    match equality {
        Equality::EqualToZero => ommx_core::Equality::EqualToZero,
        Equality::LessThanOrEqualToZero => ommx_core::Equality::LessThanOrEqualToZero,
    }
}

#[inline]
pub fn to_core_bound(bound: Bound) -> ommx_core::Bound<f64> {
    let lo = bound.lower().is_finite().then_some(bound.lower());
    let hi = bound.upper().is_finite().then_some(bound.upper());
    ommx_core::Bound::new(lo, hi).expect("valid ommx::Bound converts to valid ommx_core::Bound")
}

#[inline]
pub fn from_core_bound(bound: &ommx_core::Bound<f64>) -> Bound {
    let lo = bound.lower().copied().unwrap_or(f64::NEG_INFINITY);
    let hi = bound.upper().copied().unwrap_or(f64::INFINITY);
    Bound::new(lo, hi).expect("valid ommx_core::Bound converts to valid ommx::Bound")
}

pub fn from_core_bounds(
    bounds: &OrderedMap<ommx_core::VariableID, ommx_core::Bound<f64>>,
) -> Bounds {
    bounds
        .as_raw_btreemap()
        .iter()
        .map(|(&raw_vid, bound)| (VariableID::from(raw_vid), from_core_bound(bound)))
        .collect()
}

#[inline]
pub fn to_core_decision_variable(dv: &DecisionVariable) -> ommx_core::DecisionVariable<f64> {
    let bound = dv.bound();
    match dv.kind() {
        Kind::Binary if bound.lower() == 0.0 && bound.upper() == 1.0 => {
            ommx_core::DecisionVariable::binary()
        }
        Kind::Binary => ommx_core::DecisionVariable::new(
            ommx_core::Kind::Binary,
            to_core_bound(bound),
            &ommx_core::Tolerance::exact(),
        )
        .expect("normalized ommx Binary variable has valid binary bound"),
        Kind::Continuous => ommx_core::DecisionVariable::continuous(to_core_bound(bound)),
        Kind::Integer => ommx_core::DecisionVariable::integer(to_core_bound(bound)),
        Kind::SemiContinuous => ommx_core::DecisionVariable::semi_continuous(to_core_bound(bound)),
        Kind::SemiInteger => ommx_core::DecisionVariable::semi_integer(to_core_bound(bound)),
        Kind::FiniteDomain => ommx_core::DecisionVariable::finite_domain(to_core_bound(bound)),
    }
}

#[inline]
pub fn to_core_linear(linear: &Linear) -> ommx_core::Linear<f64> {
    let mut raw_terms = BTreeMap::new();
    let mut constant = 0.0_f64;
    for (&monomial, &coeff) in linear.iter() {
        match monomial {
            LinearMonomial::Variable(var_id) => {
                let core_coeff = ommx_core::Coefficient::try_new(coeff.into_inner())
                    .expect("ommx::Coefficient is finite and non-zero");
                raw_terms.insert(var_id.into_inner(), core_coeff);
            }
            LinearMonomial::Constant => {
                constant = coeff.into_inner();
            }
        }
    }
    ommx_core::Linear::from_terms_and_constant(OrderedMap::from_raw_btreemap(raw_terms), constant)
        .expect("ommx::Linear constant term is finite")
}

#[inline]
pub fn from_core_var_set(vars: &OrderedSet<ommx_core::VariableID>) -> VariableIDSet {
    vars.as_raw_btreeset()
        .iter()
        .map(|&raw| VariableID::from(raw))
        .collect()
}

pub fn to_core_sos1_claim(claim: Sos1BigMSelectorClaim) -> ommx_core::Sos1BigMSelectorClaim {
    match claim {
        Sos1BigMSelectorClaim::Reused => ommx_core::Sos1BigMSelectorClaim::Reused,
        Sos1BigMSelectorClaim::Fresh {
            selector,
            upper_link,
            lower_link,
        } => ommx_core::Sos1BigMSelectorClaim::Fresh {
            selector: ommx_core::VariableID::new(selector.into_inner()),
            upper_link: upper_link.map(|id| ommx_core::ConstraintID::new(id.into_inner())),
            lower_link: lower_link.map(|id| ommx_core::ConstraintID::new(id.into_inner())),
        },
    }
}

impl<'a> PromotionView<f64> for OmmxPromotionView<'a> {
    #[inline]
    fn decision_variable(
        &self,
        var_id: ommx_core::VariableID,
    ) -> Option<ommx_core::DecisionVariable<f64>> {
        self.instance
            .decision_variables
            .get(&VariableID::from(var_id.into_inner()))
            .map(to_core_decision_variable)
    }

    #[inline]
    fn clip_variable_bound(
        &self,
        var_id: ommx_core::VariableID,
        interval: &ommx_core::Bound<f64>,
    ) -> Option<ommx_core::Bound<f64>> {
        let vid = VariableID::from(var_id.into_inner());
        let mut updated = self.instance.decision_variables.get(&vid)?.clone();
        updated
            .clip_bound_exact(vid, from_core_bound(interval))
            .ok()?;
        Some(to_core_bound(updated.bound()))
    }

    #[inline]
    fn fixed_value(&self, var_id: ommx_core::VariableID) -> Option<f64> {
        self.instance
            .fixed_decision_variable_value(VariableID::from(var_id.into_inner()))
    }

    #[inline]
    fn is_dependent(&self, var_id: ommx_core::VariableID) -> bool {
        self.instance
            .decision_variable_dependency
            .get(&VariableID::from(var_id.into_inner()))
            .is_some()
    }

    #[inline]
    fn regular_row(&self, row_id: ommx_core::ConstraintID) -> RegularRowLookup<f64> {
        let cid = ConstraintID::from(row_id.into_inner());
        let Some(row) = self.instance.constraint_collection.active().get(&cid) else {
            return RegularRowLookup::Missing;
        };
        let eq = to_core_equality(row.equality);
        match row.function() {
            Function::Zero => {
                RegularRowLookup::Linear(ommx_core::Constraint::new(eq, ommx_core::Linear::zero()))
            }
            Function::Constant(c) => RegularRowLookup::Linear(ommx_core::Constraint::new(
                eq,
                ommx_core::Linear::constant(c.into_inner()).expect("ommx::Coefficient is finite"),
            )),
            Function::Linear(lin) => {
                RegularRowLookup::Linear(ommx_core::Constraint::new(eq, to_core_linear(lin)))
            }
            other => match other.as_linear() {
                Some(lin) => {
                    RegularRowLookup::Linear(ommx_core::Constraint::new(eq, to_core_linear(&lin)))
                }
                None => RegularRowLookup::NonLinear { equality: eq },
            },
        }
    }

    #[inline]
    fn selector_used_outside(
        &self,
        selector: ommx_core::VariableID,
        cardinality: ommx_core::ConstraintID,
        upper_link: Option<ommx_core::ConstraintID>,
        lower_link: Option<ommx_core::ConstraintID>,
    ) -> bool {
        let except = SolverUseExcept {
            regular_constraints: [Some(cardinality), upper_link, lower_link]
                .into_iter()
                .flatten()
                .map(|id| ConstraintID::from(id.into_inner()))
                .collect(),
            ..Default::default()
        };
        // The view contract quantifies all IDs, while this index covers only
        // requested selectors. Certify isolation only for indexed IDs. Every
        // valid Fresh selector occurs in its checked cardinality row, so it
        // has an entry before this query can affect candidate acceptance.
        self.usage
            .get(&VariableID::from(selector.into_inner()))
            .is_none_or(|entry| entry.is_active_except(&except))
    }

    #[inline]
    fn next_constraint_id(&self) -> Option<u64> {
        self.instance.next_constraint_number().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unindexed_objective_use_cannot_certify_selector_isolation() {
        let selector = VariableID::from(7);
        let instance = Instance::new(
            crate::Sense::Minimize,
            Linear::single_term(LinearMonomial::Variable(selector), crate::coeff!(1.0)).into(),
            BTreeMap::from([(selector, DecisionVariable::binary())]),
            BTreeMap::new(),
        )
        .unwrap();
        let usage = BTreeMap::new();
        let view = OmmxPromotionView::new(&instance, &usage);
        assert!(view.selector_used_outside(
            ommx_core::VariableID::new(7),
            ommx_core::ConstraintID::new(0),
            None,
            None,
        ));
    }
}
