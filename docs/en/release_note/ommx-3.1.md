# OMMX Python SDK 3.1.x

## Unreleased

## 3.1.1

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.1.1-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.1.1)

### ⚡ Faster constraint addition in large models ([#1489](https://github.com/Jij-Inc/ommx/pull/1489))

{meth}`ommx.Instance.add_constraint` and {meth}`ommx.ParametricInstance.add_constraint`
now check only the IDs each constraint references. Adding a constraint in a
loop no longer rebuilds the full set of declared IDs on every iteration.

### ⚡ Faster integer slack conversion for sparse inequalities ([#1488](https://github.com/Jij-Inc/ommx/pull/1488))

When introducing integer slack variables, {meth}`~ommx.Instance.to_qubo` and
{meth}`~ommx.Instance.to_hubo` now look up kinds and bounds only for variables
in each inequality. This also applies to inequalities generated from Indicator
constraints.

### ⚡ Faster Big-M conversion for sparse Indicator constraints ([#1487](https://github.com/Jij-Inc/ommx/pull/1487))

{meth}`~ommx.Instance.convert_all_indicators_to_constraints` now collects bounds
only for variables in each Indicator body. The Big-M values and the resulting
constraints stay the same.

## 3.1.0

[![GitHub Release](https://img.shields.io/badge/GitHub_Release-Python_SDK_3.1.0-blue?logo=github)](https://github.com/Jij-Inc/ommx/releases/tag/python-3.1.0)

### 🛠 ⚠ Fix large OCI uploads and restrict registry token issuers ([#1481](https://github.com/Jij-Inc/ommx/pull/1481))

**If you use a self-hosted registry**, check the registry and token service
URLs before upgrading. If their schemes, hosts or ports differ, pushes and
pulls that worked in 3.0 can fail even with valid credentials.
OMMX [does not yet support custom trusted token origins](https://github.com/Jij-Inc/ommx/issues/1482).
For `registry.gitlab.com` on the default HTTPS port, OMMX trusts
`https://gitlab.com` as the token issuer.

The SDK and CLI now upload each missing blob in a single `PUT` on all OCI
registries. This fixes uploads of layers larger than 4 MiB to Google Artifact
Registry. If you use a proxy, allow request bodies as large as your largest blob.

For remote lookups, HTTP 403 from the token endpoint now raises
{class}`~ommx.artifact.RemoteArtifactAuthorizationError` and HTTP 5xx raises
{class}`~ommx.artifact.RemoteArtifactTransportError`.

### 🛠 ⚠ Detect infeasibility during partial evaluation ([#1470](https://github.com/Jij-Inc/ommx/pull/1470))

{meth}`~ommx.Instance.partial_evaluate` can now raise
{class}`~ommx.InfeasibleDetected` where 3.0 returned an infeasible subproblem.
Catch it when fixing variables. Call `explain()` to see the conflicting
constraint or variable and any propagation steps omitted from the traceback.

```python
import ommx

instance = ommx.Instance.minimize()
x = instance.new_binary("x")
instance.add_constraint(x == 1)
try:
    instance.partial_evaluate({x.id: 0})
except ommx.InfeasibleDetected as error:
    print(error.explain())
```

The conflict applies after both supplied and propagated fixings. For example,
SOS1 can force a variable to zero even when its lower bound is one. This raises
`InfeasibleDetected`. Supplying that zero directly still raises `ValueError`.

### 🛠 Accept SOS1 members fixed within the zero tolerance ([#1464](https://github.com/Jij-Inc/ommx/pull/1464))

With `atol=1e-6`, fixing a continuous member of `SOS1(z, w)` to `z=5e-7`
now leaves `w` free to take any value in its domain. Partial evaluation
removes `z` from the active SOS1 constraint and retains its value for
substitution. The reported violation can decrease. Evaluate the original
instance for the original violation or a tighter tolerance.

### 🛠 ⚠ Track the regular constraint created from an Indicator ([#1465](https://github.com/Jij-Inc/ommx/pull/1465))

When partial evaluation turns a triggered Indicator into a regular constraint,
the inactive Indicator's `inactive_reason_parameters["constraint_id"]` gives
the new ID as a string.

Update exact matches on `inactive_reason` for Indicator, OneHot and SOS1
constraints deactivated by partial evaluation. The reason changed from
`ommx.Instance.partial_evaluate.unit_propagation` to `ommx.Instance.partial_evaluate`.
When reading serialized 3.0 instances, accept both strings and allow
`"constraint_id"` to be absent.

### 🆕 Read the installed Python SDK version ([#1461](https://github.com/Jij-Inc/ommx/pull/1461))

`ommx.__version__` reports the installed Python distribution version.
The Rust SDK is versioned independently.

```python
import ommx

print(ommx.__version__)
```
