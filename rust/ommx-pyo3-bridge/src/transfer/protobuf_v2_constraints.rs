//! Codecs for detached constraint rows and their owner-supplied metadata.

use super::{sealed, Export, ProtobufV2Constraints, TransferVia};
use crate::{
    protocol, PyConstraint, PyInactiveConstraint, PyInactiveIndicatorConstraint,
    PyIndicatorConstraint,
};
use ommx::Message;
use pyo3::{prelude::*, types::PyBytes};

macro_rules! row {
    ($wrapper:ident, $domain:ident, $wire:ident, $endpoint:ident) => {
        impl sealed::Type<ProtobufV2Constraints> for $wrapper {}

        impl TransferVia<ProtobufV2Constraints> for $wrapper {
            type Payload = (Vec<u8>, Vec<u8>);
            const PYTHON_NAME: &'static str = concat!("ommx.", stringify!($domain));

            fn receiver(module: &Bound<'_, PyModule>) -> PyResult<Py<PyAny>> {
                Ok(module
                    .getattr("_ommx_rust")?
                    .getattr(protocol::$endpoint)?
                    .unbind())
            }

            fn import(
                (body, context): Self::Payload,
                receiver: &Bound<'_, PyAny>,
            ) -> PyResult<Self> {
                let py = receiver.py();
                let object =
                    receiver.call1((PyBytes::new(py, &body), PyBytes::new(py, &context)))?;
                Ok(Self(object.unbind()))
            }
        }

        impl Export<ProtobufV2Constraints, $wrapper> for (ommx::$domain, ommx::ConstraintContext) {
            fn export(self) -> ommx::Result<(Vec<u8>, Vec<u8>)> {
                Ok((
                    ommx::v2::$wire::from(self.0).encode_to_vec(),
                    ommx::v2::ConstraintContext::from(self.1).encode_to_vec(),
                ))
            }
        }
    };
}

row!(
    PyConstraint,
    Constraint,
    RegularConstraint,
    V2_CONSTRAINTS_CONSTRAINT
);
row!(
    PyIndicatorConstraint,
    IndicatorConstraint,
    IndicatorConstraint,
    V2_CONSTRAINTS_INDICATOR_CONSTRAINT
);

macro_rules! inactive_row {
    ($wrapper:ident, $domain:ident, $wire:ident, $name:literal, $endpoint:ident) => {
        impl sealed::Type<ProtobufV2Constraints> for $wrapper {}

        impl TransferVia<ProtobufV2Constraints> for $wrapper {
            type Payload = (Vec<u8>, Vec<u8>, Vec<u8>);
            const PYTHON_NAME: &'static str = concat!("ommx.", $name);

            fn receiver(module: &Bound<'_, PyModule>) -> PyResult<Py<PyAny>> {
                Ok(module
                    .getattr("_ommx_rust")?
                    .getattr(protocol::$endpoint)?
                    .unbind())
            }

            fn import(
                (body, context, metadata): Self::Payload,
                receiver: &Bound<'_, PyAny>,
            ) -> PyResult<Self> {
                let py = receiver.py();
                let object = receiver.call1((
                    PyBytes::new(py, &body),
                    PyBytes::new(py, &context),
                    PyBytes::new(py, &metadata),
                ))?;
                Ok(Self(object.unbind()))
            }
        }

        impl Export<ProtobufV2Constraints, $wrapper>
            for (
                ommx::$domain,
                ommx::ConstraintContext,
                ommx::InactiveConstraintMetadata,
            )
        {
            fn export(self) -> ommx::Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
                Ok((
                    ommx::v2::$wire::from(self.0).encode_to_vec(),
                    ommx::v2::ConstraintContext::from(self.1).encode_to_vec(),
                    ommx::v2::InactiveConstraintMetadata::from(self.2).encode_to_vec(),
                ))
            }
        }
    };
}

inactive_row!(
    PyInactiveConstraint,
    Constraint,
    RegularConstraint,
    "InactiveConstraint",
    V2_CONSTRAINTS_INACTIVE_CONSTRAINT
);
inactive_row!(
    PyInactiveIndicatorConstraint,
    IndicatorConstraint,
    IndicatorConstraint,
    "InactiveIndicatorConstraint",
    V2_CONSTRAINTS_INACTIVE_INDICATOR_CONSTRAINT
);
