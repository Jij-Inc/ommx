"""Method installed on the native InfeasibleDetected exception."""

import ommx


def explain(self: "ommx.InfeasibleDetected") -> str:
    """Return the full diagnostic, including omitted steps, constraint text and domain values. If nothing was omitted, return the exception message."""
    return str(
        getattr(self, "_propagation_trace", getattr(self, "_full_diagnostic", self))
    )
