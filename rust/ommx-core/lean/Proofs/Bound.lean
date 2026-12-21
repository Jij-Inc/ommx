import Aeneas
import Extracted.Funs
import Spec.Definitions
import Proofs.ScalarRat
import OMMXProof.Domain

/-!
# AI-Maintained Proofs for Extracted `Bound` Operations (Connected to `OMMXProof.Bound`)
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec

/-- Refinement from a validated extracted `Bound ℚ` to `OMMXProof.Bound`. -/
def toOMMXBound (b : bound.Bound ℚ) (hb : ValidBound b) : OMMXProof.Bound :=
  match hl : b.lower, hu : b.upper with
  | none, none => .unbounded
  | some l, none => .lowerBounded l
  | none, some u => .upperBounded u
  | some l, some u => .finite l u (by simpa [ValidBound, hl, hu] using hb)

theorem boundHolds_iff_mem_toOMMXBound (b : bound.Bound ℚ) (hb : ValidBound b) (v : ℚ) :
    BoundHolds b v ↔ v ∈ toOMMXBound b hb := by
  cases b with | mk lo hi =>
  cases lo <;> cases hi <;> simp [BoundHolds, toOMMXBound]

/-- Exact equivalence between extracted `Bound::contains` (at `exactTol`) and `BoundHolds`. -/
theorem bound_contains_spec (b : bound.Bound ℚ) (v : ℚ) :
    ∃ res, bound.Bound.contains ratScalar b v exactTol = ok res ∧
      (res = true ↔ BoundHolds b v) := by
  unfold bound.Bound.contains
  cases b with | mk lo hi =>
  cases lo with
  | none =>
    cases hi with
    | none => exact ⟨true, by simp, by simp [BoundHolds]⟩
    | some u =>
      by_cases h : v ≤ u
      · exact ⟨true, by simp [h], by simp [BoundHolds, h]⟩
      · exact ⟨false, by simp [h], by simp [BoundHolds, h]⟩
  | some l =>
    cases hi with
    | none =>
      by_cases h : l ≤ v
      · exact ⟨true, by simp [h], by simp [BoundHolds, h]⟩
      · exact ⟨false, by simp [h], by simp [BoundHolds, h]⟩
    | some u =>
      by_cases hl : l ≤ v <;> by_cases hu : v ≤ u
      · exact ⟨true, by simp [hl, hu], by simp [BoundHolds, hl, hu]⟩
      · exact ⟨false, by simp [hl, hu], by simp [BoundHolds, hl, hu]⟩
      · exact ⟨false, by simp [hl, hu], by simp [BoundHolds, hl, hu]⟩
      · exact ⟨false, by simp [hl, hu], by simp [BoundHolds, hl, hu]⟩

/-- Extracted `Bound::add_ref` succeeds on valid rational bounds, preserves `ValidBound`,
and refines `OMMXProof.Bound.add` exactly. -/
theorem bound_add_ref_refines (b₁ b₂ : bound.Bound ℚ)
    (hb₁ : ValidBound b₁) (hb₂ : ValidBound b₂) :
    ∃ b', bound.Bound.add_ref ratScalar b₁ b₂ = ok (.Ok b') ∧
      ∃ hb' : ValidBound b',
        toOMMXBound b' hb' = (toOMMXBound b₁ hb₁).add (toOMMXBound b₂ hb₂) := by
  rcases b₁ with ⟨_ | l₁, _ | u₁⟩ <;> rcases b₂ with ⟨_ | l₂, _ | u₂⟩
  all_goals unfold bound.Bound.add_ref
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := some (u₁ + u₂) }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := some (u₁ + u₂) }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := some (l₁ + l₂), upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := some (l₁ + l₂), upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := none, upper := some (u₁ + u₂) }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · exact ⟨{ lower := some (l₁ + l₂), upper := none }, by simp, trivial,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩
  · have hle : l₁ + l₂ ≤ u₁ + u₂ := add_le_add hb₁ hb₂
    exact ⟨{ lower := some (l₁ + l₂), upper := some (u₁ + u₂) }, by simp [hle], hle,
      by simp [toOMMXBound, OMMXProof.Bound.add]⟩

/-- Soundness of extracted `Bound::add_ref`, proved directly via `OMMXProof.Bound.add_holds`. -/
theorem bound_add_ref_sound (b₁ b₂ : bound.Bound ℚ)
    (hb₁ : ValidBound b₁) (hb₂ : ValidBound b₂) :
    ∃ b', bound.Bound.add_ref ratScalar b₁ b₂ = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v₁ v₂, BoundHolds b₁ v₁ → BoundHolds b₂ v₂ → BoundHolds b' (v₁ + v₂) := by
  rcases bound_add_ref_refines b₁ b₂ hb₁ hb₂ with ⟨b', hok, hb', href⟩
  refine ⟨b', hok, hb', fun v₁ v₂ h₁ h₂ => ?_⟩
  rw [boundHolds_iff_mem_toOMMXBound b' hb', href]
  exact OMMXProof.Bound.add_holds
    ((boundHolds_iff_mem_toOMMXBound b₁ hb₁ v₁).mp h₁)
    ((boundHolds_iff_mem_toOMMXBound b₂ hb₂ v₂).mp h₂)

/-- Extracted `Bound::scale_ref` succeeds on any valid rational bound and scalar `s`,
preserves `ValidBound`, and refines `OMMXProof.Bound.scale` exactly. -/
theorem bound_scale_ref_refines (b : bound.Bound ℚ) (hb : ValidBound b) (s : ℚ) :
    ∃ b', bound.Bound.scale_ref ratScalar b s = ok (.Ok b') ∧
      ∃ hb' : ValidBound b',
        toOMMXBound b' hb' = (toOMMXBound b hb).scale s := by
  cases b with | mk lo hi =>
  unfold bound.Bound.scale_ref
  by_cases hzero : s = 0
  · subst hzero
    refine ⟨{ lower := some 0, upper := some 0 }, by simp, le_rfl, ?_⟩
    simp [toOMMXBound, OMMXProof.Bound.scale, OMMXProof.Bound.point]
  · by_cases hpos : 0 < s
    · cases lo with
      | none =>
        cases hi with
        | none =>
          exact ⟨{ lower := none, upper := none }, by simp [hzero], trivial,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
        | some u =>
          exact ⟨{ lower := none, upper := some (s * u) }, by simp [hzero, hpos], trivial,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
      | some l =>
        cases hi with
        | none =>
          exact ⟨{ lower := some (s * l), upper := none }, by simp [hzero, hpos], trivial,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
        | some u =>
          have hle : s * l ≤ s * u := mul_le_mul_of_nonneg_left hb (le_of_lt hpos)
          exact ⟨{ lower := some (s * l), upper := some (s * u) },
            by simp [hzero, hpos, hle], hle,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
    · have hnonpos : s ≤ 0 := le_of_not_gt hpos
      cases lo with
      | none =>
        cases hi with
        | none =>
          exact ⟨{ lower := none, upper := none }, by simp [hzero], trivial,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
        | some u =>
          exact ⟨{ lower := some (s * u), upper := none }, by simp [hzero, hpos], trivial,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
      | some l =>
        cases hi with
        | none =>
          exact ⟨{ lower := none, upper := some (s * l) }, by simp [hzero, hpos], trivial,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩
        | some u =>
          have hle : s * u ≤ s * l := mul_le_mul_of_nonpos_left hb hnonpos
          exact ⟨{ lower := some (s * u), upper := some (s * l) },
            by simp [hzero, hpos, hle], hle,
            by simp [toOMMXBound, OMMXProof.Bound.scale, hzero, hpos]⟩

/-- Soundness of extracted `Bound::scale_ref`, proved directly via `OMMXProof.Bound.scale_holds`. -/
theorem bound_scale_ref_sound (b : bound.Bound ℚ) (hb : ValidBound b) (s : ℚ) :
    ∃ b', bound.Bound.scale_ref ratScalar b s = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v, BoundHolds b v → BoundHolds b' (s * v) := by
  rcases bound_scale_ref_refines b hb s with ⟨b', hok, hb', href⟩
  refine ⟨b', hok, hb', fun v hv => ?_⟩
  rw [boundHolds_iff_mem_toOMMXBound b' hb', href]
  exact OMMXProof.Bound.scale_holds ((boundHolds_iff_mem_toOMMXBound b hb v).mp hv)

end OmmxCore.Proofs
