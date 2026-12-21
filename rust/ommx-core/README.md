# `ommx-core` (Experimental Formalization-Ready Core)

`ommx-core` is an experimental, minimal-dependency extraction of OMMX's
instance data model and mathematical transformations, generic over the scalar
number type (`f64`, `f32`, and exact `num::BigRational`) and structured so
[Charon](https://github.com/AeneasVerif/charon) +
[Aeneas](https://github.com/AeneasVerif/aeneas) can translate the pure core
directly into Lean 4.

The production `ommx` crate and Python SDK are intentionally untouched; they
continue to use `f64` and retain modeling metadata (names, labels, provenance)
and inactive constraint archives outside this core.

## Cargo Features

| Feature | Default | Purpose |
| --- | --- | --- |
| `std-fmt` | yes | `Debug`, `Display`, `PartialOrd`/`Ord`/`Hash` on IDs, and `std::error::Error` impls |
| `f64` | yes | `Scalar` implementation for `f64` |
| `f32` | yes | `Scalar` implementation for `f32` |
| `rational` | yes | `Scalar` implementation for `num::BigRational` (optional `num` dep) |

- **Normal Rust build & tests** (exercises `f64`, `f32`, and `num::BigRational`):
  ```bash
  cargo test -p ommx-core
  ```
- **Pure Aeneas-extractable core check** (zero external dependencies):
  ```bash
  cargo check -p ommx-core --no-default-features
  ```

## Pinned Verification Toolchain

All versions are pinned to match `/lean/lean-toolchain` (`OMMXProof`) so the
extracted Rust functions and `OMMXProof` build in a single Lean project:

| Tool | Pinned Version / Commit |
| --- | --- |
| Lean 4 & Mathlib | `leanprover/lean4:v4.31.0` / Mathlib `v4.31.0` |
| Aeneas | release `nightly-2026.10.12-d119a47` (`d119a474f852781f8ae88a85424f2f8ba8407b82`) |
| Charon | `0.1.281` (`798016509139eb51f0d764645f76d068d34ba5f6`, bundled in the Aeneas release tarball) |
| Rust nightly (for `charon-driver`) | `nightly-2026-09-17` with `rustc-dev`, `llvm-tools`, `rust-src` |

Prebuilt Aeneas + Charon tarballs are published for `linux-aarch64`,
`linux-x86_64`, and `macos-aarch64` (no OCaml/opam build required).

## Reproducible Setup & Regeneration

Run all commands from the repository root (set `TMPDIR=$HOME/.cache/tmp` if
`/tmp` is restricted):

1. **Install the pinned toolchain** (`elan`, Rust `nightly-2026-09-17`, and
   bundled `aeneas`/`charon` into `${AENEAS_HOME:-$HOME/.cache/aeneas-v4.31.0}`):
   ```bash
   ./rust/ommx-core/scripts/setup-toolchain.sh
   ```

2. **Regenerate the Lean extraction** (`rust/ommx-core/lean/Extracted/{Types,Funs}.lean`):
   ```bash
   ./rust/ommx-core/scripts/extract-lean.sh
   ```

3. **Fetch Mathlib cache and build the Lean project**:
   ```bash
   cd rust/ommx-core/lean
   lake exe cache get
   lake build --wfail
   ```

See [lean/README.md](lean/README.md) for the strict separation between
human-reviewed specifications (`Spec/`), generated code (`Extracted/`), and
AI-maintained proofs (`Proofs/`).

## Aeneas-Friendly Rust Rules for `ommx-core`

To keep `extract-lean.sh` producing zero errors, zero `sorry`s, and zero
external stubs (`FunsExternal_Template.lean`):

1. **No floats or external crates under `--no-default-features`:** Keep `f64`,
   `f32`, `num::BigRational`, and `std::fmt` behind Cargo features.
2. **No associated types on `Scalar`:** Aeneas `d119a47` has codegen bugs with
   associated types on traits used in loops; pass `Tolerance<N>` as a plain
   generic struct instead.
3. **No `BTreeMap`/`HashMap`:** Use `SortedVecMap<K, V>` and `SortedVecSet<K>`
   keyed by `IdKey::raw_id() -> u64`.
4. **One tail `while` loop per helper function:** Under `-loops-to-rec`, factor
   sequential loops or loops with early `return`/`?` followed by trailing code
   into standalone single-loop helpers.
5. **Avoid unmodeled `std` helpers in `--no-default-features`:** Use explicit
   `match` instead of `Option::as_ref`/`Option::clone`/closures, `v.len() == 0`
   instead of `Vec::is_empty()`, and avoid joining parameter borrows with local
   borrows across `match` arms.
6. **Do not name function parameters identically to crate modules:** Aeneas
   emits module-qualified Lean names (`id.ConstraintID`, `bound.Bound`,
   `linear.Linear`), which a same-named local parameter (`id`, `bound`,
   `linear`) shadows in Lean 4.
