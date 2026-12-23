# `ommx-core`

Scalar-generic validators for native OneHot and SOS1 Big-M promotion in an
instance. `ommx` calls these validators through a read-only `PromotionView`;
its batch planning and application code remain in `ommx`.

Charon and Aeneas translate the validators to Lean 4. The retained theorems
prove exact rational candidate semantics: OneHot satisfaction and reconstruction of its source equality, and SOS1
satisfaction, implied bounds, and source-row reconstruction with canonical
fresh selectors. They do not prove floating-point execution,
fixed-variable reduction, propagation, or host mutation. See
[lean/TRUST.md](lean/TRUST.md) for the assumptions and
[lean/README.md](lean/README.md) for the proof layout.

`Instance` is an affine instance used to state and test the contracts. The
host adapter reads `ommx::Instance` directly; it does not copy it into this type.
The crate is versioned independently at `0.x.y`; its public API is experimental.

## Cargo Features

| Feature | Default | Purpose |
| --- | --- | --- |
| `std-fmt` | yes | `Debug`, `Display`, `Ord`/`Hash` on IDs, `std::error::Error` |
| `f64` | yes | `Scalar` implementation for `f64` |
| `f32` | yes | `Scalar` implementation for `f32` |
| `rational` | yes | `Scalar` implementation for `num::BigRational` (optional `num`) |

```bash
cargo test -p ommx-core                         # Rust tests (f64, f32, BigRational)
cargo check -p ommx-core --no-default-features  # Pure extractable core (0 external deps)
```

## Verification Workflow (Local and CI)

Both local verification and [`.github/workflows/ommx-core.yml`](../../.github/workflows/ommx-core.yml)
use the same [`Taskfile.yml`](Taskfile.yml) (`task core:*` from the repo root),
pinned to Lean `v4.31.0`, Rust `nightly-2026-09-17`, and Aeneas
`nightly-2026.10.12-d119a47` (bundling Charon `0.1.281`):

```bash
# One-time setup (assumes rustup, elan, and task are installed)
rustup toolchain install nightly-2026-09-17 --profile minimal -c rustc-dev -c llvm-tools -c rust-src
task core:install-aeneas

# After editing rust/ommx-core/src/**
task core:extract   # Regenerate rust/ommx-core/lean/Extracted/*.lean
task core:replay    # Replay Extracted, Spec, and Proofs with LEAN_NUM_THREADS=1 leanchecker
task core:check     # Verify zero extraction diff + lake build --wfail + trust audit + leanchecker replay
```

## Aeneas Subset Rules

1. Keep `f64`, `f32`, `num::BigRational`, and `std::fmt` behind Cargo features
   so `--no-default-features` stays pure.
2. Do not put associated types on `Scalar` (triggers Aeneas `d119a47` loop
   codegen bugs); pass `Tolerance<N>` as a generic struct.
3. Under `-loops-to-rec`, keep one tail `while` loop per helper function.
4. Avoid naming parameters identically to crate modules (`id`, `bound`,
   `linear`), which shadow Aeneas's module-qualified Lean names.
5. Keep `std::collections::{BTreeMap, BTreeSet}` behind the opaque
   `ommx_core::collections` module, and factor `&OrderedMap` lookups before
   `&mut OrderedMap` mutations into read-only helpers to avoid borrow-join
   reborrow issues in Aeneas.
