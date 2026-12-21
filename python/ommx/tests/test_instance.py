from ommx import ConstraintID
import math
from collections import UserDict
from types import MappingProxyType
from typing import Any

import ommx
import pytest
from ommx import (
    Kind,
    AttachedDecisionVariable,
    Bound,
    DecisionVariable,
    ExactIntegerSlackError,
    Function,
    InfeasibleDetected,
    InfeasibleOrUnboundedDetected,
    Instance,
    InstanceClass,
    Linear,
    LogEncodingError,
    Parameter,
    ParametricInstance,
    PreparationPolicy,
    Sense,
)


def test_operation_error_types_are_public_runtime_errors():
    from ommx.adapter import InfeasibleDetected as AdapterInfeasibleDetected
    from ommx.adapter import (
        InfeasibleOrUnboundedDetected as AdapterInfeasibleOrUnboundedDetected,
        NoSolutionReturned,
        UnboundedDetected,
    )

    operation_error_types = (
        LogEncodingError,
        ExactIntegerSlackError,
        InfeasibleDetected,
        InfeasibleOrUnboundedDetected,
    )
    for error_type in operation_error_types:
        assert issubclass(error_type, RuntimeError)
        assert error_type.__module__ == "ommx"
    assert AdapterInfeasibleDetected is InfeasibleDetected
    assert (
        AdapterInfeasibleDetected("Model was infeasible").explain()
        == "Model was infeasible"
    )
    assert not hasattr(ommx, "InfeasibleAfterPropagation")
    assert AdapterInfeasibleOrUnboundedDetected is InfeasibleOrUnboundedDetected
    for other in (InfeasibleDetected, UnboundedDetected, NoSolutionReturned):
        assert not issubclass(InfeasibleOrUnboundedDetected, other)
    assert {
        "LogEncodingError",
        "ExactIntegerSlackError",
        "InfeasibleDetected",
        "InfeasibleOrUnboundedDetected",
    } <= set(ommx.__all__)
    assert ommx.LogEncodingError is LogEncodingError
    assert ommx.ExactIntegerSlackError is ExactIntegerSlackError
    assert ommx.InfeasibleDetected is InfeasibleDetected
    assert ommx.InfeasibleOrUnboundedDetected is InfeasibleOrUnboundedDetected


def test_incremental_modeling_workflow():
    instance = Instance.maximize()
    x = instance.new_binary("x")
    y = instance.new_binary("y")

    instance.objective = x + y
    constraint = instance.add_constraint(x - y == 1, "c1")

    assert instance.sense == Sense.Maximize
    assert (x.id, x.name) == (0, "x")
    assert (y.id, y.name) == (1, "y")
    assert instance.objective.almost_equal(Function(x + y))
    assert constraint.constraint_id == ConstraintID(0)
    assert constraint.name == "c1"


def test_minimize_creates_empty_minimization_instance():
    instance = Instance.minimize()

    assert instance.sense == Sense.Minimize
    assert instance.decision_variables == []
    assert instance.active_constraints == {}
    assert instance.objective.almost_equal(Function(0))


def test_new_binary_accepts_full_modeling_label():
    instance = Instance.minimize()
    x = instance.new_binary(
        "x",
        subscripts=[1, 2],
        parameters={"region": "east"},
        description="dispatch decision",
    )

    reread = instance.attached_decision_variable(x.id)
    assert reread.name == "x"
    assert reread.subscripts == [1, 2]
    assert reread.parameters == {"region": "east"}
    assert reread.description == "dispatch decision"

    unnamed = instance.new_binary()
    assert unnamed.name == ""
    assert unnamed.subscripts == []
    assert unnamed.parameters == {}
    assert unnamed.description == ""


@pytest.mark.parametrize("mapping_type", [UserDict, MappingProxyType])
@pytest.mark.parametrize(
    "method_name",
    [
        "new_binary",
        "new_integer",
        "new_continuous",
        "new_semi_integer",
        "new_semi_continuous",
    ],
)
def test_new_decision_variables_accept_mapping_parameters(
    method_name: str, mapping_type: type
):
    instance = Instance.minimize()

    variable = getattr(instance, method_name)(
        "x", parameters=mapping_type({"region": "east"})
    )

    assert variable.parameters == {"region": "east"}


def test_new_decision_variable_rejects_non_string_mapping_atomically():
    instance = Instance.minimize()
    invalid_parameters: Any = {"region": 1}

    with pytest.raises(TypeError, match=r"parameters must be a Mapping\[str, str\]"):
        instance.new_binary("x", parameters=invalid_parameters)

    assert instance.decision_variables == []


def test_decision_variable_kind_uses_kind_enum() -> None:
    variable = DecisionVariable(0, Kind.Binary, Bound(0, 1))

    assert type(variable.kind) is Kind
    assert variable.kind == Kind.Binary
    assert type(DecisionVariable.BINARY) is Kind
    assert DecisionVariable.BINARY == Kind.Binary


def test_new_non_binary_variables_assign_ids_and_preserve_domains_and_labels():
    instance = Instance.minimize()
    cases = [
        (
            instance.new_integer,
            DecisionVariable.integer,
            Kind.Integer,
            0.2,
            3.8,
        ),
        (
            instance.new_continuous,
            DecisionVariable.continuous,
            Kind.Continuous,
            0.2,
            3.8,
        ),
        (
            instance.new_semi_integer,
            DecisionVariable.semi_integer,
            Kind.SemiInteger,
            1.2,
            4.8,
        ),
        (
            instance.new_semi_continuous,
            DecisionVariable.semi_continuous,
            Kind.SemiContinuous,
            1.2,
            4.8,
        ),
    ]

    for expected_id, (new_variable, detached_factory, kind, lower, upper) in enumerate(
        cases
    ):
        attached = new_variable(
            "x",
            lower=lower,
            upper=upper,
            subscripts=[expected_id],
            parameters={"region": "east"},
            description="incremental variable",
        )
        expected = detached_factory(expected_id, lower=lower, upper=upper)

        assert isinstance(attached, AttachedDecisionVariable)
        assert attached.id == expected_id
        assert type(attached.kind) is Kind
        assert attached.kind == kind
        assert type(expected.kind) is Kind
        assert attached.detach().equals_to(expected)
        assert attached.name == "x"
        assert attached.subscripts == [expected_id]
        assert attached.parameters == {"region": "east"}
        assert attached.description == "incremental variable"

    unbounded = instance.new_continuous("unbounded")
    assert unbounded.id == len(cases)
    assert unbounded.bound.lower == -math.inf
    assert unbounded.bound.upper == math.inf


@pytest.mark.parametrize(
    "method_name",
    ["new_integer", "new_continuous", "new_semi_integer", "new_semi_continuous"],
)
def test_new_non_binary_variable_rejects_invalid_bounds_atomically(method_name: str):
    instance = Instance.minimize()

    with pytest.raises(ValueError):
        getattr(instance, method_name)("x", lower=2, upper=1)

    assert instance.decision_variables == []


@pytest.mark.parametrize(
    "method_name",
    ["new_integer", "new_continuous", "new_semi_integer", "new_semi_continuous"],
)
def test_new_non_binary_variable_bounds_are_keyword_only(method_name: str):
    instance = Instance.minimize()

    with pytest.raises(TypeError):
        getattr(instance, method_name)("x", 0, 1)

    assert instance.decision_variables == []


def test_new_integer_rejects_bounds_without_an_integer_atomically():
    instance = Instance.minimize()

    with pytest.raises(ValueError):
        instance.new_integer("invalid", lower=1.1, upper=1.9)

    assert instance.decision_variables == []
    assert instance.new_integer("valid", lower=1, upper=2).id == 0


def test_new_semi_integer_uses_zero_when_bounds_contain_no_integer():
    instance = Instance.minimize()

    variable = instance.new_semi_integer("zero-only", lower=1.1, upper=1.9)

    assert variable.bound.lower == 0
    assert variable.bound.upper == 0


def test_new_integer_atol_overrides_the_process_default_atomically():
    initial_atol = ommx.get_default_atol()
    try:
        ommx.set_default_atol(0.2)

        defaulted_instance = Instance.minimize()
        defaulted = defaulted_instance.new_integer("defaulted", lower=1.1, upper=1.9)
        assert (defaulted.bound.lower, defaulted.bound.upper) == (1, 2)

        explicit_instance = Instance.minimize()
        with pytest.raises(ValueError):
            explicit_instance.new_integer("explicit", lower=1.1, upper=1.9, atol=1e-6)
        assert explicit_instance.decision_variables == []
    finally:
        ommx.set_default_atol(initial_atol)


def test_new_semi_integer_atol_overrides_the_process_default():
    initial_atol = ommx.get_default_atol()
    try:
        ommx.set_default_atol(0.2)

        defaulted = Instance.minimize().new_semi_integer(
            "defaulted", lower=1.1, upper=1.9
        )
        assert (defaulted.bound.lower, defaulted.bound.upper) == (1, 2)

        explicit = Instance.minimize().new_semi_integer(
            "explicit", lower=1.1, upper=1.9, atol=1e-6
        )
        assert (explicit.bound.lower, explicit.bound.upper) == (0, 0)
    finally:
        ommx.set_default_atol(initial_atol)


@pytest.mark.parametrize("method_name", ["new_integer", "new_semi_integer"])
def test_new_integer_kinds_use_bound_residual_membership(method_name: str):
    atol = 1e-6
    variable = getattr(Instance.minimize(), method_name)(
        "x",
        lower=2.0 + atol,
        upper=4.0 - atol,
        atol=atol,
    )

    assert (variable.bound.lower, variable.bound.upper) == (3.0, 3.0)


def test_binary_bound_normalization_uses_bound_residual_membership():
    initial_atol = ommx.get_default_atol()
    try:
        atol = 1e-6
        ommx.set_default_atol(atol)
        source = Bound(0.0, 1.0 - atol)

        assert not source.contains(1.0, atol)
        variable = DecisionVariable(0, Kind.Binary, source)
        assert (variable.bound.lower, variable.bound.upper) == (0.0, 0.0)
    finally:
        ommx.set_default_atol(initial_atol)


@pytest.mark.parametrize("method_name", ["new_integer", "new_semi_integer"])
def test_new_discrete_variable_rejects_invalid_atol_atomically(method_name: str):
    instance = Instance.minimize()

    with pytest.raises(ValueError):
        getattr(instance, method_name)("x", lower=0, upper=1, atol=0)

    assert instance.decision_variables == []


@pytest.mark.parametrize(
    "method_name",
    [
        "new_binary",
        "new_integer",
        "new_continuous",
        "new_semi_integer",
        "new_semi_continuous",
    ],
)
def test_new_decision_variable_raises_value_error_when_automatic_id_overflows(
    method_name: str,
):
    max_id = 2**64 - 1
    instance = Instance.from_components(
        decision_variables=[DecisionVariable.binary(max_id)],
        objective=0,
        active_constraints={},
        sense=Sense.Minimize,
    )

    with pytest.raises(
        ValueError,
        match="Insufficient capacity for automatically assigned decision variable IDs",
    ):
        getattr(instance, method_name)("x")

    assert [variable.id for variable in instance.decision_variables] == [max_id]


def test_add_constraint_optional_name_preserves_existing_usage():
    instance = Instance.minimize()
    x = instance.add_decision_variable(DecisionVariable.binary(42))
    snapshot = (x == 1).set_name("existing")

    preserved = instance.add_constraint(snapshot)
    overridden = instance.add_constraint(snapshot, "override")

    assert preserved.name == "existing"
    assert overridden.name == "override"
    assert snapshot.name == "existing"


def test_add_constraint_accepts_full_modeling_label():
    instance = Instance.minimize()
    x = instance.new_binary("x")
    snapshot = (
        (x == 1)
        .set_name("existing")
        .set_subscripts([0])
        .set_parameters({"source": "snapshot"})
        .set_description("existing description")
    )

    attached = instance.add_constraint(
        snapshot,
        "balance",
        subscripts=[3, 4],
        parameters={"region": "east"},
        description="regional balance",
    )
    reread = instance.active_constraints[attached.constraint_id]

    assert reread.name == "balance"
    assert reread.subscripts == [3, 4]
    assert reread.parameters == {"region": "east"}
    assert reread.description == "regional balance"
    assert snapshot.name == "existing"
    assert snapshot.subscripts == [0]
    assert snapshot.parameters == {"source": "snapshot"}
    assert snapshot.description == "existing description"


def test_convert_inequality_to_equality_with_integer_slack_limit():
    x = [DecisionVariable.binary(i) for i in range(3)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={0: math.pi * x[0] + math.e * x[1] >= 1},
        sense=Sense.Maximize,
    )
    with pytest.raises(ExactIntegerSlackError) as e:
        instance.convert_inequality_to_equality_with_integer_slack(0, 32)
    message = str(e.value)
    prefix = "The range of the slack variable exceeds the limit: evaluated("
    suffix = ") > limit(32)"
    assert message.startswith(prefix)
    assert message.endswith(suffix)
    assert int(message.removeprefix(prefix).removesuffix(suffix)) > 32


def test_convert_inequality_to_equality_with_integer_slack_continuous():
    x = [DecisionVariable.continuous(i, lower=-1.23, upper=4.56) for i in range(3)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={0: x[0] + x[1] >= 7.89},
        sense=Sense.Maximize,
    )
    with pytest.raises(RuntimeError) as e:
        instance.convert_inequality_to_equality_with_integer_slack(0, 32)
    assert (
        str(e.value)
        == "The constraint contains continuous decision variables: ID=VariableID(0)"
    )


def test_convert_inequality_to_equality_with_integer_slack_infeasible():
    x = [
        DecisionVariable.integer(i, lower=0, upper=3, name="x", subscripts=[i])
        for i in range(3)
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={
            # Never satisfied since both x0 and x1 are non-negative
            0: (x[0] + 2 * x[1] <= -1),
        },
        sense=Sense.Maximize,
    )
    with pytest.raises(InfeasibleDetected) as e:
        instance.convert_inequality_to_equality_with_integer_slack(0, 32)
    assert type(e.value) is InfeasibleDetected
    assert not hasattr(e.value, "propagation_history")
    assert e.value.explain() == str(e.value)
    assert (
        str(e.value)
        == "The bound of `f(x)` in inequality constraint(ConstraintID(0)) `f(x) <= 0` is positive: Bound[1, 10]"
    )


def test_convert_inequality_to_equality_with_integer_slack_trivial():
    x = [
        DecisionVariable.integer(i, lower=0, upper=3, name="x", subscripts=[i])
        for i in range(3)
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={0: x[0] + 2 * x[1] >= 0},  # Trivially satisfied
        sense=Sense.Maximize,
    )
    instance.convert_inequality_to_equality_with_integer_slack(
        constraint_id=0, max_integer_range=32
    )
    assert instance.active_constraints == {}
    assert ConstraintID(0) in instance.inactive_constraints


def test_convert_inequality_to_equality_with_integer_slack_uses_atol():
    x = DecisionVariable.binary(0)
    instance = Instance.from_components(
        decision_variables=[x],
        objective=0,
        active_constraints={0: x + 0.25 <= 0},
        sense=Sense.Minimize,
    )

    instance.convert_inequality_to_equality_with_integer_slack(
        constraint_id=0, max_integer_range=1, atol=0.4
    )

    constraint = instance.active_constraints[ConstraintID(0)]
    slack_id = (constraint.function.required_ids() - {0}).pop()
    assert constraint.evaluate({0: 0.0, slack_id: 0.0}, atol=0.4).is_feasible(atol=0.4)
    assert not constraint.evaluate({0: 1.0, slack_id: 0.0}, atol=0.4).is_feasible(
        atol=0.4
    )


def test_add_integer_slack_to_inequality_infeasible():
    x = [
        DecisionVariable.integer(i, lower=0, upper=3, name="x", subscripts=[i])
        for i in range(3)
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={
            # Never satisfied since both x0 and x1 are non-negative
            0: (x[0] + 2 * x[1] <= -1),
        },
        sense=Sense.Maximize,
    )
    with pytest.raises(InfeasibleDetected) as e:
        instance.add_integer_slack_to_inequality(0, 4)
    assert (
        str(e.value)
        == "The bound of `f(x)` in inequality constraint(ConstraintID(0)) `f(x) <= 0` is positive: Bound[1, 10]"
    )


def test_add_integer_slack_to_inequality_trivial():
    x = [
        DecisionVariable.integer(i, lower=0, upper=3, name="x", subscripts=[i])
        for i in range(3)
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={0: x[0] + 2 * x[1] >= 0},  # Trivially satisfied
        sense=Sense.Maximize,
    )
    b = instance.add_integer_slack_to_inequality(0, 4)
    assert b is None

    # Check that the constraint is inactive
    assert instance.active_constraints == {}
    assert ConstraintID(0) in instance.inactive_constraints


def test_add_integer_slack_to_inequality_continuous():
    x = [DecisionVariable.continuous(i, lower=-1.23, upper=4.56) for i in range(3)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={0: x[0] + x[1] >= 7.89},
        sense=Sense.Maximize,
    )
    with pytest.raises(RuntimeError) as e:
        instance.add_integer_slack_to_inequality(0, 4)
    assert (
        str(e.value)
        == "The constraint contains continuous decision variables: ID=VariableID(0)"
    )


def test_to_qubo_penalty_weight():
    x = [DecisionVariable.binary(i, name="x", subscripts=[i]) for i in range(2)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={123: x[0] == 0, 456: x[1] == 1},
        sense=Sense.Minimize,
    )
    # QUBO = x0 + 1 * (x0)^2 + 2 * (x1 - 1)^2 = 2*x0 - 2*x1 + 1
    qubo, offset = instance.to_qubo(penalty_weights={123: 1.0, 456: 2.0})
    assert qubo == {(0, 0): 2.0, (1, 1): -2.0}
    assert offset == 2.0


def _binary_polynomial_energy(
    coefficients: dict[tuple[int, ...], float],
    offset: float,
    state: dict[int, float],
) -> float:
    return offset + sum(
        coefficient * math.prod(state[variable_id] for variable_id in ids)
        for ids, coefficient in coefficients.items()
    )


@pytest.mark.parametrize(
    ("driver_name", "policy_name", "class_name", "format_name"),
    [
        ("to_qubo", "for_qubo", "qubo", "as_qubo_format"),
        ("to_hubo", "for_hubo", "hubo", "as_hubo_format"),
    ],
)
def test_qubo_hubo_driver_matches_explicit_preparation_and_preserves_output(
    driver_name: str,
    policy_name: str,
    class_name: str,
    format_name: str,
) -> None:
    x = DecisionVariable.integer(0, lower=0, upper=3)
    source = Instance.from_components(
        decision_variables=[x],
        objective=3 * x + 5,
        active_constraints={7: x <= 2},
        sense=Sense.Maximize,
    )
    driver = Instance.from_v2_bytes(source.to_v2_bytes())
    explicit = Instance.from_v2_bytes(source.to_v2_bytes())
    kwargs = {
        "uniform_penalty_weight": 2.0,
        "inequality_integer_slack_max_range": 7,
    }

    actual_coefficients, actual_offset = getattr(driver, driver_name)(**kwargs)
    policy = getattr(PreparationPolicy, policy_name)(**kwargs)
    explicit.prepare(getattr(InstanceClass, class_name)(), policy)
    expected_coefficients, expected_offset = getattr(explicit, format_name)()

    assert actual_coefficients == expected_coefficients
    assert actual_offset == expected_offset
    assert driver.to_v2_bytes() == explicit.to_v2_bytes()
    assert driver.sense == Sense.Minimize

    active_state = {variable_id: 0.0 for variable_id in driver.required_ids()}
    active_energy = _binary_polynomial_energy(
        actual_coefficients,
        actual_offset,
        active_state,
    )
    assert driver.objective.evaluate(active_state) == pytest.approx(active_energy)

    solution = driver.evaluate(active_state)
    sample_set = driver.evaluate_samples({11: active_state})
    assert solution.sense == Sense.Maximize
    assert solution.objective == pytest.approx(5.0)
    assert sample_set.sense == Sense.Maximize
    assert sample_set.objectives[11] == pytest.approx(5.0)


def test_to_qubo_reduces_repeated_binary_power() -> None:
    x = DecisionVariable.binary(0)
    instance = Instance.from_components(
        decision_variables=[x],
        objective=x * x * x,
        active_constraints={},
        sense=Sense.Minimize,
    )

    qubo, offset = instance.to_qubo()

    assert qubo == {(0, 0): 1.0}
    assert offset == 0.0
    assert InstanceClass.qubo().contains(instance)
    assert instance.evaluate({0: 1}).objective == 1.0


@pytest.mark.parametrize("method_name", ["to_qubo", "to_hubo"])
def test_qubo_hubo_continuous_partial_failure(method_name: str) -> None:
    x = [DecisionVariable.continuous(i, lower=-1.23, upper=4.56) for i in range(3)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={0: x[0] + x[1] >= 7.89},
        sense=Sense.Maximize,
    )
    with pytest.raises(
        RuntimeError,
        match=r"The constraint contains continuous decision variables: "
        r"ID=VariableID\(0\)",
    ):
        getattr(instance, method_name)()
    assert instance.sense == Sense.Minimize
    assert instance.evaluate({0: 0, 1: 0, 2: 0}).sense == Sense.Maximize


def test_hubo_3rd_degree():
    x = [DecisionVariable.binary(i, name="x", subscripts=[i]) for i in range(3)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=(x[0] + x[0] * x[0] + x[0] * x[1] * x[2]),
        active_constraints={},
        sense=Sense.Minimize,
    )
    hubo, offset = instance.to_hubo()
    assert hubo == {(0,): 2.0, (0, 1, 2): 1.0}
    assert offset == 0.0


def test_to_hubo_penalty_weight():
    x = [DecisionVariable.binary(i, name="x", subscripts=[i]) for i in range(2)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={123: x[0] == 0, 456: x[1] == 1},
        sense=Sense.Minimize,
    )
    # QUBO = x0 + 1 * (x0)^2 + 2 * (x1 - 1)^2 = 2*x0 - 2*x1 + 1
    hubo, offset = instance.to_hubo(penalty_weights={123: 1.0, 456: 2.0})
    assert hubo == {(0,): 2.0, (1,): -2.0}
    assert offset == 2.0


def test_evaluate_irrelevant_binary_variable():
    x = [DecisionVariable.binary(i, name="x", subscripts=[i]) for i in range(3)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={0: x[1] == 1},
        sense=Sense.Minimize,
    )
    solution = instance.evaluate({0: 1, 1: 0})
    assert solution.extract_decision_variables("x") == {
        (0,): 1.0,
        (1,): 0.0,
        (2,): 0.0,  # Irrelevant variable
    }


def test_evaluate_irrelevant_integer_variables():
    x = [
        DecisionVariable.integer(0, lower=-3, upper=3, name="x", subscripts=[0]),
        DecisionVariable.integer(1, lower=-3, upper=3, name="x", subscripts=[1]),
        DecisionVariable.integer(
            2, lower=2, upper=5, name="x", subscripts=[2]
        ),  # 0 is not allowed
        DecisionVariable.integer(
            3, lower=-5, upper=-2, name="x", subscripts=[3]
        ),  # 0 is not allowed
        DecisionVariable.integer(4, name="x", subscripts=[4]),  # (-inf, inf)
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={0: x[1] == 1},
        sense=Sense.Minimize,
    )
    solution = instance.evaluate({0: 1, 1: 0})
    assert solution.extract_decision_variables("x") == {
        (0,): 1.0,
        (1,): 0.0,
        # Irrelevant variables
        (2,): 2.0,
        (3,): -2.0,
        (4,): 0.0,
    }


def test_stats_empty_instance():
    instance = Instance.from_components(
        decision_variables=[],
        objective=Function(0),
        active_constraints={},
        sense=Sense.Minimize,
    )
    stats = instance.stats()

    assert stats["decision_variables"]["total"] == 0
    assert stats["decision_variables"]["by_kind"]["binary"] == 0
    assert stats["decision_variables"]["by_kind"]["integer"] == 0
    assert stats["decision_variables"]["by_kind"]["continuous"] == 0
    assert stats["decision_variables"]["by_usage"]["active"] == 0
    assert stats["decision_variables"]["by_usage"]["fixed"] == 0
    assert stats["decision_variables"]["by_usage"]["dependent"] == 0
    assert stats["decision_variables"]["by_usage"]["irrelevant"] == 0

    assert stats["constraints"]["total"] == 0
    assert stats["constraints"]["active"] == 0
    assert stats["constraints"]["inactive"] == 0


def test_stats_with_variables():
    x = [
        DecisionVariable.binary(0, name="x", subscripts=[0]),
        DecisionVariable.binary(1, name="x", subscripts=[1]),
        DecisionVariable.integer(2, lower=0, upper=10, name="x", subscripts=[2]),
        DecisionVariable.continuous(3, lower=0.0, upper=1.0, name="x", subscripts=[3]),
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0] + x[1],  # Use only binary variables in objective
        active_constraints={},
        sense=Sense.Minimize,
    )
    stats = instance.stats()

    assert stats["decision_variables"]["total"] == 4
    assert stats["decision_variables"]["by_kind"]["binary"] == 2
    assert stats["decision_variables"]["by_kind"]["integer"] == 1
    assert stats["decision_variables"]["by_kind"]["continuous"] == 1
    assert stats["decision_variables"]["by_usage"]["used_in_objective"] == 2
    assert stats["decision_variables"]["by_usage"]["active"] == 2
    assert stats["decision_variables"]["by_usage"]["irrelevant"] == 2  # x[2] and x[3]


def test_stats_with_constraints():
    x = [
        DecisionVariable.binary(0, name="x", subscripts=[0]),
        DecisionVariable.binary(1, name="x", subscripts=[1]),
        DecisionVariable.binary(2, name="x", subscripts=[2]),
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={0: x[0] + x[1] == 1, 1: x[1] + x[2] == 1},
        sense=Sense.Minimize,
    )

    # Deactivate one constraint
    instance.deactivate_constraint(1, reason="test deactivation")

    stats = instance.stats()

    assert stats["constraints"]["total"] == 2
    assert stats["constraints"]["active"] == 1
    assert stats["constraints"]["inactive"] == 1
    # x[0] is used in objective, x[0] and x[1] are used in active constraint
    assert stats["decision_variables"]["by_usage"]["used_in_constraints"] == 2


def test_multiple_log_encodes():
    x = [
        DecisionVariable.integer(0, lower=0, upper=10, name="x", subscripts=[0]),
        DecisionVariable.integer(1, lower=0, upper=10, name="x", subscripts=[1]),
        DecisionVariable.integer(2, lower=0, upper=10, name="x", subscripts=[2]),
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={0: x[0] + x[1] <= 5, 1: x[1] + x[2] <= 5},
        sense=Sense.Maximize,
    )

    instance.log_encode()
    first_encode = instance.decision_variables
    instance.log_encode()
    second_encode = instance.decision_variables
    assert first_encode == second_encode


def _variables_named(instance, name):
    return [
        variable for variable in instance.decision_variables if variable.name == name
    ]


def test_encode_methods_reject_explicit_non_integer_variables():
    variables = [
        DecisionVariable.binary(0, name="x"),
        DecisionVariable.continuous(0, lower=0, upper=3, name="x"),
        DecisionVariable.semi_integer(0, lower=0, upper=3, name="x"),
        DecisionVariable.semi_continuous(0, lower=0, upper=3, name="x"),
    ]

    for x in variables:
        log_instance = Instance.from_components(
            decision_variables=[x],
            objective=x,
            active_constraints={},
            sense=Sense.Maximize,
        )
        with pytest.raises(RuntimeError, match="must be integer") as error:
            log_instance.log_encode({0})
        assert not isinstance(error.value, LogEncodingError)
        assert _variables_named(log_instance, "ommx.log_encode") == []

        unary_instance = Instance.from_components(
            decision_variables=[x],
            objective=x,
            active_constraints={},
            sense=Sense.Maximize,
        )
        with pytest.raises(RuntimeError, match="must be integer"):
            unary_instance.unary_encode({0})
        assert _variables_named(unary_instance, "ommx.unary_encode") == []


def test_encode_methods_reject_fixed_variables():
    x = DecisionVariable.integer(0, lower=0, upper=3, name="x")

    log_instance = Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    ).partial_evaluate({0: 1})
    with pytest.raises(RuntimeError, match="fixed decision variable") as error:
        log_instance.log_encode({0})
    assert not isinstance(error.value, LogEncodingError)
    assert log_instance.fixed_decision_variables() == {0: 1.0}
    assert log_instance.dependent_decision_variable_ids() == set()
    assert _variables_named(log_instance, "ommx.log_encode") == []

    unary_instance = Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    ).partial_evaluate({0: 1})
    with pytest.raises(RuntimeError, match="fixed decision variable"):
        unary_instance.unary_encode({0})
    assert unary_instance.fixed_decision_variables() == {0: 1.0}
    assert unary_instance.dependent_decision_variable_ids() == set()
    assert _variables_named(unary_instance, "ommx.unary_encode") == []


def test_log_encode_auto_detect_is_transactional_on_failure():
    x = [
        DecisionVariable.integer(0, lower=0, upper=3, name="x", subscripts=[0]),
        DecisionVariable.integer(1, name="x", subscripts=[1]),
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={},
        sense=Sense.Maximize,
    )
    before = instance.decision_variables

    with pytest.raises(LogEncodingError, match="bound must be finite") as error:
        instance.log_encode()

    assert error.value.kind == "non_finite_bound"
    assert error.value.variable_id == 1
    assert error.value.observed == "[-inf, inf]"
    assert error.value.expected == "finite integer range"

    assert instance.decision_variables == before
    assert _variables_named(instance, "ommx.log_encode") == []


def test_unary_encode():
    x = DecisionVariable.integer(0, lower=2, upper=5, name="x")
    instance = Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )

    instance.unary_encode({0})

    encoded = sorted(
        [
            variable
            for variable in instance.decision_variables
            if variable.name == "ommx.unary_encode"
        ],
        key=lambda variable: variable.id,
    )
    assert len(encoded) == 3
    assert [variable.subscripts for variable in encoded] == [[0, 0], [0, 1], [0, 2]]
    assert instance.objective.almost_equal(
        Function(Linear(terms={variable.id: 1.0 for variable in encoded}, constant=2.0))
    )

    for bit_sum in range(4):
        state = {
            variable.id: (1 if i < bit_sum else 0) for i, variable in enumerate(encoded)
        }
        solution = instance.evaluate(state)
        assert solution.feasible
        assert solution.objective == pytest.approx(2 + bit_sum)


def test_unary_encode_respects_max_range_on_auto_detect():
    x = DecisionVariable.integer(0, lower=0, upper=6, name="x")
    instance = Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )

    with pytest.raises(RuntimeError, match=r"max_range\(5\)"):
        instance.unary_encode(max_range=5)

    assert [
        variable
        for variable in instance.decision_variables
        if variable.name == "ommx.unary_encode"
    ] == []

    instance.unary_encode(max_range=6)
    assert (
        len(
            [
                variable
                for variable in instance.decision_variables
                if variable.name == "ommx.unary_encode"
            ]
        )
        == 6
    )


def test_unary_encode_auto_detect_is_transactional_on_failure():
    x = [
        DecisionVariable.integer(0, lower=0, upper=3, name="x", subscripts=[0]),
        DecisionVariable.integer(1, lower=0, upper=20, name="x", subscripts=[1]),
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=sum(x),
        active_constraints={},
        sense=Sense.Maximize,
    )
    before = instance.decision_variables

    with pytest.raises(RuntimeError, match=r"max_range\(16\)"):
        instance.unary_encode()

    assert instance.decision_variables == before
    assert _variables_named(instance, "ommx.unary_encode") == []


def test_encoding_methods_validate_atol():
    x = DecisionVariable.integer(0, lower=0, upper=3, name="x")
    log_instance = Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )
    unary_instance = Instance.from_components(
        decision_variables=[x],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )

    with pytest.raises(ValueError, match="ATol must be positive"):
        log_instance.log_encode(atol=0.0)
    with pytest.raises(ValueError, match="ATol must be positive"):
        unary_instance.unary_encode(atol=0.0)


def test_multiple_unary_encodes():
    x = [
        DecisionVariable.integer(0, lower=0, upper=10, name="x", subscripts=[0]),
        DecisionVariable.integer(1, lower=0, upper=10, name="x", subscripts=[1]),
        DecisionVariable.integer(2, lower=0, upper=10, name="x", subscripts=[2]),
    ]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0],
        active_constraints={0: x[0] + x[1] <= 5, 1: x[1] + x[2] <= 5},
        sense=Sense.Maximize,
    )

    instance.unary_encode()
    first_encode = instance.decision_variables
    instance.unary_encode()
    second_encode = instance.decision_variables
    assert first_encode == second_encode


def test_substitute_unary_encode():
    """Custom unary (thermometer) encoding of an integer variable via `substitute`.

    An integer x in [0, 4] is replaced by the linear expression x = sum(b_i).
    Validity (a "thermometer" pattern) is enforced by ordering constraints
    b_{i+1} <= b_i, which the user adds separately with `add_constraint`.
    """
    x = DecisionVariable.integer(0, lower=0, upper=4, name="x")
    b = [DecisionVariable.binary(i + 1, name="b", subscripts=[i]) for i in range(4)]
    instance = Instance.from_components(
        decision_variables=[x, *b],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )

    instance.substitute({0: b[0] + b[1] + b[2] + b[3]})  # x = sum(b_i)
    for i in range(3):
        instance.add_constraint(b[i + 1] - b[i] <= 0)  # b_{i+1} <= b_i

    # Thermometer assignments are feasible and decode to the original integer.
    for k in range(5):  # number of bits set to 1
        state = {i + 1: (1 if i < k else 0) for i in range(4)}
        solution = instance.evaluate(state)
        assert solution.feasible
        assert solution.objective == pytest.approx(k)

    # A non-thermometer assignment violates the ordering constraints.
    assert not instance.evaluate({1: 0, 2: 1, 3: 0, 4: 0}).feasible


def test_substitute_one_hot_encode():
    """Custom one-hot encoding of an integer variable via `substitute`.

    An integer x in [0, 3] is replaced by x = sum(v * b_v), with a one-hot
    constraint sum(b_v) == 1 added separately by the user. Unlike unary, the
    decode is still linear but the structural constraint is an equality.
    """
    x = DecisionVariable.integer(0, lower=0, upper=3, name="x")
    b = [DecisionVariable.binary(i + 1, name="b", subscripts=[i]) for i in range(4)]
    instance = Instance.from_components(
        decision_variables=[x, *b],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )

    instance.substitute({0: b[1] + 2 * b[2] + 3 * b[3]})  # x = sum(v * b_v)
    instance.add_constraint((b[0] + b[1] + b[2] + b[3]) == 1)  # one-hot constraint

    # One-hot assignments are feasible and decode to the selected domain value.
    for v in range(4):
        state = {i + 1: (1 if i == v else 0) for i in range(4)}
        solution = instance.evaluate(state)
        assert solution.feasible
        assert solution.objective == pytest.approx(v)

    # Multiple bits set or all bits unset violate the one-hot constraint.
    assert not instance.evaluate({1: 1, 2: 1, 3: 0, 4: 0}).feasible
    assert not instance.evaluate({1: 0, 2: 0, 3: 0, 4: 0}).feasible


def test_substitute_recursive_assignment_raises():
    """`substitute` rejects an assignment that depends on the variable itself."""
    x = [DecisionVariable.integer(i, lower=0, upper=3, name="x") for i in range(2)]
    instance = Instance.from_components(
        decision_variables=x,
        objective=x[0] + x[1],
        active_constraints={},
        sense=Sense.Maximize,
    )
    objective_before = Function(instance.objective)
    decision_variable_ids_before = {v.id for v in instance.decision_variables}

    with pytest.raises(ValueError):
        instance.substitute({0: x[0] + x[1]})

    assert {v.id for v in instance.decision_variables} == decision_variable_ids_before
    assert instance.objective.almost_equal(objective_before)


def test_parametric_instance_from_components_rejects_parameter_id_collision():
    x = DecisionVariable.binary(1, name="x")
    p = Parameter(1, name="p")

    with pytest.raises(ValueError, match="collides with an existing parameter"):
        ParametricInstance.from_components(
            decision_variables=[x],
            parameters=[p],
            objective=x,
            active_constraints={},
            sense=Sense.Minimize,
        )


def test_parametric_instance_substitute_with_parameterized_rhs():
    """ParametricInstance.substitute keeps parameters symbolic until materialization."""
    x = DecisionVariable.integer(0, lower=0, upper=10, name="x")
    y = DecisionVariable.binary(1, name="y")
    p = Parameter(100, name="p")
    parametric = ParametricInstance.from_components(
        decision_variables=[x, y],
        parameters=[p],
        objective=x + p * y,
        active_constraints={0: x <= p + 1},
        sense=Sense.Maximize,
    )

    parametric.substitute({0: p * y + 1})

    instance = parametric.with_parameters({100: 2.0})
    assert instance.objective.almost_equal(Function(4 * y + 1))
    solution = instance.evaluate({1: 1})
    assert solution.feasible
    assert solution.objective == pytest.approx(5.0)


def test_parametric_instance_substitute_recursive_assignment_raises():
    x = [DecisionVariable.integer(i, lower=0, upper=3, name="x") for i in range(2)]
    p = Parameter(100, name="p")
    parametric = ParametricInstance.from_components(
        decision_variables=x,
        parameters=[p],
        objective=x[0] + p * x[1],
        active_constraints={},
        sense=Sense.Maximize,
    )
    objective_before = Function(parametric.objective)

    with pytest.raises(ValueError):
        parametric.substitute({0: x[0] + p})

    assert parametric.objective.almost_equal(objective_before)


def test_parametric_instance_substitute_parameter_id_raises():
    x = DecisionVariable.binary(0, name="x")
    p = Parameter(100, name="p")
    parametric = ParametricInstance.from_components(
        decision_variables=[x],
        parameters=[p],
        objective=x + p,
        active_constraints={},
        sense=Sense.Maximize,
    )
    objective_before = Function(parametric.objective)

    with pytest.raises(ValueError, match="Cannot substitute parameter"):
        parametric.substitute({100: x})

    assert parametric.objective.almost_equal(objective_before)


def test_parametric_instance_substitute_undefined_rhs_id_raises():
    x = DecisionVariable.binary(0, name="x")
    parametric = ParametricInstance.from_components(
        decision_variables=[x],
        parameters=[],
        objective=x,
        active_constraints={},
        sense=Sense.Maximize,
    )
    objective_before = Function(parametric.objective)

    with pytest.raises(
        ValueError, match="Undefined variable ID is used in substitution"
    ):
        parametric.substitute({0: DecisionVariable.binary(999)})

    assert parametric.objective.almost_equal(objective_before)
