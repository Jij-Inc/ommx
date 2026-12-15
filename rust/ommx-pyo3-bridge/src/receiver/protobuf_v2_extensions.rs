//! Optional ProtobufV2 constraint receivers.

use super::{bind_methods, Binding};
use crate::protocol;
use pyo3::{prelude::*, types::PyBytes};

/// Optional constraint factories added through [`super::ProtobufV2ReceiverConfig::with_extensions`].
///
/// Only supplied factories publish endpoints. Each factory validates its payload
/// with the receiving SDK and preserves context and inactive metadata in the
/// canonical Python class; byte slices and factory errors pass through unchanged.
#[non_exhaustive]
#[derive(Default)]
pub struct ProtobufV2ReceiverExtensions {
    /// Parse an `ommx.v2.IndicatorConstraint` and its `ommx.v2.ConstraintContext`.
    #[allow(clippy::type_complexity)]
    pub indicator_constraint: Option<fn(Python<'_>, &[u8], &[u8]) -> PyResult<Py<PyAny>>>,
    /// Parse a regular body, context, and `ommx.v2.InactiveConstraintMetadata`.
    #[allow(clippy::type_complexity)]
    pub inactive_constraint: Option<fn(Python<'_>, &[u8], &[u8], &[u8]) -> PyResult<Py<PyAny>>>,
    /// Parse an indicator body, context, and `ommx.v2.InactiveConstraintMetadata`.
    #[allow(clippy::type_complexity)]
    pub inactive_indicator_constraint:
        Option<fn(Python<'_>, &[u8], &[u8], &[u8]) -> PyResult<Py<PyAny>>>,
}

pub fn bindings(
    py: Python<'_>,
    extensions: ProtobufV2ReceiverExtensions,
) -> PyResult<Vec<Binding>> {
    let mut bindings = Vec::new();
    if let Some(factory) = extensions.indicator_constraint {
        let receiver = Py::new(py, IndicatorReceiver { factory })?
            .into_bound(py)
            .into_any();
        bindings.extend(bind_methods(
            receiver,
            &[(protocol::V2_INDICATOR_CONSTRAINT, "receive")],
        )?);
    }
    for (endpoint, factory) in [
        (
            protocol::V2_INACTIVE_CONSTRAINT,
            extensions.inactive_constraint,
        ),
        (
            protocol::V2_INACTIVE_INDICATOR_CONSTRAINT,
            extensions.inactive_indicator_constraint,
        ),
    ] {
        if let Some(factory) = factory {
            let receiver = Py::new(py, InactiveReceiver { factory })?
                .into_bound(py)
                .into_any();
            bindings.extend(bind_methods(receiver, &[(endpoint, "receive")])?);
        }
    }
    Ok(bindings)
}

#[pyclass(frozen, module = "ommx._ommx_rust")]
struct IndicatorReceiver {
    #[allow(clippy::type_complexity)]
    factory: fn(Python<'_>, &[u8], &[u8]) -> PyResult<Py<PyAny>>,
}

#[pymethods]
impl IndicatorReceiver {
    fn receive(
        &self,
        constraint: &Bound<'_, PyBytes>,
        context: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        (self.factory)(constraint.py(), constraint.as_bytes(), context.as_bytes())
    }
}

#[pyclass(frozen, module = "ommx._ommx_rust")]
struct InactiveReceiver {
    #[allow(clippy::type_complexity)]
    factory: fn(Python<'_>, &[u8], &[u8], &[u8]) -> PyResult<Py<PyAny>>,
}

#[pymethods]
impl InactiveReceiver {
    fn receive(
        &self,
        constraint: &Bound<'_, PyBytes>,
        context: &Bound<'_, PyBytes>,
        metadata: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        (self.factory)(
            constraint.py(),
            constraint.as_bytes(),
            context.as_bytes(),
            metadata.as_bytes(),
        )
    }
}
