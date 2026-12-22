Create a new Instance by fixing decision variables from a supplied state.

The original Instance remains unchanged. The new Instance validates and
canonicalizes supplied values, fixes the specified variables, and substitutes
them into active expressions. Use this to study a configuration or optimize
the remaining variables under chosen conditions.

Named functions and existing inactive constraints retain their original
expressions as Interpretation Context. The new Instance stores fixed values
and normalizes dependencies; {meth}`~ommx.Instance.evaluate` and
{meth}`~ommx.Instance.evaluate_samples` populate those values before evaluating
the retained expressions. Calling {meth}`~ommx.NamedFunction.partial_evaluate`
on an individual named function still rewrites that function's expression.

`state` accepts a {class}`~ommx.State` or an ID-to-value mapping. `atol` is the
absolute tolerance. Passing `None` uses the default from {func}`~ommx.get_default_atol`.

**Detecting infeasibility**

Catch {class}`~ommx.InfeasibleDetected` when supplied or propagated fixings
make an active constraint infeasible. This happens when two SOS1 members
have magnitude greater than `atol`, a OneHot row has multiple ones or all
members fixed to zero, or an active equality or inequality reduces to a
constant whose violation exceeds `atol`. When no variables remain in a row,
the check evaluates expressions such as `signum(x)` and `x ** -1` at the
supplied tolerance. In the final check of constant rows, a violation takes
precedence over an undefined expression in another row, regardless of row
order. If no constant row violates its constraint, an undefined expression
such as zero raised to a negative power raises `ValueError`. Errors during
substitution stop the operation before this check.

A propagated fixing outside a variable's domain also raises
{class}`~ommx.InfeasibleDetected`. For example, zero is outside the finite
set `{-1, 1}` even though it lies between the two values. The exception
identifies the conflicting constraint or variable.

If propagation fixed additional variables before the contradiction, the
traceback shows those fixings in order.
Here SOS1 fixes `x1` to zero, so OneHot must select `x2`. This contradicts
the equality `x2 == 0`.

```pycon
>>> import ommx
>>> x = [ommx.DecisionVariable.binary(i) for i in range(3)]
>>> instance = ommx.Instance.from_components(
...     decision_variables=x,
...     objective=0,
...     sense=ommx.Sense.Minimize,
...     active_sos1_constraints={7: ommx.Sos1Constraint(variables=x[:2])},
...     active_one_hot_constraints={8: ommx.OneHotConstraint(variables=x[1:])},
...     active_constraints={9: x[2] == 0},
... )
>>> instance.partial_evaluate({0: 1}, atol=1e-6)
Traceback (most recent call last):
    ...
ommx.InfeasibleDetected: Partial evaluation failed at ConstraintID(9): Propagation: 2 additional fixings
  1. Sos1ConstraintID(7)  x0 = 1  =>  x1 = 0
  2. OneHotConstraintID(8)  x1 = 0  =>  x2 = 1
  Conflict in ConstraintID(9)  Constraint(x2 == 0): constant residual 1 violates f(x) == 0 (atol=0.000001)

```

Each numbered step groups the variables fixed together by one constraint.
The traceback shows up to 10 steps. For longer traces it shows the first 3
and the last 5, keeping their original numbers. Each side of `=>` shows
at most 5 variables. The traceback also shortens long constraint rows
and shows at most 5 values of a finite domain. Omission counts indicate
what was hidden. The conflicting ID and reason always remain visible.
For an all-zero OneHot conflict, the full explanation lists every member
at the start of the call, including zeros removed during propagation.

Call {meth}`~ommx.InfeasibleDetected.explain` for the complete
explanation. Here the traceback summarizes six simultaneous fixings,
while `explain()` shows all six.

```pycon
>>> xs = [ommx.DecisionVariable.binary(i) for i in range(7)]
>>> wide = ommx.Instance.from_components(
...     decision_variables=xs,
...     objective=0,
...     sense=ommx.Sense.Minimize,
...     active_sos1_constraints={7: ommx.Sos1Constraint(variables=xs)},
...     active_constraints={9: xs[6] == 1},
... )
>>> try:
...     wide.partial_evaluate({0: 1}, atol=1e-6)
... except ommx.InfeasibleDetected as error:
...     print(str(error).splitlines()[1])
...     print(error.explain().splitlines()[1])
  1. Sos1ConstraintID(7)  x0 = 1  =>  x1 = 0, x2 = 0, x3 = 0, x4 = 0, x5 = 0, ... (+1 more)
  1. Sos1ConstraintID(7)  x0 = 1  =>  x1 = 0, x2 = 0, x3 = 0, x4 = 0, x5 = 0, x6 = 0

```

The trace can include fixings unrelated to the final contradiction.
Simultaneous fixings appear in variable ID order in the full explanation.

For example, fixing `z=1` in `SOS1(z, w)` with `atol < 1` fixes an unfixed
`w` to exactly zero, even if `w` is continuous. All other constraints use
that exact zero. The exception applies to the problem after propagation.
Direct evaluation of the original Instance may accept a candidate with
a small nonzero `w` within `atol`. Keep `atol` fixed across partial evaluation
and evaluation.

If `1 <= w <= 2`, the propagated zero violates the lower bound. Supplying
`w=0` directly in `state` instead raises `ValueError` during input validation.

```pycon
>>> w = ommx.DecisionVariable.continuous(1, lower=1, upper=2)
>>> z = ommx.DecisionVariable.binary(2)
>>> bounded = ommx.Instance.from_components(
...     decision_variables=[w, z],
...     objective=0,
...     sense=ommx.Sense.Minimize,
...     active_constraints={},
...     active_sos1_constraints={7: ommx.Sos1Constraint(variables=[z, w])},
... )
>>> bounded.partial_evaluate({2: 1}, atol=1e-6)
Traceback (most recent call last):
    ...
ommx.InfeasibleDetected: Partial evaluation failed at VariableID(1): Propagation: 1 additional fixing
  1. Sos1ConstraintID(7)  x2 = 1  =>  x1 = 0
  Conflict in VariableID(1): fixed value 0 is outside [1, 2] (atol=0.000001)

```

**A fixed subproblem is not necessarily equivalent to the original**

For a binary variable, minimizing `x` has optimum zero, while fixing `x=1`
leaves a subproblem whose optimum is one. Evaluation can restore that fixed
value without establishing optimality for the original problem:

```pycon
>>> from ommx import Instance
>>> source = Instance.minimize()
>>> x = source.new_binary("x")
>>> source.objective = x
>>> original_candidate = source.evaluate({x.id: 0})
>>> conditioned = source.partial_evaluate({x.id: 1})
>>> conditioned_candidate = conditioned.evaluate({})
>>> assert original_candidate.feasible and original_candidate.objective == 0.0
>>> assert conditioned_candidate.feasible and conditioned_candidate.objective == 1.0
>>> assert conditioned_candidate.state.entries[x.id] == 1.0
>>> assert {v.id for v in source.active_decision_variables} == {x.id}

```

The optimum claims here follow by comparing the two binary values, not from
`evaluate`. If the original constraints already force the fixed value, fixing
it may instead be a simplification that preserves all feasible candidates.
This method does not prove that the remaining constraints are feasible; evaluate
an actual candidate to check them.

**Canonicalization and retained output values**

After kind and bound validation, accepted supplied coordinates follow the
Instance-owned rules in {meth}`~ommx.Instance.populate_state` before propagation
and substitution. Non-fixed, non-dependent Continuous and SemiContinuous values
are not rounded. Existing fixed values remain authoritative, and dependent
inputs remain consistency assertions. Values outside the partial-evaluation
acceptance contract remain rejected. The new Instance rewrites only active
expressions while retaining canonical fixed values for output evaluation.

When an SOS1 constraint stays active, fixed members with absolute value at
most `atol` are removed from it. This preserves SOS1 feasibility at that
tolerance, but the violation can decrease. Evaluate the original Instance
for the original violation or to check a tighter tolerance.

```pycon
>>> from ommx import DecisionVariable, Instance, Sense
>>> x = DecisionVariable.binary(0)
>>> instance = Instance.from_components(
...     decision_variables=[x], objective=3 * x, active_constraints={}, sense=Sense.Maximize
... )
>>> assert instance.convert_active_objective(Sense.Minimize)
>>> fixed = instance.partial_evaluate({0: 1.0000005}, atol=1e-6)
>>> assert instance.required_ids() == {0}
>>> assert fixed.required_ids() == set()
>>> assert fixed.objective.evaluate({}) == -3.0
>>> assert fixed.attached_decision_variable(0).substituted_value == 1.0
>>> solution = fixed.evaluate({})
>>> assert (solution.sense, solution.objective) == (Sense.Maximize, 3.0)

```
