//! Lightweight read-only [`ommx_core::PromotionView`] adapter over [`Instance`].
//!
//! Converts only the queried regular rows and variables on demand without
//! cloning untouched rows or the fixed-value table.

use super::Instance;
use crate::{
    ATol, Bound, ConstraintID, DecisionVariable, Equality, InfeasibleDetected, Kind, Linear,
    VariableID, VariableIDSet,
};
use ommx_core::{
    BatchInfeasibility, OneHotPromotionError, OneHotReifyError, OrderedSet, PromotionView,
    RegularRowLookup,
};
use std::collections::BTreeSet;

/// Zero-copy read-only [`PromotionView`] over `&Instance`.
pub(super) struct OmmxPromotionView<'a> {
    instance: &'a Instance,
}

impl<'a> OmmxPromotionView<'a> {
    pub(super) fn new(instance: &'a Instance) -> Self {
        Self { instance }
    }
}

pub(super) fn to_core_equality(equality: Equality) -> ommx_core::Equality {
    match equality {
        Equality::EqualToZero => ommx_core::Equality::EqualToZero,
        Equality::LessThanOrEqualToZero => ommx_core::Equality::LessThanOrEqualToZero,
    }
}

pub(super) fn to_core_bound(bound: Bound) -> ommx_core::Bound<f64> {
    let lo = bound.lower().is_finite().then_some(bound.lower());
    let hi = bound.upper().is_finite().then_some(bound.upper());
    ommx_core::Bound::new(lo, hi).expect("valid ommx::Bound converts to valid ommx_core::Bound")
}

pub(super) fn to_core_decision_variable(dv: &DecisionVariable) -> ommx_core::DecisionVariable<f64> {
    let b = to_core_bound(dv.bound());
    match dv.kind() {
        Kind::Continuous => ommx_core::DecisionVariable::continuous(b),
        Kind::Integer => ommx_core::DecisionVariable::integer(b),
        Kind::Binary => ommx_core::DecisionVariable::new(
            ommx_core::Kind::Binary,
            b,
            &ommx_core::Tolerance::exact(),
        )
        .expect("normalized ommx Binary variable has valid binary bound"),
        Kind::SemiContinuous => ommx_core::DecisionVariable::semi_continuous(b),
        Kind::SemiInteger => ommx_core::DecisionVariable::semi_integer(b),
        Kind::FiniteDomain => ommx_core::DecisionVariable::finite_domain(b),
    }
}

pub(super) fn to_core_linear(linear: &Linear) -> ommx_core::Linear<f64> {
    let mut out = ommx_core::Linear::constant(linear.constant_term())
        .expect("ommx::Linear constant term is finite");
    for (var_id, coeff) in linear.linear_terms() {
        let core_coeff = ommx_core::Coefficient::try_new(coeff.into_inner())
            .expect("ommx::Coefficient is finite and non-zero");
        out.add_term(ommx_core::VariableID::new(var_id.into_inner()), core_coeff)
            .expect("ommx::Linear has distinct finite variable terms");
    }
    out
}

pub(super) fn to_core_tolerance_for_reify(atol: ATol) -> ommx_core::Tolerance<f64> {
    // `ATol` allows `+inf` in `ommx`, which is `>= 0.5` and fails binary
    // reification's `2 * eps < 1` check on touched rows while leaving untouched
    // rows eligible for native promotion.
    ommx_core::Tolerance::new_positive(*atol)
        .unwrap_or_else(|_| ommx_core::Tolerance::new_positive(0.5).unwrap())
}

pub(super) fn to_core_var_set(vars: &VariableIDSet) -> OrderedSet<ommx_core::VariableID> {
    let raw: BTreeSet<u64> = vars.iter().map(|v| v.into_inner()).collect();
    OrderedSet::from_raw_btreeset(raw)
}

pub(super) fn from_core_var_set(vars: &OrderedSet<ommx_core::VariableID>) -> VariableIDSet {
    vars.as_raw_btreeset()
        .iter()
        .map(|&raw| VariableID::from(raw))
        .collect()
}

impl<'a> PromotionView<f64> for OmmxPromotionView<'a> {
    fn decision_variable(
        &self,
        var_id: ommx_core::VariableID,
    ) -> Option<ommx_core::DecisionVariable<f64>> {
        self.instance
            .decision_variables
            .get(&VariableID::from(var_id.into_inner()))
            .map(to_core_decision_variable)
    }

    fn fixed_value(&self, var_id: ommx_core::VariableID) -> Option<f64> {
        self.instance
            .fixed_decision_variable_value(VariableID::from(var_id.into_inner()))
    }

    fn regular_row(&self, row_id: ommx_core::ConstraintID) -> RegularRowLookup<f64> {
        let cid = ConstraintID::from(row_id.into_inner());
        let Some(row) = self.instance.constraint_collection.active().get(&cid) else {
            return RegularRowLookup::Missing;
        };
        let eq = to_core_equality(row.equality);
        match row.function().as_linear() {
            Some(lin) => {
                RegularRowLookup::Linear(ommx_core::Constraint::new(eq, to_core_linear(&lin)))
            }
            None => RegularRowLookup::NonLinear { equality: eq },
        }
    }

    fn next_constraint_id(&self) -> Option<u64> {
        self.instance.next_constraint_number().ok()
    }
}

pub(super) fn format_one_hot_promotion_error(err: OneHotPromotionError<f64>) -> crate::Error {
    match err {
        OneHotPromotionError::ConstraintNotFound(id) => {
            let source_constraint_id = ConstraintID::from(id.into_inner());
            crate::error!(
                { ?source_constraint_id },
                "Active regular constraint {:?} was not found",
                source_constraint_id
            )
        }
        OneHotPromotionError::NotEqualityToZero(id) => {
            let source_constraint_id = ConstraintID::from(id.into_inner());
            crate::error!(
                { ?source_constraint_id },
                "Regular constraint {:?} is not an equality-to-zero constraint",
                source_constraint_id
            )
        }
        OneHotPromotionError::NotLinear(id) => {
            let source_constraint_id = ConstraintID::from(id.into_inner());
            crate::error!(
                { ?source_constraint_id },
                "Regular constraint {:?} is not exactly linear",
                source_constraint_id
            )
        }
        OneHotPromotionError::EmptySupport(id) => {
            let source_constraint_id = ConstraintID::from(id.into_inner());
            crate::error!(
                { ?source_constraint_id },
                "Regular constraint {source_constraint_id:?} has no one-hot members"
            )
        }
        OneHotPromotionError::MissingVariable(id) => {
            let variable_id = VariableID::from(id.into_inner());
            crate::error!(
                { ?variable_id },
                "One-hot promotion member {variable_id:?} is not a decision variable"
            )
        }
        OneHotPromotionError::NonBinaryMember(id, kind) => {
            let variable_id = VariableID::from(id.into_inner());
            crate::error!(
                { ?variable_id, ?kind },
                "One-hot promotion member {variable_id:?} must be binary"
            )
        }
        OneHotPromotionError::UnequalCoefficients(id) => {
            let source_constraint_id = ConstraintID::from(id.into_inner());
            crate::error!(
                { ?source_constraint_id },
                "Regular constraint {:?} does not use one common coefficient for all one-hot members",
                source_constraint_id
            )
        }
        OneHotPromotionError::UnexpectedConstant {
            source_constraint_id,
            actual,
            expected,
        } => {
            let source_constraint_id = ConstraintID::from(source_constraint_id.into_inner());
            let constant = crate::Coefficient::try_from(actual).ok();
            let expected_coeff = crate::Coefficient::try_from(expected).ok();
            crate::error!(
                { ?source_constraint_id, ?constant, expected = ?expected_coeff },
                "Regular constraint {:?} has constant coefficient {constant:?}, expected {:?}",
                source_constraint_id,
                expected_coeff
            )
        }
        OneHotPromotionError::ConstraintIDExhausted {
            source_constraint_id,
            promotion_count,
        } => {
            let source_constraint_id = ConstraintID::from(source_constraint_id.into_inner());
            crate::error!(
                { ?source_constraint_id, promotion_count },
                "Cannot allocate OneHot constraint IDs for the compatible promotion batch: constraint ID space exhausted"
            )
        }
        other => crate::error!("One-hot promotion rejected: {other:?}"),
    }
}

pub(super) fn format_one_hot_reify_error(err: OneHotReifyError<f64>) -> crate::Error {
    match err {
        OneHotReifyError::Promotion(e) => format_one_hot_promotion_error(e),
        OneHotReifyError::ExpectedActiveLinearEquality(id) => {
            let id = ConstraintID::from(id.into_inner());
            crate::error!(
                { ?id },
                "Expected an active linear {:?} row at {id:?}",
                Equality::EqualToZero
            )
        }
        OneHotReifyError::ToleranceTooLarge => {
            crate::error!("Binary reification requires atol < 0.5")
        }
        OneHotReifyError::ExpectedBinaryMember(cid, vid) => {
            let id = ConstraintID::from(cid.into_inner());
            let v = VariableID::from(vid.into_inner());
            crate::error!("Expected binary {v:?} in {id:?}")
        }
        OneHotReifyError::NonCanonicalFixedValue(vid, _) => {
            let v = VariableID::from(vid.into_inner());
            crate::error!("Noncanonical fixed value for {v:?}")
        }
        OneHotReifyError::UnexpectedRemainingVariables(cid) => {
            let id = ConstraintID::from(cid.into_inner());
            crate::error!("Unexpected remaining variables in {id:?}")
        }
        OneHotReifyError::UnequalCoefficients(cid) => {
            let id = ConstraintID::from(cid.into_inner());
            crate::error!("Unequal OneHot coefficients in {id:?}")
        }
        OneHotReifyError::UnexpectedConstant(cid) => {
            let id = ConstraintID::from(cid.into_inner());
            crate::error!("Unexpected OneHot constant in {id:?}")
        }
        other => crate::error!("One-hot reification rejected: {other:?}"),
    }
}

pub(super) fn format_batch_infeasibility(err: BatchInfeasibility<f64>) -> crate::Error {
    match err {
        BatchInfeasibility::ValueOutsideDomain(vid, value) => {
            let var = VariableID::from(vid.into_inner());
            InfeasibleDetected::fixed_values(format!("{var:?} = {value} is outside its domain"))
                .into()
        }
        BatchInfeasibility::ConflictingDerivedFixes {
            variable_id,
            first,
            second,
        } => {
            let var = VariableID::from(variable_id.into_inner());
            InfeasibleDetected::fixed_values(format!(
                "Requests derive both {first} and {second} for {var:?}"
            ))
            .into()
        }
        BatchInfeasibility::PropagationConflict(e) => {
            InfeasibleDetected::fixed_values(e.to_string()).into()
        }
        BatchInfeasibility::ConflictingFixedValue {
            variable_id,
            existing,
            derived,
        } => {
            let var = VariableID::from(variable_id.into_inner());
            InfeasibleDetected::fixed_values(format!(
                "Conflicting variable fixings for {var:?}: existing={existing}, new={derived}"
            ))
            .into()
        }
        other => InfeasibleDetected::fixed_values(format!("{other:?}")).into(),
    }
}
