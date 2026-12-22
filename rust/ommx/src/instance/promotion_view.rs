//! Lightweight read-only [`ommx_core::PromotionView`] adapter over [`Instance`].
//!
//! Converts only the queried regular rows and variables on demand without
//! cloning untouched rows or the fixed-value table. Error formatting lives in
//! `ommx-core`'s `Display` implementations (`std-fmt` feature), keeping this
//! trusted adapter strictly limited to read-only queries and type conversions.

use super::{
    analysis::used_outside_regular_triple, DecisionVariableUsage, Instance,
    Sos1BigMPromotionRequest, Sos1BigMSelectorClaim,
};
use crate::{
    ATol, Bound, Bounds, ConstraintID, DecisionVariable, Equality, Function, InfeasibleDetected,
    Kind, Linear, LinearMonomial, VariableID, VariableIDSet,
};
use ommx_core::{
    BatchInfeasibility, OneHotPromotionError, OneHotReifyError, OrderedMap, OrderedSet,
    PromotionView, RegularRowLookup, Sos1PromotionError, Sos1ReifyError,
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
};

/// Zero-copy read-only [`PromotionView`] over `&Instance`.
///
/// Builds [`DecisionVariableUsage`] lazily at most once per view (and never
/// for One-Hot requests or empty SOS1 promotion batches).
pub(super) struct OmmxPromotionView<'a> {
    instance: &'a Instance,
    usage: OnceCell<DecisionVariableUsage<'a>>,
}

impl<'a> OmmxPromotionView<'a> {
    #[inline]
    pub(super) fn new(instance: &'a Instance) -> Self {
        Self {
            instance,
            usage: OnceCell::new(),
        }
    }
}

#[inline]
pub(super) fn to_core_equality(equality: Equality) -> ommx_core::Equality {
    match equality {
        Equality::EqualToZero => ommx_core::Equality::EqualToZero,
        Equality::LessThanOrEqualToZero => ommx_core::Equality::LessThanOrEqualToZero,
    }
}

#[inline]
pub(super) fn to_core_bound(bound: Bound) -> ommx_core::Bound<f64> {
    let lo = bound.lower().is_finite().then_some(bound.lower());
    let hi = bound.upper().is_finite().then_some(bound.upper());
    ommx_core::Bound::new(lo, hi).expect("valid ommx::Bound converts to valid ommx_core::Bound")
}

#[inline]
pub(super) fn from_core_bound(bound: &ommx_core::Bound<f64>) -> Bound {
    let lo = bound.lower().copied().unwrap_or(f64::NEG_INFINITY);
    let hi = bound.upper().copied().unwrap_or(f64::INFINITY);
    Bound::new(lo, hi).expect("valid ommx_core::Bound converts to valid ommx::Bound")
}

pub(super) fn from_core_bounds(
    bounds: &OrderedMap<ommx_core::VariableID, ommx_core::Bound<f64>>,
) -> Bounds {
    bounds
        .as_raw_btreemap()
        .iter()
        .map(|(&raw_vid, bound)| (VariableID::from(raw_vid), from_core_bound(bound)))
        .collect()
}

#[inline]
pub(super) fn to_core_decision_variable(dv: &DecisionVariable) -> ommx_core::DecisionVariable<f64> {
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
pub(super) fn to_core_linear(linear: &Linear) -> ommx_core::Linear<f64> {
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

pub(super) fn to_core_tolerance_for_reify(atol: ATol) -> ommx_core::Tolerance<f64> {
    // `ATol` allows `+inf` in `ommx`, which is `>= 0.5` and fails binary
    // reification's `2 * eps < 1` check on touched rows while leaving untouched
    // rows eligible for native promotion.
    ommx_core::Tolerance::new_positive(*atol)
        .unwrap_or_else(|_| ommx_core::Tolerance::new_positive(0.5).unwrap())
}

#[inline]
pub(super) fn to_core_var_set(vars: &VariableIDSet) -> OrderedSet<ommx_core::VariableID> {
    let raw: BTreeSet<u64> = vars.iter().map(|v| v.into_inner()).collect();
    OrderedSet::from_raw_btreeset(raw)
}

#[inline]
pub(super) fn from_core_var_set(vars: &OrderedSet<ommx_core::VariableID>) -> VariableIDSet {
    vars.as_raw_btreeset()
        .iter()
        .map(|&raw| VariableID::from(raw))
        .collect()
}

pub(super) fn to_core_sos1_claim(claim: Sos1BigMSelectorClaim) -> ommx_core::Sos1BigMSelectorClaim {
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
        Sos1BigMSelectorClaim::FreshIfIsolated {
            selector,
            upper_link,
            lower_link,
        } => ommx_core::Sos1BigMSelectorClaim::FreshIfIsolated {
            selector: ommx_core::VariableID::new(selector.into_inner()),
            upper_link: upper_link.map(|id| ommx_core::ConstraintID::new(id.into_inner())),
            lower_link: lower_link.map(|id| ommx_core::ConstraintID::new(id.into_inner())),
        },
    }
}

pub(super) fn to_core_sos1_request(
    request: &Sos1BigMPromotionRequest,
) -> OrderedMap<
    ommx_core::ConstraintID,
    OrderedMap<ommx_core::VariableID, ommx_core::Sos1BigMSelectorClaim>,
> {
    OrderedMap::from_raw_btreemap(
        request
            .iter()
            .map(|(cid, claims)| {
                let raw_claims: BTreeMap<u64, ommx_core::Sos1BigMSelectorClaim> = claims
                    .iter()
                    .map(|(vid, &claim)| (vid.into_inner(), to_core_sos1_claim(claim)))
                    .collect();
                (cid.into_inner(), OrderedMap::from_raw_btreemap(raw_claims))
            })
            .collect(),
    )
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
        let usage = self
            .usage
            .get_or_init(|| self.instance.decision_variable_usage());
        let Some(entry) = usage.get(VariableID::from(selector.into_inner())) else {
            return false;
        };
        used_outside_regular_triple(
            entry,
            ConstraintID::from(cardinality.into_inner()),
            upper_link.map(|id| ConstraintID::from(id.into_inner())),
            lower_link.map(|id| ConstraintID::from(id.into_inner())),
        )
    }

    #[inline]
    fn next_constraint_id(&self) -> Option<u64> {
        self.instance.next_constraint_number().ok()
    }
}

pub(super) fn format_one_hot_promotion_error(err: OneHotPromotionError<f64>) -> crate::Error {
    crate::error!("{err}")
}

pub(super) fn format_one_hot_reify_error(err: OneHotReifyError<f64>) -> crate::Error {
    crate::error!("{err}")
}

pub(super) fn format_sos1_promotion_error(err: Sos1PromotionError<f64>) -> crate::Error {
    crate::error!("{err}")
}

pub(super) fn format_sos1_reify_error(err: Sos1ReifyError<f64>) -> crate::Error {
    crate::error!("{err}")
}

pub(super) fn format_batch_infeasibility(err: BatchInfeasibility<f64>) -> crate::Error {
    InfeasibleDetected::fixed_values(err.to_string()).into()
}
