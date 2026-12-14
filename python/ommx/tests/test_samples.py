from collections import UserDict
from math import copysign

import pytest
from ommx import Instance, SampleSet, Samples, State, _ommx_rust


def test_samples_from_mapping_preserves_explicit_ids():
    samples = Samples(UserDict({7: {0: 37}, 12: UserDict({3: 4.5})}))
    assert samples.sample_ids() == {7, 12}
    assert samples.get_state(7).entries == {0: 37.0}
    assert samples.get_state(12).entries == {3: 4.5}


def test_samples_from_flat_and_empty_mappings():
    single = Samples(UserDict({7: 37.0}))
    assert single.sample_ids() == {0}
    assert single.get_state(0).entries == {7: 37.0}
    assert Samples(UserDict()).sample_ids() == set()
    assert Samples(UserDict({7: {}})).sample_ids() == {7}


def test_samples_mapping_matches_state_zero_normalization():
    entries = UserDict({7: -0.0})
    for value in (entries, State(entries)):
        assert copysign(1.0, Samples(value).get_state(0).entries[7]) == 1.0


def test_mapping_values_convertible_to_float():
    class NumericMapping(float, UserDict[int, float]):
        pass

    both = NumericMapping()
    both[3] = 9.0
    assert Samples({7: both}).get_state(0).entries == {7: 0.0}
    for entries in ({7: both, 8: 2.0}, {8: 2.0, 7: both}):
        assert Samples(entries).get_state(0).entries == {7: 0.0, 8: 2.0}
    for states in ({7: both, 8: {}}, {8: {}, 7: both}):
        samples = Samples(states)
        assert samples.get_state(7).entries == {3: 9.0}
        assert samples.get_state(8).entries == {}


def test_mapping_value_with_unavailable_numeric_conversion():
    class StateMapping(UserDict[int, float]):
        def __float__(self) -> float:
            raise ValueError("No scalar value")

    assert Samples({7: StateMapping({0: 37})}).get_state(7).entries == {0: 37.0}


@pytest.mark.parametrize("error", [RuntimeError("conversion failed"), MemoryError()])
def test_samples_propagates_unexpected_numeric_conversion_errors(error):
    class FailingMapping(UserDict[int, float]):
        def __float__(self) -> float:
            raise error

    with pytest.raises(type(error)) as caught:
        Samples({7: FailingMapping({0: 37})})
    assert caught.value is error


def test_samples_reads_each_state_before_fetching_the_next():
    reads: list[int] = []

    class Assignment(UserDict[int, float]):
        def __getitem__(self, key: int) -> float:
            reads.append(key)
            return super().__getitem__(key)

    class Batch(UserDict[int, Assignment]):
        def __getitem__(self, key: int) -> Assignment:
            if key == 9:
                assert reads == [3]
            return super().__getitem__(key)

    samples = Samples(Batch({7: Assignment({3: 37}), 9: Assignment({4: 42})}))
    assert reads == [3, 4]
    assert samples.get_state(7).entries == {3: 37.0}
    assert samples.get_state(9).entries == {4: 42.0}


def test_samples_propagates_iterator_setup_error():
    class BrokenBatch:
        def __iter__(self):
            raise RuntimeError("cannot open batch")

    with pytest.raises(RuntimeError, match="cannot open batch"):
        Samples(BrokenBatch())


@pytest.mark.parametrize("entries", [{0: 1, 7: {}}, {7: {}, 0: 1}, {State({0: 1}): 37}])
def test_samples_rejects_invalid_mappings(entries):
    with pytest.raises(TypeError):
        Samples(UserDict(entries))


def test_create_samples_from_single_state():
    """Test creating Samples from a single state (dict[int, float])"""
    # Single state as dict[int, float] - should become sample ID 0
    samples = _ommx_rust.Samples({1: 0.0, 2: 1.0, 3: 0.5})
    assert samples.num_samples() == 1
    assert 0 in samples.sample_ids()


def test_create_samples_from_dict_of_states():
    """Test creating Samples from dict[int, dict[int, float]]"""
    # Multiple states with explicit sample IDs
    samples = _ommx_rust.Samples(
        {0: {1: 0.0, 2: 1.0}, 1: {1: 1.0, 2: 0.0}, 5: {1: 0.5, 2: 0.5}}
    )
    assert samples.num_samples() == 3
    sample_ids = samples.sample_ids()
    assert 0 in sample_ids
    assert 1 in sample_ids
    assert 5 in sample_ids


def test_create_samples_from_list():
    """Test creating Samples from list[dict[int, float]]"""
    # List of states - should enumerate with sample IDs 0, 1, 2
    samples = _ommx_rust.Samples([{1: 0.0, 2: 1.0}, {1: 1.0, 2: 0.0}, {1: 0.5, 2: 0.5}])
    assert samples.num_samples() == 3
    sample_ids = samples.sample_ids()
    assert 0 in sample_ids
    assert 1 in sample_ids
    assert 2 in sample_ids


def test_samples_serialization():
    """Test Samples serialization and deserialization"""
    original = _ommx_rust.Samples({0: {1: 0.0, 2: 1.0}, 1: {1: 1.0, 2: 0.0}})

    # Serialize to bytes
    data = original.to_v1_bytes()
    assert isinstance(data, bytes)

    # Deserialize from bytes
    restored = _ommx_rust.Samples.from_v1_bytes(data)
    assert restored.num_samples() == original.num_samples()
    assert restored.sample_ids() == original.sample_ids()


def test_invalid_samples_creation():
    """Test error cases for Samples creation"""
    # Invalid type
    with pytest.raises(TypeError):
        _ommx_rust.Samples("invalid")  # type: ignore[arg-type]

    # Invalid dictionary values
    with pytest.raises(TypeError):
        _ommx_rust.Samples({0: "not_a_state"})  # type: ignore[arg-type]

    # Invalid iterable items
    with pytest.raises(TypeError):
        _ommx_rust.Samples(["not_a_state"])  # type: ignore[arg-type]


def test_empty_samples():
    """Test creating empty samples"""
    # Empty dict should create no samples
    samples = _ommx_rust.Samples({})
    assert samples.num_samples() == 0
    assert len(samples.sample_ids()) == 0

    # Empty list should create no samples
    samples = _ommx_rust.Samples([])
    assert samples.num_samples() == 0
    assert len(samples.sample_ids()) == 0


def test_dict_with_string_keys():
    """Test creating Samples from dict with string keys (should fail)"""
    # Dictionary with string keys should be rejected
    with pytest.raises(TypeError):
        _ommx_rust.Samples({"sample1": {1: 0.0, 2: 1.0}, "sample2": {1: 1.0, 2: 0.0}})  # type: ignore[arg-type]

    # Mixed string and int keys should also be rejected
    with pytest.raises(TypeError):
        _ommx_rust.Samples({0: {1: 0.0, 2: 1.0}, "sample": {1: 1.0, 2: 0.0}})  # type: ignore[arg-type]


def test_create_samples_from_iterable():
    """Test creating Samples from various iterable types (not just lists)"""
    # Tuple of states - should enumerate with sample IDs 0, 1, 2
    samples = _ommx_rust.Samples(({1: 0.0, 2: 1.0}, {1: 1.0, 2: 0.0}, {1: 0.5, 2: 0.5}))
    assert samples.num_samples() == 3
    sample_ids = samples.sample_ids()
    assert 0 in sample_ids
    assert 1 in sample_ids
    assert 2 in sample_ids

    # Empty tuple should create no samples
    samples = _ommx_rust.Samples(())
    assert samples.num_samples() == 0
    assert len(samples.sample_ids()) == 0


def test_create_samples_with_state_objects():
    """Test creating Samples with State objects from ommx"""
    from ommx import State

    # Single State object should become sample ID 0
    state = State({1: 0.5, 2: 1.0})
    samples = _ommx_rust.Samples(state)
    assert samples.num_samples() == 1
    assert 0 in samples.sample_ids()

    # Dict of State objects
    states_dict = {
        0: State({1: 0.0, 2: 1.0}),
        1: State({1: 1.0, 2: 0.0}),
        5: State({1: 0.5, 2: 0.5}),
    }
    samples = _ommx_rust.Samples(states_dict)
    assert samples.num_samples() == 3
    sample_ids = samples.sample_ids()
    assert 0 in sample_ids
    assert 1 in sample_ids
    assert 5 in sample_ids

    # List of State objects
    states_list = [
        State({1: 0.0, 2: 1.0}),
        State({1: 1.0, 2: 0.0}),
        State({1: 0.5, 2: 0.5}),
    ]
    samples = _ommx_rust.Samples(states_list)
    assert samples.num_samples() == 3
    sample_ids = samples.sample_ids()
    assert 0 in sample_ids
    assert 1 in sample_ids
    assert 2 in sample_ids


def test_create_samples_passthrough():
    """Test that existing Samples objects are passed through unchanged"""
    # Create initial samples
    initial = _ommx_rust.Samples({0: {1: 0.0, 2: 1.0}, 1: {1: 1.0, 2: 0.0}})

    # Pass it through the constructor
    samples = _ommx_rust.Samples(initial)
    assert samples.num_samples() == initial.num_samples()
    assert samples.sample_ids() == initial.sample_ids()


def test_create_samples_mixed_types():
    """Test creating Samples with mixed dict/State objects"""
    from ommx import State

    # Dict with mixed State objects and dict[int, float]
    mixed_dict = {
        0: State({1: 0.0, 2: 1.0}),
        1: {1: 1.0, 2: 0.0},  # plain dict
        2: State({1: 0.5, 2: 0.5}),
    }
    samples = _ommx_rust.Samples(mixed_dict)
    assert samples.num_samples() == 3
    sample_ids = samples.sample_ids()
    assert 0 in sample_ids
    assert 1 in sample_ids
    assert 2 in sample_ids

    # List with mixed types
    mixed_list = [
        State({1: 0.0, 2: 1.0}),
        {1: 1.0, 2: 0.0},  # plain dict
        State({1: 0.5, 2: 0.5}),
    ]
    samples = _ommx_rust.Samples(mixed_list)
    assert samples.num_samples() == 3


def test_samples_append_with_state():
    """Test Samples.append with State object."""
    from ommx import State

    samples = _ommx_rust.Samples({})
    state = State({1: 1.0, 2: 2.0})
    samples.append([0], state)
    assert samples.num_samples() == 1
    assert 0 in samples.sample_ids()


def test_samples_append_with_dict():
    """Test Samples.append with dict (ToState).

    Since State implements FromPyObject, append should accept dict directly.
    """
    samples = _ommx_rust.Samples({})
    samples.append([0], {1: 1.0, 2: 2.0})
    assert samples.num_samples() == 1
    assert 0 in samples.sample_ids()


@pytest.mark.parametrize("sample_ids", [[1, 0, 2], [1, 1]])
def test_samples_append_duplicate_id_is_atomic(sample_ids: list[int]):
    samples = Samples({0: {1: 10.0}})

    with pytest.raises(ValueError, match="Duplicated sample ID"):
        samples.append(sample_ids, State({1: 20.0}))

    assert samples.sample_ids() == {0}
    assert samples.get_state(0).entries == {1: 10.0}


@pytest.mark.parametrize("entries", [[], {7: {0: 1}}, UserDict({7: {0: 1}})])
@pytest.mark.parametrize("state", [{}, {0: 1}])
def test_append_rejects_empty_ids_atomically(entries, state):
    samples = Samples(entries)
    before = samples.to_v1_bytes()
    before_ids = samples.sample_ids()
    for _ in range(2):
        with pytest.raises(ValueError, match="sample IDs must contain at least one ID"):
            samples.append([], state)
        assert samples.to_v1_bytes() == before
        assert samples.sample_ids() == before_ids
        assert samples.num_samples() == len(before_ids)
    samples.append([8, 9], {0: 1})
    assert samples.get_state(8).entries == samples.get_state(9).entries == {0: 1}


def test_protobuf_rejects_sample_entry_without_ids():
    with pytest.raises(ValueError, match="sample IDs must contain at least one ID"):
        Samples.from_v1_bytes(b"\x0a\x02\x0a\x00")


def test_empty_samples_remain_evaluable_after_rejected_append():
    model = Instance.minimize()
    model.objective = model.new_binary()
    samples = Samples([])
    with pytest.raises(ValueError, match="sample IDs must contain at least one ID"):
        samples.append([], {})
    assert samples.to_v1_bytes() == b""
    result = model.evaluate_samples(samples)
    assert result.num_samples() == 0
    assert SampleSet.from_v1_bytes(result.to_v1_bytes()).num_samples() == 0


def test_empty_state_is_validated_against_the_instance_at_evaluation():
    samples = Samples([])
    samples.append([7], {})
    assert samples.get_state(7).entries == {}
    constant = Instance.minimize()
    assert constant.evaluate_samples(samples).num_samples() == 1
    result = constant.evaluate_samples(Samples([]))
    assert result.num_samples() == 0
    assert SampleSet.from_v1_bytes(result.to_v1_bytes()).num_samples() == 0

    model = Instance.minimize()
    model.objective = model.new_binary()
    with pytest.raises(ValueError, match="state is missing required variable IDs"):
        model.evaluate_samples(samples)
