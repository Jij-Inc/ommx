"""Method installed on the native InfeasibleAfterPropagation exception."""


def explain(self: BaseException) -> str:
    """Return every propagation step, all member values and the final conflict."""
    return getattr(self, "_full_explanation", None) or str(self)
