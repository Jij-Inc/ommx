use super::{component_constraint, component_function};
use ommx_pyo3_bridge::{
    resolve_target, BridgeError, ProtobufV2Constraints, PyConstraint, PyInactiveConstraint,
    PyInactiveIndicatorConstraint, PyIndicatorConstraint, Target, TransferProtocolId,
};
use pyo3::prelude::*;

fn target(py: Python<'_>) -> PyResult<Target<ProtobufV2Constraints>> {
    resolve_target::<ProtobufV2Constraints>(py)?.ok_or_else(|| {
        BridgeError::no_supported_protocol(py, &[TransferProtocolId::ProtobufV2Constraints])
    })
}

fn indicator_parts(trigger_value: u32) -> (ommx::IndicatorConstraint, ommx::ConstraintContext) {
    let trigger_value = trigger_value
        .try_into()
        .expect("the fixture trigger is zero or one");
    (
        ommx::IndicatorConstraint::new(
            8.into(),
            ommx::Equality::EqualToZero,
            component_function(),
            trigger_value,
        ),
        component_constraint().1,
    )
}

fn inactive_metadata(skip_feasibility_check: bool) -> ommx::InactiveConstraintMetadata {
    ommx::InactiveConstraintMetadata {
        reason: "bridge_fixture.retain_constraint".to_owned(),
        parameters: [("phase".to_owned(), "validation".to_owned())]
            .into_iter()
            .collect(),
        skip_feasibility_check,
    }
}

#[pyo3_stub_gen::derive::gen_stub_pyfunction]
#[pyfunction]
fn regular_constraint(py: Python<'_>) -> PyResult<PyConstraint> {
    target(py)?.transfer(py, component_constraint())
}

#[pyo3_stub_gen::derive::gen_stub_pyfunction]
#[pyfunction(signature = (trigger_value=1))]
fn indicator_constraint(py: Python<'_>, trigger_value: u32) -> PyResult<PyIndicatorConstraint> {
    target(py)?.transfer(py, indicator_parts(trigger_value))
}

#[pyo3_stub_gen::derive::gen_stub_pyfunction]
#[pyfunction(signature = (skip_feasibility_check=false))]
fn inactive_constraint(
    py: Python<'_>,
    skip_feasibility_check: bool,
) -> PyResult<PyInactiveConstraint> {
    let target = target(py)?;
    let (constraint, context) = component_constraint();
    target.transfer(
        py,
        (
            constraint,
            context,
            inactive_metadata(skip_feasibility_check),
        ),
    )
}

#[pyo3_stub_gen::derive::gen_stub_pyfunction]
#[pyfunction(signature = (trigger_value=1, skip_feasibility_check=false))]
fn inactive_indicator_constraint(
    py: Python<'_>,
    trigger_value: u32,
    skip_feasibility_check: bool,
) -> PyResult<PyInactiveIndicatorConstraint> {
    let target = target(py)?;
    let (constraint, context) = indicator_parts(trigger_value);
    target.transfer(
        py,
        (
            constraint,
            context,
            inactive_metadata(skip_feasibility_check),
        ),
    )
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(regular_constraint, module)?)?;
    module.add_function(wrap_pyfunction!(indicator_constraint, module)?)?;
    module.add_function(wrap_pyfunction!(inactive_constraint, module)?)?;
    module.add_function(wrap_pyfunction!(inactive_indicator_constraint, module)?)?;
    Ok(())
}
