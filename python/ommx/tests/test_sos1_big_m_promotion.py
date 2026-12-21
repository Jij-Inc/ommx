from __future__ import annotations
from ommx import ConstraintID, Sos1ConstraintID

from typing import Literal

import pytest

from ommx import (
    Bound,
    DecisionVariable,
    Instance,
    Sense,
    Sos1BigMPromotion,
    Sos1BigMPromotionBatchRejectedError,
    Sos1BigMPromotionRequest,
    Sos1BigMSelectorClaim,
)

Mode = Literal["best_effort", "strict"]


def mixed_formulation(
    *, lower: float = -2, upper: float = 3
) -> tuple[Instance, Sos1BigMPromotionRequest]:
    binary_member = DecisionVariable.binary(0)
    integer_member = DecisionVariable.integer(1, lower=lower, upper=upper)
    selector = DecisionVariable.binary(10)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[binary_member, integer_member, selector],
        active_constraints={
            100: integer_member - 3 * selector <= 0,
            101: -integer_member - 2 * selector <= 0,
            102: binary_member + selector - 1 <= 0,
        },
    )
    request = Sos1BigMPromotionRequest(
        selector_claims={
            102: {
                0: Sos1BigMSelectorClaim.reused(),
                1: Sos1BigMSelectorClaim.fresh(10, upper_link=100, lower_link=101),
            }
        },
    )
    return instance, request


@pytest.mark.parametrize("mode", ["best_effort", "strict"])
def test_promotion_commits_link_tightening_with_promotion(mode: Mode) -> None:
    instance, request = mixed_formulation(lower=-100, upper=100)
    report = instance.promote_sos1_big_m(request, mode=mode)
    assert report.rejections == {}
    assert instance.get_decision_variable_by_id(1).bound == Bound(-2, 3)


def test_strict_rejection_leaves_pending_tightening_unapplied() -> None:
    instance, valid = mixed_formulation(lower=-100, upper=100)
    before = instance.to_v2_bytes()
    request = Sos1BigMPromotionRequest({**valid.selector_claims, 999: {}})
    with pytest.raises(Sos1BigMPromotionBatchRejectedError):
        instance.promote_sos1_big_m(request, mode="strict")
    assert instance.to_v2_bytes() == before
    report = instance.promote_sos1_big_m(request)
    assert set(report.promoted) == {ConstraintID(102)}
    assert set(report.rejections) == {ConstraintID(999)}
    assert instance.get_decision_variable_by_id(1).bound == Bound(-2, 3)


def test_link_tightening_can_force_a_fresh_selector_to_one() -> None:
    instance, request = mixed_formulation(lower=1, upper=100)
    report = instance.promote_sos1_big_m(request, mode="strict")
    assert report.rejections == {}
    assert instance.get_decision_variable_by_id(1).bound == Bound(1, 3)
    assert instance.get_decision_variable_by_id(10).bound == Bound(1, 1)


@pytest.mark.parametrize("scale", [0.125, 1.0, 4.0])
def test_scaled_links_tighten_continuous_bounds_mathematically(scale: float) -> None:
    member = DecisionVariable.continuous(1, lower=-100, upper=100)
    selector = DecisionVariable.binary(10)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=member,
        decision_variables=[member, selector],
        active_constraints={
            100: scale * member - (3 * scale) * selector <= 0,
            101: -scale * member - (2 * scale) * selector <= 0,
            102: selector - 1 <= 0,
        },
    )
    request = Sos1BigMPromotionRequest(
        {102: {1: Sos1BigMSelectorClaim.fresh(10, upper_link=100, lower_link=101)}}
    )
    report = instance.promote_sos1_big_m(request, mode="strict")
    assert report.rejections == {}
    assert instance.get_decision_variable_by_id(1).bound == Bound(-2, 3)


def test_infeasible_links_reject_without_mutation() -> None:
    instance, request = mixed_formulation(lower=4, upper=100)
    before = instance.to_v2_bytes()
    report = instance.promote_sos1_big_m(request)
    assert not report.promoted
    assert "infeasible" in report.rejections[ConstraintID(102)]
    assert instance.to_v2_bytes() == before


def assert_report_keys(
    report: Sos1BigMPromotion, request: Sos1BigMPromotionRequest
) -> None:
    assert isinstance(report, Sos1BigMPromotion)
    assert report.request_count == len(request.selector_claims)
    assert set(report.promoted).isdisjoint(report.rejections)
    assert set(report.promoted) | set(report.rejections) == set(request.selector_claims)


@pytest.mark.parametrize("mode", ["best_effort", "strict"])
def test_promote_sos1_big_m_exposes_batch_report(mode: Mode) -> None:
    instance, request = mixed_formulation()

    claims = request.selector_claims[ConstraintID(102)]
    assert claims[0].is_reused
    assert claims[0].selector is None
    fresh = claims[1]
    assert not fresh.is_reused
    assert fresh.selector == 10
    assert fresh.upper_link == ConstraintID(100)
    assert fresh.lower_link == ConstraintID(101)

    report = instance.promote_sos1_big_m(request, mode=mode)

    assert_report_keys(report, request)
    assert report.promoted == {ConstraintID(102): Sos1ConstraintID(103)}
    assert report.rejections == {}
    assert set(instance.active_constraints[Sos1ConstraintID(103)].variables) == {0, 1}
    assert set(instance.active_constraints) == {Sos1ConstraintID(103)}
    assert set(instance.inactive_constraints) == {
        ConstraintID(100),
        ConstraintID(101),
        ConstraintID(102),
    }
    assert set(
        (
            cid
            for cid in instance.active_constraints
            if isinstance(cid, Sos1ConstraintID)
        )
    ) == {Sos1ConstraintID(103)}
    assert instance.populate_state({0: 0, 1: 2}).entries[10] == 1


def test_promote_sos1_big_m_accepts_tight_continuous_links() -> None:
    member = DecisionVariable.continuous(1, lower=-2, upper=2)
    selector = DecisionVariable.binary(10)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[member, selector],
        active_constraints={
            100: member - 2 * selector <= 0,
            101: -member - 2 * selector <= 0,
            102: selector - 1 <= 0,
        },
    )
    request = Sos1BigMPromotionRequest(
        selector_claims={
            102: {1: Sos1BigMSelectorClaim.fresh(10, upper_link=100, lower_link=101)}
        },
    )

    report = instance.promote_sos1_big_m(request)

    assert_report_keys(report, request)
    assert report.promoted == {ConstraintID(102): Sos1ConstraintID(103)}
    assert set(instance.active_constraints[Sos1ConstraintID(103)].variables) == {1}


@pytest.mark.parametrize("mode", ["best_effort", "strict"])
def test_promote_sos1_big_m_keys_shared_member_formulations_by_cardinality(
    mode: Mode,
) -> None:
    first = DecisionVariable.binary(0)
    second = DecisionVariable.binary(1)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[first, second],
        active_constraints={0: first - 1 <= 0, 2**64 - 3: first + second - 1 <= 0},
    )
    # Reserve the last two numbers for generated constraints. Reverse insertion
    # order and boundary IDs distinguish keys from positions.
    request = Sos1BigMPromotionRequest(
        selector_claims={
            2**64 - 3: {
                0: Sos1BigMSelectorClaim.reused(),
                1: Sos1BigMSelectorClaim.reused(),
            },
            0: {0: Sos1BigMSelectorClaim.reused()},
        },
    )

    report = instance.promote_sos1_big_m(request, mode=mode)

    assert_report_keys(report, request)
    assert report.promoted == {
        ConstraintID(0): Sos1ConstraintID(2**64 - 2),
        ConstraintID(2**64 - 3): Sos1ConstraintID(2**64 - 1),
    }
    assert report.rejections == {}
    assert set(instance.active_constraints[Sos1ConstraintID(2**64 - 2)].variables) == {
        0
    }
    assert set(instance.active_constraints[Sos1ConstraintID(2**64 - 1)].variables) == {
        0,
        1,
    }
    assert set(instance.inactive_constraints) == {
        ConstraintID(0),
        ConstraintID(2**64 - 3),
    }
    assert set(
        (
            cid
            for cid in instance.active_constraints
            if isinstance(cid, Sos1ConstraintID)
        )
    ) == {Sos1ConstraintID(2**64 - 2), Sos1ConstraintID(2**64 - 1)}


def test_promote_sos1_big_m_defaults_to_best_effort_and_retains_all_rejections() -> (
    None
):
    instance, valid_request = mixed_formulation()
    claims = valid_request.selector_claims
    claims[ConstraintID(999)] = claims[ConstraintID(102)]
    claims[ConstraintID(2**64 - 1)] = {}
    request = Sos1BigMPromotionRequest(claims)

    report = instance.promote_sos1_big_m(request)

    assert_report_keys(report, request)
    assert report.promoted == {ConstraintID(102): Sos1ConstraintID(103)}
    assert set(report.rejections) == {ConstraintID(999), ConstraintID(2**64 - 1)}
    assert "is not active" in report.rejections[ConstraintID(999)]
    assert "at least one member" in report.rejections[ConstraintID(2**64 - 1)]
    assert set(instance.active_constraints) == {Sos1ConstraintID(103)}
    assert set(instance.inactive_constraints) == {
        ConstraintID(100),
        ConstraintID(101),
        ConstraintID(102),
    }
    assert set(
        (
            cid
            for cid in instance.active_constraints
            if isinstance(cid, Sos1ConstraintID)
        )
    ) == {Sos1ConstraintID(103)}
    assert instance.populate_state({0: 0, 1: 2}).entries[10] == 1

    # Derived snapshots cannot change the report's exclusive per-key outcomes.
    report.promoted.clear()
    report.rejections.clear()
    assert_report_keys(report, request)
    assert report.promoted == {ConstraintID(102): Sos1ConstraintID(103)}
    assert len(report.rejections) == 2


@pytest.mark.parametrize("mode", ["best_effort", "strict"])
def test_promote_sos1_big_m_rejects_overlapping_links(mode: Mode) -> None:
    member = DecisionVariable.integer(1, lower=0, upper=3)
    selector = DecisionVariable.binary(10)
    independent_member = DecisionVariable.binary(2)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=0,
        decision_variables=[member, selector, independent_member],
        active_constraints={
            100: member - 3 * selector <= 0,
            102: selector - 1 <= 0,
            103: selector - 1 <= 0,
            202: independent_member - 1 <= 0,
        },
    )
    overlapping = {1: Sos1BigMSelectorClaim.fresh(10, upper_link=100)}
    request = Sos1BigMPromotionRequest(
        {102: overlapping, 103: overlapping, 202: {2: Sos1BigMSelectorClaim.reused()}}
    )
    before = instance.to_v2_bytes()

    if mode == "strict":
        with pytest.raises(Sos1BigMPromotionBatchRejectedError) as exc_info:
            instance.promote_sos1_big_m(request, mode=mode)
        assert exc_info.value.request_count == 3
        assert set(exc_info.value.rejections) == {ConstraintID(102), ConstraintID(103)}
        assert instance.to_v2_bytes() == before
    else:
        report = instance.promote_sos1_big_m(request, mode=mode)
        assert_report_keys(report, request)
        assert report.promoted == {ConstraintID(202): Sos1ConstraintID(203)}
        assert set(report.rejections) == {ConstraintID(102), ConstraintID(103)}
        assert all(
            "outside the claimed formulation" in reason
            for reason in report.rejections.values()
        )
        assert set(instance.active_constraints) == {
            ConstraintID(100),
            ConstraintID(102),
            ConstraintID(103),
            Sos1ConstraintID(203),
        }
        assert set(instance.inactive_constraints) == {ConstraintID(202)}
        assert set(
            (
                cid
                for cid in instance.active_constraints
                if isinstance(cid, Sos1ConstraintID)
            )
        ) == {Sos1ConstraintID(203)}


def test_promote_sos1_big_m_strict_rejects_the_full_batch_atomically() -> None:
    instance, valid_request = mixed_formulation()
    claims = valid_request.selector_claims
    claims[ConstraintID(999)] = claims[ConstraintID(102)]
    claims[ConstraintID(2**64 - 1)] = {}
    request = Sos1BigMPromotionRequest(claims)
    before = instance.to_v2_bytes()

    with pytest.raises(Sos1BigMPromotionBatchRejectedError) as exc_info:
        instance.promote_sos1_big_m(request, mode="strict")

    assert isinstance(exc_info.value, RuntimeError)
    assert exc_info.value.request_count == 3
    assert set(exc_info.value.rejections) == {
        ConstraintID(999),
        ConstraintID(2**64 - 1),
    }
    assert "is not active" in exc_info.value.rejections[ConstraintID(999)]
    assert "at least one member" in exc_info.value.rejections[ConstraintID(2**64 - 1)]
    assert instance.to_v2_bytes() == before

    report = instance.promote_sos1_big_m(valid_request, mode="strict")
    assert_report_keys(report, valid_request)
    assert report.promoted == {ConstraintID(102): Sos1ConstraintID(103)}
    assert report.rejections == {}


@pytest.mark.parametrize("mode", ["best_effort", "strict"])
def test_promote_sos1_big_m_accepts_an_empty_batch(mode: Mode) -> None:
    instance, _ = mixed_formulation()
    before = instance.to_v2_bytes()
    request = Sos1BigMPromotionRequest({})

    report = instance.promote_sos1_big_m(request, mode=mode)

    assert_report_keys(report, request)
    assert report.request_count == 0
    assert report.promoted == {}
    assert report.rejections == {}
    assert instance.to_v2_bytes() == before


@pytest.mark.parametrize("mode", ["best_effort", "strict"])
@pytest.mark.parametrize("scale", [0.125, 4.0])
@pytest.mark.parametrize("shortfall", [0.0, 1e-12])
def test_promote_sos1_big_m_checks_mathematical_coverage(
    mode: Mode, scale: float, shortfall: float
) -> None:
    member = DecisionVariable.continuous(1, lower=0, upper=3)
    selector = DecisionVariable.binary(10)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=member,
        decision_variables=[member, selector],
        active_constraints={
            100: scale * member - (scale * (3 - shortfall)) * selector <= 0,
            102: selector - 1 <= 0,
        },
    )
    request = Sos1BigMPromotionRequest(
        {102: {1: Sos1BigMSelectorClaim.fresh(10, upper_link=100)}}
    )
    report = instance.promote_sos1_big_m(request, mode=mode)
    assert_report_keys(report, request)
    assert report.promoted == {ConstraintID(102): Sos1ConstraintID(103)}
    assert report.rejections == {}
    assert instance.get_decision_variable_by_id(1).bound.upper == 3 - shortfall


def test_promote_sos1_big_m_rejects_unknown_mode_before_mutation() -> None:
    instance, request = mixed_formulation()
    before = instance.to_v2_bytes()

    with pytest.raises(ValueError, match="Unknown SOS1 promotion mode"):
        instance.promote_sos1_big_m(request, mode="typo")  # type: ignore[arg-type]

    assert instance.to_v2_bytes() == before


@pytest.mark.parametrize("attribute", ["request_count", "rejections"])
def test_strict_rejection_preserves_python_attribute_errors(
    monkeypatch: pytest.MonkeyPatch, attribute: str
) -> None:
    instance, _ = mixed_formulation()
    before = instance.to_v2_bytes()
    failure = AttributeError("custom rejection descriptor failed")

    def reject_assignment(_self: object, _value: object) -> None:
        raise failure

    # Exception classes are mutable Python types. Attribute attachment is not
    # an internal Rust invariant: a user descriptor can reject it.
    monkeypatch.setattr(
        Sos1BigMPromotionBatchRejectedError,
        attribute,
        property(fset=reject_assignment),
        raising=False,
    )
    with pytest.raises(AttributeError) as exc_info:
        instance.promote_sos1_big_m(Sos1BigMPromotionRequest({999: {}}), mode="strict")

    assert exc_info.value is failure
    assert instance.to_v2_bytes() == before


def test_fresh_if_isolated_resolves_isolated_and_non_isolated_selectors() -> None:
    m1 = DecisionVariable.integer(1, lower=0, upper=10)
    m2 = DecisionVariable.integer(2, lower=0, upper=10)
    s1 = DecisionVariable.binary(11)
    s2 = DecisionVariable.binary(12)
    instance = Instance.from_components(
        sense=Sense.Minimize,
        objective=s2,
        decision_variables=[m1, m2, s1, s2],
        active_constraints={
            100: s1 + s2 - 1 <= 0,
            101: m1 - 4 * s1 <= 0,
            102: m2 - 5 * s2 <= 0,
        },
    )
    claim1 = Sos1BigMSelectorClaim.fresh_if_isolated(11, upper_link=101)
    claim2 = Sos1BigMSelectorClaim.fresh_if_isolated(12, upper_link=102)
    assert not claim1.is_reused
    assert claim1.is_fresh_if_isolated
    assert claim1.selector == 11
    assert claim1.upper_link == ConstraintID(101)
    assert claim1.lower_link is None
    assert claim1 != Sos1BigMSelectorClaim.fresh(11, upper_link=101)

    request = Sos1BigMPromotionRequest({100: {1: claim1, 2: claim2}})
    report = instance.promote_sos1_big_m(request, mode="strict")
    sos1_id = report.promoted[ConstraintID(100)]
    assert set(instance.active_constraints[sos1_id].variables) == {1, 12}
    assert set(instance.active_constraints) == {ConstraintID(102), sos1_id}
    assert instance.get_decision_variable_by_id(1).bound == Bound(0, 4)
    assert instance.get_decision_variable_by_id(2).bound == Bound(0, 10)
