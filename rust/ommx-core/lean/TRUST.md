# Trusted Computing Base (`ommx-core` Lean Verification)

For the theorems in [`Spec/Theorems.lean`](Spec/Theorems.lean) to mean what
they say about the Rust code in `rust/ommx-core`, a reader must trust the six
items below. Everything else — in particular every tactic script and helper
lemma under [`Proofs/`](Proofs/) — is machine-checked by the Lean 4 kernel and
does **not** need to be trusted.

| # | Trusted Component | What Is Assumed | What Checks / Mitigates It |
| --- | --- | --- | --- |
| 1 | **Lean 4 kernel & standard axioms** | The Lean `v4.31.0` kernel is sound with `propext`, `Classical.choice`, and `Quot.sound`. | [`Proofs/Trust.lean`](Proofs/Trust.lean) (`#audit_ommx_core_trust`) rejects `sorryAx`, `Lean.ofReduceBool`, and any custom `axiom` in `Extracted.*`, `Spec.*`, or `Proofs.*`; both `task core:check` and CI replay `Extracted`, `Spec`, and `Proofs` sequentially via `task core:replay` (`LEAN_NUM_THREADS=1 lake env leanchecker <lib>`). |
| 2 | **Charon (`0.1.281`) & Aeneas (`nightly-2026.10.12-d119a47`)** | Charon's Rust MIR → LLBC front-end and Aeneas's LLBC → Lean 4 translation preserve Rust semantics for the extracted subset. | Binaries are pinned by release tag and SHA256 digest in [`../Taskfile.yml`](../Taskfile.yml); CI runs `task core:extract` and fails on any diff or untracked file in [`Extracted/`](Extracted/). |
| 3 | **`Aeneas.Std` & `ommx_core::collections` (`BTreeMap`/`BTreeSet`) model** | `Aeneas.Std` accurately models Rust primitives (`U64`, `Usize`, `Vec`, `Slice`, `Option`, `Result`), and the thin `std::collections::{BTreeMap, BTreeSet}` wrapper in [`../src/collections.rs`](../src/collections.rs) matches the sorted-list model in [`Spec/BTreeModel.lean`](Spec/BTreeModel.lean) / [`Extracted/{TypesExternal,FunsExternal}.lean`](Extracted/FunsExternal.lean). | The Lean model is **100% `axiom`-free** and computable (verified by `Proofs/Trust.lean` and `-all-computable`); [`Spec/BTreeModel.lean`](Spec/BTreeModel.lean) is human-reviewed and tactic-free; Rust differential `proptest` suites (`ordered_map_matches_btreemap`, `ordered_set_matches_btreeset`) validate `OrderedMap`/`OrderedSet` against `std::collections::{BTreeMap, BTreeSet}`. |
| 4 | **Human-reviewed `Spec/`** | [`Spec/BTreeModel.lean`](Spec/BTreeModel.lean), [`Spec/Definitions.lean`](Spec/Definitions.lean), and [`Spec/Theorems.lean`](Spec/Theorems.lean) accurately express the intended collection and optimization semantics (`BoundHolds`, `DomainHolds`, `FullFeasible`, `ObjectiveValue`, `CoreTransform`, `ViewConsistent`, `WellFormed`). | `Spec/` is kept small, tactic-free, and written directly in extracted Rust vocabulary for line-by-line human review. [`Proofs/Trust.lean`](Proofs/Trust.lean) machine-checks that `Spec.Definitions` (and hence `Spec.BTreeModel`) does not transitively import `Proofs.*` or `OMMXProof.*`. Note on **panic-freedom**: the Lean theorems condition on the extracted function returning `Result.ok` (no Aeneas `fail`/panic). Panic-freedom is **not** proven in Lean; a runtime panic is an operational failure (abort/unwind), not a soundness or infeasibility-honesty violation. |
| 5 | **Feature & numeric boundary (`--no-default-features` vs. `f64` / `BigRational`)** | The generic functions compiled into `ommx-core` match those extracted under `--no-default-features`, and exact-rational (`ℚ`, `atol = 0`) theorems inform finite-precision execution. | Lean theorems prove **exact rational semantics (`ℚ`, `exactTol = 0`) only**, whereas `ommx` instantiates `PromotionView<f64>` with `eps > 0` (`eps = 0.5` when `ATol` is `+inf` or `≥ 0.5`). IEEE-754 rounding, `f64` overflow paths, `atol > 0` tolerance rules, the **IEEE-754 FMA residual fast paths in `rust/ommx-core/src/float_impl.rs` (`Scalar::{div_outward_upper, product_le}` for `f64`)**, and `num::BigRational` plumbing in `rational_impl.rs` are **not** proven in Lean. The `f64` FMA fast paths rely on correctly rounded `f64::mul_add` (`fma`), which Rust guarantees even on targets without hardware FMA (only slower), and are validated only by the differential `proptest` against `BigRational` and the extreme-value/subnormal/1-ULP test matrix (`cargo test -p ommx-core`). |
| 6 | **`ommx` host execution boundary** | The host commit and propagation in `ommx` are **trusted, not proved**. | See [Host Execution Boundary in `ommx`](#host-execution-boundary-in-ommx-item-6) below. |

## Host Execution Boundary in `ommx` (Item #6)

Lean proves the extracted `ommx-core` planners, single-constraint propagation,
and determined-status queries at exact `ℚ` (`exactTol = 0`). The host commit
and propagation steps in `rust/ommx` are **trusted, not proved**.

- **Called from `ommx-core` by `ommx`:**
  - `plan_reify_and_promote_one_hot`, `plan_reify_and_promote_sos1_big_m`
  - `plan_promote_one_hot`, `plan_promote_sos1_big_m`
  - `OneHotConstraint::propagate`, `Sos1Constraint::propagate`
  - `is_one_hot_determined`, `is_sos1_determined`
- **Not called by `ommx`:**
  - `ommx_core::Instance::{reify_and_promote_one_hot, reify_and_promote_sos1_big_m, apply_derived_fixes}` are proved standalone as reference implementations over `ommx_core::Instance ℚ`.
- **Trusted (unproved) host code in `ommx`:**
  - `rust/ommx/src/instance/promotion_view.rs`: `OmmxPromotionView` queries and conversions — notably `OmmxPromotionView::selector_used_outside` is feasibility-relevant trusted logic backed by `DecisionVariableUsage`.
  - `commit_core_one_hot_promotions` and `commit_core_sos1_promotions`: move relaxed rows to inactive with metadata, tighten bounds, and insert active special constraints and `abs(signum(member))` dependencies.
  - `ommx::Instance::apply_derived_fixes` and `partial_evaluate_in_place` in `rust/ommx/src/instance/evaluate.rs` (~4,200 lines): fixed-point propagation loop, `IndicatorConstraint` propagation, `invalid_propagated_value`, and the H1 inactive-row tiny-coefficient guard.
  - Thin `Propagate` wrappers in `one_hot_constraint/evaluate.rs` and `sos1_constraint/evaluate.rs`.
- **What is proved vs. what is trusted:**
  - `plan_reify_one_hot_view_sound` and `plan_reify_sos1_view_sound` in [`Spec/Theorems.lean`](Spec/Theorems.lean) prove planner-level `.Err` and per-request `.Infeasible` honesty, `derived_fixes`, `tightened_bounds`, and row-equivalence clauses for any `ViewConsistent` view and any `HostFeasible` refined by `inst`. `one_hot_propagate_sound`, `sos1_propagate_sound`, `is_one_hot_determined_sound`, and `is_sos1_determined_sound` prove the single-step propagation and determined queries.
  - `ommx`'s post-call feasible region, objective preservation after commit, and outer propagation `InfeasibleDetected` certificate depend on trusting `OmmxPromotionView`, `commit_core_*_promotions`, and `ommx::Instance::apply_derived_fixes` (`evaluate.rs`).
  - Two `ommx`-only boundaries lie outside the `ommx-core` Lean model: (i) the H1 inactive-row tiny-coefficient guard is only needed because `ommx` runs at `atol > 0` (at exact `ℚ`, `exactTol = 0`, every stored non-zero `Coefficient` satisfies `|a| > 0`); and (ii) `ommx-core` models only `DependencyExpr::NonzeroIndicator(member)` dependencies (bipartite depth-1), whereas `ommx` permits arbitrary `ommx::Function` dependency RHSs, named functions, and inactive checks that can observe reconstructed fresh selectors (`abs(signum(member))`).
  - Differential `proptest`s (`ommx::Instance` vs. `ommx_core::Instance<f64>`) and the 38,636-case comparison harness validate the host boundary empirically.
