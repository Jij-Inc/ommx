from ommx import ConstraintKind
from ommx import OneHotConstraintID
import pytest

from ommx import (
    ConstraintID,
    DecisionVariable,
    Instance,
    OneHotConstraint,
    Parameter,
    ParametricInstance,
    Sense,
)


def _special_instance() -> Instance:
    variables = [DecisionVariable.binary(i) for i in range(3)]
    return Instance.from_components(
        sense=Sense.Minimize,
        objective=sum(variables),
        decision_variables=variables,
        active_constraints={},
        active_one_hot_constraints={10: OneHotConstraint(variables=variables)},
    )


def test_instance_v2_bytes_roundtrip_special_constraints():
    instance = _special_instance()

    with pytest.raises(Exception, match="to_v2_bytes"):
        instance.to_v1_bytes()

    restored = Instance.from_v2_bytes(instance.to_v2_bytes())

    assert restored.active_constraints[OneHotConstraintID(10)].variables == [0, 1, 2]
    assert restored.to_v2_bytes() == instance.to_v2_bytes()


def test_instance_v2_bytes_preserve_regular_rows_and_evaluation():
    x, y = DecisionVariable.binary(0), DecisionVariable.binary(1)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=x,
        decision_variables=[x, y],
        active_constraints={0: x + y <= 1, 7: x - y == 0, 9: x <= y},
    )
    instance.active_constraints[ConstraintID(7)].set_name("balance")
    instance.deactivate_constraint(7, "reporting", group="retained")
    state = {0: 1, 1: 0}
    before = instance.evaluate(state).to_v2_bytes()
    data = instance.to_v2_bytes()
    restored = Instance.from_v2_bytes(data)

    assert set(restored.active_constraints) == {ConstraintID(0), ConstraintID(9)}
    retained = restored.inactive_constraints[ConstraintID(7)]
    assert retained.name == "balance"
    assert retained.inactive_reason == "reporting"
    assert retained.inactive_reason_parameters == {"group": "retained"}
    assert restored.to_v2_bytes() == data
    assert restored.evaluate(state).to_v2_bytes() == before
    assert instance.evaluate(state).to_v2_bytes() == before


def test_parametric_instance_v2_bytes_roundtrip():
    x = DecisionVariable.binary(0)
    instance = ParametricInstance.from_components(
        sense=Sense.Minimize,
        objective=x,
        decision_variables=[x],
        active_constraints={},
        parameters=[Parameter(id=100, name="alpha")],
    )

    restored = ParametricInstance.from_v2_bytes(instance.to_v2_bytes())

    assert restored.decision_variable_ids == {0}
    assert [(parameter.id, parameter.name) for parameter in restored.parameters] == [
        (100, "alpha")
    ]
    assert restored.to_v2_bytes() == instance.to_v2_bytes()


def test_solution_v2_bytes_roundtrip_special_constraints():
    solution = _special_instance().evaluate({0: 0, 1: 1, 2: 0})

    restored = type(solution).from_v2_bytes(solution.to_v2_bytes())

    assert restored.feasible
    assert len(restored.constraints_df(kind=ConstraintKind.OneHot)) == 1
    assert restored.to_v2_bytes() == solution.to_v2_bytes()


def test_sample_set_v2_bytes_roundtrip_special_constraints():
    sample_set = _special_instance().evaluate_samples(
        [
            {0: 0, 1: 1, 2: 0},
            {0: 1, 1: 1, 2: 0},
        ]
    )

    restored = type(sample_set).from_v2_bytes(sample_set.to_v2_bytes())

    assert len(restored.constraints_df(kind=ConstraintKind.OneHot)) == 1
    assert restored.to_v2_bytes() == sample_set.to_v2_bytes()
