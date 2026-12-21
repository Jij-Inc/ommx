#!/usr/bin/env bash
set -euo pipefail

RUST_NIGHTLY="nightly-2026-09-17"
export TMPDIR="${TMPDIR:-$HOME/.cache/tmp}"
mkdir -p "$TMPDIR"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${CRATE_DIR}/../.." && pwd)"

AENEAS_HOME="${AENEAS_HOME:-$HOME/.cache/aeneas-v4.31.0}"
if [ -d "${AENEAS_HOME}" ]; then
  export PATH="${AENEAS_HOME}:$PATH"
fi
export PATH="$HOME/.cargo/bin:$PATH"

if ! command -v charon >/dev/null 2>&1 || ! command -v aeneas >/dev/null 2>&1; then
  echo "Error: charon and aeneas not found. Run ${SCRIPT_DIR}/setup-toolchain.sh first." >&2
  exit 1
fi

LLBC_FILE="${TMPDIR}/ommx_core.llbc"
rm -f "${LLBC_FILE}"

echo "==> Running Charon on ommx-core (--no-default-features)"
(
  cd "${REPO_ROOT}"
  RUSTUP_TOOLCHAIN="${RUST_NIGHTLY}" \
    charon cargo --preset=aeneas --dest-file="${LLBC_FILE}" -- \
    -p ommx-core --no-default-features
)

echo "==> Running Aeneas -> ${CRATE_DIR}/lean/Extracted/"
mkdir -p "${CRATE_DIR}/lean/Extracted"
aeneas -backend lean \
  -loops-to-rec \
  -split-files \
  -use-lean-modules false \
  -namespace OmmxCore \
  -subdir Extracted \
  -dest "${CRATE_DIR}/lean" \
  "${LLBC_FILE}"

if [ -f "${CRATE_DIR}/lean/Extracted/FunsExternal_Template.lean" ] || \
   [ -f "${CRATE_DIR}/lean/Extracted/TypesExternal_Template.lean" ]; then
  echo "Error: unexpected external template stubs were generated in ${CRATE_DIR}/lean/Extracted/" >&2
  exit 1
fi

echo "==> Extraction complete:"
ls -la "${CRATE_DIR}/lean/Extracted"
