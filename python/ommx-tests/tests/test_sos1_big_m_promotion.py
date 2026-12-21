from __future__ import annotations

import pytest

from ommx import (
    DecisionVariable,
    Instance,
    Sense,
    Sos1BigMPromotion,
    Sos1BigMPromotionRequest,
    Sos1BigMSelectorClaim,
)


def mixed_formulation() -> tuple[Instance, Sos1BigMPromotionRequest]:
    binary_member = DecisionVariable.binary(0)
    integer_member = DecisionVariable.integer(1, lower=-2, upper=3)
    selector = DecisionVariable.binary(10)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[binary_member, integer_member, selector],
        constraints={
            100: integer_member - 3 * selector <= 0,
            101: -integer_member - 2 * selector <= 0,
            102: binary_member + selector - 1 <= 0,
        },
    )
    reused = Sos1BigMSelectorClaim.reused()
    fresh = Sos1BigMSelectorClaim.fresh(
        10,
        upper_link=100,
        lower_link=101,
    )
    request = Sos1BigMPromotionRequest(
        selector_claims={0: reused, 1: fresh},
        cardinality_constraint=102,
    )
    return instance, request


def test_promote_sos1_big_m_exposes_checked_result() -> None:
    instance, request = mixed_formulation()

    assert request.selector_claims[0].is_reused
    assert request.selector_claims[0].selector is None
    fresh = request.selector_claims[1]
    assert not fresh.is_reused
    assert fresh.selector == 10
    assert fresh.upper_link == 100
    assert fresh.lower_link == 101
    assert request.cardinality_constraint == 102

    promotion = instance.promote_sos1_big_m(request)

    assert isinstance(promotion, Sos1BigMPromotion)
    assert promotion.sos1_constraint_id == 0
    assert promotion.members == {0, 1}
    assert promotion.fresh_selectors == {1: 10}
    assert promotion.relaxed_constraint_ids == {100, 101, 102}
    assert promotion.inferred_lower_bound_sources == {}
    assert promotion.inferred_upper_bound_sources == {}
    assert instance.constraints == {}
    assert set(instance.removed_constraints) == {100, 101, 102}
    assert set(instance.sos1_constraints) == {0}
    assert instance.populate_state({0: 0, 1: 2}).entries[10] == 1


def test_promote_sos1_big_m_accepts_tight_continuous_links() -> None:
    member = DecisionVariable.continuous(1, lower=-2, upper=2)
    selector = DecisionVariable.binary(10)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[member, selector],
        constraints={
            100: member - 2 * selector <= 0,
            101: -member - 2 * selector <= 0,
            102: selector - 1 <= 0,
        },
    )
    request = Sos1BigMPromotionRequest(
        selector_claims={
            1: Sos1BigMSelectorClaim.fresh(
                10,
                upper_link=100,
                lower_link=101,
            )
        },
        cardinality_constraint=102,
    )

    promotion = instance.promote_sos1_big_m(request, atol=1e-6)

    assert promotion.members == {1}
    assert promotion.fresh_selectors == {1: 10}


def unary_formulation(case: str = "unit") -> tuple[Instance, Sos1BigMPromotionRequest]:
    member = DecisionVariable.continuous(1, lower=-1, upper=1)
    selector = DecisionVariable.binary(10)
    rows = {100: member - 2 * selector <= 0, 102: selector - 1 <= 0}
    if case != "absent":
        rows[103] = {
            "unit": -member <= 0,
            "scaled": -2 * member <= 0,
            "shifted": -member - 1 <= 0,
            "equality": member == 0,
            "multivariate": -member - selector <= 0,
            "wrong-sign": member <= 0,
        }[case]
    return (
        Instance.from_components(
            sense=Sense.Minimize,
            objective=0,
            decision_variables=[member, selector],
            constraints=rows,
        ),
        Sos1BigMPromotionRequest(
            selector_claims={1: Sos1BigMSelectorClaim.fresh(10, upper_link=100)},
            cardinality_constraint=102,
        ),
    )


def test_zero_bound_inference_is_opt_in_and_retains_its_source() -> None:
    instance, request = unary_formulation()
    before = instance.to_v2_bytes()
    with pytest.raises(RuntimeError, match="missing its required lower link"):
        instance.promote_sos1_big_m(request)
    assert instance.to_v2_bytes() == before

    promotion = instance.promote_sos1_big_m(request, infer_zero_bounds=True)

    assert promotion.inferred_lower_bound_sources == {1: 103}
    assert promotion.inferred_upper_bound_sources == {}
    bound = instance.decision_variables[1].bound
    assert (bound.lower, bound.upper) == (0.0, 1.0)
    assert set(instance.constraints) == {103}
    assert promotion.relaxed_constraint_ids == {100, 102}
    assert instance.populate_state({1: 0.5}).entries[10] == 1
    after = instance.to_v2_bytes()
    with pytest.raises(RuntimeError):
        instance.promote_sos1_big_m(request, infer_zero_bounds=True)
    assert instance.to_v2_bytes() == after


@pytest.mark.parametrize("case", ["absent", "scaled", "shifted", "equality", "multivariate", "wrong-sign"])
def test_zero_bound_inference_rejects_unjustified_claims_atomically(case: str) -> None:
    instance, request = unary_formulation(case)
    before = instance.to_v2_bytes()
    with pytest.raises(RuntimeError):
        instance.promote_sos1_big_m(request, infer_zero_bounds=True)
    assert instance.to_v2_bytes() == before


def test_zero_bound_inference_rolls_back_when_cardinality_is_wrong() -> None:
    instance, request = unary_formulation()
    invalid = Sos1BigMPromotionRequest(selector_claims=request.selector_claims, cardinality_constraint=999)
    before = instance.to_v2_bytes()
    with pytest.raises(RuntimeError, match="is not active"):
        instance.promote_sos1_big_m(invalid, infer_zero_bounds=True)
    assert instance.to_v2_bytes() == before


def test_promote_sos1_big_m_rejects_invalid_request_atomically() -> None:
    instance, valid_request = mixed_formulation()
    invalid_request = Sos1BigMPromotionRequest(
        selector_claims=valid_request.selector_claims,
        cardinality_constraint=999,
    )
    before = instance.to_v2_bytes()

    with pytest.raises(RuntimeError, match="is not active"):
        instance.promote_sos1_big_m(invalid_request)

    assert instance.to_v2_bytes() == before


@pytest.mark.parametrize(
    ("atol", "error_type"),
    [
        (0.0, ValueError),
        (1.0, RuntimeError),
        (float("inf"), RuntimeError),
    ],
)
def test_promote_sos1_big_m_rejects_invalid_atol_atomically(
    atol: float,
    error_type: type[Exception],
) -> None:
    instance, request = mixed_formulation()
    before = instance.to_v2_bytes()

    with pytest.raises(error_type):
        instance.promote_sos1_big_m(request, atol=atol)

    assert instance.to_v2_bytes() == before
