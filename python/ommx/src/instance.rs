#![expect(
    deprecated,
    reason = "PyO3 and pyo3-stub-gen wrappers reference Instance::empty"
)]

use crate::constraint_id::{
    ConstraintIDInput, ConstraintMapInput, ConstraintSetInput, IndicatorConstraintIDInput,
    OneHotConstraintIDInput, Sos1ConstraintIDInput,
};
use crate::{
    constraint_kind::{constraint_kind_collection, ConstraintFamilyInput},
    error::OmmxPyResult,
    pandas::{
        apply_include_filter, constraint_id_col, entries_to_dataframe, raw_entries_to_dataframe,
        PyDataFrame, ToPandasEntry,
    },
    Constraint, DecisionVariable, DecisionVariableRole, Function, NamedFunction,
    ParametricInstance, Rng, SampleSet, Samples, Sense, Solution, State,
};
use ommx::{ConstraintID, Evaluate, NamedFunctionID, VariableID};
use pyo3::{
    exceptions::{PyKeyError, PyTypeError, PyValueError},
    prelude::*,
    types::{PyBytes, PyDict, PyFloat, PyInt, PyString, PyTuple},
    Bound, PyAny,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

struct NamedStateInput(ommx::NamedState);

impl<'py> FromPyObject<'_, 'py> for NamedStateInput {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let type_error = || {
            PyTypeError::new_err(
                "named values must be a Mapping[str, Mapping[tuple[int, ...], float]]",
            )
        };
        if !value.hasattr("items")? {
            return Err(type_error());
        }
        let mut result = BTreeMap::new();
        for item in value.call_method0("items")?.try_iter()? {
            let (name, values) = item?.extract::<(String, Bound<'py, PyAny>)>()?;
            if result.contains_key(&name) {
                return Err(PyValueError::new_err(format!(
                    "Duplicate variable name after string normalization: {name:?}"
                )));
            }
            if !values.hasattr("items")? {
                return Err(type_error());
            }
            let mut entries = BTreeMap::new();
            for item in values.call_method0("items")?.try_iter()? {
                let (subscripts, value) = item?.extract::<(Bound<'py, PyTuple>, f64)>()?;
                let subscripts = subscripts.extract::<Vec<i64>>()?;
                if entries.contains_key(&subscripts) {
                    return Err(PyValueError::new_err(format!(
                        "Duplicate subscripts after integer normalization for name {name:?}: {subscripts:?}"
                    )));
                }
                entries.insert(subscripts, value);
            }
            result.insert(name, entries);
        }
        Ok(Self(result))
    }
}

impl pyo3_stub_gen::PyStubType for NamedStateInput {
    fn type_input() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo::locally_defined("NamedState", "ommx._ommx_rust".into())
    }

    fn type_output() -> pyo3_stub_gen::TypeInfo {
        Self::type_input()
    }
}

enum NamedStateMapping {}

impl pyo3_stub_gen::PyStubType for NamedStateMapping {
    fn type_output() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo {
            name: "collections.abc.Mapping[str, collections.abc.Mapping[tuple[int, ...], float]]"
                .into(),
            source_module: None,
            import: ["collections.abc".into()].into(),
            type_refs: Default::default(),
        }
    }
}

impl pyo3_stub_gen::runtime::PyRuntimeType for NamedStateMapping {
    fn runtime_type_object(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
        let mapping = py.import("collections.abc")?.getattr("Mapping")?;
        let subscripts = py
            .get_type::<PyTuple>()
            .get_item((py.get_type::<PyInt>(), py.Ellipsis()))?;
        let values = mapping.get_item((subscripts, py.get_type::<PyFloat>()))?;
        mapping.get_item((py.get_type::<PyString>(), values))
    }
}

pyo3_stub_gen::type_alias!(
    "ommx._ommx_rust",
    NamedState = NamedStateMapping,
    "Decision-variable values grouped by name and tuple subscripts. Use () for scalars and (i,) for one-dimensional indices. Resolve against the target Instance with state_from_named_values."
);

#[derive(Default)]
struct StringMapping(HashMap<String, String>);

impl<'py> FromPyObject<'_, 'py> for StringMapping {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        let type_error = || PyTypeError::new_err("parameters must be a Mapping[str, str]");
        let items = value.call_method0("items").map_err(|_| type_error())?;
        let mut parameters = HashMap::new();
        for item in items.try_iter().map_err(|_| type_error())? {
            let (key, value) = item?
                .extract::<(String, String)>()
                .map_err(|_| type_error())?;
            parameters.insert(key, value);
        }
        Ok(Self(parameters))
    }
}

impl pyo3_stub_gen::PyStubType for StringMapping {
    fn type_input() -> pyo3_stub_gen::TypeInfo {
        pyo3_stub_gen::TypeInfo {
            name: "collections.abc.Mapping[str, str]".to_string(),
            source_module: None,
            import: ["collections.abc".into()].into(),
            type_refs: Default::default(),
        }
    }

    fn type_output() -> pyo3_stub_gen::TypeInfo {
        Self::type_input()
    }
}

impl<'py> IntoPyObject<'py> for StringMapping {
    type Target = PyDict;
    type Output = Bound<'py, PyDict>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        let mapping = PyDict::new(py);
        for (key, value) in self.0 {
            mapping.set_item(key, value)?;
        }
        Ok(mapping)
    }
}

/// Read-only objective semantics used when evaluating solver output.
///
/// # Invariants
///
/// The sense, function, and optimality-transport flag are exposed as one
/// root-owned value. Instances create and update this value through their
/// mathematical owner operations; Python callers cannot construct or mutate it.
#[pyo3_stub_gen::derive::gen_stub_pyclass]
#[pyclass(frozen)]
#[derive(Clone)]
pub struct OutputObjective {
    inner: ommx::OutputObjective,
}

impl From<ommx::OutputObjective> for OutputObjective {
    fn from(inner: ommx::OutputObjective) -> Self {
        Self { inner }
    }
}

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl OutputObjective {
    /// Optimization sense used for evaluated output objective values.
    #[getter]
    pub fn sense(&self) -> Sense {
        self.inner.sense().into()
    }

    /// Function evaluated after the full state is populated.
    #[getter]
    pub fn function(&self) -> Function {
        Function(self.inner.function().clone())
    }

    /// Whether active-formulation optimality transports to the output objective.
    /// This can rely on the caller's assumption in {meth}`~ommx.Instance.substitute`
    /// or {meth}`~ommx.ParametricInstance.substitute`. OMMX does not verify it.
    #[getter]
    pub fn preserves_optimality(&self) -> bool {
        self.inner.preserves_optimality()
    }
}

#[doc = include_str!("docstrings/ommx/Instance.md")]
#[pyo3_stub_gen::derive::gen_stub_pyclass]
#[pyclass]
#[derive(Clone)]
pub struct Instance {
    pub(crate) inner: ommx::Instance,
}

impl_instance_annotations!(Instance);

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl Instance {
    /// Unique names across all constraint families, as a set of strings.
    ///
    /// Only active constraints are included.
    /// The scope matches `extract_active_constraints`. Unnamed constraints are excluded;
    /// an explicitly empty name is included. Duplicate names appear once, even
    /// when extraction would reject duplicate subscripts.
    /// Each access returns a fresh set; editing it does not change this owner.
    #[getter]
    fn active_constraint_names(&self) -> BTreeSet<String> {
        self.inner.active_constraint_names()
    }

    /// Apply one simultaneous bound-tightening pass using all active regular constraints.
    ///
    /// Calls {meth}`tighten_bounds_simultaneously_once_using_constraints` with
    /// every active regular constraint ID and the same ``max_terms`` limit.
    /// Non-affine rows and rows exceeding ``max_terms`` variable terms are skipped. All
    /// rows read the bounds at entry, and updates are applied together once.
    /// Returns a dictionary of variable IDs to their updated {class}`~ommx.Bound`.
    /// The same tolerance, supported-domain and atomicity rules apply as for
    /// the explicitly selected form.
    /// ``max_terms`` defaults to 32 and excludes the constant term.
    ///
    /// # Examples
    ///
    /// A second call can propagate a bound learned by the first call. These
    /// methods perform a single pass each. An empty result means only that
    /// this pass made no update; it does not establish feasibility.
    ///
    /// >>> from ommx import ConstraintKind, Bound, Instance
    /// >>> instance = Instance.minimize()
    /// >>> x = instance.new_integer("x", lower=0, upper=10)
    /// >>> y = instance.new_integer("y", lower=0, upper=10)
    /// >>> _ = instance.add_constraint(x <= 2)
    /// >>> _ = instance.add_constraint(y <= x)
    /// >>> assert instance.tighten_bounds_simultaneously_once() == {x.id: Bound(0, 2)}
    /// >>> assert x.bound == Bound(0, 2) and y.bound == Bound(0, 10)
    /// >>> assert instance.tighten_bounds_simultaneously_once(max_terms=64) == {y.id: Bound(0, 2)}
    /// >>> assert y.bound == Bound(0, 2)
    /// >>> assert instance.tighten_bounds_simultaneously_once() == {}
    #[pyo3(signature = (*, max_terms=32, atol=None))]
    pub fn tighten_bounds_simultaneously_once(
        &mut self,
        py: Python<'_>,
        max_terms: usize,
        atol: Option<f64>,
    ) -> OmmxPyResult<BTreeMap<u64, crate::VariableBound>> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = atol.map(ommx::ATol::new).transpose()?.unwrap_or_default();
        Ok(self
            .inner
            .tighten_bounds_simultaneously_once(max_terms, atol)?
            .into_iter()
            .map(|(id, bound)| (id.into_inner(), crate::VariableBound(bound)))
            .collect())
    }

    /// Apply one simultaneous bound-tightening pass using selected regular constraints.
    ///
    /// ``constraint_ids`` is a set of active regular constraint IDs. Unknown
    /// and inactive IDs are errors; an empty set applies no updates. Selected
    /// non-affine rows are skipped. All eligible variables in the selected
    /// rows may have their bounds tightened.
    /// Only compact polynomial functions of degree at most one are used;
    /// composed expressions are skipped even when mathematically affine.
    ///
    /// ``max_terms`` limits each affine row to this many variable terms
    /// (default: 32). The constant term does not count. Rows exceeding the
    /// limit are skipped before domain lookup or candidate evaluation. Terms
    /// of fixed, semi and dependent variables still count. With a zero limit,
    /// only constant rows are processed, including contradiction detection.
    ///
    /// Returns a dictionary of variable IDs to their updated {class}`~ommx.Bound`.
    /// Every row reads the bounds at entry; all updates are collected and applied
    /// together. Newly tightened bounds are not reused during this call. Call
    /// again to propagate changes through further rows.
    /// Candidate extrema are combined before comparing changes with ``atol``.
    /// When continuous stored endpoints cross but their tolerated domains overlap,
    /// use the interval between the endpoints, intersected with the entry bounds.
    /// Both sides of equalities are used. Tolerance is accounted for algebraically:
    /// continuous domains expand to ``[lower - atol, upper + atol]``, and row
    /// residuals may be at most ``atol``. For ``a*x + r <= 0`` with ``a > 0``,
    /// the limit is ``(atol - min(r)) / a``. Subtract ``atol`` to store a continuous
    /// upper bound, or round down for an integer/binary upper bound. Negative
    /// coefficients give the corresponding lower bound. Changes within ``atol``
    /// are ignored.
    ///
    /// Residual intervals use {meth}`~ommx.Function.evaluate_bound`; candidate
    /// arithmetic uses ordinary floating-point operations. No point-evaluation
    /// boundary is searched. Rounding, cancellation and evaluation order can
    /// change feasibility near numerical boundaries, even when subsequent
    /// evaluation uses the same ``atol``.
    ///
    /// Only the selected active regular constraints are used; special
    /// constraints do not contribute. Infinite domain endpoints are allowed:
    /// an initially unbounded variable can acquire a finite bound. An upper/lower
    /// candidate with a non-finite required residual or boundary calculation is
    /// skipped; other candidates in the same row are still processed. Semi-variable domains include
    /// zero when deriving other bounds, but semi, fixed and dependent variables
    /// are not changed. This is not a complete infeasibility detector.
    ///
    /// Requires finite ``0 < atol < 1``. On failure the instance is unchanged.
    /// If omitted, {func}`~ommx.get_default_atol` supplies the tolerance.
    ///
    /// # Examples
    ///
    /// Select existing constraint IDs from a complete problem. With
    /// ``atol=0.125``, the row ``2*x <= 6`` permits ``x <= 3.0625``. The
    /// continuous bound's own tolerance is subtracted, so its stored upper
    /// endpoint becomes ``2.9375``. Row 101 is not selected here and does not
    /// impose a lower bound.
    ///
    /// >>> from ommx import ConstraintKind, Bound, ConstraintID, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.continuous(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=0, sense=Sense.Minimize,
    /// ...     active_constraints={100: 2 * x <= 6, 101: x >= -2},
    /// ... )
    /// >>> changed = instance.tighten_bounds_simultaneously_once_using_constraints(
    /// ...     {ConstraintID(100)}, max_terms=64, atol=0.125,
    /// ... )
    /// >>> assert changed == {x.id: Bound(float("-inf"), 2.9375)}
    /// >>> assert instance.get_decision_variable_by_id(x.id).bound == changed[x.id]
    #[pyo3(signature = (constraint_ids, *, max_terms=32, atol=None))]
    pub(crate) fn tighten_bounds_simultaneously_once_using_constraints(
        &mut self,
        py: Python<'_>,
        constraint_ids: ConstraintSetInput<ConstraintIDInput>,
        max_terms: usize,
        atol: Option<f64>,
    ) -> OmmxPyResult<BTreeMap<u64, crate::VariableBound>> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = atol.map(ommx::ATol::new).transpose()?.unwrap_or_default();
        let ids = constraint_ids.into_iter().map(ConstraintID::from).collect();
        Ok(self
            .inner
            .tighten_bounds_simultaneously_once_using_constraints(&ids, max_terms, atol)?
            .into_iter()
            .map(|(id, bound)| (id.into_inner(), crate::VariableBound(bound)))
            .collect())
    }
}

impl Instance {
    fn empty_with_sense(sense: Sense) -> OmmxPyResult<Self> {
        Self::from_components(
            sense,
            Function(ommx::Function::Zero),
            Vec::new(),
            Default::default(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
    }

    fn decision_variable_label(
        name: Option<String>,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
    ) -> ommx::DecisionVariableLabel {
        ommx::DecisionVariableLabel {
            name,
            subscripts,
            parameters: parameters.0.into_iter().collect(),
            description,
        }
    }

    fn atol_or_default(value: Option<f64>) -> OmmxPyResult<ommx::ATol> {
        match value {
            Some(value) => Ok(ommx::ATol::new(value)?),
            None => Ok(ommx::ATol::default()),
        }
    }

    fn attach_decision_variable(
        slf: Bound<'_, Self>,
        id: ommx::VariableID,
    ) -> crate::AttachedDecisionVariable {
        crate::AttachedDecisionVariable::from_instance(slf.unbind(), id)
    }
}

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl Instance {
    /// Read legacy v1 bytes into a current-SDK instance.
    ///
    /// This is a compatibility import for data saved by older OMMX SDKs.
    /// Its policy is to recover as much existing data as possible through
    /// legacy defaults and normalization while preserving mathematical meaning.
    /// Recovery must not invent missing mathematical data or silently change it.
    ///
    /// Current recovery covers known legacy representations, such as omitted
    /// variable bounds. Advisory constraint hints do not trigger automatic
    /// promotion to special constraints. Recovery is not exhaustive: malformed
    /// or semantically inconsistent payloads still raise {class}`ValueError`.
    #[staticmethod]
    pub fn from_v1_bytes(py: Python<'_>, bytes: &Bound<PyBytes>) -> OmmxPyResult<Self> {
        let _guard = crate::TRACING.attach_parent_context(py);
        Ok(Self {
            inner: ommx::Instance::from_v1_bytes(bytes.as_bytes())?,
        })
    }

    /// Deserialize an instance from v2 protobuf bytes.
    ///
    /// Raises {class}`ValueError` if the protobuf payload is malformed or
    /// semantically invalid.
    #[staticmethod]
    pub fn from_v2_bytes(py: Python<'_>, bytes: &Bound<PyBytes>) -> OmmxPyResult<Self> {
        let _guard = crate::TRACING.attach_parent_context(py);
        Ok(Self {
            inner: ommx::Instance::from_v2_bytes(bytes.as_bytes())?,
        })
    }

    /// Create an instance from its components.
    ///
    /// Constraint mappings accept integer keys or IDs of the matching family.
    /// Integers are promoted to that family's ID. IDs of another family raise
    /// {class}`TypeError`; keys that become duplicates raise {class}`ValueError`.
    /// Returned collections always use typed IDs.
    ///
    /// Raises {class}`ValueError` if an objective, constraint, or named function
    /// references an undefined decision-variable ID.
    ///
    /// **Args:**
    /// - `sense`: Optimization sense (minimize or maximize)
    /// - `objective`: Objective function
    /// - `decision_variables`: List of decision variables
    /// - `active_constraints`: Mapping from regular constraint IDs to active constraints
    /// - `named_functions`: Optional list of named functions
    /// - `description`: Optional instance description
    ///
    /// **Returns:**
    /// A new Instance
    #[staticmethod]
    #[pyo3(signature = (*, sense, objective, decision_variables, active_constraints, active_indicator_constraints=None, active_one_hot_constraints=None, active_sos1_constraints=None, named_functions=None, description=None, inactive_constraints=None, inactive_indicator_constraints=None, inactive_one_hot_constraints=None, inactive_sos1_constraints=None))]
    pub(crate) fn from_components(
        sense: Sense,
        objective: Function,
        decision_variables: Vec<DecisionVariable>,
        active_constraints: ConstraintMapInput<ConstraintIDInput, Constraint>,
        active_indicator_constraints: Option<
            ConstraintMapInput<IndicatorConstraintIDInput, crate::IndicatorConstraint>,
        >,
        active_one_hot_constraints: Option<
            ConstraintMapInput<OneHotConstraintIDInput, crate::OneHotConstraint>,
        >,
        active_sos1_constraints: Option<
            ConstraintMapInput<Sos1ConstraintIDInput, crate::Sos1Constraint>,
        >,
        named_functions: Option<Vec<NamedFunction>>,
        description: Option<InstanceDescription>,
        inactive_constraints: Option<
            ConstraintMapInput<ConstraintIDInput, crate::InactiveConstraint>,
        >,
        inactive_indicator_constraints: Option<
            ConstraintMapInput<IndicatorConstraintIDInput, crate::InactiveIndicatorConstraint>,
        >,
        inactive_one_hot_constraints: Option<
            ConstraintMapInput<OneHotConstraintIDInput, crate::InactiveOneHotConstraint>,
        >,
        inactive_sos1_constraints: Option<
            ConstraintMapInput<Sos1ConstraintIDInput, crate::InactiveSos1Constraint>,
        >,
    ) -> OmmxPyResult<Self> {
        let mut rust_decision_variables = BTreeMap::new();
        let mut variable_labels = ommx::VariableLabelStore::default();
        for var in decision_variables {
            let id = var.0;
            variable_labels.insert(id, var.2);
            if rust_decision_variables.insert(id, var.1).is_some() {
                return Err(PyValueError::new_err(format!(
                    "Duplicate decision variable ID: {}",
                    id.into_inner()
                ))
                .into());
            }
        }

        let mut constraint_context = ommx::ConstraintContextStore::default();
        let rust_constraints: BTreeMap<ConstraintID, ommx::Constraint> = active_constraints
            .into_iter()
            .map(|(id, c)| {
                let cid = ConstraintID::from(id);
                constraint_context.insert(cid, c.1);
                (cid, c.0)
            })
            .collect();

        let mut builder = ommx::Instance::builder()
            .sense(sense.into())
            .objective(objective.0)
            .decision_variables(rust_decision_variables)
            .variable_labels(variable_labels)
            .active_constraints(rust_constraints);

        let mut indicator_context_pairs: Vec<(
            ommx::IndicatorConstraintID,
            ommx::ConstraintContext,
        )> = Vec::new();
        if let Some(ics) = active_indicator_constraints {
            let rust_indicator_constraints: BTreeMap<
                ommx::IndicatorConstraintID,
                ommx::IndicatorConstraint,
            > = ics
                .into_iter()
                .map(|(id, ic)| {
                    let iid = ommx::IndicatorConstraintID::from(id);
                    indicator_context_pairs.push((iid, ic.1));
                    (iid, ic.0)
                })
                .collect();
            builder = builder.active_indicator_constraints(rust_indicator_constraints);
        }

        let mut one_hot_context = ommx::ConstraintContextStore::default();
        if let Some(ohs) = active_one_hot_constraints {
            let rust_one_hot_constraints: BTreeMap<
                ommx::OneHotConstraintID,
                ommx::OneHotConstraint,
            > = ohs
                .into_iter()
                .map(|(id, oh)| {
                    let oid = ommx::OneHotConstraintID::from(id);
                    one_hot_context.insert(oid, oh.1);
                    (oid, oh.0)
                })
                .collect();
            builder = builder.active_one_hot_constraints(rust_one_hot_constraints);
        }

        let mut sos1_context = ommx::ConstraintContextStore::default();
        if let Some(s1s) = active_sos1_constraints {
            let rust_sos1_constraints: BTreeMap<ommx::Sos1ConstraintID, ommx::Sos1Constraint> = s1s
                .into_iter()
                .map(|(id, s1)| {
                    let sid = ommx::Sos1ConstraintID::from(id);
                    sos1_context.insert(sid, s1.1);
                    (sid, s1.0)
                })
                .collect();
            builder = builder.active_sos1_constraints(rust_sos1_constraints);
        }

        let mut named_function_labels = ommx::NamedFunctionLabelStore::default();
        if let Some(nfs) = named_functions {
            let mut rust_named_functions = BTreeMap::new();
            for nf in nfs {
                let id = nf.0;
                named_function_labels.insert(id, nf.2);
                if rust_named_functions.insert(id, nf.1).is_some() {
                    return Err(PyValueError::new_err(format!(
                        "Duplicate named function ID: {}",
                        id.into_inner()
                    ))
                    .into());
                }
            }
            builder = builder.named_functions(rust_named_functions);
        }

        if let Some(desc) = description {
            builder = builder.description(desc.0);
        }

        let mut indicator_context = ommx::ConstraintContextStore::default();
        for (id, context) in indicator_context_pairs {
            indicator_context.insert(id, context);
        }
        if let Some(rows) = inactive_constraints {
            let rows = rows
                .into_iter()
                .map(|(id, row)| {
                    let id = ommx::ConstraintID::from(id);
                    constraint_context.insert(id, row.context);
                    (id, (row.constraint, row.inactive_reason))
                })
                .collect::<BTreeMap<_, _>>();
            builder = builder.inactive_constraints(rows);
        }
        if let Some(rows) = inactive_indicator_constraints {
            let rows = rows
                .into_iter()
                .map(|(id, row)| {
                    let id = ommx::IndicatorConstraintID::from(id);
                    indicator_context.insert(id, row.context);
                    (id, (row.constraint, row.inactive_reason))
                })
                .collect::<BTreeMap<_, _>>();
            builder = builder.inactive_indicator_constraints(rows);
        }
        if let Some(rows) = inactive_one_hot_constraints {
            let rows = rows
                .into_iter()
                .map(|(id, row)| {
                    let id = ommx::OneHotConstraintID::from(id);
                    one_hot_context.insert(id, row.context);
                    (id, (row.constraint, row.inactive_reason))
                })
                .collect::<BTreeMap<_, _>>();
            builder = builder.inactive_one_hot_constraints(rows);
        }
        if let Some(rows) = inactive_sos1_constraints {
            let rows = rows
                .into_iter()
                .map(|(id, row)| {
                    let id = ommx::Sos1ConstraintID::from(id);
                    sos1_context.insert(id, row.context);
                    (id, (row.constraint, row.inactive_reason))
                })
                .collect::<BTreeMap<_, _>>();
            builder = builder.inactive_sos1_constraints(rows);
        }
        let inner = builder
            .constraint_context(constraint_context)
            .indicator_constraint_context(indicator_context)
            .one_hot_constraint_context(one_hot_context)
            .sos1_constraint_context(sos1_context)
            .named_function_labels(named_function_labels)
            .build()?;

        Ok(Self { inner })
    }

    /// Create trivial empty instance of minimization with zero objective, no constraints, and no decision variables.
    ///
    /// # Examples
    ///
    /// >>> from ommx import ConstraintKind, Instance, Sense
    /// >>> instance = Instance.minimize()
    /// >>> instance.sense == Sense.Minimize
    /// True
    #[deprecated(note = "Use Instance.minimize() instead.")]
    #[staticmethod]
    pub fn empty() -> OmmxPyResult<Self> {
        Self::empty_with_sense(Sense::Minimize)
    }

    /// Create an empty minimization instance with a zero objective.
    ///
    /// Decision variables and constraints can be added incrementally with the
    /// `new_*` methods and {meth}`add_constraint`.
    #[staticmethod]
    pub fn minimize() -> OmmxPyResult<Self> {
        Self::empty_with_sense(Sense::Minimize)
    }

    /// Create an empty maximization instance with a zero objective.
    ///
    /// Decision variables and constraints can be added incrementally with the
    /// `new_*` methods and {meth}`add_constraint`.
    #[staticmethod]
    pub fn maximize() -> OmmxPyResult<Self> {
        Self::empty_with_sense(Sense::Maximize)
    }

    /// Compatibility alias for {attr}`Sense.Maximize`.
    #[classattr]
    #[pyo3(name = "MAXIMIZE")]
    fn class_maximize() -> Sense {
        Sense::Maximize
    }

    /// Compatibility alias for {attr}`Sense.Minimize`.
    #[classattr]
    #[pyo3(name = "MINIMIZE")]
    fn class_minimize() -> Sense {
        Sense::Minimize
    }

    #[gen_stub(override_return_type(type_repr = "type[InstanceDescription]"))]
    #[classattr]
    #[pyo3(name = "Description")]
    fn class_description(py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(py.get_type::<InstanceDescription>().into_any().unbind())
    }

    /// Optimization sense of the Active Formulation; see {class}`~ommx.Instance`.
    ///
    /// # Postconditions
    ///
    /// The property reports the active sense even when evaluation uses a distinct output sense.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> assert instance.sense == Sense.Minimize
    /// >>> assert instance.evaluate({0: 1}).sense == Sense.Maximize
    #[getter]
    pub fn sense(&self) -> Sense {
        self.inner.sense().into()
    }

    /// Objective of the Active Formulation; see {class}`~ommx.Instance`.
    ///
    /// # Postconditions
    ///
    /// Assignment replaces the active objective and rebases subsequent output evaluation onto it.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> assert instance.objective.evaluate({0: 1}) == -1.0
    /// >>> instance.objective = 2 * x
    /// >>> solution = instance.evaluate({0: 1})
    /// >>> assert instance.sense == Sense.Minimize
    /// >>> assert (solution.sense, solution.objective) == (Sense.Minimize, 2.0)
    #[getter]
    pub fn objective(&self) -> Function {
        Function(self.inner.objective().clone())
    }

    /// Set the objective, rejecting undefined, fixed, or dependent variable
    /// references with {class}`ValueError`. Failure preserves both the current
    /// objective and output objective.
    #[setter]
    pub fn set_objective(&mut self, objective: Function) -> OmmxPyResult<()> {
        self.inner.set_objective(objective.0)?;
        Ok(())
    }

    /// Read-only output objective used by {meth}`~ommx.Instance.evaluate` and
    /// {meth}`~ommx.Instance.evaluate_samples`, if one has been captured.
    ///
    /// A newly constructed Instance has no output objective; evaluation uses
    /// its active {attr}`~ommx.Instance.objective` and {attr}`~ommx.Instance.sense`.
    /// Transformations can capture a separate objective and sense for reporting.
    /// See {meth}`~ommx.Instance.convert_active_objective` for a complete example
    /// contrasting solver-facing and reported values. Capturing an output
    /// objective does not itself prove feasibility or optimality.
    ///
    /// # Postconditions
    ///
    /// Absence and an explicit output objective equal to the active pair remain distinct.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.output_objective is None
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> output = instance.output_objective
    /// >>> assert output is not None
    /// >>> assert output.sense == Sense.Maximize
    /// >>> assert output.function.evaluate({0: 1}) == 3.0
    /// >>> assert output.preserves_optimality
    /// >>> assert instance.convert_active_objective(Sense.Maximize)
    /// >>> output = instance.output_objective
    /// >>> assert output is not None
    /// >>> assert output.sense == instance.sense
    /// >>> assert output.function.almost_equal(instance.objective)
    #[getter]
    pub fn output_objective(&self) -> Option<OutputObjective> {
        self.inner.output_objective().cloned().map(Into::into)
    }

    /// Get all unique decision variable names in this instance
    #[getter]
    pub fn decision_variable_names(&self) -> BTreeSet<String> {
        self.inner.decision_variable_names()
    }

    /// Create an ID-keyed {class}`~ommx.State` from values grouped by name and subscripts.
    ///
    /// >>> from ommx import ConstraintKind, Instance, NamedState
    /// >>> instance = Instance.minimize()
    /// >>> x = instance.new_binary("x", subscripts=[0])
    /// >>> values: NamedState = {"x": {(0,): 1.0}}
    /// >>> state = instance.state_from_named_values(values)
    /// >>> state.entries == {x.id: 1.0}
    /// True
    ///
    /// Use tuple keys: `()` for scalars, `(i,)` for one-dimensional variables,
    /// and `(i, j)` for two-dimensional variables. This also accepts the output
    /// of {meth}`~ommx.Solution.extract_all_decision_variables`, resolving IDs
    /// against this instance even when the source solution used different IDs.
    ///
    /// Partial states and empty mappings are accepted. Omitted variables are
    /// not filled or inferred. Conversion does not validate values against
    /// kind, bounds, fixed values, or dependencies, or require finite values;
    /// use {meth}`~ommx.Instance.evaluate` for validation.
    ///
    /// Only names and subscripts identify variables; parameters and descriptions
    /// are ignored. Unnamed variables cannot be addressed. Raises `KeyError`
    /// for an unknown name/subscript pair and `ValueError` when a supplied pair
    /// matches multiple variables. In that case, use an ID-keyed state to
    /// distinguish them. Ambiguous labels not supplied are allowed.
    /// Input keys that repeat after string or integer normalization also raise
    /// `ValueError` instead of overwriting earlier values.
    /// Neither this instance nor the input mapping is modified.
    ///
    /// **Reuse a candidate after rebuilding a model**
    ///
    /// A rebuilt model can assign different IDs to the same labeled variables.
    /// Extract labels from the source result, then resolve them against the
    /// target. The source candidate is feasible here, but the target tightens
    /// the bound of ``y`` from 3 to 1:
    ///
    /// >>> from ommx import ConstraintKind, Instance
    /// >>> source = Instance.maximize()
    /// >>> x = [source.new_binary("x", subscripts=[i]) for i in range(2)]
    /// >>> y = source.new_integer("y", lower=0, upper=3)
    /// >>> source.objective = 3 * x[0] + 5 * x[1] + y
    /// >>> _ = source.add_constraint(x[0] + x[1] <= 1)
    /// >>> solution = source.evaluate({x[0].id: 1, x[1].id: 0, y.id: 2})
    /// >>> assert solution.feasible
    /// >>> named_values = solution.extract_all_decision_variables()
    /// >>> target = Instance.maximize()
    /// >>> target_y = target.new_integer("y", lower=0, upper=1)
    /// >>> target_x1 = target.new_binary("x", subscripts=[1])
    /// >>> target_x0 = target.new_binary("x", subscripts=[0])
    /// >>> target.objective = 3 * target_x0 + 5 * target_x1 + target_y
    /// >>> _ = target.add_constraint(target_x0 + target_x1 <= 1)
    /// >>> state = target.state_from_named_values(named_values)
    /// >>> assert state.entries == {target_x0.id: 1.0, target_x1.id: 0.0, target_y.id: 2.0}
    /// >>> assert not target.evaluate(state).feasible
    ///
    /// Matching labels transfers the values; it does not establish feasibility
    /// for the new problem. Unnamed variables and other values omitted from the
    /// extraction are not transferred. If the state is to be used as a solver's
    /// initial candidate, also consult that adapter's ``initial_state`` contract.
    fn state_from_named_values(&self, values: NamedStateInput) -> OmmxPyResult<State> {
        Ok(State(self.inner.state_from_named_values(&values.0)?))
    }

    /// Get all unique named function names in this instance
    #[getter]
    pub fn named_function_names(&self) -> BTreeSet<String> {
        self.inner.named_function_names()
    }

    /// List of all decision variables in the instance sorted by their IDs.
    ///
    /// Returns a list of {class}`~ommx.AttachedDecisionVariable` write-through
    /// handles. Each handle reads its kind / bound / label live from this
    /// instance's SoA store and writes label updates back through to it.
    /// Handles also participate in arithmetic to build expressions
    /// (`x + y`, `2 * x` etc.) — only their id is consumed for that, no host
    /// borrow is taken. Call
    /// {meth}`~ommx.AttachedDecisionVariable.detach` if you need an
    /// independent {class}`~ommx.DecisionVariable` snapshot.
    #[getter]
    pub fn decision_variables(slf: Bound<'_, Self>) -> Vec<crate::AttachedDecisionVariable> {
        let py = slf.py();
        let ids: Vec<VariableID> = slf
            .borrow()
            .inner
            .decision_variables()
            .keys()
            .copied()
            .collect();
        let py_instance: Py<Self> = slf.unbind();
        ids.into_iter()
            .map(|id| crate::AttachedDecisionVariable::from_instance(py_instance.clone_ref(py), id))
            .collect()
    }

    /// Add a decision variable to this instance.
    ///
    /// Drains the wrapper's modeling-label snapshot into this instance's SoA
    /// store and returns an {class}`~ommx.AttachedDecisionVariable`
    /// bound to the variable's id — a write-through handle for further
    /// label updates. The original wrapper is not modified.
    ///
    /// Raises {class}`ValueError` if the variable's id collides with an
    /// existing decision variable. Substituted variables retain their ids and
    /// therefore also count as existing decision variables.
    pub fn add_decision_variable(
        slf: Bound<'_, Self>,
        variable: DecisionVariable,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let id = {
            let mut inst = slf.borrow_mut();
            inst.inner
                .add_decision_variable(variable.0, variable.1, variable.2)?
        };
        Ok(crate::AttachedDecisionVariable::from_instance(
            slf.unbind(),
            id,
        ))
    }

    /// Create and add a binary decision variable with an automatically assigned ID.
    ///
    /// Returns an {class}`~ommx.AttachedDecisionVariable` that can be used
    /// directly in expressions. The numeric ID remains available through its
    /// {attr}`~ommx.AttachedDecisionVariable.id` property.
    ///
    /// **Args:**
    /// - `name`: Optional human-readable modeling name. Names need not be unique.
    /// - `subscripts`: Optional integer indices from the source model.
    /// - `parameters`: Optional string-valued indices from the source model.
    /// - `description`: Optional human-readable description.
    ///
    /// Raises {class}`ValueError` if the maximum decision-variable ID is
    /// `2**64 - 1` and no larger automatic ID can be assigned. On failure, no
    /// variable or modeling label is added to the instance.
    #[pyo3(signature = (name=None, *, subscripts=Vec::new(), parameters=StringMapping::default(), description=None))]
    fn new_binary(
        slf: Bound<'_, Self>,
        name: Option<String>,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let label = Self::decision_variable_label(name, subscripts, parameters, description);
        let id = {
            slf.borrow_mut().inner.new_binary(
                ommx::Bound::of_binary(),
                label,
                None,
                ommx::ATol::default(),
            )?
        };
        Ok(Self::attach_decision_variable(slf, id))
    }

    /// Create and add an integer decision variable with an automatically assigned ID.
    ///
    /// The bounds default to `(-inf, inf)`. Each finite side is normalized to
    /// the least or greatest integer value that satisfies the original bound
    /// under `atol`; an infinite side remains unbounded. Bound membership uses
    /// the same inequality-residual tolerance semantics as constraint
    /// feasibility. Returns an
    /// {class}`~ommx.AttachedDecisionVariable` that can be used directly in
    /// expressions.
    ///
    /// **Args:**
    /// - `name`: Optional human-readable modeling name. Names need not be unique.
    /// - `lower`: Lower bound of the variable.
    /// - `upper`: Upper bound of the variable.
    /// - `subscripts`: Optional integer indices from the source model.
    /// - `parameters`: Optional string-valued indices from the source model.
    /// - `description`: Optional human-readable description.
    /// - `atol`: Absolute tolerance for integer-bound normalization. If
    ///   omitted, the current default returned by
    ///   {func}`~ommx.get_default_atol` is used.
    ///
    /// Raises {class}`ValueError` if the bounds are invalid or normalization
    /// yields no integer value, or if no larger automatic ID can be assigned.
    /// On failure, no variable or modeling label is added to the instance.
    #[pyo3(signature = (name=None, *, lower=f64::NEG_INFINITY, upper=f64::INFINITY, subscripts=Vec::new(), parameters=StringMapping::default(), description=None, atol=None))]
    fn new_integer(
        slf: Bound<'_, Self>,
        name: Option<String>,
        lower: f64,
        upper: f64,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
        atol: Option<f64>,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let bound = ommx::Bound::new(lower, upper)?;
        let label = Self::decision_variable_label(name, subscripts, parameters, description);
        let atol = Self::atol_or_default(atol)?;
        let id = {
            slf.borrow_mut()
                .inner
                .new_integer(bound, label, None, atol)?
        };
        Ok(Self::attach_decision_variable(slf, id))
    }

    /// Create and add a continuous decision variable with an automatically assigned ID.
    ///
    /// The bounds default to `(-inf, inf)`. Returns an
    /// {class}`~ommx.AttachedDecisionVariable` that can be used directly in
    /// expressions.
    ///
    /// **Args:**
    /// - `name`: Optional human-readable modeling name. Names need not be unique.
    /// - `lower`: Lower bound of the variable.
    /// - `upper`: Upper bound of the variable.
    /// - `subscripts`: Optional integer indices from the source model.
    /// - `parameters`: Optional string-valued indices from the source model.
    /// - `description`: Optional human-readable description.
    ///
    /// Raises {class}`ValueError` if the bounds are invalid or if no larger
    /// automatic ID can be assigned. On failure, no variable or modeling label
    /// is added to the instance.
    #[pyo3(signature = (name=None, *, lower=f64::NEG_INFINITY, upper=f64::INFINITY, subscripts=Vec::new(), parameters=StringMapping::default(), description=None))]
    fn new_continuous(
        slf: Bound<'_, Self>,
        name: Option<String>,
        lower: f64,
        upper: f64,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let bound = ommx::Bound::new(lower, upper)?;
        let label = Self::decision_variable_label(name, subscripts, parameters, description);
        let id = {
            slf.borrow_mut()
                .inner
                .new_continuous(bound, label, None, ommx::ATol::default())?
        };
        Ok(Self::attach_decision_variable(slf, id))
    }

    /// Create and add a semi-integer decision variable with an automatically assigned ID.
    ///
    /// The bounds default to `(-inf, inf)`. Each finite side is normalized under
    /// `atol` using the same residual-feasibility rule as
    /// {meth}`~ommx.Instance.new_integer`, while an infinite side remains
    /// unbounded. Unlike an integer variable, if the bound contains no integer,
    /// its normalized bound becomes `[0, 0]`, preserving the zero alternative
    /// in the semi-integer domain. Returns an
    /// {class}`~ommx.AttachedDecisionVariable` that can be used directly in
    /// expressions.
    ///
    /// **Args:**
    /// - `name`: Optional human-readable modeling name. Names need not be unique.
    /// - `lower`: Lower bound of the variable.
    /// - `upper`: Upper bound of the variable.
    /// - `subscripts`: Optional integer indices from the source model.
    /// - `parameters`: Optional string-valued indices from the source model.
    /// - `description`: Optional human-readable description.
    /// - `atol`: Absolute tolerance for integer-bound normalization. If
    ///   omitted, the current default returned by
    ///   {func}`~ommx.get_default_atol` is used.
    ///
    /// Raises {class}`ValueError` if the bounds are invalid or if no larger
    /// automatic ID can be assigned. On failure, no variable or modeling label
    /// is added to the instance.
    #[pyo3(signature = (name=None, *, lower=f64::NEG_INFINITY, upper=f64::INFINITY, subscripts=Vec::new(), parameters=StringMapping::default(), description=None, atol=None))]
    fn new_semi_integer(
        slf: Bound<'_, Self>,
        name: Option<String>,
        lower: f64,
        upper: f64,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
        atol: Option<f64>,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let bound = ommx::Bound::new(lower, upper)?;
        let label = Self::decision_variable_label(name, subscripts, parameters, description);
        let atol = Self::atol_or_default(atol)?;
        let id = {
            slf.borrow_mut()
                .inner
                .new_semi_integer(bound, label, None, atol)?
        };
        Ok(Self::attach_decision_variable(slf, id))
    }

    /// Create and add a semi-continuous decision variable with an automatically assigned ID.
    ///
    /// The bounds default to `(-inf, inf)`. Returns an
    /// {class}`~ommx.AttachedDecisionVariable` that can be used directly in
    /// expressions.
    ///
    /// **Args:**
    /// - `name`: Optional human-readable modeling name. Names need not be unique.
    /// - `lower`: Lower bound of the variable.
    /// - `upper`: Upper bound of the variable.
    /// - `subscripts`: Optional integer indices from the source model.
    /// - `parameters`: Optional string-valued indices from the source model.
    /// - `description`: Optional human-readable description.
    ///
    /// Raises {class}`ValueError` if the bounds are invalid or if no larger
    /// automatic ID can be assigned. On failure, no variable or modeling label
    /// is added to the instance.
    #[pyo3(signature = (name=None, *, lower=f64::NEG_INFINITY, upper=f64::INFINITY, subscripts=Vec::new(), parameters=StringMapping::default(), description=None))]
    fn new_semi_continuous(
        slf: Bound<'_, Self>,
        name: Option<String>,
        lower: f64,
        upper: f64,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let bound = ommx::Bound::new(lower, upper)?;
        let label = Self::decision_variable_label(name, subscripts, parameters, description);
        let id = {
            slf.borrow_mut()
                .inner
                .new_semi_continuous(bound, label, None, ommx::ATol::default())?
        };
        Ok(Self::attach_decision_variable(slf, id))
    }

    /// Create and add a finite-domain decision variable with an automatically assigned ID.
    ///
    /// `values` is the exact feasible set, rather than a discretization of an
    /// interval. Values must be non-empty, finite, and unique; OMMX stores them
    /// in ascending order.
    ///
    /// **Args:**
    /// - `values`: Exact feasible values of the variable.
    /// - `name`: Optional human-readable modeling name. Names need not be unique.
    /// - `subscripts`: Optional integer indices from the source model.
    /// - `parameters`: Optional string-valued indices from the source model.
    /// - `description`: Optional human-readable description.
    ///
    /// Raises {class}`ValueError` if `values` does not define a valid finite
    /// domain or if no larger automatic ID can be assigned.
    #[pyo3(signature = (values, name=None, *, subscripts=Vec::new(), parameters=StringMapping::default(), description=None))]
    fn new_finite_domain(
        slf: Bound<'_, Self>,
        values: Vec<f64>,
        name: Option<String>,
        subscripts: Vec<i64>,
        parameters: StringMapping,
        description: Option<String>,
    ) -> OmmxPyResult<crate::AttachedDecisionVariable> {
        let label = Self::decision_variable_label(name, subscripts, parameters, description);
        let id = {
            slf.borrow_mut()
                .inner
                .new_finite_domain(values, label, None, ommx::ATol::default())?
        };
        Ok(Self::attach_decision_variable(slf, id))
    }

    /// Return an {class}`~ommx.AttachedDecisionVariable` bound to the
    /// given id — a write-through handle whose label setters update
    /// this instance's SoA store. The handle also participates in
    /// arithmetic via `ToFunction` (only its id is consumed). Call
    /// {meth}`~ommx.AttachedDecisionVariable.detach` to obtain an
    /// independent {class}`~ommx.DecisionVariable` snapshot.
    ///
    /// Raises {class}`KeyError` if no variable with `variable_id` exists.
    pub fn attached_decision_variable(
        slf: Bound<'_, Self>,
        variable_id: u64,
    ) -> PyResult<crate::AttachedDecisionVariable> {
        let id = VariableID::from(variable_id);
        if !slf.borrow().inner.decision_variables().contains_key(&id) {
            return Err(PyKeyError::new_err(format!(
                "Decision variable with ID {variable_id} not found"
            )));
        }
        Ok(crate::AttachedDecisionVariable::from_instance(
            slf.unbind(),
            id,
        ))
    }

    /// Extract active constraints of every family by name, keyed by subscript tuples.
    ///
    /// Values are attached handles, just as in `active_constraints`: edits update this
    /// model. The returned dictionary snapshots the matching keys; it does not
    /// track later label or membership changes. Inactive constraints are excluded.
    /// Parameters and descriptions do not participate in matching.
    ///
    /// Raises KeyError if no active constraint has this name, and ValueError if
    /// matching constraints share subscripts, including across different families.
    /// Use typed-ID lookup in `constraints` to distinguish ambiguous labels.
    fn extract_active_constraints(
        slf: Bound<'_, Self>,
        name: &str,
    ) -> PyResult<
        crate::subscript_map::SubscriptMap<
            crate::constraint_collection::ActiveConstraintCollectionValue,
        >,
    > {
        let py = slf.py();
        Self::active_constraints(slf).extract_by_name(py, name)
    }

    /// Live lookup of every retained constraint, including active and inactive rows.
    ///
    /// IDs determine the constraint family, not its role. Active rows are
    /// attached handles; inactive rows are independent snapshots. Inspect the
    /// returned row's role, or use active_constraints for attached rows.
    #[getter]
    pub fn constraints(slf: Bound<'_, Self>) -> crate::constraint_collection::ConstraintCollection {
        crate::constraint_collection::ConstraintCollection::new(crate::ConstraintHost::Instance(
            slf.unbind(),
        ))
    }

    /// Live mapping of active constraints, with attached rows for each family.
    #[getter]
    pub fn active_constraints(
        slf: Bound<'_, Self>,
    ) -> crate::constraint_collection::ActiveConstraintCollection {
        crate::constraint_collection::ActiveConstraintCollection::new(
            crate::ConstraintHost::Instance(slf.unbind()),
        )
    }

    /// Add a regular constraint to this instance.
    ///
    /// Picks an unused {class}`~ommx.ConstraintID`, drains the wrapper's
    /// context snapshot into this instance's SoA store, and returns an
    /// {class}`~ommx.AttachedConstraint` bound to the new id. The input
    /// {class}`~ommx.Constraint` is not mutated; subsequent writes that
    /// should land in the instance must go through the returned handle.
    /// When modeling-label fields are provided, they replace the corresponding
    /// fields stored on the inserted constraint without modifying the input
    /// snapshot. Omitted fields preserve the snapshot's existing values.
    ///
    /// **Args:**
    /// - `constraint`: Constraint to add
    /// - `name`: Optional modeling name for the inserted constraint
    /// - `subscripts`: Optional integer indices for the inserted constraint
    /// - `parameters`: Optional string-valued indices for the inserted constraint
    /// - `description`: Optional description for the inserted constraint
    ///
    /// Raises {class}`ValueError` if the constraint references an undefined
    /// decision variable, a fixed variable, or a substitution-dependency key.
    /// Declare missing variables or substitute fixed values and dependency
    /// expressions before retrying. Failure leaves this instance unchanged.
    #[pyo3(signature = (constraint, name=None, *, subscripts=None, parameters=None, description=None))]
    pub fn add_constraint(
        slf: Bound<'_, Self>,
        mut constraint: Constraint,
        name: Option<String>,
        subscripts: Option<Vec<i64>>,
        parameters: Option<HashMap<String, String>>,
        description: Option<String>,
    ) -> OmmxPyResult<crate::AttachedConstraint> {
        if let Some(name) = name {
            constraint.1.label.name = Some(name);
        }
        if let Some(subscripts) = subscripts {
            constraint.1.label.subscripts = subscripts;
        }
        if let Some(parameters) = parameters {
            constraint.1.label.parameters = parameters.into_iter().collect();
        }
        if let Some(description) = description {
            constraint.1.label.description = Some(description);
        }
        let id = {
            let mut inst = slf.borrow_mut();
            inst.inner.add_constraint(constraint.0, constraint.1)?
        };
        Ok(crate::AttachedConstraint::from_instance(slf.unbind(), id))
    }

    /// Add an indicator constraint to this instance.
    ///
    /// Picks an unused {class}`~ommx.IndicatorConstraintID`, drains the
    /// wrapper's context snapshot into this instance's SoA store, and
    /// returns an {class}`~ommx.AttachedIndicatorConstraint` bound to the
    /// new id.
    ///
    /// Raises {class}`ValueError` if the constraint references an undefined
    /// decision variable, a fixed variable, or a substitution-dependency key.
    /// Failure leaves this instance unchanged.
    pub fn add_indicator_constraint(
        slf: Bound<'_, Self>,
        constraint: crate::IndicatorConstraint,
    ) -> OmmxPyResult<crate::AttachedIndicatorConstraint> {
        let id = {
            let mut inst = slf.borrow_mut();
            inst.inner
                .add_indicator_constraint(constraint.0, constraint.1)?
        };
        Ok(crate::AttachedIndicatorConstraint::from_instance(
            slf.unbind(),
            id,
        ))
    }

    /// Add a one-hot constraint to this instance.
    ///
    /// Raises {class}`ValueError` for undefined, fixed, or dependent variable
    /// references. Failure leaves this instance unchanged.
    pub fn add_one_hot_constraint(
        slf: Bound<'_, Self>,
        constraint: crate::OneHotConstraint,
    ) -> OmmxPyResult<crate::AttachedOneHotConstraint> {
        let id = {
            let mut inst = slf.borrow_mut();
            inst.inner
                .add_one_hot_constraint(constraint.0, constraint.1)?
        };
        Ok(crate::AttachedOneHotConstraint::from_instance(
            slf.unbind(),
            id,
        ))
    }

    /// Add a SOS1 constraint to this instance.
    ///
    /// Raises {class}`ValueError` for undefined, fixed, or dependent variable
    /// references. Failure leaves this instance unchanged.
    pub fn add_sos1_constraint(
        slf: Bound<'_, Self>,
        constraint: crate::Sos1Constraint,
    ) -> OmmxPyResult<crate::AttachedSos1Constraint> {
        let id = {
            let mut inst = slf.borrow_mut();
            inst.inner.add_sos1_constraint(constraint.0, constraint.1)?
        };
        Ok(crate::AttachedSos1Constraint::from_instance(
            slf.unbind(),
            id,
        ))
    }

    /// All active constraint families, including {attr}`~ommx.ConstraintKind.Regular`.
    /// Inactive constraints are excluded. This is independent of adapter support.
    #[getter]
    pub fn active_constraint_kinds(&self) -> std::collections::HashSet<crate::ConstraintKind> {
        self.inner
            .active_constraint_kinds()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// The kinds of active special constraints this instance currently uses.
    ///
    /// Returns the set of {class}`~ommx.ConstraintKind` values corresponding
    /// to non-empty active special constraint collections. An
    /// empty set means the instance has no active special constraints.
    #[getter]
    pub fn active_special_constraint_kinds(
        &self,
    ) -> std::collections::HashSet<crate::ConstraintKind> {
        self.inner
            .active_special_constraint_kinds()
            .into_iter()
            .map(|kind| kind.into())
            .collect()
    }

    #[doc = include_str!("docstrings/ommx/Instance.lower_special_constraints.md")]
    #[pyo3(signature = (kinds_to_lower, *, atol=None))]
    fn lower_special_constraints(
        &mut self,
        py: Python<'_>,
        kinds_to_lower: ConstraintSetInput<crate::ConstraintKind>,
        atol: Option<f64>,
    ) -> OmmxPyResult<std::collections::HashSet<crate::ConstraintKind>> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let rust_kinds_to_lower: ommx::ConstraintKinds =
            kinds_to_lower.into_iter().map(|kind| kind.into()).collect();
        let lowered = self
            .inner
            .lower_special_constraints(&rust_kinds_to_lower, atol)?;
        Ok(lowered.into_iter().map(|kind| kind.into()).collect())
    }

    #[doc = include_str!("docstrings/ommx/Instance.inactive_constraints.md")]
    #[getter]
    pub fn inactive_constraints(
        slf: Bound<'_, Self>,
    ) -> crate::constraint_collection::InactiveConstraintCollection {
        crate::constraint_collection::InactiveConstraintCollection::new(
            crate::ConstraintHost::Instance(slf.unbind()),
        )
    }

    /// List of all named functions in the instance sorted by their IDs.
    #[getter]
    pub fn named_functions(&self) -> Vec<NamedFunction> {
        let labels = self.inner.named_function_labels();
        self.inner
            .named_functions()
            .iter()
            .map(|(id, named_function)| {
                NamedFunction(*id, named_function.clone(), labels.collect_for(*id))
            })
            .collect()
    }

    #[getter]
    pub fn description(&self) -> Option<InstanceDescription> {
        self.inner.description.clone().map(InstanceDescription)
    }

    /// Decision variables and their domains in the current Active Formulation.
    ///
    /// This property implements the Active Formulation contract of
    /// {class}`~ommx.Instance`: it contains exactly the variables referenced by
    /// that formulation, with IDs matching {meth}`~ommx.Instance.required_ids`.
    ///
    /// This list contains the variables referenced by the objective or by an
    /// active regular, Indicator, OneHot, or SOS1 constraint. Variables
    /// referenced only by the output objective, named functions, inactive
    /// constraints, or the right-hand side of a decision-variable dependency
    /// are excluded. Fixed, dependent, and irrelevant variables are also
    /// excluded; {meth}`~ommx.Instance.evaluate` and
    /// {meth}`~ommx.Instance.evaluate_samples` populate their output values from
    /// stored values, dependencies, or defaults respectively.
    /// See {meth}`~ommx.Instance.populate_state` for the complete reconstruction
    /// and default rules and examples of retained versus active variables.
    #[getter]
    pub fn active_decision_variables(&self) -> Vec<DecisionVariable> {
        let labels = self.inner.variable_labels();
        self.inner
            .active_decision_variables()
            .iter()
            .map(|(id, &var)| {
                DecisionVariable::from_parts(*id, var.clone(), labels.collect_for(*id))
            })
            .collect()
    }

    /// Serialize for compatibility with older OMMX SDKs using the v1 wire format.
    ///
    /// Use `to_v2_bytes()` for new storage and exchange with v3 or later SDKs.
    /// This compatibility format can export only data representable in v1;
    /// v3 features such as native Indicator constraints cannot be serialized.
    ///
    /// # Errors
    ///
    /// Raises `RuntimeError` if an output objective or any Indicator, OneHot,
    /// or SOS1 constraint is present, including inactive constraints, or if any
    /// inactive constraint skips feasibility checks. Use
    /// `to_v2_bytes()` to preserve these features.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> assert instance.convert_active_objective(Sense.Maximize)
    /// >>> try:
    /// ...     instance.to_v1_bytes()
    /// ... except RuntimeError:
    /// ...     pass
    /// ... else:
    /// ...     raise AssertionError("v1 serialization accepted an output objective")
    pub fn to_v1_bytes<'py>(&self, py: Python<'py>) -> OmmxPyResult<Bound<'py, PyBytes>> {
        let _guard = crate::TRACING.attach_parent_context(py);
        Ok(PyBytes::new(py, &self.inner.to_v1_bytes()?))
    }

    /// Serialize in the v2 wire format for storage and exchange with v3 or later SDKs.
    ///
    /// # Postconditions
    ///
    /// A v2 round-trip preserves both active and output objective semantics.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> restored = Instance.from_v2_bytes(instance.to_v2_bytes())
    /// >>> assert restored.sense == Sense.Minimize
    /// >>> assert restored.objective.evaluate({0: 1}) == -3.0
    /// >>> solution = restored.evaluate({0: 1})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 3.0)
    pub fn to_v2_bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        let _guard = crate::TRACING.attach_parent_context(py);
        PyBytes::new(py, &self.inner.to_v2_bytes())
    }

    pub fn __str__(&self) -> String {
        self.inner.format_summary()
    }

    pub fn __repr__(&self) -> String {
        self.inner.format_summary()
    }

    /// Format a function using this instance's decision-variable labels.
    ///
    /// The plain {func}`repr` / {class}`str` representation of {class}`~ommx.Function`
    /// remains context-free and renders raw ``x<id>`` symbols such as ``x1``.
    /// This method resolves names and subscripts from this instance without
    /// changing the expression or its value.
    ///
    /// >>> from ommx import ConstraintKind, Instance
    /// >>> instance = Instance.minimize()
    /// >>> x0 = instance.new_binary("x", subscripts=[0])
    /// >>> x1 = instance.new_binary("x", subscripts=[1])
    /// >>> instance.objective = x0 + 2 * x1
    /// >>> assert instance.format_function(instance.objective) == "x[0] + 2*x[1]"
    ///
    /// Every ID referenced by ``function`` must exist in this instance. IDs are
    /// checked before truncation, even if an unknown ID would be outside the
    /// preview. An expression does not remember the model its variables came
    /// from: using another instance resolves the same numeric IDs in that
    /// instance, not matching names across models.
    ///
    /// ``max_terms`` limits complete stored terms and ``max_chars`` limits
    /// Unicode characters; both default to ``None`` for no limit. Explicit
    /// limits can produce incomplete text. Use
    /// {meth}`~ommx.Instance.display_function` when truncation metadata or a
    /// Notebook presentation is needed. The corresponding
    /// {meth}`~ommx.ParametricInstance.format_function` also resolves parameters.
    #[pyo3(signature = (function, max_terms=None, max_chars=None))]
    pub fn format_function(
        &self,
        function: Function,
        max_terms: Option<usize>,
        max_chars: Option<usize>,
    ) -> OmmxPyResult<String> {
        let opts = ommx::FunctionFormatOptions {
            max_terms,
            max_chars,
        };
        if opts == ommx::FunctionFormatOptions::default() {
            Ok(self.inner.format_function(&function.0)?)
        } else {
            Ok(self.inner.format_function_with(&function.0, opts)?.text)
        }
    }

    /// Build a bounded notebook display object for a function in this instance's context.
    ///
    /// By default this returns a preview capped at 100 complete terms and
    /// 20,000 characters. Pass ``None`` to disable either limit. Use
    /// {meth}`~ommx.Instance.format_function` for an unbounded plain text string.
    /// ID resolution and validation are the same as for that method.
    ///
    /// The returned {class}`~ommx.display.FunctionDisplay` renders itself in a
    /// Notebook. Its ``text`` is the formatted preview; ``truncated``,
    /// ``omitted_terms``, and ``truncated_by_chars`` distinguish a preview from
    /// the complete expression. A character limit can cut through a term, so
    /// ``written_terms`` counts only terms written completely.
    ///
    /// >>> from ommx import ConstraintKind, Instance
    /// >>> instance = Instance.minimize()
    /// >>> x = [instance.new_binary("x", subscripts=[i]) for i in range(3)]
    /// >>> preview = instance.display_function(sum(x), max_terms=2)
    /// >>> assert preview.text == "x[0] + x[1]"
    /// >>> assert preview.truncated
    /// >>> assert (preview.total_terms, preview.written_terms, preview.omitted_terms) == (3, 2, 1)
    /// >>> complete = instance.display_function(sum(x), max_terms=None, max_chars=None)
    /// >>> assert not complete.truncated
    #[pyo3(signature = (function, max_terms=Some(100), max_chars=Some(20000)))]
    pub fn display_function(
        &self,
        function: Function,
        max_terms: Option<usize>,
        max_chars: Option<usize>,
    ) -> OmmxPyResult<crate::display::FunctionDisplay> {
        let formatted = self.inner.format_function_with(
            &function.0,
            ommx::FunctionFormatOptions {
                max_terms,
                max_chars,
            },
        )?;
        Ok(crate::display::FunctionDisplay::new(formatted))
    }

    /// Get the decision variable IDs required by the active formulation.
    ///
    /// # Postconditions
    ///
    /// IDs referenced only by preserved output semantics are not required solver inputs.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> fixed = instance.partial_evaluate({0: 1})
    /// >>> assert fixed.required_ids() == set()
    /// >>> assert fixed.evaluate({}).objective == 1.0
    pub fn required_ids(&self) -> BTreeSet<u64> {
        self.inner
            .required_ids()
            .into_iter()
            .map(|id| id.into_inner())
            .collect()
    }

    /// Return the active objective in QUBO format without preparing the instance.
    ///
    /// Returns ``(Q, offset)``, where ``Q`` is a ``dict[tuple[int, int], float]``
    /// keyed by decision-variable IDs. For binary values, the formatted energy is
    /// ``offset + sum(c * state[i] * state[j] for (i, j), c in Q.items())``.
    /// Keys satisfy ``i <= j``; linear terms use ``(i, i)`` and each off-diagonal
    /// term occurs once, with no factor of two. The constant is returned separately.
    /// Missing keys have coefficient zero; unused variables need not appear.
    ///
    /// # Applicability and errors
    ///
    /// Raises ``RuntimeError`` unless all of the following hold:
    ///
    /// - The active sense is {attr}`~ommx.Sense.Minimize`.
    /// - There are no active regular, Indicator, OneHot, or SOS1 constraints.
    ///   Inactive constraints do not prevent formatting and are not exported.
    /// - Every variable referenced by the active objective has Binary kind.
    ///   Other variables retained by the instance do not prevent formatting.
    /// - The active objective is stored as an expanded polynomial. Composed
    ///   expressions, including an unexpanded {meth}`~ommx.Function.powi`, are
    ///   rejected even if mathematically polynomial.
    /// - Each nonzero nonconstant term has
    ///   at most two distinct variable IDs after applying the binary identity
    ///   ``x**n = x`` for positive integer powers. Terms with the same resulting
    ///   pair are summed. A term with three distinct IDs is rejected;
    ///   terms are not reduced using auxiliary variables.
    ///
    /// This method does not mutate the instance, encode variables, add penalties,
    /// or change the sense. Use {meth}`~ommx.Instance.prepare` or
    /// {meth}`~ommx.Instance.to_qubo` when preparation is needed.
    /// {meth}`~ommx.InstanceClass.qubo` checks the stored polynomial degree
    /// (at most two), without this formatter's binary-power reduction.
    /// For example, an expanded ``x * x * x`` for Binary ``x`` can be
    /// formatted here even though it is outside that class. Membership checking,
    /// preparation, and coefficient formatting are separate operations.
    ///
    /// # Numerical behavior
    ///
    /// Coefficients and the offset use double-precision floating-point arithmetic;
    /// aggregation can round or overflow, and resulting sums are not checked for
    /// finiteness. Coefficients are not rescaled or pruned by magnitude: finite
    /// nonzero coefficients and constant offsets are retained even at or below
    /// ``2**-52`` (approximately ``2.22e-16``). Terms with the same binary key
    /// are summed, and only exact zero entries are omitted. Nonzero results of
    /// that summation are retained regardless of magnitude. Evaluation
    /// tolerances do not affect formatting.
    ///
    /// # Active and output objectives
    ///
    /// The coefficients describe the active objective. They do not carry
    /// {attr}`~ommx.Instance.output_objective`,
    /// inactive constraints, or value-recovery rules. Keep the instance and use
    /// {meth}`~ommx.Instance.evaluate` or {meth}`~ommx.Instance.evaluate_samples`
    /// to interpret candidates with its output semantics. Backend energy can
    /// differ from the objective reported by those methods.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x + 5, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> qubo, offset = instance.as_qubo_format()
    /// >>> assert (qubo, offset) == ({(0, 0): -3.0}, -5.0)
    /// >>> assert instance.objective.evaluate({0: 1}) == -8.0
    /// >>> assert instance.evaluate({0: 1}).objective == 8.0
    pub fn as_qubo_format<'py>(&self, py: Python<'py>) -> OmmxPyResult<(Bound<'py, PyDict>, f64)> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let (qubo, constant) = self.inner.as_qubo_format()?;
        Ok((serde_pyobject::to_pyobject(py, &qubo)?.extract()?, constant))
    }

    /// Return the active objective in HUBO format without preparing the instance.
    ///
    /// Coefficients and the offset use double-precision floating-point arithmetic.
    /// Finite nonzero coefficients and constant offsets are retained regardless
    /// of magnitude, including values at or below ``2**-52``. Terms with the
    /// same binary key are summed, and only exact zero entries are omitted.
    /// Aggregation can round or overflow, and resulting sums are not checked for
    /// finiteness. Coefficients are not rescaled, and evaluation tolerances do
    /// not affect formatting. This method does not mutate the instance.
    ///
    /// # Postconditions
    ///
    /// The returned coefficients represent the active objective rather than preserved output semantics.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x + 5, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> hubo, offset = instance.as_hubo_format()
    /// >>> assert (hubo, offset) == ({(0,): -3.0}, -5.0)
    /// >>> assert instance.objective.evaluate({0: 1}) == -8.0
    /// >>> assert instance.evaluate({0: 1}).objective == 8.0
    pub fn as_hubo_format<'py>(&self, py: Python<'py>) -> OmmxPyResult<(Bound<'py, PyDict>, f64)> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let (hubo, constant) = self.inner.as_hubo_format()?;
        Ok((serde_pyobject::to_pyobject(py, &hubo)?.extract()?, constant))
    }

    /// Convert the instance to a QUBO format.
    ///
    /// # Postconditions
    ///
    /// The driver is equivalent to QUBO Preparation followed by active-objective formatting and preserves the output semantics present on entry.
    ///
    /// Formatting follows the numerical contract of {meth}`~ommx.Instance.as_qubo_format`,
    /// including preservation of nonzero coefficients regardless of magnitude.
    ///
    /// >>> import copy
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, InstanceClass, PreparationPolicy, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Maximize
    /// ... )
    /// >>> explicit = copy.copy(instance)
    /// >>> policy = PreparationPolicy.for_qubo(uniform_penalty_weight=2.0)
    /// >>> _ = explicit.prepare(InstanceClass.qubo(), policy)
    /// >>> expected = explicit.as_qubo_format()
    /// >>> actual = instance.to_qubo(uniform_penalty_weight=2.0)
    /// >>> assert actual == expected
    /// >>> assert InstanceClass.qubo().contains(instance)
    /// >>> assert instance.sense == Sense.Minimize
    /// >>> assert instance.objective.evaluate({0: 0}) == 2.0
    /// >>> solution = instance.evaluate({0: 0})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 0.0)
    ///
    /// # Errors
    ///
    /// Mutually exclusive penalty options raise ``ValueError`` before mutating the instance.
    ///
    /// >>> unchanged = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Maximize
    /// ... )
    /// >>> before = unchanged.to_v2_bytes()
    /// >>> try:
    /// ...     unchanged.to_qubo(uniform_penalty_weight=1.0, penalty_weights={7: 2.0})
    /// ... except ValueError:
    /// ...     pass
    /// ... else:
    /// ...     raise AssertionError("mutually exclusive penalty options were accepted")
    /// >>> assert unchanged.to_v2_bytes() == before
    #[pyo3(signature = (*, uniform_penalty_weight=None, penalty_weights=None, inequality_integer_slack_max_range=31))]
    pub fn to_qubo<'py>(
        &mut self,
        py: Python<'py>,
        uniform_penalty_weight: Option<f64>,
        penalty_weights: Option<HashMap<u64, f64>>,
        inequality_integer_slack_max_range: u64,
    ) -> OmmxPyResult<(Bound<'py, PyDict>, f64)> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let policy = crate::PreparationPolicy::for_qubo(
            uniform_penalty_weight,
            penalty_weights.map(|weights| weights.into_iter().collect()),
            inequality_integer_slack_max_range,
        )?;
        self.prepare(py, &crate::InstanceClass::qubo(), &policy)?;
        self.as_qubo_format(py)
    }

    /// Convert the instance to a HUBO format.
    ///
    /// # Postconditions
    ///
    /// The driver is equivalent to HUBO Preparation followed by active-objective formatting and preserves the output semantics present on entry.
    ///
    /// Formatting follows the numerical contract of {meth}`~ommx.Instance.as_hubo_format`,
    /// including preservation of nonzero coefficients regardless of magnitude.
    ///
    /// >>> import copy
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, InstanceClass, PreparationPolicy, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Maximize
    /// ... )
    /// >>> explicit = copy.copy(instance)
    /// >>> policy = PreparationPolicy.for_hubo(uniform_penalty_weight=2.0)
    /// >>> _ = explicit.prepare(InstanceClass.hubo(), policy)
    /// >>> expected = explicit.as_hubo_format()
    /// >>> actual = instance.to_hubo(uniform_penalty_weight=2.0)
    /// >>> assert actual == expected
    /// >>> assert InstanceClass.hubo().contains(instance)
    /// >>> assert instance.sense == Sense.Minimize
    /// >>> assert instance.objective.evaluate({0: 0}) == 2.0
    /// >>> solution = instance.evaluate({0: 0})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 0.0)
    ///
    /// # Errors
    ///
    /// Mutually exclusive penalty options raise ``ValueError`` before mutating the instance.
    ///
    /// >>> unchanged = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Maximize
    /// ... )
    /// >>> before = unchanged.to_v2_bytes()
    /// >>> try:
    /// ...     unchanged.to_hubo(uniform_penalty_weight=1.0, penalty_weights={7: 2.0})
    /// ... except ValueError:
    /// ...     pass
    /// ... else:
    /// ...     raise AssertionError("mutually exclusive penalty options were accepted")
    /// >>> assert unchanged.to_v2_bytes() == before
    #[pyo3(signature = (*, uniform_penalty_weight=None, penalty_weights=None, inequality_integer_slack_max_range=31))]
    pub fn to_hubo<'py>(
        &mut self,
        py: Python<'py>,
        uniform_penalty_weight: Option<f64>,
        penalty_weights: Option<HashMap<u64, f64>>,
        inequality_integer_slack_max_range: u64,
    ) -> OmmxPyResult<(Bound<'py, PyDict>, f64)> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let policy = crate::PreparationPolicy::for_hubo(
            uniform_penalty_weight,
            penalty_weights.map(|weights| weights.into_iter().collect()),
            inequality_integer_slack_max_range,
        )?;
        self.prepare(py, &crate::InstanceClass::hubo(), &policy)?;
        self.as_hubo_format(py)
    }

    /// Convert this instance into a parameter-free parametric instance.
    ///
    /// # Postconditions
    ///
    /// Materializing the result without parameters preserves both active and output objective semantics.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> restored = instance.as_parametric_instance().with_parameters({})
    /// >>> assert restored.sense == Sense.Minimize
    /// >>> assert restored.objective.evaluate({0: 1}) == -1.0
    /// >>> solution = restored.evaluate({0: 1})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 1.0)
    pub fn as_parametric_instance(&self) -> ParametricInstance {
        ParametricInstance {
            inner: self.inner.clone().into(),
        }
    }

    /// Convert to a parametric unconstrained instance by penalty method.
    ///
    /// Roughly, this converts a constrained problem:
    ///
    /// $$\min_x f(x) \quad \text{s.t.} \quad g_i(x) = 0 \; (\forall i), \quad h_j(x) \leq 0 \; (\forall j)$$
    ///
    /// to an unconstrained problem with parameters:
    ///
    /// $$\min_x f(x) + \sum_i \lambda_i g_i(x)^2 + \sum_j \rho_j h_j(x)^2$$
    ///
    /// where $\lambda_i$ and $\rho_j$ are the penalty weight parameters for each constraint.
    /// If you want to use single weight parameter, use {meth}`~ommx.Instance.uniform_penalty_method` instead.
    ///
    /// The penalized constraints become inactive and remain in the all-state
    /// {attr}`~ommx.ParametricInstance.constraints` mapping. The active formulation
    /// is unconstrained; FEASIBILITY_CHECK rows still participate in feasibility.
    ///
    /// > Note: This method converts inequality constraints $h(x) \leq 0$ to $|h(x)|^2$ not to $\max(0, h(x))^2$.
    /// > This means the penalty is enforced even for $h(x) < 0$ cases, and $h(x) = 0$ is unfairly favored.
    /// > This feature is intended to use with {meth}`~ommx.Instance.add_integer_slack_to_inequality`.
    ///
    /// # Postconditions
    ///
    /// Penalty conversion preserves existing output semantics, or captures the pre-penalty active objective when no output objective exists; materialization evaluates the penalty energy actively and invalidates optimality transport.
    ///
    /// >>> from ommx import ConstraintRole, ConstraintID
    /// >>> from ommx import DecisionVariable, Instance, Optimality, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Minimize
    /// ... )
    /// >>> parametric = instance.penalty_method()
    /// >>> parameters = {parameter.id: 2.0 for parameter in parametric.parameters}
    /// >>> prepared = parametric.with_parameters(parameters)
    /// >>> assert parametric.active_constraints == {}
    /// >>> assert set(parametric.constraints) == {ConstraintID(7)}
    /// >>> assert parametric.constraints[ConstraintID(7)].role == ConstraintRole.FEASIBILITY_CHECK
    /// >>> assert ConstraintID(7) in parametric.inactive_constraints
    /// >>> assert prepared.objective.evaluate({0: 0}) == 2.0
    /// >>> solution = prepared.evaluate({0: 0})
    /// >>> assert (solution.sense, solution.objective, solution.feasible) == (Sense.Minimize, 0.0, False)
    /// >>> assert prepared.map_active_optimality(Optimality.Optimal) == Optimality.Unspecified
    pub fn penalty_method(&self, py: Python<'_>) -> OmmxPyResult<ParametricInstance> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let parametric_instance = self.inner.clone().penalty_method()?;
        Ok(ParametricInstance {
            inner: parametric_instance,
        })
    }

    /// Convert to a parametric unconstrained instance by penalty method with uniform weight.
    ///
    /// Roughly, this converts a constrained problem:
    ///
    /// $$\min_x f(x) \quad \text{s.t.} \quad g_i(x) = 0 \; (\forall i), \quad h_j(x) \leq 0 \; (\forall j)$$
    ///
    /// to an unconstrained problem with a parameter:
    ///
    /// $$\min_x f(x) + \lambda \left( \sum_i g_i(x)^2 + \sum_j h_j(x)^2 \right)$$
    ///
    /// where $\lambda$ is the uniform penalty weight parameter for all constraints.
    ///
    /// The inactive constraints are stored in {attr}`~ommx.ParametricInstance.inactive_constraints`.
    ///
    /// > Note: This method converts inequality constraints $h(x) \leq 0$ to $|h(x)|^2$ not to $\max(0, h(x))^2$.
    /// > This means the penalty is enforced even for $h(x) < 0$ cases, and $h(x) = 0$ is unfairly favored.
    /// > This feature is intended to use with {meth}`~ommx.Instance.add_integer_slack_to_inequality`.
    ///
    /// # Postconditions
    ///
    /// Uniform-penalty conversion preserves existing output semantics, or captures the pre-penalty active objective when no output objective exists; materialization evaluates the penalty energy actively and invalidates optimality transport.
    ///
    /// >>> from ommx import ConstraintRole, ConstraintID
    /// >>> from ommx import DecisionVariable, Instance, Optimality, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Minimize
    /// ... )
    /// >>> parametric = instance.uniform_penalty_method()
    /// >>> parameter_id = parametric.parameters[0].id
    /// >>> prepared = parametric.with_parameters({parameter_id: 2.0})
    /// >>> assert parametric.active_constraints == {}
    /// >>> assert set(parametric.constraints) == {ConstraintID(7)}
    /// >>> assert parametric.constraints[ConstraintID(7)].role == ConstraintRole.FEASIBILITY_CHECK
    /// >>> assert ConstraintID(7) in parametric.inactive_constraints
    /// >>> assert prepared.objective.evaluate({0: 0}) == 2.0
    /// >>> solution = prepared.evaluate({0: 0})
    /// >>> assert (solution.sense, solution.objective, solution.feasible) == (Sense.Minimize, 0.0, False)
    /// >>> assert prepared.map_active_optimality(Optimality.Optimal) == Optimality.Unspecified
    pub fn uniform_penalty_method(&self, py: Python<'_>) -> OmmxPyResult<ParametricInstance> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let parametric_instance = self.inner.clone().uniform_penalty_method()?;
        Ok(ParametricInstance {
            inner: parametric_instance,
        })
    }

    /// Evaluate the given {class}`~ommx.State` into a {class}`~ommx.Solution`.
    ///
    /// Accepts a State or an ID-to-value mapping.
    /// This checks one candidate against this problem's variable domains and
    /// constraints and computes its output objective; it does not search for a
    /// better candidate or prove optimality. An infeasible candidate can still
    /// have an objective value. See {class}`~ommx.Solution` for a complete
    /// example and how to interpret the results.
    /// The {func}`QPLIB example <ommx.qplib.load_solution>` evaluates a
    /// candidate from a file and identifies violated constraints.
    ///
    /// Evaluate a solver's returned candidate with the transformed Instance
    /// used for that solve. Its recorded dependencies, inactive constraints,
    /// and output objective are needed to reconstruct and interpret the result.
    ///
    /// # Postconditions
    ///
    /// Evaluation first applies the canonicalization, population, and consistency
    /// assertion rules documented by {meth}`~ommx.Instance.populate_state`, then
    /// applies preserved output objective semantics to the populated state.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> fixed = instance.partial_evaluate({0: 1})
    /// >>> solution = fixed.evaluate({})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 3.0)
    ///
    /// # Errors
    ///
    /// Evaluation raises ``ValueError`` when an active required ID is missing.
    ///
    /// >>> required = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Minimize
    /// ... )
    /// >>> try:
    /// ...     required.evaluate({})
    /// ... except ValueError as error:
    /// ...     assert "missing required variable IDs" in str(error)
    /// ... else:
    /// ...     raise AssertionError("evaluation accepted a missing active ID")
    #[pyo3(signature = (state, *, atol=None))]
    pub fn evaluate(
        &self,
        py: Python<'_>,
        state: State,
        atol: Option<f64>,
    ) -> OmmxPyResult<Solution> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let solution = self.inner.evaluate(&state.0, atol)?;
        Ok(Solution { inner: solution })
    }

    #[doc = include_str!("docstrings/ommx/Instance.populate_state.md")]
    #[pyo3(signature = (state, *, atol=None))]
    pub fn populate_state(
        &self,
        py: Python<'_>,
        state: State,
        atol: Option<f64>,
    ) -> OmmxPyResult<State> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let state = self.inner.populate_state(state.0, atol)?;
        Ok(State(state))
    }

    #[doc = include_str!("docstrings/ommx/Instance.partial_evaluate.md")]
    #[pyo3(signature = (state, *, atol=None))]
    pub fn partial_evaluate(
        &self,
        py: Python<'_>,
        state: State,
        atol: Option<f64>,
    ) -> OmmxPyResult<Self> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let mut new_inner = self.inner.clone();
        new_inner.partial_evaluate(&state.0, atol)?;
        Ok(Self { inner: new_inner })
    }

    /// Evaluate multiple candidates into a {class}`~ommx.SampleSet`.
    ///
    /// Accepts {class}`~ommx.Samples`, a mapping from sample IDs to states, or
    /// a sequence of states with automatically assigned sample IDs. Each state
    /// maps decision-variable IDs to values. This evaluates supplied candidates;
    /// it does not generate them or establish global optimality. See
    /// {class}`~ommx.SampleSet` for a complete example, summary tables, and
    /// selection of the best feasible candidate obtained.
    ///
    /// Use the transformed Instance associated with the returned candidates,
    /// as for {meth}`~ommx.Instance.evaluate` on a single candidate.
    ///
    /// # Postconditions
    ///
    /// Every sample uses the canonicalization, population, and consistency assertion
    /// rules documented by {meth}`~ommx.Instance.populate_state` before applying
    /// preserved output objective semantics. SampleID membership is preserved.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> fixed = instance.partial_evaluate({0: 1})
    /// >>> sample_set = fixed.evaluate_samples({7: {}})
    /// >>> assert sample_set.sense == Sense.Maximize
    /// >>> assert sample_set.objectives[7] == 3.0
    /// >>> assert sample_set.get(7).state.entries == {0: 1.0}
    #[pyo3(signature = (samples, *, atol=None))]
    pub fn evaluate_samples(
        &self,
        py: Python<'_>,
        samples: Samples,
        atol: Option<f64>,
    ) -> OmmxPyResult<SampleSet> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let inner = self.inner.evaluate_samples(&samples.0, atol)?;
        Ok(SampleSet { inner })
    }

    /// Generate a state for tests and debugging, including solver-adapter tests.
    ///
    /// This method generates random values only for the Active Formulation's
    /// decision variables, as exposed by {attr}`~ommx.Instance.active_decision_variables`.
    /// Generated values are finite and belong to each variable's domain. Semi variables
    /// may be zero outside their stored interval; finite-domain values come from the
    /// enumerated set. Constraint feasibility and successful function evaluation are
    /// not guaranteed, so infeasible instances can also be sampled.
    ///
    /// Infinite intervals use a fixed ``unbounded_sampling_radius`` of 100 around the
    /// point in the bound closest to zero, intersected with the bound. For
    /// example, ``[101, +inf)`` uses ``[101, 201]``, while ``[-50, +inf)`` uses
    /// ``[-50, 100]``. Finite intervals are not restricted by this radius.
    /// Values whose bound residuals overflow are excluded consistently with
    /// domain validation.
    /// At floating-point limits the window may contain just one representable value.
    /// Generation emphasizes test cases such as endpoints: it is not uniform and
    /// the distribution and seeded sequence may change between versions.
    ///
    /// **Args:**
    /// - `rng`: Random number generator to use for generating the state.
    ///
    /// **Returns:**
    /// A randomly generated state that satisfies the variable domains of this instance.
    /// Only contains values for active decision variables.
    ///
    /// # Examples
    ///
    /// Generate random state only for active variables
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Rng, Sense
    /// >>> x = [DecisionVariable.binary(i) for i in range(5)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=x[0] + x[1],
    /// ...     active_constraints={},
    /// ...     sense=Sense.Maximize,
    /// ... )
    ///
    /// >>> rng = Rng()
    /// >>> state = instance.random_state(rng)
    ///
    /// Only active variables have values
    ///
    /// >>> set(state.entries.keys())
    /// {0, 1}
    ///
    /// Values respect binary bounds
    ///
    /// >>> all(state.entries[i] in [0.0, 1.0] for i in state.entries)
    /// True
    pub fn random_state(&self, rng: &Rng) -> OmmxPyResult<crate::State> {
        let strategy = self.inner.arbitrary_state();
        let mut rng_guard = rng.lock()?;
        let state = ommx::random::sample(&mut rng_guard, strategy);
        Ok(crate::State(state))
    }

    /// Generate samples for tests and debugging using the same domain rules as
    /// {meth}`random_state`. Constraint feasibility is not guaranteed.
    ///
    /// The generated samples will contain ``num_samples`` sample entries divided into
    /// ``num_different_samples`` groups, where each group shares the same state but has
    /// different sample IDs.
    /// Independently generated groups may contain equal states; the requested group
    /// count does not guarantee that many distinct state values.
    ///
    /// **Args:**
    /// - `rng`: Random number generator
    /// - `num_different_samples`: Number of independently generated state groups
    /// - `num_samples`: Total number of samples to generate
    /// - `max_sample_id`: Maximum sample ID (default: ``num_samples``)
    ///
    /// **Returns:**
    /// Samples object
    ///
    /// Raises {class}`ValueError` if the requested state groups cannot
    /// partition the samples or the inclusive sample-ID range is too small.
    /// `num_different_samples=0` is valid only when `num_samples=0`.
    ///
    /// # Examples
    ///
    /// Generate samples for a simple instance:
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Rng, Sense
    /// >>> x = [DecisionVariable.binary(i) for i in range(3)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={0: sum(x) <= 2},
    /// ...     sense=Sense.Maximize,
    /// ... )
    ///
    /// >>> rng = Rng()
    /// >>> samples = instance.random_samples(rng, num_different_samples=2, num_samples=5)
    /// >>> samples.num_samples()
    /// 5
    #[pyo3(signature = (
        rng,
        *,
        num_different_samples = *ommx::random::SamplesParameters::default().num_different_samples(),
        num_samples = *ommx::random::SamplesParameters::default().num_samples(),
        max_sample_id = None
    ))]
    pub fn random_samples(
        &self,
        rng: &Rng,
        num_different_samples: usize,
        num_samples: usize,
        max_sample_id: Option<u64>,
    ) -> OmmxPyResult<crate::Samples> {
        let max_sample_id = max_sample_id.unwrap_or(num_samples as u64);
        let params = ommx::random::SamplesParameters::new(
            num_different_samples,
            num_samples,
            max_sample_id,
        )?;

        let strategy = self.inner.arbitrary_samples(params);
        let mut rng_guard = rng.lock()?;
        let samples = ommx::random::sample(&mut rng_guard, strategy);
        Ok(crate::Samples(samples))
    }

    #[doc = include_str!("docstrings/ommx/Instance.deactivate_constraint.md")]
    #[pyo3(signature = (constraint_id, reason, *, skip_feasibility_check=false, **parameters))]
    pub(crate) fn deactivate_constraint(
        &mut self,
        constraint_id: ConstraintIDInput,
        reason: String,
        skip_feasibility_check: bool,
        #[gen_stub(override_type(type_repr = "str"))] parameters: Option<HashMap<String, String>>,
    ) -> OmmxPyResult<()> {
        self.inner.deactivate_constraint(
            constraint_id.into(),
            reason,
            parameters.unwrap_or_default(),
            skip_feasibility_check,
        )?;
        Ok(())
    }

    /// Make a retained inactive regular constraint active again.
    ///
    /// Applies the Instance's current variable dependencies and fixed values
    /// before restoring the row, and clears its inactivation reason. The ID,
    /// labels, and provenance are retained. The argument accepts a
    /// {class}`~ommx.ConstraintID` or its integer value.
    ///
    /// This restores one condition, not the state before a transformation:
    /// generated variables or constraints and objective changes remain.
    /// See {meth}`~ommx.Instance.deactivate_constraint` for a complete round trip.
    /// Raises RuntimeError if the ID is not an inactive regular constraint or
    /// its expression cannot be normalized for the current Instance. Failure
    /// leaves the row inactive.
    pub(crate) fn activate_constraint(
        &mut self,
        constraint_id: ConstraintIDInput,
    ) -> OmmxPyResult<()> {
        self.inner.activate_constraint(constraint_id.into())?;
        Ok(())
    }

    /// Deactivate an indicator constraint, retaining it with a reason.
    ///
    /// Accepts an {class}`~ommx.IndicatorConstraintID` or its integer value.
    /// Records the supplied reason and string-valued keyword parameters,
    /// preserving the constraint's ID, labels, and provenance. Raises
    /// RuntimeError if the ID does not identify an active Indicator constraint.
    /// Evaluation still checks the retained condition; see
    /// {attr}`~ommx.Instance.inactive_constraints` for feasibility semantics and
    /// {meth}`~ommx.Instance.deactivate_constraint` for the equivalent regular-
    /// constraint workflow. Restore with
    /// {meth}`~ommx.Instance.activate_indicator_constraint`.
    #[pyo3(signature = (constraint_id, reason, *, skip_feasibility_check=false, **parameters))]
    pub(crate) fn deactivate_indicator_constraint(
        &mut self,
        constraint_id: IndicatorConstraintIDInput,
        reason: String,
        skip_feasibility_check: bool,
        #[gen_stub(override_type(type_repr = "str"))] parameters: Option<HashMap<String, String>>,
    ) -> OmmxPyResult<()> {
        self.inner.deactivate_indicator_constraint(
            constraint_id.into(),
            reason,
            parameters.unwrap_or_default(),
            skip_feasibility_check,
        )?;
        Ok(())
    }

    /// Activate an inactive indicator constraint.
    ///
    /// Accepts an {class}`~ommx.IndicatorConstraintID` or its integer value.
    /// Applies current fixed values and dependencies to the constraint body,
    /// preserving its ID, labels, and provenance and clearing the inactivation
    /// reason. This does not undo generated constraints, auxiliary variables,
    /// or objective changes from other transformations.
    ///
    /// Raises RuntimeError if the ID is not an inactive Indicator constraint,
    /// its controlling variable has been fixed or substituted, or its body
    /// cannot be normalized. Failure leaves the row inactive.
    pub(crate) fn activate_indicator_constraint(
        &mut self,
        constraint_id: IndicatorConstraintIDInput,
    ) -> OmmxPyResult<()> {
        self.inner
            .activate_indicator_constraint(constraint_id.into())?;
        Ok(())
    }

    /// Convert a one-hot constraint to a regular equality constraint.
    ///
    /// A one-hot constraint over ``{x_1, ..., x_n}`` is mathematically equivalent to the
    /// linear equality ``x_1 + ... + x_n - 1 == 0``. This method inserts that equality
    /// as a new regular constraint and moves the one-hot constraint into
    /// {attr}`~ommx.Instance.inactive_constraints` with
    /// ``reason="ommx.Instance.convert_one_hot_to_constraint"`` and a
    /// ``constraint_id`` parameter pointing to the new regular constraint.
    /// The generated regular constraint preserves the original one-hot context
    /// and appends a {class}`~ommx.Provenance` entry identifying the original
    /// one-hot constraint.
    ///
    /// Returns the ID of the newly created regular constraint.
    ///
    /// Raises if the ID does not identify an active one-hot constraint, the
    /// equality cannot be constructed, or no fresh constraint ID is available.
    /// The instance is unchanged on error.
    ///
    /// # Examples
    ///
    /// >>> from ommx import ConstraintKind, Instance, DecisionVariable, OneHotConstraint, Sense
    /// >>> x = [DecisionVariable.binary(i) for i in range(3)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={},
    /// ...     active_one_hot_constraints={1: OneHotConstraint(variables=x)},
    /// ...     sense=Sense.Minimize,
    /// ... )
    /// >>> new_id = instance.convert_one_hot_to_constraint(1)
    /// >>> instance.active_constraints
    /// {ConstraintID(2): Constraint(x0 + x1 + x2 - 1 == 0)}
    /// >>> instance.inactive_constraints
    /// {OneHotConstraintID(1): InactiveOneHotConstraint(OneHotConstraint(exactly one of {x0, x1, x2} = 1), reason=ommx.Instance.convert_one_hot_to_constraint, constraint_id=2)}
    /// >>> assert len(instance.constraints) == 2
    /// >>> assert set(instance.constraints) == set(instance.active_constraints) | set(instance.inactive_constraints)
    pub(crate) fn convert_one_hot_to_constraint(
        &mut self,
        one_hot_id: OneHotConstraintIDInput,
    ) -> OmmxPyResult<crate::ConstraintID> {
        let new_id = self
            .inner
            .convert_one_hot_to_constraint(one_hot_id.into())?;
        Ok(new_id.into())
    }

    /// Convert every active one-hot constraint to a regular equality constraint.
    ///
    /// See {meth}`~ommx.Instance.convert_one_hot_to_constraint` for the conversion rule.
    /// Returns the IDs of the newly created regular constraints in ascending
    /// order of the original one-hot IDs.
    ///
    /// Fresh constraint-ID capacity is checked for the entire family before
    /// mutation; insufficient capacity leaves the instance unchanged.
    /// Conversions are then applied one at a time in that order. Other failures
    /// do not provide family-wide rollback: earlier completed conversions remain.
    ///
    /// # Examples
    ///
    /// >>> from ommx import ConstraintKind, Instance, DecisionVariable, OneHotConstraint, Sense
    /// >>> x = [DecisionVariable.binary(i) for i in range(4)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={},
    /// ...     active_one_hot_constraints={
    /// ...         1: OneHotConstraint(variables=x[:2]),
    /// ...         2: OneHotConstraint(variables=x[2:]),
    /// ...     },
    /// ...     sense=Sense.Minimize,
    /// ... )
    /// >>> instance.convert_all_one_hots_to_constraints()
    /// [ConstraintID(3), ConstraintID(4)]
    /// >>> instance.active_constraints
    /// {ConstraintID(3): Constraint(x0 + x1 - 1 == 0), ConstraintID(4): Constraint(x2 + x3 - 1 == 0)}
    /// >>> assert len(instance.constraints) == 4
    /// >>> assert set(instance.constraints) == set(instance.active_constraints) | set(instance.inactive_constraints)
    pub fn convert_all_one_hots_to_constraints(
        &mut self,
    ) -> OmmxPyResult<Vec<crate::ConstraintID>> {
        let ids = self.inner.convert_all_one_hots_to_constraints()?;
        Ok(ids.into_iter().map(|id| id.into()).collect())
    }

    /// Convert a SOS1 constraint to regular constraints using the Big-M method.
    ///
    /// A SOS1 constraint over $\{x_1, \ldots, x_n\}$ with each $x_i \in [l_i, u_i]$
    /// asserts that at most one $x_i$ is non-zero. Per variable, a binary indicator
    /// $y_i$ is introduced with the Big-M pair
    ///
    /// $$
    /// x_i - u_i y_i \leq 0, \qquad l_i y_i - x_i \leq 0
    /// $$
    ///
    /// (trivial sides $u_i = 0$ or $l_i = 0$ are skipped), together with the single
    /// cardinality constraint
    ///
    /// $$
    /// \sum_i y_i - 1 \leq 0.
    /// $$
    ///
    /// If $x_i$ is already binary with bound $[0, 1]$, $x_i$ itself is reused as its
    /// indicator (no new variable, no Big-M pair).
    ///
    /// Returns the list of newly created regular constraint IDs in insertion order
    /// (Big-M upper/lower pairs per non-binary variable, followed by the cardinality
    /// sum).
    ///
    /// Raises if any $x_i$ has a non-binary bound that is not finite, if its domain
    /// excludes $0$, or if its kind is semi-continuous / semi-integer (the split
    /// domain $\{0\} \cup [l, u]$ is not uniformly implemented across the codebase
    /// yet, so Big-M conversion of these kinds is not supported), or if there
    /// is insufficient decision-variable or regular-constraint ID capacity.
    /// All preconditions, including generated-ID capacity, are validated before
    /// mutation. Any error leaves the Instance unchanged.
    ///
    /// On success, the original SOS1 constraint is moved to
    /// {attr}`~ommx.Instance.inactive_constraints` with
    /// ``reason="ommx.Instance.convert_sos1_to_constraints"`` and a
    /// comma-separated ``constraint_ids`` parameter in returned order. Every
    /// generated regular constraint records a {class}`~ommx.Provenance` entry
    /// identifying the original SOS1 constraint.
    ///
    /// # Examples
    ///
    /// All-binary SOS1 reduces to ``sum(x_i) - 1 <= 0`` without extra variables:
    ///
    /// >>> from ommx import ConstraintKind, Instance, DecisionVariable, Sense, Sos1Constraint
    /// >>> x = [DecisionVariable.binary(i) for i in range(3)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={},
    /// ...     active_sos1_constraints={1: Sos1Constraint(variables=x)},
    /// ...     sense=Sense.Minimize,
    /// ... )
    /// >>> instance.convert_sos1_to_constraints(1)
    /// [ConstraintID(2)]
    /// >>> instance.active_constraints
    /// {ConstraintID(2): Constraint(x0 + x1 + x2 - 1 <= 0)}
    /// >>> instance.inactive_constraints
    /// {Sos1ConstraintID(1): InactiveSos1Constraint(Sos1Constraint(at most one of {x0, x1, x2} ≠ 0), reason=ommx.Instance.convert_sos1_to_constraints, constraint_ids=2)}
    /// >>> assert len(instance.constraints) == 2
    /// >>> assert set(instance.constraints) == set(instance.active_constraints) | set(instance.inactive_constraints)
    pub(crate) fn convert_sos1_to_constraints(
        &mut self,
        sos1_id: Sos1ConstraintIDInput,
    ) -> OmmxPyResult<Vec<crate::ConstraintID>> {
        let new_ids = self.inner.convert_sos1_to_constraints(sos1_id.into())?;
        Ok(new_ids.into_iter().map(|id| id.into()).collect())
    }

    /// Convert every active SOS1 constraint to regular constraints using Big-M.
    ///
    /// See {meth}`~ommx.Instance.convert_sos1_to_constraints` for the conversion
    /// rule. Returns a dict mapping each original SOS1 ID to the list of regular
    /// constraint IDs it produced.
    ///
    /// Atomic: every active SOS1 and the total generated-ID capacity are
    /// validated before mutation. If validation fails, including because IDs
    /// are exhausted, the Instance is left unchanged.
    ///
    /// # Examples
    ///
    /// >>> from ommx import ConstraintKind, Instance, DecisionVariable, Sense, Sos1Constraint
    /// >>> x = [DecisionVariable.binary(i) for i in range(4)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={},
    /// ...     active_sos1_constraints={
    /// ...         1: Sos1Constraint(variables=x[:2]),
    /// ...         2: Sos1Constraint(variables=x[2:]),
    /// ...     },
    /// ...     sense=Sense.Minimize,
    /// ... )
    /// >>> instance.convert_all_sos1_to_constraints()
    /// {Sos1ConstraintID(1): [ConstraintID(3)], Sos1ConstraintID(2): [ConstraintID(4)]}
    /// >>> instance.active_constraints
    /// {ConstraintID(3): Constraint(x0 + x1 - 1 <= 0), ConstraintID(4): Constraint(x2 + x3 - 1 <= 0)}
    /// >>> assert len(instance.constraints) == 4
    /// >>> assert set(instance.constraints) == set(instance.active_constraints) | set(instance.inactive_constraints)
    pub fn convert_all_sos1_to_constraints(
        &mut self,
    ) -> OmmxPyResult<BTreeMap<crate::Sos1ConstraintID, Vec<crate::ConstraintID>>> {
        let result = self.inner.convert_all_sos1_to_constraints()?;
        Ok(result
            .into_iter()
            .map(|(id, ids)| (id.into(), ids.into_iter().map(|c| c.into()).collect()))
            .collect())
    }

    /// Convert an indicator constraint to regular constraints using the Big-M method.
    ///
    /// An indicator constraint ``y = 1 → f(x) <= 0`` (or ``= 0``) is encoded with
    /// upper and lower Big-M sides computed from the interval bounds of $f(x)$:
    ///
    /// $$
    /// f(x) + u y - u \leq 0, \qquad -f(x) - l y + l \leq 0,
    /// $$
    ///
    /// where $u \geq \sup f(x)$ and $l \leq \inf f(x)$ are the upper and lower
    /// bounds of $f$ over the decision variables' domains.
    ///
    /// With `trigger_value=0`, the sides are `f(x) - u y <= 0` and
    /// `-f(x) + l y <= 0`; the same side-emission rules apply.
    ///
    /// Side emission:
    ///
    /// - For ``<=`` indicators, only the upper side is considered; it is emitted
    ///   iff $u > 0$. If $u \leq 0$ the constraint is already implied by the
    ///   variable bounds and no Big-M is emitted.
    /// - For ``=`` indicators, both sides are considered independently: upper
    ///   emitted iff $u > 0$, lower emitted iff $l < 0$.
    ///
    /// When an equality side is skipped, the remaining constraints still enforce
    /// the implication correctly because the skipped inequality is already implied
    /// by the variable bounds: e.g. $u \leq 0$ together with the emitted lower side
    /// forces $f(x) = 0$ at $y = 1$ when $u = 0$, or renders $y = 1$ infeasible
    /// when $u < 0$ (correctly reflecting that $f(x) = 0$ has no solution under the
    /// given bounds). When both $u = 0$ and $l = 0$, the bound says $f(x) \equiv 0$
    /// so the equality is vacuously satisfied and nothing is emitted.
    ///
    /// Returns the list of newly created regular constraint IDs in insertion order
    /// (upper first, then lower). The list is empty when both sides are redundant.
    ///
    /// Raises if the bound needed for an emitted side is non-finite, or if $f(x)$
    /// references a semi-continuous / semi-integer variable (the split domain
    /// $\{0\} \cup [l, u]$ is not uniformly implemented, so Big-M conversion could
    /// silently drop the upper side when $0 \notin [l, u]$). Also raises if the
    /// ID is not active or there are insufficient fresh constraint IDs for the
    /// emitted sides. A conversion emitting no sides needs no fresh IDs.
    /// The instance is not mutated on error.
    ///
    /// ``atol`` controls which Function-body values the bound evaluator treats
    /// as zero. If omitted, the default from {func}`~ommx.get_default_atol` is used. Big-M algebra assumes
    /// the indicator variable is exactly binary; this does not canonicalize an
    /// approximate solver value near 0 or 1.
    ///
    /// On success, the original indicator constraint is moved to
    /// {attr}`~ommx.Instance.inactive_constraints` with
    /// ``reason="ommx.Instance.convert_indicator_to_constraint"`` and a
    /// comma-separated ``constraint_ids`` parameter in returned order (empty
    /// when no side is emitted). Every generated regular constraint records a
    /// {class}`~ommx.Provenance` entry identifying the original indicator
    /// constraint.
    ///
    /// # Examples
    ///
    /// Convert an inequality indicator where the upper side is active:
    ///
    /// >>> from ommx import (
    /// ...     Instance, DecisionVariable, IndicatorConstraint, Equality, Sense,
    /// ... )
    /// >>> x = DecisionVariable.continuous(0, lower=0.0, upper=5.0)
    /// >>> y = DecisionVariable.binary(1)
    /// >>> ic = IndicatorConstraint(
    /// ...     indicator_variable=y,
    /// ...     function=x - 2,
    /// ...     equality=Equality.LessThanOrEqualToZero,
    /// ... )
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x, y],
    /// ...     objective=x,
    /// ...     active_constraints={},
    /// ...     active_indicator_constraints={1: ic},
    /// ...     sense=Sense.Minimize,
    /// ... )
    /// >>> instance.convert_indicator_to_constraint(1)
    /// [ConstraintID(2)]
    /// >>> instance.active_constraints
    /// {ConstraintID(2): Constraint(x0 + 3*x1 - 5 <= 0)}
    /// >>> assert len(instance.constraints) == 2
    /// >>> assert set(instance.constraints) == set(instance.active_constraints) | set(instance.inactive_constraints)
    #[pyo3(signature = (indicator_id, *, atol=None))]
    pub(crate) fn convert_indicator_to_constraint(
        &mut self,
        indicator_id: IndicatorConstraintIDInput,
        atol: Option<f64>,
    ) -> OmmxPyResult<Vec<crate::ConstraintID>> {
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let new_ids = self
            .inner
            .convert_indicator_to_constraint(indicator_id.into(), atol)?;
        Ok(new_ids.into_iter().map(|id| id.into()).collect())
    }

    /// Convert every active indicator constraint to regular constraints using Big-M.
    ///
    /// See {meth}`~ommx.Instance.convert_indicator_to_constraint` for the
    /// conversion rule. Returns a dict mapping each original indicator ID to the
    /// list of regular constraint IDs it produced.
    ///
    /// Atomic: every active indicator is validated up front, and only if every
    /// one is convertible are the conversions applied. If any indicator fails
    /// validation, or there are insufficient fresh constraint IDs for all
    /// emitted sides, no mutation happens and the instance is left untouched.
    ///
    /// ``atol`` has the same Function-body meaning as in the single-constraint
    /// conversion. If omitted, the default from {func}`~ommx.get_default_atol` is used.
    #[pyo3(signature = (*, atol=None))]
    pub fn convert_all_indicators_to_constraints(
        &mut self,
        atol: Option<f64>,
    ) -> OmmxPyResult<BTreeMap<crate::IndicatorConstraintID, Vec<crate::ConstraintID>>> {
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let result = self.inner.convert_all_indicators_to_constraints(atol)?;
        Ok(result
            .into_iter()
            .map(|(id, ids)| (id.into(), ids.into_iter().map(|c| c.into()).collect()))
            .collect())
    }

    /// Log-encode the integer decision variables.
    ///
    /// Log encoding of an integer variable $x \in [l, u]$ is to represent by $m$ bits $b_i \in \{0, 1\}$ by:
    ///
    /// $$x = \sum_{i=0}^{m-2} 2^i b_i + (u - l - 2^{m-1} + 1) b_{m-1} + l$$
    ///
    /// where $m = \lceil \log_2(u - l + 1) \rceil$.
    ///
    /// **Args:**
    /// - `decision_variable_ids`: The IDs of the integer decision variables to log-encode.
    ///   If not specified (or empty), all active integer variables are log-encoded.
    /// - `atol`: Optional absolute tolerance used when normalizing integer
    ///   bounds before encoding. If None, uses the default tolerance.
    ///
    /// Raises {class}`~ommx.LogEncodingError` when an exact representation is
    /// unavailable for a requested variable. Allocation and expression-rewrite
    /// failures retain their original exception types.
    ///
    /// # Postconditions
    ///
    /// Encoding rewrites the Active Formulation and records variable reconstruction
    /// rules. Named functions and inactive constraints keep their original expressions.
    /// Fixed and dependent variables cannot be encoded again.
    /// An existing output objective is preserved; if the active objective is affected
    /// and no output objective exists, its previous function and sense are retained.
    /// Evaluation restores the original variables before evaluating these expressions.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.integer(0, lower=0, upper=3)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> instance.log_encode({0})
    /// >>> encoded_ids = instance.required_ids()
    /// >>> assert len(encoded_ids) == 2
    /// >>> state = {variable_id: 1 for variable_id in encoded_ids}
    /// >>> assert instance.objective.evaluate(state) == 3.0
    /// >>> solution = instance.evaluate(state)
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 3.0)
    #[pyo3(signature = (decision_variable_ids=BTreeSet::new(), *, atol=None))]
    pub fn log_encode(
        &mut self,
        py: Python<'_>,
        decision_variable_ids: BTreeSet<u64>,
        atol: Option<f64>,
    ) -> OmmxPyResult<()> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let ids: BTreeSet<u64> = if decision_variable_ids.is_empty() {
            // Auto-detect: find all active integer decision variables
            let usage = self.inner.decision_variable_usage();
            let integer_ids: BTreeSet<u64> = usage
                .active_integer()
                .into_keys()
                .map(|id| id.into_inner())
                .collect();
            if integer_ids.is_empty() {
                return Ok(());
            }
            integer_ids
        } else {
            decision_variable_ids
        };
        self.inner
            .log_encode(ids.iter().map(|id| (*id).into()), atol)?;
        Ok(())
    }

    /// Unary-encode the integer decision variables.
    ///
    /// Unary encoding of an integer variable $x \in [l, u]$ is to represent it
    /// by $u - l$ bits $b_j \in \{0, 1\}$:
    ///
    /// $$x = l + \sum_j b_j$$
    ///
    /// Every bit configuration maps to a valid integer in the original range,
    /// so no encoding-validity penalty or linking constraint is added. This
    /// costs linearly many auxiliary variables, so use it for narrow integer
    /// ranges.
    ///
    /// **Args:**
    /// - `decision_variable_ids`: The IDs of the integer decision variables to unary-encode.
    ///   If not specified (or empty), all active integer variables are unary-encoded.
    /// - `max_range`: Maximum allowed `upper - lower` range for each encoded
    ///   variable. This also bounds the number of auxiliary binary variables
    ///   introduced per integer variable.
    /// - `atol`: Optional absolute tolerance used when normalizing integer
    ///   bounds before encoding. If None, uses the default tolerance.
    ///
    /// # Postconditions
    ///
    /// Encoding rewrites the Active Formulation and records variable reconstruction
    /// rules. Named functions and inactive constraints keep their original expressions.
    /// Fixed and dependent variables cannot be encoded again.
    /// An existing output objective is preserved; if the active objective is affected
    /// and no output objective exists, its previous function and sense are retained.
    /// Evaluation restores the original variables before evaluating these expressions.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.integer(0, lower=2, upper=5, name="x")
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> instance.unary_encode({0})
    /// >>> encoded_ids = instance.required_ids()
    /// >>> assert len(encoded_ids) == 3
    /// >>> state = {variable_id: 1 for variable_id in encoded_ids}
    /// >>> assert instance.objective.evaluate(state) == 5.0
    /// >>> solution = instance.evaluate(state)
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 5.0)
    #[pyo3(signature = (decision_variable_ids=BTreeSet::new(), *, max_range=16, atol=None))]
    pub fn unary_encode(
        &mut self,
        py: Python<'_>,
        decision_variable_ids: BTreeSet<u64>,
        max_range: usize,
        atol: Option<f64>,
    ) -> OmmxPyResult<()> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let ids: BTreeSet<u64> = if decision_variable_ids.is_empty() {
            let usage = self.inner.decision_variable_usage();
            let integer_ids: BTreeSet<u64> = usage
                .active_integer()
                .into_keys()
                .map(|id| id.into_inner())
                .collect();
            if integer_ids.is_empty() {
                return Ok(());
            }
            integer_ids
        } else {
            decision_variable_ids
        };
        self.inner
            .unary_encode(ids.iter().map(|id| (*id).into()), max_range, atol)?;
        Ok(())
    }

    /// Substitute decision variables with function expressions (in-place).
    ///
    /// Replaces each given decision variable with the provided function in the
    /// objective and all active constraints. This is the general substitution
    /// mechanism behind {meth}`~ommx.Instance.log_encode`, exposed so that
    /// users can implement their own variable representations. Named functions,
    /// inactive constraints, and an existing output objective retain their expressions
    /// as Interpretation Context. The Instance records the assignments and composes
    /// existing dependencies; {meth}`~ommx.Instance.evaluate` and
    /// {meth}`~ommx.Instance.evaluate_samples` reconstruct values before evaluating
    /// these expressions. Standalone Function or NamedFunction evaluation does not
    /// have access to these Instance-owned reconstruction rules.
    /// Fixed and dependent variables cannot be substitution targets: after
    /// substituting ``x`` with ``y``, substituting ``y`` with ``z`` is allowed,
    /// but substituting ``x`` again raises ``ValueError``. Start from the original
    /// Instance to choose a different representation for ``x``.
    ///
    /// **Args:**
    /// - `assignments`: A dict mapping decision variable IDs to the function
    ///   expressions that should replace them. Register each target and every
    ///   variable in its replacement expression with this Instance first.
    ///   This includes intermediate IDs in chains and unused assignments.
    /// - `assume_preserves_optimality`: Set to ``True`` only if you can guarantee
    ///   that reconstruction preserves objective ordering. Defaults to ``False``.
    ///
    /// **Important:**
    /// This method performs an algebraic rewrite. It does not automatically
    /// translate the substituted variable's bound or kind into constraints on
    /// the replacement expression. For example, substituting a binary variable
    /// ``x`` with ``y + z`` does not add ``0 <= y + z <= 1``, and substituting
    /// an integer variable does not ensure that the replacement expression is
    /// integral. If the substitution must preserve the optimization problem,
    /// the caller must provide a domain-preserving encoding or add the required
    /// linking and bound constraints explicitly. Deliberately non-equivalent
    /// substitutions are also supported; OMMX does not require or establish
    /// preservation of the feasible region or optimal solutions.
    /// By default, every successful nonempty substitution sets a retained output
    /// objective's ``preserves_optimality`` to ``False``, including an objective
    /// captured by this call. Reconstruction may round discrete values and
    /// change objective ordering. {meth}`~ommx.Instance.map_active_optimality`
    /// then returns ``Optimality.Unspecified``.
    ///
    /// Set ``assume_preserves_optimality=True`` to assert, as the caller, that
    /// this transformation preserves objective ordering through reconstruction,
    /// including discrete rounding at the tolerances used for evaluation.
    /// OMMX does not verify this assertion. The resulting guarantee is
    /// ``previous_guarantee and assume_preserves_optimality``, so ``True`` cannot
    /// restore a guarantee lost by an earlier transformation. A newly captured
    /// output objective starts with ``previous_guarantee=True``. Empty
    /// assignments are a no-op. Built-in integer encodings have their own contract.
    ///
    /// The substituted variable's definition is retained and its value becomes
    /// dependent on the replacement expression. {meth}`~ommx.Instance.evaluate`
    /// reconstructs that value and checks its original kind and bound when
    /// determining {attr}`~ommx.Solution.feasible`. Those checks do not add
    /// constraints to the solver input. Being able to reconstruct a value is
    /// therefore not a guarantee of an equivalent optimization problem.
    ///
    /// Invalid assignments leave the instance and its optimality guarantee unchanged.
    /// Raises ``ValueError`` on undefined IDs, cyclic or recursive assignments, or when
    /// substituting the controlling variable of an active Indicator constraint
    /// or a member of an active OneHot or SOS1 constraint. Variables appearing
    /// only in an Indicator's function body can be substituted.
    ///
    /// # Examples
    ///
    /// To retain a variable's domain in the solver input, keep that variable
    /// and add a linking equality. Here two newly introduced binary variables
    /// encode one original binary variable. The original variable's domain
    /// and the equality together prevent both encoding variables from being 1.
    ///
    /// >>> from ommx import ConstraintKind, Instance
    /// >>> linked = Instance.maximize()
    /// >>> original = linked.new_binary("original")
    /// >>> linked.objective = original
    /// >>> bits = [linked.new_binary("bit", subscripts=[i]) for i in range(2)]
    /// >>> _ = linked.add_constraint(original == bits[0] + bits[1])
    /// >>> assert linked.evaluate({original.id: 1, bits[0].id: 1, bits[1].id: 0}).feasible
    /// >>> assert not linked.evaluate({original.id: 1, bits[0].id: 1, bits[1].id: 1}).feasible
    ///
    /// Alternatively, eliminate the original variable from the solver input
    /// and constrain the replacement expression explicitly. Because the new
    /// variables are binary, their sum is integral; the added bounds ensure
    /// that it also lies in the original binary domain. The lower bound is
    /// redundant for this particular encoding, but illustrates both sides of
    /// the domain constraint.
    ///
    /// >>> from ommx import ConstraintKind, Instance
    /// >>> encoded = Instance.maximize()
    /// >>> original = encoded.new_binary("original")
    /// >>> encoded.objective = original
    /// >>> bits = [encoded.new_binary("bit", subscripts=[i]) for i in range(2)]
    /// >>> expression = bits[0] + bits[1]
    /// >>> encoded.substitute({original.id: expression})
    /// >>> _ = encoded.add_constraint(expression >= 0)
    /// >>> _ = encoded.add_constraint(expression <= 1)
    /// >>> solution = encoded.evaluate({bits[0].id: 1, bits[1].id: 0})
    /// >>> assert solution.feasible
    /// >>> assert solution.state.entries[original.id] == 1.0
    /// >>> assert not encoded.evaluate({bits[0].id: 1, bits[1].id: 1}).feasible
    ///
    /// # Postconditions
    ///
    /// Substitution rewrites active expressions and preserves existing output
    /// semantics. If the active objective is affected and no output objective
    /// exists, its previous function and sense are retained for output evaluation.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> b = DecisionVariable.binary(1)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x, b], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> instance.substitute({0: b})
    /// >>> assert instance.required_ids() == {1}
    /// >>> assert instance.objective.evaluate({1: 1}) == -1.0
    /// >>> solution = instance.evaluate({1: 1})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 1.0)
    ///
    /// For an exact binary-variable renaming, the caller can explicitly assert
    /// ordering preservation:
    ///
    /// >>> from ommx import Optimality
    /// >>> model = Instance.minimize()
    /// >>> x, y = model.new_binary("x"), model.new_binary("y")
    /// >>> model.objective = x
    /// >>> model.substitute({x.id: y}, assume_preserves_optimality=True)
    /// >>> assert model.map_active_optimality(Optimality.Optimal) == Optimality.Optimal
    #[pyo3(signature = (assignments, *, assume_preserves_optimality=false))]
    pub fn substitute(
        &mut self,
        py: Python<'_>,
        assignments: HashMap<u64, Function>,
        assume_preserves_optimality: bool,
    ) -> OmmxPyResult<()> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let iter = assignments
            .into_iter()
            .map(|(id, f)| (VariableID::from(id), f.0));
        self.inner = self
            .inner
            .clone()
            .substitute_with_optimality_assumption(iter, assume_preserves_optimality)?;
        Ok(())
    }

    /// Convert an inequality constraint $f(x) \leq 0$ to an equality constraint $f(x) + s/a = 0$ with an integer slack variable $s$.
    ///
    /// - Since $a$ is determined as the minimal multiplier to make every coefficient of $a f(x)$ integer,
    ///   $a$ itself and the range of $s$ becomes impractically large. ``max_integer_range`` limits the maximal
    ///   range of $s$, and returns error if the range exceeds it.
    ///
    /// - Since this method evaluates the bound of $f(x)$, we may find that:
    ///
    ///   - The bound $[l, u]$ is infeasible at the selected tolerance, i.e.
    ///     $l > \text{atol}$:
    ///     this means the instance is infeasible because this constraint never be satisfied,
    ///     and an error is raised.
    ///
    ///   - The bound is feasible everywhere at the selected tolerance, i.e.
    ///     $u \leq \text{atol}$:
    ///     this means this constraint is trivially satisfied,
    ///     the constraint is moved to {attr}`~ommx.Instance.inactive_constraints`,
    ///     and this method returns without introducing slack variable or raising an error.
    ///
    /// # Examples
    ///
    /// Let's consider a simple inequality constraint x0 + 2*x1 <= 5.
    ///
    /// >>> from ommx import ConstraintKind, ConstraintID
    /// >>> from ommx import ConstraintKind, DecisionVariable, Equality, Instance, Sense
    /// >>> x = [
    /// ...     DecisionVariable.integer(i, lower=0, upper=3, name="x", subscripts=[i])
    /// ...     for i in range(3)
    /// ... ]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={0: x[0] + 2*x[1] <= 5},
    /// ...     sense=Sense.Maximize,
    /// ... )
    ///
    /// Introduce an integer slack variable
    ///
    /// >>> instance.convert_inequality_to_equality_with_integer_slack(
    /// ...     constraint_id=0,
    /// ...     max_integer_range=32
    /// ... )
    /// >>> assert instance.constraints[ConstraintID(0)].function.terms == {
    /// ...     (0,): 1.0, (1,): 2.0, (3,): 1.0, (): -5.0
    /// ... }
    /// >>> assert instance.constraints[ConstraintID(0)].equality == Equality.EqualToZero
    ///
    /// Raises {class}`~ommx.ExactIntegerSlackError` when exact conversion is
    /// unavailable because the coefficients cannot be normalized or the slack
    /// range exceeds ``max_integer_range``. Raises
    /// {class}`~ommx.InfeasibleDetected` when the bounds prove the inequality
    /// infeasible.
    /// ``atol`` controls zero-sensitive interval evaluation and the inclusive
    /// inequality feasibility threshold and must be less than ``0.5``. If
    /// omitted, the default from {func}`~ommx.get_default_atol` is used.
    #[pyo3(signature = (constraint_id, max_integer_range, *, atol=None))]
    pub(crate) fn convert_inequality_to_equality_with_integer_slack(
        &mut self,
        constraint_id: ConstraintIDInput,
        max_integer_range: u64,
        atol: Option<f64>,
    ) -> OmmxPyResult<()> {
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        self.inner
            .convert_inequality_to_equality_with_integer_slack(
                ommx::ConstraintID::from(constraint_id).into_inner(),
                max_integer_range,
                atol,
            )?;
        Ok(())
    }

    /// Convert inequality $f(x) \leq 0$ to **inequality** $f(x) + b s \leq 0$ with an integer slack variable $s$.
    ///
    /// - This should be used when {meth}`~ommx.Instance.convert_inequality_to_equality_with_integer_slack` is not applicable.
    ///
    /// - The bound of $s$ will be $[0, \text{slack\_upper\_bound}]$, and the coefficient $b$ is determined from the lower bound of $f(x)$.
    ///
    /// - Since the slack variable is integer, the yielded inequality has residual error $\min_s f(x) + b s$ at most $b$.
    ///   And thus $b$ is returned to use scaling the penalty weight or other things.
    ///
    ///   - Larger slack_upper_bound (i.e. finer-grained slack) yields smaller $b$, and thus smaller the residual error,
    ///     but it needs more bits for the slack variable, and thus the problem size becomes larger.
    ///
    /// **Returns:**
    /// The coefficient $b$ of the slack variable. If the constraint is trivially satisfied, this returns ``None``.
    ///
    /// ``atol`` controls zero-sensitive interval bounds and the inclusive
    /// inequality feasibility threshold used to select the slack coefficient;
    /// it must be less than ``0.5``. If omitted, the default from
    /// {func}`~ommx.get_default_atol` is used.
    ///
    /// # Examples
    ///
    /// Let's consider a simple inequality constraint x0 + 2*x1 <= 4.
    ///
    /// >>> from ommx import ConstraintKind, ConstraintID
    /// >>> from ommx import ConstraintKind, DecisionVariable, Equality, Instance, Sense
    /// >>> x = [
    /// ...     DecisionVariable.integer(i, lower=0, upper=3, name="x", subscripts=[i])
    /// ...     for i in range(3)
    /// ... ]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=sum(x),
    /// ...     active_constraints={0: x[0] + 2*x[1] <= 4},
    /// ...     sense=Sense.Maximize,
    /// ... )
    ///
    /// Introduce an integer slack variable s in [0, 2]
    ///
    /// >>> b = instance.add_integer_slack_to_inequality(
    /// ...     constraint_id=0,
    /// ...     slack_upper_bound=2
    /// ... )
    /// >>> assert b == 2.0
    /// >>> assert instance.constraints[ConstraintID(0)].function.terms == {
    /// ...     (0,): 1.0, (1,): 2.0, (3,): 2.0, (): -4.0
    /// ... }
    /// >>> assert instance.constraints[ConstraintID(0)].equality == Equality.LessThanOrEqualToZero
    #[pyo3(signature = (constraint_id, slack_upper_bound, *, atol=None))]
    pub(crate) fn add_integer_slack_to_inequality(
        &mut self,
        constraint_id: ConstraintIDInput,
        slack_upper_bound: u64,
        atol: Option<f64>,
    ) -> OmmxPyResult<Option<f64>> {
        let atol = match atol {
            Some(value) => ommx::ATol::new(value)?,
            None => ommx::ATol::default(),
        };
        let result = self.inner.add_integer_slack_to_inequality(
            ommx::ConstraintID::from(constraint_id).into_inner(),
            slack_upper_bound,
            atol,
        )?;
        Ok(result)
    }

    /// Return the state role of a decision variable.
    ///
    /// See {class}`~ommx.DecisionVariableRole` for the four roles, which depend
    /// on this Instance's current structure rather than the variable's kind.
    /// Unknown IDs return ``None``. For a complete reconstruction example,
    /// see {meth}`~ommx.Instance.populate_state`.
    pub fn decision_variable_role(&self, id: u64) -> Option<DecisionVariableRole> {
        self.inner
            .decision_variable_role(VariableID::from(id))
            .map(Into::into)
    }

    /// Return the state role of every decision variable, keyed by ID.
    ///
    /// Each value is a {class}`~ommx.DecisionVariableRole` derived from this
    /// Instance. See {meth}`~ommx.Instance.populate_state` for an example that
    /// queries roles after substitution and reconstructs the candidate values.
    pub fn decision_variable_roles(&self) -> BTreeMap<u64, DecisionVariableRole> {
        self.inner
            .decision_variable_roles()
            .into_iter()
            .map(|(id, role)| (id.into_inner(), role.into()))
            .collect()
    }

    /// Return fixed decision variables as ``{id: fixed_value}``.
    ///
    /// These values are retained by the Instance and restored by
    /// {meth}`~ommx.Instance.populate_state`; a caller's fixed-value entry is
    /// checked for consistency rather than used to overwrite the recorded value.
    pub fn fixed_decision_variables(&self) -> BTreeMap<u64, f64> {
        self.inner
            .fixed_decision_variables()
            .into_iter()
            .map(|(id, value)| (id.into_inner(), value))
            .collect()
    }

    /// Return IDs of decision variables defined by ``decision_variable_dependency``.
    ///
    /// {meth}`~ommx.Instance.populate_state` computes their values from the
    /// recorded expressions. See that method for an example and consistency rules.
    pub fn dependent_decision_variable_ids(&self) -> BTreeSet<u64> {
        self.inner
            .dependent_decision_variable_ids()
            .into_iter()
            .map(|id| id.into_inner())
            .collect()
    }

    /// Return IDs of decision variables not active, fixed, or dependent.
    ///
    /// Values omitted from a candidate receive defaults under
    /// {meth}`~ommx.Instance.populate_state`. Supply a value explicitly when
    /// it matters for reporting or checking a particular candidate.
    pub fn irrelevant_decision_variable_ids(&self) -> BTreeSet<u64> {
        self.inner
            .irrelevant_decision_variable_ids()
            .into_iter()
            .map(|id| id.into_inner())
            .collect()
    }

    /// Get statistics about the instance.
    ///
    /// Returns a dictionary containing counts of decision variables and constraints
    /// categorized by kind, usage, and status.
    ///
    /// **Returns:**
    /// A dictionary with the following structure:
    ///
    /// ```text
    /// {
    ///     "decision_variables": {
    ///         "total": int,
    ///         "by_kind": {
    ///             "binary": int,
    ///             "integer": int,
    ///             "continuous": int,
    ///             "semi_integer": int,
    ///             "semi_continuous": int,
    ///             "finite_domain": int
    ///         },
    ///         "by_usage": {
    ///             "used_in_objective": int,
    ///             "used_in_constraints": int,
    ///             "active": int,
    ///             "fixed": int,
    ///             "dependent": int,
    ///             "irrelevant": int
    ///         }
    ///     },
    ///     "constraints": {
    ///         "total": int,
    ///         "active": int,
    ///         "inactive": int
    ///     }
    /// }
    /// ```
    ///
    /// # Examples
    ///
    /// >>> from ommx import ConstraintKind, Instance
    /// >>> instance = Instance.minimize()
    /// >>> stats = instance.stats()
    /// >>> stats["decision_variables"]["total"]
    /// 0
    /// >>> stats["constraints"]["total"]
    /// 0
    pub fn stats<'py>(&self, py: Python<'py>) -> OmmxPyResult<Bound<'py, PyDict>> {
        let stats = self.inner.stats();
        Ok(serde_pyobject::to_pyobject(py, &stats)?.extract()?)
    }

    /// DataFrame of decision variables
    #[pyo3(signature = (include = None))]
    pub fn decision_variables_df<'py>(
        &self,
        py: Python<'py>,
        include: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let flags = crate::pandas::IncludeFlags::from_optional(include)?;
        let label_store = self.inner.variable_labels();
        let roles = self.inner.decision_variable_roles();
        let entries = self
            .inner
            .decision_variables()
            .iter()
            .map(|(id, dv)| {
                let label = label_store.collect_for(*id);
                let dict = crate::pandas::WithModelingContext::new(
                    (*id, dv, self.inner.fixed_decision_variable_value(*id)),
                    &label,
                )
                .to_pandas_entry(py)?;
                let role = roles
                    .get(id)
                    .expect("role query uses the same decision_variables map");
                dict.set_item("state_role", role.as_str())?;
                apply_include_filter(&dict, flags)?;
                Ok(dict.into_any())
            })
            .collect::<PyResult<_>>()?;
        raw_entries_to_dataframe(py, entries, "id")
    }

    /// DataFrame of constraints, dispatched on `kind=`.
    ///
    /// `kind` is a {class}`~ommx.ConstraintKind` family selector, including
    /// `ConstraintKind.Regular`. The DataFrame uses a family-qualified ID
    /// column, such as `regular_constraint_id` or `sos1_constraint_id`.
    ///
    /// `include` selects which optional column families to fold in. It
    /// accepts a sequence of `"label"` / `"parameters"` /
    /// `"inactive_reason"`; passing `None` (the default) yields the
    /// v2-equivalent shape (`label` + `parameters`). `"inactive_reason"`
    /// is a unit flag that gates both the `inactive_reason` column and the
    /// `inactive_reason.{key}` parameter columns together.
    ///
    /// Includes every retained constraint by default. Set min_role to
    /// FEASIBILITY_CHECK to exclude EVALUATION_ONLY rows or ACTIVE to select the active formulation.
    /// The role column is always present. Reason columns are opt-in.
    #[pyo3(signature = (*, kind, include=None, min_role=crate::ConstraintRole::EVALUATION_ONLY))]
    pub fn constraints_df<'py>(
        &self,
        py: Python<'py>,
        kind: ConstraintFamilyInput,
        include: Option<Vec<String>>,
        min_role: crate::ConstraintRole,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let id_col = constraint_id_col(kind);
        let flags = crate::pandas::IncludeFlags::from_optional(include)?;
        constraint_kind_collection!(
            self.inner,
            kind,
            [
                constraint_collection,
                indicator_constraint_collection,
                one_hot_constraint_collection,
                sos1_constraint_collection
            ],
            |coll| {
                let mut entries = BTreeMap::new();
                for (id, row) in coll.active() {
                    let context = coll.context().collect_for(*id);
                    let dict = crate::pandas::WithModelingContext::new((*id, row), &context)
                        .to_pandas_entry(py)?;
                    dict.set_item("role", crate::ConstraintRole::ACTIVE)?;
                    if flags.inactive_reason {
                        crate::pandas::set_inactive_reason_na(&dict)?;
                    }
                    crate::pandas::apply_include_filter(&dict, flags)?;
                    crate::pandas::rename_id_column(&dict, id_col)?;
                    entries.insert(*id, dict.into_any());
                }
                for (id, pair) in coll.inactive() {
                    if pair.1.role() < min_role.into() {
                        continue;
                    }
                    let context = coll.context().collect_for(*id);
                    let dict = crate::pandas::WithModelingContext::new((*id, pair), &context)
                        .to_pandas_entry(py)?;
                    dict.set_item("role", crate::ConstraintRole::from(pair.1.role()))?;
                    crate::pandas::apply_include_filter(&dict, flags)?;
                    crate::pandas::rename_id_column(&dict, id_col)?;
                    entries.insert(*id, dict.into_any());
                }
                crate::pandas::constraint_entries_to_dataframe(
                    py,
                    entries.into_values().collect(),
                    id_col,
                    flags,
                )
            }
        )
    }

    /// DataFrame of named functions
    #[pyo3(signature = (include = None))]
    pub fn named_functions_df<'py>(
        &self,
        py: Python<'py>,
        include: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let flags = crate::pandas::IncludeFlags::from_optional(include)?;
        let nf_meta_store = self.inner.named_function_labels().clone();
        let nf_meta_view: Vec<(
            ommx::NamedFunctionLabel,
            ommx::NamedFunctionID,
            &ommx::NamedFunction,
        )> = self
            .inner
            .named_functions()
            .iter()
            .map(|(id, nf)| (nf_meta_store.collect_for(*id), *id, nf))
            .collect();
        entries_to_dataframe(
            py,
            nf_meta_view
                .iter()
                .map(|(m, id, nf)| crate::pandas::WithModelingContext::new((*id, *nf), m)),
            "id",
            flags,
        )
    }

    /// Constraint context DataFrame (id-indexed wide format).
    ///
    /// One row per constraint id (active + inactive) with columns
    /// `name`, `subscripts`, `description`. Index column is
    /// `{kind}_constraint_id`. `kind` selects which constraint family
    /// to read, using a {class}`~ommx.ConstraintKind` value.
    #[pyo3(signature = (*, kind))]
    pub fn constraint_context_df<'py>(
        &self,
        py: Python<'py>,
        kind: ConstraintFamilyInput,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let id_col = constraint_id_col(kind);
        constraint_kind_collection!(
            self.inner,
            kind,
            [
                constraint_collection,
                indicator_constraint_collection,
                one_hot_constraint_collection,
                sos1_constraint_collection
            ],
            |coll| {
                crate::pandas::constraint_context_dataframe(
                    py,
                    coll.context(),
                    coll.active().keys().chain(coll.inactive().keys()).copied(),
                    id_col,
                )
            }
        )
    }

    /// Constraint parameters DataFrame (long format).
    ///
    /// One row per (constraint_id, parameter_key) pair. Columns:
    /// `{kind}_constraint_id`, `key`, `value`. Default RangeIndex.
    #[pyo3(signature = (*, kind))]
    pub fn constraint_parameters_df<'py>(
        &self,
        py: Python<'py>,
        kind: ConstraintFamilyInput,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let id_col = constraint_id_col(kind);
        constraint_kind_collection!(
            self.inner,
            kind,
            [
                constraint_collection,
                indicator_constraint_collection,
                one_hot_constraint_collection,
                sos1_constraint_collection
            ],
            |coll| {
                crate::pandas::constraint_parameters_dataframe(
                    py,
                    coll.context(),
                    coll.active().keys().chain(coll.inactive().keys()).copied(),
                    id_col,
                )
            }
        )
    }

    /// Constraint provenance DataFrame (long format).
    ///
    /// One row per (constraint_id, step) pair. Columns:
    /// `{kind}_constraint_id`, `step`, `source_kind`, `source_id`.
    #[pyo3(signature = (*, kind))]
    pub fn constraint_provenance_df<'py>(
        &self,
        py: Python<'py>,
        kind: ConstraintFamilyInput,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let id_col = constraint_id_col(kind);
        constraint_kind_collection!(
            self.inner,
            kind,
            [
                constraint_collection,
                indicator_constraint_collection,
                one_hot_constraint_collection,
                sos1_constraint_collection
            ],
            |coll| {
                crate::pandas::constraint_provenance_dataframe(
                    py,
                    coll.context(),
                    coll.active().keys().chain(coll.inactive().keys()).copied(),
                    id_col,
                )
            }
        )
    }

    /// Inactive-constraint reasons DataFrame (long format).
    ///
    /// One row per (constraint_id, parameter_key) pair, plus one row with
    /// `key`/`value` set to NA when the reason has no parameters. Columns:
    /// `{kind}_constraint_id`, `reason`, `key`, `value`.
    #[pyo3(signature = (*, kind))]
    pub fn constraint_inactive_reasons_df<'py>(
        &self,
        py: Python<'py>,
        kind: ConstraintFamilyInput,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        let id_col = constraint_id_col(kind);
        constraint_kind_collection!(
            self.inner,
            kind,
            [
                constraint_collection,
                indicator_constraint_collection,
                one_hot_constraint_collection,
                sos1_constraint_collection
            ],
            |coll| {
                crate::pandas::constraint_inactive_metadata_dataframe(
                    py,
                    coll.inactive().iter().map(|(id, (_, r))| (*id, r)),
                    id_col,
                )
            }
        )
    }

    /// Decision-variable modeling-label DataFrame (id-indexed wide format).
    ///
    /// Columns: `name`, `subscripts`, `description`. Index column =
    /// `variable_id`.
    pub fn variable_labels_df<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDataFrame>> {
        crate::pandas::variable_labels_dataframe(
            py,
            self.inner.variable_labels(),
            self.inner.decision_variables().keys().copied(),
            "variable_id",
        )
    }

    /// Decision-variable parameters DataFrame (long format).
    ///
    /// One row per (variable_id, parameter_key) pair. Columns:
    /// `variable_id`, `key`, `value`.
    pub fn variable_parameters_df<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<Bound<'py, PyDataFrame>> {
        crate::pandas::variable_parameters_dataframe(
            py,
            self.inner.variable_labels(),
            self.inner.decision_variables().keys().copied(),
            "variable_id",
        )
    }

    fn __copy__(&self) -> Self {
        self.clone()
    }

    fn __deepcopy__(&self, _memo: Bound<'_, PyAny>) -> Self {
        self.clone()
    }

    /// Convert the instance to a minimization problem.
    ///
    /// If both the active objective and the output objective already use
    /// minimization, this does nothing.
    ///
    /// **Returns:**
    /// ``True`` if either objective is converted, ``False`` if both already
    /// use minimization.
    ///
    /// # Postconditions
    ///
    /// Conversion changes both active and output objective semantics and is idempotent at the target sense. An existing output objective remains explicit even if both objectives become structurally equal.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Minimize)
    /// >>> assert instance.evaluate({0: 1}).objective == 3.0
    /// >>> assert instance.as_minimization_problem()
    /// >>> solution = instance.evaluate({0: 1})
    /// >>> assert instance.objective.evaluate({0: 1}) == -3.0
    /// >>> assert (solution.sense, solution.objective) == (Sense.Minimize, -3.0)
    /// >>> assert not instance.as_minimization_problem()
    pub fn as_minimization_problem(&mut self) -> bool {
        self.inner.as_minimization_problem()
    }

    /// Convert the instance to a maximization problem.
    ///
    /// If both the active objective and the output objective already use
    /// maximization, this does nothing.
    ///
    /// **Returns:**
    /// ``True`` if either objective is converted, ``False`` if both already
    /// use maximization.
    ///
    /// # Postconditions
    ///
    /// Conversion changes both active and output objective semantics and is idempotent at the target sense. An existing output objective remains explicit even if both objectives become structurally equal.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Minimize
    /// ... )
    /// >>> assert instance.convert_active_objective(Sense.Maximize)
    /// >>> assert instance.evaluate({0: 1}).objective == 3.0
    /// >>> assert instance.as_maximization_problem()
    /// >>> solution = instance.evaluate({0: 1})
    /// >>> assert instance.objective.evaluate({0: 1}) == -3.0
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, -3.0)
    /// >>> assert not instance.as_maximization_problem()
    pub fn as_maximization_problem(&mut self) -> bool {
        self.inner.as_maximization_problem()
    }

    #[doc = include_str!("docstrings/ommx/Instance.convert_active_objective.md")]
    pub fn convert_active_objective(&mut self, target: Sense) -> bool {
        self.inner.convert_active_objective(target.into())
    }

    /// Map an optimality status for the active solver-facing formulation to
    /// the objective semantics returned by evaluation.
    ///
    /// When the instance records that active-formulation optimality does not
    /// transport to its output objective, this returns
    /// {attr}`~ommx.Optimality.Unspecified`.
    /// Otherwise the supplied status is returned unchanged. This reads the
    /// recorded transformation guarantee; it does not solve the problem,
    /// verify a backend's claim, or test a candidate's feasibility. Merely
    /// retaining an output objective or reconstructing variable values does
    /// not establish optimality. See {attr}`~ommx.Solution.optimality` for the
    /// status stored on a result.
    ///
    /// # Postconditions
    ///
    /// Optimality is preserved for equivalent objective conversion and discarded after penalty preparation.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Optimality, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> equivalent = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert equivalent.convert_active_objective(Sense.Minimize)
    /// >>> statuses = (Optimality.Unspecified, Optimality.Optimal, Optimality.NotOptimal)
    /// >>> for status in statuses:
    /// ...     assert equivalent.map_active_optimality(status) == status
    /// >>> penalized = Instance.from_components(
    /// ...     decision_variables=[x], objective=x, active_constraints={7: x == 1}, sense=Sense.Minimize
    /// ... )
    /// >>> _ = penalized.to_qubo(uniform_penalty_weight=1.0)
    /// >>> for status in statuses:
    /// ...     assert penalized.map_active_optimality(status) == Optimality.Unspecified
    pub fn map_active_optimality(&self, active: crate::Optimality) -> crate::Optimality {
        self.inner.map_active_optimality(active.into()).into()
    }

    /// Get a specific decision variable by ID
    pub fn get_decision_variable_by_id(&self, variable_id: u64) -> PyResult<DecisionVariable> {
        let var_id = VariableID::from(variable_id);
        let labels = self.inner.variable_labels();
        self.inner
            .decision_variables()
            .get(&var_id)
            .map(|var| {
                DecisionVariable::from_parts(var_id, var.clone(), labels.collect_for(var_id))
            })
            .ok_or_else(|| {
                PyKeyError::new_err(format!("Decision variable with ID {variable_id} not found"))
            })
    }

    /// Get a specific named function by ID
    pub fn get_named_function_by_id(&self, named_function_id: u64) -> PyResult<NamedFunction> {
        let id = NamedFunctionID::from(named_function_id);
        self.inner
            .named_functions()
            .get(&id)
            .map(|named_function| {
                NamedFunction(
                    id,
                    named_function.clone(),
                    self.inner.named_function_labels().collect_for(id),
                )
            })
            .ok_or_else(|| {
                PyKeyError::new_err(format!(
                    "Named function with ID {named_function_id} not found"
                ))
            })
    }

    /// Reduce binary powers in the active objective and constraints.
    ///
    /// For binary variables, $x^n = x$ for any $n \geq 1$, so we can reduce higher powers to linear terms.
    ///
    /// Rewrites the active objective and active regular and Indicator constraint
    /// bodies, using the Instance's variable kinds. OneHot and SOS1 constraints
    /// contain variable sets rather than expression bodies and are unchanged.
    /// These rewrite targets belong to the **Active Formulation** defined on
    /// {class}`~ommx.Instance`. **Interpretation Context** expressions are left
    /// unchanged: named functions, dependency right-hand sides, inactive
    /// constraints, and an existing output objective.
    ///
    /// **Returns:**
    /// ``True`` if a target expression changed, ``False`` otherwise.
    /// A coefficient error in any target expression leaves the entire Instance unchanged.
    ///
    /// # Postconditions
    ///
    /// Reduction preserves labels, constraint contexts, and lifecycle state.
    /// If the active objective changes and no output objective exists, its
    /// original function and sense are retained as the output objective.
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = DecisionVariable.binary(0)
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=[x], objective=x * x * x, active_constraints={}, sense=Sense.Maximize
    /// ... )
    /// >>> assert instance.reduce_binary_power()
    /// >>> assert instance.objective.evaluate({0: 1}) == 1.0
    /// >>> solution = instance.evaluate({0: 1})
    /// >>> assert (solution.sense, solution.objective) == (Sense.Maximize, 1.0)
    /// >>> assert not instance.reduce_binary_power()
    pub fn reduce_binary_power(&mut self) -> OmmxPyResult<bool> {
        Ok(self.inner.reduce_binary_power()?)
    }

    #[staticmethod]
    pub fn load_mps(py: Python<'_>, path: String) -> OmmxPyResult<Self> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let instance = ommx::mps::load(path)?;
        Ok(Self { inner: instance })
    }

    #[doc = include_str!("docstrings/ommx/Instance.save_mps.md")]
    #[pyo3(signature = (path, compress = true))]
    pub fn save_mps(&self, py: Python<'_>, path: String, compress: bool) -> OmmxPyResult<()> {
        let _guard = crate::TRACING.attach_parent_context(py);
        ommx::mps::save(&self.inner, path, compress)?;
        Ok(())
    }

    #[staticmethod]
    pub fn load_qplib(py: Python<'_>, path: String) -> OmmxPyResult<Self> {
        let _guard = crate::TRACING.attach_parent_context(py);
        let instance = ommx::qplib::load(path)?;
        Ok(Self { inner: instance })
    }

    /// Generate folded stack format for memory profiling of this instance.
    ///
    /// This method generates a format compatible with flamegraph visualization tools
    /// like ``flamegraph.pl`` and ``inferno``. Each line has the format:
    /// "frame1;frame2;...;frameN bytes"
    ///
    /// The output shows the hierarchical memory structure of the instance, making it
    /// easy to identify which components are consuming the most memory.
    ///
    /// To visualize with flamegraph:
    ///
    /// 1. Save the output to a file: ``profile.txt``
    /// 2. Generate SVG: ``flamegraph.pl profile.txt > memory.svg``
    /// 3. Open memory.svg in a browser
    ///
    /// **Returns:**
    /// Folded stack format string that can be visualized with flamegraph tools
    ///
    /// # Examples
    ///
    /// >>> from ommx import ConstraintKind, DecisionVariable, Instance, Sense
    /// >>> x = [DecisionVariable.binary(i) for i in range(3)]
    /// >>> instance = Instance.from_components(
    /// ...     decision_variables=x,
    /// ...     objective=x[0] + x[1],
    /// ...     active_constraints={},
    /// ...     sense=Sense.Maximize,
    /// ... )
    /// >>> profile = instance.logical_memory_profile()
    /// >>> isinstance(profile, str)
    /// True
    pub fn logical_memory_profile(&self) -> String {
        self.inner.logical_memory_profile().to_string()
    }
}

#[pyo3_stub_gen::derive::gen_stub_pyclass]
#[pyclass(from_py_object)]
#[derive(Clone)]
pub struct InstanceDescription(pub(crate) ommx::v1::instance::Description);

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl InstanceDescription {
    #[new]
    #[pyo3(signature = (name = None, description = None, authors = None, created_by = None, created = None, license = None, dataset = None))]
    pub fn new(
        name: Option<String>,
        description: Option<String>,
        authors: Option<Vec<String>>,
        created_by: Option<String>,
        created: Option<String>,
        license: Option<String>,
        dataset: Option<String>,
    ) -> Self {
        let mut desc = ommx::v1::instance::Description::default();
        desc.name = name;
        desc.description = description;
        desc.authors = authors.unwrap_or_default();
        desc.created_by = created_by;
        desc.created = created;
        desc.license = license;
        desc.dataset = dataset;
        Self(desc)
    }
    #[getter]
    pub fn name(&self) -> Option<String> {
        self.0.name.clone()
    }

    #[getter]
    pub fn description(&self) -> Option<String> {
        self.0.description.clone()
    }

    #[getter]
    pub fn authors(&self) -> Vec<String> {
        self.0.authors.clone()
    }

    #[getter]
    pub fn created_by(&self) -> Option<String> {
        self.0.created_by.clone()
    }

    #[getter]
    pub fn created(&self) -> Option<String> {
        self.0.created.clone()
    }

    #[getter]
    pub fn license(&self) -> Option<String> {
        self.0.license.clone()
    }

    #[getter]
    pub fn dataset(&self) -> Option<String> {
        self.0.dataset.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "InstanceDescription(name={:?}, description={:?}, authors={:?}, created_by={:?}, created={:?}, license={:?}, dataset={:?})",
            self.0.name,
            self.0.description,
            self.0.authors,
            self.0.created_by,
            self.0.created,
            self.0.license,
            self.0.dataset
        )
    }

    fn __copy__(&self) -> Self {
        self.clone()
    }

    fn __deepcopy__(&self, _memo: Bound<'_, PyAny>) -> Self {
        self.clone()
    }
}

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl Instance {
    /// Set whether an inactive constraint participates in default feasibility checks.
    pub(crate) fn set_constraint_skip_feasibility_check(
        &mut self,
        constraint_id: ConstraintIDInput,
        skip_feasibility_check: bool,
    ) -> OmmxPyResult<()> {
        self.inner
            .set_constraint_skip_feasibility_check(constraint_id.into(), skip_feasibility_check)?;
        Ok(())
    }
    /// Set whether an inactive constraint participates in default feasibility checks.
    pub(crate) fn set_indicator_constraint_skip_feasibility_check(
        &mut self,
        constraint_id: IndicatorConstraintIDInput,
        skip_feasibility_check: bool,
    ) -> OmmxPyResult<()> {
        self.inner.set_indicator_constraint_skip_feasibility_check(
            constraint_id.into(),
            skip_feasibility_check,
        )?;
        Ok(())
    }
    /// Move an active constraint to inactive, preserving its identity and context.
    #[pyo3(signature=(constraint_id, reason, *, skip_feasibility_check=false, **parameters))]
    pub(crate) fn deactivate_one_hot_constraint(
        &mut self,
        constraint_id: OneHotConstraintIDInput,
        reason: String,
        skip_feasibility_check: bool,
        #[gen_stub(override_type(type_repr = "str"))] parameters: Option<HashMap<String, String>>,
    ) -> OmmxPyResult<()> {
        self.inner.deactivate_one_hot_constraint(
            constraint_id.into(),
            reason,
            parameters.unwrap_or_default(),
            skip_feasibility_check,
        )?;
        Ok(())
    }
    /// Activate an inactive constraint.
    pub(crate) fn activate_one_hot_constraint(
        &mut self,
        constraint_id: OneHotConstraintIDInput,
    ) -> OmmxPyResult<()> {
        self.inner
            .activate_one_hot_constraint(constraint_id.into())?;
        Ok(())
    }
    /// Set whether an inactive constraint participates in default feasibility checks.
    pub(crate) fn set_one_hot_constraint_skip_feasibility_check(
        &mut self,
        constraint_id: OneHotConstraintIDInput,
        skip_feasibility_check: bool,
    ) -> OmmxPyResult<()> {
        self.inner.set_one_hot_constraint_skip_feasibility_check(
            constraint_id.into(),
            skip_feasibility_check,
        )?;
        Ok(())
    }
    /// Move an active constraint to inactive, preserving its identity and context.
    #[pyo3(signature=(constraint_id, reason, *, skip_feasibility_check=false, **parameters))]
    pub(crate) fn deactivate_sos1_constraint(
        &mut self,
        constraint_id: Sos1ConstraintIDInput,
        reason: String,
        skip_feasibility_check: bool,
        #[gen_stub(override_type(type_repr = "str"))] parameters: Option<HashMap<String, String>>,
    ) -> OmmxPyResult<()> {
        self.inner.deactivate_sos1_constraint(
            constraint_id.into(),
            reason,
            parameters.unwrap_or_default(),
            skip_feasibility_check,
        )?;
        Ok(())
    }
    /// Activate an inactive constraint.
    pub(crate) fn activate_sos1_constraint(
        &mut self,
        constraint_id: Sos1ConstraintIDInput,
    ) -> OmmxPyResult<()> {
        self.inner.activate_sos1_constraint(constraint_id.into())?;
        Ok(())
    }
    /// Set whether an inactive constraint participates in default feasibility checks.
    pub(crate) fn set_sos1_constraint_skip_feasibility_check(
        &mut self,
        constraint_id: Sos1ConstraintIDInput,
        skip_feasibility_check: bool,
    ) -> OmmxPyResult<()> {
        self.inner.set_sos1_constraint_skip_feasibility_check(
            constraint_id.into(),
            skip_feasibility_check,
        )?;
        Ok(())
    }
}
