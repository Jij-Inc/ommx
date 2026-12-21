# `ommx-core`

Minimal-dependency, scalar-generic (`f64`, `f32`, `num::BigRational`) core of
OMMX's instance model and mathematical transformations, structured for direct
Rust → Lean 4 translation via [Charon](https://github.com/AeneasVerif/charon)
and [Aeneas](https://github.com/AeneasVerif/aeneas).

> [!NOTE]
> `ommx-core` is versioned independently as `0.x.y`. Its implementation is
> stable, but its public API is experimental and may change in any `0.x` minor
> release.

- **Trust boundary (what is proved and what is trusted):** see
  [lean/TRUST.md](lean/TRUST.md).
- **Lean directory layout (`Spec/` vs `Extracted/` vs `Proofs/`):** see
  [lean/README.md](lean/README.md).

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
