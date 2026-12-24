Multiple candidate assignments, each identified by a sample ID.

Each candidate is a {class}`~ommx.State`: a mapping from variable IDs to values.
Sample IDs identify candidates, independently of the variable IDs within each
candidate. Samples does not evaluate an objective or establish feasibility.
Pass it to {meth}`~ommx.Instance.evaluate_samples` to obtain a
{class}`~ommx.SampleSet`, just as evaluating one State produces a
{class}`~ommx.Solution`.

**Choose sample IDs or assign them automatically**

A mapping from sample IDs to States or variable-value mappings preserves
the supplied IDs. Use these IDs to associate results with a sampler's records.
An iterable of States or variable-value mappings assigns IDs from 0 in
iteration order.

>>> from ommx import Samples, State
>>> explicit = Samples({10: {0: 1, 1: 0}, 20: State({0: 0, 1: 1})})
>>> assert explicit.sample_ids() == {10, 20}
>>> assert explicit.get_state(20).entries == {0: 0.0, 1: 1.0}
>>> automatic = Samples([{0: 1, 1: 0}, {0: 0, 1: 1}])
>>> assert automatic.sample_ids() == {0, 1}

Identical assignments may occur under different IDs. {meth}`~ommx.Samples.num_samples`
counts sample IDs, not distinct assignments; the IDs remain available after
evaluation.

>>> repeated = Samples([{0: 1}, {0: 1}])
>>> assert repeated.num_samples() == 2
>>> assert repeated.sample_ids() == {0, 1}
>>> assert repeated.get_state(0).entries == repeated.get_state(1).entries

**Accepted inputs**

The constructor also accepts an existing Samples object, one State, or a
nonempty variable-value mapping. A single assignment receives sample ID 0.
If all values convert to floats, the mapping represents a single assignment,
even when those values also implement the mapping protocol.
An empty mapping or empty iterable creates no samples. Use ``[{}]`` or
``State({})`` to represent one empty assignment.

>>> single = Samples({5: 1.0})
>>> assert single.sample_ids() == {0}
>>> assert single.get_state(0).entries == {5: 1.0}
>>> assert Samples({}).num_samples() == 0
>>> assert Samples([{}]).num_samples() == 1
>>> assert Samples(State({})).num_samples() == 1

{meth}`~ommx.Instance.evaluate_samples` accepts these inputs directly, so an
explicit Samples construction is optional. {meth}`~ommx.Samples.append` adds
an assignment under one or more new IDs and rejects empty ID lists and
duplicate IDs without changing the collection. Sample IDs identify candidates;
they are independent of the variable IDs in each State. An empty State can
represent a candidate for a constant model. Whether a State supplies the
variables required by a particular Instance is checked at evaluation time.
