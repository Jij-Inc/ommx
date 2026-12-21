#!/usr/bin/env bash
set -euo pipefail

# Pinned toolchain versions for ommx-core Lean verification (aligned with lean/lean-toolchain).
LEAN_TOOLCHAIN="leanprover/lean4:v4.31.0"
AENEAS_TAG="nightly-2026.10.12-d119a47"
AENEAS_COMMIT="d119a474f852781f8ae88a85424f2f8ba8407b82"
CHARON_COMMIT="798016509139eb51f0d764645f76d068d34ba5f6"
RUST_NIGHTLY="nightly-2026-09-17"

export TMPDIR="${TMPDIR:-$HOME/.cache/tmp}"
mkdir -p "$TMPDIR"

AENEAS_HOME="${AENEAS_HOME:-$HOME/.cache/aeneas-v4.31.0}"
export PATH="$HOME/.elan/bin:$HOME/.cargo/bin:$PATH"

detect_platform() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}:${arch}" in
    Linux:aarch64|Linux:arm64) echo "linux-aarch64" ;;
    Linux:x86_64|Linux:amd64)  echo "linux-x86_64" ;;
    Darwin:arm64|Darwin:aarch64) echo "macos-aarch64" ;;
    *)
      echo "Unsupported platform for prebuilt Aeneas/Charon binaries: ${os} ${arch}" >&2
      exit 1
      ;;
  esac
}

echo "==> Checking elan (Lean toolchain: ${LEAN_TOOLCHAIN})"
if ! command -v elan >/dev/null 2>&1; then
  echo "Installing elan (--default-toolchain none)..."
  curl -sSf https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh -o "$TMPDIR/elan-init.sh"
  sh "$TMPDIR/elan-init.sh" -y --default-toolchain none
  export PATH="$HOME/.elan/bin:$PATH"
fi
elan --version

echo "==> Checking rustup nightly toolchain (${RUST_NIGHTLY}) for Charon"
if ! command -v rustup >/dev/null 2>&1; then
  echo "Error: rustup is required. Install rustup from https://rustup.rs/ and re-run." >&2
  exit 1
fi
if ! rustup toolchain list | grep -q "^${RUST_NIGHTLY}-"; then
  rustup toolchain install "${RUST_NIGHTLY}" --profile minimal \
    --component rustc-dev \
    --component llvm-tools \
    --component rust-src
else
  rustup component add --toolchain "${RUST_NIGHTLY}" rustc-dev llvm-tools rust-src >/dev/null 2>&1 || true
fi

echo "==> Checking pinned Aeneas + Charon bundle (${AENEAS_TAG}) in ${AENEAS_HOME}"
if [ ! -x "${AENEAS_HOME}/aeneas" ] || [ ! -x "${AENEAS_HOME}/charon" ]; then
  PLATFORM="$(detect_platform)"
  TARBALL="${TMPDIR}/aeneas-${PLATFORM}-${AENEAS_TAG}.tar.gz"
  URL="https://github.com/AeneasVerif/aeneas/releases/download/${AENEAS_TAG}/aeneas-${PLATFORM}.tar.gz"
  echo "Downloading ${URL}..."
  curl -sSL "${URL}" -o "${TARBALL}"
  mkdir -p "${AENEAS_HOME}"
  tar -xzf "${TARBALL}" -C "${AENEAS_HOME}"
  rm -f "${TARBALL}"
fi

AENEAS_VER="$("${AENEAS_HOME}/aeneas" -version)"
CHARON_VER="$("${AENEAS_HOME}/charon" version)"
echo "Installed aeneas : ${AENEAS_VER} (expected tag: ${AENEAS_TAG}, commit: ${AENEAS_COMMIT})"
echo "Installed charon : ${CHARON_VER} (expected commit: ${CHARON_COMMIT})"
case "${CHARON_VER}" in
  *"${CHARON_COMMIT}"*) ;;
  *)
    echo "Warning: charon version '${CHARON_VER}' does not contain pinned commit ${CHARON_COMMIT}" >&2
    ;;
esac

echo "Toolchain setup complete."
