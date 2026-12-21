import Spec.Definitions
import Proofs.Bound
import Proofs.Linear
import Proofs.IndicatorBigM

/-!
# Human-Reviewed Specification Theorems for `ommx-core`

This file is part of the **Human-Reviewed** area (`Spec/`). Every theorem is
stated explicitly in terms of the Aeneas-extracted `OmmxCore` functions and
`Spec.Definitions`, with zero tactics; every proof delegates in one line to
the AI-maintained `Proofs/` library.
-/

namespace OmmxCore.Spec

open Aeneas Aeneas.Std Result

/-! ## Extracted `Bound` operations -/

/-- Extracted `Bound::contains` (at exact zero tolerance) decides `BoundHolds`. -/
theorem bound_contains_correct (b : OmmxCore.bound.Bound ℚ) (v : ℚ) :
    ∃ res, OmmxCore.bound.Bound.contains ratScalar b v exactTol = ok res ∧
      (res = true ↔ BoundHolds b v) :=
  OmmxCore.Proofs.bound_contains_spec b v

/-- Extracted `Bound::add_ref` succeeds on valid rational bounds, preserves
`ValidBound`, and soundly bounds sums. -/
theorem bound_add_ref_sound (b₁ b₂ : OmmxCore.bound.Bound ℚ)
    (hb₁ : ValidBound b₁) (hb₂ : ValidBound b₂) :
    ∃ b', OmmxCore.bound.Bound.add_ref ratScalar b₁ b₂ = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v₁ v₂, BoundHolds b₁ v₁ → BoundHolds b₂ v₂ → BoundHolds b' (v₁ + v₂) :=
  OmmxCore.Proofs.bound_add_ref_sound b₁ b₂ hb₁ hb₂

/-- Extracted `Bound::scale_ref` succeeds on any valid rational bound and scalar,
preserves `ValidBound`, and soundly bounds scaled values. -/
theorem bound_scale_ref_sound (b : OmmxCore.bound.Bound ℚ)
    (hb : ValidBound b) (s : ℚ) :
    ∃ b', OmmxCore.bound.Bound.scale_ref ratScalar b s = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v, BoundHolds b v → BoundHolds b' (s * v) :=
  OmmxCore.Proofs.bound_scale_ref_sound b hb s

/-! ## Extracted `Linear` evaluation and bound propagation -/

/-- Extracted `Linear::evaluate` agrees exactly with `evalLinear` whenever
`state` provides the assignment `x` for every variable in `f.terms`. -/
theorem linear_evaluate_correct (f : OmmxCore.linear.Linear ℚ)
    (state : OmmxCore.collections.SortedVecMap OmmxCore.id.VariableID ℚ)
    (hstate : SortedKeys state) (x : Assignment)
    (hdom : ∀ p ∈ f.terms.entries.val, (p.1, x p.1) ∈ state.entries.val) :
    OmmxCore.linear.Linear.evaluate ratScalar f state = ok (.Ok (evalLinear f x)) :=
  OmmxCore.Proofs.linear_evaluate_spec f state hstate x hdom

/-- Extracted `Linear::evaluate_bound` succeeds on valid rational variable
bounds, produces a `ValidBound`, and soundly bounds `evalLinear f x` for every
assignment within those variable bounds. -/
theorem linear_evaluate_bound_sound (f : OmmxCore.linear.Linear ℚ)
    (vars : OmmxCore.collections.SortedVecMap OmmxCore.id.VariableID
      (OmmxCore.decision_variable.DecisionVariable ℚ))
    (hsorted : SortedKeys vars)
    (hvalid : ∀ p ∈ vars.entries.val, ValidBound p.2.bound) :
    ∃ fbound, OmmxCore.linear.Linear.evaluate_bound ratScalar f vars = ok (.Ok fbound) ∧
      ValidBound fbound ∧
      ∀ x : Assignment,
        (∀ p ∈ vars.entries.val, BoundHolds p.2.bound (x p.1)) →
        BoundHolds fbound (evalLinear f x) :=
  OmmxCore.Proofs.linear_evaluate_bound_sound f vars hsorted hvalid

/-! ## Extracted Indicator Big-M lowering -/

/-- Error-atomicity: whenever extracted `Instance::convert_indicator_to_constraint`
returns an error on a `WellFormed` instance, the returned instance is unchanged. -/
theorem convert_indicator_error_atomic
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {err : OmmxCore.instance.IndicatorConversionError}
    (h : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Err err, inst_after)) :
    inst_after = inst :=
  OmmxCore.Proofs.convert_indicator_error_atomic hwf h

/-- Explicit rejection of unsupported domains: if a `WellFormed` instance has an
active indicator whose body references a `SemiContinuous` or `SemiInteger`
variable, `convert_indicator_to_constraint` rejects it with
`UnsupportedVariableKind` and leaves the instance unchanged. -/
theorem convert_indicator_rejects_semi_kind
    {inst : OmmxCore.instance.Instance ℚ} (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {ic : OmmxCore.indicator.IndicatorConstraint ℚ}
    (hic : (indicator_id, ic) ∈ inst.indicator_constraints.entries.val)
    {vid : OmmxCore.id.VariableID} {coeff : OmmxCore.coefficient.Coefficient ℚ}
    {dv : OmmxCore.decision_variable.DecisionVariable ℚ}
    (hterm : (vid, coeff) ∈ ic.function.terms.entries.val)
    (hdv : (vid, dv) ∈ inst.decision_variables.entries.val)
    (hsemi : dv.kind = .SemiContinuous ∨ dv.kind = .SemiInteger) :
    ∃ vid' k, (k = .SemiContinuous ∨ k = .SemiInteger) ∧
      OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
        ok (.Err (.UnsupportedVariableKind vid' k), inst) :=
  OmmxCore.Proofs.convert_indicator_rejects_semi_kind hwf hic hterm hdv hsemi

/-- Main soundness theorem: on any `WellFormed` rational instance with
`SupportedDomains`, a successful `Instance::convert_indicator_to_constraint`
preserves optimization sense, every objective value, and the exact feasible set. -/
theorem convert_indicator_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (hsupp : SupportedDomains inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {removed : OmmxCore.indicator.IndicatorConstraint ℚ}
    {new_ids : alloc.vec.Vec OmmxCore.id.ConstraintID}
    (hconv : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Ok (removed, new_ids), inst_after)) :
    inst_after.sense = inst.sense ∧
      (∀ x : Assignment, ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
      (∀ x : Assignment, Feasible inst_after x ↔ Feasible inst x) :=
  OmmxCore.Proofs.convert_indicator_sound hwf hsupp hconv

end OmmxCore.Spec
