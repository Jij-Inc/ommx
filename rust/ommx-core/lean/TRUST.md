# Trusted Computing Base (`ommx-core` Lean Verification)

For the theorems in [`Spec/Theorems.lean`](Spec/Theorems.lean) to mean what
they say about the Rust code in `rust/ommx-core`, a reader must trust the five
items below. Everything else — in particular every tactic script and helper
lemma under [`Proofs/`](Proofs/) — is machine-checked by the Lean 4 kernel and
does **not** need to be trusted.

| # | Trusted Component | What Is Assumed | What Checks / Mitigates It |
| --- | --- | --- | --- |
| 1 | **Lean 4 kernel & standard axioms** | The Lean `v4.31.0` kernel is sound with `propext`, `Classical.choice`, and `Quot.sound`. | [`Proofs/Trust.lean`](Proofs/Trust.lean) (`#audit_ommx_core_trust`) rejects `sorryAx`, `Lean.ofReduceBool`, and any custom `axiom` in `Extracted.*`, `Spec.*`, or `Proofs.*`; CI replays all `.olean` files with `leanchecker`. |
| 2 | **Charon (`0.1.281`) & Aeneas (`nightly-2026.10.12-d119a47`)** | Charon's Rust MIR → LLBC front-end and Aeneas's LLBC → Lean 4 translation preserve Rust semantics for the extracted subset. | Binaries are pinned by release tag and SHA256 digest in [`../Taskfile.yml`](../Taskfile.yml); CI runs `task core:extract` and fails on any diff or untracked file in [`Extracted/`](Extracted/). |
| 3 | **`Aeneas.Std` & any opaque stdlib models** | `Aeneas.Std` accurately models Rust primitives (`U64`, `Usize`, `Vec`, `Slice`, `Option`, `Result`), and any future opaque stdlib wrappers (e.g. `BTreeMap`/`BTreeSet`) accurately match their Lean model. | Currently **zero** custom external stubs exist (`Extracted/` is 100% self-contained). Any opaque stdlib models added later are kept `axiom`-free in human-reviewed `Spec/`, documented here, and differential-proptested against `std` in Rust. |
| 4 | **Human-reviewed `Spec/`** | [`Spec/Definitions.lean`](Spec/Definitions.lean) and [`Spec/Theorems.lean`](Spec/Theorems.lean) accurately express the intended optimization semantics (`BoundHolds`, `DomainHolds?`, `Feasible`, `ObjectiveValue`, `WellFormed`). | `Spec/` is kept small, tactic-free, and written directly in extracted Rust vocabulary for line-by-line human review. [`Proofs/Trust.lean`](Proofs/Trust.lean) machine-checks that `Spec.Definitions` does not transitively import `Proofs.*` or `OMMXProof.*`. |
| 5 | **Feature & numeric boundary (`--no-default-features` vs. `f64` / `BigRational`)** | The generic functions compiled into production `ommx-core` match those extracted under `--no-default-features`, and exact-rational (`ℚ`, `atol = 0`) theorems inform finite-precision execution. | Lean theorems prove **exact rational semantics (`ℚ`, `exactTol = 0`) only**. IEEE-754 rounding, `f64` overflow paths, `atol > 0` tolerance rules in `float_impl.rs`, and `num::BigRational` plumbing in `rational_impl.rs` are **not** proven in Lean; they are validated by Rust unit and `proptest` suites (`cargo test -p ommx-core`). |
