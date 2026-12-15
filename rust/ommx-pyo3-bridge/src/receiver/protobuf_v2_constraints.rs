//! ProtobufV2Constraints receiver configuration and Python call signatures.

use super::{bind_methods, Binding};
use crate::protocol;
use pyo3::{prelude::*, types::PyBytes};

/// Required factories for standalone created-stage constraints and their context.
///
/// Register with [`super::register_receivers`]. Factories validate protobuf
/// payloads with the receiving SDK and construct its canonical Python classes,
/// preserving context and inactive metadata. Borrowed byte slices are forwarded
/// unchanged; returned Python objects and factory errors belong to the receiver.
pub struct ProtobufV2ConstraintsReceiverConfig {
    /// Parse an `ommx.v2.RegularConstraint` and its `ommx.v2.ConstraintContext`.
    #[allow(clippy::type_complexity)]
    pub constraint: fn(Python<'_>, &[u8], &[u8]) -> PyResult<Py<PyAny>>,
    /// Parse an `ommx.v2.IndicatorConstraint` and its `ommx.v2.ConstraintContext`.
    #[allow(clippy::type_complexity)]
    pub indicator_constraint: fn(Python<'_>, &[u8], &[u8]) -> PyResult<Py<PyAny>>,
    /// Parse a regular body, context, and `ommx.v2.InactiveConstraintMetadata`.
    #[allow(clippy::type_complexity)]
    pub inactive_constraint: fn(Python<'_>, &[u8], &[u8], &[u8]) -> PyResult<Py<PyAny>>,
    /// Parse an indicator body, context, and `ommx.v2.InactiveConstraintMetadata`.
    #[allow(clippy::type_complexity)]
    pub inactive_indicator_constraint: fn(Python<'_>, &[u8], &[u8], &[u8]) -> PyResult<Py<PyAny>>,
}

pub fn bindings(
    py: Python<'_>,
    config: ProtobufV2ConstraintsReceiverConfig,
) -> PyResult<Vec<Binding>> {
    let receiver = Py::new(py, Receiver { config })?.into_bound(py).into_any();
    bind_methods(
        receiver,
        &[
            (protocol::V2_CONSTRAINTS_CONSTRAINT, "constraint"),
            (
                protocol::V2_CONSTRAINTS_INDICATOR_CONSTRAINT,
                "indicator_constraint",
            ),
            (
                protocol::V2_CONSTRAINTS_INACTIVE_CONSTRAINT,
                "inactive_constraint",
            ),
            (
                protocol::V2_CONSTRAINTS_INACTIVE_INDICATOR_CONSTRAINT,
                "inactive_indicator_constraint",
            ),
        ],
    )
}

#[pyclass(frozen, module = "ommx._ommx_rust")]
struct Receiver {
    config: ProtobufV2ConstraintsReceiverConfig,
}

#[pymethods]
impl Receiver {
    fn constraint(
        &self,
        constraint: &Bound<'_, PyBytes>,
        context: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        (self.config.constraint)(constraint.py(), constraint.as_bytes(), context.as_bytes())
    }

    fn indicator_constraint(
        &self,
        constraint: &Bound<'_, PyBytes>,
        context: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        (self.config.indicator_constraint)(
            constraint.py(),
            constraint.as_bytes(),
            context.as_bytes(),
        )
    }

    fn inactive_constraint(
        &self,
        constraint: &Bound<'_, PyBytes>,
        context: &Bound<'_, PyBytes>,
        metadata: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        (self.config.inactive_constraint)(
            constraint.py(),
            constraint.as_bytes(),
            context.as_bytes(),
            metadata.as_bytes(),
        )
    }

    fn inactive_indicator_constraint(
        &self,
        constraint: &Bound<'_, PyBytes>,
        context: &Bound<'_, PyBytes>,
        metadata: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        (self.config.inactive_indicator_constraint)(
            constraint.py(),
            constraint.as_bytes(),
            context.as_bytes(),
            metadata.as_bytes(),
        )
    }
}
