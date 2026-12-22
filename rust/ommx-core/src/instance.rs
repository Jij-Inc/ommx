//! Affine instance used to state and test native promotion contracts.

use crate::{
    Bound, Constraint, ConstraintID, DecisionVariable, DependencyExpr, IdKey, IndicatorConstraint,
    IndicatorConstraintID, Kind, Linear, OneHotConstraint, OneHotConstraintID, OrderedMap,
    OrderedSet, PromotionView, RegularRowLookup, Scalar, Sense, Sos1Constraint, Sos1ConstraintID,
    VariableID,
};

/// Error returned when constructing an [`Instance`] that violates host invariants.
#[derive(Clone, Copy)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum InstanceError {
    /// An expression, fixed value, or constraint referenced a [`VariableID`]
    /// absent from `decision_variables`.
    MissingVariable(VariableID),
    /// An indicator constraint's trigger variable did not have [`Kind::Binary`].
    IndicatorVariableNotBinary(IndicatorConstraintID, VariableID),
    /// A one-hot constraint member variable did not have [`Kind::Binary`].
    OneHotVariableNotBinary(OneHotConstraintID, VariableID),
    /// A stored fixed value was non-finite.
    NonFiniteFixedValue(VariableID),
    /// A fixed variable remained referenced by an active expression or constraint.
    FixedVariableInActiveFormulation(VariableID),
    /// A dependency target variable is not binary, has an invalid source, or is also fixed.
    InvalidDependency(VariableID),
    /// A dependent variable remained referenced by an active expression or constraint.
    DependentVariableInActiveFormulation(VariableID),
    /// A numeric constraint ID appeared in more than one constraint family.
    DuplicateConstraintID(u64),
}

#[cfg(any(test, feature = "std-fmt"))]
impl core::fmt::Display for InstanceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            InstanceError::MissingVariable(var_id) => {
                write!(f, "referenced decision variable {var_id} is not defined")
            }
            InstanceError::IndicatorVariableNotBinary(ic_id, var_id) => {
                write!(
                    f,
                    "indicator constraint {ic_id} references non-binary variable {var_id}"
                )
            }
            InstanceError::OneHotVariableNotBinary(oh_id, var_id) => {
                write!(
                    f,
                    "one-hot constraint {oh_id} references non-binary variable {var_id}"
                )
            }
            InstanceError::NonFiniteFixedValue(var_id) => {
                write!(f, "fixed value for variable {var_id} must be finite")
            }
            InstanceError::FixedVariableInActiveFormulation(var_id) => {
                write!(
                    f,
                    "fixed variable {var_id} cannot remain referenced in active formulation"
                )
            }
            InstanceError::InvalidDependency(var_id) => {
                write!(f, "invalid depth-1 dependency for variable {var_id}")
            }
            InstanceError::DependentVariableInActiveFormulation(var_id) => {
                write!(
                    f,
                    "dependent variable {var_id} cannot remain referenced in active formulation"
                )
            }
            InstanceError::DuplicateConstraintID(raw) => {
                write!(
                    f,
                    "constraint ID {raw} is used by multiple constraint families"
                )
            }
        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl std::error::Error for InstanceError {}

/// An affine optimization instance with fixed values, depth-1 dependent
/// selectors, regular constraints, indicator constraints, one-hot constraints,
/// and SOS1 constraints.
///
/// Metadata (names, labels, provenance) and inactive constraint rows are kept
/// outside `ommx-core`. To ensure newly allocated constraint IDs never collide
/// with inactive constraints stored by an outer host (`ommx`), `Instance`
/// maintains a monotonic `next_constraint_id` watermark (`None` once `u64::MAX`
/// has been allocated or reserved).
///
/// # Invariants
/// - Every [`VariableID`] referenced in `objective`, `fixed_values`,
///   `dependencies`, `constraints`, `indicator_constraints`,
///   `one_hot_constraints`, and `sos1_constraints` exists in `decision_variables`.
/// - Every stored value in `fixed_values` is finite, and no variable in
///   `fixed_values` is referenced by `objective`, `constraints`,
///   `indicator_constraints`, `one_hot_constraints`, or `sos1_constraints`.
/// - Every `(selector, NonzeroIndicator(member))` in `dependencies` has
///   `selector` of [`Kind::Binary`], `member` of non-[`Kind::Binary`],
///   `selector` absent from `fixed_values`, and `selector` absent from active
///   solver input (`objective` and all active constraints).
/// - Every `indicator_constraints` entry has an `indicator_variable` with [`Kind::Binary`].
/// - Every `one_hot_constraints` entry has only [`Kind::Binary`] member variables.
/// - Numeric IDs across `constraints`, `indicator_constraints`,
///   `one_hot_constraints`, and `sos1_constraints` are pairwise disjoint.
/// - If `next_constraint_id == Some(next)`, then every numeric ID in all four
///   constraint collections is strictly less than `next`.
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct Instance<N> {
    sense: Sense,
    objective: Linear<N>,
    decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
    fixed_values: OrderedMap<VariableID, N>,
    dependencies: OrderedMap<VariableID, DependencyExpr>,
    constraints: OrderedMap<ConstraintID, Constraint<N>>,
    indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hot_constraints: OrderedMap<OneHotConstraintID, OneHotConstraint>,
    sos1_constraints: OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    next_constraint_id: Option<u64>,
}

impl<N: Clone> Clone for Instance<N> {
    fn clone(&self) -> Self {
        Self {
            sense: self.sense,
            objective: self.objective.clone(),
            decision_variables: self.decision_variables.clone(),
            fixed_values: self.fixed_values.clone(),
            dependencies: self.dependencies.clone(),
            constraints: self.constraints.clone(),
            indicator_constraints: self.indicator_constraints.clone(),
            one_hot_constraints: self.one_hot_constraints.clone(),
            sos1_constraints: self.sos1_constraints.clone(),
            next_constraint_id: self.next_constraint_id,
        }
    }
}

fn check_linear_variables<N: Scalar>(
    expr: &Linear<N>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = expr.terms().iter();
    while let Some((var_id, _)) = it.next() {
        if !variables.contains_key(var_id) {
            return Err(InstanceError::MissingVariable(var_id));
        }
    }
    Ok(())
}

fn check_fixed_values<N: Scalar>(
    fixed_values: &OrderedMap<VariableID, N>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = fixed_values.iter();
    while let Some((var_id, val)) = it.next() {
        if !variables.contains_key(var_id) {
            return Err(InstanceError::MissingVariable(var_id));
        }
        if !val.is_finite() {
            return Err(InstanceError::NonFiniteFixedValue(var_id));
        }
    }
    Ok(())
}

fn check_constraints_variables<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = constraints.iter();
    while let Some((_, c)) = it.next() {
        check_linear_variables(c.function(), variables)?;
    }
    Ok(())
}

fn check_indicators_variables<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = indicators.iter();
    while let Some((ic_id, ic)) = it.next() {
        let ind_var = ic.indicator_variable();
        match variables.get(ind_var) {
            Some(dv) => {
                if dv.kind() != Kind::Binary {
                    return Err(InstanceError::IndicatorVariableNotBinary(ic_id, ind_var));
                }
            }
            None => return Err(InstanceError::MissingVariable(ind_var)),
        }
        check_linear_variables(ic.function(), variables)?;
    }
    Ok(())
}

fn check_one_hot_members<N: Scalar>(
    oh_id: OneHotConstraintID,
    members: &OrderedSet<VariableID>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        match variables.get(var_id) {
            Some(dv) => {
                if dv.kind() != Kind::Binary {
                    return Err(InstanceError::OneHotVariableNotBinary(oh_id, var_id));
                }
            }
            None => return Err(InstanceError::MissingVariable(var_id)),
        }
    }
    Ok(())
}

fn check_one_hots_variables<N: Scalar>(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = one_hots.iter();
    while let Some((oh_id, oh)) = it.next() {
        check_one_hot_members(oh_id, oh.variables(), variables)?;
    }
    Ok(())
}

fn check_linear_unfixed<N: Scalar>(
    expr: &Linear<N>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = expr.terms().iter();
    while let Some((var_id, _)) = it.next() {
        if fixed.contains_key(var_id) {
            return Err(var_id);
        }
    }
    Ok(())
}

fn check_constraints_unfixed<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = constraints.iter();
    while let Some((_, c)) = it.next() {
        check_linear_unfixed(c.function(), fixed)?;
    }
    Ok(())
}

fn check_indicators_unfixed<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = indicators.iter();
    while let Some((_, ic)) = it.next() {
        let ind_var = ic.indicator_variable();
        if fixed.contains_key(ind_var) {
            return Err(ind_var);
        }
        check_linear_unfixed(ic.function(), fixed)?;
    }
    Ok(())
}

fn check_set_unfixed<N: Scalar>(
    members: &OrderedSet<VariableID>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        if fixed.contains_key(var_id) {
            return Err(var_id);
        }
    }
    Ok(())
}

fn check_one_hots_unfixed<N: Scalar>(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = one_hots.iter();
    while let Some((_, oh)) = it.next() {
        check_set_unfixed(oh.variables(), fixed)?;
    }
    Ok(())
}

fn check_sos1_members<N: Scalar>(
    members: &OrderedSet<VariableID>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        if !variables.contains_key(var_id) {
            return Err(InstanceError::MissingVariable(var_id));
        }
    }
    Ok(())
}

fn check_sos1s_variables<N: Scalar>(
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
) -> Result<(), InstanceError> {
    let mut it = sos1s.iter();
    while let Some((_, s)) = it.next() {
        check_sos1_members(s.variables(), variables)?;
    }
    Ok(())
}

fn check_sos1s_unfixed<N: Scalar>(
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    let mut it = sos1s.iter();
    while let Some((_, s)) = it.next() {
        check_set_unfixed(s.variables(), fixed)?;
    }
    Ok(())
}

fn check_dependencies<N: Scalar>(
    dependencies: &OrderedMap<VariableID, DependencyExpr>,
    variables: &OrderedMap<VariableID, DecisionVariable<N>>,
    fixed_values: &OrderedMap<VariableID, N>,
) -> Result<(), InstanceError> {
    let mut it = dependencies.iter();
    while let Some((sel_id, dep)) = it.next() {
        match variables.get(sel_id) {
            Some(dv) => {
                if dv.kind() != Kind::Binary {
                    return Err(InstanceError::InvalidDependency(sel_id));
                }
            }
            None => return Err(InstanceError::MissingVariable(sel_id)),
        }
        if fixed_values.contains_key(sel_id) {
            return Err(InstanceError::InvalidDependency(sel_id));
        }
        let src_id = dep.source_variable();
        match variables.get(src_id) {
            Some(dv) => {
                if dv.kind() == Kind::Binary {
                    return Err(InstanceError::InvalidDependency(sel_id));
                }
            }
            None => return Err(InstanceError::MissingVariable(src_id)),
        }
    }
    Ok(())
}

fn check_linear_no_deps<N: Scalar>(
    expr: &Linear<N>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    let mut it = expr.terms().iter();
    while let Some((var_id, _)) = it.next() {
        if deps.contains_key(var_id) {
            return Err(var_id);
        }
    }
    Ok(())
}

fn check_set_no_deps(
    members: &OrderedSet<VariableID>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    let mut it = members.iter();
    while let Some(var_id) = it.next() {
        if deps.contains_key(var_id) {
            return Err(var_id);
        }
    }
    Ok(())
}

fn check_constraints_no_deps<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    let mut cit = constraints.iter();
    while let Some((_, c)) = cit.next() {
        check_linear_no_deps(c.function(), deps)?;
    }
    Ok(())
}

fn check_indicators_no_deps<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    let mut iit = indicators.iter();
    while let Some((_, ic)) = iit.next() {
        let ind_var = ic.indicator_variable();
        if deps.contains_key(ind_var) {
            return Err(ind_var);
        }
        check_linear_no_deps(ic.function(), deps)?;
    }
    Ok(())
}

fn check_one_hots_no_deps(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    let mut oit = one_hots.iter();
    while let Some((_, oh)) = oit.next() {
        check_set_no_deps(oh.variables(), deps)?;
    }
    Ok(())
}

fn check_sos1s_no_deps(
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    let mut sit = sos1s.iter();
    while let Some((_, s)) = sit.next() {
        check_set_no_deps(s.variables(), deps)?;
    }
    Ok(())
}

fn check_no_deps_active<N: Scalar>(
    objective: &Linear<N>,
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    deps: &OrderedMap<VariableID, DependencyExpr>,
) -> Result<(), VariableID> {
    check_linear_no_deps(objective, deps)?;
    check_constraints_no_deps(constraints, deps)?;
    check_indicators_no_deps(indicators, deps)?;
    check_one_hots_no_deps(one_hots, deps)?;
    check_sos1s_no_deps(sos1s, deps)?;
    Ok(())
}

fn check_no_fixed_active<N: Scalar>(
    objective: &Linear<N>,
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    fixed: &OrderedMap<VariableID, N>,
) -> Result<(), VariableID> {
    check_linear_unfixed(objective, fixed)?;
    check_constraints_unfixed(constraints, fixed)?;
    check_indicators_unfixed(indicators, fixed)?;
    check_one_hots_unfixed(one_hots, fixed)?;
    check_sos1s_unfixed(sos1s, fixed)?;
    Ok(())
}

fn check_disjoint_constraint_ids<N>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
) -> Result<(), InstanceError> {
    let mut it = indicators.iter();
    while let Some((ic_id, _)) = it.next() {
        let raw = ic_id.raw_id();
        if constraints.contains_key(ConstraintID::new(raw)) {
            return Err(InstanceError::DuplicateConstraintID(raw));
        }
    }
    Ok(())
}

fn check_disjoint_one_hot_ids<N>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
) -> Result<(), InstanceError> {
    let mut it = one_hots.iter();
    while let Some((oh_id, _)) = it.next() {
        let raw = oh_id.raw_id();
        if constraints.contains_key(ConstraintID::new(raw))
            || indicators.contains_key(IndicatorConstraintID::new(raw))
        {
            return Err(InstanceError::DuplicateConstraintID(raw));
        }
    }
    Ok(())
}

fn check_disjoint_sos1_ids<N>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
) -> Result<(), InstanceError> {
    let mut it = sos1s.iter();
    while let Some((s_id, _)) = it.next() {
        let raw = s_id.raw_id();
        if constraints.contains_key(ConstraintID::new(raw))
            || indicators.contains_key(IndicatorConstraintID::new(raw))
            || one_hots.contains_key(OneHotConstraintID::new(raw))
        {
            return Err(InstanceError::DuplicateConstraintID(raw));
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

fn is_allowed_row(
    cid: ConstraintID,
    cardinality: ConstraintID,
    upper_link: Option<ConstraintID>,
    lower_link: Option<ConstraintID>,
) -> bool {
    if cid == cardinality {
        return true;
    }
    if let Some(u) = upper_link {
        if cid == u {
            return true;
        }
    }
    if let Some(l) = lower_link {
        if cid == l {
            return true;
        }
    }
    false
}

fn selector_in_other_constraints<N: Scalar>(
    constraints: &OrderedMap<ConstraintID, Constraint<N>>,
    selector: VariableID,
    cardinality: ConstraintID,
    upper_link: Option<ConstraintID>,
    lower_link: Option<ConstraintID>,
) -> bool {
    let mut it = constraints.iter();
    while let Some((cid, c)) = it.next() {
        if !is_allowed_row(cid, cardinality, upper_link, lower_link)
            && c.function().terms().contains_key(selector)
        {
            return true;
        }
    }
    false
}

fn selector_in_indicators<N: Scalar>(
    indicators: &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
    selector: VariableID,
) -> bool {
    let mut it = indicators.iter();
    while let Some((_, ic)) = it.next() {
        if ic.indicator_variable() == selector || ic.function().terms().contains_key(selector) {
            return true;
        }
    }
    false
}

fn selector_in_one_hots(
    one_hots: &OrderedMap<OneHotConstraintID, OneHotConstraint>,
    selector: VariableID,
) -> bool {
    let mut it = one_hots.iter();
    while let Some((_, oh)) = it.next() {
        if oh.variables().contains(selector) {
            return true;
        }
    }
    false
}

fn selector_in_sos1s(
    sos1s: &OrderedMap<Sos1ConstraintID, Sos1Constraint>,
    selector: VariableID,
) -> bool {
    let mut it = sos1s.iter();
    while let Some((_, s)) = it.next() {
        if s.variables().contains(selector) {
            return true;
        }
    }
    false
}

impl<N: Scalar> PromotionView<N> for Instance<N> {
    #[allow(clippy::manual_map)]
    fn decision_variable(&self, var_id: VariableID) -> Option<DecisionVariable<N>> {
        match self.decision_variables.get(var_id) {
            Some(dv) => Some(dv.clone()),
            None => None,
        }
    }

    fn clip_variable_bound(&self, var_id: VariableID, interval: &Bound<N>) -> Option<Bound<N>> {
        match self.decision_variables.get(var_id) {
            Some(dv) => dv.clip_bound_exact(interval),
            None => None,
        }
    }

    #[allow(clippy::manual_map)]
    fn fixed_value(&self, var_id: VariableID) -> Option<N> {
        match self.fixed_values.get(var_id) {
            Some(v) => Some(v.clone()),
            None => None,
        }
    }

    fn is_dependent(&self, var_id: VariableID) -> bool {
        self.dependencies.contains_key(var_id)
    }

    fn regular_row(&self, row_id: ConstraintID) -> RegularRowLookup<N> {
        match self.constraints.get(row_id) {
            Some(c) => RegularRowLookup::Linear(c.clone()),
            None => RegularRowLookup::Missing,
        }
    }

    fn selector_used_outside(
        &self,
        selector: VariableID,
        cardinality: ConstraintID,
        upper_link: Option<ConstraintID>,
        lower_link: Option<ConstraintID>,
    ) -> bool {
        if self.objective.terms().contains_key(selector) {
            return true;
        }
        if selector_in_other_constraints(
            &self.constraints,
            selector,
            cardinality,
            upper_link,
            lower_link,
        ) {
            return true;
        }
        if selector_in_indicators(&self.indicator_constraints, selector) {
            return true;
        }
        if selector_in_one_hots(&self.one_hot_constraints, selector) {
            return true;
        }
        selector_in_sos1s(&self.sos1_constraints, selector)
    }

    fn next_constraint_id(&self) -> Option<u64> {
        self.next_constraint_id
    }
}

impl<N: Scalar> Instance<N> {
    /// Validate all host invariants and construct an [`Instance`] with empty
    /// `fixed_values` and `one_hot_constraints`.
    pub fn new(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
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

    /// Validate all host invariants and construct an [`Instance`] with empty
    /// `fixed_values` and `one_hot_constraints`, reserving all numeric
    /// constraint IDs up to and including `reserved_max_id`.
    pub fn with_reserved_constraint_id(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
        reserved_max_id: Option<u64>,
    ) -> Result<Self, InstanceError> {
        Self::from_parts(
            sense,
            objective,
            decision_variables,
            OrderedMap::new(),
            constraints,
            indicator_constraints,
            OrderedMap::new(),
            reserved_max_id,
        )
    }

    /// Validate all host invariants and construct an [`Instance`] from all
    /// constituent collections, with empty `dependencies` and `sos1_constraints`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        fixed_values: OrderedMap<VariableID, N>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
        one_hot_constraints: OrderedMap<OneHotConstraintID, OneHotConstraint>,
        reserved_max_id: Option<u64>,
    ) -> Result<Self, InstanceError> {
        Self::from_full_parts(
            sense,
            objective,
            decision_variables,
            fixed_values,
            OrderedMap::new(),
            constraints,
            indicator_constraints,
            one_hot_constraints,
            OrderedMap::new(),
            reserved_max_id,
        )
    }

    /// Validate all host invariants and construct an [`Instance`] from all
    /// constituent collections, including depth-1 `dependencies` and
    /// `sos1_constraints`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_full_parts(
        sense: Sense,
        objective: Linear<N>,
        decision_variables: OrderedMap<VariableID, DecisionVariable<N>>,
        fixed_values: OrderedMap<VariableID, N>,
        dependencies: OrderedMap<VariableID, DependencyExpr>,
        constraints: OrderedMap<ConstraintID, Constraint<N>>,
        indicator_constraints: OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>>,
        one_hot_constraints: OrderedMap<OneHotConstraintID, OneHotConstraint>,
        sos1_constraints: OrderedMap<Sos1ConstraintID, Sos1Constraint>,
        reserved_max_id: Option<u64>,
    ) -> Result<Self, InstanceError> {
        check_linear_variables(&objective, &decision_variables)?;
        check_fixed_values(&fixed_values, &decision_variables)?;
        check_dependencies(&dependencies, &decision_variables, &fixed_values)?;
        check_constraints_variables(&constraints, &decision_variables)?;
        check_indicators_variables(&indicator_constraints, &decision_variables)?;
        check_one_hots_variables(&one_hot_constraints, &decision_variables)?;
        check_sos1s_variables(&sos1_constraints, &decision_variables)?;
        if let Err(var_id) = check_no_fixed_active(
            &objective,
            &constraints,
            &indicator_constraints,
            &one_hot_constraints,
            &sos1_constraints,
            &fixed_values,
        ) {
            return Err(InstanceError::FixedVariableInActiveFormulation(var_id));
        }
        if let Err(var_id) = check_no_deps_active(
            &objective,
            &constraints,
            &indicator_constraints,
            &one_hot_constraints,
            &sos1_constraints,
            &dependencies,
        ) {
            return Err(InstanceError::DependentVariableInActiveFormulation(var_id));
        }
        check_disjoint_constraint_ids(&constraints, &indicator_constraints)?;
        check_disjoint_one_hot_ids(&constraints, &indicator_constraints, &one_hot_constraints)?;
        check_disjoint_sos1_ids(
            &constraints,
            &indicator_constraints,
            &one_hot_constraints,
            &sos1_constraints,
        )?;

        #[allow(clippy::manual_map)]
        let max_regular = match constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        #[allow(clippy::manual_map)]
        let max_indicator = match indicator_constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        #[allow(clippy::manual_map)]
        let max_one_hot = match one_hot_constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        #[allow(clippy::manual_map)]
        let max_sos1 = match sos1_constraints.last_key() {
            Some(k) => Some(k.raw_id()),
            None => None,
        };
        let max_used = max_opt_u64(
            max_opt_u64(
                max_opt_u64(max_opt_u64(max_regular, max_indicator), max_one_hot),
                max_sos1,
            ),
            reserved_max_id,
        );
        let next_constraint_id = match max_used {
            None => Some(0),
            Some(m) => m.checked_add(1),
        };

        Ok(Self {
            sense,
            objective,
            decision_variables,
            fixed_values,
            dependencies,
            constraints,
            indicator_constraints,
            one_hot_constraints,
            sos1_constraints,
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
    pub fn decision_variables(&self) -> &OrderedMap<VariableID, DecisionVariable<N>> {
        &self.decision_variables
    }

    /// Borrow the map of fixed decision variable values.
    pub fn fixed_values(&self) -> &OrderedMap<VariableID, N> {
        &self.fixed_values
    }

    /// Borrow the map of depth-1 dependent variable expressions.
    pub fn dependencies(&self) -> &OrderedMap<VariableID, DependencyExpr> {
        &self.dependencies
    }

    /// Borrow the map of active regular constraints.
    pub fn constraints(&self) -> &OrderedMap<ConstraintID, Constraint<N>> {
        &self.constraints
    }

    /// Borrow the map of active indicator constraints.
    pub fn indicator_constraints(
        &self,
    ) -> &OrderedMap<IndicatorConstraintID, IndicatorConstraint<N>> {
        &self.indicator_constraints
    }

    /// Borrow the map of active one-hot constraints.
    pub fn one_hot_constraints(&self) -> &OrderedMap<OneHotConstraintID, OneHotConstraint> {
        &self.one_hot_constraints
    }

    /// Borrow the map of active SOS1 constraints.
    pub fn sos1_constraints(&self) -> &OrderedMap<Sos1ConstraintID, Sos1Constraint> {
        &self.sos1_constraints
    }

    /// Return the next numeric constraint ID that will be allocated, or `None`
    /// if `u64::MAX` has already been used or reserved.
    pub fn next_constraint_id(&self) -> Option<u64> {
        self.next_constraint_id
    }
}
