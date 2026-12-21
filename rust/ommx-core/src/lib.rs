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
pub mod scalar;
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
pub use id::{ConstraintID, IdKey, IndicatorConstraintID, VariableID};
pub use indicator::{IndicatorConstraint, IndicatorTriggerValue};
pub use instance::{IndicatorConversionError, Instance, InstanceError, LoweredIndicator};
pub use linear::{Linear, LinearError};
pub use scalar::Scalar;
pub use tolerance::{Tolerance, ToleranceError};
