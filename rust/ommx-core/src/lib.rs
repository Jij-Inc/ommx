//! Scalar-generic native promotion validators for OMMX instances.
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
pub use indicator::{IndicatorConstraint, IndicatorTriggerValue};
pub use instance::{Instance, InstanceError};
pub use linear::{Linear, LinearError};
pub use one_hot::{OneHotConstraint, OneHotConstraintError};
pub use promotion::{
    build_one_hot_promotion_candidate, OneHotPromotionError, PromotionView, RegularRowLookup,
};
pub use scalar::Scalar;
pub use sos1::{DependencyExpr, Sos1Constraint, Sos1ConstraintError};
pub use sos1_promotion::{
    build_sos1_candidate, SelectorObstacle, Sos1BigMSelectorClaim, Sos1Candidate, Sos1LinkSide,
    Sos1PromotionError,
};
pub use tolerance::{Tolerance, ToleranceError};
