# OMMX Python SDK 3.0.x

## Unreleased

### 🛠 Conservative optimality transport after substitution ([#1368](https://github.com/Jij-Inc/ommx/pull/1368))

By default, every successful nonempty {meth}`~ommx.Instance.substitute` or
{meth}`~ommx.ParametricInstance.substitute` call now sets a retained output
objective's `preserves_optimality` to `False`, including one captured by that
call. Reconstructing discrete variables can round their values and reverse
objective ordering, so {meth}`~ommx.Instance.map_active_optimality` returns
`Optimality.Unspecified` for that output objective. Its function and sense are
retained. This conservative rule also applies to simple variable renaming.

If the caller can guarantee ordering preservation, pass
`substitute(assignments, assume_preserves_optimality=True)`. This is a caller
assertion, not a check performed by OMMX, and must cover reconstruction including
discrete rounding at the evaluation tolerances in use. For `ParametricInstance`,
it must hold for every parameter value for which the result will be used.
The guarantee becomes `previous_guarantee and assume_preserves_optimality`.
A newly captured output objective starts with `previous_guarantee=True`.
An assertion for this substitution cannot restore a guarantee lost earlier.

Empty substitutions remain no-ops. Built-in `log_encode` and `unary_encode`
retain their own guarantees but do not restore a flag already set to `False`.
Generic substitution remains an algebraic operation whose equivalence is the
caller's responsibility.

## 3.0.1

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.1-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.1)

### 🛠 Remove duplicate `Py_tp_repr` slot warnings on Python 3.15 ([#1450](https://github.com/Jij-Inc/ommx/pull/1450))

Removed redundant `__repr__` definitions on enum types (`DecisionVariableRole`, `Sense`, `Equality`, `Optimality`, and `Relaxation`) so importing `ommx` on Python 3.15 no longer emits duplicate `Py_tp_repr` slot deprecation warnings. The `repr()` output is unchanged.

## 3.0.0

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0)

The Python SDK and the HiGHS, OpenJij, PySCIPOpt, and Python-MIP adapters
share version `3.0.0`. The SDK requires Python 3.11 or later.

For upgrades from 2.x, see the [v2 to v3 migration guide](../migration/python_sdk_v2_to_v3.md).

### 🛠 Preserve binary bounds in MILP adapters ([#1427](https://github.com/Jij-Inc/ommx/pull/1427))

HiGHS, PySCIPOpt, and Python-MIP now respect binary variables fixed to 0 or 1
by their bounds. Previously, a solver could return the opposite value.
Importing a Python-MIP model with `model_to_instance()` also preserves these bounds.

### 🛠 Preserve sample IDs in mapping inputs ([#1415](https://github.com/Jij-Inc/ommx/pull/1415))

`Samples` accepts mapping types such as `collections.UserDict`.
For example, `Samples(UserDict({7: {0: 37}}))` assigns value 37 to variable 0
in sample 7. A nonempty mapping of variable IDs to numbers describes a
single assignment with sample ID 0.

### 🛠 Read state entries in variable ID order ([#1412](https://github.com/Jij-Inc/ommx/pull/1412))

`State.keys()`, `values()`, `items()`, and the printed representation follow
ascending variable ID order. Keys and values now correspond even when read
from separate accesses to `solution.state`.

### 🛠 Reject unregistered variable IDs in `Instance.substitute` ([#1414](https://github.com/Jij-Inc/ommx/pull/1414))

Register each target and every variable in its replacement expression with the
instance before calling `substitute`. An unknown ID now raises `ValueError`
and leaves the instance unchanged, so it can still generate and evaluate states.

### 🛠 Preserve constraint identity in method chains ([#1406](https://github.com/Jij-Inc/ommx/pull/1406))

Metadata setters on standalone `Constraint`, `IndicatorConstraint`,
`OneHotConstraint`, and `Sos1Constraint` now return the same Python object.
Calling `c.set_name("limit").set_subscripts([1])` updates both fields on `c`,
even when the return value is not assigned. The same correction applies to
`Constraint`'s metadata append methods and `partial_evaluate()`.

### 🛠 Generate test states for unbounded and large variable domains ([#1403](https://github.com/Jij-Inc/ommx/pull/1403))

`Instance.random_state` and `random_samples` remain public test and debugging
utilities, including for solver adapters. They now generate finite values within
variable domains even when interval endpoints lie outside `[-100, 100]` or beyond
the `i64` range. Infinite intervals use a fixed `unbounded_sampling_radius` of 100
around the point in the bound closest to zero, intersected with the bound.
Finite intervals are not restricted by this radius. This fixes
empty-range panics that could also leave the supplied `Rng` unusable.

Interval values whose bound residuals overflow are excluded consistently with
OMMX's domain validation.

These utilities do not guarantee uniform distributions, stable sequences across
versions, constraint feasibility, or successful function evaluation. Infeasible
instances can still be sampled, and different sample groups can have equal states.

### 🛠 Report invalid variable references as ValueError ([#1400](https://github.com/Jij-Inc/ommx/pull/1400))

`Instance` and `ParametricInstance` now raise `ValueError` for undefined variable
references when constructing a model or adding constraints. Setting an
`Instance` objective uses the same exception. Fixed or dependent variables used
in active objectives or constraints, and parameters used as Indicator controls
or OneHot/SOS1 members, also raise `ValueError`. Diagnostics list the offending
IDs for the checked reference set, and failed setters leave the model unchanged.

### 🛠 Keep the SampleSet summary schema consistent for empty results ([#1401](https://github.com/Jij-Inc/ommx/pull/1401))

`SampleSet.summary` always returns `objective` (`float64`) and `feasible`
(`bool`) columns, in that order, with a `uint64` index named `sample_id`.
An empty result now has the same schema, so column selection, boolean filtering,
and concatenation work without a special empty-result branch. Non-empty
summaries also use `uint64` for small sample IDs previously inferred as `int64`.
Candidates tied on feasibility and objective are ordered by ascending sample ID.

### 🛠 Preserve finite bounds in the HiGHS adapter ([#1395](https://github.com/Jij-Inc/ommx/pull/1395))

The HiGHS adapter now preserves finite variable and constraint bounds throughout
model construction and solving, including values at or above `1e20`. Only
explicit infinities represent absent bounds. This fixes large constant
constraints failing before solving with HiGHS 1.16.0 and prevents large finite
bounds on other rows or variables from becoming infinite during translation.
Constant constraints retain their original scale and use HiGHS's configured
feasibility tolerances.

Failed solver calls and model error statuses raise `OMMXHighsAdapterError`
without decoding a solution. Large finite bounds can still cause numerical
failures; these are not reported as `InfeasibleDetected`.

### ⚠ Concrete adapter classes are final ([#1419](https://github.com/Jij-Inc/ommx/pull/1419))

Type checkers now report an error when a class inherits from the HiGHS,
OpenJij SA, PySCIPOpt, or Python-MIP adapter. To implement a custom adapter,
subclass `ommx.adapter.SolverAdapter` or `ommx.adapter.SamplerAdapter`.

### ⚠ OpenJij retains the supplied Instance by reference ([#1418](https://github.com/Jij-Inc/ommx/pull/1418))

When constructing `OMMXOpenJijSAAdapter(instance)` directly, keep `instance`
unchanged until you finish using the adapter, including decoding its results.
If you need to edit the original during sampling, pass `copy.copy(instance)`
to the constructor. The `sample` and `solve` class methods still prepare their
own copy.

### ⚠ Pass a State or mapping for one candidate assignment ([#1413](https://github.com/Jij-Inc/ommx/pull/1413))

APIs accepting a single assignment now require a `State` or a
`Mapping[int, float]`. Convert a list or generator of variable-value pairs
with `State(dict(pairs))`. Tuple keys raise `TypeError`. To supply multiple
candidates, `Samples` still accepts an iterable of assignments.

### 🆕 Construct a Polynomial from a coefficient mapping ([#1421](https://github.com/Jij-Inc/ommx/pull/1421))

`Polynomial(terms={(0, 1): 2.0, (): 1.0})` represents `2 x₀ x₁ + 1`.
The keys contain the variable IDs in each monomial, with `()` for the
constant term. The constructor also accepts other mapping types such as
`collections.UserDict`.

## 3.0.0 Release Candidate 1

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0rc1-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0rc1)

This release candidate follows Beta 9 and targets the stable 3.0.0 release.
The Python SDK and all solver adapter packages use version `3.0.0rc1`.
When upgrading from Beta 9, review the API and evaluation changes below;
when upgrading from v2, start with the migration guide linked above.

### 🛠 Allow zero outside semi-variable bounds ([#1386](https://github.com/Jij-Inc/ommx/pull/1386))

`SemiInteger` and `SemiContinuous` variables now accept zero even when their
stored interval excludes it. This corrects `Solution.feasible` and
`SampleSet.feasible`, including their `feasible_relaxed` counterparts.
For example, a semi-integer variable with `lower=2, upper=4` accepts `0`.
Values within the evaluation tolerance of zero are also accepted; interval
membership and integer requirements still apply to other values.

### 🛠 ⚠ Report infeasible constant constraints through the solver ([#1353](https://github.com/Jij-Inc/ommx/pull/1353))

HiGHS and PySCIPOpt now accept constant regular equalities and inequalities
during adapter construction, including infeasible ones such as `1 <= 0`.
The constraints remain structurally applicable and are passed to the solver,
which determines feasibility using its configured tolerances. When the solver
reports infeasibility, the normal solve/decode path raises `ommx.InfeasibleDetected`.

This changes the Python SDK 2.6.x exception and lifecycle contract. Replace
handlers for `OMMXHighsAdapterError` or `OMMXPySCIPOptAdapterError` around
construction for this case with an `InfeasibleDetected` handler around
`solve()`, `solve_without_preparation()`, or `decode()`.

HiGHS also solves models with no active decision variables using an internal
fixed variable, which does not appear in the decoded OMMX state. Feasible
constant rows are retained and their HiGHS dual values are mapped back to the
corresponding OMMX constraint IDs.

For a constant row at or above HiGHS's infinity threshold, the adapter raises
`infinite_bound` only while registering that row and immediately restores it,
including on failure. Other rows and solver settings retain their usual behavior.

SCIP retains its default reductions. Its `inforunbd` status and HiGHS's
`UnboundedOrInfeasible` status now raise the shared
`ommx.InfeasibleOrUnboundedDetected`, also re-exported from `ommx.adapter`.
Catch this separately from definite infeasibility or unboundedness and choose
whether further analysis is needed. Decoding does not re-solve the problem.

This signal is shared with future Presolve/analysis operations. It preserves
the reported disjunction without treating it as an independently validated
certificate or merely a failure to find a solution. The common detection
semantics are tracked in [#1003](https://github.com/Jij-Inc/ommx/issues/1003);
SDK-owned constant-row simplification and early detection are tracked in
[#1188](https://github.com/Jij-Inc/ommx/issues/1188).

### 🛠 Preserve small QUBO/HUBO coefficients ([#1320](https://github.com/Jij-Inc/ommx/pull/1320))

`Instance.as_qubo_format()` and `as_hubo_format()` now retain nonzero
coefficients and constant offsets regardless of magnitude. Binary-key
aggregation removes only exact zeros, preserving nonzero residuals below
machine epsilon. This also applies to `to_qubo()` and `to_hubo()` after
Preparation. See {meth}`~ommx.Instance.as_qubo_format` for the floating-point
contract.

### Canonical constraint-family names ([#1390](https://github.com/Jij-Inc/ommx/pull/1390))

`str(kind)` for a `ConstraintKind` value and shared diagnostics use lowercase
kebab-case family names: `regular`, `indicator`, `one-hot`, and `sos1`.
Update code that compares these display strings. Typed selectors such as
`ConstraintKind.OneHot` remain unchanged.

### OneHot and SOS1 violation measure ([#1384](https://github.com/Jij-Inc/ommx/pull/1384))

OneHot and SOS1 now report the **largest variable adjustment needed to satisfy
the constraint**, choosing the repair that makes this largest adjustment as
small as possible. For example, repairing OneHot values `(0.9, 0.2, 0)` to
`(1, 0, 0)` changes the variables by `(0.1, 0.2, 0)`, so the violation is `0.2`.

The earlier prerelease summed the adjustments. With the new definition, SOS1
values `(1, 0.00006, 0.00006)` have violation `0.00006` and pass at tolerance
`0.0001`. Mathematically, this measure is the L∞ distance to a satisfying assignment.

OneHot evaluation and propagation now require `0 < atol < 0.5` so the zero and
one neighborhoods do not overlap. This also applies to sample evaluation and
loading saved results containing OneHot rows. Results saved with a OneHot
evaluation tolerance of `0.5` or greater are rejected. The general absolute
tolerance remains unchanged.

### ⚠ Active and inactive constraints ([#1374](https://github.com/Jij-Inc/ommx/pull/1374))

Model `constraints` now contains rows of every role. Use `active_constraints` for active attached handles and `inactive_constraints` for retained inactive rows. Rename `Removed*Constraint` to `Inactive*Constraint`, `relax_*` / `restore_*` to `deactivate_*` / `activate_*`, and `from_components` inputs to `active_*` / `inactive_*`.

On `Instance` and `ParametricInstance`, `constraint_names` becomes `active_constraint_names` and `extract_constraints(name)` becomes `extract_active_constraints(name)`. Their active-only scope and return types are unchanged. `Solution` and `SampleSet` keep their existing names.

Each constraint exposes a `role` property of type `ConstraintRole`. `EVALUATION_ONLY` participates in numerical evaluation; `FEASIBILITY_CHECK` additionally participates in normal feasibility; `ACTIVE` additionally belongs to the Active Formulation. Inactive rows have role `FEASIBILITY_CHECK` by default and `EVALUATION_ONLY` when `skip_feasibility_check=True`. Inactive is the umbrella term for these two roles. Roles describe how a constraint is used, independently of its evaluation stage.

`Solution.feasible` and `SampleSet.feasible` remain properties and check constraints with the `FEASIBILITY_CHECK` or `ACTIVE` role. `feasible_relaxed` remains a property checking active constraints only. Both check variable domains. SampleSet's `best_feasible` and `best_feasible_id` also remain properties; `feasible_ids()` remains a method without arguments. Feasibility queries and sample selection do not take `min_role`.

For `total_violation()` and `constraints_df`, the order is `EVALUATION_ONLY < FEASIBILITY_CHECK < ACTIVE`; `min_role` includes rows at or above the minimum. The default total violation uses `FEASIBILITY_CHECK`, matching the constraints checked by `feasible`; `ACTIVE` matches `feasible_relaxed`. `constraints_df` replaces `removed=` with this selector, defaults to `EVALUATION_ONLY` to include all rows, and always includes `role`. Request `include=["inactive_reason"]` for reasons.

The v1 schema is unchanged and v1 export rejects a true skip flag; use v2 to preserve it. See the [migration guide](../migration/python_sdk_v2_to_v3.md) for the full API mapping.

The `ommx.v2` protobuf format is still pre-release; its version is separate from the Python SDK version. This update does not guarantee compatibility with earlier pre-release v2 data. Field numbers, types, and structure may change, and unchanged field numbers are not a compatibility commitment. `required_features` remains the mechanism for rejecting unsupported semantic extensions.

Indicator result properties and DataFrame columns now use `indicator_on` for the indicator's ON/OFF state at the evaluated candidate, independently of constraint role.

Indicator configuration uses `trigger_value=0` or `trigger_value=1` (the default), replacing the boolean `activate_on_zero`. The integer property and DataFrame column describe when the body applies; `indicator_on` remains the evaluated boolean result. Instance-class clauses use `allowed_indicator_trigger_values`, and unsupported values are reported by `IndicatorTriggerNotAllowed` with `trigger_value` and `allowed_trigger_values`.

OneHot/SOS1 result properties rename `active_variable` to `selected_variable`, including per-sample mappings. DataFrame columns use `selected_variable` and `selected_variable.<sample_id>`. This reports selection at a candidate, independently of variable or constraint membership in the Active Formulation. Evaluation behavior is unchanged.

The Active Formulation also names its variables explicitly: use `active_decision_variables` and `DecisionVariableRole.Active`. The `state_role` value is `"active"`. Adapters consume active variables and active constraints; row-level `used_ids` retain their reference meaning.

### Reject v1 exports that would discard special-constraint results ([#1380](https://github.com/Jij-Inc/ommx/pull/1380))

`to_v1_bytes()` is a compatibility serialization format for older OMMX SDKs;
v3 features that cannot be represented in v1 require `to_v2_bytes()`.
`Solution.to_v1_bytes()` and `SampleSet.to_v1_bytes()` now raise `RuntimeError`
when Indicator, OneHot, or SOS1 results are retained, including Indicators that
are OFF, satisfied constraints, and inactive rows. Use `to_v2_bytes()` to preserve them.
Regular-only v1 exports remain available when they satisfy the other v1 export
restrictions; existing v1 readers retain their behavior.
`from_v1_bytes()` is documented as compatibility import that aims to recover
legacy data without changing its mathematical meaning. Current recovery limits
are explicit; implementation improvements are tracked separately in
[#1381](https://github.com/Jij-Inc/ommx/issues/1381).
See the [migration guide](../migration/python_sdk_v2_to_v3.md) for versioned serialization.

### Preserve reporting expressions during transformations ([#1363](https://github.com/Jij-Inc/ommx/pull/1363))

`Instance.substitute()`, `ParametricInstance.substitute()`, and integer encoding
preserve named functions, inactive constraints, and existing output objectives
as Interpretation Context. Evaluation reconstructs substituted variables before
interpreting these expressions. Substitution rejects targets that are already
fixed or dependent; to change their representation, start from the original
model or substitute the remaining independent variables.

`Instance.partial_evaluate()` also retains named-function expressions. If you
need a simplified standalone expression, call `NamedFunction.partial_evaluate()`
explicitly. See {meth}`~ommx.Instance.substitute` and
{meth}`~ommx.Instance.partial_evaluate` for the reconstruction contract.

### Require Python 3.11 and add Python 3.15 SDK support ([#1343](https://github.com/Jij-Inc/ommx/pull/1343))

The SDK and adapter packages now require Python 3.11 or newer under a shared
support policy that drops end-of-life Python 3.10. The core SDK adds Python 3.15
support with PyO3 0.30.1, and ABI3 wheels now use Python 3.11 as their baseline.
Free-threaded support starts with Python 3.15, the baseline for ABI3t.
On Linux and macOS, the same ABI3t wheel works with both GIL modes
([#1351](https://github.com/Jij-Inc/ommx/pull/1351)).
Python 3.15 support is introduced for the core SDK first; adapter availability
also depends on the underlying solver's Python support.

The SDK now allows pandas 3. PyArrow remains a required runtime
dependency for storing and loading Artifact DataFrames in Parquet format.

### Indicator constraints triggered at zero ([#1373](https://github.com/Jij-Inc/ommx/pull/1373))

Indicators can enforce their body when the controlling binary variable is zero
or one. Use `trigger_value=0` for the zero case; the default remains one.
For example, add an equality that applies only when `z` is zero:

```python
from ommx import Instance

instance = Instance.minimize()
z = instance.new_binary("z")
x = instance.new_binary("x")
instance.add_indicator_constraint((x == 1).with_indicator(z, trigger_value=0))
```

PySCIPOpt and Big-M conversion support both trigger values. Instance classes
can restrict the allowed values, and v2 serialization declares the required
feature for zero-triggered Indicators so unsupported readers reject them.
See the Indicator trigger values section in the
[migration guide](../migration/python_sdk_v2_to_v3.md).

### Reduce binary powers in Indicator bodies ([#1357](https://github.com/Jij-Inc/ommx/pull/1357))

`Instance.reduce_binary_power()` now reduces powers in active Indicator bodies
as well as the active objective and regular constraints. It preserves
Interpretation Context expressions, labels, and constraint context. If
coefficient arithmetic fails, the entire instance remains unchanged.
See {meth}`~ommx.Instance.reduce_binary_power`.

## 3.0.0 Beta 9

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b9-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b9)

### ⚠ Use `ConstraintKind` for constraint families ([#1329](https://github.com/Jij-Inc/ommx/pull/1329))

When migrating from Beta 8, replace `SpecialConstraintKind` and string
selectors such as `"sos1"` with `ConstraintKind` constants. For example,
`constraints.of_kind(ConstraintKind.Sos1)` returns a view with SOS1 ID and
row types, and `constraints_df(kind=ConstraintKind.Sos1)` selects the same
family for a DataFrame.

`Kind`, `ConstraintKind`, and `ProvenanceKind` expose known constants and allow
new kinds in future SDKs. Code that interprets a domain or constraint family
must handle unrecognized values explicitly. Comparison, hashing, integer
conversion, and `Kind.from_pb()` / `Kind.to_pb()` remain available. See
[the migration guide](../migration/python_sdk_v2_to_v3.md) for the numeric scalar extension contract.

`instance.active_constraint_kinds` reports every family with active rows.
`instance.active_special_constraint_kinds` reports only the special families.
Passing `ConstraintKind.Regular` to `lower_special_constraints` raises an error
before any selected family is converted.

For a solution containing OneHot constraint 30, look up its violation by typed ID and select its table by family.

```python
from ommx import ConstraintKind, OneHotConstraintID

solution.constraint_violation(OneHotConstraintID(30))
solution.constraints_df(kind=ConstraintKind.OneHot)
```

### 🆕 Finite-domain decision variables ([#1112](https://github.com/Jij-Inc/ommx/pull/1112))

{class}`~ommx.DecisionVariable` can now represent an exact, explicitly
enumerated numeric domain. Use {meth}`~ommx.Instance.new_finite_domain` while
building an Instance incrementally, or {meth}`~ommx.DecisionVariable.finite_domain`
when constructing components with explicit IDs.

```python
from ommx import DecisionVariable, Instance

instance = Instance.minimize()
x = instance.new_finite_domain([0.1, 0.3, 0.5, 1.0], name="x")

assert x.kind == DecisionVariable.FINITE_DOMAIN
assert x.values == [0.1, 0.3, 0.5, 1.0]
instance.objective = x
assert instance.evaluate({x.id: 0.3}).feasible
assert not instance.evaluate({x.id: 0.4}).feasible
```

The value set must be non-empty and contain unique, finite numbers. OMMX
preserves the exact set through evaluation, sampling, and v1/v2 serialization.
The bounds give its minimum and maximum. MPS export rejects an active
finite-domain variable because bounds cannot represent an arbitrary set of allowed values.
See {meth}`~ommx.DecisionVariable.finite_domain` for the domain and DataFrame representation.

## 3.0.0 Beta 8

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b8-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b8)

### 🛠 Map HiGHS dual values to constraint IDs ([#1300](https://github.com/Jij-Inc/ommx/pull/1300))

HiGHS now records each generated solver row's OMMX constraint ID. Dual values
remain associated with the correct constraints when IDs are sparse or feasible
constant constraints are omitted from the solver model.

### 🛠 Report generated constraint ID exhaustion as an error ([#1269](https://github.com/Jij-Inc/ommx/pull/1269))

Single and bulk OneHot/Indicator lowering now raises `RuntimeError` instead of
panicking when there are not enough regular-constraint IDs for the generated
rows. Each bulk conversion checks the total required capacity before changing
the instance. The last available ID remains usable, and conversions producing
no rows do not require free IDs.

### 🛠 Preserve SCIP initial solutions for quadratic objectives ([#1273](https://github.com/Jij-Inc/ommx/pull/1273))

SCIP's objective auxiliary is now initialized from the supplied variable values,
so a feasible initial point also satisfies the adapter's quadratic-objective
formulation. This applies to `State`, ID-keyed values, and `NamedState` inputs,
including partial inputs whose omitted solver coordinates start at zero.

### 🛠 Batch integer encoding before penalty construction ([#1253](https://github.com/Jij-Inc/ommx/pull/1253))

`Instance.prepare()` now applies integer encoding after slack conversion and
before fixed penalties. `to_qubo()` and `to_hubo()` use this order, so constraints
are rewritten before their squares expand the objective. Acyclic substitution
resolves assignment dependencies and visits each polynomial's terms once.

Constraints deactivated by the penalty phase now store their encoded expressions.
Their evaluated values and the original output objective are preserved through
decision-variable reconstruction. See {meth}`~ommx.Instance.prepare`.

### ⚠ Unique constraint numbers across families ([#1309](https://github.com/Jij-Inc/ommx/pull/1309))

Constraint numbers are now unique across regular, Indicator, OneHot, and SOS1
constraints, including inactive constraints, within each `Instance` or
`ParametricInstance`. Automatic additions and transformations allocate from this
shared space. Evaluation preserves the identities in `Solution` and `SampleSet`.

Constructors and protobuf loading reject cross-family collisions without automatic
renumbering. Data created during the 3.0.0 beta period may therefore no longer load
if it contains duplicate numbers. See {class}`~ommx.Instance`.

### ⚠ Typed constraint IDs and native result queries ([#1289](https://github.com/Jij-Inc/ommx/pull/1289))

`Instance`, `ParametricInstance`, `Solution`, and `SampleSet` expose all
constraint families through a live `.constraints` collection:

```python
from ommx import ConstraintID

rows = solution.constraints
row = rows[ConstraintID(7)]
frame = solution.constraints_df(kind="regular")
```

Collections retain their owner and fetch a row only when indexed by a typed ID.
Integer keys are rejected. Model values are attached handles; result values are
individual snapshots including retained inactive constraints and their metadata.
The family-specific model properties are consolidated into `.constraints` and
`.removed_constraints`; `get_constraint_by_id`, `get_removed_constraint_by_id`,
and result `constraint_ids` are replaced by indexing and iteration. Use `.detach()`
on an attached row when an independent model snapshot is needed. `constraints_df`
and all four constraint metadata DataFrame methods require keyword-only `kind`
on every root. There is no `get_constraints` method.

`SampleSet.summary_with_constraints` is removed. Use `summary` for sample objectives
and overall feasibility, and `constraints` or `constraints_df(kind=...)` for constraint results.

`constraints.of_kind("sos1")` returns a live `ConstraintFamilyView` with concrete
key and row types. It accepts the same kind strings as `constraints_df`, promotes
integer lookups to the selected family, and rejects IDs of another family.
The same filtering is available on model `removed_constraints` and result collections.

Constraint IDs now retain their family throughout model and result APIs,
transformations, diagnostics, provenance, and DataFrames: `ConstraintID`,
`IndicatorConstraintID`, `OneHotConstraintID`, and `Sos1ConstraintID`. Inputs whose
family is fixed automatically promote integers; IDs from other families are
rejected. Returned IDs and dictionary keys are always typed. Different families
never compare equal, and IDs have no `int()` or integer-index conversion.
`constraint_violation(id)` selects the family from the typed ID and rejects bare
integers. Variable and sample IDs remain integers; wire formats are unchanged.

See {class}`native result queries <ommx.EvaluatedConstraintCollection>`
and the [migration guide](../migration/python_sdk_v2_to_v3.md).

Heterogeneous queries use the extensible `ConstraintIDBase` and `ConstraintView`
types, so adding a special-constraint family does not change their public
return types. Concrete-ID indexing keeps precise overloads. Solver consumers
explicitly reject unsupported families instead of silently omitting constraints.

Attached rows compare by owner identity and typed ID; inactive and result rows
compare their snapshot data and metadata. Collections and their views use that
row equality. Typed IDs support `copy` and `deepcopy`, and `.get()` preserves
both the concrete row type and the default value's type. Invalid lookup keys
report the required typed-ID input without exposing internal enum extraction.

On `Instance` and `ParametricInstance`, `extract_active_constraints(name)` searches
every family of active constraints and returns attached objects keyed by subscript
tuples. On `Solution` and `SampleSet`, `extract_constraints(name)` searches every
family and returns nonnegative violations. **Regular constraints
now return violations instead of signed function values.** Parameters are ignored,
as in variable extraction; duplicate subscripts across families raise `ValueError`.

`Instance` and `ParametricInstance` provide `active_constraint_names: set[str]`;
`Solution` and `SampleSet` provide `constraint_names: set[str]`. Each name query
has the same scope as its corresponding extraction method.
`ParametricInstance.decision_variable_names` lists variable
names without including parameters. Unnamed rows are excluded and names are deduplicated.

### 🆕 Create states from variable names and subscripts ([#1273](https://github.com/Jij-Inc/ommx/pull/1273))

`Instance.state_from_named_values()` resolves a `NamedState` against the target
instance's variable IDs, so initial values can be reused after rebuilding a model:

```python
state = instance.state_from_named_values({"x": {(0,): 1.0, (1,): 4.0}})
```

Unknown keys raise `KeyError`; ambiguous name/subscript pairs raise `ValueError`.
Keys that collide after string or integer normalization also raise `ValueError`.
The SCIP adapter also accepts `NamedState` directly through `initial_state`.
See {meth}`~ommx_pyscipopt_adapter.OMMXPySCIPOptAdapter.solve`
for a SCIP example.

### 🆕 Discover the bundled coding-agent plugin and skill ([#1264](https://github.com/Jij-Inc/ommx/pull/1264))

`uv run ommx plugin path` and `uv run ommx plugin marketplace path` expose the
bundled plugin and its local Claude Code marketplace. `uv run ommx skill path`
prints the skills parent; `uv run ommx skill path ommx` prints the individual
skill directory. The CLI embeds the bundle with Agent Plugins and Claude Code
manifests, and materializes it in a cache keyed by its contents and CLI version.
The current `SKILL.md` is a
distribution placeholder; OMMX usage guidance will be provided separately.
See [Install OMMX Agent Plugins and Skills](../how_to/agent_skills.md)
for installation and updates.

### 🆕 Run the OMMX CLI from the Python SDK ([#1263](https://github.com/Jij-Inc/ommx/pull/1263))

Installing the Python SDK now provides the `ommx` command. In a uv project
that depends on `ommx`, run:

```bash
uv run ommx --help
uv run ommx list
```

The console script shares argument parsing, command execution, and terminal
output with the Rust executable, including `OMMX_LOCAL_REGISTRY_ROOT` support.
`inspect` now prints JSON object keys in a stable order. See
[Install and Run the OMMX CLI](../how_to/cli.md) for installation options and
{ref}`Local Registry cleanup workflow <experiment-cleanup-workflow>` for registry
management.

## 3.0.0 Beta 7

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b7-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b7)

### 🛠 Build HiGHS models without running the solver ([#1237](https://github.com/Jij-Inc/ommx/pull/1237))

Constructing `OMMXHighsAdapter(instance)` now only builds the model. Previously,
setting a nonconstant objective ran the solver before constraints had been added.
Constant objectives now also retain their value and minimization/maximization
sense in the HiGHS model.

Use `OMMXHighsAdapter.solve(instance)` for model construction, solving, and
solution recovery, or call `adapter.solver_input.run()` to solve a constructed
model. See the {class}`HiGHS Adapter Reference <ommx_highs_adapter.OMMXHighsAdapter>` for a complete example.

When assembling long linear objectives and constraints, the adapter now adds
terms without repeatedly copying the accumulated expression.

### 🆕 Remove Python version upper bounds from adapter packages ([#1245](https://github.com/Jij-Inc/ommx/pull/1245))

The HiGHS, PySCIPOpt, and OpenJij adapter packages no longer declare a `<3.14`
Python requirement. All four adapter packages, including Python-MIP, now declare
`requires-python = ">=3.10"`.

Python 3.14 installations are therefore no longer blocked by those adapters'
own metadata. Installation still requires compatible versions of OMMX, the
solver, and other dependencies for your Python version and platform.

## 3.0.0 Beta 6

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b6-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b6)

### 🛠 Correct quadratic coefficients when importing QPLIB ([#1208](https://github.com/Jij-Inc/ommx/pull/1208))

QPLIB models now produce the intended quadratic objective and constraints.
Previously, quadratic contributions were doubled because the importer omitted
the format's factor of `1/2`. This could change objective values and cause a
published feasible solution to be reported as infeasible.

If you used {meth}`~ommx.Instance.load_qplib` to create a saved model, reimport
it from the original `.qplib` file. `ommx.dataset.qplib` now loads the corrected
distribution published with OMMX 2.8.0, even if the older distribution is cached.
See the {func}`~ommx.dataset.qplib`.

### 🛠 Preserve binary variables when importing MPS and MIPLIB ([#1202](https://github.com/Jij-Inc/ommx/pull/1202), [#1205](https://github.com/Jij-Inc/ommx/pull/1205))

Some MPS files mark variables as integers without explicitly listing their
bounds. {meth}`~ommx.Instance.load_mps` and `ommx.mps.load_file()` now interpret
these variables as binary (`0` or `1`), following the Gurobi/HiGHS convention.
Previously, they were treated as general integers with no upper bound, which
could change the problem being solved. Explicit bounds in the file still take
precedence.

Reimport affected saved models from the original MPS file.
`ommx.dataset.miplib2017` now loads the corrected MIPLIB distribution published
with OMMX 2.7.0, even if the older distribution is cached. See the
{func}`~ommx.dataset.miplib2017`.

### 🛠 Consistent tolerance for variable bounds and constraints ([#1192](https://github.com/Jij-Inc/ommx/pull/1192))

Checking whether a value is within its variable bounds now uses the same
absolute-tolerance rule as checking an inequality constraint. This also applies
when determining the allowed integer or binary values within a bound.
Results close to a bound may differ from earlier prereleases. See
{meth}`~ommx.Bound.contains` for the exact rules.

### 🛠 Use enums consistently for variable kinds ([#1196](https://github.com/Jij-Inc/ommx/pull/1196))

{class}`~ommx.DecisionVariable` now accepts and returns {class}`~ommx.Kind`
values consistently, restoring the behavior of v2. If your v3 prerelease code
passes a raw integer as the variable kind, replace it with an enum member such
as `Kind.Binary` or `Kind.Integer`. Existing convenience constructors such as
`DecisionVariable.binary()` and aliases such as `DecisionVariable.BINARY`
remain available. See the [migration guide](../migration/python_sdk_v2_to_v3.md).

### ⚠ Violation values for all special constraints and unified feasibility ([#1213](https://github.com/Jij-Inc/ommx/pull/1213))

All special constraints — Indicator, OneHot, and SOS1 — now have a nonnegative
violation value, so you can inspect how much each constraint is violated.
For every constraint type, including regular constraints, feasibility is now
determined by the same rule: **`violation <= atol`**. This rule applies to each
constraint individually.

Indicator constraints use the inner constraint's violation when enabled and
zero when disabled. OneHot (exactly one member is `1` and the rest are `0`) and
SOS1 (at most one member is nonzero) measure the smallest total absolute change
to member values needed to satisfy the constraint. Tolerance applies to that
total, so a group of small deviations can now be infeasible even if each was
previously accepted.

To migrate your code, use {meth}`~ommx.Solution.total_violation` in place of
`total_violation_l1()`; `total_violation_l2()` has been removed. The total sums
violations of regular, Indicator, OneHot, SOS1, and inactive constraints.

```python
# Beta 6 syntax. See the migration guide for the current typed-ID API.
solution.total_violation()
solution.constraint_violation(30, kind="one_hot")  # existing OneHot constraint ID
solution.constraints_df(kind="sos1")[["feasible", "violation"]]
```

For individual constraints, replace `EvaluatedConstraint.feasible` with
`is_feasible(atol=...)` and call `SampledConstraint.feasible(atol=...)` as a
method. Pass `solution.feasibility_atol` or `sample_set.feasibility_atol` to use
the tolerance from the original evaluation. Solution and SampleSet feasibility
properties remain available.

SampleSet feasibility and best-feasible selection also check variable bounds
and kinds, matching the extracted Solution. These variable checks do not add to
`total_violation()`: a zero total alone does not prove that a solution is feasible.

When saving results with a custom tolerance or special constraints, use v2
serialization. Legacy v1 export recomputes feasibility at the SDK default
tolerance for the regular constraints and variable values it retains.
See the {ref}`migration guide <constraint-violation-migration>` for details.

### ⚠ Convert Big-M formulations to SOS1 constraints in batches ([#1197](https://github.com/Jij-Inc/ommx/pull/1197), [#1223](https://github.com/Jij-Inc/ommx/pull/1223), [#1221](https://github.com/Jij-Inc/ommx/pull/1221))

If your model expresses “at most one variable is nonzero” using binary
selectors and Big-M inequalities, {meth}`~ommx.Instance.promote_sos1_big_m`
can replace that formulation with an explicit SOS1 constraint after checking
that it describes the same mathematical problem.

The request now groups multiple formulations, keyed by the ID of each
constraint limiting the sum of selectors. For an existing formulation
`x[2] + x[3] <= 1` with binary members and regular constraint ID `202`:

```python
from ommx import Sos1BigMPromotionRequest, Sos1BigMSelectorClaim

request = Sos1BigMPromotionRequest({
    202: {
        2: Sos1BigMSelectorClaim.reused(),
        3: Sos1BigMSelectorClaim.reused(),
    },
})
report = instance.promote_sos1_big_m(request)
print(report.promoted)    # source constraint ID -> new SOS1 constraint ID
print(report.rejections)  # source constraint ID -> reason for rejection
```

The default `mode="best_effort"` applies independent valid formulations and
reports rejected ones. Use `mode="strict"` to require every formulation to
succeed; a rejection raises {class}`~ommx.Sos1BigMPromotionBatchRejectedError`
and leaves the entire instance unchanged.

Remove the former `atol` argument. Conversion now checks mathematical
equivalence independently of evaluation tolerance. It also derives tighter
variable bounds from the supplied Big-M inequalities and applies them together
with each successful conversion. For example, `0 <= y <= 10` and `y <= 3*z`
with binary `z` allow the upper bound of `y` to become `3`.
The objective and feasible assignments of the original variables are preserved,
but violation values and decisions near a numerical tolerance boundary can differ.
See {meth}`~ommx.Instance.promote_sos1_big_m` for requests with
separate selector variables and full migration examples.

### 🆕 Tighten variable bounds using linear constraints ([#1220](https://github.com/Jij-Inc/ommx/pull/1220))

You can now narrow variable bounds using information already present in your
constraints. For example, for integer variables, `x + y <= 7` and `y >= 2`
imply `x <= 5`:

```python
from ommx import DecisionVariable, Instance, Sense

x = DecisionVariable.integer(0, lower=0, upper=10)
y = DecisionVariable.integer(1, lower=2, upper=10)
instance = Instance.from_components(
    decision_variables=[x, y], objective=x,
    constraints={100: x + y <= 7}, sense=Sense.Minimize,
)
changed = instance.tighten_bounds_simultaneously_once()
assert changed[0].upper == 5
```

The method updates the instance and returns a dictionary of changed variable
IDs and their new bounds. To use selected constraints, call
`instance.tighten_bounds_simultaneously_once_using_constraints({100})`.
Each call makes one pass using the bounds at entry; call again to propagate
new bounds through other constraints.

Only supported linear constraints are used. Nonlinear constraints, composed
expressions, special constraints, and linear constraints with more than
`max_terms` variable terms (default: 32) are skipped. Numerical rounding can
affect feasibility near tolerance boundaries. See
{meth}`~ommx.Instance.tighten_bounds_simultaneously_once_using_constraints`
for supported variable types and tolerance behavior.

### 🆕 Read published QPLIB solutions ([#1208](https://github.com/Jij-Inc/ommx/pull/1208))

Load a published `.sol` file and evaluate it against the matching problem to
check its objective value and feasibility:

```python
from ommx import Instance, State

instance = Instance.load_qplib("QPLIB_0018.qplib")
state = State.load_qplib_solution(
    "QPLIB_0018.sol", num_variables=len(instance.decision_variables)
)
solution = instance.evaluate(state, atol=1e-8)
```

Variables omitted from the solution file receive zero. The reported `objvar`
is not treated as a variable; evaluation computes the objective from the model.
`ommx.qplib.load_solution` is also available. See the
{func}`~ommx.qplib.load_solution` for supported files.

### 🆕 A shared exception for Rust extension transfers ([#1216](https://github.com/Jij-Inc/ommx/pull/1216))

If an external Rust extension cannot transfer an OMMX object to the Python SDK,
you can catch {class}`~ommx.BridgeError`. It covers incompatible transfer
protocols and registration or transfer failures, including failures from
independently built extensions. Transfer failures preserve the original Python
exception in `__cause__`. A missing SDK or required bridge API raises
`ImportError`.

## 3.0.0 Beta 5

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b5-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b5)

### 🛠 Inclusive `atol` boundaries ([#1181](https://github.com/Jij-Inc/ommx/pull/1181))

Absolute-tolerance comparisons now include the exact boundary consistently.
Equality residuals are feasible when $|f(x)| \leq \mathtt{atol}$, while
inequality residuals are feasible when $f(x) < 0$ or
$|f(x)| \leq \mathtt{atol}$. The same rule is used by scalar and sample
evaluation, regular and Indicator constraints, `Solution` and `SampleSet`
validation, and v1/v2 deserialization.

Function zero-sensitive operations, Indicator activation, OneHot and SOS1
classification, discrete solver-state canonicalization, and fixed-value
consistency checks also include values exactly `atol` from their target.
Values just outside the boundary remain outside. APIs that own finite-value
validation continue to reject NaN and infinity before reporting domain or
consistency errors.

### 🛠 Canonical solver states during evaluation ([#1174](https://github.com/Jij-Inc/ommx/pull/1174), [#1181](https://github.com/Jij-Inc/ommx/pull/1181))

{meth}`~ommx.Instance.populate_state`, {meth}`~ommx.Instance.evaluate`, and
{meth}`~ommx.Instance.evaluate_samples` now canonicalize finite supplied
coordinates that are neither fixed nor dependent, as well as values derived for
dependent targets, according to each decision-variable kind and the caller's
`atol`. For those coordinates, Binary values whose distance from `0` or `1` is
at most `atol`, and Integer or SemiInteger values whose distance from an integer
is at most `atol`, are stored as the corresponding exact discrete value,
including values exactly at the tolerance boundary. Kind and bound feasibility
continue to be checked separately under their existing rules. Continuous and
SemiContinuous values are never rounded. Other
finite values are preserved so a returned {class}`~ommx.Solution` can report
their feasibility, while non-finite state values remain rejected.

A caller-supplied fixed or dependent value remains a consistency assertion.
After validation, the returned state uses the Instance-owned fixed value
unchanged or the dependency-derived value canonicalized for its target kind.
Dependencies are evaluated from canonicalized inputs, so an explicitly supplied
dependent assertion computed from the raw solver vector can now be rejected if
it is not within `atol` of that derived value. Scalar and sample evaluation use
the same rule while preserving SampleID membership.

{meth}`~ommx.Instance.partial_evaluate` applies the same rule to its validated
input before special-constraint propagation, expression substitution, and
constant dependency evaluation. Evaluating the rewritten Instance therefore
uses the same canonical coordinates as directly evaluating the original
Instance. Existing Instance-owned fixed values remain unchanged, and values
outside partial evaluation's existing kind and bound acceptance contract remain
rejected.

### ⚠ Composed `Function` operations ([#1158](https://github.com/Jij-Inc/ommx/pull/1158), [#1178](https://github.com/Jij-Inc/ommx/pull/1178), [#1181](https://github.com/Jij-Inc/ommx/pull/1181), [#1184](https://github.com/Jij-Inc/ommx/pull/1184))

{class}`~ommx.Function` can now represent composed expressions as well as
compact polynomials. Python users can construct absolute values, sign
functions, minima, maxima, divisions, and signed 32-bit integer powers directly:

```python
from ommx import DecisionVariable, Function

x = Function(DecisionVariable.continuous(1))
y = Function(DecisionVariable.continuous(2))
z = Function(DecisionVariable.continuous(3))

f = abs(x - 2).maximum(y) / (z + 1)
g = f**2
h = f.powi(-2)
```

Use {meth}`~ommx.Function.signum`, {meth}`~ommx.Function.minimum`, and
{meth}`~ommx.Function.maximum` for the named operations. `f**n` and
{meth}`~ommx.Function.powi` are equivalent; floating-point or function-valued
exponents and reverse exponentiation are not supported. At evaluation,
`abs(value) <= atol` is classified as zero, including the boundary: `signum`
returns `0`, while division by such a denominator and raising such a value to a
negative integer power raise `ValueError`. Composed expressions are serialized
as flat reverse Polish notation (RPN) instruction sequences in OMMX protobuf
payloads. All bundled adapters—HiGHS, Python-MIP, PySCIPOpt, and OpenJij—
currently declare polynomial-only input classes and therefore reject composed
expressions in the function positions they accept.

Zero-sensitive `Signum`, `Div`, and negative `Powi` nodes are retained through
construction, substitution, and partial evaluation so that a later evaluation
call supplies the `atol` that determines their result or domain error. In
particular, dividing a `Function` by a constant or coefficient remains a
composed expression. `Function.evaluate_bound(..., atol=...)` applies the same
zero classification to interval bounds. Indicator Big-M conversion,
special-constraint lowering, and integer-slack conversion also accept an
optional `atol=` for bounds they derive. This aligns zero-sensitive Function
body evaluation; algebraic lowering still assumes exact discrete values and
does not canonicalize approximate solver output near 0 or 1. Omitting `atol`
uses `DEFAULT_ATOL`. Integer-slack conversion classifies an inequality with the
same inclusive rule used by evaluation, $f(x) < 0$ or
$|f(x)| \leq \mathtt{atol}$, before coefficient normalization, so a small
positive value is not silently reclassified by scaling. Exact polynomial
normalization retains every finite nonzero coefficient and does not apply an
implicit tolerance-based cleanup. A future approximate-cleanup API would be
separate and explicit. Subtraction follows the same canonicalization as
addition with a negated right-hand side, so `x - (-y)` compacts to a polynomial
when possible and coefficient overflow is raised immediately as `ValueError`.

Because a `Function` is no longer necessarily a polynomial,
{meth}`~ommx.Function.degree` and {meth}`~ommx.Function.num_terms` return
`None` for composed expressions. Polynomial-term accessors and
{meth}`~ommx.Function.content_factor` raise `TypeError` instead of treating a
composed expression as an empty polynomial. See the
{class}`Function API Reference <ommx.Function>` for operation ordering,
evaluation errors, and serialization details.

The instance-class API now names that polynomial requirement explicitly. This
is a breaking rename from the API published in Python SDK 3.0.0 Beta 4:

| Before | After |
|---|---|
| `DegreeBound` | `PolynomialRequirement` |
| `DegreeBound.at_most(n)` | `PolynomialRequirement.at_most(n)` |
| `DegreeBound.unbounded()` | `PolynomialRequirement.any_degree()` |
| `bound.maximum` | `requirement.maximum_degree` |
| `bound.includes(degree)` | `requirement.accepts_degree(degree)` |
| `objective_degree_bound` | `objective_polynomial_requirement` |
| `regular_constraint_degree_bounds` | `regular_constraint_polynomial_requirements` |
| `indicator_constraint_degree_bounds` | `indicator_body_polynomial_requirements` |

`PolynomialRequirement.any_degree()` accepts a polynomial of any degree; it
does not admit a composed, non-polynomial `Function`.

### 🆕 Checked SOS1 Big-M promotion ([#1186](https://github.com/Jij-Inc/ommx/pull/1186))

An {class}`~ommx.Sos1Constraint` allows at most one member to be
non-zero. A {meth}`Big-M formulation <ommx.Instance.promote_sos1_big_m>` represents this
condition with binary selectors, member-selector link constraints, and a
selector-cardinality constraint.

A {class}`~ommx.Sos1BigMPromotionRequest` claims that the current `Instance`
contains such a formulation. This is an independent transformation request,
not a rollback or inverse of lowering. The promotion checker verifies that the
current variables, domains, and rows satisfy sufficient conditions that justify
replacing the claimed formulation rows with a first-class SOS1 constraint.

```python
from ommx import Sos1BigMPromotionRequest, Sos1BigMSelectorClaim

request = Sos1BigMPromotionRequest({
    102: {
        0: Sos1BigMSelectorClaim.reused(),
        1: Sos1BigMSelectorClaim.fresh(10, upper_link=100, lower_link=101),
    },
})
report = instance.promote_sos1_big_m(request, mode="strict")
sos1_id = report.promoted[102]
```

The example uses the current strict-batch call shape for one request. If the
claimed formulation fails validation,
{class}`~ommx.Sos1BigMPromotionBatchRejectedError` is raised and the `Instance`
remains unchanged. The returned {class}`~ommx.Sos1BigMPromotion` is a batch
report whose `promoted` map identifies the new SOS1 constraint. Membership,
selector reconstruction, and inactive rows can be queried from the Instance.

### 🆕 Incremental constructors for interval-domain variables ([#1185](https://github.com/Jij-Inc/ommx/pull/1185))

{class}`~ommx.Instance` can now create every existing interval-domain decision
variable kind while assigning numeric IDs automatically. In addition to
{meth}`~ommx.Instance.new_binary`, use
{meth}`~ommx.Instance.new_integer`,
{meth}`~ommx.Instance.new_continuous`,
{meth}`~ommx.Instance.new_semi_integer`, or
{meth}`~ommx.Instance.new_semi_continuous`:

```python
from ommx import Instance

instance = Instance.minimize()
count = instance.new_integer("count", lower=0, upper=10)
amount = instance.new_continuous("amount", lower=0)
batch = instance.new_semi_integer("batch", lower=2, upper=10)
rate = instance.new_semi_continuous("rate", lower=0.5, upper=4)
```

Each method returns an {class}`~ommx.AttachedDecisionVariable` that can be used
directly in expressions. `name` remains the optional positional argument, while
`subscripts`, `parameters`, and `description` are keyword-only. The four new
methods also accept keyword-only `lower` and `upper` bounds. `new_integer` and
`new_semi_integer` additionally accept keyword-only `atol`; omitting it uses the
current default returned by {func}`~ommx.get_default_atol`. For these two
methods, a finite lower endpoint is normalized to `ceil(lower - atol)` and a
finite upper endpoint to `floor(upper + atol)`. If the normalized interval has
no integer, `new_integer` raises `ValueError`, while `new_semi_integer` retains
its zero alternative as `[0, 0]`. See the {class}`~ommx.Instance`
API Reference for the incremental workflow.

Each constructor validates the complete variable definition before committing
the row and modeling label together to the {class}`~ommx.Instance`. An invalid
bound or tolerance, or a maximum existing decision-variable ID of `2**64 - 1`
that prevents assignment of a larger automatic ID, leaves no partial variable
or label behind.

## 3.0.0 Beta 4

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b4-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b4)

### ⚠ `solve()` and `sample()` now prepare inputs automatically ([#1166](https://github.com/Jij-Inc/ommx/pull/1166))

`SolverAdapter.solve()` and `SamplerAdapter.sample()` now apply the Adapter's
recommended Preparation before execution and leave the supplied
{class}`~ommx.Instance` unchanged. Applications that customize Preparation
should prepare the Instance in place and call
`solve_without_preparation()` or `sample_without_preparation()` instead.

The breaking changes that require updates to existing code are:

- `OMMXOpenJijSAAdapter.sample(..., initial_state=...)` and
  `OMMXOpenJijSAAdapter.solve(..., initial_state=...)` are no longer accepted.
  Prepare the Instance explicitly, then call
  `OMMXOpenJijSAAdapter.sample_without_preparation(instance, initial_state=...)`
  or `OMMXOpenJijSAAdapter.solve_without_preparation(instance, initial_state=...)`.
- Custom Adapters must implement `solve_without_preparation()` or
  `sample_without_preparation()` and move backend execution there. If
  Adapter-specific options remain available on `solve()` or `sample()`, those
  methods prepare a copy and forward the options to the preparation-free
  method.

HiGHS and Python-MIP omit dual values when the Adapter input has an
`output_objective`. See the
[Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) for
the two calling workflows.

### ⚠ Preserve input objectives across solver Preparation ([#1167](https://github.com/Jij-Inc/ommx/pull/1167))

`to_qubo()` and `to_hubo()` now leave the active `Instance` as the minimization
energy used by a solver, while `Solution` and `SampleSet` retain the objective
semantics exposed by the input instance:

```python
from ommx import DecisionVariable, Instance, Sense

x = DecisionVariable.binary(0)
instance = Instance.from_components(
    sense=Sense.Maximize,
    objective=x,
    decision_variables=[x],
    constraints={0: x == 1},
)

instance.to_qubo(uniform_penalty_weight=2.0)
state = {0: 0.0}

assert instance.sense == Sense.Minimize
assert instance.objective.evaluate(state) == 2.0
assert instance.evaluate(state).sense == Sense.Maximize
assert instance.evaluate(state).objective == 0.0
assert instance.evaluate_samples({0: state}).sense == Sense.Maximize
assert instance.evaluate_samples({0: state}).objectives[0] == 0.0
```

This is a breaking correction from the latest stable Python SDK, whose drivers
restored the active sense and used
the penalized solver energy as the evaluated objective. The returned QUBO/HUBO
coefficients keep the same meaning.

An `Instance` or `ParametricInstance` with an explicit output objective cannot
be represented losslessly by the v1 wire format. Its `to_v1_bytes()` method
therefore raises `RuntimeError`; use `to_v2_bytes()` for these models.

Penalty rewrites also map solver-reported optimality conservatively: when an
active-formulation proof does not transport, evaluated output remains
`Optimality.Unspecified`. Executable postconditions are documented on
{meth}`~ommx.Instance.to_qubo`, {meth}`~ommx.Instance.to_hubo`,
{meth}`~ommx.Instance.evaluate`, and
{meth}`~ommx.Instance.evaluate_samples`. See the
[Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) for
the explicit Preparation workflow.

### ⚠ Adapter applicability is defined only by `INPUT_CLASS` ([#1163](https://github.com/Jij-Inc/ommx/pull/1163))

`SolverAdapter.check_applicability()` and `require_applicable()` now use
`INPUT_CLASS` membership as the complete applicability condition. The secondary
adapter-owned precondition layer has been removed, including
`AdapterPreconditionViolation`, `ConstraintRef`, `_check_preconditions()`, and
the `preconditions_checked` and `precondition_violations` report fields.

Both methods now return `InstanceClassMembershipReport` directly, and the
`AdapterApplicabilityReport` wrapper has been removed. Replace
`report.is_applicable` with `report.is_member` and `report.input_membership`
with `report`. For `AdapterNotApplicableError`, `error.report` is the membership
report itself and the Adapter identity is available as `error.adapter`.

Adapter implementations must express every accepted-model condition in
`INPUT_CLASS`. Converter-local representation checks and backend limits remain
in the solver-input construction path; their failures are conversion or backend
errors rather than `AdapterNotApplicableError`. In particular, OpenJij signed-ID
and finite-coefficient validation now occurs when sampler input is built. See
{class}`~ommx.InstanceClass` and the
{mod}`Adapter Reference <ommx.adapter>` for the
responsibility boundary.

### Adapter input classes are required ([#1160](https://github.com/Jij-Inc/ommx/pull/1160))

Concrete `SolverAdapter` and `SamplerAdapter` implementations must declare
`INPUT_CLASS` as a non-optional `ClassVar[InstanceClass]`; `None` is not a valid
declaration. In-repository adapters now expose `InstanceClass` directly, so
callers can pass `Adapter.INPUT_CLASS` to {meth}`~ommx.Instance.prepare` without
an `is not None` guard. A missing declaration still produces a clear `TypeError`
when applicability is checked. See the {mod}`Adapter Reference <ommx.adapter>`
for the complete contract.

## 3.0.0 Beta 3

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b3-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b3)

### 🛠 Model and sample errors follow caller ownership ([#1104](https://github.com/Jij-Inc/ommx/pull/1104), [#1105](https://github.com/Jij-Inc/ommx/pull/1105), [#1107](https://github.com/Jij-Inc/ommx/pull/1107))

Function, polynomial, constraint, named-function, and `Instance` evaluation
APIs use the shared Rust-to-Python error boundary directly. Missing or unknown
caller-owned state, invalid caller-provided values, and recoverable
dependent-variable assertions raise `ValueError`. Direct function and
polynomial partial evaluation preserves `CoefficientError`, while coefficient
failures from `Instance`-owned dependency normalization and inactive-constraint
activation fall back to `RuntimeError`.

Decision-variable insertion and substitution, `Function.content_factor`, and
OneHot/SOS1 construction also use this boundary directly. Duplicate decision
variable or parameter IDs, invalid substitutions, unrepresentable content
factors, and empty structural constraints raise `ValueError` while retaining
their Rust SDK signal owner. Untyped defensive invariant failures continue to
fall back to `RuntimeError`.

`Samples.append` propagates duplicate sample IDs through the same boundary and
validates every incoming ID before mutation, so a failed append leaves the
collection unchanged. `Instance.random_samples` reports inconsistent state
group counts and an undersized inclusive sample-ID range as `ValueError`.
Full `u64` ID ranges and valid positive partitions are generated without
integer overflow or a strategy panic.

### 🆕 One preparation workflow across solver adapters ([#1147](https://github.com/Jij-Inc/ommx/pull/1147), [#1152](https://github.com/Jij-Inc/ommx/pull/1152), [#1153](https://github.com/Jij-Inc/ommx/pull/1153), [#1154](https://github.com/Jij-Inc/ommx/pull/1154))

Different solvers accept different kinds of models. Beta 3 adds one explicit
workflow for adapting an {class}`~ommx.Instance` to the solver you want to use:
start from the adapter's recommendation, adjust choices that depend on your
application, call {meth}`~ommx.Instance.prepare`, and pass that same instance to
the adapter. Direct adapter calls remain strict: they do not prepare or mutate
the supplied instance to make it applicable.

```python
from ommx_highs_adapter import OMMXHighsAdapter

input_class = OMMXHighsAdapter.INPUT_CLASS
assert input_class is not None
policy = OMMXHighsAdapter.recommended_preparation_policy()
# Adjust the policy here if your application needs different choices.

instance.prepare(input_class, policy)
solution = OMMXHighsAdapter.solve(instance)
```

HiGHS, Python-MIP, PySCIPOpt, and OpenJij all support this workflow. Each
recommendation covers the model changes commonly needed by that solver, while
choices without a safe universal default stay under your control. For example,
Beta 3 applies fixed penalties in the direction appropriate to minimization or
maximization when preparing a constrained model for OpenJij; you still choose
the magnitude.

`prepare()` updates the instance in place. When you evaluate returned solutions
and samples, OMMX can restore source-variable values and check constraints that
became inactive during preparation. If a later preparation step fails, changes
from earlier completed steps remain. If you are migrating from v2 or Beta 2,
replace OpenJij's model-conversion options and the prerelease
`OpenJijPreparation*` APIs with this common workflow. See
[Sampling with OpenJij](../examples/tsp_sampling_with_openjij_adapter) for a
complete example and the
[Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) for
the corresponding API replacements.

## 3.0.0 Beta 2

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b2-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b2)

### ⚠ `SolverAdapter.INPUT_CLASS` and explicit OpenJij preparation ([#1084](https://github.com/Jij-Inc/ommx/pull/1084), [#1085](https://github.com/Jij-Inc/ommx/pull/1085), [#1086](https://github.com/Jij-Inc/ommx/pull/1086), [#1087](https://github.com/Jij-Inc/ommx/pull/1087), [#1088](https://github.com/Jij-Inc/ommx/pull/1088))

{class}`~ommx.adapter.SolverAdapter` now defines `INPUT_CLASS`, which represents
the set of {class}`~ommx.Instance` values an adapter can handle directly without
transformation. An operation that transforms a source instance into a member of
`INPUT_CLASS` is called `Prepare`. Preparation is currently available only for
OpenJij; a future update will standardize it as part of the `SolverAdapter`
workflow ([#1111](https://github.com/Jij-Inc/ommx/issues/1111)).

`INPUT_CLASS` is an {class}`~ommx.InstanceClass`: a finite union of
{class}`~ommx.InstanceClassClause` descriptions. A clause can constrain the
variable kinds in use, objective and constraint degrees, regular and Indicator
relations, OneHot and SOS1 presence, and optimization sense—for example, to
accept only linear models. See {class}`~ommx.InstanceClassClause` for the full
set of conditions. Membership is evaluated on the exact input and
{class}`~ommx.InstanceClassMembershipReport` reports structured per-clause
mismatches.

`OMMXHighsAdapter`, `OMMXPythonMIPAdapter`, `OMMXPySCIPOptAdapter`, and
`OMMXOpenJijSAAdapter` each declare their concrete input class. Inputs outside
that class are rejected before backend construction with
{class}`~ommx.adapter.AdapterNotApplicableError`; use
`check_applicability()` to inspect structured mismatches. HiGHS and Python-MIP
accept linear models, PySCIPOpt accepts its supported quadratic, Indicator, and
SOS1 forms, and OpenJij accepts unconstrained binary minimization problems.
Adapters no longer lower special constraints implicitly. Use
{attr}`~ommx.Instance.active_special_constraint_kinds` to inspect them and
{meth}`~ommx.Instance.lower_special_constraints` to lower selected kinds
explicitly; this operation is separate from input-class membership.

OpenJij no longer performs integer encoding, sense reversal, slack conversion,
special-constraint lowering, or penalty selection inside `sample()` or
`solve()`. Prepare a separate input explicitly and evaluate the result against
the source model when source semantics are required:

```python
from ommx_openjij_adapter import (
    OMMXOpenJijSAAdapter,
    OpenJijPreparationConfig,
)

config = OpenJijPreparationConfig(
    uniform_penalty_weight=20.0,
)
preparation = OMMXOpenJijSAAdapter.prepare(source, config=config)
prepared_samples = OMMXOpenJijSAAdapter.sample(preparation.input)
source_samples = preparation.evaluate_source(prepared_samples)
```

Finite penalties and approximate integer slack now require explicit opt-in.
Every prepared value is a new {class}`~ommx.Instance`, so applicability must be
checked on `preparation.input`, not inferred from the source. See
{class}`~ommx.InstanceClass` and the
[OpenJij tutorial](../examples/tsp_sampling_with_openjij_adapter) for the
accepted model classes and preparation details.

When migrating from 2.6.1, catch `AdapterNotApplicableError` instead of an
adapter-specific exception for unsupported input. The canonical infeasibility
exception is `ommx.InfeasibleDetected` (also available through the existing
`ommx.adapter` alias). Replace `response_to_samples()` with
`decode_to_samples()` and `sample_qubo_sa()` with the explicit workflow above;
the replacement returns an evaluated `SampleSet` rather than raw `Samples`.

### 🆕 Durable lifecycle reasons for Experiments and Runs ([#1109](https://github.com/Jij-Inc/ommx/pull/1109))

Failed and interrupted Experiments and Runs can now retain a concise reason in
the Experiment config. Python context managers record the exception type and
message automatically, and expose the durable value through
{attr}`~ommx.experiment.Experiment.lifecycle_reason` and
{attr}`~ommx.experiment.SealedRun.lifecycle_reason`.

```python
from ommx.experiment import Experiment

try:
    with Experiment("example.com/team/experiment:latest") as experiment:
        with experiment.run():
            raise RuntimeError("solver process exited")
except RuntimeError:
    pass

assert experiment.lifecycle_reason == "RuntimeError: solver process exited"
assert experiment.runs[0].lifecycle_reason == "RuntimeError: solver process exited"
```

The reason survives archive and registry transport. Exception reasons captured
by Python context managers collapse whitespace and are limited to 512 Unicode
characters, with longer values ending in an ellipsis. This bounds the durable
metadata but does not redact it. Lifecycle reasons are not adapter diagnostics;
do not include secrets, tracebacks, local variables, or environment values.
Existing Experiment artifacts without an outcome detail continue to load with
`None`.

### 🛠 Rust SDK errors use consistent Python exceptions ([#1087](https://github.com/Jij-Inc/ommx/pull/1087), [#1090](https://github.com/Jij-Inc/ommx/pull/1090), [#1096](https://github.com/Jij-Inc/ommx/pull/1096), [#1097](https://github.com/Jij-Inc/ommx/pull/1097), [#1099](https://github.com/Jij-Inc/ommx/pull/1099), [#1100](https://github.com/Jij-Inc/ommx/pull/1100), [#1101](https://github.com/Jij-Inc/ommx/pull/1101), [#1102](https://github.com/Jij-Inc/ommx/pull/1102))

Python bindings now translate OMMX-owned Rust SDK signal types at a shared PyO3
error boundary instead of selecting exception classes separately at each entry
point. The mapping follows the owner and meaning of the failure:

- invalid input, malformed OMMX protobuf or QPLIB data, and domain operations
  with invalid or unsatisfied preconditions raise `ValueError`;
- missing variables, constraints, samples, named functions, Artifact layers, or
  Experiment and Run attachments raise `KeyError`;
- unclassified SDK and infrastructure failures continue to fall back to
  `RuntimeError`.

Python argument-extraction failures remain `TypeError`, and exceptions raised
by Python code pass through unchanged. Error messages retain OMMX field and
source context. This policy now applies consistently across model operations,
parsers, Artifact and Experiment APIs, attachments, registry operations, and
solver or sampler logging.

Remote {meth}`~ommx.artifact.Artifact.load` and
{meth}`~ommx.experiment.Experiment.load` failures now follow the same policy.
All inherit from {class}`~ommx.artifact.RemoteArtifactError`; catch
{class}`~ommx.artifact.RemoteArtifactNotFoundError` for a missing exact ref
without confusing it with authentication, authorization, transport, or invalid
Artifact failures.

Integer preparation operations expose three additional RuntimeError-compatible
specializations. {meth}`~ommx.Instance.log_encode` raises
{class}`~ommx.LogEncodingError` when exact encoding is unavailable,
{class}`~ommx.ExactIntegerSlackError` when exact slack conversion can be
replaced by an explicit approximate alternative, and
{class}`~ommx.InfeasibleDetected` when bounds prove infeasibility. Existing
`except RuntimeError` handlers continue to work; catch these concrete types
when recovery depends on the reason.

### 🆕 `VariableIDLike` inputs for structural constraints ([#1078](https://github.com/Jij-Inc/ommx/pull/1078))

Structural-constraint construction now accepts `VariableIDLike`, defined as
`int | DecisionVariable | AttachedDecisionVariable`, wherever only a variable's
identity is required. This applies to {class}`~ommx.OneHotConstraint`,
{class}`~ommx.Sos1Constraint`, {class}`~ommx.IndicatorConstraint`, and
{meth}`Constraint.with_indicator() <ommx.Constraint.with_indicator>`. The
constraints still store OMMX variable IDs internally, and their ID getters
continue to return integers.

```python
from ommx import DecisionVariable, OneHotConstraint, Sos1Constraint

xs = [DecisionVariable.binary(i) for i in range(3)]
one_hot = OneHotConstraint(variables=xs)
sos1 = Sos1Constraint(variables=[x.id for x in xs])
indicator = (xs[0] <= 1).with_indicator(xs[1])
```

APIs that are intrinsically ID collections or mappings, such as
{meth}`~ommx.Instance.log_encode`, remain ID-based.

See {class}`~ommx.IndicatorConstraint`, {class}`~ommx.OneHotConstraint`, {class}`~ommx.Sos1Constraint` for the modeling
workflow.

### 🆕 Incremental Instance modeling ([#1077](https://github.com/Jij-Inc/ommx/pull/1077))

{class}`~ommx.Instance` can now own numeric ID assignment while a model is
built incrementally. Start with {meth}`~ommx.Instance.maximize` or
{meth}`~ommx.Instance.minimize`, create attached binary variables with
{meth}`~ommx.Instance.new_binary`, then set the objective and add constraints
directly. The existing {meth}`~ommx.Instance.from_components` workflow remains
available when components already have explicit IDs.
The ambiguous `Instance.empty()` compatibility alias is deprecated for static
type checkers; use `Instance.minimize()` instead.

```python
from ommx import Instance

instance = Instance.maximize()
x = instance.new_binary("x")
y = instance.new_binary("y")
instance.objective = x + y
instance.add_constraint(x - y == 1, "c1")
```

`new_binary` and `add_constraint` accept the complete modeling label: `name`,
`subscripts`, `parameters`, and `description`. See the
{class}`~ommx.Instance` API Reference for the complete workflow.
If the maximum decision-variable ID is already `2**64 - 1`, `new_binary`
raises `ValueError` instead of propagating a Rust panic.

## 3.0.0 Beta 1

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0b1-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0b1)

### ⚠ Legacy v1 `ConstraintHints` remain advisory ([#1058](https://github.com/Jij-Inc/ommx/pull/1058))

When {meth}`Instance.from_v1_bytes <ommx.Instance.from_v1_bytes>` or {meth}`ParametricInstance.from_v1_bytes <ommx.ParametricInstance.from_v1_bytes>` reads a legacy v1 payload, it now ignores `ConstraintHints` and preserves the referenced regular constraints and their context. Even a structurally plausible hint is not automatically promoted to a first-class one-hot or SOS1 constraint, so unverified metadata cannot change the feasible set or required adapter capabilities. Imported instances can also be serialized back to v1 because no special constraint is introduced implicitly.

Construct first-class special constraints from trusted modeling input rather than from a legacy hint alone. See the [Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) for details.

### ⚠ Dedicated Experiment artifact type ([#1033](https://github.com/Jij-Inc/ommx/pull/1033))

Committed Experiment artifacts now write `application/org.ommx.v1.experiment`
as the OCI Manifest `artifactType` instead of the generic
`application/org.ommx.v1.artifact` type. Loading an Experiment validates this
root artifact type before decoding the Experiment config, so a generic Artifact
is not interpreted as an Experiment merely because its config descriptor uses
the Experiment config media type.

This intentionally does not preserve compatibility with Experiment artifacts
created by earlier 3.0 alpha builds that wrote the generic
`application/org.ommx.v1.artifact` `artifactType`. Those alpha artifacts must be
recreated with a build that writes the dedicated Experiment artifact type.

### 🆕 Experiment Sampling records ([#1055](https://github.com/Jij-Inc/ommx/pull/1055))

{meth}`~ommx.experiment.Run.log_sample` calls a
{class}`~ommx.adapter.SamplerAdapter` and records its complete
{class}`~ommx.SampleSet` as a separate {class}`~ommx.experiment.Sampling`
record. A successful sampling call remains `finished` even when the SampleSet
contains no feasible samples. Solver calls remain {class}`~ommx.experiment.Solve`
records whose output is `Solution | None`.

```python
from ommx import SampleSet
from ommx.experiment import Experiment
from ommx_openjij_adapter import OMMXOpenJijSAAdapter

with Experiment() as experiment:
    with experiment.run() as run:
        sample_set = run.log_sample(OMMXOpenJijSAAdapter, instance, num_reads=100)

output = experiment.runs[0].samplings[0].output
assert isinstance(output, SampleSet)
```

`Run.log_sample(..., store_diagnostics=True)` uses the same adapter diagnostics
channel as `Run.log_solve`. See {class}`~ommx.experiment.Experiment` for the Solve and Sampling recording model.

### 🆕 Transparent attachment compression and streaming writes ([#1054](https://github.com/Jij-Inc/ommx/pull/1054))

{class}`~ommx.experiment.Experiment` and {class}`~ommx.experiment.Run` attachment
logging methods now accept `compression="zstd"`. OMMX stores the compressed
layer with a `+zstd` media-type suffix and a reserved compression annotation,
while `attachment_media_type`, `get_attachment`, typed getters, codecs, and
file export expose the original media type and decompressed payload. Readers
only decompress marked layers, so logical media types ending in `+zstd` remain
unambiguous.

```python
experiment.log_json("trace", trace_values, compression="zstd")
experiment.log_file("solver-log", log_path, compression="zstd")
```

`log_file` now streams the source file into the Local Registry instead of
buffering the whole file before the content-addressed write.

### 🆕 Local Registry ref deletion and Experiment retention ([#1053](https://github.com/Jij-Inc/ommx/pull/1053))

`ommx.artifact.remove_image()` removes a named or anonymous image ref from the
Local Registry without deleting its content-addressed blobs and returns the
atomically removed Manifest digest for rollback, or `None` when the ref did not
exist. The CLI equivalent is `ommx rm <ref>`. Its output explains that
unreferenced data remains until a separate `ommx gc --delete` removes it after
the grace period.

Deletion output includes a copyable `ommx restore-ref <ref> <manifest-digest>`
command. The equivalent Python API is `ommx.artifact.restore_image()`. Restore
validates the complete Manifest closure still present in the CAS, is serialized
against deleting GC passes, and refuses to replace a ref that has since moved
to another digest.

`ommx.artifact.prune_anonymous()` now accepts `experiments=True` to include
anonymous Experiment refs and `older_than="7d"` for age-based retention. The
CLI exposes the same behavior through `ommx prune-anonymous --experiments
--older-than 7d`. See {ref}`Local Registry cleanup <experiment-cleanup-workflow>`
for the complete reachability and GC workflow.

```python
from ommx.artifact import prune_anonymous, remove_image, restore_image

removed_digest = remove_image("example.com/team/experiment:obsolete")
assert removed_digest is not None
restore_image("example.com/team/experiment:obsolete", removed_digest)
prune_anonymous(delete=True, experiments=True, older_than="7d")
```

### 🆕 Configurable Experiment autosave frequency ([#1052](https://github.com/Jij-Inc/ommx/pull/1052))

{class}`~ommx.experiment.Experiment` can now batch, rate-limit, or disable the
rolling draft checkpoints written after Runs close. The default remains one
checkpoint per closed Run. Autosave policies belong to the current unsealed
session and do not disable failed or interrupted checkpoints produced when an
Experiment context exits exceptionally.

```python
from ommx.experiment import AutosavePolicy, Experiment

experiment = Experiment("example.com/team/sweep:latest")
experiment.set_autosave_policy(AutosavePolicy.every_n_runs(25))
```

Use `AutosavePolicy.min_interval(seconds)` for time-based rate limiting or
`AutosavePolicy.disabled()` when Run-close recovery checkpoints are not needed.
See {class}`~ommx.experiment.Experiment`
for the recovery and storage tradeoffs.

### 🆕 Artifact and Experiment listing from the Local Registry ([#1029](https://github.com/Jij-Inc/ommx/pull/1029))

`ommx.artifact.list_artifacts()` now lists every OMMX Artifact ref from the
SQLite Local Registry. The returned `ArtifactRef` records include the image
name, Manifest and Config digests, update timestamp, `artifactType`, Manifest
annotations, and the complete OCI Manifest as a Python `dict`.

`ommx.experiment.list_experiments()` provides the Experiment-specific view. Its
`ExperimentRef` records additionally include status, run/solve counts, and the
complete Experiment Config. Both functions accept an optional `prefix` filter
matched against the full image reference string.

Internal Experiment checkpoint refs are hidden from `list_artifacts()` by
default. `ommx.experiment.list_experiment_checkpoints()` provides the recovery
view, filtering by the original requested image-name prefix and any combination
of `draft`, `failed`, and `interrupted` status. Pass
`list_artifacts(..., include_internal=True)` only when diagnosing the underlying
registry refs.

Manifest and Experiment Config JSON are cached in SQLite under their content
digests. A missing row is backfilled from the CAS on listing; subsequent
listings do not need to construct each Experiment. Existing version 1 Local
Registries are migrated to version 2 in place while preserving refs and the
registry ID. Invalid per-ref cache entries are repaired from the CAS when
possible and otherwise skipped with `RuntimeWarning`. Malformed individual ref
identities are also warned and skipped; `strict=True` turns these individual
failures into errors. SQLite schema, query, and cache-write failures remain hard
errors.

Experiments can also store caller-owned manifest annotations with
`Experiment.set_annotation(...)`; OMMX-reserved annotation keys remain rejected.

```python
from ommx.artifact import list_artifacts
from ommx.experiment import Experiment, list_experiment_checkpoints, list_experiments

with Experiment("example.com/team/experiments/demo:latest") as experiment:
    experiment.set_annotation("com.example.problem", "demo")

refs = list_experiments("example.com/team/experiments")
assert refs[0].annotations["com.example.problem"] == "demo"
assert refs[0].config["status"] == "finished"

artifacts = list_artifacts("example.com/team")
assert artifacts[0].manifest["artifactType"].startswith("application/org.ommx")

recoverable = list_experiment_checkpoints(
    "example.com/team/experiments",
    statuses=["draft", "failed", "interrupted"],
)
```

Local Registry refs now store only their target manifest digest. Consequently,
`AnonymousArtifactRef.size` and `AnonymousArtifactRef.media_type` are removed;
descriptor fields are no longer part of the ref listing API.

### 🆕 Non-finite float Run parameters ([#1043](https://github.com/Jij-Inc/ommx/pull/1043))

{meth}`~ommx.experiment.Run.log_parameter` now accepts `float("inf")`,
`-float("inf")`, and `float("nan")`. These values round-trip through committed
Experiment artifacts and are restored by
{meth}`~ommx.experiment.Experiment.run_parameters_df` with pandas nullable
dtypes. This keeps legitimate experiment observations such as unbounded ratios
or infeasibility summaries distinct from missing cells: logged `NaN` remains a
float `NaN`, while missing float cells are represented as pandas `NA`.

The run-parameter table layer is stored as MessagePack instead of JSON so it
can preserve IEEE 754 non-finite values. Individual NaN payload bits are not
part of the API guarantee.

### 🆕 Unary integer encoding ([#1010](https://github.com/Jij-Inc/ommx/pull/1010))

{meth}`~ommx.Instance.unary_encode` is now available as a sampler-friendly
alternative to {meth}`~ommx.Instance.log_encode` for finite integer variables.
For an integer variable `x` in `[lower, upper]`, unary encoding introduces
`upper - lower` binary variables and substitutes `x = lower + sum(b)`.

Every binary assignment decodes to a value in the original integer range, so
no encoding-validity constraint or penalty is added. Since the number of
auxiliary variables grows linearly with the range width, prefer this encoding
for narrow ranges and keep using log encoding for wider variables. To avoid
accidental large allocations, `Instance.unary_encode()` rejects variables with
range width above `max_range` (default: `16`); pass a larger `max_range`
explicitly when the auxiliary-variable cost is intentional.

Both `Instance.unary_encode(..., atol=...)` and `Instance.log_encode(..., atol=...)`
use the same ATol-aware integer-bound normalization as the rest of the SDK.
`Instance.log_encode()` rejects integer ranges that would require more than 53
auxiliary binary variables instead of accepting impractically large encoded
search spaces.
Both encoders also reject non-point integer ranges outside the unit-spaced
`float` integer interval, so every accepted encoded integer value remains
distinguishable after adding the encoding offset.
Passing an explicit fixed decision-variable ID is rejected before substitution,
so fixed values and dependent-variable assignments remain disjoint.

```python
from ommx import DecisionVariable, Instance

x = DecisionVariable.integer(0, lower=2, upper=5)
instance = Instance.from_components(
    sense=Instance.MAXIMIZE,
    objective=x,
    decision_variables=[x],
    constraints={},
)

instance.unary_encode({0})
```

### 🆕 Context-aware function formatting ([#1004](https://github.com/Jij-Inc/ommx/pull/1004), [#1011](https://github.com/Jij-Inc/ommx/pull/1011))

{class}`~ommx.Instance` and {class}`~ommx.ParametricInstance` now provide
{meth}`~ommx.Instance.format_function` / {meth}`~ommx.ParametricInstance.format_function`
for rendering a function with decision-variable and parameter modeling labels.
The context-free {class}`~ommx.Function` text representation remains raw-ID
based.

Calling {class}`str` / {func}`repr` on {class}`~ommx.Instance` or
{class}`~ommx.ParametricInstance` now prints a compact summary with
context-aware objective, constraint, and named-function expressions. This makes
`print(instance)` useful for checking that encoded IDs still correspond to the
modeling labels imported from upstream modeling tools.

For notebook previews, use {meth}`~ommx.Instance.display_function` or
{meth}`~ommx.ParametricInstance.display_function`. They return
{class}`ommx.display.FunctionDisplay`, which keeps truncation metadata and
renders escaped HTML in Jupyter.

```python
from ommx import DecisionVariable, Instance

x = [DecisionVariable.binary(i, name="x", subscripts=[i]) for i in range(2)]
instance = Instance.from_components(
    sense=Instance.MINIMIZE,
    objective=x[0] + 2 * x[1],
    decision_variables=x,
    constraints={},
)

assert instance.format_function(instance.objective) == "x[0] + 2*x[1]"
preview = instance.display_function(instance.objective)
```

## 3.0.0 Alpha 8

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a8-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a8)

### ⚠ Top-level `ommx` is the public Python SDK namespace ([#979](https://github.com/Jij-Inc/ommx/pull/979))

SDK domain classes are now imported from top-level `ommx`, not from `ommx.v1`. The internal PyO3 extension remains `ommx._ommx_rust`, but users and adapters should treat top-level `ommx` as the public API surface.

```python
from ommx import Instance, DecisionVariable, Function, Solution
```

`ommx.v1` is no longer the Python SDK object namespace. It is reserved for protobuf wire-format concepts such as schema/package names and media types, and importing SDK domain classes from `ommx.v1` now raises a migration error. See the [Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md) for the broader import migration.

### ⚠ Constraint metadata setter names ([#975](https://github.com/Jij-Inc/ommx/pull/975))

Constraint metadata replacement now consistently uses the `set_*` prefix. `Constraint.add_name`, `Constraint.add_description`, and the same scalar replacing aliases on `AttachedX` handles are removed. Use `set_name` and `set_description` instead.

`add_parameters` now merges the provided entries into the existing parameter map, matching `add_parameter` and `add_subscripts`. Use `set_parameters` when replacing the whole map.

### ⚠ Protobuf-backed annotations and read-only annotation views ([#939](https://github.com/Jij-Inc/ommx/pull/939))

Annotations on {class}`~ommx.Instance`, {class}`~ommx.ParametricInstance`, {class}`~ommx.Solution`, and {class}`~ommx.SampleSet` are now stored in the protobuf payload instead of living only in Python-side wrapper state or Artifact descriptors. `to_v1_bytes()` / `from_v1_bytes()` and `to_v2_bytes()` / `from_v2_bytes()` therefore preserve titles, licenses, solver metadata, and user extension annotations. When reading older Artifacts, descriptor-only annotations are still merged in, with protobuf metadata taking precedence if both locations define the same OMMX key.

The `annotations` property is now a read-only `types.MappingProxyType[str, str]` projection. Mutating `obj.annotations[...]` or assigning `obj.annotations = {...}` now raises an error; update OMMX metadata through dedicated properties and update user annotations with `add_user_annotation`, `add_user_annotations`, or `replace_annotations`.

```python
from ommx import Instance

instance = Instance.minimize()
instance.title = "portfolio"
instance.add_user_annotation("owner", "analytics")

restored = Instance.from_v1_bytes(instance.to_v1_bytes())
assert restored.title == "portfolio"
assert restored.get_user_annotation("owner") == "analytics"
```

{class}`~ommx.Solution` and {class}`~ommx.SampleSet` also expose process metadata through `instance`, `solver`, `parameters`, `start`, and `end`; those fields round-trip through both protobuf bytes and Artifacts.

### 🆕 `Instance.populate_state` for complete solver states ([#944](https://github.com/Jij-Inc/ommx/pull/944))

{meth}`~ommx.Instance.populate_state` is now exposed in the Python SDK. It validates a partial solver state against an Instance and returns a {class}`~ommx.State` containing every decision variable by filling fixed variables, irrelevant variables, and dependent variables owned by the Instance.

```python
from ommx import DecisionVariable, Instance

x = {i: DecisionVariable.continuous(i) for i in [1, 2, 5, 10, 99]}
instance = Instance.from_components(
    decision_variables=list(x.values()),
    objective=x[1] + x[2],
    constraints={},
    sense=Instance.MINIMIZE,
)
instance.substitute({10: x[1] + x[2], 5: x[10] + 1})
instance = instance.partial_evaluate({99: 4.0})

state = instance.populate_state({1: 2.0, 2: 3.0})
assert state.entries == {1: 2.0, 2: 3.0, 5: 6.0, 10: 5.0, 99: 4.0}
```

### ⚠ Decision variable role queries on `Instance` ([#946](https://github.com/Jij-Inc/ommx/pull/946))

The Python SDK no longer exposes `DecisionVariableUsage` or `DecisionVariableUsageEntry` objects. Use {attr}`~ommx.Instance.active_decision_variables` when adapters need the solver input variables, and use {meth}`~ommx.Instance.decision_variable_role`, {meth}`~ommx.Instance.decision_variable_roles`, {meth}`~ommx.Instance.fixed_decision_variables`, {meth}`~ommx.Instance.dependent_decision_variable_ids`, and {meth}`~ommx.Instance.irrelevant_decision_variable_ids` to query state roles directly from the owning Instance.

{meth}`~ommx.Instance.decision_variables_df` continues to include the `state_role` column, so DataFrame-based workflows can inspect `active`, `fixed`, `dependent`, and `irrelevant` roles without constructing a separate usage object.

### ⚠ Fixed decision-variable values are owned by instances ([#959](https://github.com/Jij-Inc/ommx/pull/959))

Fixed decision-variable values are now owned by {class}`~ommx.Instance` / {class}`~ommx.ParametricInstance` instead of detached {class}`~ommx.DecisionVariable` objects. A detached {class}`~ommx.DecisionVariable` remains a modeling snapshot for the variable definition and label, but it no longer carries owner-side fixed-value state, so `DecisionVariable.substituted_value` is no longer available.

Use {meth}`~ommx.Instance.fixed_decision_variables` to inspect all fixed values, or `instance.attached_decision_variable(id).substituted_value` when you need the value through a variable handle. {meth}`~ommx.Instance.decision_variables_df` continues to include the `substituted_value` column, populated from the owning instance.

### 🛠 Coefficient arithmetic errors are reported through Python `ValueError` ([#953](https://github.com/Jij-Inc/ommx/pull/953))

Python expression construction and comparisons now propagate coefficient arithmetic errors as `ValueError` instead of relying on infallible Rust operators. Operations that would create non-finite coefficients, such as overflow during addition or multiplication, now fail with messages like `Coefficient must be finite`. Arithmetic cancellation and underflow-to-zero remove the affected term instead of storing an invalid zero coefficient.

### 🆕 Adapter diagnostics progress histories for HiGHS and PySCIPOpt ([#945](https://github.com/Jij-Inc/ommx/pull/945), [#948](https://github.com/Jij-Inc/ommx/pull/948))

The HiGHS Adapter now records MIP progress snapshots from the HiGHS logging callback and records a termination report before decoding, so final status, MIP bounds, gap, feasibility summaries, runtime, and version metadata remain available even when decoding raises. The new {class}`~ommx_highs_adapter.HighsDiagnosticsAnalyzer` can analyze either typed diagnostics collected during a direct solve or dictionaries loaded from an Experiment.

PySCIPOpt progress histories now include a synthetic `TERMINATION` row when diagnostics include a termination report, so `progress_history_records` and `progress_history_df` include the final solver state without duplicating the separate termination report.

See the {class}`SCIP diagnostics Reference <ommx_pyscipopt_adapter.SCIPDiagnosticsAnalyzer>` for the direct and Experiment-based workflows, and the {class}`HiGHS diagnostics Reference <ommx_highs_adapter.HighsDiagnosticsAnalyzer>` for HiGHS-specific reports.

### 🆕 Versioned protobuf bytes APIs for top-level roots ([#989](https://github.com/Jij-Inc/ommx/pull/989))

{class}`~ommx.Instance`, {class}`~ommx.ParametricInstance`, {class}`~ommx.Solution`, and {class}`~ommx.SampleSet` now expose explicit versioned protobuf bytes APIs. Use `to_v1_bytes()` / `from_v1_bytes(...)` for the legacy `ommx.v1` protobuf roots, and `to_v2_bytes()` / `from_v2_bytes(...)` for the new `ommx.v2` protobuf roots. Use the v2 methods when exchanging data that contains first-class indicator, one-hot, or SOS1 constraints.

The old unversioned `to_bytes()` / `from_bytes(...)` methods on these top-level roots are removed. Replace them with `to_v1_bytes()` / `from_v1_bytes(...)` when you need the legacy v1 wire format, or with the v2 methods for normalized v2 payloads.

The v1-only DTOs {class}`~ommx.State`, {class}`~ommx.Samples`, and `Parameters` also use `to_v1_bytes()` / `from_v1_bytes(...)` so Python byte APIs always name the protobuf version they target.

Artifact and Experiment solve payloads now store these top-level roots as `ommx.v2` payloads, while still reading existing `ommx.v1` payload layers for older Artifacts.

## 3.0.0 Alpha 7

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a7-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a7)

### 🆕 Manual `solver_input` workflows in Experiment records ([#934](https://github.com/Jij-Inc/ommx/pull/934))

{meth}`~ommx.experiment.Run.open_solve` now opens a manual Solve scope for advanced solver features that are not covered by the Adapter API. Inside the scope, use `solve.solver_input` to operate the backend solver model directly, run the backend optimizer, then call `solve.decode(...)` so the decoded {class}`~ommx.Solution` becomes the Experiment Solve output. Manual adapter options can be recorded with `solve.log_adapter_option(...)`, and `store_diagnostics=True` stores diagnostics recorded through `solve.diagnostics` until the scope exits. After the scope closes, {attr}`~ommx.experiment.OpenSolve.terminal_state` exposes the final outcome plus trace and diagnostics finalization state for advanced debugging.

See {class}`~ommx.experiment.OpenSolve` for the complete manual-solve example.

## 3.0.0 Alpha 6

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a6-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a6)

### 🆕 Adapter-specific solve diagnostics ([#913](https://github.com/Jij-Inc/ommx/pull/913))

Solver adapters now have an adapter-specific diagnostics channel for preserving backend solver information that does not belong in the common {class}`~ommx.Solution` result. Direct adapter calls can pass {class}`~ommx.adapter.DiagnosticCollector` to {meth}`~ommx.adapter.SolverAdapter.solve` through the reserved `diagnostics` keyword, while {meth}`~ommx.experiment.Run.log_solve` owns that keyword and stores recorded diagnostics with each Experiment {class}`~ommx.experiment.Solve` when called with `store_diagnostics=True`. Experiment diagnostics are disabled by default so adapter-side collection overhead is opt-in.

The PySCIPOpt Adapter now emits {class}`~ommx_pyscipopt_adapter.SCIPProgressSnapshot` diagnostics from SCIP `BESTSOLFOUND` and `DUALBOUNDIMPROVED` callbacks, plus {class}`~ommx_pyscipopt_adapter.SCIPTerminationReport` after `model.optimize()`. The termination report includes SCIP status, primal/dual bounds, gap, incumbent objective value, node counts, LP/cut/solution counters, primal-dual integral, timing, and SCIP/PySCIPOpt version metadata. {class}`~ommx_pyscipopt_adapter.SCIPDiagnosticsAnalyzer` can post-process the typed collector contents or dictionaries loaded from an Experiment into records or pandas DataFrames. With direct collection, the termination report is recorded before decoding back to an OMMX Solution, so it remains available to the caller even when decoding raises an adapter exception such as infeasible or unbounded detection.

See the {class}`SCIP diagnostics Reference <ommx_pyscipopt_adapter.SCIPDiagnosticsAnalyzer>` for the full API workflow and the PySCIPOpt report field references.

## 3.0.0 Alpha 5

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a5-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a5)

See the GitHub Release above for full details. The following summarizes the main changes. This is a pre-release version. APIs may change before the final release.

### 🆕 Run-scoped Experiment trace storage ([#910](https://github.com/Jij-Inc/ommx/pull/910), [#916](https://github.com/Jij-Inc/ommx/pull/916))

{class}`~ommx.experiment.Experiment`, {meth}`~ommx.experiment.Experiment.with_temp_local_registry`, and {meth}`~ommx.experiment.Experiment.fork` now accept `store_trace=True`. When enabled, each `with experiment.run()` context captures the OpenTelemetry spans emitted inside that Run and stores one trace on the closed {class}`~ommx.experiment.SealedRun`. The stored trace is returned as {class}`~ommx.tracing.TraceResult` from {attr}`~ommx.experiment.SealedRun.trace`, and is carried through commit, load, and fork.

See {mod}`ommx.tracing` for the full tracing workflow, renderers, and OpenTelemetry setup notes.

```python
from ommx.experiment import Experiment
from ommx.tracing import render_text_tree
from ommx_highs_adapter import OMMXHighsAdapter

with Experiment.with_temp_local_registry(store_trace=True) as experiment:
    with experiment.run() as run:
        run.log_solve(OMMXHighsAdapter, instance)

loaded = Experiment.from_artifact(experiment.artifact)
trace = loaded.runs[0].trace
if trace is not None:
    print(render_text_tree(trace))
```

The stored payload is OTLP protobuf, so {class}`~ommx.tracing.TraceResult` now owns the exported request, exposes flattened `spans`, and can round-trip with `otlp_protobuf()` / `from_otlp_protobuf()`. Text and Chrome trace renderers also use domain-oriented span names such as `Run`, `solve`, `convert`, `call`, and `decode`, and surface instrumentation scope while hiding debug-only source attributes.

### ⚠ Experiment attachments are now name-indexed ([#924](https://github.com/Jij-Inc/ommx/pull/924))

Experiment and Run attachments are now stored as name-indexed tables in the Experiment config. The public Python API is name-oriented: use `attachment_names`, `attachment_media_type(name)`, `get_attachment(name)`, the typed getters such as `get_json(name)` and `get_instance(name)`, `get_blob(name)`, `get_with_codec(...)`, and `write_attachment(...)`.

```python
loaded = Experiment.from_artifact(experiment.artifact)

for name in loaded.attachment_names:
    print(name, loaded.attachment_media_type(name))
    value = loaded.get_attachment(name)
```

Descriptor-oriented attachment views from earlier 3.0 alphas, including `Experiment.experiment_attachments` and `SealedRun.attachments`, are removed. Registry-backed descriptors remain internal so attachment names, media types, file export names, and checkpoint metadata stay in the Experiment config instead of descriptor annotations.

### 🆕 Experiment checkpoints and restore from interrupted sessions ([#917](https://github.com/Jij-Inc/ommx/pull/917))

{class}`~ommx.experiment.Experiment` now publishes local checkpoints for partial experiment state. Closing a {class}`~ommx.experiment.Run` writes a best-effort draft checkpoint, and exiting an Experiment with an exception writes a failed or interrupted checkpoint instead of advancing the successful Experiment image reference. Closed Runs keep their attachments, solves, traces, and run parameters, including Runs closed as `"failed"` or `"interrupted"` after exceptions such as `KeyboardInterrupt`.

See {func}`~ommx.experiment.list_experiments` for catalog filtering, {class}`~ommx.experiment.Experiment` for Run close boundaries and checkpoint restoration, and {ref}`Local Registry cleanup <experiment-cleanup-workflow>` for storage management.

Use {meth}`~ommx.experiment.Experiment.restore_from_checkpoint` with the original Experiment image name to resume from the latest checkpoint:

```python
from ommx.experiment import Experiment

image_name = "ghcr.io/example/team/experiment:notebook"

try:
    with Experiment(image_name) as experiment:
        with experiment.run() as run:
            run.log_parameter("solver", "highs")
            raise KeyboardInterrupt
except KeyboardInterrupt:
    pass

experiment = Experiment.restore_from_checkpoint(image_name)
assert experiment.image_name == image_name
```

Successful `commit()` still publishes only the requested image reference and removes the local checkpoint when present. Checkpoint Artifact handles and checkpoint image names are intentionally not exposed in the Python API; users restore by remembering the original Experiment image name.

### 🆕 Local Registry cleanup ([#919](https://github.com/Jij-Inc/ommx/pull/919))

The `ommx` CLI now provides Local Registry maintenance commands for the SQLite-backed Artifact registry. Use `ommx gc` to report blobs that are unreachable from SQLite refs, including Experiment checkpoint refs. The command protects recently written unreachable blobs with a grace period so active Experiment writes are not deleted accidentally.

Destructive cleanup commands report by default and mutate the registry only when `--delete` is passed:

```bash
ommx prune-anonymous
ommx gc
ommx prune-anonymous --delete
ommx gc --delete
```

Normal reports show counts and sizes rather than raw digests. Pass `--show-digests` when low-level diagnostics are needed.

The same cleanup operations are also exposed from the Python SDK as
{func}`ommx.artifact.prune_anonymous` and {func}`ommx.artifact.gc`. These
functions are report-only by default, mutate the registry with `delete=True`,
and return structured report objects for notebook and script use.

### 🆕 Typed attachment codecs for Experiments ([#921](https://github.com/Jij-Inc/ommx/pull/921))

The new {class}`ommx.experiment.attachments.AttachmentCodec` protocol lets packages that own Python payload types define how those values are stored as Experiment attachments. A codec class provides a media type plus `encode` / `decode` methods, and OMMX calls it through `log_with_codec` and `get_with_codec` on both Experiment-level and Run-level attachments.

See {meth}`~ommx.experiment.Experiment.log_with_codec` for a complete custom-codec example. Codecs for external modeling objects belong in the package that owns their serialization format.

```python
from ommx.experiment import Experiment


class TextCodec:
    media_type = "text/plain"

    @staticmethod
    def encode(value: str) -> bytes:
        return value.encode()

    @staticmethod
    def decode(data: bytes) -> str:
        return data.decode()


with Experiment.with_temp_local_registry() as experiment:
    experiment.log_with_codec(TextCodec, "note", "created outside OMMX")

loaded = Experiment.from_artifact(experiment.artifact)
assert loaded.get_with_codec(TextCodec, "note") == "created outside OMMX"
```

The stored attachment media type is validated before decoding, so using the wrong codec for an attachment fails before the codec's `decode` method is called.

### 🆕 File attachments for Experiments ([#922](https://github.com/Jij-Inc/ommx/pull/922))

{class}`~ommx.experiment.Experiment` and {class}`~ommx.experiment.Run` can now attach files that were produced outside OMMX. Use `log_file` to copy an existing file into the Experiment Artifact. OMMX stores the file bytes as an attachment blob, records the original basename for later export, and uses an explicitly provided media type or Rust SDK content-based inference with an `application/octet-stream` fallback.

Committed experiment and run views now also provide `write_attachment` to restore an attachment blob back to disk. For libraries that accept a binary file-like object, wrap the existing `get_blob` result with `io.BytesIO`.

```python
import io
from pathlib import Path

from ommx.experiment import Experiment

with Experiment.with_temp_local_registry() as experiment:
    experiment.log_file("input-spreadsheet", "input.xlsx")

loaded = Experiment.from_artifact(experiment.artifact)
spreadsheet_file = io.BytesIO(loaded.get_blob("input-spreadsheet"))
Path("restored").mkdir(parents=True, exist_ok=True)
loaded.write_attachment("input-spreadsheet", "restored/input.xlsx")
```

## 3.0.0 Alpha 4

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a4-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a4)

See the GitHub Release above for full details. The following summarizes the main changes. This is a pre-release version. APIs may change before the final release.

### ⚠ SQLite-based Local Registry ([#871](https://github.com/Jij-Inc/ommx/pull/871), [#872](https://github.com/Jij-Inc/ommx/pull/872))

In v3, local Artifact storage is organized around the SQLite-based Local Registry. Artifact blobs are stored in content-addressed storage, while image-name references and registry metadata are managed in SQLite. APIs that depended on the old disk OCI directory cache are removed; the user-facing flow is now to commit an Artifact into the Local Registry, then `save` / `push` / `load` that committed Artifact.

Alongside this storage model and the new `Experiment` API, the old `ArtifactBuilder` is reshaped as {class}`~ommx.artifact.ArtifactDraft`. An `ArtifactDraft` represents an uncommitted Artifact draft; after it is committed to the Local Registry, the resulting {class}`~ommx.artifact.Artifact` can be saved or pushed. `.ommx` archives are import/export exchange formats for the Local Registry. The main breaking changes are:

- `ArtifactBuilder.new_archive` → {func}`ArtifactDraft.new <ommx.artifact.ArtifactDraft.new>` + {func}`Artifact.save <ommx.artifact.Artifact.save>` (new method).
- `ArtifactBuilder.new_archive_unnamed` → {func}`ArtifactDraft.new_anonymous <ommx.artifact.ArtifactDraft.new_anonymous>` + `Artifact.save(path)`. In v2, an unnamed archive literally had no image name and was read back as `None`. In v3, an anonymous Artifact gets an automatically generated `<registry-id8>.ommx.local/anonymous:<timestamp>-<nonce>` image name from the Local Registry, so it can still be saved, loaded again, and cleaned up.
- {func}`Artifact.load_archive <ommx.artifact.Artifact.load_archive>` raises a migration error pointing at the two replacement methods: {func}`Artifact.import_archive <ommx.artifact.Artifact.import_archive>` (imports the archive into the user's persistent SQLite Local Registry — the v3 successor with registry-write semantics) and {func}`Artifact.inspect_archive <ommx.artifact.Artifact.inspect_archive>` (side-effect-free read of the manifest + layer descriptors, returns a new {class}`ArchiveManifest <ommx.artifact.ArchiveManifest>` view). v2's `load_archive` opened archives in place with no registry side effect, so the rename makes the semantic shift explicit instead of silently writing into the registry on upgrade. `import_archive` accepts v2 archives produced by `ArtifactBuilder.new_archive_unnamed` (no `org.opencontainers.image.ref.name` annotation) by synthesizing an anonymous name on the fly; `inspect_archive` reads such archives back with `ArchiveManifest.image_name = None` (no registry context for synthesis).
- CLI `ommx push <archive>` and `ommx push <oci-dir>` removed — load into the registry first, then push by image name.
- New CLI `ommx prune-anonymous [--delete]` reports accumulated anonymous-commit entries by default and removes them only when `--delete` is passed.
- `ommx.get_image_dir(...)` and the CLI `ommx image-dir <name>` subcommand are removed. The return value was a v2 disk-cache path (`<root>/<image_name>/<tag>/`) that no longer corresponds to any v3 storage location — the SQLite Local Registry stores blobs content-addressed and refs in SQLite — so pointing users at it was actively misleading. Existing v2 caches still migrate via `ommx import-legacy`.

See {ref}`Open or create an archive <13-artifact-api-archive-becomes-an-exchange-format>` for the replacements for the v2 archive APIs.

### 🆕 Artifact-backed experiment management API: `ommx.experiment` ([#882](https://github.com/Jij-Inc/ommx/pull/882), [#885](https://github.com/Jij-Inc/ommx/pull/885), [#886](https://github.com/Jij-Inc/ommx/pull/886), [#903](https://github.com/Jij-Inc/ommx/pull/903))

The new `ommx.experiment` module records experiment inputs, run conditions, and Solver/Sampler results as one OMMX Artifact. Use {class}`~ommx.experiment.Experiment`, {class}`~ommx.experiment.Run`, and {class}`~ommx.experiment.Solve` to store per-run comparison parameters, attachments, and solve input/output data in the Local Registry.

See {class}`~ommx.experiment.Experiment` for the basic workflow, sharing an Experiment, loading a committed Experiment, and creating derived experiments with fork.

### 🆕 `Run.log_solve` records solve input/output and adapter options ([#902](https://github.com/Jij-Inc/ommx/pull/902))

{meth}`~ommx.experiment.Run.log_solve` is now available. Pass a subclass of `ommx.adapter.SolverAdapter` and an {class}`~ommx.Instance`; OMMX calls the adapter's `solve`, then stores the input Instance, output Solution, adapter class name, and JSON-serializable keyword arguments as a {class}`~ommx.experiment.Solve`.

```python
from ommx.experiment import Experiment
from ommx_highs_adapter import OMMXHighsAdapter
from ommx import Instance, Solution

with Experiment() as experiment:
    with experiment.run() as run:
        solution = run.log_solve(OMMXHighsAdapter, instance, verbose=False)
        run.log_parameter("objective", solution.objective)

solve = experiment.runs[0].solves[0]
assert solve.adapter.endswith("OMMXHighsAdapter")
assert isinstance(solve.input, Instance)
output = solve.output
assert isinstance(output, Solution)
assert output.feasible
assert solve.adapter_options == {"verbose": False}
```

Adapter options are solve-scoped metadata, so they do not appear in {meth}`~ommx.experiment.Experiment.run_parameters_df`, which is the table for comparing runs. Record values explicitly with {meth}`~ommx.experiment.Run.log_parameter` when you want them in that DataFrame.

### 🆕 Experiment fork and lineage ([#905](https://github.com/Jij-Inc/ommx/pull/905))

{meth}`~ommx.experiment.Experiment.fork` starts a new uncommitted Experiment from a committed one. The child inherits the parent's attachments, Runs, Solves, Samplings, and Run parameters, while the parent remains unchanged. When the child is committed after adding new Runs or attachments, the parent manifest descriptor is recorded as the OCI `subject`.

```python
from ommx.experiment import Experiment
from ommx_highs_adapter import OMMXHighsAdapter

loaded = Experiment.load("ghcr.io/jij-inc/ommx/tutorial/experiment:baseline")

with loaded.fork("ghcr.io/jij-inc/ommx/tutorial/experiment:capacity-64") as child:
    with child.run() as run:
        run.log_parameter("capacity", 64)
        run.log_solve(OMMXHighsAdapter, instance, verbose=False)
```

Forking creates a new Artifact Manifest, but Instance / Solution / attachment payloads continue to reference content-addressed blobs in the Local Registry, so the data bodies are not duplicated. Saving or pushing the fork shares the complete forked Experiment, including Runs and Solves inherited from the parent.

### 🆕 `Instance.substitute` / `ParametricInstance.substitute` ([#891](https://github.com/Jij-Inc/ommx/pull/891), [#897](https://github.com/Jij-Inc/ommx/pull/897))

{meth}`~ommx.Instance.substitute` and {meth}`~ommx.ParametricInstance.substitute` are now available from Python. Pass a dictionary from decision-variable IDs to replacement {class}`~ommx.Function` expressions; OMMX rewrites those variables in the objective and active constraints in-place. This exposes the general substitution mechanism behind `log_encode`, so users can implement custom variable transformations such as unary or one-hot encodings.

```python
from ommx import DecisionVariable, Instance

x = DecisionVariable.integer(0, lower=0, upper=3)
b = [DecisionVariable.binary(i) for i in (1, 2)]
instance = Instance.from_components(
    decision_variables=[x, *b],
    objective=x,
    constraints={},
    sense=Instance.MAXIMIZE,
)

instance.substitute({0: b[0] + 2 * b[1]})
assert str(instance.objective) == "Function(x1 + 2*x2)"
```

This API is an algebraic rewrite. It does not translate the substituted variable's `kind` / `lower` / `upper` into constraints on the replacement expression. To preserve the optimization problem, use a domain-preserving encoding or add the required linking / bound constraints yourself. `ParametricInstance.substitute` may leave parameters in replacement expressions, so symbolic variable transformations can be applied before concrete values are supplied with `with_parameters`.

## 3.0.0 Alpha 3

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a3-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a3)

See the GitHub Release above for full details. The following summarizes the main changes. This is a pre-release version. APIs may change before the final release.

### ⚠ `*_df` accessors are methods + `include=` filter + sidecar DataFrames ([#846](https://github.com/Jij-Inc/ommx/pull/846))

Every `*_df` accessor on `Instance` / `ParametricInstance` / `Solution` / `SampleSet` is now a regular method instead of a `#[getter]` property. Existing call sites need parentheses:

```python
# Before
df = solution.constraints_df

# After
df = solution.constraints_df(kind="regular")
```

The wide `*_df` methods take an `include` argument that gates the label / parameters column families. The default `include=("label", "parameters")` preserves the v2-equivalent wide shape:

```python
solution.decision_variables_df()                       # core + label + parameters
solution.decision_variables_df(include=[])             # core only
solution.decision_variables_df(include=["label"])      # core + label
solution.decision_variables_df(include=["parameters"]) # core + parameters
```

Six new long-format / id-indexed sidecar accessors read directly from the SoA label/context stores. In Alpha 3, `kind` accepts `"regular"` (the default), `"indicator"`, `"one_hot"`, or `"sos1"`.

- `constraint_metadata_df(kind=...)` — id-indexed (`name` / `subscripts` / `description`)
- `constraint_parameters_df(kind=...)` — long format (`{kind}_constraint_id` / `key` / `value`)
- `constraint_provenance_df(kind=...)` — long format (`{kind}_constraint_id` / `step` / `source_kind` / `source_id`)
- `constraint_removed_reasons_df(kind=...)` — long format (`{kind}_constraint_id` / `reason` / `key` / `value`)
- `variable_metadata_df()` — id-indexed
- `variable_parameters_df()` — long format

Sidecar index names are kind-qualified (`regular_constraint_id` / `indicator_constraint_id` / `one_hot_constraint_id` / `sos1_constraint_id` / `variable_id`) so accidental cross-id-space `df.join()` mistakes surface in `df.head()` and friends. Long-format `*_parameters_df` / `*_removed_reasons_df` rows are sorted by `(id, key)`, and empty long-format DataFrames keep their column schema instead of returning a column-less frame.

### ⚠ `removed_reason` column gated by `include=` ([#796](https://github.com/Jij-Inc/ommx/pull/796), [#847](https://github.com/Jij-Inc/ommx/pull/847))

In v2.5.1 {meth}`Solution.constraints_df <ommx.Solution.constraints_df>` carried a `removed_reason` column unconditionally. The initial `include=` gate of that column landed in 3.0.0a2 (#796), and 3.0.0a3 finalizes it into the `kind=` / `include=` / `removed=` dispatch shape documented above (#847): the column is opted in by `"removed_reason"` in `include=` (a unit flag that controls both the reason name and `removed_reason.{key}` parameter columns). Rows whose constraint was not removed before evaluation get NA in those columns.

```python
# Before (2.5.1)
df = solution.constraints_df  # contains a 'removed_reason' column

# After (3.0.0a3 — `*_df` are now methods)
df = solution.constraints_df(kind="regular")  # no removed_reason column
df = solution.constraints_df(include=("label", "parameters", "removed_reason"))
# ↳ adds removed_reason / removed_reason.{key} (NA for active rows)
```

The same `kind=` / `include=` shape applies on {class}`~ommx.SampleSet`. On {class}`~ommx.Instance` and {class}`~ommx.ParametricInstance`, `removed=True` returns active + removed rows in one DataFrame and auto-sets `"removed_reason"` so removed rows are distinguishable.

### ⚠ `to_bytes` / `from_bytes` removed from non-top-level types ([#845](https://github.com/Jij-Inc/ommx/pull/845))

Bytes serialization is removed from the following component-level types:

- {class}`~ommx.Function`, {class}`~ommx.Linear`, {class}`~ommx.Quadratic`, {class}`~ommx.Polynomial`
- {class}`~ommx.Parameter`
- {class}`~ommx.NamedFunction`, {class}`~ommx.EvaluatedNamedFunction`, {class}`~ommx.SampledNamedFunction`
- {class}`~ommx.DecisionVariable`, {class}`~ommx.EvaluatedDecisionVariable`, {class}`~ommx.SampledDecisionVariable`

These methods originally existed to ferry values across the Python ↔ Rust boundary back when the Python SDK had its own protobuf-based wrapper layer and had to serialize on every hop. With the v3 transition to direct PyO3 re-exports the boundary disappears, so element-level bytes round-trips no longer serve a purpose, and keeping them aligned with the label/context storage redesign would only add maintenance cost. Versioned bytes APIs remain available on the container types ({class}`~ommx.Instance`, {class}`~ommx.ParametricInstance`, {class}`~ommx.Solution`, {class}`~ommx.SampleSet`) and on the cross-evaluate DTOs ({class}`~ommx.State`, {class}`~ommx.Samples`, `Parameters`) — use `to_v1_bytes` / `from_v1_bytes` or `to_v2_bytes` / `from_v2_bytes` where available when you need to persist or exchange data on disk or over the wire.

### 🆕 Write-through label/context wrappers: `AttachedConstraint` / `AttachedDecisionVariable` ([#849](https://github.com/Jij-Inc/ommx/pull/849), [#850](https://github.com/Jij-Inc/ommx/pull/850), [#852](https://github.com/Jij-Inc/ommx/pull/852))

`Instance.add_constraint` / `instance.constraints[id]` and the matching accessors on `ParametricInstance` now return write-through handles bound to the parent host instead of snapshot copies. Reads pull live data from the host and label/context setters write straight to its SoA stores, so two handles pointing at the same id observe the same state.

```python
c = instance.add_constraint(x + y == 0)         # AttachedConstraint
c.set_name("budget")                             # writes through to instance
assert instance.constraints[c.constraint_id].name == "budget"
```

Five write-through types ship: {class}`~ommx.AttachedConstraint`, {class}`~ommx.AttachedIndicatorConstraint`, {class}`~ommx.AttachedOneHotConstraint`, {class}`~ommx.AttachedSos1Constraint`, and {class}`~ommx.AttachedDecisionVariable`. {class}`~ommx.Constraint` and {class}`~ommx.DecisionVariable` are unchanged in shape — they remain the snapshot wrappers used for modeling input (operator overloading, `Instance.from_components`). Each `AttachedX` exposes `.detach()` to obtain an equivalent snapshot when you need to break the back-reference to the host.

As part of the same change, `instance.decision_variables` now returns `list[AttachedDecisionVariable]` (previously `list[DecisionVariable]` snapshots), aligning with `instance.constraints` and the special-constraint accessors.

### 🆕 OpenTelemetry-based tracing and profiling ([#816](https://github.com/Jij-Inc/ommx/pull/816), [#823](https://github.com/Jij-Inc/ommx/pull/823), [#826](https://github.com/Jij-Inc/ommx/pull/826), [#828](https://github.com/Jij-Inc/ommx/pull/828), [#829](https://github.com/Jij-Inc/ommx/pull/829))

The legacy `log` + `pyo3-log` → Python `logging` bridge is replaced by a `tracing` + `pyo3-tracing-opentelemetry` pipeline, so the Rust core's spans can now be consumed through the Python OTel SDK.

Two entry points ship under `ommx.tracing`:

- **`%%ommx_trace`** — a Jupyter cell magic that renders a per-cell span tree and a Chrome Trace JSON download link
- **`capture_trace` / `@traced`** — a context manager and decorator for the same workflow from regular Python scripts, tests, and CI

See {mod}`ommx.tracing` for the full walkthrough, configuring your own `TracerProvider`, and troubleshooting.

### 🆕 Tracing spans in solver/sampler adapters ([#833](https://github.com/Jij-Inc/ommx/pull/833))

Every OMMX adapter now emits three OpenTelemetry spans per solve/sample call, so the OTel tracing pipeline above can attribute wall-clock time to the three phases an adapter actually spends time in:

- **`convert`** — OMMX `Instance` → solver-native problem translation
- **`solve`** / **`sample`** — the call into the underlying solver / sampler itself
- **`decode`** — decoding the solver's response back to `Solution` / `SampleSet` (Rust-side `evaluate` spans nest underneath)

Each adapter uses its own tracer name, so runs from different solvers are easy to distinguish in the tree view:

| Adapter | Tracer | Spans |
|---|---|---|
| `ommx-pyscipopt-adapter` | `ommx.adapter.pyscipopt` | `convert` / `solve` / `decode` |
| `ommx-highs-adapter` | `ommx.adapter.highs` | `convert` / `solve` / `decode` |
| `ommx-python-mip-adapter` | `ommx.adapter.python_mip` | `convert` / `solve` / `decode` |
| `ommx-openjij-adapter` | `ommx.adapter.openjij` | `convert` / `sample` / `decode` |

```python
from ommx.tracing import capture_trace, render_text_tree
from ommx_pyscipopt_adapter import OMMXPySCIPOptAdapter

with capture_trace() as trace:
    solution = OMMXPySCIPOptAdapter.solve(instance)

print(render_text_tree(trace))  # shows convert / solve / decode with durations
```

Spans are emitted through the standard OpenTelemetry API, so they are a no-op when no `TracerProvider` is installed — there is no runtime cost for users who do not opt in.

### 🆕 `Function.evaluate_bound` is now available from Python ([#831](https://github.com/Jij-Inc/ommx/pull/831))

{meth}`Function.evaluate_bound <ommx.Function.evaluate_bound>` is now exposed on {class}`~ommx.Function`. Given per-variable bounds, it returns a {class}`~ommx.Bound` that contains the range of the function value — useful when deriving feasibility bounds or doing simple presolve on the Python side.

```python
from ommx import Function, Linear, Bound

f = Function(Linear(terms={1: 2}, constant=3))  # 2*x1 + 3
b = f.evaluate_bound({1: Bound(0.0, 2.0)})
# b.lower == 3.0, b.upper == 7.0
```

The bound is computed monomial-wise and summed, so it is a sound over-approximation of the true range but is **not guaranteed to be tight** when multiple terms share variables (the classic dependency problem in interval arithmetic). Variable IDs missing from `bounds` are treated as unbounded.

## 3.0.0 Alpha 2

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a2-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a2)

See the GitHub Release above for full details. The following summarizes the main changes. This is a pre-release version. APIs may change before the final release.

### ⚠ Removal of the `Constraint.id` field ([#806](https://github.com/Jij-Inc/ommx/pull/806))

The `id` field (along with the `.id` getter, `set_id()`, and `id=` constructor argument) is removed from {class}`~ommx.Constraint` and its variants ({class}`~ommx.IndicatorConstraint` / {class}`~ommx.OneHotConstraint` / {class}`~ommx.Sos1Constraint` / {class}`~ommx.EvaluatedConstraint` / {class}`~ommx.SampledConstraint` / `RemovedConstraint`). A constraint's ID now exists only as the key of the `dict[int, Constraint]` passed to {meth}`Instance.from_components <ommx.Instance.from_components>`.

```python
# Before (2.5.1)
c = Constraint(function=x + y, equality=Constraint.EQUAL_TO_ZERO, id=5)
Instance.from_components(..., constraints=[c], ...)

# After (3.0.0a2)
c = Constraint(function=x + y, equality=Constraint.EQUAL_TO_ZERO)
Instance.from_components(..., constraints={5: c}, ...)
```

Global ID counters (`next_constraint_id` and friends) and per-constraint `to_bytes` / `from_bytes` are also removed. For full details and migration steps, see the [Python SDK v2 to v3 Migration Guide](../migration/python_sdk_v2_to_v3.md).

### 🆕 First-class special constraint types ([#789](https://github.com/Jij-Inc/ommx/pull/789), [#790](https://github.com/Jij-Inc/ommx/pull/790), [#795](https://github.com/Jij-Inc/ommx/pull/795), [#796](https://github.com/Jij-Inc/ommx/pull/796), [#798](https://github.com/Jij-Inc/ommx/pull/798))

In addition to regular constraints, the following three special constraint types are now first-class citizens — they can be passed to `Instance.from_components` via `indicator_constraints=` / `one_hot_constraints=` / `sos1_constraints=`, and read back through {meth}`~ommx.Solution.constraints_df` / {meth}`~ommx.SampleSet.constraints_df` with `kind=` selecting the family.

- {class}`~ommx.IndicatorConstraint` — conditional constraint on a binary variable (new)
- {class}`~ommx.OneHotConstraint` — replaces the previous `ConstraintHints.OneHot` metadata
- {class}`~ommx.Sos1Constraint` — replaces the previous `ConstraintHints.Sos1` metadata

For concrete usage, evaluation-result access, and the Indicator deactivation / activation workflow, see {class}`~ommx.IndicatorConstraint`, {class}`~ommx.OneHotConstraint`, {class}`~ommx.Sos1Constraint`.

Accordingly, the legacy `ConstraintHints` / `OneHot` / `Sos1` classes, the `Instance.constraint_hints` property, and the PySCIPOpt Adapter's `use_sos1` flag are removed.

### 🔄 numpy scalar support ([#794](https://github.com/Jij-Inc/ommx/pull/794))

The {class}`~ommx.Function` constructor now accepts `numpy.integer` and `numpy.floating` values. In v2.5.1, `Function(numpy.int64(3))` raised `TypeError`.

## 3.0.0 Alpha 1

[![Static Badge](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.0.0a1-orange?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.0.0a1)

See the GitHub Release above for full details. The following summarizes the main changes. This is a pre-release version. APIs may change before the final release.

### Complete Rust re-export of `ommx` and `ommx.artifact` types ([#770](https://github.com/Jij-Inc/ommx/pull/770), [#771](https://github.com/Jij-Inc/ommx/pull/771), [#774](https://github.com/Jij-Inc/ommx/pull/774), [#775](https://github.com/Jij-Inc/ommx/pull/775), [#782](https://github.com/Jij-Inc/ommx/pull/782))

Python SDK 3.0.0 is fully based on Rust/PyO3.
In 2.0.0, the core implementation was rewritten in Rust while Python wrapper classes remained for compatibility. In 3.0.0, those Python wrappers are removed entirely — all types in `ommx` and `ommx.artifact` are now direct re-exports from Rust, and the `protobuf` Python runtime dependency is eliminated. The `.raw` attribute that previously provided access to the underlying PyO3 implementation has also been removed.

### Migration to Sphinx and ReadTheDocs hosting ([#780](https://github.com/Jij-Inc/ommx/pull/780), [#785](https://github.com/Jij-Inc/ommx/pull/785))

In v2, the Sphinx-based API Reference and Jupyter Book-based documentation were each hosted on [GitHub Pages](https://jij-inc.github.io/ommx/en/introduction.html). In v3, documentation has been fully migrated to Sphinx and is now hosted on [ReadTheDocs](https://jij-inc-ommx.readthedocs-hosted.com/en/latest/). GitHub Pages will continue to host the documentation as of v2.5.1, but all future updates will be on ReadTheDocs only.
