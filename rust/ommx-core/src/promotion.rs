//! Validation of native OneHot equalities through a read-only instance view.

use crate::{
    Bound, Coefficient, Constraint, ConstraintID, DecisionVariable, Equality, Kind,
    OneHotConstraint, OrderedMap, OrderedSet, Scalar, VariableID,
};

/// Result of looking up a regular constraint row in a [`PromotionView`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub enum RegularRowLookup<N> {
    /// No active regular constraint with the requested ID exists.
    Missing,
    /// An active regular constraint exists, but its function is not linear.
    NonLinear {
        /// Comparison relation of the active non-linear row.
        equality: Equality,
    },
    /// An active linear regular constraint.
    Linear(Constraint<N>),
}

/// Read-only instance queries used by native promotion validators.
///
/// Intentionally associated-type-free for clean Aeneas extraction.
pub trait PromotionView<N> {
    /// Look up a decision variable's domain definition.
    fn decision_variable(&self, var_id: VariableID) -> Option<DecisionVariable<N>>;

    /// Clip a decision variable's domain to `interval` and return the resulting
    /// convex-hull bound, or `None` if `var_id` is absent or the clipped domain
    /// is empty.
    ///
    /// Hosts with richer domain representations (such as `Kind::FiniteDomain`)
    /// filter their exact value set here and return the tightened hull bound.
    fn clip_variable_bound(&self, var_id: VariableID, interval: &Bound<N>) -> Option<Bound<N>>;

    /// Look up a decision variable's current fixed value, if any.
    fn fixed_value(&self, var_id: VariableID) -> Option<N>;

    /// Returns `true` iff `var_id` is currently a dependent variable target.
    fn is_dependent(&self, var_id: VariableID) -> bool;

    /// Look up an active regular constraint row.
    fn regular_row(&self, row_id: ConstraintID) -> RegularRowLookup<N>;

    /// Returns `false` only if `selector` has no active solver use outside
    /// `cardinality`, `upper_link`, and `lower_link`. This includes the objective
    /// and every active constraint family. A view may conservatively return
    /// `true` for selectors outside its query scope.
    fn selector_used_outside(
        &self,
        selector: VariableID,
        cardinality: ConstraintID,
        upper_link: Option<ConstraintID>,
        lower_link: Option<ConstraintID>,
    ) -> bool;

    /// Return the next numeric constraint ID available for allocation, or `None`
    /// if `u64::MAX` is already used or reserved.
    fn next_constraint_id(&self) -> Option<u64>;
}

/// Error returned when a single regular row fails native One-Hot promotion checks.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
#[non_exhaustive]
pub enum OneHotPromotionError<N> {
    /// The requested source constraint ID is not an active regular constraint.
    ConstraintNotFound(ConstraintID),
    /// The active source constraint is not an `EqualToZero` constraint.
    NotEqualityToZero(ConstraintID),
    /// The active source constraint's function is not exactly linear.
    NotLinear(ConstraintID),
    /// The active linear equality has no variable terms.
    EmptySupport(ConstraintID),
    /// A variable in the row's support is absent from `decision_variables`.
    MissingVariable(VariableID),
    /// A variable in the row's support does not have [`Kind::Binary`].
    NonBinaryMember(VariableID, Kind),
    /// The row's variable terms do not share one common coefficient.
    UnequalCoefficients(ConstraintID),
    /// The row's constant term is not `-common_coefficient`.
    UnexpectedConstant {
        /// Source regular constraint ID.
        source_constraint_id: ConstraintID,
        /// Actual constant term of the row.
        actual: N,
        /// Expected constant term (`-common_coefficient`).
        expected: N,
    },
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> core::fmt::Display for OneHotPromotionError<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ConstraintNotFound(id) => {
                write!(f, "Active regular constraint {id:?} was not found")
            }
            Self::NotEqualityToZero(id) => {
                write!(f, "Regular constraint {id:?} is not an equality-to-zero constraint")
            }
            Self::NotLinear(id) => {
                write!(f, "Regular constraint {id:?} is not exactly linear")
            }
            Self::EmptySupport(id) => {
                write!(f, "Regular constraint {id:?} has no one-hot members")
            }
            Self::MissingVariable(id) => {
                write!(f, "One-hot promotion member {id:?} is not a decision variable")
            }
            Self::NonBinaryMember(id, _) => {
                write!(f, "One-hot promotion member {id:?} must be binary")
            }
            Self::UnequalCoefficients(id) => write!(
                f,
                "Regular constraint {id:?} does not use one common coefficient for all one-hot members"
            ),
            Self::UnexpectedConstant {
                source_constraint_id,
                actual,
                expected,
            } => write!(
                f,
                "Regular constraint {source_constraint_id:?} has constant coefficient {actual:?}, expected {expected:?}"
            ),

        }
    }
}

#[cfg(any(test, feature = "std-fmt"))]
impl<N: core::fmt::Debug> std::error::Error for OneHotPromotionError<N> {}

fn collect_binary_support<N: Scalar, V: PromotionView<N>>(
    view: &V,
    terms: &OrderedMap<VariableID, Coefficient<N>>,
) -> Result<OrderedSet<VariableID>, OneHotPromotionError<N>> {
    let mut support: OrderedSet<VariableID> = OrderedSet::new();
    let mut it = terms.iter();
    while let Some((var_id, _)) = it.next() {
        let dv = match view.decision_variable(var_id) {
            Some(v) => v,
            None => return Err(OneHotPromotionError::MissingVariable(var_id)),
        };
        let kind = dv.kind();
        if kind != Kind::Binary {
            return Err(OneHotPromotionError::NonBinaryMember(var_id, kind));
        }
        support.insert(var_id);
    }
    Ok(support)
}

fn check_common_coeff<N: Scalar>(
    terms: &OrderedMap<VariableID, Coefficient<N>>,
    expected: &N,
) -> bool {
    let mut it = terms.iter();
    while let Some((_, coeff)) = it.next() {
        if !coeff.value().eq_ref(expected) {
            return false;
        }
    }
    true
}

/// Validate a single active regular row for native One-Hot promotion.
pub fn build_one_hot_promotion_candidate<N: Scalar, V: PromotionView<N>>(
    view: &V,
    source_id: ConstraintID,
) -> Result<OneHotConstraint, OneHotPromotionError<N>> {
    let row = match view.regular_row(source_id) {
        RegularRowLookup::Missing => {
            return Err(OneHotPromotionError::ConstraintNotFound(source_id))
        }
        RegularRowLookup::NonLinear { equality } => {
            if equality != Equality::EqualToZero {
                return Err(OneHotPromotionError::NotEqualityToZero(source_id));
            }
            return Err(OneHotPromotionError::NotLinear(source_id));
        }
        RegularRowLookup::Linear(c) => c,
    };
    if row.equality() != Equality::EqualToZero {
        return Err(OneHotPromotionError::NotEqualityToZero(source_id));
    }
    let terms = row.function().terms();
    let mut first_it = terms.iter();
    let common_val = match first_it.next() {
        Some((_, c)) => c.value().clone(),
        None => return Err(OneHotPromotionError::EmptySupport(source_id)),
    };
    let support = collect_binary_support(view, terms)?;
    if !check_common_coeff(terms, &common_val) {
        return Err(OneHotPromotionError::UnequalCoefficients(source_id));
    }
    let expected_const = common_val.neg_ref();
    let actual_const = row.function().constant_term();
    if !actual_const.eq_ref(&expected_const) {
        return Err(OneHotPromotionError::UnexpectedConstant {
            source_constraint_id: source_id,
            actual: actual_const.clone(),
            expected: expected_const,
        });
    }
    match OneHotConstraint::new(support) {
        Ok(oh) => Ok(oh),
        Err(_) => Err(OneHotPromotionError::EmptySupport(source_id)),
    }
}
