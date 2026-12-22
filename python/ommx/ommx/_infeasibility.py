"""Method installed on the native InfeasibleDetected exception."""

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ommx import InfeasibleDetected


def explain(self: "InfeasibleDetected") -> str:
    """Return the full diagnostic, including omitted steps, constraint text and domain values. If nothing was omitted, return the exception message."""
    return str(
        getattr(self, "_propagation_trace", getattr(self, "_full_diagnostic", self))
    )
