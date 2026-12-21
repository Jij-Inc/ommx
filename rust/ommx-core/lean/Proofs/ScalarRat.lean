import Aeneas
import Extracted.Funs
import Spec.Definitions

/-!
# AI-Maintained Simplification Lemmas for `ratScalar` and Exact `ℚ` Primitives
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec

theorem eq_ok_of_spec {α : Type} {m : Result α} {p : α → Prop}
    (h : WP.spec m p) : ∃ x, m = ok x ∧ p x := by
  cases m with
  | ret x => exact ⟨x, rfl, (WP.spec_ok x).mp h⟩
  | vis e k => exact False.elim ((WP.spec_vis e k).mp h)
  | div => exact False.elim (WP.spec_div.mp h)

theorem bind_eq_ok {α β : Type} {m : Result α} {f : α → Result β} {y : β}
    (h : (m >>= f) = ok y) : ∃ x, m = ok x ∧ f x = ok y := by
  cases m with
  | ret x => exact ⟨x, rfl, by simpa using h⟩
  | vis e k => simp [bind_tc_vis] at h
  | div => simp [bind_tc_div] at h

theorem ok_eq_ok_iff {α : Type} {a b : α} : (ok a = ok b) ↔ a = b :=
  ⟨fun h => Result.ok_injective h, congrArg ok⟩

@[simp] theorem ratClone_clone (q : ℚ) : ratClone.clone q = ok q := rfl

@[simp] theorem ratScalar_clone (q : ℚ) :
    ratScalar.corecloneCloneInst.clone q = ok q := rfl
@[simp] theorem ratScalar_zero : ratScalar.zero = ok 0 := rfl
@[simp] theorem ratScalar_one : ratScalar.one = ok 1 := rfl
@[simp] theorem ratScalar_is_zero (a : ℚ) :
    ratScalar.is_zero a = ok (decide (a = 0)) := rfl
@[simp] theorem ratScalar_is_finite (a : ℚ) :
    ratScalar.is_finite a = ok true := rfl
@[simp] theorem ratScalar_neg_ref (a : ℚ) :
    ratScalar.neg_ref a = ok (-a) := rfl
@[simp] theorem ratScalar_abs_ref (a : ℚ) :
    ratScalar.abs_ref a = ok |a| := rfl
@[simp] theorem ratScalar_add_ref (a b : ℚ) :
    ratScalar.add_ref a b = ok (a + b) := rfl
@[simp] theorem ratScalar_sub_ref (a b : ℚ) :
    ratScalar.sub_ref a b = ok (a - b) := rfl
@[simp] theorem ratScalar_mul_ref (a b : ℚ) :
    ratScalar.mul_ref a b = ok (a * b) := rfl
@[simp] theorem ratScalar_eq_ref (a b : ℚ) :
    ratScalar.eq_ref a b = ok (decide (a = b)) := rfl
@[simp] theorem ratScalar_le_ref (a b : ℚ) :
    ratScalar.le_ref a b = ok (decide (a ≤ b)) := rfl
@[simp] theorem ratScalar_lt_ref (a b : ℚ) :
    ratScalar.lt_ref a b = ok (decide (a < b)) := rfl
@[simp] theorem ratScalar_div_outward_upper (a b : ℚ) (fl : Bool) :
    ratScalar.div_outward_upper a b fl =
      ok (if 0 < b then some (if fl then ((⌊a / b⌋ : ℤ) : ℚ) else a / b) else none) := rfl
@[simp] theorem ratScalar_floor_ref (a : ℚ) :
    ratScalar.floor_ref a = ok (some ((⌊a⌋ : ℤ) : ℚ)) := rfl
@[simp] theorem ratScalar_product_le (a b rhs : ℚ) :
    ratScalar.product_le a b rhs = ok (decide (a * b ≤ rhs)) := rfl

@[simp] theorem variableID_raw_id (k : id.VariableID) :
    id.VariableID.Insts.Ommx_coreIdIdKey.raw_id k = ok k := rfl

@[simp] theorem variableID_from_raw (k : Std.U64) :
    id.VariableID.Insts.Ommx_coreIdIdKey.from_raw k = ok k := rfl

@[simp] theorem constraintID_raw_id (k : id.ConstraintID) :
    id.ConstraintID.Insts.Ommx_coreIdIdKey.raw_id k = ok k := rfl

@[simp] theorem constraintID_from_raw (k : Std.U64) :
    id.ConstraintID.Insts.Ommx_coreIdIdKey.from_raw k = ok k := rfl

@[simp] theorem indicatorConstraintID_raw_id (k : id.IndicatorConstraintID) :
    id.IndicatorConstraintID.Insts.Ommx_coreIdIdKey.raw_id k = ok k := rfl

@[simp] theorem indicatorConstraintID_from_raw (k : Std.U64) :
    id.IndicatorConstraintID.Insts.Ommx_coreIdIdKey.from_raw k = ok k := rfl

@[simp] theorem oneHotConstraintID_raw_id (k : id.OneHotConstraintID) :
    id.OneHotConstraintID.Insts.Ommx_coreIdIdKey.raw_id k = ok k := rfl

@[simp] theorem oneHotConstraintID_from_raw (k : Std.U64) :
    id.OneHotConstraintID.Insts.Ommx_coreIdIdKey.from_raw k = ok k := rfl

@[simp] theorem sos1ConstraintID_raw_id (k : id.Sos1ConstraintID) :
    id.Sos1ConstraintID.Insts.Ommx_coreIdIdKey.raw_id k = ok k := rfl

@[simp] theorem sos1ConstraintID_from_raw (k : Std.U64) :
    id.Sos1ConstraintID.Insts.Ommx_coreIdIdKey.from_raw k = ok k := rfl

@[simp] theorem sos1Constraint_clone_eq_ok (sos : sos1.Sos1Constraint) :
    sos1.Sos1Constraint.Insts.CoreCloneClone.clone sos = ok sos := by
  unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
    collections.OrderedSet.Insts.CoreCloneClone.clone
  simp

@[simp] theorem oneHotConstraint_clone_eq_ok (oh : one_hot.OneHotConstraint) :
    one_hot.OneHotConstraint.Insts.CoreCloneClone.clone oh = ok oh := by
  unfold one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
    collections.OrderedSet.Insts.CoreCloneClone.clone
  simp

@[simp] theorem plannedOneHot_clone_eq_ok (p : promotion.PlannedOneHot) :
    promotion.PlannedOneHot.Insts.CoreCloneClone.clone p = ok p := by
  unfold promotion.PlannedOneHot.Insts.CoreCloneClone.clone
  simp [id.ConstraintID.Insts.CoreCloneClone.clone,
    id.OneHotConstraintID.Insts.CoreCloneClone.clone]

@[simp] theorem approx_eq_exact (a b : ℚ) :
    tolerance.Tolerance.approx_eq ratScalar exactTol a b = ok (decide (a = b)) := by
  unfold tolerance.Tolerance.approx_eq
  simp [exactTol]
  by_cases h : a = b
  · subst h; simp
  · simp [h, sub_ne_zero.mpr h]

@[simp] theorem approx_le_exact (a b : ℚ) :
    tolerance.Tolerance.approx_le ratScalar exactTol a b = ok (decide (a ≤ b)) := by
  unfold tolerance.Tolerance.approx_le
  by_cases hlt : a < b
  · have hle : a ≤ b := le_of_lt hlt
    simp [hlt, hle]
  · simp [hlt]
    by_cases heq : a = b
    · subst heq; simp
    · have hnotle : ¬ a ≤ b := fun h => hlt (lt_of_le_of_ne h heq)
      simp [heq, hnotle]

@[simp] theorem coeff_value_rat (c : coefficient.Coefficient ℚ) :
    coefficient.Coefficient.value ratScalar c = ok c := rfl

@[simp] theorem coeff_into_inner_rat (c : coefficient.Coefficient ℚ) :
    coefficient.Coefficient.into_inner ratScalar c = ok c := rfl

@[simp] theorem coeff_neg_ref_rat (c : coefficient.Coefficient ℚ) :
    coefficient.Coefficient.neg_ref ratScalar c = ok (-c) := by
  unfold coefficient.Coefficient.neg_ref
  simp

@[simp] theorem coeff_clone_rat (c : coefficient.Coefficient ℚ) :
    coefficient.Coefficient.Insts.CoreCloneClone.clone ratClone c = ok c := by
  unfold coefficient.Coefficient.Insts.CoreCloneClone.clone
  simp

@[simp] theorem coeff_try_new_rat (v : ℚ) :
    coefficient.Coefficient.try_new ratScalar v =
      if v = 0 then ok (.Err .Zero) else ok (.Ok v) := by
  unfold coefficient.Coefficient.try_new
  by_cases h : v = 0 <;> simp [h]

@[simp] theorem coeff_add_ref_rat (a b : coefficient.Coefficient ℚ) :
    coefficient.Coefficient.add_ref ratScalar a b =
      if a + b = 0 then ok (.Ok none) else ok (.Ok (some (a + b))) := by
  unfold coefficient.Coefficient.add_ref coefficient.Coefficient.classify
  by_cases h : a + b = 0 <;> simp [h]

@[simp] theorem bound_new_rat (lo hi : Option ℚ) :
    bound.Bound.new ratScalar lo hi =
      match lo, hi with
      | some l, some u =>
          if l ≤ u then ok (.Ok { lower := some l, upper := some u })
          else ok (.Err .UpperSmallerThanLower)
      | _, _ => ok (.Ok { lower := lo, upper := hi }) := by
  unfold bound.Bound.new
  cases lo <;> cases hi <;> simp

@[simp] theorem bound_point_rat (v : ℚ) :
    bound.Bound.point ratScalar v = ok (.Ok { lower := some v, upper := some v }) := by
  unfold bound.Bound.point
  simp

@[simp] theorem bound_zero_rat :
    bound.Bound.zero ratScalar = ok { lower := some 0, upper := some 0 } := by
  unfold bound.Bound.zero
  simp

@[simp] theorem bound_unbounded_rat :
    bound.Bound.unbounded ratScalar = ok { lower := none, upper := none } := rfl

end OmmxCore.Proofs
