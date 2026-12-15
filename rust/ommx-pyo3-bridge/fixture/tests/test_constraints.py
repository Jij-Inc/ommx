import ommx
import ommx._ommx_rust as receiver
import ommx_pyo3_bridge_fixture as fixture
import pytest

from test_bridge import (
    assert_component_constraint,
    assert_component_decision_variable,
    assert_component_function,
    assert_component_instance,
    assert_component_parametric_instance,
    assert_component_sample_set,
    assert_component_solution,
)
from test_transfer import DECLARATION, advertise


TRANSFERS = [
    (fixture.indicator_constraint, "indicator_constraint", ommx.IndicatorConstraint),
    (fixture.inactive_constraint, "inactive_constraint", ommx.InactiveConstraint),
    (
        fixture.inactive_indicator_constraint,
        "inactive_indicator_constraint",
        ommx.InactiveIndicatorConstraint,
    ),
]


def assert_label(value):
    assert value.name == "capacity"
    assert value.subscripts == [2, 5]
    assert value.description == "bridge fixture"
    assert value.parameters == {"axis": "row"}


def assert_provenance(value):
    assert len(value.provenance) == 1
    assert value.provenance[0].kind == ommx.ProvenanceKind.OneHotConstraint
    assert value.provenance[0].original_id == ommx.OneHotConstraintID(23)


def assert_context(value):
    assert_label(value)
    assert_provenance(value)


def assert_indicator(value, trigger_value):
    assert type(value) is ommx.IndicatorConstraint
    assert_label(value)
    assert value.indicator_variable_id == 8
    assert value.trigger_value == trigger_value
    assert type(value.equality) is ommx.Equality
    assert value.equality == ommx.Equality.EqualToZero
    assert value.function.linear_terms == {7: 1.0}
    assert value.function.constant_term == -3.0


def assert_inactive_metadata(value, skip_feasibility_check):
    assert value.inactive_reason == "bridge_fixture.retain_constraint"
    assert value.inactive_reason_parameters == {"phase": "validation"}
    assert value.skip_feasibility_check is skip_feasibility_check
    assert value.role == (
        ommx.ConstraintRole.EVALUATION_ONLY
        if skip_feasibility_check
        else ommx.ConstraintRole.FEASIBILITY_CHECK
    )


def component_variables():
    return [
        ommx.DecisionVariable.integer(7, lower=-2, upper=8),
        ommx.DecisionVariable.binary(8),
    ]


@pytest.mark.parametrize("trigger_value", [0, 1])
def test_indicator_constraint_preserves_trigger_context_and_evaluation(trigger_value):
    constraint = fixture.indicator_constraint(trigger_value)
    assert_indicator(constraint, trigger_value)
    instance = ommx.Instance.from_components(
        sense=ommx.Sense.Minimize,
        objective=ommx.Function(0),
        decision_variables=component_variables(),
        active_constraints={},
        active_indicator_constraints={31: constraint},
    )
    cid = ommx.IndicatorConstraintID(31)
    assert_provenance(instance.constraints[cid])

    for indicator_value in (0, 1):
        solution = instance.evaluate({7: 4, 8: indicator_value})
        row = solution.constraints[cid]
        assert row.trigger_value == trigger_value
        assert row.indicator_on is (indicator_value == trigger_value)
        assert row.evaluated_value == 1
        assert solution.feasible is (indicator_value != trigger_value)


@pytest.mark.parametrize("skip_feasibility_check", [False, True])
def test_inactive_constraint_preserves_context_metadata_and_role(
    skip_feasibility_check,
):
    constraint = fixture.inactive_constraint(skip_feasibility_check)
    assert type(constraint) is ommx.InactiveConstraint
    assert_context(constraint)
    assert_component_constraint(constraint.constraint)
    assert_inactive_metadata(constraint, skip_feasibility_check)
    instance = ommx.Instance.from_components(
        sense=ommx.Sense.Minimize,
        objective=ommx.DecisionVariable.integer(7, lower=-2, upper=8),
        decision_variables=component_variables(),
        active_constraints={},
        inactive_constraints={31: constraint},
    )

    solution = instance.evaluate({7: 4, 8: 0})
    row = solution.constraints[ommx.ConstraintID(31)]
    assert row.evaluated_value == 1
    assert row.role == constraint.role
    assert solution.feasible is skip_feasibility_check
    assert solution.feasible_relaxed is True


@pytest.mark.parametrize("trigger_value", [0, 1])
@pytest.mark.parametrize("skip_feasibility_check", [False, True])
def test_inactive_indicator_preserves_trigger_context_metadata_and_role(
    trigger_value, skip_feasibility_check
):
    constraint = fixture.inactive_indicator_constraint(
        trigger_value, skip_feasibility_check
    )
    assert type(constraint) is ommx.InactiveIndicatorConstraint
    assert_context(constraint)
    assert_indicator(constraint.constraint, trigger_value)
    assert constraint.indicator_variable_id == 8
    assert constraint.trigger_value == trigger_value
    assert_inactive_metadata(constraint, skip_feasibility_check)
    x, indicator = component_variables()
    instance = ommx.Instance.from_components(
        sense=ommx.Sense.Minimize,
        objective=x + indicator,
        decision_variables=[x, indicator],
        active_constraints={},
        inactive_indicator_constraints={31: constraint},
    )
    cid = ommx.IndicatorConstraintID(31)
    assert_provenance(instance.constraints[cid])

    for indicator_value in (0, 1):
        solution = instance.evaluate({7: 4, 8: indicator_value})
        row = solution.constraints[cid]
        assert row.trigger_value == trigger_value
        assert row.indicator_on is (indicator_value == trigger_value)
        assert row.evaluated_value == 1
        assert row.role == constraint.role
        assert solution.feasible is (
            indicator_value != trigger_value or skip_feasibility_check
        )
        assert solution.feasible_relaxed is True


@pytest.mark.parametrize("transfer,kind,python_type", TRANSFERS)
def test_constraint_transfer_uses_protobuf_v2(monkeypatch, transfer, kind, python_type):
    advertise(monkeypatch, [2])
    before_export = fixture.constraint_export_count()
    assert type(transfer()) is python_type
    assert fixture.constraint_export_count() == before_export + 1


@pytest.mark.parametrize("advertised", [[], [1], [999]])
@pytest.mark.parametrize("transfer,kind,python_type", TRANSFERS)
def test_constraint_protocol_requires_explicit_advertisement_without_fallback(
    monkeypatch, advertised, transfer, kind, python_type
):
    advertise(monkeypatch, advertised)
    calls = []
    before_export = fixture.constraint_export_count()

    def receive(*args):
        calls.append(args)

    for endpoint in (
        f"_bridge_protobuf_v2_{kind}_from_bytes",
        "_bridge_protobuf_v1_constraint_from_bytes",
        "_bridge_protobuf_v2_constraint_from_bytes",
    ):
        monkeypatch.setattr(receiver, endpoint, receive)
    with pytest.raises(
        ommx.BridgeError,
        match="does not support the protobuf v2 transfer protocol",
    ) as error:
        transfer()
    assert type(error.value) is ommx.BridgeError
    assert calls == []
    assert fixture.constraint_export_count() == before_export


def test_older_v2_receiver_keeps_all_existing_transfers(monkeypatch):
    for _, kind, _ in TRANSFERS:
        monkeypatch.delattr(receiver, f"_bridge_protobuf_v2_{kind}_from_bytes")

    assert getattr(receiver, DECLARATION)() == [1, 2]
    function, constraint, variable = fixture.v2_components()
    assert_component_function(function)
    assert_component_constraint(constraint)
    assert_component_decision_variable(variable)
    assert_component_instance(fixture.instance())
    assert_component_parametric_instance(fixture.parametric_instance())
    assert_component_solution(fixture.solution())
    assert_component_sample_set(fixture.sample_set())


@pytest.mark.parametrize("missing", [True, False])
@pytest.mark.parametrize("transfer,kind,python_type", TRANSFERS)
def test_unavailable_constraint_receiver_fails_before_export_without_retry(
    monkeypatch, missing, transfer, kind, python_type
):
    probes = []
    fallback_calls = []

    def declaration():
        probes.append(True)
        return [1, 2]

    monkeypatch.setattr(receiver, DECLARATION, declaration)
    for version in (1, 2):
        monkeypatch.setattr(
            receiver,
            f"_bridge_protobuf_v{version}_constraint_from_bytes",
            lambda *args: fallback_calls.append(args),
        )
    endpoint = f"_bridge_protobuf_v2_{kind}_from_bytes"
    if missing:
        monkeypatch.delattr(receiver, endpoint)
    else:
        monkeypatch.setattr(receiver, endpoint, None)

    before_export = fixture.constraint_export_count()
    with pytest.raises(ImportError) as error:
        transfer()
    assert "ProtobufV2" in str(error.value)
    assert f"ommx.{python_type.__name__}" in str(error.value)
    if missing:
        assert isinstance(error.value.__cause__, AttributeError)
        assert endpoint in str(error.value.__cause__)
    else:
        assert "not callable" in str(error.value)
    assert fixture.constraint_export_count() == before_export
    assert probes == [True]
    assert fallback_calls == []


@pytest.mark.parametrize("transfer,kind,python_type", TRANSFERS)
def test_constraint_receiver_failure_keeps_the_original_cause(
    monkeypatch, transfer, kind, python_type
):
    original = ValueError("constraint receiver rejected the payload")
    calls = []
    before_export = fixture.constraint_export_count()

    def fail(*args):
        calls.append("selected")
        raise original

    monkeypatch.setattr(receiver, f"_bridge_protobuf_v2_{kind}_from_bytes", fail)
    monkeypatch.setattr(
        receiver,
        "_bridge_protobuf_v2_constraint_from_bytes",
        lambda *args: calls.append("fallback"),
    )
    with pytest.raises(ommx.BridgeError, match="ProtobufV2") as error:
        transfer()
    assert error.value.__cause__ is original
    assert calls == ["selected"]
    assert fixture.constraint_export_count() == before_export + 1


@pytest.mark.parametrize("transfer,kind,python_type", TRANSFERS)
def test_constraint_receiver_rejects_each_malformed_payload(
    monkeypatch, transfer, kind, python_type
):
    endpoint = f"_bridge_protobuf_v2_{kind}_from_bytes"
    receive = getattr(receiver, endpoint)
    payloads = []

    def capture(*args):
        payloads.extend(args)
        return receive(*args)

    monkeypatch.setattr(receiver, endpoint, capture)
    assert type(transfer()) is python_type
    for index in range(len(payloads)):
        malformed = payloads.copy()
        malformed[index] = b"\xff"
        with pytest.raises(ommx.BridgeError, match="ProtobufV2"):
            receive(*malformed)


def test_ordinary_v2_constraint_and_instance_remain_available(monkeypatch):
    advertise(monkeypatch, [2])
    assert_component_constraint(fixture.constraint())
    assert_component_instance(fixture.instance())
