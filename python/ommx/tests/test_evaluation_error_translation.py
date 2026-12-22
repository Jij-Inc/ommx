from ommx import ConstraintID, IndicatorConstraintID
import math
import pickle
import sys
import traceback
import typing

import pytest

import ommx


def _attached_constraint_with_missing_state():
    variable = ommx.DecisionVariable.continuous(1)
    instance = ommx.Instance.from_components(
        decision_variables=[variable],
        objective=0,
        active_constraints={0: variable == 0},
        sense=ommx.Sense.Minimize,
    )
    return instance.active_constraints[ConstraintID(0)].evaluate({})


def _instance_with_required_variable() -> ommx.Instance:
    variable = ommx.DecisionVariable.continuous(1)
    return ommx.Instance.from_components(
        decision_variables=[variable],
        objective=variable,
        active_constraints={},
        sense=ommx.Sense.Minimize,
    )


def _instance_with_one_hot_constraint() -> ommx.Instance:
    variables = [ommx.DecisionVariable.binary(1), ommx.DecisionVariable.binary(2)]
    return ommx.Instance.from_components(
        decision_variables=variables,
        objective=0,
        active_constraints={},
        active_one_hot_constraints={0: ommx.OneHotConstraint(variables=variables)},
        sense=ommx.Sense.Minimize,
    )


def _dependent_instance_y_eq_scaled_x(coefficient: float) -> ommx.Instance:
    x = ommx.DecisionVariable.continuous(1)
    y = ommx.DecisionVariable.continuous(10)
    instance = ommx.Instance.from_components(
        decision_variables=[x, y],
        objective=y,
        active_constraints={},
        sense=ommx.Sense.Minimize,
    )
    instance.substitute({10: coefficient * x})
    return instance


def _instance_with_sos1_lower_bound(*, as_row: bool = False) -> ommx.Instance:
    w = ommx.DecisionVariable.continuous(1, lower=0.0 if as_row else 1.0, upper=2.0)
    z = ommx.DecisionVariable.continuous(2)
    return ommx.Instance.from_components(
        decision_variables=[w, z],
        objective=0,
        active_constraints={9: w >= 1} if as_row else {},
        active_sos1_constraints={0: ommx.Sos1Constraint(variables=[w, z])},
        sense=ommx.Sense.Minimize,
    )


def _instance_with_indicator_constraint() -> ommx.Instance:
    variable = ommx.DecisionVariable.continuous(1)
    indicator = ommx.DecisionVariable.binary(10)
    return ommx.Instance.from_components(
        decision_variables=[variable, indicator],
        objective=0,
        active_constraints={},
        active_indicator_constraints={
            0: ommx.IndicatorConstraint(
                indicator_variable=indicator,
                function=variable,
                equality=ommx.Equality.LessThanOrEqualToZero,
            )
        },
        sense=ommx.Sense.Minimize,
    )


@pytest.mark.parametrize(
    "operation",
    [
        lambda: ommx.Linear({1: 1.0}).evaluate({}),
        lambda: ommx.Quadratic([1], [1], [1.0]).evaluate({}),
        lambda: ommx.Polynomial({(1,): 1.0}).evaluate({}),
        lambda: ommx.Function.from_linear(ommx.Linear({1: 1.0})).evaluate({}),
        lambda: (ommx.DecisionVariable.continuous(1) == 0).evaluate({}),
        lambda: ommx.NamedFunction(
            id=0, function=ommx.DecisionVariable.continuous(1)
        ).evaluate({}),
        _attached_constraint_with_missing_state,
        lambda: _instance_with_required_variable().evaluate({}),
        lambda: _instance_with_required_variable().evaluate_samples({7: {}}),
    ],
)
def test_missing_state_entries_raise_value_error_across_entrypoints(operation) -> None:
    with pytest.raises(ValueError):
        operation()


def test_missing_state_entries_report_all_required_ids() -> None:
    with pytest.raises(ValueError) as error:
        ommx.Linear({1: 1.0, 2: 1.0}).evaluate({})

    assert "1" in str(error.value)
    assert "2" in str(error.value)


def test_instance_state_shape_errors_raise_value_error() -> None:
    instance = _instance_with_required_variable()

    with pytest.raises(ValueError, match="missing required variable IDs"):
        instance.populate_state({})
    with pytest.raises(ValueError, match="unknown variable IDs"):
        instance.populate_state({1: 0.0, 99: 0.0})


def test_fixed_state_conflict_reuses_decision_variable_value_error() -> None:
    instance = _instance_with_required_variable().partial_evaluate({1: 0.0})

    with pytest.raises(ValueError, match="cannot be overwritten"):
        instance.populate_state({1: 1.0})


@pytest.mark.parametrize(
    "operation",
    [
        lambda: _instance_with_indicator_constraint().evaluate({1: 0.0, 10: 0.5}),
        lambda: _instance_with_indicator_constraint().evaluate_samples(
            {7: {1: 0.0, 10: 0.5}}
        ),
    ],
)
def test_invalid_indicator_value_reuses_decision_variable_value_error(
    operation,
) -> None:
    with pytest.raises(ValueError, match="invalid binary value"):
        operation()


def test_non_binary_value_without_indicator_semantics_remains_infeasible() -> None:
    variable = ommx.DecisionVariable.binary(1)
    instance = ommx.Instance.from_components(
        decision_variables=[variable],
        objective=variable,
        active_constraints={},
        sense=ommx.Sense.Minimize,
    )

    assert not instance.evaluate({1: 0.5}).feasible


def test_non_finite_dependent_evaluation_falls_back_to_runtime_error() -> None:
    instance = _dependent_instance_y_eq_scaled_x(sys.float_info.max)

    with pytest.raises(RuntimeError, match="failed to evaluate dependent variable"):
        instance.populate_state({1: sys.float_info.max})


def test_dependency_partial_evaluation_overflow_falls_back_to_runtime_error() -> None:
    instance = _dependent_instance_y_eq_scaled_x(sys.float_info.max)

    with pytest.raises(RuntimeError, match="failed to normalize dependent variable"):
        instance.partial_evaluate({1: sys.float_info.max})


def test_constraint_restore_overflow_falls_back_to_runtime_error() -> None:
    variable = ommx.DecisionVariable.continuous(1)
    instance = ommx.Instance.from_components(
        decision_variables=[variable],
        objective=0,
        active_constraints={0: sys.float_info.max * variable <= 0},
        sense=ommx.Sense.Minimize,
    )
    instance.deactivate_constraint(0, "test")
    instance = instance.partial_evaluate({1: sys.float_info.max})

    with pytest.raises(RuntimeError, match="failed to normalize inactive constraint"):
        instance.activate_constraint(0)

    assert instance.active_constraints == {}
    assert set(instance.inactive_constraints) == {ConstraintID(0)}


def test_indicator_constraint_restore_overflow_falls_back_to_runtime_error() -> None:
    variable = ommx.DecisionVariable.continuous(1)
    indicator = ommx.DecisionVariable.binary(10)
    instance = ommx.Instance.from_components(
        decision_variables=[variable, indicator],
        objective=0,
        active_constraints={},
        active_indicator_constraints={
            0: ommx.IndicatorConstraint(
                indicator_variable=indicator,
                function=sys.float_info.max * variable,
                equality=ommx.Equality.LessThanOrEqualToZero,
            )
        },
        sense=ommx.Sense.Minimize,
    )
    instance.deactivate_indicator_constraint(0, "test")
    instance = instance.partial_evaluate({1: sys.float_info.max})

    with pytest.raises(
        RuntimeError, match="failed to normalize inactive indicator constraint"
    ):
        instance.activate_indicator_constraint(0)

    assert not any(
        isinstance(cid, IndicatorConstraintID) for cid in instance.active_constraints
    )
    assert set(
        (
            cid
            for cid in instance.inactive_constraints
            if isinstance(cid, IndicatorConstraintID)
        )
    ) == {IndicatorConstraintID(0)}


@pytest.mark.parametrize("value", [float("nan"), 0.5])
def test_partial_evaluate_validates_state_before_special_constraint_propagation(
    value: float,
) -> None:
    instance = _instance_with_one_hot_constraint()

    with pytest.raises(ValueError):
        instance.partial_evaluate({1: value})


def test_partial_evaluate_reports_all_unknown_state_entries() -> None:
    instance = _instance_with_one_hot_constraint()

    with pytest.raises(ValueError, match="unknown variable IDs") as error:
        instance.partial_evaluate({99: 0.0, 100: 0.0})

    assert "99" in str(error.value)
    assert "100" in str(error.value)


@pytest.mark.parametrize("value", [0.0, 1.0])
def test_one_hot_contradiction_identifies_the_row(value: float) -> None:
    instance = _instance_with_one_hot_constraint()
    with pytest.raises(
        ommx.InfeasibleDetected,
        match=rf"OneHotConstraintID\(0\).*fixed to {int(value)}",
    ) as error:
        instance.partial_evaluate({1: value, 2: value})
    assert type(error.value) is ommx.InfeasibleDetected
    if value == 0:
        assert "OneHotConstraint(x1, x2)" in error.value.explain()
    assert instance.partial_evaluate({1: value}).evaluate({}).feasible


def test_sos1_contradiction_requires_two_valid_nonzeros() -> None:
    xs = [ommx.DecisionVariable.continuous(i) for i in range(3)]
    instance = ommx.Instance.from_components(
        decision_variables=xs,
        objective=0,
        active_constraints={},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=xs)},
        sense=ommx.Sense.Minimize,
    )
    atol = 0.125
    outside = math.nextafter(atol, math.inf)
    before = instance.to_v2_bytes()
    with pytest.raises(
        ommx.InfeasibleDetected,
        match=r"Sos1ConstraintID\(7\).*VariableID\(0\).*VariableID\(1\)",
    ):
        instance.partial_evaluate({0: 1, 1: -outside}, atol=atol)
    with pytest.raises(ValueError):
        instance.partial_evaluate({0: 1, 1: 1, 2: math.inf}, atol=atol)
    assert instance.to_v2_bytes() == before
    partial = instance.partial_evaluate({0: 1, 1: -atol}, atol=atol)
    assert partial.evaluate({}, atol=atol).feasible


@pytest.mark.parametrize("fallback", [False, True])
@pytest.mark.parametrize("equality", [False, True])
def test_constant_contradiction_is_inclusive_at_atol(
    fallback: bool, equality: bool
) -> None:
    x, y, z = [ommx.DecisionVariable.continuous(i) for i in range(3)]
    instance = ommx.Instance.from_components(
        decision_variables=[x, y, z],
        objective=0,
        active_constraints={13: x == 0 if equality else x <= 0},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=[y, z])}
        if fallback
        else {},
        sense=ommx.Sense.Minimize,
    )
    atol = 0.125
    sign = -1 if equality else 1
    with pytest.raises(ommx.InfeasibleDetected, match=r"ConstraintID\(13\).*residual"):
        instance.partial_evaluate({0: sign * math.nextafter(atol, math.inf)}, atol=atol)
    partial = instance.partial_evaluate({0: sign * atol}, atol=atol)
    assert partial.evaluate({1: 0, 2: 0}, atol=atol).feasible


def test_infeasible_detected_explain_type_hints() -> None:
    assert typing.get_type_hints(ommx.InfeasibleDetected.explain) == {
        "self": ommx.InfeasibleDetected,
        "return": str,
    }


def test_infeasible_detected_explains_propagation_and_direct_substitution() -> None:
    xs = [ommx.DecisionVariable.binary(i) for i in range(3)]
    instance = ommx.Instance.from_components(
        decision_variables=xs,
        objective=0,
        active_constraints={9: xs[2] == 0},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=xs[:2])},
        active_one_hot_constraints={8: ommx.OneHotConstraint(variables=xs[1:])},
        sense=ommx.Sense.Minimize,
    )
    sos1 = "Sos1ConstraintID(7)  x0 = 1  =>  x1 = 0"
    one_hot = "OneHotConstraintID(8)  x1 = 0  =>  x2 = 1"
    before = instance.to_v2_bytes()
    for fixed, expected in [
        ({0: 1}, (sos1, one_hot)),
        ({1: 0}, (one_hot,)),
        ({0: 1, 1: 0, 2: 1}, ()),
    ]:
        with pytest.raises(
            ommx.InfeasibleDetected, match=r"ConstraintID\(9\)"
        ) as error:
            instance.partial_evaluate(fixed, atol=1e-6)
        if len(expected) == 2:
            # The standard traceback must explain the entire cascade without
            # requiring the caller to catch the exception and inspect attributes.
            rendered = "".join(
                traceback.format_exception(
                    type(error.value), error.value, error.value.__traceback__
                )
            )
            assert rendered.endswith(
                "ommx.InfeasibleDetected: Partial evaluation failed at ConstraintID(9): "
                "Propagation: 2 additional fixings\n"
                "  1. Sos1ConstraintID(7)  x0 = 1  =>  x1 = 0\n"
                "  2. OneHotConstraintID(8)  x1 = 0  =>  x2 = 1\n"
                "  Conflict in ConstraintID(9)  Constraint(x2 == 0): "
                "constant residual 1 violates f(x) == 0 (atol=0.000001)\n"
            )
        assert type(error.value) is ommx.InfeasibleDetected
        assert not hasattr(error.value, "propagation_history")
        full = error.value.explain()
        assert full == str(error.value)
        assert full.splitlines()[1:-1] == [
            f"  {i}. {step}" for i, step in enumerate(expected, start=1)
        ]
        assert "constant residual 1" in full
        assert instance.to_v2_bytes() == before


@pytest.mark.parametrize("steps", [10, 11, 24])
def test_propagation_traceback_keeps_the_start_and_end_of_a_chain(steps: int) -> None:
    xs = [ommx.DecisionVariable.binary(i) for i in range(steps + 1)]
    # Each pair is OneHot, so x0 = 1 forces the bits to alternate.
    instance = ommx.Instance.from_components(
        decision_variables=xs,
        objective=0,
        active_constraints={77: xs[-1] == steps % 2},
        active_one_hot_constraints={
            i: ommx.OneHotConstraint(variables=xs[i : i + 2]) for i in range(steps)
        },
        sense=ommx.Sense.Minimize,
    )
    with pytest.raises(ommx.InfeasibleDetected) as caught:
        instance.partial_evaluate({0: 1}, atol=1e-6)

    exc = caught.value
    summary = "".join(traceback.format_exception_only(type(exc), exc))
    # The exception must explain itself without the caller's frame or model.
    exc.__traceback__ = None
    del instance
    assert not hasattr(exc, "_full_explanation")
    if steps > 10:
        assert not isinstance(getattr(exc, "_full_diagnostic"), str)
    else:
        assert not hasattr(exc, "_full_diagnostic")
    full = exc.explain()
    assert exc.explain() == full
    assert pickle.loads(pickle.dumps(exc)).explain() == full
    lines = [
        f"  {i + 1}. OneHotConstraintID({i})  x{i} = {1 - i % 2}  =>  x{i + 1} = {i % 2}"
        for i in range(steps)
    ]
    assert full.splitlines()[1:-1] == lines
    assert type(exc) is ommx.InfeasibleDetected
    assert not hasattr(exc, "propagation_history")
    conflict = full.splitlines()[-1]
    assert "Conflict in ConstraintID(77)" in conflict
    assert "constant residual" in conflict and "atol=0.000001" in conflict
    if steps == 10:
        assert summary.splitlines()[1:-1] == lines
        assert str(exc) == full
    else:
        assert f"{steps} steps, {steps} additional fixings" in summary
        assert summary.splitlines()[1:-2] == [
            *lines[:3],
            f"  ... {steps - 8} steps omitted ...",
            *lines[-5:],
        ]
        assert "explain()" in summary and "propagation_history" not in summary
        assert "omitted" not in full
    assert conflict in summary


@pytest.mark.parametrize("width", [5, 6, 100])
@pytest.mark.parametrize("one_hot", [False, True])
def test_propagation_traceback_groups_and_limits_simultaneous_fixings(
    width: int, one_hot: bool
) -> None:
    xs = [ommx.DecisionVariable.binary(i) for i in range(2 * width)]
    instance = ommx.Instance.from_components(
        decision_variables=xs,
        objective=0,
        active_constraints={9: xs[-1] == 1},
        active_one_hot_constraints={7: ommx.OneHotConstraint(variables=xs)}
        if one_hot
        else {},
        active_sos1_constraints={}
        if one_hot
        else {7: ommx.Sos1Constraint(variables=xs)},
        sense=ommx.Sense.Minimize,
    )
    # The last supplied variable is the decisive one. The other half of
    # the row is fixed to zero simultaneously, including the conflicting bit.
    fixed = {i: int(i == width - 1) for i in range(width)}
    with pytest.raises(ommx.InfeasibleDetected) as caught:
        instance.partial_evaluate(fixed)
    exc = caught.value
    summary = str(exc)
    full = exc.explain()
    source = ommx.OneHotConstraintID(7) if one_hot else ommx.Sos1ConstraintID(7)
    assert type(exc) is ommx.InfeasibleDetected
    inputs = ", ".join(f"x{i} = {value}" for i, value in fixed.items())
    outputs = ", ".join(f"x{i} = 0" for i in range(width, 2 * width))
    assert full.splitlines()[1] == f"  1. {source!r}  {inputs}  =>  {outputs}"
    assert f"x{width - 1} = 1" in summary
    assert full.splitlines()[-1] in summary
    if width == 5:
        assert summary == full
    else:
        assert f"1 step, {width} additional fixings" in summary
        assert summary.count(f"... (+{width - 5} more)") == 2
        assert summary.splitlines()[1].count(" = ") == 10
        assert "explain()" in summary and "..." not in full


def test_propagation_traceback_before_one_hot_failure() -> None:
    xs = [ommx.DecisionVariable.binary(i) for i in range(4)]
    instance = ommx.Instance.from_components(
        decision_variables=xs,
        objective=0,
        active_constraints={},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=xs)},
        active_one_hot_constraints={8: ommx.OneHotConstraint(variables=xs[1:])},
        sense=ommx.Sense.Minimize,
    )
    # SOS1 fixes both remaining members, then OneHot fails in the next pass.
    with pytest.raises(
        ommx.InfeasibleDetected, match=r"OneHotConstraintID\(8\)"
    ) as error:
        instance.partial_evaluate({0: 1, 2: 0})
    assert "1. Sos1ConstraintID(7)  x0 = 1, x2 = 0  =>  x1 = 0, x3 = 0" in str(
        error.value
    )
    assert "Conflict in OneHotConstraintID(8)  OneHotConstraint(x1, x2, x3)" in str(
        error.value
    )
    assert error.value.explain() == str(error.value)


@pytest.mark.parametrize("propagate", [False, True])
@pytest.mark.parametrize("kind", ["regular", "indicator", "one_hot"])
def test_wide_conflict_keeps_the_reason_and_explains_the_entire_row(
    propagate: bool, kind: str
) -> None:
    xs = [ommx.DecisionVariable.binary(i) for i in range(1, 101)]
    z = ommx.DecisionVariable.binary(0)
    residual = ommx.Linear({x.id: 1 for x in xs}) - 1
    instance = ommx.Instance.from_components(
        decision_variables=[z, *xs],
        sense=ommx.Sense.Minimize,
        objective=0,
        active_constraints={9: residual == 0} if kind == "regular" else {},
        active_indicator_constraints={
            9: ommx.IndicatorConstraint(
                indicator_variable=z,
                function=residual,
                equality=ommx.Equality.EqualToZero,
            )
        }
        if kind == "indicator"
        else {},
        active_one_hot_constraints={9: ommx.OneHotConstraint(variables=xs)}
        if kind == "one_hot"
        else {},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=[z, *xs[-2:]])}
        if propagate
        else {},
    )
    # Leave two members free so OneHot cannot select the last member
    # before SOS1 runs. Only the final conflict needs abbreviation.
    fixed = {x.id: 0 for x in (xs[:-2] if propagate else xs)}
    with pytest.raises(ommx.InfeasibleDetected) as caught:
        instance.partial_evaluate({0: 1, **fixed})
    exc = caught.value
    summary = str(exc)
    exc.__traceback__ = None
    del instance
    full = exc.explain()
    assert "ConstraintID(9)" in summary
    assert not hasattr(exc, "_propagation_trace")
    assert isinstance(getattr(exc, "_full_diagnostic"), str) == (not propagate)
    assert "chars)" in summary and "explain()" in summary
    assert "chars)" not in full
    assert "x100" not in summary.split("ConstraintID(9)")[-1]
    assert "x100" in full.split("ConstraintID(9)")[-1]
    if kind == "one_hot":
        assert "fixed to 0" in summary
        assert (
            "OneHotConstraint(" + ", ".join(f"x{i}" for i in range(1, 101)) + ")"
            in full
        )
    else:
        assert "constant residual -1" in summary
        assert " + ".join(f"x{i}" for i in range(1, 101)) in full
    assert pickle.loads(pickle.dumps(exc)).explain() == full


@pytest.mark.parametrize("size", [5, 6, 1000])
def test_finite_domain_traceback_bounds_the_list_only(size: int) -> None:
    values = list(range(1, size + 1))
    w = ommx.DecisionVariable.finite_domain(0, values)
    z = ommx.DecisionVariable.binary(1)
    instance = ommx.Instance.from_components(
        decision_variables=[w, z],
        sense=ommx.Sense.Minimize,
        objective=0,
        active_constraints={},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=[w, z])},
    )
    with pytest.raises(ommx.InfeasibleDetected) as caught:
        instance.partial_evaluate({1: 1}, atol=0.125)
    exc = caught.value
    summary = str(exc)
    full = exc.explain()
    assert "Conflict in VariableID(0): fixed value 0 is outside" in summary
    assert "(atol=0.125)" in summary
    assert "{" + ", ".join(map(str, values)) + "}" in full
    if size == 5:
        assert summary == full
    else:
        assert f"{{1, 2, 3, 4, 5, ... (+{size - 5} more)}}" in summary
        assert "explain()" in summary and "..." not in full
        assert pickle.loads(pickle.dumps(exc)).explain() == full


def test_sos1_propagated_zero_has_the_same_effect_as_an_explicit_zero() -> None:
    z, w = [ommx.DecisionVariable.continuous(i) for i in range(2)]
    atol = 0.125
    instance = ommx.Instance.from_components(
        decision_variables=[z, w],
        objective=0,
        active_constraints={3: 4 * w == 2 * atol},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=[z, w])},
        sense=ommx.Sense.Minimize,
    )
    # A supplied small continuous value survives substitution. Only an
    # unfixed w is set to exactly zero by SOS1 propagation.
    candidate = {0: 1, 1: atol / 2}
    assert instance.evaluate(candidate, atol=atol).feasible
    assert (
        instance.partial_evaluate(candidate, atol=atol).evaluate({}, atol=atol).feasible
    )
    before = instance.to_v2_bytes()
    for fixed in [{0: 1}, {0: 1, 1: 0}]:
        with pytest.raises(
            ommx.InfeasibleDetected, match=r"ConstraintID\(3\).*residual -0\.25"
        ):
            instance.partial_evaluate(fixed, atol=atol)
        assert instance.to_v2_bytes() == before


def test_inactive_contradiction_does_not_rule_out_the_active_problem() -> None:
    x = ommx.DecisionVariable.binary(0)
    instance = ommx.Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={7: x == 0},
        sense=ommx.Sense.Minimize,
    )
    instance.deactivate_constraint(7, "reporting")
    solution = instance.partial_evaluate({0: 1}).evaluate({})
    assert solution.feasible_relaxed and not solution.feasible


@pytest.mark.parametrize("fallback", [False, True])
def test_only_triggered_indicators_can_contradict_fixings(fallback: bool) -> None:
    z = ommx.DecisionVariable.binary(0)
    w, x = [ommx.DecisionVariable.continuous(i) for i in (1, 2)]
    instance = ommx.Instance.from_components(
        decision_variables=[z, w, x],
        objective=0,
        active_constraints={},
        active_indicator_constraints={
            5: ommx.IndicatorConstraint(
                indicator_variable=z,
                function=4 * w - 0.25,
                equality=ommx.Equality.EqualToZero,
            )
        },
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=[w, x])}
        if fallback
        else {},
        sense=ommx.Sense.Minimize,
    )
    atol = 0.125
    instance.partial_evaluate({1: 0}, atol=atol)
    instance.partial_evaluate({0: 0, 1: 0}, atol=atol)
    with pytest.raises(ommx.InfeasibleDetected, match=r"IndicatorConstraintID\(5\)"):
        instance.partial_evaluate({0: 1, 1: 0}, atol=atol)
    if fallback:
        # The promoted body uses the propagated zero and reports the original ID.
        assert instance.evaluate({0: 1, 1: atol / 2, 2: 1}, atol=atol).feasible
        with pytest.raises(
            ommx.InfeasibleDetected, match=r"IndicatorConstraintID\(5\)"
        ) as error:
            instance.partial_evaluate({0: 1, 2: 1}, atol=atol)
        assert "Conflict in IndicatorConstraintID(5)  IndicatorConstraint(" in str(
            error.value
        )
        assert "1. Sos1ConstraintID(7)  x2 = 1  =>  x1 = 0" in error.value.explain()
        instance.partial_evaluate({0: 0, 2: 1}, atol=atol)


def test_late_indicator_trigger_explains_the_original_body() -> None:
    xs = [ommx.DecisionVariable.binary(i) for i in range(4)]
    instance = ommx.Instance.from_components(
        decision_variables=xs,
        sense=ommx.Sense.Minimize,
        objective=0,
        active_constraints={},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=xs[:2])},
        active_one_hot_constraints={8: ommx.OneHotConstraint(variables=xs[1:])},
        active_indicator_constraints={
            9: ommx.IndicatorConstraint(
                indicator_variable=xs[2],
                function=xs[3] - 1,
                equality=ommx.Equality.EqualToZero,
            )
        },
    )
    # OneHot can derive x2 = 1 only after SOS1 fixes x1 = 0 in the first
    # round. The indicator must still report the original body containing x3.
    with pytest.raises(ommx.InfeasibleDetected) as error:
        instance.partial_evaluate({0: 1, 3: 0})
    full = error.value.explain()
    assert "OneHotConstraintID(8)  x1 = 0, x3 = 0  =>  x2 = 1" in full
    assert "x3" in full.split("Conflict in IndicatorConstraintID(9)")[1]
    assert "constant residual -1" in full


@pytest.mark.parametrize("as_row", [False, True])
def test_propagated_zero_contradicts_lower_bound_in_either_form(as_row: bool) -> None:
    instance = _instance_with_sos1_lower_bound(as_row=as_row)
    with pytest.raises(ommx.InfeasibleDetected) as error:
        instance.partial_evaluate({2: 1.0}, atol=0.125)
    message = str(error.value)
    assert error.value.explain() == message
    assert "1. Sos1ConstraintID(0)  x2 = 1  =>  x1 = 0" in message
    if as_row:
        assert "Conflict in ConstraintID(9)" in message
    else:
        assert (
            "Conflict in VariableID(1): fixed value 0 is outside [1, 2] (atol=0.125)"
            in message
        )
    assert instance.evaluate({1: 1, 2: 0}, atol=0.125).feasible


@pytest.mark.parametrize("extra_conflict", [False, True])
def test_sos1_zero_in_a_finite_domain_gap(extra_conflict: bool) -> None:
    w = ommx.DecisionVariable.finite_domain(0, [-1, 1])
    z = ommx.DecisionVariable.binary(1)
    variables = [w, z]
    if extra_conflict:
        variables.append(ommx.DecisionVariable.continuous(2, lower=1, upper=2))
    instance = ommx.Instance.from_components(
        decision_variables=variables,
        objective=0,
        active_constraints={},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=variables)},
        sense=ommx.Sense.Minimize,
    )
    with pytest.raises(ommx.InfeasibleDetected) as error:
        instance.partial_evaluate({1: 1}, atol=0.125)
    explanation = error.value.explain()
    assert "Sos1ConstraintID(7)  x1 = 1  =>  x0 = 0" in explanation
    assert (
        "Conflict in VariableID(0): fixed value 0 is outside {-1, 1} (atol=0.125)"
        in explanation
    )
    with pytest.raises(ValueError, match="Substituted value for ID=0"):
        instance.partial_evaluate({0: 0, 1: 1}, atol=0.125)


@pytest.mark.parametrize("propagate", [False, True])
def test_closed_expression_uses_partial_evaluation_tolerance(propagate: bool) -> None:
    x = ommx.DecisionVariable.continuous(0)
    z = ommx.DecisionVariable.binary(1)
    f = ommx.Function.from_linear(ommx.Linear({0: 1}))

    def model(row: ommx.Constraint) -> ommx.Instance:
        return ommx.Instance.from_components(
            decision_variables=[x, z],
            objective=0,
            active_constraints={9: row},
            active_sos1_constraints={7: ommx.Sos1Constraint(variables=[x, z])}
            if propagate
            else {},
            sense=ommx.Sense.Minimize,
        )

    fixed = {1: 1} if propagate else {0: 0}
    with pytest.raises(ommx.InfeasibleDetected) as error:
        model(f.signum() == 1).partial_evaluate(fixed, atol=0.125)
    assert "ConstraintID(9)" in str(error.value)
    assert "constant residual -1" in str(error.value)
    assert ("Sos1ConstraintID(7)" in error.value.explain()) == propagate
    inverse = model(f**-1 <= 0)
    with pytest.raises(ommx.InfeasibleDetected, match="constant residual 1"):
        inverse.partial_evaluate({0: 1}, atol=0.125)
    with pytest.raises(ValueError, match="negative integer exponent"):
        inverse.partial_evaluate(fixed, atol=0.125)
    sign = model(f.signum() == 0)
    sign.partial_evaluate({0: 0.125}, atol=0.125)
    with pytest.raises(ommx.InfeasibleDetected):
        sign.partial_evaluate({0: math.nextafter(0.125, 1)}, atol=0.125)


@pytest.mark.parametrize("propagate", [False, True])
@pytest.mark.parametrize("indicator", [False, True])
def test_constant_conflict_precedes_undefined_residual(
    propagate: bool, indicator: bool
) -> None:
    x = ommx.DecisionVariable.continuous(0)
    w = ommx.DecisionVariable.continuous(1)
    z = ommx.DecisionVariable.binary(2)
    inverse = ommx.Function.from_linear(ommx.Linear({0: 1})) ** -1
    instance = ommx.Instance.from_components(
        sense=ommx.Sense.Minimize,
        decision_variables=[x, w, z],
        objective=0,
        active_constraints={1: inverse <= 0}
        if indicator
        else {1: inverse <= 0, 9: w >= 1},
        active_indicator_constraints={
            9: ommx.IndicatorConstraint(
                indicator_variable=z,
                function=1 - w,
                equality=ommx.Equality.LessThanOrEqualToZero,
            )
        }
        if indicator
        else {},
        active_sos1_constraints={7: ommx.Sos1Constraint(variables=[z, w])}
        if propagate
        else {},
    )
    state = {0: 0, 2: 1} if propagate else {0: 0, 1: 0, 2: 1}
    with pytest.raises(ommx.InfeasibleDetected) as error:
        instance.partial_evaluate(state)
    message = error.value.explain()
    row = "IndicatorConstraintID(9)" if indicator else "ConstraintID(9)"
    assert f"Partial evaluation failed at {row}" in message
    assert ("Sos1ConstraintID(7)" in message) == propagate


def test_substitution_overflow_precedes_constant_checks() -> None:
    x = ommx.DecisionVariable.continuous(0)
    instance = ommx.Instance.from_components(
        sense=ommx.Sense.Minimize,
        decision_variables=[x],
        objective=0,
        active_constraints={1: x == 0, 2: sys.float_info.max * x <= 0},
    )
    with pytest.raises(ValueError, match="Coefficient must be finite"):
        instance.partial_evaluate({0: 2})


@pytest.mark.parametrize("state", [{1: 0.0}, {1: 0.0, 2: 1.0}])
def test_supplied_zero_outside_bound_is_invalid_input(state: dict[int, float]) -> None:
    instance = _instance_with_sos1_lower_bound()
    with pytest.raises(ValueError, match="Substituted value for ID=1"):
        instance.partial_evaluate(state, atol=0.125)


@pytest.mark.parametrize(
    "operation",
    [
        lambda: ommx.Linear({1: sys.float_info.max}).partial_evaluate(
            {1: sys.float_info.max}
        ),
        lambda: ommx.Quadratic([1], [1], [sys.float_info.max]).partial_evaluate(
            {1: sys.float_info.max}
        ),
        lambda: ommx.Polynomial({(1,): sys.float_info.max}).partial_evaluate(
            {1: sys.float_info.max}
        ),
        lambda: ommx.Function.from_linear(
            ommx.Linear({1: sys.float_info.max})
        ).partial_evaluate({1: sys.float_info.max}),
        lambda: (
            ommx.DecisionVariable.continuous(1) * sys.float_info.max == 0
        ).partial_evaluate({1: sys.float_info.max}),
        lambda: ommx.NamedFunction(
            id=0,
            function=ommx.DecisionVariable.continuous(1) * sys.float_info.max,
        ).partial_evaluate({1: sys.float_info.max}),
    ],
)
def test_partial_evaluate_preserves_coefficient_value_error(operation) -> None:
    with pytest.raises(ValueError, match="Coefficient must be finite"):
        operation()
