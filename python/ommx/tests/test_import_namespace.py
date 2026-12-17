import importlib
import importlib.metadata

import pytest

import ommx
from ommx import DecisionVariable, Function, Instance


def test_version_matches_python_distribution() -> None:
    assert "__version__" in ommx.__all__
    assert isinstance(ommx.__version__, str)
    assert ommx.__version__ == importlib.metadata.version("ommx")


def test_domain_classes_are_importable_from_top_level() -> None:
    assert Instance.__name__ == "Instance"
    assert DecisionVariable.__name__ == "DecisionVariable"
    assert Function.__name__ == "Function"


def test_ommx_v1_import_raises_migration_message() -> None:
    with pytest.raises(ImportError, match="ommx\\.v1 no longer exports"):
        importlib.import_module("ommx.v1")
