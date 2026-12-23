# Verification boundary

[`Spec/Theorems.lean`](Spec/Theorems.lean) states exact rational contracts for
`build_one_hot_promotion_candidate` and `build_sos1_candidate`, the Rust
validators called by `ommx`. A successful return establishes:

- OneHot: instance feasibility implies the special constraint; conversely,
  the special constraint and variable domains imply the source equality.
- SOS1: source feasibility implies the special constraint and tightened bounds;
  conversely, the special constraint, domains, tightened bounds, and canonical
  fresh-selector values imply every replaced row. Fresh selectors are absent
  from the objective and other active rows.

The view must satisfy `ViewConsistent`. OneHot additionally assumes
`WellFormed`; SOS1 allows a host feasible set refining the affine instance and
requires the host's exact finite-domain clipping contract. Theorems condition
on the extracted function returning successfully; they do not establish
panic-freedom.

## Trusted components

| Component | Assumption and check |
| --- | --- |
| Lean 4 kernel | Soundness with `propext`, `Classical.choice`, and `Quot.sound`. `Proofs/Trust.lean` rejects other theorem axioms and project-defined axioms; `leanchecker` replays the libraries. |
| Charon and Aeneas | Rust-to-Lean translation preserves semantics. Versions and binary digests are pinned in `../Taskfile.yml`; extraction drift is checked locally and in CI. |
| Primitive and collection models | `Aeneas.Std` models Rust primitives. `Spec/BTreeModel.lean` and the handwritten `Extracted/{TypesExternal,FunsExternal}.lean` model the opaque `collections` wrapper. These files are reviewed separately from generated output; Rust property tests compare the wrapper with standard collections. |
| Specification | `Spec/Definitions.lean` and `Spec/Theorems.lean` express the intended semantics. The audit checks import isolation, theorem names, and axioms, not whether statements capture the intended contract. |

## Outside the proofs

- `ommx` uses `f64`, while the theorems instantiate the same generic code with
  exact rationals. Rounding, overflow, tolerance, FMA-based residual checks in
  `float_impl.rs`, and `BigRational` bindings are tested, not proved.
- `rust/ommx/src/instance/promotion_view.rs` converts rows and domains, clips
  finite-domain values, and answers selector-use queries from #1476's
  requested-selector index. Its satisfaction of `ViewConsistent` is trusted.
- Batch conflict reconciliation, ID allocation, bound intersection, source-row
  deactivation, metadata, and selector dependency insertion remain in `ommx`.
  Post-commit feasible-region and objective preservation are not proved here.
- The `promote_*_allowing_fixed_variables` reduction, implied-value application,
  typed infeasibility reports, propagation traces, and partial-evaluation
  propagation remain entirely in `ommx`. Their behavior is covered by the target
  branch's unchanged tests, not by these Lean theorems.

The obsolete core reification, propagation, batch execution, and indicator
lowering implementations and their proofs have been removed.
