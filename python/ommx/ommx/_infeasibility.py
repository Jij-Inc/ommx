"""Method installed on the native InfeasibleDetected exception."""

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ommx import InfeasibleDetected


def explain(self: "InfeasibleDetected") -> str:
    """Return the full diagnostic, including any omitted propagation steps and values. If nothing was omitted, return the exception message."""
    return str(getattr(self, "_propagation_trace", self))
