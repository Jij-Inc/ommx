//! Root optimization instance owner and atomic Indicator Big-M lowering.

use crate::{
    Coefficient, Constraint, ConstraintID, DecisionVariable, Equality, IdKey, IndicatorConstraint,
    IndicatorConstraintID, IndicatorTriggerValue, Kind, Linear, LinearError, Scalar, Sense,
    SortedVecMap, VariableID,
};

/// Error returned when constructing an [`Instance`] that violates host invariants.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum InstanceError {
    /// An expression or indicator referenced a [`VariableID`] absent from `decision_variables`.
    MissingVariable(VariableID),
    /// An indicator constraint's trigger variable did not have [`Kind::Binary`].
    IndicatorVariableNotBinary(IndicatorConstraintID, VariableID),
    /// A numeric constraint ID appeared in both `constraints` and `indicator_constraints`.
    DuplicateConstraintID(u64),
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for InstanceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            InstanceError::MissingVariable(id) => {
                write!(f, "referenced decision variable {id} is not defined")
            }
            InstanceError::IndicatorVariableNotBinary(ic_id, var_id) => {
                write!(
                    f,
                    "indicator constraint {ic_id} references non-binary variable {var_id}"
                )
            }
            InstanceError::DuplicateConstraintID(raw) => {
                write!(
                    f,
                    "constraint ID {raw} is used by both regular and indicator constraints"
                )
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for InstanceError {}

/// Error returned by Indicator Big-M planning or conversion.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum IndicatorConversionError {
    /// The requested indicator constraint ID is not active in this instance.
    IndicatorNotFound(IndicatorConstraintID),
    /// A variable referenced by the indicator body is missing from `decision_variables`.
    MissingVariable(VariableID),
    /// The indicator body references a variable kind whose split domain is not
    /// supported by interval Big-M lowering (`SemiContinuous` or `SemiInteger`).
    UnsupportedVariableKind(VariableID, Kind),
    /// The indicator body has an unbounded upper endpoint (`+∞`), so the upper
    /// Big-M constant cannot be formed.
    NonFiniteUpperBound(IndicatorConstraintID),
    /// An equality indicator body has an unbounded lower endpoint (`-∞`), so
    /// the lower Big-M constant cannot be formed.
    NonFiniteLowerBound(IndicatorConstraintID),
    /// Interval-bound computation or Big-M row construction overflowed to a
    /// non-finite scalar.
    ArithmeticOverflow,
    /// Allocating the required new [`ConstraintID`]s would overflow `u64::MAX`.
    ConstraintIDExhausted,
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for IndicatorConversionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            IndicatorConversionError::IndicatorNotFound(id) => {
                write!(f, "indicator constraint {id} not found")
            }
            IndicatorConversionError::MissingVariable(id) => {
                write!(f, "decision variable {id} not found")
            }
            IndicatorConversionError::UnsupportedVariableKind(id, kind) => {
                write!(
                    f,
                    "variable {id} has unsupported kind {kind:?} for indicator Big-M lowering"
                )
            }
            IndicatorConversionError::NonFiniteUpperBound(id) => {
                write!(f, "indicator constraint {id} has non-finite upper bound")
            }
            IndicatorConversionError::NonFiniteLowerBound(id) => {
                write!(f, "indicator constraint {id} has non-finite lower bound")
            }
            IndicatorConversionError::ArithmeticOverflow => {
                f.write_str("arithmetic overflow during indicator Big-M lowering")
            }
            IndicatorConversionError::ConstraintIDExhausted => {
                f.write_str("constraint ID space exhausted")
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for IndicatorConversionError {}

/// Output of lowering a single indicator constraint: the removed indicator row
/// paired with the newly allocated regular [`ConstraintID`]s in insertion order.
pub type LoweredIndicator<N> = (IndicatorConstraint<N>, Vec<ConstraintID>);

type PlannedIndicator<N> = (IndicatorConstraintID, Vec<Constraint<N>>);

/// An affine optimization instance with regular and indicator constraints.
///
/// Metadata (names, labels, provenance) and inactive constraint rows are kept
/// outside `ommx-core`. To ensure newly allocated constraint IDs never collide
/// with inactive constraints stored by an outer host (`ommx`), `Instance`
/// maintains a monotonic `next_constraint_id` watermark (`None` once `u64::MAX`
/// has been allocated or reserved).
///
/// # Invariants
/// - Every [`VariableID`] referenced in `objective`, `constraints`, and
///   `indicator_constraints` (both `indicator_variable` and `function`) exists
///   in `decision_variables`.
/// - Every `indicator_constraints` entry has an `indicator_variable` whose
///   [`Kind`] is [`Kind::Binary`].
/// - Numeric IDs across `constraints` and `indicator_constraints` are disjoint.
/// - If `next_constraint_id == Some(next)`, then every numeric ID in
///   `constraints` and `indicator_constraints` is strictly less than `next`.
///
/// Enforced by [`Instance::new`], [`Instance::with_reserved_constraint_id`],
/// and all mutating transformation methods.
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Instance<N> {
    sense: Sense,
    objective: Linear<N>,
    decision_variables: SortedVecMap<VariableID, DecisionVariable<N>>,
    constraints: SortedVecMap<ConstraintID, Constraint<N>>,
    indicator_constraints: SortedVecMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    next_constraint_id: Option<u64>,
}

impl<N: Clone> Clone for Instance<N> {
    fn clone(&self) -> Self {
        Self {
            sense: self.sense,
            objective: self.objective.clone(),
            decision_variables: self.decision_variables.clone(),
            constraints: self.constraints.clone(),
            indicator_constraints: self.indicator_constraints.clone(),
            next_constraint_id: self.next_constraint_id,
        }
    }
}

fn check_linear_variables<N: Scalar>(
    expr: &Linear<N>,
    variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let terms = expr.terms().as_slice();
    let mut i: usize = 0;
    while i < terms.len() {
        let (var_id, _) = &terms[i];
        if !variables.contains_key(*var_id) {
            return Err(InstanceError::MissingVariable(*var_id));
        }
        i += 1;
    }
    Ok(())
}

fn check_constraints_variables<N: Scalar>(
    constraints: &SortedVecMap<ConstraintID, Constraint<N>>,
    variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let c_slice = constraints.as_slice();
    let mut i: usize = 0;
    while i < c_slice.len() {
        check_linear_variables(c_slice[i].1.function(), variables)?;
        i += 1;
    }
    Ok(())
}

fn check_indicators_variables<N: Scalar>(
    indicators: &SortedVecMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let ic_slice = indicators.as_slice();
    let mut j: usize = 0;
    while j < ic_slice.len() {
        let (ic_id, ic) = &ic_slice[j];
        let ind_var = ic.indicator_variable();
        match variables.get(ind_var) {
            Some(dv) => {
                if dv.kind() != Kind::Binary {
                    return Err(InstanceError::IndicatorVariableNotBinary(*ic_id, ind_var));
                }
            }
            None => return Err(InstanceError::MissingVariable(ind_var)),
        }
        check_linear_variables(ic.function(), variables)?;
        j += 1;
    }
    Ok(())
}

fn check_indicator_body_kinds<N: Scalar>(
    terms: &[(VariableID, Coefficient<N>)],
    variables: &SortedVecMap<VariableID, DecisionVariable<N>>,
) -> Result<(), IndicatorConversionError> {
    let mut i: usize = 0;
    while i < terms.len() {
        let var_id = terms[i].0;
        let dv = match variables.get(var_id) {
            Some(v) => v,
            None => return Err(IndicatorConversionError::MissingVariable(var_id)),
        };
        let kind = dv.kind();
        if kind == Kind::SemiContinuous || kind == Kind::SemiInteger {
            return Err(IndicatorConversionError::UnsupportedVariableKind(
                var_id, kind,
            ));
        }
        i += 1;
    }
    Ok(())
}

fn check_disjoint_constraint_ids<N>(
    constraints: &SortedVecMap<ConstraintID, Constraint<N>>,
    indicators: &SortedVecMap<IndicatorConstraintID, IndicatorConstraint<N>>,
) -> Result<(), InstanceError> {
    let c_slice = constraints.as_slice();
    let ic_slice = indicators.as_slice();
    let mut i: usize = 0;
    let mut j: usize = 0;
    while i < c_slice.len() && j < ic_slice.len() {
        let cid = c_slice[i].0.raw_id();
        let iid = ic_slice[j].0.raw_id();
        if cid == iid {
            return Err(InstanceError::DuplicateConstraintID(cid));
        }
        if cid < iid {
            i += 1;
        } else {
            j += 1;
        }
    }
    Ok(())
}

fn max_opt_u64(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(x), Some(y)) => {
            if x >= y {
                Some(x)
            } else {
                Some(y)
            }
        }
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

fn advance_next_id(
    mut next: Option<u64>,
    count: usize,
) -> Result<Option<u64>, IndicatorConversionError> {
    let mut i: usize = 0;
    while i < count {
        match next {
            Some(id) => {
                next = id.checked_add(1);
            }
            None => return Err(IndicatorConversionError::ConstraintIDExhausted),
        }
        i += 1;
    }
    Ok(next)
}

fn map_linear_err(err: LinearError) -> IndicatorConversionError {
    match err {
        LinearError::MissingVariable(v) => IndicatorConversionError::MissingVariable(v),
        LinearError::NonFinite => IndicatorConversionError::ArithmeticOverflow,
    }
}

impl<N: Scalar> Instance<N> {
    /// Validate all host invariants and construct an [`Instance`].
    pub fn new(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: SortedVecMap<VariableID, DecisionVariable<N>>,
        constraints: SortedVecMap<ConstraintID, Constraint<N>>,
        indicator_constraints: SortedVecMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    ) -> Result<Self, InstanceError> {
        Self::with_reserved_constraint_id(
            sense,
            objective,
            decision_variables,
            constraints,
            indicator_constraints,
            None,
        )
    }

    /// Validate all host invariants and construct an [`Instance`], reserving
    /// all numeric constraint IDs up to and including `reserved_max_id` (for
    /// example, inactive constraint IDs owned by an outer host).
    pub fn with_reserved_constraint_id(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: SortedVecMap<VariableID, DecisionVariable<N>>,
        constraints: SortedVecMap<ConstraintID, Constraint<N>>,
        indicator_constraints: SortedVecMap<IndicatorConstraintID, IndicatorConstraint<N>>,
        reserved_max_id: Option<u64>,
    ) -> Result<Self, InstanceError> {
        check_linear_variables(&objective, &decision_variables)?;
        check_constraints_variables(&constraints, &decision_variables)?;
        check_indicators_variables(&indicator_constraints, &decision_variables)?;
        check_disjoint_constraint_ids(&constraints, &indicator_constraints)?;

        #[allow(clippy::manual_map)] // Avoid Option::map closures in Aeneas extraction.
        let max_regular = match constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        #[allow(clippy::manual_map)] // Avoid Option::map closures in Aeneas extraction.
        let max_indicator = match indicator_constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        let max_used = max_opt_u64(max_opt_u64(max_regular, max_indicator), reserved_max_id);
        let next_constraint_id = match max_used {
            None => Some(0),
            Some(m) => m.checked_add(1),
        };

        Ok(Self {
            sense,
            objective,
            decision_variables,
            constraints,
            indicator_constraints,
            next_constraint_id,
        })
    }

    /// Return the optimization sense.
    pub fn sense(&self) -> Sense {
        self.sense
    }

    /// Borrow the objective function.
    pub fn objective(&self) -> &Linear<N> {
        &self.objective
    }

    /// Borrow the map of decision variables.
    pub fn decision_variables(&self) -> &SortedVecMap<VariableID, DecisionVariable<N>> {
        &self.decision_variables
    }

    /// Borrow the map of active regular constraints.
    pub fn constraints(&self) -> &SortedVecMap<ConstraintID, Constraint<N>> {
        &self.constraints
    }

    /// Borrow the map of active indicator constraints.
    pub fn indicator_constraints(
        &self,
    ) -> &SortedVecMap<IndicatorConstraintID, IndicatorConstraint<N>> {
        &self.indicator_constraints
    }

    /// Return the next numeric constraint ID that will be allocated, or `None`
    /// if `u64::MAX` has already been used or reserved.
    pub fn next_constraint_id(&self) -> Option<u64> {
        self.next_constraint_id
    }

    /// Validate a single indicator constraint and plan its Big-M regular rows.
    ///
    /// Read-only (`&self`): never mutates the instance. Returns 0, 1, or 2
    /// `LessThanOrEqualToZero` constraints (upper side first if `u > 0`, then
    /// lower side for equality indicators if `l < 0`).
    pub fn plan_indicator_conversion(
        &self,
        indicator_id: IndicatorConstraintID,
    ) -> Result<Vec<Constraint<N>>, IndicatorConversionError> {
        let ic = match self.indicator_constraints.get(indicator_id) {
            Some(c) => c,
            None => return Err(IndicatorConversionError::IndicatorNotFound(indicator_id)),
        };

        // Reject split-domain semi-continuous / semi-integer variables: interval
        // evaluation over [l, u] omits {0} when 0 ∉ [l, u] and can under-bound
        // the Big-M constants.
        check_indicator_body_kinds(ic.function().terms().as_slice(), &self.decision_variables)?;

        let fbound = match ic.function().evaluate_bound(&self.decision_variables) {
            Ok(b) => b,
            Err(e) => return Err(map_linear_err(e)),
        };

        let zero = N::zero();

        // Upper side is always considered: require a finite upper bound, emit iff u > 0.
        let upper_val = match fbound.upper() {
            Some(u) => u,
            None => return Err(IndicatorConversionError::NonFiniteUpperBound(indicator_id)),
        };
        let upper_big_m = if zero.lt_ref(upper_val) {
            match Coefficient::try_new(upper_val.clone()) {
                Ok(c) => Some(c),
                Err(_) => return Err(IndicatorConversionError::ArithmeticOverflow),
            }
        } else {
            None
        };

        // Lower side is considered only for equality indicators: require finite lower bound, emit iff l < 0.
        let lower_big_m = match ic.equality() {
            Equality::LessThanOrEqualToZero => None,
            Equality::EqualToZero => {
                let lower_val = match fbound.lower() {
                    Some(l) => l,
                    None => {
                        return Err(IndicatorConversionError::NonFiniteLowerBound(indicator_id))
                    }
                };
                if lower_val.lt_ref(&zero) {
                    match Coefficient::try_new(lower_val.clone()) {
                        Ok(c) => Some(c),
                        Err(_) => return Err(IndicatorConversionError::ArithmeticOverflow),
                    }
                } else {
                    None
                }
            }
        };

        let ind_var = ic.indicator_variable();
        let trigger = ic.trigger_value();
        let mut generated: Vec<Constraint<N>> = Vec::with_capacity(2);

        if let Some(u) = upper_big_m {
            let row = match trigger {
                IndicatorTriggerValue::One => {
                    // f(x) + u * y - u <= 0
                    let y_term = Linear::single_term(ind_var, u.clone());
                    let with_y = match ic.function().add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    let shift = match Linear::constant(u.neg_ref().into_inner()) {
                        Ok(c) => c,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    match with_y.add_ref(&shift) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
                IndicatorTriggerValue::Zero => {
                    // f(x) - u * y <= 0
                    let y_term = Linear::single_term(ind_var, u.neg_ref());
                    match ic.function().add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
            };
            generated.push(Constraint::less_than_or_equal_to_zero(row));
        }

        if let Some(l) = lower_big_m {
            let neg_f = ic.function().neg_ref();
            let row = match trigger {
                IndicatorTriggerValue::One => {
                    // -f(x) - l * y + l <= 0
                    let y_term = Linear::single_term(ind_var, l.neg_ref());
                    let with_y = match neg_f.add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    let shift = match Linear::constant(l.into_inner()) {
                        Ok(c) => c,
                        Err(e) => return Err(map_linear_err(e)),
                    };
                    match with_y.add_ref(&shift) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
                IndicatorTriggerValue::Zero => {
                    // -f(x) + l * y <= 0
                    let y_term = Linear::single_term(ind_var, l);
                    match neg_f.add_ref(&y_term) {
                        Ok(f) => f,
                        Err(e) => return Err(map_linear_err(e)),
                    }
                }
            };
            generated.push(Constraint::less_than_or_equal_to_zero(row));
        }

        Ok(generated)
    }

    /// Commit a pre-validated conversion plan assuming ID capacity was already verified.
    fn apply_indicator_plan(
        &mut self,
        indicator_id: IndicatorConstraintID,
        generated: Vec<Constraint<N>>,
    ) -> Result<LoweredIndicator<N>, IndicatorConversionError> {
        let mut new_ids: Vec<ConstraintID> = Vec::with_capacity(generated.len());
        let mut i: usize = 0;
        while i < generated.len() {
            let raw_id = match self.next_constraint_id {
                Some(v) => v,
                None => return Err(IndicatorConversionError::ConstraintIDExhausted),
            };
            self.next_constraint_id = raw_id.checked_add(1);
            let cid = ConstraintID::new(raw_id);
            self.constraints.insert(cid, generated[i].clone());
            new_ids.push(cid);
            i += 1;
        }
        let removed = match self.indicator_constraints.remove(indicator_id) {
            Some(ic) => ic,
            None => return Err(IndicatorConversionError::IndicatorNotFound(indicator_id)),
        };
        Ok((removed, new_ids))
    }

    /// Atomically lower a single indicator constraint to regular Big-M constraints.
    ///
    /// Returns the removed [`IndicatorConstraint`] (so an outer host can archive
    /// it in an inactive collection) and the newly allocated [`ConstraintID`]s
    /// in insertion order (upper side first if emitted, then lower side).
    ///
    /// On any error (missing ID, unsupported semi-continuous/semi-integer kind,
    /// non-finite required bound, arithmetic overflow, or exhausted ID space),
    /// `self` is left completely unchanged.
    pub fn convert_indicator_to_constraint(
        &mut self,
        indicator_id: IndicatorConstraintID,
    ) -> Result<LoweredIndicator<N>, IndicatorConversionError> {
        let generated = self.plan_indicator_conversion(indicator_id)?;
        let _ = advance_next_id(self.next_constraint_id, generated.len())?;
        self.apply_indicator_plan(indicator_id, generated)
    }

    fn plan_all_indicators(&self) -> Result<Vec<PlannedIndicator<N>>, IndicatorConversionError> {
        let ic_slice = self.indicator_constraints.as_slice();
        let count = ic_slice.len();
        let mut plans: Vec<PlannedIndicator<N>> = Vec::with_capacity(count);
        let mut sim_next = self.next_constraint_id;
        let mut i: usize = 0;
        while i < count {
            let ic_id = ic_slice[i].0;
            let generated = self.plan_indicator_conversion(ic_id)?;
            sim_next = advance_next_id(sim_next, generated.len())?;
            plans.push((ic_id, generated));
            i += 1;
        }
        Ok(plans)
    }

    fn apply_all_indicator_plans(
        &mut self,
        plans: Vec<PlannedIndicator<N>>,
    ) -> Result<SortedVecMap<IndicatorConstraintID, LoweredIndicator<N>>, IndicatorConversionError>
    {
        let mut results: SortedVecMap<IndicatorConstraintID, LoweredIndicator<N>> =
            SortedVecMap::new();
        let mut j: usize = 0;
        while j < plans.len() {
            let ic_id = plans[j].0;
            let generated = plans[j].1.clone();
            let applied = self.apply_indicator_plan(ic_id, generated)?;
            results.try_push_ascending(ic_id, applied);
            j += 1;
        }
        Ok(results)
    }

    /// Atomically lower every active indicator constraint to regular Big-M constraints.
    ///
    /// Plans all active indicators and checks total [`ConstraintID`] capacity
    /// before mutating `self`. If any indicator fails validation or total ID
    /// capacity is insufficient, `self` is left completely unchanged.
    pub fn convert_all_indicators_to_constraints(
        &mut self,
    ) -> Result<SortedVecMap<IndicatorConstraintID, LoweredIndicator<N>>, IndicatorConversionError>
    {
        let plans = self.plan_all_indicators()?;
        self.apply_all_indicator_plans(plans)
    }
}
