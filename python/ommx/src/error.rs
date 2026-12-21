//! Translation from Rust SDK errors to Python exceptions.
//!
//! Binding entry points return [`OmmxPyResult`] so `?` classifies concrete Rust
//! SDK signals through the declarative mapping table below. Signals already
//! erased into `ommx::Error` are recovered through the same table before PyO3
//! receives the local [`OmmxPyError`] wrapper. Binding-owned Rust errors that
//! are not SDK signals use direct `From` implementations beside that table.

use pyo3::{
    exceptions::{PyBaseException, PyKeyError, PyRuntimeError, PyValueError},
    prelude::*,
    types::PyTuple,
};

pyo3::create_exception!(
    ommx._ommx_rust,
    RemoteArtifactError,
    PyRuntimeError,
    "Base exception for failures while accessing a remote OMMX Artifact."
);
impl pyo3_stub_gen::PyStubType for RemoteArtifactError {
    fn type_output() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo::locally_defined("RemoteArtifactError", "ommx._ommx_rust".into())
    }
}
pyo3_stub_gen::impl_py_runtime_type!(RemoteArtifactError);
pyo3_stub_gen::inventory::submit! {
    pyo3_stub_gen::type_info::PyClassInfo {
        pyclass_name: "RemoteArtifactError",
        struct_id: std::any::TypeId::of::<RemoteArtifactError>,
        getters: &[],
        setters: &[],
        module: Some("ommx._ommx_rust"),
        doc: "Base exception for failures while accessing a remote OMMX Artifact.",
        bases: &[|| <PyRuntimeError as pyo3_stub_gen::PyStubType>::type_output()],
        has_eq: false,
        has_ord: false,
        has_hash: false,
        has_str: false,
        subclass: true,
    }
}
pyo3_stub_gen::create_exception!(
    ommx._ommx_rust,
    RemoteArtifactNotFoundError,
    RemoteArtifactError,
    "The requested remote Artifact manifest does not exist."
);
pyo3_stub_gen::create_exception!(
    ommx._ommx_rust,
    RemoteArtifactAuthenticationError,
    RemoteArtifactError,
    "Authentication for the remote Artifact registry failed."
);
pyo3_stub_gen::create_exception!(
    ommx._ommx_rust,
    RemoteArtifactAuthorizationError,
    RemoteArtifactError,
    "The caller is not authorized to read the remote Artifact."
);
pyo3_stub_gen::create_exception!(
    ommx._ommx_rust,
    RemoteArtifactTransportError,
    RemoteArtifactError,
    "The remote Artifact registry could not be reached or failed."
);
pyo3_stub_gen::create_exception!(
    ommx._ommx_rust,
    InvalidRemoteArtifactError,
    RemoteArtifactError,
    "The remote response is not a valid OMMX Artifact."
);

/// Define a core-owned exception whose public runtime module is `ommx` while
/// keeping its generated binding stub in the private extension module.
macro_rules! create_core_exception {
    ($name:ident, $base:ty, $doc:expr $(, $getter:expr)* $(,)?) => {
        pyo3::create_exception!(ommx, $name, $base, $doc);

        impl pyo3_stub_gen::PyStubType for $name {
            fn type_output() -> pyo3_stub_gen::TypeInfo {
                pyo3_stub_gen::TypeInfo::locally_defined(stringify!($name), "ommx._ommx_rust".into())
            }
        }

        pyo3_stub_gen::impl_py_runtime_type!($name);

        pyo3_stub_gen::inventory::submit! {
            pyo3_stub_gen::type_info::PyClassInfo {
                pyclass_name: stringify!($name),
                struct_id: std::any::TypeId::of::<$name>,
                getters: &[$($getter),*],
                setters: &[],
                module: Some("ommx._ommx_rust"),
                doc: $doc,
                bases: &[|| <$base as pyo3_stub_gen::PyStubType>::type_output()],
                has_eq: false,
                has_ord: false,
                has_hash: false,
                has_str: false,
                subclass: true,
            }
        }
    };
}

pyo3::create_exception!(
    ommx,
    LogEncodingError,
    PyRuntimeError,
    "An exact log encoding is unavailable for one requested decision variable. Diagnostic attributes are ``kind``, ``variable_id``, ``observed``, and ``expected``."
);
impl pyo3_stub_gen::PyStubType for LogEncodingError {
    fn type_output() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo::builtin("LogEncodingError")
    }
}
pyo3_stub_gen::impl_py_runtime_type!(LogEncodingError);

fn log_encoding_diagnostic_value_type() -> pyo3_stub_gen::TypeInfo {
    use pyo3_stub_gen::PyStubType;
    String::type_output() | u64::type_output() | f64::type_output()
}

pyo3_stub_gen::inventory::submit! {
    pyo3_stub_gen::type_info::PyClassInfo {
        pyclass_name: "LogEncodingError",
        struct_id: std::any::TypeId::of::<LogEncodingError>,
        getters: &[
            pyo3_stub_gen::type_info::MemberInfo {
                name: "kind",
                r#type: <String as pyo3_stub_gen::PyStubType>::type_output,
                doc: "Machine-readable reason for unavailable exact encoding.",
                default: None,
                deprecated: None,
            },
            pyo3_stub_gen::type_info::MemberInfo {
                name: "variable_id",
                r#type: <u64 as pyo3_stub_gen::PyStubType>::type_output,
                doc: "Decision variable for which exact encoding is unavailable.",
                default: None,
                deprecated: None,
            },
            pyo3_stub_gen::type_info::MemberInfo {
                name: "observed",
                r#type: log_encoding_diagnostic_value_type,
                doc: "Observed bound or bit count that made encoding unavailable.",
                default: None,
                deprecated: None,
            },
            pyo3_stub_gen::type_info::MemberInfo {
                name: "expected",
                r#type: log_encoding_diagnostic_value_type,
                doc: "Required bound condition or maximum bit count.",
                default: None,
                deprecated: None,
            },
        ],
        setters: &[],
        // Runtime ownership and generated-stub placement are intentionally
        // separate: the public type is `ommx.LogEncodingError`.
        module: Some("ommx._ommx_rust"),
        doc: "An exact log encoding is unavailable for one requested decision variable.",
        bases: &[|| <PyRuntimeError as pyo3_stub_gen::PyStubType>::type_output()],
        has_eq: false,
        has_ord: false,
        has_hash: false,
        has_str: false,
        subclass: true,
    }
}
create_core_exception!(
    ExactIntegerSlackError,
    PyRuntimeError,
    "Exact integer-slack conversion is unavailable for the requested inequality."
);
fn propagation_history_type() -> pyo3_stub_gen::TypeInfo {
    use pyo3_stub_gen::PyStubType;
    let mut entry = <(u64, f64, crate::constraint_id::AnyConstraintID)>::type_output();
    entry.name = format!("builtins.tuple[{}, ...]", entry.name);
    entry.source_module = None;
    entry
}

create_core_exception!(
    InfeasibleDetected,
    PyRuntimeError,
    "The model was detected to be infeasible. During partial evaluation this applies after supplied and propagated fixings."
);
create_core_exception!(
    InfeasibleAfterPropagation,
    InfeasibleDetected,
    "Partial evaluation detected a contradiction after propagating additional fixings.",
    pyo3_stub_gen::type_info::MemberInfo {
        name: "propagation_history",
        r#type: propagation_history_type,
        doc: "Additional fixings in propagation order as ``(variable_id, value, source_constraint_id)`` triples. Supplied values are omitted.",
        default: None,
        deprecated: None,
    },
);
pyo3_stub_gen::inventory::submit! {
    pyo3_stub_gen::derive::gen_methods_from_python! { r#"
class InfeasibleAfterPropagation:
    def explain(self) -> str:
        """Return every propagation step, all member values and the final conflict."""
        ...
"# }
}

create_core_exception!(
    InfeasibleOrUnboundedDetected,
    PyRuntimeError,
    "A solver or presolve/analysis operation reported that the model is infeasible or unbounded, without distinguishing which. Catch this separately from definite infeasibility or unboundedness and explicitly choose further analysis if needed. It does not mean merely that no solution was found, and it is not an independently validated certificate."
);
pyo3::create_exception!(
    ommx,
    Sos1BigMPromotionBatchRejectedError,
    PyRuntimeError,
    "One or more requests in a strict SOS1 Big-M promotion batch were rejected."
);
impl pyo3_stub_gen::PyStubType for Sos1BigMPromotionBatchRejectedError {
    fn type_output() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo::builtin("Sos1BigMPromotionBatchRejectedError")
    }
}
pyo3_stub_gen::impl_py_runtime_type!(Sos1BigMPromotionBatchRejectedError);

pyo3_stub_gen::inventory::submit! {
    pyo3_stub_gen::type_info::PyClassInfo {
        pyclass_name: "Sos1BigMPromotionBatchRejectedError",
        struct_id: std::any::TypeId::of::<Sos1BigMPromotionBatchRejectedError>,
        getters: &[
            pyo3_stub_gen::type_info::MemberInfo {
                name: "request_count",
                r#type: <usize as pyo3_stub_gen::PyStubType>::type_output,
                doc: "Number of formulations in the rejected strict batch.",
                default: None,
                deprecated: None,
            },
            pyo3_stub_gen::type_info::MemberInfo {
                name: "rejections",
                r#type: <std::collections::BTreeMap<crate::ConstraintID, String> as pyo3_stub_gen::PyStubType>::type_output,
                doc: "Diagnostic messages keyed by rejected cardinality constraint ID.",
                default: None,
                deprecated: None,
            },
        ],
        setters: &[],
        module: Some("ommx._ommx_rust"),
        doc: "One or more requests in a strict SOS1 Big-M promotion batch were rejected.",
        bases: &[|| <PyRuntimeError as pyo3_stub_gen::PyStubType>::type_output()],
        has_eq: false,
        has_ord: false,
        has_hash: false,
        has_str: false,
        subclass: true,
    }
}
pyo3::create_exception!(
    ommx,
    PreparationTargetNotReachedError,
    PyRuntimeError,
    "Configured Preparation phases were exhausted without reaching the target InstanceClass. The final membership report is available as ``report``."
);
impl pyo3_stub_gen::PyStubType for PreparationTargetNotReachedError {
    fn type_output() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo::builtin("PreparationTargetNotReachedError")
    }
}
pyo3_stub_gen::impl_py_runtime_type!(PreparationTargetNotReachedError);

pyo3_stub_gen::inventory::submit! {
    pyo3_stub_gen::type_info::PyClassInfo {
        pyclass_name: "PreparationTargetNotReachedError",
        struct_id: std::any::TypeId::of::<PreparationTargetNotReachedError>,
        getters: &[
            pyo3_stub_gen::type_info::MemberInfo {
                name: "report",
                r#type: <crate::InstanceClassMembershipReport as pyo3_stub_gen::PyStubType>::type_output,
                doc: "Final membership report for the partially prepared Instance.",
                default: None,
                deprecated: None,
            },
        ],
        setters: &[],
        module: Some("ommx._ommx_rust"),
        doc: "Configured Preparation phases were exhausted without reaching the target InstanceClass.",
        bases: &[|| <PyRuntimeError as pyo3_stub_gen::PyStubType>::type_output()],
        has_eq: false,
        has_ord: false,
        has_hash: false,
        has_str: false,
        subclass: true,
    }
}

/// Binding-internal wrapper around an already classified Python exception.
///
/// Each Rust SDK signal declares its Python mapping below. Python-owned errors
/// pass through unchanged.
#[derive(Debug)]
pub struct OmmxPyError(PyErr);

impl std::fmt::Display for OmmxPyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Result type for Rust-owned failures crossing the private binding boundary.
pub type OmmxPyResult<T> = std::result::Result<T, OmmxPyError>;

fn value_error<T>(_: &T, message: String) -> PyErr {
    PyValueError::new_err(message)
}

#[cfg(feature = "remote-artifact")]
fn remote_artifact_error_to_pyerr(
    error: &ommx::artifact::RemoteArtifactError,
    message: String,
) -> PyErr {
    match error {
        ommx::artifact::RemoteArtifactError::ManifestNotFound { .. } => {
            RemoteArtifactNotFoundError::new_err(message)
        }
        ommx::artifact::RemoteArtifactError::Authentication { .. } => {
            RemoteArtifactAuthenticationError::new_err(message)
        }
        ommx::artifact::RemoteArtifactError::Authorization { .. } => {
            RemoteArtifactAuthorizationError::new_err(message)
        }
        ommx::artifact::RemoteArtifactError::Transport { .. } => {
            RemoteArtifactTransportError::new_err(message)
        }
        ommx::artifact::RemoteArtifactError::InvalidArtifact { .. } => {
            InvalidRemoteArtifactError::new_err(message)
        }
        ommx::artifact::RemoteArtifactError::Other { .. } => RemoteArtifactError::new_err(message),
        _ => RemoteArtifactError::new_err(message),
    }
}

/// Declare both the direct typed conversion and the fallback dispatch used
/// after a Rust SDK signal has already been erased into `ommx::Error`.
///
/// Declaration order is significant when an `anyhow::Error` can be downcast to
/// multiple mapped signals: the Python-visible owner must appear first.
macro_rules! define_ommx_error_mappings {
    (
        $(
            $(#[$attribute:meta])*
            $signal:ty => $mapper:path
        ),+ $(,)?
    ) => {
        $(
            $(#[$attribute])*
            impl From<$signal> for OmmxPyError {
                fn from(error: $signal) -> Self {
                    let message = error.to_string();
                    Self($mapper(&error, message))
                }
            }
        )+

        impl From<ommx::Error> for OmmxPyError {
            fn from(error: ommx::Error) -> Self {
                let message = format!("{error:#}");

                $(
                    $(#[$attribute])*
                    if let Some(signal) = error.downcast_ref::<$signal>() {
                        return Self($mapper(signal, message));
                    }
                )+

                Self(PyRuntimeError::new_err(message))
            }
        }
    };
}

fn attachment_not_found_to_pyerr(
    error: &ommx::experiment::AttachmentNotFound,
    _message: String,
) -> PyErr {
    PyKeyError::new_err(error.name().to_string())
}

fn named_state_error_to_pyerr(error: &ommx::NamedStateError, message: String) -> PyErr {
    match error {
        ommx::NamedStateError::UnknownVariable { .. } => PyKeyError::new_err(message),
        _ => PyValueError::new_err(message),
    }
}

fn invalid_local_registry_image_ref_to_pyerr(
    error: &ommx::artifact::local_registry::InvalidLocalRegistryImageRef,
    _message: String,
) -> PyErr {
    // This owner describes corrupted persisted registry state, even though its
    // source is an ImageRefParseError caused by the stored value.
    PyRuntimeError::new_err(error.to_string())
}

fn image_ref_parse_error_to_pyerr(
    error: &ommx::artifact::ImageRefParseError,
    _message: String,
) -> PyErr {
    // ImageRefParseError's Display already includes the OCI parser source.
    PyValueError::new_err(error.to_string())
}

fn parse_error_to_pyerr(error: &ommx::ParseError, _message: String) -> PyErr {
    // ParseError's Display already renders its complete traceback. Reusing the
    // anyhow chain would repeat the protobuf parser source.
    PyValueError::new_err(error.to_string())
}

fn decision_variable_error_to_pyerr(error: &ommx::DecisionVariableError, message: String) -> PyErr {
    if matches!(
        error,
        ommx::DecisionVariableError::BoundInconsistentToKind { .. }
            | ommx::DecisionVariableError::EmptyFiniteDomain
            | ommx::DecisionVariableError::NonFiniteDomainValue { .. }
            | ommx::DecisionVariableError::DuplicateFiniteDomainValue { .. }
            | ommx::DecisionVariableError::UnexpectedFiniteDomain { .. }
            | ommx::DecisionVariableError::DuplicateID { .. }
            | ommx::DecisionVariableError::NoAvailableID
            | ommx::DecisionVariableError::NonFiniteValue { .. }
            | ommx::DecisionVariableError::SubstitutedValueOverwrite { .. }
            | ommx::DecisionVariableError::SubstitutedValueInconsistent { .. }
            | ommx::DecisionVariableError::EmptyBoundIntersection { .. }
    ) {
        PyValueError::new_err(message)
    } else {
        PyRuntimeError::new_err(message)
    }
}

fn solution_error_to_pyerr(error: &ommx::SolutionError, message: String) -> PyErr {
    match error {
        ommx::SolutionError::UnknownConstraintID { .. }
        | ommx::SolutionError::UnknownVariableName { .. }
        | ommx::SolutionError::UnknownConstraintName { .. }
        | ommx::SolutionError::UnknownNamedFunctionID { .. }
        | ommx::SolutionError::UnknownNamedFunctionName { .. } => PyKeyError::new_err(message),
        ommx::SolutionError::DuplicateSubscript { .. } => PyValueError::new_err(message),
        _ => PyRuntimeError::new_err(message),
    }
}

fn sample_set_error_to_pyerr(error: &ommx::SampleSetError, message: String) -> PyErr {
    match error {
        ommx::SampleSetError::UnknownVariableName { .. }
        | ommx::SampleSetError::UnknownConstraintName { .. }
        | ommx::SampleSetError::UnknownSampleID { .. }
        | ommx::SampleSetError::UnknownNamedFunctionName { .. } => PyKeyError::new_err(message),
        ommx::SampleSetError::DuplicateSubscripts { .. }
        | ommx::SampleSetError::NoFeasibleSolution
        | ommx::SampleSetError::NoFeasibleSolutionRelaxed => PyValueError::new_err(message),
        _ => PyRuntimeError::new_err(message),
    }
}

/// Exception classes can have user-defined descriptors or `__setattr__`.
/// Their failures belong to Python and must not become Rust invariant panics.
fn with_diagnostic_attributes(
    error: PyErr,
    attach: impl FnOnce(&Bound<'_, PyBaseException>) -> PyResult<()>,
) -> PyErr {
    Python::attach(|py| match attach(error.value(py)) {
        Ok(()) => error,
        Err(error) => error,
    })
}

fn log_encoding_unavailable_to_pyerr(
    error: &ommx::LogEncodingUnavailable,
    message: String,
) -> PyErr {
    let pyerr = LogEncodingError::new_err(message);
    with_diagnostic_attributes(pyerr, |value| {
        let (kind, variable_id) = match error {
            ommx::LogEncodingUnavailable::NonFiniteBound { id, bound } => {
                value.setattr(
                    "observed",
                    format!("[{}, {}]", bound.lower(), bound.upper()),
                )?;
                value.setattr("expected", "finite integer range")?;
                ("non_finite_bound", *id)
            }
            ommx::LogEncodingUnavailable::RangeOutsideExactIntegerDomain {
                id,
                lower,
                upper,
                max_abs,
            } => {
                let observed = if *lower < -*max_abs { *lower } else { *upper };
                value.setattr("observed", observed)?;
                value.setattr("expected", *max_abs)?;
                ("outside_exact_integer_domain", *id)
            }
            ommx::LogEncodingUnavailable::RangeTooLarge {
                id,
                required_bits,
                max_bits,
            } => {
                value.setattr("observed", *required_bits)?;
                value.setattr("expected", *max_bits)?;
                ("range_too_large", *id)
            }
            _ => ("unavailable", error.variable_id()),
        };
        value.setattr("kind", kind)?;
        value.setattr("variable_id", variable_id.into_inner())
    })
}

fn exact_integer_slack_unavailable_to_pyerr(
    _: &ommx::ExactIntegerSlackUnavailable,
    message: String,
) -> PyErr {
    ExactIntegerSlackError::new_err(message)
}

fn infeasible_detected_to_pyerr(_: &ommx::InfeasibleDetected, message: String) -> PyErr {
    InfeasibleDetected::new_err(message)
}

fn infeasibility_derivation_to_pyerr(
    error: &ommx::InfeasibilityDerivation,
    mut message: String,
) -> PyErr {
    use crate::constraint_id::AnyConstraintID;
    use ommx::PropagationReason;

    let ommx::InfeasibilityDerivation::Propagation {
        history,
        full_explanation,
        ..
    } = error
    else {
        return InfeasibleDetected::new_err(message);
    };
    if full_explanation.is_some() {
        message.push_str(
            "\nCall exception.explain() for all steps or inspect exception.propagation_history for all fixings.",
        );
    }
    let pyerr = InfeasibleAfterPropagation::new_err(message);
    with_diagnostic_attributes(pyerr, |value| {
        if let Some(full) = full_explanation {
            value.setattr("_full_explanation", full)?;
        }
        let mut entries = Vec::with_capacity(history.len());
        for fixing in history {
            let source = match fixing.reason {
                PropagationReason::OneHot(id) => AnyConstraintID::from(id),
                PropagationReason::Sos1(id) => AnyConstraintID::from(id),
                PropagationReason::Indicator(id) => AnyConstraintID::from(id),
                _ => {
                    return Err(pyo3::exceptions::PyNotImplementedError::new_err(
                        "Unsupported propagation reason",
                    ))
                }
            };
            entries.push((fixing.variable_id.into_inner(), fixing.value, source));
        }
        value.setattr("propagation_history", PyTuple::new(value.py(), entries)?)
    })
}

fn infeasible_or_unbounded_detected_to_pyerr(
    _: &ommx::InfeasibleOrUnboundedDetected,
    message: String,
) -> PyErr {
    InfeasibleOrUnboundedDetected::new_err(message)
}

fn sos1_big_m_promotion_batch_rejected_to_pyerr(
    error: &ommx::Sos1BigMPromotionBatchRejected,
    message: String,
) -> PyErr {
    let pyerr = Sos1BigMPromotionBatchRejectedError::new_err(message);
    with_diagnostic_attributes(pyerr, |value| {
        value.setattr("request_count", error.request_count())?;
        let rejections = error
            .rejections()
            .map(|(id, error)| (crate::ConstraintID::from(id), format!("{error:#}")))
            .collect::<std::collections::BTreeMap<_, _>>();
        value.setattr("rejections", rejections)
    })
}

fn preparation_target_not_reached_to_pyerr(
    error: &ommx::PreparationTargetNotReached,
    message: String,
) -> PyErr {
    let pyerr = PreparationTargetNotReachedError::new_err(message);
    with_diagnostic_attributes(pyerr, |value| {
        let report = Py::new(
            value.py(),
            crate::InstanceClassMembershipReport(error.report().clone()),
        )?;
        value.setattr("report", report)
    })
}

define_ommx_error_mappings!(
    ommx::Sos1BigMPromotionBatchRejected => sos1_big_m_promotion_batch_rejected_to_pyerr,
    ommx::ParseError => parse_error_to_pyerr,
    ommx::VariableReferenceError => value_error,
    ommx::artifact::local_registry::InvalidLocalRegistryImageRef => invalid_local_registry_image_ref_to_pyerr,
    ommx::experiment::AttachmentNotFound => attachment_not_found_to_pyerr,
    ommx::DecisionVariableError => decision_variable_error_to_pyerr,
    ommx::NamedStateError => named_state_error_to_pyerr,
    ommx::SolutionError => solution_error_to_pyerr,
    ommx::SampleSetError => sample_set_error_to_pyerr,
    ommx::LogEncodingUnavailable => log_encoding_unavailable_to_pyerr,
    ommx::ExactIntegerSlackUnavailable => exact_integer_slack_unavailable_to_pyerr,
    // Prefer the more specific exception when the contradiction has a derivation.
    ommx::InfeasibilityDerivation => infeasibility_derivation_to_pyerr,
    ommx::InfeasibleDetected => infeasible_detected_to_pyerr,
    ommx::InfeasibleOrUnboundedDetected => infeasible_or_unbounded_detected_to_pyerr,
    ommx::PreparationTargetNotReached => preparation_target_not_reached_to_pyerr,
    #[cfg(feature = "remote-artifact")]
    ommx::artifact::RemoteArtifactError => remote_artifact_error_to_pyerr,
    ommx::artifact::ImageRefParseError => image_ref_parse_error_to_pyerr,
    ommx::ParameterIDCollision => value_error,
    ommx::AtolError => value_error,
    ommx::FixedPenaltyWeightIDMismatch => value_error,
    ommx::InvalidPenaltyWeight => value_error,
    ommx::BoundError => value_error,
    ommx::SubstitutionError => value_error,
    ommx::CoefficientError => value_error,
    ommx::FunctionEvaluationError => value_error,
    ommx::ContentFactorError => value_error,
    ommx::DuplicatedSampleIDError => value_error,
    ommx::OneHotConstraintError => value_error,
    ommx::Sos1ConstraintError => value_error,
    ommx::random::SamplesParametersError => value_error,
    ommx::InconsistentDependentValue => value_error,
    ommx::MissingStateEntries => value_error,
    ommx::UnknownStateEntries => value_error,
    ommx::UnverifiableDependentAssertion => value_error,
    ommx::qplib::QplibParseError => value_error,
);

impl From<PyErr> for OmmxPyError {
    fn from(error: PyErr) -> Self {
        Self(error)
    }
}

impl From<serde_json::Error> for OmmxPyError {
    fn from(error: serde_json::Error) -> Self {
        // Raw serde_json failures default to RuntimeError. Boundaries parsing
        // caller-provided JSON must override this with ValueError explicitly.
        Self(PyRuntimeError::new_err(error.to_string()))
    }
}

impl From<serde_pyobject::Error> for OmmxPyError {
    fn from(error: serde_pyobject::Error) -> Self {
        Self(error.into())
    }
}

impl<'a, 'py> From<pyo3::CastError<'a, 'py>> for OmmxPyError {
    fn from(error: pyo3::CastError<'a, 'py>) -> Self {
        Self(error.into())
    }
}

impl<'py> From<pyo3::CastIntoError<'py>> for OmmxPyError {
    fn from(error: pyo3::CastIntoError<'py>) -> Self {
        Self(error.into())
    }
}

impl<T> From<std::sync::PoisonError<T>> for OmmxPyError {
    fn from(_: std::sync::PoisonError<T>) -> Self {
        Self(PyRuntimeError::new_err("Cannot get lock for RNG"))
    }
}

impl From<OmmxPyError> for PyErr {
    fn from(OmmxPyError(error): OmmxPyError) -> Self {
        error
    }
}

/// Register the Python exception hierarchy owned by this conversion boundary.
pub fn register_exceptions(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("LogEncodingError", py.get_type::<LogEncodingError>())?;
    module.add(
        "ExactIntegerSlackError",
        py.get_type::<ExactIntegerSlackError>(),
    )?;
    module.add("InfeasibleDetected", py.get_type::<InfeasibleDetected>())?;
    // On the Python 3.11 stable ABI we cannot extend a native exception
    // with #[pyclass]. Install a regular Python method on the exception type.
    let propagation = py.get_type::<InfeasibleAfterPropagation>();
    propagation.setattr(
        "explain",
        py.import("ommx._infeasibility")?.getattr("explain")?,
    )?;
    module.add("InfeasibleAfterPropagation", propagation)?;
    module.add(
        "InfeasibleOrUnboundedDetected",
        py.get_type::<InfeasibleOrUnboundedDetected>(),
    )?;
    module.add(
        "Sos1BigMPromotionBatchRejectedError",
        py.get_type::<Sos1BigMPromotionBatchRejectedError>(),
    )?;
    module.add(
        "PreparationTargetNotReachedError",
        py.get_type::<PreparationTargetNotReachedError>(),
    )?;
    module.add("RemoteArtifactError", py.get_type::<RemoteArtifactError>())?;
    module.add(
        "RemoteArtifactNotFoundError",
        py.get_type::<RemoteArtifactNotFoundError>(),
    )?;
    module.add(
        "RemoteArtifactAuthenticationError",
        py.get_type::<RemoteArtifactAuthenticationError>(),
    )?;
    module.add(
        "RemoteArtifactAuthorizationError",
        py.get_type::<RemoteArtifactAuthorizationError>(),
    )?;
    module.add(
        "RemoteArtifactTransportError",
        py.get_type::<RemoteArtifactTransportError>(),
    )?;
    module.add(
        "InvalidRemoteArtifactError",
        py.get_type::<InvalidRemoteArtifactError>(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ommx::Parse as _;
    use pyo3::type_object::PyTypeInfo;
    use std::error::Error as _;

    fn assert_exception<T>(error: OmmxPyError)
    where
        T: PyTypeInfo,
    {
        Python::initialize();
        Python::attach(|py| {
            let error: PyErr = error.into();
            assert!(error.is_instance_of::<T>(py), "{error}");
        });
    }

    #[test]
    fn diagnostic_attachment_preserves_python_exception_identity() {
        Python::initialize();
        Python::attach(|py| {
            let original = PyRuntimeError::new_err("domain error");
            let original_value = original.value(py).clone();
            let result = with_diagnostic_attributes(original, |value| value.setattr("detail", 42));
            assert!(result.value(py).is(&original_value));
            assert_eq!(
                result
                    .value(py)
                    .getattr("detail")
                    .unwrap()
                    .extract::<u64>()
                    .unwrap(),
                42
            );

            let failure = PyValueError::new_err("Python attribute hook failed");
            let failure_value = failure.value(py).clone();
            let result = with_diagnostic_attributes(result, |_| Err(failure));
            assert!(result.value(py).is(&failure_value));
        });
    }

    #[test]
    fn solution_error_mapping_is_shared_by_direct_and_erased_conversions() {
        assert_exception::<PyKeyError>(
            ommx::SolutionError::UnknownNamedFunctionID {
                id: ommx::NamedFunctionID::from(1),
            }
            .into(),
        );
        assert_exception::<PyKeyError>(
            ommx::Error::from(ommx::SolutionError::UnknownNamedFunctionID {
                id: ommx::NamedFunctionID::from(1),
            })
            .into(),
        );

        assert_exception::<PyValueError>(
            ommx::SolutionError::DuplicateSubscript {
                subscripts: vec![1],
            }
            .into(),
        );
        assert_exception::<PyValueError>(
            ommx::Error::from(ommx::SolutionError::DuplicateSubscript {
                subscripts: vec![1],
            })
            .into(),
        );

        assert_exception::<PyRuntimeError>(
            ommx::SolutionError::MissingRequiredField { field: "objective" }.into(),
        );
        assert_exception::<PyRuntimeError>(
            ommx::Error::from(ommx::SolutionError::MissingRequiredField { field: "objective" })
                .into(),
        );
    }

    #[test]
    fn parse_error_owner_precedes_domain_signals() {
        let mut decision_variable = ommx::v1::DecisionVariable::default();
        decision_variable.id = 1;
        decision_variable.kind = ommx::v1::decision_variable::Kind::Continuous as i32;
        let mut state = ommx::v1::State::default();
        state.entries = [(1, 2.0)].into_iter().collect();
        let mut solution = ommx::v1::Solution::default();
        solution.state = Some(state);
        solution.decision_variables = vec![decision_variable.clone(), decision_variable];
        solution.feasible_relaxed = Some(true);
        let solution_error = solution.parse(&()).unwrap_err();
        assert!(solution_error
            .source()
            .is_some_and(|source| source.is::<ommx::SolutionError>()));
        assert_exception::<PyValueError>(ommx::Error::from(solution_error).into());

        let sample_id = ommx::SampleID::from(0);
        let mut entry = ommx::v1::sampled_values::SampledValuesEntry::default();
        entry.ids = vec![sample_id.into_inner()];
        entry.value = 1.0;
        let mut sampled_values = ommx::v1::SampledValues::default();
        sampled_values.entries = vec![entry];
        let mut first_named_function = ommx::v1::SampledNamedFunction::default();
        first_named_function.id = 1;
        first_named_function.evaluated_values = Some(sampled_values.clone());
        let mut second_named_function = ommx::v1::SampledNamedFunction::default();
        second_named_function.id = 1;
        second_named_function.evaluated_values = Some(sampled_values.clone());
        let mut sample_set = ommx::v1::SampleSet::default();
        sample_set.objectives = Some(sampled_values);
        sample_set.named_functions = vec![first_named_function, second_named_function];
        sample_set.sense = ommx::v1::instance::Sense::Minimize as i32;
        let sample_set_error = sample_set.parse(&()).unwrap_err();
        assert!(sample_set_error
            .source()
            .is_some_and(|source| source.is::<ommx::SampleSetError>()));
        assert_exception::<PyValueError>(ommx::Error::from(sample_set_error).into());
    }

    #[test]
    fn log_encoding_unavailable_maps_to_a_specific_runtime_error() {
        let mut instance = ommx::Instance::default();
        let id = ommx::VariableID::from(7);
        instance
            .add_decision_variable(
                id,
                ommx::DecisionVariable::integer(),
                ommx::ModelingLabel::default(),
            )
            .unwrap();
        let signal = instance
            .log_encode([id], ommx::ATol::default())
            .unwrap_err()
            .downcast::<ommx::LogEncodingUnavailable>()
            .unwrap();
        assert_exception::<LogEncodingError>(signal.clone().into());
        assert_exception::<LogEncodingError>(ommx::Error::from(signal.clone()).into());
        assert_exception::<PyRuntimeError>(signal.clone().into());

        let error: PyErr = OmmxPyError::from(signal).into();
        Python::attach(|py| {
            let value = error.value(py);
            assert_eq!(
                value.getattr("kind").unwrap().extract::<String>().unwrap(),
                "non_finite_bound"
            );
            assert_eq!(
                value
                    .getattr("variable_id")
                    .unwrap()
                    .extract::<u64>()
                    .unwrap(),
                7
            );
            assert_eq!(
                value
                    .getattr("expected")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "finite integer range"
            );
        });
    }

    #[test]
    fn infeasible_detected_maps_to_a_specific_runtime_error() {
        let signal = ommx::InfeasibleDetected::inequality_constraint_bound(
            ommx::ConstraintID::from(3),
            ommx::Bound::new(1.0, 2.0).unwrap(),
        );
        assert_exception::<InfeasibleDetected>(signal.into());

        let erased = ommx::Error::from(ommx::InfeasibleDetected::inequality_constraint_bound(
            ommx::ConstraintID::from(3),
            ommx::Bound::new(1.0, 2.0).unwrap(),
        ));
        assert_exception::<InfeasibleDetected>(erased.into());
    }

    #[test]
    fn unresolved_detection_preserves_its_classification_and_context() {
        assert_exception::<InfeasibleOrUnboundedDetected>(
            ommx::InfeasibleOrUnboundedDetected.into(),
        );
        let erased = ommx::Error::from(ommx::InfeasibleOrUnboundedDetected)
            .context("presolve analysis returned an unresolved result");
        assert!(erased.is::<ommx::InfeasibleOrUnboundedDetected>());
        assert!(!erased.is::<ommx::InfeasibleDetected>());
        Python::initialize();
        Python::attach(|py| {
            let error: PyErr = OmmxPyError::from(erased).into();
            assert!(error.is_instance_of::<InfeasibleOrUnboundedDetected>(py));
            assert!(!error.is_instance_of::<InfeasibleDetected>(py));
            assert!(error.to_string().contains("presolve analysis"));
        });
    }

    fn rejected_sos1_big_m_batch() -> ommx::Sos1BigMPromotionBatchRejected {
        let request = ommx::Sos1BigMPromotionRequest::from([
            (
                ommx::ConstraintID::from(0),
                std::collections::BTreeMap::new(),
            ),
            (
                ommx::ConstraintID::from(u64::MAX),
                std::collections::BTreeMap::new(),
            ),
        ]);
        ommx::Instance::default()
            .promote_sos1_big_m_if_fully_valid(&request)
            .unwrap_err()
            .downcast()
            .expect("strict SOS1 batch rejection remains downcastable")
    }

    #[test]
    fn sos1_big_m_batch_rejection_mapping_preserves_all_cardinality_ids() {
        // The conversion itself attaches diagnostic attributes, so Python must
        // be initialized before evaluating the arguments to assert_exception.
        Python::initialize();
        assert_exception::<Sos1BigMPromotionBatchRejectedError>(rejected_sos1_big_m_batch().into());
        assert_exception::<Sos1BigMPromotionBatchRejectedError>(
            ommx::Error::from(rejected_sos1_big_m_batch()).into(),
        );

        let error: PyErr = OmmxPyError::from(rejected_sos1_big_m_batch()).into();
        Python::attach(|py| {
            let value = error.value(py);
            assert_eq!(
                value
                    .getattr("request_count")
                    .unwrap()
                    .extract::<usize>()
                    .unwrap(),
                2
            );
            let rejections = value
                .getattr("rejections")
                .unwrap()
                .extract::<std::collections::BTreeMap<crate::ConstraintID, String>>()
                .unwrap();
            assert_eq!(
                rejections.keys().copied().collect::<Vec<_>>(),
                vec![
                    ommx::ConstraintID::from(0).into(),
                    ommx::ConstraintID::from(u64::MAX).into()
                ]
            );
            assert!(rejections
                .values()
                .all(|message| message.contains("must contain at least one member")));
        });
    }

    #[test]
    fn exact_integer_slack_owner_precedes_nested_content_factor_signal() {
        let id = ommx::VariableID::from(1);
        let decision_variables = std::collections::BTreeMap::from([(
            id,
            ommx::DecisionVariable::new(
                ommx::Kind::Integer,
                ommx::Bound::new(0.0, 1.0).unwrap(),
                ommx::ATol::default(),
            )
            .unwrap(),
        )]);
        let constraint_function = ommx::Function::from(ommx::Linear::single_term(
            ommx::LinearMonomial::Variable(id),
            ommx::Coefficient::try_from(f64::MAX).unwrap(),
        ));
        let constraints = std::collections::BTreeMap::from([(
            ommx::ConstraintID::from(0),
            ommx::Constraint::less_than_or_equal_to_zero(constraint_function),
        )]);
        let mut instance = ommx::Instance::new(
            ommx::Sense::Minimize,
            ommx::Function::Zero,
            decision_variables,
            constraints,
        )
        .unwrap();

        let error = instance
            .convert_inequality_to_equality_with_integer_slack(0, 32, ommx::ATol::default())
            .unwrap_err();
        assert!(error.is::<ommx::ExactIntegerSlackUnavailable>());
        assert!(error.is::<ommx::ContentFactorError>());
        assert_exception::<ExactIntegerSlackError>(error.into());
    }

    #[test]
    fn serde_json_serialization_errors_map_to_runtime_error() {
        let value = std::collections::BTreeMap::from([(vec![1_u64], 1_u64)]);
        let error = serde_json::to_string(&value).expect_err("non-string JSON object key");
        assert_exception::<PyRuntimeError>(error.into());
    }

    #[test]
    fn serde_pyobject_errors_preserve_the_python_exception() {
        Python::initialize();
        Python::attach(|py| {
            let original = PyValueError::new_err("sentinel serde-pyobject error");
            let error = serde_pyobject::Error(original.clone_ref(py));
            let converted: PyErr = OmmxPyError::from(error).into();

            assert!(converted.value(py).is(original.value(py)));
        });
    }

    #[test]
    fn poisoned_rng_locks_map_to_runtime_error() {
        let error = std::sync::PoisonError::new(());
        assert_exception::<PyRuntimeError>(error.into());
    }
}
