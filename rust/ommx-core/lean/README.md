# `ommx-core` Lean Verification Project

This Lean 4 (`v4.31.0`) project states and proves mathematical correctness
properties directly about the Rust functions extracted from `rust/ommx-core`
via Charon + Aeneas, linking against the existing exact-rational reference
formalization in [`/lean`](../../../lean/README.md) (`OMMXProof`).

## Strict Three-Area Directory Separation

| Directory | Lake Lib | Ownership | What Lives Here |
| --- | --- | --- | --- |
| `Spec/` | `Spec` | **Human-Reviewed** | Exact `ℚ` `Scalar` instance, minimal problem denotation (`Feasible`, `ObjectiveValue`) stated directly in the extracted `OmmxCore` vocabulary, and the target soundness theorem statements. Kept small, readable, and tactic-free so humans can review every line. |
| `Extracted/` | `Extracted` | **Auto-Generated (Do Not Edit)** | `Types.lean` and `Funs.lean` generated verbatim from `rust/ommx-core` by `../scripts/extract-lean.sh`. Never hand-edited. |
| `Proofs/` | `Proofs` | **AI-Maintained** | Intermediate definitions, `SortedVecMap` / loop invariants, tactic proof scripts, internal refinement bridge to `OMMXProof`, and axiom-audit checks (`Trust.lean`). Humans are not expected to review these line by line. |

### Trust Boundary

- `Spec/Definitions.lean` depends **only** on `Aeneas`, `Extracted.{Types,Funs}`,
  and `Mathlib.Algebra.Order.Ring.Rat` (never on `Proofs.*` or `OMMXProof.*`
  index-packing bridges; enforced at elaboration time by `Proofs/Trust.lean`).
- Target theorem statements in `Spec/` are stated solely over the Aeneas-extracted
  Rust functions and `Spec/Definitions.lean`, delegating their proofs to `Proofs/`.
- No `native_decide` or custom axioms are permitted in `Spec/` or `Proofs/`.

## Building

From `rust/ommx-core/lean/`:

```bash
lake exe cache get
lake build --wfail
```

To regenerate `Extracted/` after editing `rust/ommx-core/src/`:

```bash
../scripts/extract-lean.sh
```
