"""Exact-model preprocessing is distinct from positive-ATol state equivalence."""

from __future__ import annotations

import pytest

from ommx import (
    DecisionVariable,
    Instance,
    Sense,
    Sos1BigMPromotionRequest,
    Sos1BigMSelectorClaim,
)


def formulation(
    *,
    upper: float = float("inf"),
    lower: float = 0,
    integer: bool = False,
    bad_row: str | None = None,
    zero_row: bool = False,
) -> tuple[Instance, Sos1BigMPromotionRequest]:
    constructor = DecisionVariable.integer if integer else DecisionVariable.continuous
    member = constructor(1, lower=lower, upper=upper)
    selector = DecisionVariable.binary(10)
    link = member - 3 * selector <= 0
    if bad_row == "scaled":
        link = 2 * member - 6 * selector <= 0
    elif bad_row == "shifted":
        link = member - 3 * selector - 1 <= 0
    elif bad_row == "wrong-sign":
        link = member + 3 * selector <= 0
    elif bad_row == "equality":
        link = member - 3 * selector == 0
    rows = {100: link, 102: selector - 1 <= 0}
    if zero_row:
        rows[103] = -member <= 0
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[member, selector],
        constraints=rows,
    )
    request = Sos1BigMPromotionRequest(
        selector_claims={1: Sos1BigMSelectorClaim.fresh(10, upper_link=100)},
        cardinality_constraint=102,
    )
    return instance, request


@pytest.mark.parametrize("integer", [False, True])
@pytest.mark.parametrize("upper", [float("inf"), 8.0])
def test_exact_link_preprocessing_is_explicit_and_archives_checked_source(
    integer: bool, upper: float
) -> None:
    instance, request = formulation(integer=integer, upper=upper)
    before = instance.to_v2_bytes()
    with pytest.raises(RuntimeError):
        instance.promote_sos1_big_m(request)
    assert instance.to_v2_bytes() == before
    result = instance.promote_sos1_big_m(request, infer_exact_link_bounds=True)
    assert result.inferred_link_upper_bound_sources == {1: 100}
    assert result.inferred_lower_bound_sources == {}
    assert result.inferred_upper_bound_sources == {}
    assert instance.get_decision_variable_by_id(1).bound.upper == 3
    assert set(instance.removed_constraints) == {100, 102}
    after = instance.to_v2_bytes()
    with pytest.raises(RuntimeError):
        instance.promote_sos1_big_m(request, infer_exact_link_bounds=True)
    assert instance.to_v2_bytes() == after


@pytest.mark.parametrize("bad_row", ["scaled", "shifted", "wrong-sign", "equality"])
def test_exact_link_preprocessing_does_not_infer_from_other_row_shapes(
    bad_row: str,
) -> None:
    instance, request = formulation(bad_row=bad_row)
    before = instance.to_v2_bytes()
    with pytest.raises(RuntimeError):
        instance.promote_sos1_big_m(request, infer_exact_link_bounds=True)
    assert instance.to_v2_bytes() == before


def test_exact_link_and_zero_options_compose_atomically() -> None:
    instance, request = formulation(lower=-1, zero_row=True)
    before = instance.to_v2_bytes()
    with pytest.raises(RuntimeError, match="missing its required lower link"):
        instance.promote_sos1_big_m(request, infer_exact_link_bounds=True)
    assert instance.to_v2_bytes() == before
    result = instance.promote_sos1_big_m(
        request, infer_exact_link_bounds=True, infer_zero_bounds=True
    )
    assert result.inferred_link_upper_bound_sources == {1: 100}
    assert result.inferred_lower_bound_sources == {1: 103}
    assert set(instance.constraints) == {103}


def test_exact_link_preprocessing_rolls_back_later_failure_and_rejects_zero_atol() -> (
    None
):
    instance, request = formulation()
    before = instance.to_v2_bytes()
    invalid = Sos1BigMPromotionRequest(
        selector_claims=request.selector_claims, cardinality_constraint=999
    )
    with pytest.raises(RuntimeError):
        instance.promote_sos1_big_m(invalid, infer_exact_link_bounds=True)
    assert instance.to_v2_bytes() == before
    with pytest.raises(ValueError):
        instance.promote_sos1_big_m(request, infer_exact_link_bounds=True, atol=0)
    assert instance.to_v2_bytes() == before
