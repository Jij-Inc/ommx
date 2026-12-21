import pytest

from ommx import DecisionVariable, Instance, Sense


def test_promote_one_hot_returns_target_and_preserves_context() -> None:
    x = DecisionVariable.binary(4)
    y = DecisionVariable.binary(9)
    row = (3 * (x + y - 1) == 0).set_name("choice").set_subscripts([2, 1])
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=x,
        decision_variables=[x, y],
        constraints={17: row},
    )

    target = instance.promote_one_hot(17)

    assert instance.one_hot_constraints[target].variables == [4, 9]
    assert instance.one_hot_constraints[target].name == "choice"
    assert instance.one_hot_constraints[target].subscripts == [2, 1]
    assert instance.constraints == {}
    assert set(instance.removed_constraints) == {17}
    promoted = instance.to_v2_bytes()
    with pytest.raises(RuntimeError, match="was not found"):
        instance.promote_one_hot(17)
    assert instance.to_v2_bytes() == promoted


@pytest.mark.parametrize("invalid", ["missing", "inequality", "coefficients", "domain"])
def test_promote_one_hot_rejects_atomically(invalid: str) -> None:
    x = DecisionVariable.binary(4)
    y = (
        DecisionVariable.integer(9, lower=0, upper=1)
        if invalid == "domain"
        else DecisionVariable.binary(9)
    )
    row = x + y - 1 <= 0 if invalid == "inequality" else x + y - 1 == 0
    if invalid == "coefficients":
        row = 2 * x + y - 1 == 0
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[x, y],
        constraints={17: row},
    )
    before = instance.to_v2_bytes()

    with pytest.raises(RuntimeError):
        instance.promote_one_hot(99 if invalid == "missing" else 17)

    assert instance.to_v2_bytes() == before
