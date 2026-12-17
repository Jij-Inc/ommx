from importlib.metadata import version

# The installed Python distribution's metadata is the source of truth.
# ommx.__version__ is a convenience alias for the value read at import time.
__version__ = version("ommx")
