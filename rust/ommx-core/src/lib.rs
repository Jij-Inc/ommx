//! Formalization-ready generic instance-transformation core for OMMX.
//!
//! With `--no-default-features`, this crate has zero external dependencies and
//! compiles strictly within the Rust subset extracted to Lean by Charon/Aeneas.
//! With default features, it also provides concrete [`Scalar`] implementations
//! for `f64`, `f32`, and `num::BigRational`, plus standard `Debug`/`Display`
//! formatting and `std::error::Error` implementations.

#![warn(missing_docs)]

pub mod bound;
pub mod coefficient;
pub mod collections;
pub mod constraint;
pub mod decision_variable;
pub mod id;
pub mod indicator;
pub mod instance;
pub mod linear;
pub mod one_hot;
pub mod promotion;
pub mod scalar;
pub mod sos1;
pub mod sos1_promotion;
pub mod tolerance;

#[cfg(any(feature = "f64", feature = "f32"))]
mod float_impl;
#[cfg(feature = "rational")]
mod rational_impl;

pub use bound::{Bound, BoundError};
pub use coefficient::{Coefficient, CoefficientError};
pub use collections::{MapIter, OrderedMap, OrderedSet, SetIter};
pub use constraint::{Constraint, Equality, Sense};
pub use decision_variable::{DecisionVariable, DecisionVariableError, Kind};
pub use id::{
    ConstraintID, IdKey, IndicatorConstraintID, OneHotConstraintID, Sos1ConstraintID, VariableID,
};
pub use indicator::{
    IndicatorConstraint, IndicatorPropagateError, IndicatorPropagateOutcome, IndicatorTriggerValue,
};
pub use instance::{
    IndicatorConversionError, Instance, InstanceError, LoweredIndicator, OneHotReificationReport,
    Sos1ReificationReport,
};
pub use linear::{Linear, LinearError};
pub use one_hot::{
    OneHotConstraint, OneHotConstraintError, OneHotPropagateError, OneHotPropagateOutcome,
};
pub use promotion::{
    build_one_hot_promotion_candidate, is_one_hot_determined, may_satisfy_binary_sum,
    plan_promote_one_hot, plan_reify_and_promote_one_hot, BatchInfeasibility,
    BatchOperationalError, OneHotPromotionError, OneHotReificationPlan, OneHotReifyError,
    PlannedOneHot, PromotionView, RegularRowLookup, ReifiedPromotion, ReifyBatchError,
};
pub use scalar::Scalar;
pub use sos1::{
    DependencyExpr, Sos1Constraint, Sos1ConstraintError, Sos1PropagateError, Sos1PropagateOutcome,
};
pub use sos1_promotion::{
    is_sos1_determined, plan_promote_sos1_big_m, plan_reify_and_promote_sos1_big_m,
    PlannedSos1BigM, SelectorObstacle, Sos1BatchPlan, Sos1BigMSelectorClaim, Sos1LinkSide,
    Sos1PromotionError, Sos1ReificationPlan, Sos1ReifyError,
};
pub use tolerance::{Tolerance, ToleranceError};
