import Spec.Theorems
import Proofs.Transform
import Proofs.WellFormed

/-!
# Kernel-Checked Non-Vacuity Witnesses for `Spec.Theorems`

Demonstrates by pure Lean kernel proof (zero `native_decide`, zero `#eval`,
zero `sorryAx`) that the hypotheses of the main specification theorems are
jointly satisfiable on concrete instances and produce non-trivial results:

1. **Example 1 (`ex1_*`)**: Concrete One-Hot instance with `WellFormed`,
   non-empty feasible region, `reify_and_promote_one_hot` returning `.Promoted`,
   and sequential chaining via `reify_promote_one_hot_preserves_wellFormed`
   (resolving L6).
2. **Example 2 (`ex2_*`)**: Concrete SOS1 `FreshIfIsolated` instance containing
   a bystander `SemiContinuous` variable in `[2, 5]`, with `WellFormed`,
   non-empty feasible region (witnessing both `v9 = 0` and `v9 = 3`), and
   `reify_and_promote_sos1_big_m` returning `.Promoted` (resolving H2).
3. **Example 3 (`ex3_*`)**: Concrete `PromotionView` over an instance with a
   bystander `Integer` variable reported as dependent (`is_dependent = ok true`)
   outside `inst.dependencies`, satisfying `ViewConsistent` and instantiating
   `plan_reify_sos1_view_sound` (resolving M3).
4. **Example 4 (`ex4_*`)**: Concrete instantiation of
   `coreTransform_to_ommxProof_transform` onto `OMMXProof.Instance 2` via
   ordinary coordinate packing `fun x i => x (ids i)` (resolving M5).
5. **Example 5 (`ex5_*`)**: Concrete One-Hot instance with **non-empty
   `fixed_values`** (`v0 = 1`), where `reify_and_promote_one_hot` derives
   `v1 = 0`, updates `fixed_values` to `[(0, 1), (1, 0)]`, returns
   `.Determined`, preserves `WellFormed`, and instantiates
   `plan_reify_one_hot_view_sound` with a strictly stronger `HostFeasible`
   predicate (`hrelax` non-trivial).
6. **Example 6 (`ex6_*`)**: Concrete One-Hot instance with **non-empty
   `fixed_values`** (`v0 = 1, v1 = 1`) and remaining row `v2 + 1 = 0`, where
   `reify_and_promote_one_hot` returns `.Infeasible 0#u64` and instantiates
   `reify_promote_one_hot_infeasible_honest` to certify `∀ x, ¬ FullFeasible`.
-/

namespace OmmxCore.Proofs.Examples

open Aeneas Aeneas.Std Result
open OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

private theorem one_le_usize_max : (1 : Nat) ≤ Usize.max := by
  have h := (1#usize : Std.Usize).hBounds
  have h1 : (1#usize : Std.Usize).val = 1 := by simp
  rw [h1] at h
  simp only [Usize.max, Usize.numBits]; omega

private theorem two_le_usize_cMax : (2 : Nat) ≤ UScalar.cMax .Usize := by
  decide

private theorem usize_ofNat_two : UScalar.ofNat 2 two_le_usize_cMax = (2#usize : Std.Usize) := by
  apply UScalar.eq_of_val_eq
  simp [UScalar.ofNat]

private theorem one_le_usize_cMax : (1 : Nat) ≤ UScalar.cMax .Usize := by
  decide

private theorem usize_ofNat_one : UScalar.ofNat 1 one_le_usize_cMax = (1#usize : Std.Usize) := by
  apply UScalar.eq_of_val_eq
  simp [UScalar.ofNat]

private theorem isize_zero_ne_one : (0#isize : Std.Isize) ≠ 1#isize := by
  intro h; have := congrArg IScalar.val h; simp at this

private theorem isize_zero_ne_two : (0#isize : Std.Isize) ≠ 2#isize := by
  intro h; have := congrArg IScalar.val h; simp at this

private theorem usize_zero_add_one : (0#usize : Std.Usize) + 1#usize = ok 1#usize := by
  rcases usize_add_one_eq_ok 0#usize (by simp : (0#usize).val < 1) one_le_usize_max with ⟨i1, heq, hval⟩
  have hi1 : i1 = 1#usize := UScalar.eq_of_val_eq (by simpa using hval)
  rwa [hi1] at heq

private theorem usize_sat_add_zero_one :
    core.num.Usize.saturating_add 0#usize 1#usize = 1#usize := by
  have hmin : min (UScalar.max UScalarTy.Usize) 1 = 1 := by
    have h := one_le_usize_max
    simp only [UScalar.max, Usize.max, Usize.numBits] at h ⊢
    omega
  apply UScalar.eq_of_val_eq
  simp only [core.num.Usize.saturating_add, UScalar.saturating_add]
  have h0 : (0#usize : Std.Usize).val = 0 := by simp
  have h1 : (1#usize : Std.Usize).val = 1 := by simp
  simp only [h0, h1, Nat.zero_add, hmin]
  have h1' : (1#UScalarTy.Usize.numBits#uscalar : Std.Usize).val = 1 := by
    have hlt := (1#usize : Std.Usize).hBounds
    rw [h1] at hlt
    simp only [UScalar.val, BitVec.toNat_ofNat]
    exact Nat.mod_eq_of_lt hlt
  exact h1'

private theorem advance_next_id_check_zero (o : Option Std.U64) :
    promotion.advance_next_id_check o 0#usize = ok true := by
  unfold promotion.advance_next_id_check promotion.advance_next_id_check_loop
  simp

private theorem advance_next_id_check_one (v : Std.U64) :
    promotion.advance_next_id_check (some v) 1#usize = ok true := by
  unfold promotion.advance_next_id_check promotion.advance_next_id_check_loop
  rw [if_pos (by rw [UScalar.lt_equiv]; simp)]
  simp only [lift, bind_ok]
  rw [usize_zero_add_one, bind_ok]
  unfold promotion.advance_next_id_check_loop
  rw [if_neg (by rw [UScalar.lt_equiv]; simp)]

private theorem vec_push_singleton {α : Type} (x : α) :
    alloc.vec.Vec.push (alloc.vec.Vec.new α) x =
      ok (alloc.vec.Vec.from [x] (by simpa using one_le_usize_max)) := by
  unfold alloc.vec.Vec.push
  dsimp only
  rw [dif_pos (by
    have h0 : (alloc.vec.Vec.new α).val.length = 0 := rfl
    rw [h0]; simp [U32.max, U32.numBits])]
  rfl

/-! ## Concrete constructors -/

private def dvC (l u : ℚ) : decision_variable.DecisionVariable ℚ :=
  ⟨.Continuous, ⟨some l, some u⟩⟩

private def dvI (l u : ℚ) : decision_variable.DecisionVariable ℚ :=
  ⟨.Integer, ⟨some l, some u⟩⟩

private def dvB : decision_variable.DecisionVariable ℚ :=
  ⟨.Binary, ⟨some 0, some 1⟩⟩

private def dvS (l u : ℚ) : decision_variable.DecisionVariable ℚ :=
  ⟨.SemiContinuous, ⟨some l, some u⟩⟩

private def lin (ts : List (Std.U64 × ℚ))
    (h : ts.Pairwise (fun a b => a.1.val < b.1.val)) (c : ℚ) : linear.Linear ℚ :=
  ⟨⟨ts, h⟩, c⟩

/-! ## Example 1: Concrete One-Hot Promotion & Sequential `WellFormed` Chaining (L6) -/

/-- `min x0 + 2 x1` s.t. `x0 + x1 - 1 = 0`, `x0, x1 ∈ {0, 1}`. -/
def ex1Inst : instance.Instance ℚ :=
  { sense := .Minimize
    objective := lin [(0#u64, 1), (1#u64, 2)] (by decide) 0
    decision_variables := ⟨[(0#u64, dvB), (1#u64, dvB)], by decide⟩
    fixed_values := ⟨[], by decide⟩
    dependencies := ⟨[], by decide⟩
    constraints := ⟨[(0#u64, ⟨.EqualToZero, lin [(0#u64, 1), (1#u64, 1)] (by decide) (-1)⟩)], by decide⟩
    indicator_constraints := ⟨[], by decide⟩
    one_hot_constraints := ⟨[], by decide⟩
    sos1_constraints := ⟨[], by decide⟩
    next_constraint_id := some 1#u64 }

def ex1Req : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID) :=
  ⟨[(0#u64, ⟨[0#u64, 1#u64], by decide⟩)], by decide⟩

def ex1After : instance.Instance ℚ :=
  { ex1Inst with
    constraints := ⟨[], by decide⟩
    one_hot_constraints := ⟨[(1#u64, ⟨⟨[0#u64, 1#u64], by decide⟩⟩)], by decide⟩
    next_constraint_id := some 2#u64 }

def ex1Report : collections.OrderedMap id.ConstraintID
    (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)) :=
  ⟨[(0#u64, .Promoted 1#u64)], by decide⟩

private theorem ex1_hostInvariants : HostInvariants ex1Inst := by
  refine
    { obj_vars := by intro p hp; simp [ex1Inst, lin] at hp; rcases hp with rfl | rfl <;> simp [ex1Inst]
      fv_vars := by intro _ h; cases h
      deps_wf := by intro _ h; cases h
      cons_vars := by
        intro p hp t ht
        simp [ex1Inst] at hp; subst hp
        simp [lin] at ht; rcases ht with rfl | rfl <;> simp [ex1Inst]
      ind_vars := by intro _ h; cases h
      oh_vars := by intro _ h; cases h
      sos1_vars := by intro _ h; cases h
      obj_unfixed := by intro _ _ _ h; cases h
      cons_unfixed := by intro _ _ _ _ _ h; cases h
      ind_unfixed := by intro _ h; cases h
      oh_unfixed := by intro _ h; cases h
      sos1_unfixed := by intro _ h; cases h
      obj_nodep := by intro _ _ _ h; cases h
      cons_nodep := by intro _ _ _ _ _ h; cases h
      ind_nodep := by intro _ h; cases h
      oh_nodep := by intro _ h; cases h
      sos1_nodep := by intro _ h; cases h
      disj_ind_cons := by intro _ h; cases h
      disj_oh_cons := by intro _ h; cases h
      disj_oh_ind := by intro _ h; cases h
      disj_sos1_cons := by intro _ h; cases h
      disj_sos1_ind := by intro _ h; cases h
      disj_sos1_oh := by intro _ h; cases h
      next_id_bound := by
        intro nxt hnxt
        simp [ex1Inst] at hnxt; subst hnxt
        refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩
        intro p hp; simp [ex1Inst] at hp; subst hp; decide }

theorem ex1_wellFormed : WellFormed ex1Inst := by
  refine ⟨?_, ?_, ?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h),
    hostInvariants_to_from_full_parts ex1_hostInvariants, (by intro _ h; cases h)⟩
  · intro p hp; simp [ex1Inst, lin] at hp; rcases hp with rfl | rfl <;> norm_num
  · intro p hp; simp [ex1Inst, dvB] at hp; rcases hp with rfl | rfl <;> simp [ValidBound]
  · intro p hp; simp [ex1Inst] at hp; subst hp
    intro t ht; simp [lin] at ht; rcases ht with rfl | rfl <;> norm_num

theorem ex1_feasible : ∃ x : Assignment, FullFeasible ex1Inst x := by
  refine ⟨fun v => if v = 0#u64 then 1 else 0, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · intro p hp
    simp [ex1Inst] at hp
    rcases hp with rfl | rfl <;> simp [dvB, DomainHolds, BoundHolds]
  · intro _ h; cases h
  · intro _ h; cases h
  · intro p hp
    simp [ex1Inst] at hp; subst hp
    simp [ConstraintHolds, EqualityHolds, evalLinear, lin]
  · intro _ h; cases h
  · intro _ h; cases h
  · intro _ h; cases h

private def ex1Promos : alloc.vec.Vec promotion.PlannedOneHot :=
  alloc.vec.Vec.from
    [{ source_constraint_id := 0#u64
       one_hot_constraint_id := 1#u64
       one_hot_constraint := ⟨⟨[0#u64, 1#u64], by decide⟩⟩ }]
    (by simpa using one_le_usize_max)

private theorem ex1_plan_eval :
    promotion.plan_reify_and_promote_one_hot ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex1Inst ex1Req exactTol =
      ok (.Ok {
        outcomes := ex1Report
        promotions := ex1Promos
        derived_fixes := ⟨[], by decide⟩ }) := by
  unfold promotion.plan_reify_and_promote_one_hot
  -- Step 1: `reify_one_hot_requests`
  have hreq : promotion.reify_one_hot_requests ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex1Inst ex1Req exactTol =
      ok (⟨[0#u64], by decide⟩, ⟨[], by decide⟩, alloc.vec.Vec.new _) := by
    unfold promotion.reify_one_hot_requests collections.OrderedSet.new collections.OrderedMap.new
      collections.OrderedMap.iter
    simp only [bind_ok]
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
    simp only [ex1Req, constraintID_from_raw, bind_ok, uncurry_apply_pair]
    have hrow : promotion.reify_one_hot_row ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex1Inst 0#u64 ⟨[0#u64, 1#u64], by decide⟩ exactTol = ok .PendingNative := by
      unfold promotion.reify_one_hot_row promotion.any_member_fixed
        collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.any_member_fixed_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex1Inst, mapLookup]
      unfold promotion.any_member_fixed_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, mapLookup]
      unfold promotion.any_member_fixed_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair, core.option.Option.is_some, Option.isSome,
        Bool.false_eq_true, ↓reduceIte]
    rw [hrow, bind_ok]
    unfold collections.OrderedSet.insert
    simp only [constraintID_raw_id, setInsertList, bind_ok, uncurry_apply_pair]
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
  rw [hreq, bind_ok]
  simp only [uncurry_apply_pair]
  -- Step 2: `plan_promote_one_hot`
  have hnat : promotion.plan_promote_one_hot ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex1Inst ⟨[0#u64], by decide⟩ =
      ok ⟨[(0#u64, .Ok {
        source_constraint_id := 0#u64
        one_hot_constraint_id := 1#u64
        one_hot_constraint := ⟨⟨[0#u64, 1#u64], by decide⟩⟩ })], by decide⟩ := by
    unfold promotion.plan_promote_one_hot promotion.check_one_hot_candidates
      collections.OrderedMap.new collections.OrderedSet.iter
    simp only [bind_ok]
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair]
    have hcand : promotion.build_one_hot_promotion_candidate ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex1Inst 0#u64 = ok (.Ok ⟨⟨[0#u64, 1#u64], by decide⟩⟩) := by
      unfold promotion.build_one_hot_promotion_candidate
        instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.regular_row
        collections.OrderedMap.get
      simp only [constraintID_raw_id, ex1Inst, mapLookup, ↓reduceIte, bind_ok]
      have hcl : ∀ c : constraint.Constraint ℚ,
          constraint.Constraint.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst c = ok c :=
        fun c => constraint_clone_eq_ok c
      rw [hcl, bind_ok]
      unfold constraint.Constraint.impl.equality constraint.Constraint.impl.function
        linear.Linear.impl.terms collections.OrderedMap.iter collections.MapIter.next
        coefficient.Coefficient.value promotion.collect_binary_support
        collections.OrderedSet.new
      simp only [core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
        constraint.Equality.read_discriminant, lin, ratScalar, ratClone,
        collections.OrderedMap.iter, variableID_from_raw, bind_ok, Bind.bind, uncurry_apply_pair,
        decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.collect_binary_support_loop collections.MapIter.next
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.impl.kind
        collections.OrderedSet.insert
      simp only [variableID_from_raw, variableID_raw_id, mapLookup, dvB,
        decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
        decision_variable.Kind.Insts.CoreCloneClone.clone,
        bound.Bound.Insts.CoreCloneClone.clone,
        core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, setInsertList, bind_ok, Bind.bind,
        uncurry_apply_pair, decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.collect_binary_support_loop collections.MapIter.next
        decision_variable.DecisionVariable.impl.kind
        collections.OrderedSet.insert
      simp only [variableID_from_raw, variableID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, setInsertList, bind_ok, Bind.bind,
        uncurry_apply_pair, decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.collect_binary_support_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch]
      unfold promotion.check_common_coeff collections.OrderedMap.iter
      simp only [bind_ok]
      unfold promotion.check_common_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, decide_true, ↓reduceIte]
      unfold promotion.check_common_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, decide_true, ↓reduceIte]
      unfold promotion.check_common_coeff_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, ↓reduceIte]
      unfold linear.Linear.constant_term one_hot.OneHotConstraint.new
        collections.OrderedSet.is_empty
      simp only [bind_ok, decide_true, List.isEmpty, Bool.false_eq_true, ↓reduceIte]
    rw [hcand, bind_ok]
    unfold core.result.Result.is_ok collections.OrderedMap.insert
    simp only [constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair, ↓reduceIte]
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next
    simp only [bind_ok, uncurry_apply_pair]
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView.next_constraint_id
      promotion.allocate_one_hot_ids
      collections.OrderedMap.new collections.OrderedMap.iter
    simp only [ex1Inst, bind_ok]
    rw [usize_sat_add_zero_one, advance_next_id_check_one, bind_ok, if_pos rfl]
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next
      id.OneHotConstraintID.new one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
      collections.OrderedSet.Insts.CoreCloneClone.clone collections.OrderedMap.insert
    simp only [constraintID_from_raw, constraintID_raw_id, mapInsertList, lift, bind_ok, uncurry_apply_pair]
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
  rw [hnat, bind_ok]
  -- Step 3: `fold_native_one_hot_plan`
  unfold promotion.fold_native_one_hot_plan collections.OrderedMap.iter
  simp only [bind_ok]
  unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next
    collections.OrderedMap.insert promotion.PlannedOneHot.Insts.CoreCloneClone.clone
    id.ConstraintID.Insts.CoreCloneClone.clone id.OneHotConstraintID.Insts.CoreCloneClone.clone
    one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
    collections.OrderedSet.Insts.CoreCloneClone.clone
  simp only [constraintID_from_raw, constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
  rw [vec_push_singleton, bind_ok]
  unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair]
  -- Step 4: `merge_derived_fixes` (empty `derived`)
  unfold promotion.merge_derived_fixes collections.OrderedMap.new
  simp only [bind_ok]
  unfold promotion.merge_derived_fixes_loop
  rw [if_neg (by rw [UScalar.lt_equiv]; simp [alloc.vec.Vec.len, alloc.vec.Vec.new])]
  simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch, ex1Report, ex1Promos]

theorem ex1_reify_promoted :
    instance.Instance.reify_and_promote_one_hot ratScalar ex1Inst ex1Req exactTol =
      ok (.Ok (ex1After, ex1Report)) ∧
    (0#u64, .Promoted 1#u64) ∈ ex1Report.entries := by
  refine ⟨?_, by simp [ex1Report]⟩
  have hex1Promos_val : (alloc.vec.Vec.deref ex1Promos).val =
      [{ source_constraint_id := 0#u64, one_hot_constraint_id := 1#u64,
         one_hot_constraint := ⟨⟨[0#u64, 1#u64], by decide⟩⟩ }] := rfl
  unfold instance.Instance.reify_and_promote_one_hot
  rw [ex1_plan_eval, bind_ok]
  dsimp only
  -- `plan_has_sub_tol_source`
  have hsub : instance.plan_has_sub_tol_source ratScalar ex1Inst.constraints
      (alloc.vec.Vec.deref ex1Promos) exactTol =
      ok false := by
    unfold instance.plan_has_sub_tol_source
    unfold instance.plan_has_sub_tol_source_loop
    have hlt01 : (0#usize : Std.Usize) < Slice.len (alloc.vec.Vec.deref ex1Promos) := by
      rw [UScalar.lt_equiv]; simp [Slice.len, hex1Promos_val]
    rw [if_pos hlt01]
    rw [slice_index_eq_ok _ 0#usize (by simp [hex1Promos_val]), bind_ok]
    have hget0 : (alloc.vec.Vec.deref ex1Promos).val[(0#usize : Std.Usize).val]'(by simp [hex1Promos_val]) =
        { source_constraint_id := 0#u64, one_hot_constraint_id := 1#u64,
          one_hot_constraint := ⟨⟨[0#u64, 1#u64], by decide⟩⟩ } := by
      simp [hex1Promos_val]
    rw [hget0]
    unfold instance.row_has_sub_tol_coeff collections.OrderedMap.get
      constraint.Constraint.impl.function linear.Linear.impl.terms
      collections.OrderedMap.iter
    simp only [ex1Inst, constraintID_raw_id, mapLookup, ↓reduceIte, lin, bind_ok]
    unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
      coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero
      tolerance.Tolerance.approx_eq
    simp only [variableID_from_raw, exactTol, ratScalar, bind_ok, uncurry_apply_pair,
      show ¬ (|(1 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte]
    unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
      coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero
      tolerance.Tolerance.approx_eq
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
      show ¬ (|(1 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte]
    unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
    rw [usize_zero_add_one, bind_ok]
    unfold instance.plan_has_sub_tol_source_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, hex1Promos_val])]
  rw [hsub, bind_ok]
  -- `commit_one_hot_promotions`
  have hcom : instance.commit_one_hot_promotions ratScalar ex1Inst.constraints ex1Inst.one_hot_constraints
      ex1Inst.next_constraint_id (alloc.vec.Vec.deref ex1Promos) =
      ok (ex1After.constraints, ex1After.one_hot_constraints, ex1After.next_constraint_id) := by
    unfold instance.commit_one_hot_promotions
    unfold instance.commit_one_hot_promotions_loop
    have hlt01 : (0#usize : Std.Usize) < Slice.len (alloc.vec.Vec.deref ex1Promos) := by
      rw [UScalar.lt_equiv]; simp [Slice.len, hex1Promos_val]
    rw [if_pos hlt01]
    rw [slice_index_eq_ok _ 0#usize (by simp [hex1Promos_val]), bind_ok]
    have hget0 : (alloc.vec.Vec.deref ex1Promos).val[(0#usize : Std.Usize).val]'(by simp [hex1Promos_val]) =
        { source_constraint_id := 0#u64, one_hot_constraint_id := 1#u64,
          one_hot_constraint := ⟨⟨[0#u64, 1#u64], by decide⟩⟩ } := by
      simp [hex1Promos_val]
    rw [hget0]
    unfold collections.OrderedMap.remove one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
      collections.OrderedSet.Insts.CoreCloneClone.clone collections.OrderedMap.insert
      instance.step_next_id
    simp only [ex1Inst, constraintID_raw_id, oneHotConstraintID_raw_id,
      mapRemoveList, mapInsertList, ↓reduceIte, bind_ok, uncurry_apply_pair]
    rw [usize_zero_add_one, bind_ok]
    unfold instance.commit_one_hot_promotions_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, hex1Promos_val])]
    rfl
  rw [hcom, bind_ok]
  simp only [uncurry_apply_pair]
  unfold collections.OrderedMap.is_empty
  simp only [List.isEmpty, bind_ok, ↓reduceIte]
  -- `upgrade_determined_outcomes`
  unfold instance.upgrade_determined_outcomes collections.OrderedMap.new
    collections.OrderedMap.iter
  simp only [bind_ok]
  unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next
  simp only [ex1Report, constraintID_from_raw, bind_ok, uncurry_apply_pair]
  unfold promotion.ReifiedPromotion.Insts.CoreCloneClone.clone
  dsimp only
  unfold id.OneHotConstraintID.Insts.CoreCloneClone.clone collections.OrderedMap.insert
  simp only [constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
  unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair, ex1After]

/-- Chaining Example 1 via `Spec.reify_promote_one_hot_preserves_wellFormed` (L6)
directly into a second call without re-proving `WellFormed` from scratch. -/
theorem ex1_chained_wellFormed_and_sound :
    WellFormed ex1After ∧
    (∀ x : Assignment, FullFeasible ex1After x ↔ FullFeasible ex1Inst x) ∧
    instance.Instance.reify_and_promote_one_hot ratScalar ex1After ⟨[], by decide⟩ exactTol =
      ok (.Ok (ex1After, ⟨[], by decide⟩)) := by
  have hwf_after : WellFormed ex1After :=
    Spec.reify_promote_one_hot_preserves_wellFormed ex1_wellFormed ex1Req ex1_reify_promoted.1
  have hiff := (Spec.reify_promote_one_hot_observable_sound ex1_wellFormed ex1Req ex1_reify_promoted.1).2.1
  refine ⟨hwf_after, hiff, ?_⟩
  unfold instance.Instance.reify_and_promote_one_hot promotion.plan_reify_and_promote_one_hot
    promotion.reify_one_hot_requests promotion.plan_promote_one_hot
    promotion.check_one_hot_candidates promotion.fold_native_one_hot_plan
    promotion.merge_derived_fixes
    collections.OrderedSet.new collections.OrderedMap.new collections.OrderedMap.iter
    collections.OrderedSet.iter
  simp only [bind_ok]
  unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair]
  unfold promotion.check_one_hot_candidates_loop collections.SetIter.next
  simp only [bind_ok, uncurry_apply_pair]
  unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
    instance.Instance.Insts.Ommx_corePromotionPromotionView.next_constraint_id
    promotion.allocate_one_hot_ids
    collections.OrderedMap.new collections.OrderedMap.iter
  simp only [ex1After, bind_ok]
  rw [advance_next_id_check_zero, bind_ok, if_pos rfl]
  unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair]
  unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair]
  unfold promotion.merge_derived_fixes_loop
  rw [if_neg (by rw [UScalar.lt_equiv]; simp [alloc.vec.Vec.len, alloc.vec.Vec.new])]
  simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch]
  unfold instance.plan_has_sub_tol_source instance.plan_has_sub_tol_source_loop
    instance.commit_one_hot_promotions instance.commit_one_hot_promotions_loop
    collections.OrderedMap.is_empty instance.upgrade_determined_outcomes
    instance.upgrade_determined_outcomes_loop
    collections.OrderedMap.new collections.OrderedMap.iter collections.MapIter.next
  rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, alloc.vec.Vec.deref, alloc.vec.Vec.new])]
  simp only [bind_ok]
  rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, alloc.vec.Vec.deref, alloc.vec.Vec.new])]
  simp only [bind_ok, uncurry_apply_pair, List.isEmpty, ↓reduceIte]

/-! ## Example 2: Concrete SOS1 `FreshIfIsolated` with Bystander `SemiContinuous` (H2) -/

/-- `min x0 + x2` s.t. `y1 + y3 - 1 <= 0`, `x0 - 10 y1 <= 0`, `x2 - 10 y3 <= 0`,
with `x0, x2 ∈ [0, 10]`, `y1, y3 ∈ {0, 1}`, and a bystander `SemiContinuous`
variable `s9 ∈ {0} ∪ [2, 5]`. -/
def ex2Inst : instance.Instance ℚ :=
  { sense := .Minimize
    objective := lin [(0#u64, 1), (2#u64, 1)] (by decide) 0
    decision_variables :=
      ⟨[(0#u64, dvC 0 10), (1#u64, dvB), (2#u64, dvC 0 10), (3#u64, dvB), (9#u64, dvS 2 5)],
        by decide⟩
    fixed_values := ⟨[], by decide⟩
    dependencies := ⟨[], by decide⟩
    constraints :=
      ⟨[(0#u64, ⟨.LessThanOrEqualToZero, lin [(1#u64, 1), (3#u64, 1)] (by decide) (-1)⟩),
        (1#u64, ⟨.LessThanOrEqualToZero, lin [(0#u64, 1), (1#u64, -10)] (by decide) 0⟩),
        (2#u64, ⟨.LessThanOrEqualToZero, lin [(2#u64, 1), (3#u64, -10)] (by decide) 0⟩)],
        by decide⟩
    indicator_constraints := ⟨[], by decide⟩
    one_hot_constraints := ⟨[], by decide⟩
    sos1_constraints := ⟨[], by decide⟩
    next_constraint_id := some 3#u64 }

def ex2Req : collections.OrderedMap id.ConstraintID
    (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim) :=
  ⟨[(0#u64, ⟨[(0#u64, .FreshIfIsolated 1#u64 (some 1#u64) none),
              (2#u64, .FreshIfIsolated 3#u64 (some 2#u64) none)], by decide⟩)], by decide⟩

def ex2After : instance.Instance ℚ :=
  { ex2Inst with
    dependencies := ⟨[(1#u64, .NonzeroIndicator 0#u64), (3#u64, .NonzeroIndicator 2#u64)], by decide⟩
    constraints := ⟨[], by decide⟩
    sos1_constraints := ⟨[(3#u64, ⟨⟨[0#u64, 2#u64], by decide⟩⟩)], by decide⟩
    next_constraint_id := some 4#u64 }

def ex2Report : collections.OrderedMap id.ConstraintID
    (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)) :=
  ⟨[(0#u64, .Promoted 3#u64)], by decide⟩

private theorem ex2_hostInvariants : HostInvariants ex2Inst := by
  refine
    { obj_vars := by intro p hp; simp [ex2Inst, lin] at hp; rcases hp with rfl | rfl <;> simp [ex2Inst]
      fv_vars := by intro _ h; cases h
      deps_wf := by intro _ h; cases h
      cons_vars := by
        intro p hp t ht
        simp [ex2Inst] at hp
        rcases hp with rfl | rfl | rfl <;> (simp [lin] at ht; rcases ht with rfl | rfl <;> simp [ex2Inst])
      ind_vars := by intro _ h; cases h
      oh_vars := by intro _ h; cases h
      sos1_vars := by intro _ h; cases h
      obj_unfixed := by intro _ _ _ h; cases h
      cons_unfixed := by intro _ _ _ _ _ h; cases h
      ind_unfixed := by intro _ h; cases h
      oh_unfixed := by intro _ h; cases h
      sos1_unfixed := by intro _ h; cases h
      obj_nodep := by intro _ _ _ h; cases h
      cons_nodep := by intro _ _ _ _ _ h; cases h
      ind_nodep := by intro _ h; cases h
      oh_nodep := by intro _ h; cases h
      sos1_nodep := by intro _ h; cases h
      disj_ind_cons := by intro _ h; cases h
      disj_oh_cons := by intro _ h; cases h
      disj_oh_ind := by intro _ h; cases h
      disj_sos1_cons := by intro _ h; cases h
      disj_sos1_ind := by intro _ h; cases h
      disj_sos1_oh := by intro _ h; cases h
      next_id_bound := by
        intro nxt hnxt
        simp [ex2Inst] at hnxt; subst hnxt
        refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩
        intro p hp; simp [ex2Inst] at hp; rcases hp with rfl | rfl | rfl <;> decide }

theorem ex2_wellFormed : WellFormed ex2Inst := by
  refine ⟨?_, ?_, ?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h),
    hostInvariants_to_from_full_parts ex2_hostInvariants, (by intro _ h; cases h)⟩
  · intro p hp; simp [ex2Inst, lin] at hp; rcases hp with rfl | rfl <;> norm_num
  · intro p hp; simp [ex2Inst, dvC, dvB, dvS] at hp
    rcases hp with rfl | rfl | rfl | rfl | rfl <;> (simp [ValidBound]; try norm_num)
  · intro p hp; simp [ex2Inst] at hp
    rcases hp with rfl | rfl | rfl <;> (intro t ht; simp [lin] at ht; rcases ht with rfl | rfl <;> norm_num)

/-- Witnessing H2: `FullFeasible ex2Inst x` holds with bystander `SemiContinuous`
variable `s9` taking either `0` or an interior value `3 ∈ [2, 5]`. -/
theorem ex2_feasible_with_semi_bystander :
    (∃ x : Assignment, FullFeasible ex2Inst x ∧ x 9#u64 = 0) ∧
    (∃ x : Assignment, FullFeasible ex2Inst x ∧ x 9#u64 = 3) := by
  constructor
  · refine ⟨fun v => if v = 0#u64 then 5 else if v = 1#u64 then 1 else 0,
      ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), ?_,
       (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩, by decide⟩
    · intro p hp; simp [ex2Inst] at hp
      rcases hp with rfl | rfl | rfl | rfl | rfl <;>
        (simp [dvC, dvB, dvS, DomainHolds, BoundHolds]; try norm_num)
    · intro p hp; simp [ex2Inst] at hp
      rcases hp with rfl | rfl | rfl <;> (simp [ConstraintHolds, EqualityHolds, evalLinear, lin]; try norm_num)
  · refine ⟨fun v => if v = 0#u64 then 5 else if v = 1#u64 then 1 else if v = 9#u64 then 3 else 0,
      ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), ?_,
       (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩, by decide⟩
    · intro p hp; simp [ex2Inst] at hp
      rcases hp with rfl | rfl | rfl | rfl | rfl <;>
        (simp [dvC, dvB, dvS, DomainHolds, BoundHolds]; try norm_num)
    · intro p hp; simp [ex2Inst] at hp
      rcases hp with rfl | rfl | rfl <;> (simp [ConstraintHolds, EqualityHolds, evalLinear, lin]; try norm_num)

private def ex2Planned : sos1_promotion.PlannedSos1BigM ℚ :=
  { source_constraint_id := 0#u64
    sos1_constraint_id := 3#u64
    sos1_constraint := ⟨⟨[0#u64, 2#u64], by decide⟩⟩
    relaxed_constraint_ids := ⟨[0#u64, 1#u64, 2#u64], by decide⟩
    fresh_selectors := ⟨[(0#u64, 1#u64), (2#u64, 3#u64)], by decide⟩
    tightened_bounds := ⟨[], by decide⟩ }

private def ex2Promos : alloc.vec.Vec (sos1_promotion.PlannedSos1BigM ℚ) :=
  alloc.vec.Vec.from [ex2Planned] (by simpa using one_le_usize_max)

def ex2Plan : sos1_promotion.Sos1ReificationPlan ℚ :=
  { outcomes := ex2Report
    promotions := ex2Promos
    tightened_bounds := ⟨[], by decide⟩
    derived_fixes := ⟨[], by decide⟩ }

private def ex2C0 : constraint.Constraint ℚ :=
  ⟨.LessThanOrEqualToZero, lin [(1#u64, 1), (3#u64, 1)] (by decide) (-1)⟩

private def ex2C1 : constraint.Constraint ℚ :=
  ⟨.LessThanOrEqualToZero, lin [(0#u64, 1), (1#u64, -10)] (by decide) 0⟩

private def ex2C2 : constraint.Constraint ℚ :=
  ⟨.LessThanOrEqualToZero, lin [(2#u64, 1), (3#u64, -10)] (by decide) 0⟩

private theorem bound_clone_eq_ok (b : bound.Bound ℚ) :
    bound.Bound.Insts.CoreCloneClone.clone ratClone b = ok b := by
  cases b with
  | mk l u => cases l <;> cases u <;> simp [bound.Bound.Insts.CoreCloneClone.clone, ratClone, bind_ok]

/-- Shared kernel-checked evaluation of `plan_reify_and_promote_sos1_big_m`
on `ex2Req` for any `PromotionView` agreeing on variables `{0, 1, 2, 3}` and
constraints `{0, 1, 2}` (instantiated for both Example 2 and Example 3). -/
private theorem ex_sos1_plan_eval {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (hdv0 : pvInst.decision_variable view 0#u64 = ok (some (dvC 0 10)))
    (hdv1 : pvInst.decision_variable view 1#u64 = ok (some dvB))
    (hdv2 : pvInst.decision_variable view 2#u64 = ok (some (dvC 0 10)))
    (hdv3 : pvInst.decision_variable view 3#u64 = ok (some dvB))
    (hcb0 : pvInst.clip_variable_bound view 0#u64 ⟨some 0, some 10⟩ = ok (some ⟨some 0, some 10⟩))
    (hcb1 : pvInst.clip_variable_bound view 1#u64 ⟨some 0, some 1⟩ = ok (some ⟨some 0, some 1⟩))
    (hcb2 : pvInst.clip_variable_bound view 2#u64 ⟨some 0, some 10⟩ = ok (some ⟨some 0, some 10⟩))
    (hcb3 : pvInst.clip_variable_bound view 3#u64 ⟨some 0, some 1⟩ = ok (some ⟨some 0, some 1⟩))
    (hfv0 : pvInst.fixed_value view 0#u64 = ok none)
    (hfv1 : pvInst.fixed_value view 1#u64 = ok none)
    (hfv2 : pvInst.fixed_value view 2#u64 = ok none)
    (hfv3 : pvInst.fixed_value view 3#u64 = ok none)
    (hdep0 : pvInst.is_dependent view 0#u64 = ok false)
    (hdep1 : pvInst.is_dependent view 1#u64 = ok false)
    (hdep2 : pvInst.is_dependent view 2#u64 = ok false)
    (hdep3 : pvInst.is_dependent view 3#u64 = ok false)
    (hrr0 : pvInst.regular_row view 0#u64 = ok (.Linear ex2C0))
    (hrr1 : pvInst.regular_row view 1#u64 = ok (.Linear ex2C1))
    (hrr2 : pvInst.regular_row view 2#u64 = ok (.Linear ex2C2))
    (hout1 : pvInst.selector_used_outside view 1#u64 0#u64 (some 1#u64) none = ok false)
    (hout3 : pvInst.selector_used_outside view 3#u64 0#u64 (some 2#u64) none = ok false)
    (hnid : pvInst.next_constraint_id view = ok (some 3#u64)) :
    sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar pvInst view ex2Req exactTol =
      ok (.Ok ex2Plan) := by
  have hlink : ∀ (cid m s : Std.U64) (hm_lt : m.val < s.val)
      (hrr : pvInst.regular_row view cid =
        ok (.Linear ⟨.LessThanOrEqualToZero,
          lin [(m, 1), (s, -10)] (by simp [hm_lt]) 0⟩)),
      sos1_promotion.sos1_link_coefficients ratScalar pvInst view cid m s .Upper =
        ok (.Ok (1, -10)) := by
    intro cid m s hm_lt hrr
    have hm_ne : m ≠ s := fun h => by rw [h] at hm_lt; exact Nat.lt_irrefl _ hm_lt
    have hs_nlt : ¬ (s.val < m.val) := by omega
    have hlen2 : ([(m, (1 : ℚ)), (s, -10)] : List (Std.U64 × ℚ)).length = 2 := rfl
    unfold sos1_promotion.sos1_link_coefficients
    rw [hrr, bind_ok]
    unfold constraint.Constraint.impl.equality constraint.Constraint.impl.function
      linear.Linear.impl.terms collections.OrderedMap.get coefficient.Coefficient.value
      collections.OrderedMap.len linear.Linear.constant_term
      sos1_promotion.Sos1LinkSide.member_coefficient_has_expected_sign
    simp only [core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
      constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant, lin, ratScalar, ratClone,
      variableID_raw_id, mapLookup, hm_ne, hs_nlt, bind_ok, Bind.bind,
      hlen2, two_le_usize_cMax, usize_ofNat_two,
      decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte, ↓reduceDIte,
      show ¬ ((2#usize : Std.Usize) != 2#usize) by decide,
      show (0 : ℚ) < 1 by norm_num,
      show (-10 : ℚ) < 0 by norm_num,
      show (0 : ℚ) < |(1 : ℚ)| by norm_num,
      show (0 : ℚ) < -(-10 : ℚ) / |(1 : ℚ)| by norm_num]
  have hlink1 : sos1_promotion.sos1_link_coefficients ratScalar pvInst view 1#u64 0#u64 1#u64 .Upper =
      ok (.Ok (1, -10)) := hlink 1#u64 0#u64 1#u64 (by decide) hrr1
  have hlink2 : sos1_promotion.sos1_link_coefficients ratScalar pvInst view 2#u64 2#u64 3#u64 .Upper =
      ok (.Ok (1, -10)) := hlink 2#u64 2#u64 3#u64 (by decide) hrr2
  have hob1 : sos1_promotion.selector_obstacle ratScalar pvInst view 1#u64 0#u64 (some 1#u64) none =
      ok none := by
    unfold sos1_promotion.selector_obstacle
    rw [hfv1, bind_ok]
    simp only [core.option.Option.is_some, Option.isSome, Bool.false_eq_true, ↓reduceIte]
    rw [hdep1, bind_ok, if_neg (by decide), hout1, bind_ok, if_neg (by decide)]
  have hob3 : sos1_promotion.selector_obstacle ratScalar pvInst view 3#u64 0#u64 (some 2#u64) none =
      ok none := by
    unfold sos1_promotion.selector_obstacle
    rw [hfv3, bind_ok]
    simp only [core.option.Option.is_some, Option.isSome, Bool.false_eq_true, ↓reduceIte]
    rw [hdep3, bind_ok, if_neg (by decide), hout3, bind_ok, if_neg (by decide)]
  set claims0 : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim :=
    ⟨[(0#u64, .FreshIfIsolated 1#u64 (some 1#u64) none),
      (2#u64, .FreshIfIsolated 3#u64 (some 2#u64) none)], by decide⟩
  -- Step 1: `reify_sos1_requests` takes the untouched fast path (`any_sos1_var_fixed = false`).
  have hreq : sos1_promotion.reify_sos1_requests ratScalar pvInst view ex2Req exactTol =
      ok (ex2Req, ⟨[], by decide⟩, alloc.vec.Vec.new _) := by
    unfold sos1_promotion.reify_sos1_requests collections.OrderedMap.new collections.OrderedMap.iter
    simp only [bind_ok]
    unfold sos1_promotion.reify_sos1_requests_loop collections.MapIter.next
    simp only [ex2Req, constraintID_from_raw, bind_ok, uncurry_apply_pair]
    have hrow : sos1_promotion.reify_sos1_row ratScalar pvInst view 0#u64 claims0 exactTol =
        ok (.PendingNative claims0 ⟨[], by decide⟩) := by
      have hsel : ∀ (s : Std.U64) (u l : Option Std.U64) (m : Std.U64),
          sos1_promotion.Sos1BigMSelectorClaim.selector_id (.FreshIfIsolated s u l) m = ok s := by
        intro s u l m
        unfold sos1_promotion.Sos1BigMSelectorClaim.selector_id
          sos1_promotion.Sos1BigMSelectorClaim.linked_selector
        simp [bind_ok]
      unfold sos1_promotion.reify_sos1_row sos1_promotion.any_sos1_member_or_selector_fixed
        collections.OrderedMap.iter
      simp only [bind_ok]
      unfold sos1_promotion.any_sos1_member_or_selector_fixed_loop collections.MapIter.next
      simp only [claims0, variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hfv0, bind_ok]
      simp only [core.option.Option.is_some, Option.isSome, Bool.false_eq_true, ↓reduceIte,
        hsel, bind_ok]
      rw [hfv1, bind_ok]
      simp only [Bool.false_eq_true, ↓reduceIte]
      unfold sos1_promotion.any_sos1_member_or_selector_fixed_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hfv2, bind_ok]
      simp only [core.option.Option.is_some, Option.isSome, Bool.false_eq_true, ↓reduceIte,
        hsel, bind_ok]
      rw [hfv3, bind_ok]
      simp only [Bool.false_eq_true, ↓reduceIte]
      unfold sos1_promotion.any_sos1_member_or_selector_fixed_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      have hcl : collections.OrderedMap.Insts.CoreCloneClone.clone
          id.VariableID.Insts.CoreCloneClone
          sos1_promotion.Sos1BigMSelectorClaim.Insts.CoreCloneClone claims0 = ok claims0 :=
        orderedMap_clone_eq_ok _ _ (fun c => by cases c <;> rfl) _
      rw [hcl, bind_ok]
      unfold collections.OrderedMap.new; simp only [bind_ok]; rfl
    erw [hrow]
    rw [bind_ok]
    unfold collections.OrderedMap.insert collections.OrderedMap.is_empty
    simp only [constraintID_raw_id, mapInsertList, List.isEmpty, bind_ok, uncurry_apply_pair, ↓reduceIte]
    unfold sos1_promotion.reify_sos1_requests_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, claims0]
  -- Step 2: `build_sos1_candidate` produces `ex2Cand`.
  set ex2Cand : sos1_promotion.Sos1Candidate ℚ :=
    { tightened_bounds := ⟨[], by decide⟩
      fresh_selectors := ⟨[(0#u64, 1#u64), (2#u64, 3#u64)], by decide⟩
      relaxed_constraint_ids := ⟨[0#u64, 1#u64, 2#u64], by decide⟩
      sos1_constraint := ⟨⟨[0#u64, 2#u64], by decide⟩⟩ }
  have hcand : sos1_promotion.build_sos1_candidate ratScalar pvInst view 0#u64 claims0 =
      ok (.Ok ex2Cand) := by
    unfold sos1_promotion.build_sos1_candidate
    -- 2a: `resolve_fresh_if_isolated` keeps `claims0` unchanged.
    have hres : sos1_promotion.resolve_fresh_if_isolated ratScalar pvInst view 0#u64 claims0 =
        ok (.Ok claims0) := by
      unfold sos1_promotion.resolve_fresh_if_isolated collections.OrderedMap.new
        collections.OrderedMap.iter
      simp only [bind_ok]
      unfold sos1_promotion.resolve_fresh_if_isolated_loop collections.MapIter.next
      simp only [claims0, variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hob1, bind_ok]
      simp only [core.option.Option.is_some, Option.isSome, Bool.false_eq_true, ↓reduceIte,
        collections.OrderedMap.insert, variableID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.resolve_fresh_if_isolated_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hob3, bind_ok]
      simp only [core.option.Option.is_some, Option.isSome, Bool.false_eq_true, ↓reduceIte,
        collections.OrderedMap.insert, variableID_raw_id, mapInsertList,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.resolve_fresh_if_isolated_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
    rw [hres, bind_ok]
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok,
      collections.OrderedMap.is_empty, claims0, List.isEmpty, Bool.false_eq_true, ↓reduceIte]
    -- 2b: `prepare_sos1_link_bounds` yields empty `tightened_bounds` (bounds already `[0, 10]` / `[0, 1]`).
    have hprep : sos1_promotion.prepare_sos1_link_bounds ratScalar pvInst view claims0 =
        ok (.Ok ⟨[], by decide⟩) := by
      have htigh : ∀ (cid m s : Std.U64),
          sos1_promotion.sos1_link_coefficients ratScalar pvInst view cid m s .Upper = ok (.Ok (1, -10)) →
          sos1_promotion.tighten_one_link_side ratScalar pvInst view (some cid) m s
            .Continuous 1 .Upper (some 0) (some 10) = ok (.Ok (some 0, some 10)) := by
        intro cid m s hlk
        unfold sos1_promotion.tighten_one_link_side
        dsimp only
        rw [hlk, bind_ok]
        simp [core.result.Result.Insts.CoreOpsTry.branch, ratScalar,
          decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
          decision_variable.Kind.read_discriminant, bind_ok]
      unfold sos1_promotion.prepare_sos1_link_bounds sos1_promotion.collect_sos1_link_bounds
        collections.OrderedMap.new collections.OrderedSet.new collections.OrderedMap.iter
      simp only [ratScalar, bind_ok]
      unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next
      simp only [claims0, variableID_from_raw, sos1_promotion.Sos1BigMSelectorClaim.linked_selector,
        collections.OrderedMap.contains_key, collections.OrderedSet.insert,
        variableID_raw_id, mapLookup, setInsertList, Option.isSome,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide, show (2#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show (1#u64 : Std.U64).val < (2#u64 : Std.U64).val by decide,
        bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      rw [hdv0, bind_ok]; dsimp only; rw [hdv1, bind_ok]
      unfold decision_variable.DecisionVariable.impl.kind decision_variable.DecisionVariable.impl.bound
        sos1_promotion.clone_bound_upper_or sos1_promotion.clone_bound_lower
        sos1_promotion.clone_bound_upper bound.Bound.impl.upper bound.Bound.impl.lower
      simp only [dvC, dvB, ratClone, core.cmp.PartialEq.ne.trait_default,
        core.cmp.PartialEq.ne.default, decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, bind_ok, Bind.bind,
        decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      have ht1 := htigh 1#u64 0#u64 1#u64 hlink1
      dsimp only [ratScalar, ratClone] at ht1
      rw [ht1, bind_ok]
      unfold sos1_promotion.tighten_one_link_side bound.Bound.new
        sos1_promotion.bound_contains_zero_exact sos1_promotion.bound_lower_le_zero
        sos1_promotion.bound_upper_ge_zero bound.Bound.impl.lower bound.Bound.impl.upper
        collections.OrderedMap.insert
      simp only [core.result.Result.Insts.CoreOpsTry.branch,
        variableID_raw_id, mapInsertList,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show (0 : ℚ) ≤ 10 by norm_num, show (0 : ℚ) ≤ 0 by norm_num, show (0 : ℚ) ≤ 1 by norm_num,
        decide_true, bind_ok, uncurry_apply_pair, ↓reduceIte]
      -- Second item `(2#u64, FreshIfIsolated 3#u64 (some 2#u64) none)`:
      unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next
      simp only [variableID_from_raw, sos1_promotion.Sos1BigMSelectorClaim.linked_selector,
        collections.OrderedMap.contains_key, collections.OrderedSet.insert,
        variableID_raw_id, mapLookup, setInsertList, Option.isSome,
        show (0#u64 : Std.U64) ≠ 3#u64 by decide, show (2#u64 : Std.U64) ≠ 3#u64 by decide,
        show (1#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (2#u64 : Std.U64).val) by decide,
        bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      rw [hdv2, bind_ok]; dsimp only; rw [hdv3, bind_ok]
      unfold decision_variable.DecisionVariable.impl.kind decision_variable.DecisionVariable.impl.bound
        sos1_promotion.clone_bound_upper_or sos1_promotion.clone_bound_lower
        sos1_promotion.clone_bound_upper bound.Bound.impl.upper bound.Bound.impl.lower
      simp only [dvC, dvB, core.cmp.PartialEq.ne.trait_default,
        core.cmp.PartialEq.ne.default, decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, bind_ok, Bind.bind,
        decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      have ht2 := htigh 2#u64 2#u64 3#u64 hlink2
      dsimp only [ratScalar, ratClone] at ht2
      rw [ht2, bind_ok]
      unfold sos1_promotion.tighten_one_link_side bound.Bound.new
        sos1_promotion.bound_contains_zero_exact sos1_promotion.bound_lower_le_zero
        sos1_promotion.bound_upper_ge_zero bound.Bound.impl.lower bound.Bound.impl.upper
        collections.OrderedMap.insert
      simp only [core.result.Result.Insts.CoreOpsTry.branch,
        variableID_raw_id, mapInsertList,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide, show (1#u64 : Std.U64) ≠ 2#u64 by decide,
        show (0#u64 : Std.U64) ≠ 3#u64 by decide, show (1#u64 : Std.U64) ≠ 3#u64 by decide,
        show (2#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((2#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (2#u64 : Std.U64).val) by decide,
        show (0 : ℚ) ≤ 10 by norm_num, show (0 : ℚ) ≤ 0 by norm_num, show (0 : ℚ) ≤ 1 by norm_num,
        decide_true, bind_ok, uncurry_apply_pair, ↓reduceIte]
      unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch]
      -- Now `clip_link_bounds` sees every interval equals the existing variable bound, so returns `[]`!
      have heq0 : bound.Bound.eq_ref ratScalar ⟨some 0, some 10⟩ (dvC 0 10).bound = ok true := by
        unfold bound.Bound.eq_ref; simp [dvC, ratScalar]
      have heq1 : bound.Bound.eq_ref ratScalar ⟨some 0, some 1⟩ dvB.bound = ok true := by
        unfold bound.Bound.eq_ref; simp [dvB, ratScalar]
      dsimp only [ratScalar, ratClone] at heq0 heq1
      unfold sos1_promotion.clip_link_bounds collections.OrderedMap.new collections.OrderedMap.iter
      simp only [bind_ok]
      unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hdv0, bind_ok]; dsimp only; rw [hcb0, bind_ok]; dsimp only
      unfold decision_variable.DecisionVariable.impl.bound; rw [bind_ok, heq0, bind_ok, if_pos rfl]
      unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hdv1, bind_ok]; dsimp only; rw [hcb1, bind_ok]; dsimp only
      unfold decision_variable.DecisionVariable.impl.bound; rw [bind_ok, heq1, bind_ok, if_pos rfl]
      unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hdv2, bind_ok]; dsimp only; rw [hcb2, bind_ok]; dsimp only
      unfold decision_variable.DecisionVariable.impl.bound; rw [bind_ok, heq0, bind_ok, if_pos rfl]
      unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hdv3, bind_ok]; dsimp only; rw [hcb3, bind_ok]; dsimp only
      unfold decision_variable.DecisionVariable.impl.bound; rw [bind_ok, heq1, bind_ok, if_pos rfl]
      unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
    rw [hprep, bind_ok]
    simp only [bind_ok]
    -- 2c: `validate_sos1_members`
    have hval_link : ∀ (cid m s : Std.U64) (rel rel' : collections.OrderedSet id.ConstraintID),
        (setInsertList cid rel.entries).1 = true →
        rel'.entries = (setInsertList cid rel.entries).2 →
        sos1_promotion.sos1_link_coefficients ratScalar pvInst view cid m s .Upper = ok (.Ok (1, -10)) →
        sos1_promotion.validate_optional_sos1_link ratScalar pvInst view m s (some cid)
          ⟨some 0, some 10⟩ .Upper rel = ok (.Ok (), rel') := by
      intro cid m s rel rel' hnew hrel hlk
      unfold sos1_promotion.validate_optional_sos1_link sos1_promotion.ensure_sufficient_sos1_link
      dsimp only
      rw [hlk, bind_ok]
      simp [core.result.Result.Insts.CoreOpsTry.branch, ratScalar,
        bound.Bound.impl.upper, bound.Bound.impl.lower,
        sos1_promotion.check_corner_residual,
        collections.OrderedSet.insert, constraintID_raw_id, hnew, bind_ok]
      cases rel' with
      | mk ents srt => cases hrel; rfl
    have hvm : sos1_promotion.validate_sos1_members ratScalar pvInst view claims0 ⟨[], by decide⟩ =
        ok (.Ok (⟨[0#u64, 2#u64], by decide⟩, ⟨[(0#u64, 1#u64), (2#u64, 3#u64)], by decide⟩,
          ⟨[1#u64, 2#u64], by decide⟩)) := by
      unfold sos1_promotion.validate_sos1_members collections.OrderedSet.new
        collections.OrderedMap.new collections.OrderedMap.iter
      simp only [ratScalar, bind_ok]
      -- First member `0#u64`:
      unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next
      simp only [claims0, variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hdv0, bind_ok]
      unfold decision_variable.DecisionVariable.impl.bound sos1_promotion.lookup_effective_bound
        collections.OrderedMap.get bound.Bound.is_finite decision_variable.DecisionVariable.impl.kind
      simp only [dvC, variableID_raw_id, mapLookup, bound_clone_eq_ok,
        core.option.Option.is_some, Option.isSome, Bool.false_eq_true, bind_ok, ↓reduceIte]
      rw [hfv0, bind_ok]
      simp only [Bool.false_eq_true, ↓reduceIte]
      rw [hdep0, bind_ok, if_neg (by decide)]
      unfold collections.OrderedSet.insert sos1_promotion.Sos1BigMSelectorClaim.linked_selector
      simp only [variableID_raw_id, setInsertList, decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, isize_zero_ne_two,
        decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok, uncurry_apply_pair]
      rw [hdv1, bind_ok]
      unfold sos1_promotion.selector_bound_covers_member
        sos1_promotion.bound_excludes_zero sos1_promotion.bound_excludes_one
        bound.Bound.impl.lower bound.Bound.impl.upper
      simp only [dvB,
        core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant,
        show (0 : ℚ) ≤ 0 by norm_num, show (0 : ℚ) ≤ 10 by norm_num,
        show (0 : ℚ) < 10 by norm_num, show ¬ ((0 : ℚ) < 0) by norm_num,
        show ¬ ((1 : ℚ) < 1) by norm_num,
        not_false_eq_true, decide_true, not_true_eq_false, decide_false, Bool.false_eq_true,
        ↓reduceIte, bind_ok, Bind.bind]
      have hvl1 := hval_link 1#u64 0#u64 1#u64 ⟨[], by decide⟩ ⟨[1#u64], by decide⟩ rfl rfl hlink1
      dsimp only [ratScalar] at hvl1
      rw [hvl1, bind_ok]
      unfold sos1_promotion.validate_optional_sos1_link sos1_promotion.Sos1LinkSide.is_required
        bound.Bound.impl.lower collections.OrderedMap.insert
      simp only [core.result.Result.Insts.CoreOpsTry.branch,
        show ¬ ((0 : ℚ) < 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        variableID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
      -- Second member `2#u64`:
      unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hdv2, bind_ok]
      unfold decision_variable.DecisionVariable.impl.bound sos1_promotion.lookup_effective_bound
        collections.OrderedMap.get bound.Bound.is_finite decision_variable.DecisionVariable.impl.kind
      simp only [dvC, variableID_raw_id, mapLookup, bound_clone_eq_ok,
        core.option.Option.is_some, Option.isSome, Bool.false_eq_true, bind_ok, ↓reduceIte]
      rw [hfv2, bind_ok]
      simp only [Bool.false_eq_true, ↓reduceIte]
      rw [hdep2, bind_ok, if_neg (by decide)]
      unfold collections.OrderedSet.insert sos1_promotion.Sos1BigMSelectorClaim.linked_selector
      simp only [variableID_raw_id, setInsertList,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, isize_zero_ne_two,
        decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok, uncurry_apply_pair]
      rw [hdv3, bind_ok]
      unfold sos1_promotion.selector_bound_covers_member
        sos1_promotion.bound_excludes_zero sos1_promotion.bound_excludes_one
        bound.Bound.impl.lower bound.Bound.impl.upper
      simp only [dvB,
        core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant,
        show (0 : ℚ) ≤ 0 by norm_num, show (0 : ℚ) ≤ 10 by norm_num,
        show (0 : ℚ) < 10 by norm_num, show ¬ ((0 : ℚ) < 0) by norm_num,
        show ¬ ((1 : ℚ) < 1) by norm_num,
        not_false_eq_true, decide_true, not_true_eq_false, decide_false, Bool.false_eq_true,
        ↓reduceIte, bind_ok, Bind.bind]
      have hvl2 := hval_link 2#u64 2#u64 3#u64 ⟨[1#u64], by decide⟩ ⟨[1#u64, 2#u64], by decide⟩
        (by decide) (by decide) hlink2
      dsimp only [ratScalar] at hvl2
      rw [hvl2, bind_ok]
      unfold sos1_promotion.validate_optional_sos1_link sos1_promotion.Sos1LinkSide.is_required
        bound.Bound.impl.lower collections.OrderedMap.insert
      simp only [core.result.Result.Insts.CoreOpsTry.branch,
        show ¬ ((0 : ℚ) < 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        variableID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
    rw [hvm, bind_ok]
    simp only [bind_ok, uncurry_apply_pair,
      collections.OrderedSet.insert, constraintID_raw_id, setInsertList,
      show (0#u64 : Std.U64).val < (1#u64 : Std.U64).val by decide, ↓reduceIte]
    -- 2d: `ensure_canonical_sos1_cardinality`
    have hcard : sos1_promotion.ensure_canonical_sos1_cardinality ratScalar pvInst view 0#u64 claims0 =
        ok (.Ok ()) := by
      unfold sos1_promotion.ensure_canonical_sos1_cardinality
      rw [hrr0, bind_ok]
      unfold constraint.Constraint.impl.equality constraint.Constraint.impl.function
        linear.Linear.constant_term linear.Linear.impl.terms
        sos1_promotion.collect_expected_selectors collections.OrderedSet.new
        collections.OrderedMap.iter
      simp only [ex2C0, lin, ratScalar, core.cmp.PartialEq.ne.trait_default,
        core.cmp.PartialEq.ne.default, constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
        constraint.Equality.read_discriminant, decide_true, not_true_eq_false, decide_false,
        Bool.false_eq_true, ↓reduceIte, bind_ok, Bind.bind]
      unfold sos1_promotion.collect_expected_selectors_loop collections.MapIter.next
        sos1_promotion.Sos1BigMSelectorClaim.selector_id
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector collections.OrderedSet.insert
      simp only [claims0, variableID_from_raw, variableID_raw_id, setInsertList,
        bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.collect_expected_selectors_loop collections.MapIter.next
        sos1_promotion.Sos1BigMSelectorClaim.selector_id
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector collections.OrderedSet.insert
      simp only [variableID_from_raw, variableID_raw_id, setInsertList,
        show (1#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.collect_expected_selectors_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.terms_match_unit_set collections.OrderedMap.len
        collections.OrderedSet.len collections.OrderedMap.iter
      have hlen2a : ([(1#u64, (1 : ℚ)), (3#u64, 1)] : List (Std.U64 × ℚ)).length = 2 := rfl
      have hlen2b : ([1#u64, 3#u64] : List Std.U64).length = 2 := rfl
      simp only [hlen2a, hlen2b, two_le_usize_cMax, usize_ofNat_two,
        show ¬ ((2#usize : Std.Usize) != 2#usize) by decide, ↓reduceIte, ↓reduceDIte, bind_ok]
      unfold sos1_promotion.terms_match_unit_set_loop collections.MapIter.next
        collections.OrderedSet.contains coefficient.Coefficient.value
      simp only [variableID_from_raw, variableID_raw_id, List.contains, List.elem,
        show ((1#u64 : Std.U64) == 1#u64) = true by decide,
        decide_true, ↓reduceIte, bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.terms_match_unit_set_loop collections.MapIter.next
        collections.OrderedSet.contains coefficient.Coefficient.value
      simp only [variableID_from_raw, variableID_raw_id, List.contains, List.elem,
        show ((3#u64 : Std.U64) == 1#u64) = false by decide,
        show ((3#u64 : Std.U64) == 3#u64) = true by decide,
        decide_true, ↓reduceIte, bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.terms_match_unit_set_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
    rw [hcard, bind_ok]
    simp only [bind_ok]
    -- 2e: `check_surviving_fresh_obstacles` (no-op on `.FreshIfIsolated`)
    unfold sos1_promotion.check_surviving_fresh_obstacles collections.OrderedMap.iter
    simp only [bind_ok]
    unfold sos1_promotion.check_surviving_fresh_obstacles_loop collections.MapIter.next
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
    unfold sos1_promotion.check_surviving_fresh_obstacles_loop collections.MapIter.next
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
    unfold sos1_promotion.check_surviving_fresh_obstacles_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
    unfold sos1.Sos1Constraint.new collections.OrderedSet.is_empty
    simp only [List.isEmpty, Bool.false_eq_true, ↓reduceIte, bind_ok, ex2Cand]
  -- Step 3: `plan_promote_sos1_big_m`
  have hnat : sos1_promotion.plan_promote_sos1_big_m ratScalar pvInst view ex2Req =
      ok { entries := ⟨[(0#u64, .Ok ex2Planned)], by decide⟩
           tightened_bounds := ⟨[], by decide⟩ } := by
    unfold sos1_promotion.plan_promote_sos1_big_m sos1_promotion.check_sos1_candidates
      collections.OrderedMap.new collections.OrderedMap.iter
    simp only [bind_ok]
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next
    simp only [ex2Req, constraintID_from_raw, bind_ok, uncurry_apply_pair]
    erw [hcand]
    rw [bind_ok]
    unfold collections.OrderedMap.insert
    simp only [constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
    -- `find_sos1_row_conflicts` on single candidate -> empty map:
    have hconf : sos1_promotion.find_sos1_row_conflicts
        (⟨[(0#u64, .Ok ex2Cand)], by decide⟩ : collections.OrderedMap id.ConstraintID
          (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ))) =
        ok ⟨[], by decide⟩ := by
      unfold sos1_promotion.find_sos1_row_conflicts sos1_promotion.collect_row_claimants
        collections.OrderedMap.new collections.OrderedMap.iter
      simp only [bind_ok]
      unfold sos1_promotion.collect_row_claimants_loop collections.MapIter.next
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.record_row_claimants_for_set collections.OrderedSet.iter
      simp only [ex2Cand, bind_ok]
      unfold sos1_promotion.record_row_claimants_for_set_loop collections.SetIter.next
        collections.OrderedMap.remove collections.OrderedMap.insert
      simp only [constraintID_from_raw, constraintID_raw_id, mapRemoveList, mapInsertList,
        bind_ok, uncurry_apply_pair]
      rw [vec_push_singleton, bind_ok]
      unfold sos1_promotion.record_row_claimants_for_set_loop collections.SetIter.next
        collections.OrderedMap.remove collections.OrderedMap.insert
      simp only [constraintID_from_raw, constraintID_raw_id, mapRemoveList, mapInsertList,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        ↓reduceIte, bind_ok, uncurry_apply_pair]
      rw [vec_push_singleton, bind_ok]
      unfold sos1_promotion.record_row_claimants_for_set_loop collections.SetIter.next
        collections.OrderedMap.remove collections.OrderedMap.insert
      simp only [constraintID_from_raw, constraintID_raw_id, mapRemoveList, mapInsertList,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide, show (1#u64 : Std.U64) ≠ 2#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((2#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        ↓reduceIte, bind_ok, uncurry_apply_pair]
      rw [vec_push_singleton, bind_ok]
      unfold sos1_promotion.record_row_claimants_for_set_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold sos1_promotion.collect_row_claimants_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      have hlen1 : ¬ (alloc.vec.Vec.len (alloc.vec.Vec.from [0#u64] (by simpa using one_le_usize_max)) > 1#usize) := by
        rw [gt_iff_lt, UScalar.lt_equiv]
        simp [alloc.vec.Vec.len, alloc.vec.Vec.from, alloc.vec.Vec.val, Slice.from, Slice.val]
        decide
      unfold sos1_promotion.find_sos1_row_conflicts_loop collections.MapIter.next
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair, hlen1, ↓reduceIte]
      unfold sos1_promotion.find_sos1_row_conflicts_loop collections.MapIter.next
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair, hlen1, ↓reduceIte]
      unfold sos1_promotion.find_sos1_row_conflicts_loop collections.MapIter.next
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair, hlen1, ↓reduceIte]
      unfold sos1_promotion.find_sos1_row_conflicts_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
    rw [hconf, bind_ok]
    -- `apply_sos1_conflicts`
    unfold sos1_promotion.apply_sos1_conflicts collections.OrderedMap.new collections.OrderedMap.iter
    simp only [bind_ok]
    unfold sos1_promotion.apply_sos1_conflicts_loop collections.MapIter.next
      sos1_promotion.lookup_conflict_rows collections.OrderedMap.get
    simp only [constraintID_from_raw, constraintID_raw_id, mapLookup, bind_ok, uncurry_apply_pair]
    rw [usize_zero_add_one, bind_ok]
    have hcl_cand : sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst
        ex2Cand = ok ex2Cand := by
      unfold sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone
      rw [orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
            (bound.Bound.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
            (fun b => bound_clone_eq_ok b), bind_ok]
      rw [orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
            id.VariableID.Insts.CoreCloneClone (fun _ => rfl), bind_ok]
      have hos : collections.OrderedSet.Insts.CoreCloneClone.clone id.ConstraintID.Insts.CoreCloneClone
          ex2Cand.relaxed_constraint_ids = ok ex2Cand.relaxed_constraint_ids := rfl
      have hsc : sos1.Sos1Constraint.Insts.CoreCloneClone.clone ex2Cand.sos1_constraint =
          ok ex2Cand.sos1_constraint := by
        unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
          collections.OrderedSet.Insts.CoreCloneClone.clone
        simp [ex2Cand, bind_ok]
      rw [hos, bind_ok, hsc, bind_ok]
    rw [hcl_cand, bind_ok]
    unfold collections.OrderedMap.insert
    simp only [constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
    unfold sos1_promotion.apply_sos1_conflicts_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
    rw [hnid, bind_ok, advance_next_id_check_one, bind_ok, if_pos rfl]
    -- `allocate_sos1_ids_and_bounds`
    unfold sos1_promotion.allocate_sos1_ids_and_bounds collections.OrderedMap.new
      collections.OrderedMap.iter
    simp only [bind_ok]
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next
      sos1_promotion.check_tightened_bounds_compatible
      sos1_promotion.check_tightened_bounds_compatible_loop
      sos1_promotion.merge_tightened_bounds_one collections.OrderedMap.iter
      sos1_promotion.merge_tightened_bounds_one_loop
      id.Sos1ConstraintID.new sos1.Sos1Constraint.Insts.CoreCloneClone.clone
      collections.OrderedSet.Insts.CoreCloneClone.clone collections.OrderedMap.insert
    simp only [constraintID_from_raw, constraintID_raw_id, ex2Cand, mapInsertList, lift,
      bind_ok, uncurry_apply_pair,
      orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
        id.VariableID.Insts.CoreCloneClone (fun _ => rfl),
      orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
        (bound.Bound.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
        (fun b => bound_clone_eq_ok b)]
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, ex2Planned]
  -- Assemble `plan_reify_and_promote_sos1_big_m`
  unfold sos1_promotion.plan_reify_and_promote_sos1_big_m
  rw [hreq, bind_ok]
  simp only [uncurry_apply_pair]
  rw [hnat, bind_ok]
  unfold sos1_promotion.fold_native_sos1_plan collections.OrderedMap.iter
  simp only [bind_ok]
  unfold sos1_promotion.fold_native_sos1_plan_loop collections.MapIter.next
    collections.OrderedMap.insert
  simp only [constraintID_from_raw, constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
  have hcl_pl : sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst
      ex2Planned = ok ex2Planned := by
    unfold sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone
      id.ConstraintID.Insts.CoreCloneClone.clone id.Sos1ConstraintID.Insts.CoreCloneClone.clone
      sos1.Sos1Constraint.Insts.CoreCloneClone.clone collections.OrderedSet.Insts.CoreCloneClone.clone
    simp only [ex2Planned, bind_ok,
      orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
        id.VariableID.Insts.CoreCloneClone (fun _ => rfl),
      orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
        (bound.Bound.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
        (fun b => bound_clone_eq_ok b)]
  rw [hcl_pl, bind_ok, vec_push_singleton, bind_ok]
  unfold sos1_promotion.fold_native_sos1_plan_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair]
  unfold promotion.merge_derived_fixes collections.OrderedMap.new
  simp only [bind_ok]
  unfold promotion.merge_derived_fixes_loop
  rw [if_neg (by rw [UScalar.lt_equiv]; simp [alloc.vec.Vec.len, alloc.vec.Vec.new])]
  simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch, ex2Plan, ex2Report, ex2Promos]; rfl

/-- Witnessing H2 end-to-end: on `ex2Inst` (containing a bystander
`SemiContinuous` variable `s9 ∈ {0} ∪ [2, 5]`), extracted
`reify_and_promote_sos1_big_m` succeeds with `.Promoted 3#u64`, preserves
`WellFormed`, and satisfies `Spec.reify_promote_sos1_observable_sound`. -/
theorem ex2_reify_promoted_and_sound :
    instance.Instance.reify_and_promote_sos1_big_m ratScalar ex2Inst ex2Req exactTol =
      ok (.Ok (ex2After, ex2Report)) ∧
    (0#u64, .Promoted 3#u64) ∈ ex2Report.entries ∧
    WellFormed ex2After ∧
    (∀ y : Assignment, FullFeasible ex2After y → FullFeasible ex2Inst y) := by
  have hex2_plan : sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex2Inst ex2Req exactTol = ok (.Ok ex2Plan) := by
    apply ex_sos1_plan_eval _ ex2Inst
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex2Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex2Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex2Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex2Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
      simp [ex2Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
        bound.Bound.of_binary decision_variable.integer_bound_exact
        bound.Bound.impl.lower bound.Bound.impl.upper bound.Bound.new
      simp [ex2Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok,
        bound.Bound.intersection]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
      simp [ex2Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
        bound.Bound.of_binary decision_variable.integer_bound_exact
        bound.Bound.impl.lower bound.Bound.impl.upper bound.Bound.new
      simp [ex2Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok,
        bound.Bound.intersection]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.is_dependent,
        collections.OrderedMap.contains_key, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.is_dependent,
        collections.OrderedMap.contains_key, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.is_dependent,
        collections.OrderedMap.contains_key, variableID_raw_id, ex2Inst, mapLookup]
    · simp [instance.Instance.Insts.Ommx_corePromotionPromotionView.is_dependent,
        collections.OrderedMap.contains_key, variableID_raw_id, ex2Inst, mapLookup]
    · have h := (instance_view_consistent ex2Inst).2.2.2.1 0#u64
      simpa [ex2Inst, ex2C0, mapLookup] using h
    · have h := (instance_view_consistent ex2Inst).2.2.2.1 1#u64
      simpa [ex2Inst, ex2C1, mapLookup] using h
    · have h := (instance_view_consistent ex2Inst).2.2.2.1 2#u64
      simpa [ex2Inst, ex2C2, mapLookup] using h
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.selector_used_outside
        linear.Linear.impl.terms collections.OrderedMap.contains_key
        instance.selector_in_other_constraints collections.OrderedMap.iter
      simp only [ex2Inst, lin, variableID_raw_id, mapLookup, Option.isSome, bind_ok, ↓reduceIte,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide, show (2#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show (1#u64 : Std.U64).val < (2#u64 : Std.U64).val by decide]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, decide_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        show (1#u64 : Std.U64) ≠ 0#u64 by decide, decide_false, decide_true, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        constraint.Constraint.impl.function, linear.Linear.impl.terms,
        collections.OrderedMap.contains_key, variableID_raw_id, mapLookup, Option.isSome,
        show (2#u64 : Std.U64) ≠ 0#u64 by decide, show (2#u64 : Std.U64) ≠ 1#u64 by decide,
        show (1#u64 : Std.U64).val < (2#u64 : Std.U64).val by decide,
        decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold instance.selector_in_indicators instance.selector_in_indicators_loop
        instance.selector_in_one_hots instance.selector_in_one_hots_loop
        instance.selector_in_sos1s instance.selector_in_sos1s_loop
        collections.OrderedMap.iter collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.selector_used_outside
        linear.Linear.impl.terms collections.OrderedMap.contains_key
        instance.selector_in_other_constraints collections.OrderedMap.iter
      simp only [ex2Inst, lin, variableID_raw_id, mapLookup, Option.isSome, bind_ok, ↓reduceIte,
        show (0#u64 : Std.U64) ≠ 3#u64 by decide, show (2#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (2#u64 : Std.U64).val) by decide]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, decide_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        constraint.Constraint.impl.function, linear.Linear.impl.terms,
        collections.OrderedMap.contains_key, variableID_raw_id, mapLookup, Option.isSome,
        show (1#u64 : Std.U64) ≠ 0#u64 by decide, show (1#u64 : Std.U64) ≠ 2#u64 by decide,
        show (0#u64 : Std.U64) ≠ 3#u64 by decide, show (1#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        show (2#u64 : Std.U64) ≠ 0#u64 by decide, decide_false, decide_true, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold instance.selector_in_indicators instance.selector_in_indicators_loop
        instance.selector_in_one_hots instance.selector_in_one_hots_loop
        instance.selector_in_sos1s instance.selector_in_sos1s_loop
        collections.OrderedMap.iter collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
    · rfl
  have hreify : instance.Instance.reify_and_promote_sos1_big_m ratScalar ex2Inst ex2Req exactTol =
      ok (.Ok (ex2After, ex2Report)) := by
    have hex2Promos_val : (alloc.vec.Vec.deref ex2Promos).val = [ex2Planned] := rfl
    unfold instance.Instance.reify_and_promote_sos1_big_m
    rw [hex2_plan, bind_ok]; dsimp only [ex2Plan]
    -- `sos1_plan_has_sub_tol_source` -> `ok false`
    have hsub : instance.sos1_plan_has_sub_tol_source ratScalar ex2Inst.constraints
        (alloc.vec.Vec.deref ex2Promos) exactTol = ok false := by
      unfold instance.sos1_plan_has_sub_tol_source instance.sos1_plan_has_sub_tol_source_loop
      rw [if_pos (by rw [UScalar.lt_equiv]; simp [Slice.len, hex2Promos_val])]
      rw [slice_index_eq_ok _ 0#usize (by simp [hex2Promos_val]), bind_ok]
      have hget0 : (alloc.vec.Vec.deref ex2Promos).val[(0#usize : Std.Usize).val]'(by simp [hex2Promos_val]) =
          ex2Planned := by simp [hex2Promos_val]
      rw [hget0]
      unfold instance.sos1_rows_have_sub_tol_coeff collections.OrderedSet.iter
      simp only [ex2Planned, bind_ok]
      unfold instance.sos1_rows_have_sub_tol_coeff_loop collections.SetIter.next
        collections.OrderedMap.get constraint.Constraint.impl.function linear.Linear.impl.terms
        instance.row_has_sub_tol_coeff collections.OrderedMap.iter
      simp only [constraintID_from_raw, constraintID_raw_id, ex2Inst, mapLookup, ↓reduceIte, lin,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero tolerance.Tolerance.approx_eq
      simp only [variableID_from_raw, exactTol, ratScalar,
        show ¬ (|(1 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero tolerance.Tolerance.approx_eq
      simp only [variableID_from_raw,
        show ¬ (|(1 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      -- row 1
      unfold instance.sos1_rows_have_sub_tol_coeff_loop collections.SetIter.next
        collections.OrderedMap.get constraint.Constraint.impl.function linear.Linear.impl.terms
        instance.row_has_sub_tol_coeff collections.OrderedMap.iter
      simp only [constraintID_from_raw, constraintID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        ↓reduceIte, bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero tolerance.Tolerance.approx_eq
      simp only [variableID_from_raw,
        show ¬ (|(1 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero tolerance.Tolerance.approx_eq
      simp only [variableID_from_raw,
        show ¬ (|(-10 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      -- row 2
      unfold instance.sos1_rows_have_sub_tol_coeff_loop collections.SetIter.next
        collections.OrderedMap.get constraint.Constraint.impl.function linear.Linear.impl.terms
        instance.row_has_sub_tol_coeff collections.OrderedMap.iter
      simp only [constraintID_from_raw, constraintID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide, show (1#u64 : Std.U64) ≠ 2#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((2#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        ↓reduceIte, bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero tolerance.Tolerance.approx_eq
      simp only [variableID_from_raw,
        show ¬ (|(1 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
        coefficient.Coefficient.value tolerance.Tolerance.approx_is_zero tolerance.Tolerance.approx_eq
      simp only [variableID_from_raw,
        show ¬ (|(-10 : ℚ) - 0| ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.row_has_sub_tol_coeff_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      unfold instance.sos1_rows_have_sub_tol_coeff_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
      rw [usize_zero_add_one, bind_ok]
      unfold instance.sos1_plan_has_sub_tol_source_loop
      rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, hex2Promos_val])]
    rw [hsub, bind_ok]
    -- `commit_sos1_promotions`
    have hcom : instance.commit_sos1_promotions ratScalar ex2Inst.decision_variables ex2Inst.constraints
        ex2Inst.sos1_constraints ex2Inst.dependencies ex2Inst.next_constraint_id
        ⟨[], by decide⟩ (alloc.vec.Vec.deref ex2Promos) =
        ok (ex2After.decision_variables, ex2After.constraints, ex2After.sos1_constraints,
          ex2After.dependencies, ex2After.next_constraint_id) := by
      unfold instance.commit_sos1_promotions instance.apply_tightened_bounds
        collections.OrderedMap.iter instance.apply_tightened_bounds_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold instance.commit_sos1_promotions_loop
      rw [if_pos (by rw [UScalar.lt_equiv]; simp [Slice.len, hex2Promos_val])]
      rw [slice_index_eq_ok _ 0#usize (by simp [hex2Promos_val]), bind_ok]
      have hget0 : (alloc.vec.Vec.deref ex2Promos).val[(0#usize : Std.Usize).val]'(by simp [hex2Promos_val]) =
          ex2Planned := by simp [hex2Promos_val]
      rw [hget0]
      unfold instance.remove_constraint_set collections.OrderedSet.iter
        instance.remove_constraint_set_loop collections.SetIter.next collections.OrderedMap.remove
      simp only [ex2Planned, ex2Inst, constraintID_from_raw, constraintID_raw_id, mapRemoveList,
        ↓reduceIte, bind_ok, uncurry_apply_pair]
      unfold instance.remove_constraint_set_loop collections.SetIter.next collections.OrderedMap.remove
      simp only [constraintID_from_raw, constraintID_raw_id, mapRemoveList, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.remove_constraint_set_loop collections.SetIter.next collections.OrderedMap.remove
      simp only [constraintID_from_raw, constraintID_raw_id, mapRemoveList, ↓reduceIte,
        bind_ok, uncurry_apply_pair]
      unfold instance.remove_constraint_set_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
        collections.OrderedSet.Insts.CoreCloneClone.clone collections.OrderedMap.insert
        instance.insert_fresh_selector_deps collections.OrderedMap.iter
        instance.insert_fresh_selector_deps_loop collections.MapIter.next
      simp only [sos1ConstraintID_raw_id, variableID_from_raw,
        mapInsertList, bind_ok, uncurry_apply_pair]
      unfold instance.insert_fresh_selector_deps_loop collections.MapIter.next
        collections.OrderedMap.insert
      simp only [variableID_from_raw, variableID_raw_id, mapInsertList,
        show (1#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        ↓reduceIte, bind_ok, uncurry_apply_pair]
      unfold instance.insert_fresh_selector_deps_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold instance.step_next_id
      simp only [bind_ok]
      rw [usize_zero_add_one, bind_ok]
      unfold instance.commit_sos1_promotions_loop
      rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, hex2Promos_val])]
      have h31 : U64.checked_add 3#u64 1#u64 = some 4#u64 := by decide
      simp only [h31, bind_ok, ex2After]; rfl
    rw [hcom, bind_ok]
    simp only [uncurry_apply_pair, collections.OrderedMap.is_empty, List.isEmpty, bind_ok, ↓reduceIte]
    unfold instance.upgrade_determined_sos1_outcomes collections.OrderedMap.new
      collections.OrderedMap.iter
    simp only [bind_ok]
    unfold instance.upgrade_determined_sos1_outcomes_loop collections.MapIter.next
    simp only [ex2Report, constraintID_from_raw, bind_ok, uncurry_apply_pair]
    unfold promotion.ReifiedPromotion.Insts.CoreCloneClone.clone
    dsimp only
    unfold id.Sos1ConstraintID.Insts.CoreCloneClone.clone collections.OrderedMap.insert
    simp only [constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
    unfold instance.upgrade_determined_sos1_outcomes_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, ex2After]
  refine ⟨hreify, by simp [ex2Report],
    Spec.reify_promote_sos1_preserves_wellFormed ex2_wellFormed ex2Req hreify,
    fun y hy => ((Spec.reify_promote_sos1_observable_sound ex2_wellFormed ex2Req hreify).2.1 y hy).1⟩

/-! ## Example 3: `ViewConsistent` with Host Non-`Binary` Dependent Variable (M3) -/

/-- Same SOS1 problem as `ex2Inst` plus a bystander `Integer` variable `v8 ∈ [0, 10]`,
where the host view reports `v8` as dependent (`is_dependent = ok true`) while
`ex3Inst.dependencies` is empty (witnessing M3). -/
def ex3Inst : instance.Instance ℚ :=
  { ex2Inst with
    decision_variables :=
      ⟨[(0#u64, dvC 0 10), (1#u64, dvB), (2#u64, dvC 0 10), (3#u64, dvB),
        (8#u64, dvI 0 10), (9#u64, dvS 2 5)], by decide⟩ }

/-- Custom host `PromotionView` delegating to `Instance` except reporting integer
variable `8#u64` as dependent. -/
def hostViewEx3Inst : promotion.PromotionView (instance.Instance ℚ) ℚ :=
  { decision_variable := (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).decision_variable
    clip_variable_bound := (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).clip_variable_bound
    fixed_value := (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).fixed_value
    is_dependent := fun _ v => ok (v == 8#u64)
    regular_row := (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).regular_row
    selector_used_outside := (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).selector_used_outside
    next_constraint_id := (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).next_constraint_id }

theorem ex3_viewConsistent : ViewConsistent hostViewEx3Inst ex3Inst ex3Inst := by
  have hbase := instance_view_consistent ex3Inst
  refine ⟨hbase.1, hbase.2.1, ⟨fun v => ⟨v == 8#u64, rfl⟩, fun v hv => by simp [ex3Inst, ex2Inst, mapLookup] at hv⟩,
    hbase.2.2.2.1, hbase.2.2.2.2.1, hbase.2.2.2.2.2.1, hbase.2.2.2.2.2.2⟩

theorem ex3_host_reports_nonbinary_dependent :
    (8#u64, dvI 0 10) ∈ ex3Inst.decision_variables.entries ∧
    (dvI 0 10).kind = .Integer ∧
    hostViewEx3Inst.is_dependent ex3Inst 8#u64 = ok true ∧
    mapLookup 8#u64 ex3Inst.dependencies.entries = none := by
  refine ⟨by simp [ex3Inst], rfl, rfl, by simp [ex3Inst, ex2Inst, mapLookup]⟩

private theorem ex3_hostInvariants : HostInvariants ex3Inst := by
  refine
    { obj_vars := by intro p hp; simp [ex3Inst, ex2Inst, lin] at hp; rcases hp with rfl | rfl <;> simp [ex3Inst]
      fv_vars := by intro _ h; cases h
      deps_wf := by intro _ h; cases h
      cons_vars := by
        intro p hp t ht
        simp [ex3Inst, ex2Inst] at hp
        rcases hp with rfl | rfl | rfl <;> (simp [lin] at ht; rcases ht with rfl | rfl <;> simp [ex3Inst])
      ind_vars := by intro _ h; cases h
      oh_vars := by intro _ h; cases h
      sos1_vars := by intro _ h; cases h
      obj_unfixed := by intro _ _ _ h; cases h
      cons_unfixed := by intro _ _ _ _ _ h; cases h
      ind_unfixed := by intro _ h; cases h
      oh_unfixed := by intro _ h; cases h
      sos1_unfixed := by intro _ h; cases h
      obj_nodep := by intro _ _ _ h; cases h
      cons_nodep := by intro _ _ _ _ _ h; cases h
      ind_nodep := by intro _ h; cases h
      oh_nodep := by intro _ h; cases h
      sos1_nodep := by intro _ h; cases h
      disj_ind_cons := by intro _ h; cases h
      disj_oh_cons := by intro _ h; cases h
      disj_oh_ind := by intro _ h; cases h
      disj_sos1_cons := by intro _ h; cases h
      disj_sos1_ind := by intro _ h; cases h
      disj_sos1_oh := by intro _ h; cases h
      next_id_bound := by
        intro nxt hnxt
        simp [ex3Inst, ex2Inst] at hnxt; subst hnxt
        refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩
        intro p hp; simp [ex3Inst, ex2Inst] at hp; rcases hp with rfl | rfl | rfl <;> decide }

theorem ex3_wellFormed : WellFormed ex3Inst := by
  refine ⟨?_, ?_, ?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h),
    hostInvariants_to_from_full_parts ex3_hostInvariants, (by intro _ h; cases h)⟩
  · intro p hp; simp [ex3Inst, ex2Inst, lin] at hp; rcases hp with rfl | rfl <;> norm_num
  · intro p hp; simp [ex3Inst, dvC, dvB, dvI, dvS] at hp
    rcases hp with rfl | rfl | rfl | rfl | rfl | rfl <;> (simp [ValidBound]; try norm_num)
  · intro p hp; simp [ex3Inst, ex2Inst] at hp
    rcases hp with rfl | rfl | rfl <;> (intro t ht; simp [lin] at ht; rcases ht with rfl | rfl <;> norm_num)

/-- Witnessing M3 end-to-end: concrete `plan_reify_and_promote_sos1_big_m`
evaluated on `hostViewEx3Inst` (which reports non-`Binary` integer `v8` as
dependent outside `ex3Inst.dependencies`) succeeds with `ex2Plan` and
instantiates `Spec.plan_reify_sos1_view_sound`. -/
theorem ex3_plan_and_view_sound :
    sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar hostViewEx3Inst ex3Inst ex2Req exactTol =
      ok (.Ok ex2Plan) ∧
    (∀ pl ∈ ex2Plan.promotions.val,
      (∀ q ∈ pl.fresh_selectors.entries,
        hostViewEx3Inst.is_dependent ex3Inst q.1 = ok false ∧
        hostViewEx3Inst.is_dependent ex3Inst q.2 = ok false) ∧
      (∀ x : Assignment, FullFeasible ex3Inst x → Sos1Holds pl.sos1_constraint x)) := by
  have hex3_plan : sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar
      hostViewEx3Inst ex3Inst ex2Req exactTol = ok (.Ok ex2Plan) := by
    apply ex_sos1_plan_eval hostViewEx3Inst ex3Inst
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex3Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex3Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex3Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
        collections.OrderedMap.get decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone bound.Bound.Insts.CoreCloneClone.clone
      simp [ex3Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
      simp [ex3Inst, ex2Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
        bound.Bound.of_binary decision_variable.integer_bound_exact
        bound.Bound.impl.lower bound.Bound.impl.upper bound.Bound.new
      simp [ex3Inst, ex2Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok,
        bound.Bound.intersection]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
      simp [ex3Inst, ex2Inst, variableID_raw_id, mapLookup, dvC, ratScalar, ratClone, bind_ok]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
        collections.OrderedMap.get decision_variable.DecisionVariable.clip_bound_exact
        bound.Bound.intersection decision_variable.Kind.consistent_bound_exact
        bound.Bound.of_binary decision_variable.integer_bound_exact
        bound.Bound.impl.lower bound.Bound.impl.upper bound.Bound.new
      simp [ex3Inst, ex2Inst, variableID_raw_id, mapLookup, dvB, ratScalar, ratClone, bind_ok,
        bound.Bound.intersection]
    · simp [hostViewEx3Inst,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex3Inst, ex2Inst, mapLookup]
    · simp [hostViewEx3Inst,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex3Inst, ex2Inst, mapLookup]
    · simp [hostViewEx3Inst,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex3Inst, ex2Inst, mapLookup]
    · simp [hostViewEx3Inst,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex3Inst, ex2Inst, mapLookup]
    · rfl
    · rfl
    · rfl
    · rfl
    · have h := (instance_view_consistent ex3Inst).2.2.2.1 0#u64
      simpa [hostViewEx3Inst, ex3Inst, ex2Inst, ex2C0, mapLookup] using h
    · have h := (instance_view_consistent ex3Inst).2.2.2.1 1#u64
      simpa [hostViewEx3Inst, ex3Inst, ex2Inst, ex2C1, mapLookup] using h
    · have h := (instance_view_consistent ex3Inst).2.2.2.1 2#u64
      simpa [hostViewEx3Inst, ex3Inst, ex2Inst, ex2C2, mapLookup] using h
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.selector_used_outside
        linear.Linear.impl.terms collections.OrderedMap.contains_key
        instance.selector_in_other_constraints collections.OrderedMap.iter
      simp only [ex3Inst, ex2Inst, lin, variableID_raw_id, mapLookup, Option.isSome, bind_ok, ↓reduceIte,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide, show (2#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show (1#u64 : Std.U64).val < (2#u64 : Std.U64).val by decide]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, decide_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        show (1#u64 : Std.U64) ≠ 0#u64 by decide, decide_false, decide_true, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        constraint.Constraint.impl.function, linear.Linear.impl.terms,
        collections.OrderedMap.contains_key, variableID_raw_id, mapLookup, Option.isSome,
        show (2#u64 : Std.U64) ≠ 0#u64 by decide, show (2#u64 : Std.U64) ≠ 1#u64 by decide,
        show (1#u64 : Std.U64).val < (2#u64 : Std.U64).val by decide,
        decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold instance.selector_in_indicators instance.selector_in_indicators_loop
        instance.selector_in_one_hots instance.selector_in_one_hots_loop
        instance.selector_in_sos1s instance.selector_in_sos1s_loop
        collections.OrderedMap.iter collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
    · unfold hostViewEx3Inst instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.selector_used_outside
        linear.Linear.impl.terms collections.OrderedMap.contains_key
        instance.selector_in_other_constraints collections.OrderedMap.iter
      simp only [ex3Inst, ex2Inst, lin, variableID_raw_id, mapLookup, Option.isSome, bind_ok, ↓reduceIte,
        show (0#u64 : Std.U64) ≠ 3#u64 by decide, show (2#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (2#u64 : Std.U64).val) by decide]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, decide_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        constraint.Constraint.impl.function, linear.Linear.impl.terms,
        collections.OrderedMap.contains_key, variableID_raw_id, mapLookup, Option.isSome,
        show (1#u64 : Std.U64) ≠ 0#u64 by decide, show (1#u64 : Std.U64) ≠ 2#u64 by decide,
        show (0#u64 : Std.U64) ≠ 3#u64 by decide, show (1#u64 : Std.U64) ≠ 3#u64 by decide,
        show ¬ ((3#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((3#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
        instance.is_allowed_row
      simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair,
        id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq,
        show (2#u64 : Std.U64) ≠ 0#u64 by decide, decide_false, decide_true, Bool.false_eq_true, ↓reduceIte]
      unfold instance.selector_in_other_constraints_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
      unfold instance.selector_in_indicators instance.selector_in_indicators_loop
        instance.selector_in_one_hots instance.selector_in_one_hots_loop
        instance.selector_in_sos1s instance.selector_in_sos1s_loop
        collections.OrderedMap.iter collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte]
    · rfl
  have hsound := Spec.plan_reify_sos1_view_sound hostViewEx3Inst ex3Inst ex3Inst
    (FullFeasible ex3Inst) (fun _ h => h) (instance_clip_variable_bound_sound ex3Inst)
    ex3_viewConsistent ex3_wellFormed ex2Req hex3_plan
  exact ⟨hex3_plan, fun pl hpl => ⟨(hsound.2.2.2 pl hpl).1, (hsound.2.2.2 pl hpl).2.1⟩⟩

/-! ## Example 4: Concrete `OMMXProof.Instance.Transform` Bridge Instantiation (M5) -/

private def ex4Ids : Fin 2 → Std.U64
  | ⟨0, _⟩ => 0#u64
  | ⟨1, _⟩ => 1#u64

private def ex4Pack (x : Assignment) : OMMXProof.State 2 :=
  fun i => x (ex4Ids i)

private def ex4Unpack (s : OMMXProof.State 2) : Assignment :=
  fun v => if v = 0#u64 then s ⟨0, by decide⟩ else if v = 1#u64 then s ⟨1, by decide⟩ else 0

private def ex4Obj : OMMXProof.Affine 2 :=
  { coeff := fun i => match i with | ⟨0, _⟩ => 1 | ⟨1, _⟩ => 2
    constant := 0 }

private def ex4EqRow : OMMXProof.LinearConstraint 2 :=
  { expr := { coeff := fun _ => 1, constant := -1 }
    sense := .equal }

def ex4OmmxSrc : OMMXProof.Instance 2 :=
  { domains := fun _ => OMMXProof.Domain.binary
    constraints := [ex4EqRow]
    objective := ex4Obj
    sense := .minimize }

def ex4OmmxTgt : OMMXProof.Instance 2 :=
  { domains := fun _ => OMMXProof.Domain.binary
    constraints := []
    oneHotConstraints := [{ members := Finset.univ }]
    objective := ex4Obj
    sense := .minimize }

private theorem ex4_eval_obj (x : Assignment) :
    evalLinear ex1Inst.objective x = ex4Obj.eval (ex4Pack x) := by
  simp [ex1Inst, lin, evalLinear, ex4Obj, OMMXProof.Affine.eval, ex4Pack, ex4Ids,
    Fin.sum_univ_two]

private theorem ex4_eval_obj_unpack (s : OMMXProof.State 2) :
    evalLinear ex1Inst.objective (ex4Unpack s) = ex4Obj.eval s := by
  simp [ex1Inst, lin, evalLinear, ex4Obj, OMMXProof.Affine.eval, ex4Unpack, Fin.sum_univ_two]

private theorem ex4_dom_iff (x : Assignment) :
    (∀ p ∈ ex1Inst.decision_variables.entries, DomainHolds p.2 (x p.1)) ↔
      (∀ i : Fin 2, ex4Pack x i ∈ OMMXProof.Domain.binary) := by
  constructor
  · intro h i
    fin_cases i
    · have h0 := h (0#u64, dvB) (by simp [ex1Inst])
      simpa [dvB, DomainHolds, ex4Pack, ex4Ids] using h0.1
    · have h1 := h (1#u64, dvB) (by simp [ex1Inst])
      simpa [dvB, DomainHolds, ex4Pack, ex4Ids] using h1.1
  · intro h p hp
    simp [ex1Inst] at hp
    rcases hp with rfl | rfl
    · have h0 := h ⟨0, by decide⟩
      simp [ex4Pack, ex4Ids] at h0
      rcases h0 with h0 | h0 <;> simp [dvB, DomainHolds, BoundHolds, h0]
    · have h1 := h ⟨1, by decide⟩
      simp [ex4Pack, ex4Ids] at h1
      rcases h1 with h1 | h1 <;> simp [dvB, DomainHolds, BoundHolds, h1]

private theorem ex4_src_feas_to (s : OMMXProof.State 2) (hs : ex4OmmxSrc.Feasible s) :
    FullFeasible ex1Inst (ex4Unpack s) := by
  rcases hs with ⟨hdom, hcons, _, _, _⟩
  have heq : s 0 + s 1 + (-1) = 0 := by
    have h := hcons ex4EqRow List.mem_cons_self
    simpa [ex4EqRow, OMMXProof.LinearConstraint.Holds, OMMXProof.Affine.eval, Fin.sum_univ_two] using h
  refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), ?_,
    (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩
  · intro p hp; simp [ex1Inst] at hp
    rcases hp with rfl | rfl
    · have h0 := hdom ⟨0, by decide⟩
      simp [ex4OmmxSrc] at h0
      rcases h0 with h0 | h0 <;> simp [ex4Unpack, dvB, DomainHolds, BoundHolds, h0]
    · have h1 := hdom ⟨1, by decide⟩
      simp [ex4OmmxSrc] at h1
      rcases h1 with h1 | h1 <;> simp [ex4Unpack, dvB, DomainHolds, BoundHolds, h1]
  · intro p hp; simp [ex1Inst] at hp; subst hp
    simp [ConstraintHolds, EqualityHolds, evalLinear, lin, ex4Unpack]; linarith

private theorem ex4_src_feas_from (x : Assignment) (hx : FullFeasible ex1Inst x) :
    ex4OmmxSrc.Feasible (ex4Pack x) := by
  refine ⟨(ex4_dom_iff x).mp hx.1, ?_, (by intro _ h; cases h), (by intro _ h; cases h),
    (by intro _ h; cases h)⟩
  intro c hc; simp [ex4OmmxSrc] at hc; subst hc
  have h := hx.2.2.2.1 (0#u64, ⟨.EqualToZero, lin [(0#u64, 1), (1#u64, 1)] (by decide) (-1)⟩)
    (by simp [ex1Inst])
  simp [ConstraintHolds, EqualityHolds, evalLinear, lin] at h
  simpa [ex4EqRow, OMMXProof.LinearConstraint.Holds, OMMXProof.Affine.eval,
    ex4Pack, ex4Ids, Fin.sum_univ_two] using h

private theorem ex4_tgt_feas_to (t : OMMXProof.State 2) (ht : ex4OmmxTgt.Feasible t) :
    FullFeasible ex1After (ex4Unpack t) := by
  rcases ht with ⟨hdom, _, hoh, _, _⟩
  have hoh0 := hoh ⟨Finset.univ⟩ List.mem_cons_self
  simp [OMMXProof.OneHotConstraint.Holds, Fin.sum_univ_two] at hoh0
  refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h),
    (by intro _ h; cases h), ?_, (by intro _ h; cases h)⟩
  · intro p hp; simp [ex1After, ex1Inst] at hp
    rcases hp with rfl | rfl
    · have h0 := hdom ⟨0, by decide⟩
      simp [ex4OmmxTgt] at h0
      rcases h0 with h0 | h0 <;> simp [ex4Unpack, dvB, DomainHolds, BoundHolds, h0]
    · have h1 := hdom ⟨1, by decide⟩
      simp [ex4OmmxTgt] at h1
      rcases h1 with h1 | h1 <;> simp [ex4Unpack, dvB, DomainHolds, BoundHolds, h1]
  · intro p hp; simp [ex1After] at hp; subst hp
    rcases hoh0.1 with h0 | h0
    · refine ⟨1#u64, by simp, ?_, ?_⟩
      · simp [ex4Unpack]; linarith [hoh0.2.2]
      · intro u hu hne; simp at hu
        rcases hu with rfl | rfl
        · simp [ex4Unpack, h0]
        · exact absurd rfl hne
    · refine ⟨0#u64, by simp, ?_, ?_⟩
      · simp [ex4Unpack, h0]
      · intro u hu hne; simp at hu
        rcases hu with rfl | rfl
        · exact absurd rfl hne
        · simp [ex4Unpack]; linarith [hoh0.2.2]

private theorem ex4_tgt_feas_from (y : Assignment) (hy : FullFeasible ex1After y) :
    ex4OmmxTgt.Feasible (ex4Pack y) := by
  have hdom : ∀ i : Fin 2, ex4Pack y i ∈ OMMXProof.Domain.binary := (ex4_dom_iff y).mp hy.1
  refine ⟨hdom, (by intro _ h; cases h), ?_, (by intro _ h; cases h), (by intro _ h; cases h)⟩
  intro c hc; simp [ex4OmmxTgt] at hc; subst hc
  have h := hy.2.2.2.2.2.1 (1#u64, ⟨⟨[0#u64, 1#u64], by decide⟩⟩) (by simp [ex1After])
  refine ⟨fun i _ => hdom i, ?_⟩
  rcases h with ⟨v, hv, hv1, hv0⟩
  simp at hv
  rcases hv with rfl | rfl
  · have h1 := hv0 1#u64 (by simp) (by decide)
    simp [ex4Pack, ex4Ids, Fin.sum_univ_two, hv1, h1]
  · have h0 := hv0 0#u64 (by simp) (by decide)
    simp [ex4Pack, ex4Ids, Fin.sum_univ_two, hv1, h0]

/-- Witnessing M5: concrete instantiation of `coreTransform_to_ommxProof_transform`
connecting `ex1Inst` → `ex1After` directly to an `OMMXProof.Instance.Transform`
using ordinary coordinate packing `ex4Pack` / `ex4Unpack` (which only agrees
with `x` on the declared variables `{0, 1}`, NOT all `2^64` `u64` IDs). -/
theorem ex4_ommxProof_transform_bridge :
    ∃ ommxTr : OMMXProof.Instance.Transform ex4OmmxSrc,
      ommxTr.targetDimension = 2 ∧
      ommxTr.IsReduction ∧
      ommxTr.IsRelaxation ∧
      ommxTr.SourceObjectivePreserving ∧
      ommxTr.TargetObjectivePreserving ∧
      ommxTr.SourceRoundTrip ∧
      ommxTr.TargetRoundTrip := by
  have hobs := Spec.reify_promote_one_hot_observable_sound ex1_wellFormed ex1Req ex1_reify_promoted.1
  let tr : CoreTransform ex1Inst ex1After := { encode := some, decode := some }
  have htr_red : tr.IsReduction := fun {y} hfy => ⟨y, rfl, (hobs.2.1 y).mp hfy⟩
  have htr_rel : tr.IsRelaxation := fun {x} hfx => ⟨x, rfl, (hobs.2.1 x).mpr hfx⟩
  have htr_sobj : tr.SourceObjectivePreserving :=
    ⟨hobs.1.symm, fun {x} hfx => by simp [tr, hobs.2.2.1 x hfx]⟩
  have htr_tobj : tr.TargetObjectivePreserving :=
    ⟨hobs.1.symm, fun {y} hfy => by simp [tr, hobs.2.2.1 y ((hobs.2.1 y).mp hfy)]⟩
  have htr_srt : tr.SourceRoundTrip := fun {_} _ => rfl
  have htr_trt : tr.TargetRoundTrip := fun {_} _ => rfl
  have hbridge := coreTransform_to_ommxProof_transform tr
    ex4OmmxSrc ex4OmmxTgt ex4Pack ex4Unpack ex4Pack ex4Unpack
    (fun _ => rfl)
    ex4_src_feas_to ex4_src_feas_from ex4_tgt_feas_to ex4_tgt_feas_from
    (fun s _ => ex4_eval_obj_unpack s)
    (fun x _ => (ex4_eval_obj x).symm)
    (fun t _ => ex4_eval_obj_unpack t)
    (fun y _ => (ex4_eval_obj y).symm)
    (fun s _ => by funext i; fin_cases i <;> rfl)
    (fun t _ => by funext i; fin_cases i <;> rfl)
    (fun x _ p hp => by
      simp [ex1Inst] at hp; rcases hp with rfl | rfl <;> rfl)
    (fun y _ p hp => by
      simp [ex1After, ex1Inst] at hp; rcases hp with rfl | rfl <;> rfl)
    (fun x₁ x₂ _ hagree => by
      simp only [tr, Option.map_some, Option.some.injEq]
      funext i; fin_cases i
      · exact hagree (0#u64, dvB) (by simp [ex1Inst])
      · exact hagree (1#u64, dvB) (by simp [ex1Inst]))
    (fun y₁ y₂ _ hagree => by
      simp only [tr, Option.map_some, Option.some.injEq]
      funext i; fin_cases i
      · exact hagree (0#u64, dvB) (by simp [ex1After, ex1Inst])
      · exact hagree (1#u64, dvB) (by simp [ex1After, ex1Inst]))
  exact ⟨_, rfl, hbridge.1 htr_red, hbridge.2.1 htr_rel,
    hbridge.2.2.1 htr_sobj htr_rel, hbridge.2.2.2.1 htr_tobj htr_red,
    hbridge.2.2.2.2.1 htr_srt htr_rel, hbridge.2.2.2.2.2 htr_trt htr_red⟩

/-! ## Example 5: Non-Empty `fixed_values`, Derived Fix (`Determined`), and Non-Trivial `hrelax` -/

/-- Partially evaluated one-hot instance: `v0 = 1` already in `fixed_values`,
remaining row `v1 = 0` (`EqualToZero`), objective `2 * v1`. -/
def ex5Inst : instance.Instance ℚ :=
  { sense := .Minimize
    objective := lin [(1#u64, 2)] (by decide) 0
    decision_variables := ⟨[(0#u64, dvB), (1#u64, dvB)], by decide⟩
    fixed_values := ⟨[(0#u64, 1)], by decide⟩
    dependencies := ⟨[], by decide⟩
    constraints := ⟨[(0#u64, ⟨.EqualToZero, lin [(1#u64, 1)] (by decide) 0⟩)], by decide⟩
    indicator_constraints := ⟨[], by decide⟩
    one_hot_constraints := ⟨[], by decide⟩
    sos1_constraints := ⟨[], by decide⟩
    next_constraint_id := some 1#u64 }

def ex5After : instance.Instance ℚ :=
  { ex5Inst with
    objective := lin [] (by decide) 0
    fixed_values := ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩
    constraints := ⟨[(0#u64, ⟨.EqualToZero, lin [] (by decide) 0⟩)], by decide⟩ }

def ex5Report : collections.OrderedMap id.ConstraintID
    (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)) :=
  ⟨[(0#u64, .Determined)], by decide⟩

private theorem ex5_hostInvariants : HostInvariants ex5Inst := by
  refine
    { obj_vars := by intro p hp; simp [ex5Inst, lin] at hp; subst hp; simp [ex5Inst]
      fv_vars := by intro p hp; simp [ex5Inst] at hp; subst hp; simp [ex5Inst]
      deps_wf := by intro _ h; cases h
      cons_vars := by
        intro p hp t ht
        simp [ex5Inst] at hp; subst hp
        simp [lin] at ht; subst ht; simp [ex5Inst]
      ind_vars := by intro _ h; cases h
      oh_vars := by intro _ h; cases h
      sos1_vars := by intro _ h; cases h
      obj_unfixed := by
        intro p hp v hq
        simp [ex5Inst, lin] at hp; subst hp
        simp [ex5Inst] at hq
      cons_unfixed := by
        intro p hp t ht v hq
        simp [ex5Inst] at hp; subst hp
        simp [lin] at ht; subst ht
        simp [ex5Inst] at hq
      ind_unfixed := by intro _ h; cases h
      oh_unfixed := by intro _ h; cases h
      sos1_unfixed := by intro _ h; cases h
      obj_nodep := by intro _ _ _ h; cases h
      cons_nodep := by intro _ _ _ _ _ h; cases h
      ind_nodep := by intro _ h; cases h
      oh_nodep := by intro _ h; cases h
      sos1_nodep := by intro _ h; cases h
      disj_ind_cons := by intro _ h; cases h
      disj_oh_cons := by intro _ h; cases h
      disj_oh_ind := by intro _ h; cases h
      disj_sos1_cons := by intro _ h; cases h
      disj_sos1_ind := by intro _ h; cases h
      disj_sos1_oh := by intro _ h; cases h
      next_id_bound := by
        intro nxt hnxt
        simp [ex5Inst] at hnxt; subst hnxt
        refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩
        intro p hp; simp [ex5Inst] at hp; subst hp; decide }

theorem ex5_wellFormed : WellFormed ex5Inst := by
  refine ⟨?_, ?_, ?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h),
    hostInvariants_to_from_full_parts ex5_hostInvariants, ?_⟩
  · intro p hp; simp [ex5Inst, lin] at hp; subst hp; norm_num
  · intro p hp; simp [ex5Inst, dvB] at hp; rcases hp with rfl | rfl <;> simp [ValidBound]
  · intro p hp; simp [ex5Inst] at hp; subst hp
    intro t ht; simp [lin] at ht; subst ht; norm_num
  · intro p hp dv hdv
    simp [ex5Inst] at hp; subst hp
    simp [ex5Inst] at hdv; subst hdv
    simp [dvB, DomainHolds, BoundHolds]

theorem ex5_feasible_and_fixed_nonempty :
    ex5Inst.fixed_values.entries ≠ [] ∧ ∃ x : Assignment, FullFeasible ex5Inst x := by
  refine ⟨by simp [ex5Inst], fun v => if v = 0#u64 then 1 else 0, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · intro p hp; simp [ex5Inst] at hp
    rcases hp with rfl | rfl <;> simp [dvB, DomainHolds, BoundHolds]
  · intro p hp; simp [ex5Inst] at hp; subst hp; rfl
  · intro _ h; cases h
  · intro p hp; simp [ex5Inst] at hp; subst hp
    simp [ConstraintHolds, EqualityHolds, evalLinear, lin]
  · intro _ h; cases h
  · intro _ h; cases h
  · intro _ h; cases h

private theorem usize_zero_sat_add_one :
    core.num.Usize.saturating_add 0#usize 1#usize = 1#usize := by
  have h1le : (1 : Nat) ≤ Usize.max := by
    have h := (1#usize : Std.Usize).hBounds
    have h1 : (1#usize : Std.Usize).val = 1 := by simp
    rw [h1] at h; simp only [Usize.max, Usize.numBits]; omega
  apply UScalar.eq_of_val_eq
  simp only [core.num.Usize.saturating_add, UScalar.saturating_add]
  have h0 : (0#usize : Std.Usize).val = 0 := by simp
  have h1 : (1#usize : Std.Usize).val = 1 := by simp
  have hmin : min (UScalar.max UScalarTy.Usize) 1 = 1 := by
    simp only [UScalar.max, Usize.max, Usize.numBits] at h1le ⊢; omega
  simp only [h0, h1, show (0 : Nat) + 1 = 1 by rfl, hmin]
  have hlt := (1#usize : Std.Usize).hBounds
  rw [h1] at hlt
  simp only [UScalar.val, BitVec.toNat_ofNat]
  exact Nat.mod_eq_of_lt hlt

private theorem usize_one_sat_add_one :
    core.num.Usize.saturating_add 1#usize 1#usize = 2#usize := by
  have h2le : (2 : Nat) ≤ Usize.max := by
    have h := (2#usize : Std.Usize).hBounds
    have h2 : (2#usize : Std.Usize).val = 2 := by simp
    rw [h2] at h; simp only [Usize.max, Usize.numBits]; omega
  apply UScalar.eq_of_val_eq
  simp only [core.num.Usize.saturating_add, UScalar.saturating_add]
  have h1 : (1#usize : Std.Usize).val = 1 := by simp
  have h2 : (2#usize : Std.Usize).val = 2 := by simp
  have hmin : min (UScalar.max UScalarTy.Usize) 2 = 2 := by
    simp only [UScalar.max, Usize.max, Usize.numBits] at h2le ⊢; omega
  simp only [h1, h2, show (1 : Nat) + 1 = 2 by rfl, hmin]
  have hlt := (2#usize : Std.Usize).hBounds
  rw [h2] at hlt
  simp only [UScalar.val, BitVec.toNat_ofNat]
  exact Nat.mod_eq_of_lt hlt

private theorem usize_two_sat_add_one :
    core.num.Usize.saturating_add 2#usize 1#usize = 3#usize := by
  have h3le : (3 : Nat) ≤ Usize.max := by
    have h := (3#usize : Std.Usize).hBounds
    have h3 : (3#usize : Std.Usize).val = 3 := by simp
    rw [h3] at h; simp only [Usize.max, Usize.numBits]; omega
  apply UScalar.eq_of_val_eq
  simp only [core.num.Usize.saturating_add, UScalar.saturating_add]
  have h2 : (2#usize : Std.Usize).val = 2 := by simp
  have h1 : (1#usize : Std.Usize).val = 1 := by simp
  have h3 : (3#usize : Std.Usize).val = 3 := by simp
  have hmin : min (UScalar.max UScalarTy.Usize) 3 = 3 := by
    simp only [UScalar.max, Usize.max, Usize.numBits] at h3le ⊢; omega
  simp only [h2, h1, h3, show (2 : Nat) + 1 = 3 by rfl, hmin]
  have hlt := (3#usize : Std.Usize).hBounds
  rw [h3] at hlt
  simp only [UScalar.val, BitVec.toNat_ofNat]
  exact Nat.mod_eq_of_lt hlt

private theorem ex5_plan_eval :
    promotion.plan_reify_and_promote_one_hot ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex5Inst ex1Req exactTol =
      ok (.Ok {
        outcomes := ⟨[(0#u64, .LeftRegular)], by decide⟩
        promotions := alloc.vec.Vec.new _
        derived_fixes := ⟨[(1#u64, 0)], by decide⟩ }) := by
  unfold promotion.plan_reify_and_promote_one_hot
  have hrow : promotion.reify_one_hot_row ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex5Inst 0#u64 ⟨[0#u64, 1#u64], by decide⟩ exactTol =
      ok (.LeftRegular ⟨[(1#u64, 0)], by decide⟩) := by
    unfold promotion.reify_one_hot_row
    have hany : promotion.any_member_fixed ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex5Inst ⟨[0#u64, 1#u64], by decide⟩ = ok true := by
      unfold promotion.any_member_fixed collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.any_member_fixed_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex5Inst, mapLookup,
        ratScalar, ratClone, core.option.Option.is_some, Option.isSome, ↓reduceIte]
    rw [hany, bind_ok, if_pos rfl]
    have hrr : (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).regular_row
        ex5Inst 0#u64 = ok (.Linear ⟨.EqualToZero, lin [(1#u64, 1)] (by decide) 0⟩) := by
      have h := (instance_view_consistent ex5Inst).2.2.2.1 0#u64
      simpa [ex5Inst, mapLookup] using h
    rw [hrr, bind_ok]
    unfold constraint.Constraint.impl.equality constraint.Constraint.impl.function
    simp only [core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
      constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant, decide_true, bind_ok, Bind.bind,
      not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
    have hcard : promotion.check_cardinality ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex5Inst 0#u64 (lin [(1#u64, 1)] (by decide) 0) ⟨[0#u64, 1#u64], by decide⟩ exactTol =
        ok (.Ok (⟨[1#u64], by decide⟩, 1#usize)) := by
      unfold promotion.check_cardinality tolerance.Tolerance.impl.eps
      simp only [exactTol, ratScalar, bind_ok,
        show (0 : ℚ) + 0 < 1 by norm_num, decide_true, ↓reduceIte]
      unfold promotion.scan_cardinality_members collections.OrderedSet.new
        collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex5Inst, mapLookup,
        decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
        decision_variable.Kind.Insts.CoreCloneClone.clone,
        bound.Bound.Insts.CoreCloneClone.clone,
        decision_variable.DecisionVariable.impl.kind,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, dvB, ratClone,
        show (1 : ℚ) ≠ 0 by norm_num, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte,
        usize_zero_sat_add_one, lift]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
        decision_variable.Kind.Insts.CoreCloneClone.clone,
        bound.Bound.Insts.CoreCloneClone.clone,
        decision_variable.DecisionVariable.impl.kind,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant,
        collections.OrderedSet.insert, setInsertList,
        decide_true, ↓reduceIte]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch,
        linear.Linear.impl.terms, promotion.terms_keys_eq_set,
        collections.OrderedMap.iter, collections.OrderedSet.iter, lin]
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, Bind.bind, uncurry_apply_pair,
        core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        id.VariableID.Insts.CoreCmpPartialEqVariableID.eq, decide_true,
        not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair, ↓reduceIte]
    rw [hcard, bind_ok]
    unfold linear.Linear.constant_term linear.Linear.impl.terms collections.OrderedMap.iter
      collections.MapIter.next coefficient.Coefficient.value
      promotion.check_common_coeff promotion.check_common_coeff_loop
    simp only [lin, variableID_from_raw, ratScalar, ratClone, bind_ok, uncurry_apply_pair,
      decide_true, decide_false, Bool.false_eq_true, ↓reduceIte,
      show ¬ ((0 : ℚ) = -(1 : ℚ)) by norm_num,
      tolerance.Tolerance.approx_is_zero, tolerance.Tolerance.approx_eq, exactTol,
      show (1 : ℚ) - 0 = 1 by norm_num, show |(1 : ℚ)| = 1 by norm_num,
      show ¬ ((1 : ℚ) ≤ 0) by norm_num]
    unfold collections.OrderedMap.iter collections.MapIter.next coefficient.Coefficient.value
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, decide_true, ↓reduceIte]
    unfold promotion.check_common_coeff_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, ↓reduceIte]
    unfold promotion.stage_zeros_for_live collections.OrderedMap.new collections.OrderedSet.iter
    simp only [bind_ok]
    unfold promotion.stage_zeros_for_live_loop collections.SetIter.next
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
      instance.Instance.Insts.Ommx_corePromotionPromotionView,
      instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
      collections.OrderedMap.get, variableID_raw_id, ex5Inst, mapLookup,
      show (0#u64 : Std.U64) ≠ 1#u64 by decide,
      show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
      ↓reduceIte,
      decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
      decision_variable.Kind.Insts.CoreCloneClone.clone,
      bound.Bound.Insts.CoreCloneClone.clone, dvB]
    have hchk : decision_variable.DecisionVariable.check_value_consistency ratScalar dvB 0 exactTol =
        ok true :=
      check_value_consistency_of_domain (by simp [dvB, DomainHolds, BoundHolds])
    dsimp only [ratScalar, ratClone, dvB, exactTol] at hchk
    rw [hchk, bind_ok, if_pos rfl]
    unfold collections.OrderedMap.insert
    simp only [variableID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
    unfold promotion.stage_zeros_for_live_loop collections.SetIter.next
    simp only [bind_ok, uncurry_apply_pair]
  have hreq : promotion.reify_one_hot_requests ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex5Inst ex1Req exactTol =
      ok (⟨[], by decide⟩, ⟨[(0#u64, .LeftRegular)], by decide⟩,
        alloc.vec.Vec.from [(0#u64, ⟨[(1#u64, 0)], by decide⟩)] (by simpa using one_le_usize_max)) := by
    unfold promotion.reify_one_hot_requests collections.OrderedSet.new collections.OrderedMap.new
      collections.OrderedMap.iter
    simp only [bind_ok]
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
    simp only [ex1Req, constraintID_from_raw, bind_ok, uncurry_apply_pair]
    rw [hrow, bind_ok]
    unfold collections.OrderedMap.insert collections.OrderedMap.is_empty
    simp only [constraintID_raw_id, mapInsertList, List.isEmpty, Bool.false_eq_true, ↓reduceIte,
      bind_ok, uncurry_apply_pair, vec_push_singleton]
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
  rw [hreq, bind_ok]; simp only [uncurry_apply_pair]
  have hnat : promotion.plan_promote_one_hot ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex5Inst ⟨[], by decide⟩ = ok ⟨[], by decide⟩ := by
    unfold promotion.plan_promote_one_hot promotion.check_one_hot_candidates
      collections.OrderedMap.new collections.OrderedSet.iter
    simp only [bind_ok]
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next
    simp only [bind_ok, uncurry_apply_pair,
      instance.Instance.Insts.Ommx_corePromotionPromotionView,
      instance.Instance.Insts.Ommx_corePromotionPromotionView.next_constraint_id,
      ex5Inst, advance_next_id_check_zero, ↓reduceIte]
    unfold promotion.allocate_one_hot_ids collections.OrderedMap.new collections.OrderedMap.iter
    simp only [bind_ok]
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
  rw [hnat, bind_ok]
  unfold promotion.fold_native_one_hot_plan collections.OrderedMap.iter
  simp only [bind_ok]
  unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair]
  unfold promotion.merge_derived_fixes collections.OrderedMap.new
  simp only [bind_ok]
  unfold promotion.merge_derived_fixes_loop
  let v5 : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ) :=
    alloc.vec.Vec.from [(0#u64, ⟨[(1#u64, 0)], by decide⟩)] (by simpa using one_le_usize_max)
  have hv5_val : v5.val = [(0#u64, ⟨[(1#u64, 0)], by decide⟩)] := rfl
  have hlt01 : (0#usize : Std.Usize) < alloc.vec.Vec.len v5 := by
    rw [UScalar.lt_equiv]; simp [hv5_val]
  rw [show alloc.vec.Vec.from [(0#u64, (⟨[(1#u64, (0 : ℚ))], by decide⟩ : collections.OrderedMap id.VariableID ℚ))]
      (by simpa using one_le_usize_max) = v5 from rfl]
  rw [if_pos hlt01]
  rw [vec_index_eq_ok v5 0#usize (by simp [hv5_val]), bind_ok]
  have hget0 : v5.val[(0#usize : Std.Usize).val]'(by simp [hv5_val]) =
      (0#u64, ⟨[(1#u64, 0)], by decide⟩) := by simp [hv5_val]
  rw [hget0]
  simp only [uncurry_apply_pair]
  have hrej : promotion.is_outcome_rejected
      (⟨[(0#u64, promotion.ReifiedPromotion.LeftRegular)], by decide⟩ :
        collections.OrderedMap id.ConstraintID
          (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
      0#u64 = ok false := by
    unfold promotion.is_outcome_rejected collections.OrderedMap.get
    simp [constraintID_raw_id, mapLookup]
  rw [hrej, bind_ok]
  simp only [Bool.false_eq_true, ↓reduceIte]
  unfold promotion.merge_one_local_map collections.OrderedMap.iter
  simp only [bind_ok]
  unfold promotion.merge_one_local_map_loop collections.MapIter.next
  simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
    instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
    collections.OrderedMap.get, variableID_raw_id, ex5Inst, mapLookup,
    show (0#u64 : Std.U64) ≠ 1#u64 by decide,
    show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
    ↓reduceIte,
    decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
    decision_variable.Kind.Insts.CoreCloneClone.clone,
    bound.Bound.Insts.CoreCloneClone.clone, dvB, ratScalar, ratClone]
  have hchk0 : decision_variable.DecisionVariable.check_value_consistency ratScalar dvB 0 exactTol =
      ok true :=
    check_value_consistency_of_domain (by simp [dvB, DomainHolds, BoundHolds])
  dsimp only [ratScalar, ratClone, dvB] at hchk0
  rw [hchk0, bind_ok, if_pos rfl]
  unfold promotion.check_derived_fix_conflict collections.OrderedMap.get
  simp only [variableID_raw_id, mapLookup, bind_ok, core.result.Result.Insts.CoreOpsTry.branch,
    collections.OrderedMap.insert, mapInsertList, uncurry_apply_pair]
  unfold promotion.merge_one_local_map_loop collections.MapIter.next
  simp only [bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch,
    usize_zero_add_one]
  unfold promotion.merge_derived_fixes_loop
  rw [if_neg (by rw [UScalar.lt_equiv]; simp [hv5_val])]
  simp only [bind_ok]

/-- Concrete witness with non-empty `fixed_values` (`v0 = 1`), derived fix
(`v1 = 0`), `.Determined` upgrade, `WellFormed` preservation, and a strictly
stronger `HostFeasible` predicate (`x 99 = 42`) instantiating
`Spec.plan_reify_one_hot_view_sound`. -/
theorem ex5_reify_derived_fix_determined_and_host_sound :
    instance.Instance.reify_and_promote_one_hot ratScalar ex5Inst ex1Req exactTol =
      ok (.Ok (ex5After, ex5Report)) ∧
    (1#u64, (0 : ℚ)) ∈ ex5After.fixed_values.entries ∧
    WellFormed ex5After ∧
    (∀ x : Assignment, (FullFeasible ex5Inst x ∧ x 99#u64 = 42) → x 1#u64 = 0) := by
  have hreify : instance.Instance.reify_and_promote_one_hot ratScalar ex5Inst ex1Req exactTol =
      ok (.Ok (ex5After, ex5Report)) := by
    unfold instance.Instance.reify_and_promote_one_hot
    rw [ex5_plan_eval, bind_ok]
    dsimp only
    unfold instance.plan_has_sub_tol_source instance.plan_has_sub_tol_source_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, alloc.vec.Vec.deref, alloc.vec.Vec.new])]
    simp only [bind_ok]
    unfold instance.commit_one_hot_promotions instance.commit_one_hot_promotions_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, alloc.vec.Vec.deref, alloc.vec.Vec.new])]
    simp only [bind_ok, uncurry_apply_pair]
    unfold collections.OrderedMap.is_empty
    simp only [List.isEmpty, Bool.false_eq_true, ↓reduceIte, bind_ok]
    have happly : instance.Instance.apply_derived_fixes ratScalar ex5Inst
        ⟨[(1#u64, 0)], by decide⟩ exactTol false = ok (.Ok ex5After) := by
      unfold instance.Instance.apply_derived_fixes
      have hval : instance.validate_incoming_fixes ratScalar ex5Inst.decision_variables
          ex5Inst.fixed_values ⟨[(1#u64, 0)], by decide⟩ exactTol = ok (.Ok ()) := by
        unfold instance.validate_incoming_fixes collections.OrderedMap.iter
        simp only [bind_ok]
        unfold instance.validate_incoming_fixes_loop collections.MapIter.next
          instance.is_variable_value_consistent collections.OrderedMap.get
        simp only [variableID_from_raw, variableID_raw_id, ex5Inst, mapLookup, bind_ok,
          uncurry_apply_pair,
          show (0#u64 : Std.U64) ≠ 1#u64 by decide,
          show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
          check_value_consistency_of_domain
            (by simp [dvB, DomainHolds, BoundHolds] : DomainHolds dvB 0), ↓reduceIte]
        unfold instance.validate_incoming_fixes_loop collections.MapIter.next
        simp only [bind_ok, uncurry_apply_pair]
      rw [hval, bind_ok]
      have hlen : collections.OrderedMap.len id.VariableID.Insts.Ommx_coreIdIdKey
          ex5Inst.decision_variables = ok 2#usize := by
        unfold collections.OrderedMap.len
        simp only [ex5Inst, show ([(0#u64, dvB), (1#u64, dvB)] : List _).length = 2 by rfl,
          two_le_usize_cMax, ↓reduceDIte, usize_ofNat_two]
      rw [hlen, bind_ok]
      simp only [usize_two_sat_add_one, lift, bind_ok]
      rw [orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone ratScalar.corecloneCloneInst
        (fun _ => rfl), bind_ok]
      have hfp : instance.propagate_fixed_point ratScalar
          { one_hots := ex5Inst.one_hot_constraints
            sos1s := ex5Inst.sos1_constraints
            indicators := ex5Inst.indicator_constraints
            constraints := ex5Inst.constraints
            next_id := ex5Inst.next_constraint_id
            expanded := ⟨[(1#u64, 0)], by decide⟩ } exactTol false 3#usize =
          ok (.Ok {
            one_hots := ex5Inst.one_hot_constraints
            sos1s := ex5Inst.sos1_constraints
            indicators := ex5Inst.indicator_constraints
            constraints := ex5Inst.constraints
            next_id := ex5Inst.next_constraint_id
            expanded := ⟨[(1#u64, 0)], by decide⟩ }) := by
        unfold instance.propagate_fixed_point instance.propagate_fixed_point_loop
        rw [if_pos (by decide)]
        unfold instance.propagate_one_hot_pass collections.OrderedMap.new collections.OrderedMap.iter
          instance.propagate_one_hot_pass_loop collections.MapIter.next
        simp only [ex5Inst, bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch]
        unfold instance.propagate_sos1_pass collections.OrderedMap.new collections.OrderedMap.iter
          instance.propagate_sos1_pass_loop collections.MapIter.next
        simp only [bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch]
        unfold instance.propagate_indicators_pass collections.OrderedMap.new collections.OrderedMap.iter
          instance.propagate_indicators_pass_loop collections.MapIter.next
        simp only [bind_ok, uncurry_apply_pair,
          Bool.false_eq_true, ↓reduceIte]
      rw [hfp, bind_ok]
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok]
      have hcom : instance.commit_expanded_fixed_values ratScalar ex5Inst.decision_variables
          ex5Inst.fixed_values ⟨[(1#u64, 0)], by decide⟩ exactTol false =
          ok (.Ok ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩) := by
        unfold instance.commit_expanded_fixed_values collections.OrderedMap.iter
        simp only [bind_ok]
        unfold instance.commit_expanded_fixed_values_loop collections.MapIter.next
          collections.OrderedMap.get
        simp only [variableID_from_raw, variableID_raw_id, ex5Inst, mapLookup, bind_ok,
          uncurry_apply_pair,
          show (0#u64 : Std.U64) ≠ 1#u64 by decide,
          show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
          ↓reduceIte]
        rw [check_value_consistency_of_domain
            (by simp [dvB, DomainHolds, BoundHolds] : DomainHolds dvB 0), bind_ok]
        simp only [↓reduceIte, collections.OrderedMap.insert, variableID_raw_id, mapInsertList,
          ratScalar, ratClone, bind_ok, uncurry_apply_pair,
          show (0#u64 : Std.U64) ≠ 1#u64 by decide,
          show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide]
        unfold instance.check_existing_expanded collections.OrderedMap.get
        simp only [variableID_raw_id, mapLookup, bind_ok, ↓reduceIte,
          show (0#u64 : Std.U64) ≠ 1#u64 by decide,
          show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide]
        unfold instance.commit_expanded_fixed_values_loop collections.MapIter.next
        simp only [bind_ok, uncurry_apply_pair]
      rw [hcom, bind_ok]
      simp only [bind_ok]
      have hnorm : instance.normalize_constant_dependencies ratScalar ex5Inst.decision_variables
          ex5Inst.dependencies ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩ exactTol =
          ok (.Ok (⟨[], by decide⟩, ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩)) := by
        unfold instance.normalize_constant_dependencies collections.OrderedMap.new
          collections.OrderedMap.iter
        simp only [bind_ok]
        unfold instance.normalize_constant_dependencies_loop collections.MapIter.next
        simp only [ex5Inst, bind_ok, uncurry_apply_pair]
      rw [hnorm, bind_ok]
      simp only [bind_ok, uncurry_apply_pair]
      have hpe_obj : linear.Linear.partial_evaluate ratScalar ex5Inst.objective
          ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩ = ok (.Ok (lin [] (by decide) 0)) := by
        unfold linear.Linear.partial_evaluate linear.partial_evaluate_terms
          collections.OrderedMap.new collections.OrderedMap.iter
        simp only [ex5Inst, lin, ratScalar, ratClone, bind_ok]
        unfold linear.partial_evaluate_terms_loop collections.MapIter.next collections.OrderedMap.get
          coefficient.Coefficient.value
        simp only [variableID_from_raw, variableID_raw_id, mapLookup,
          bind_ok, uncurry_apply_pair,
          show (0#u64 : Std.U64) ≠ 1#u64 by decide,
          show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
          show (2 : ℚ) * 0 = 0 by norm_num, show (0 : ℚ) + 0 = 0 by norm_num, ↓reduceIte]
        unfold linear.partial_evaluate_terms_loop collections.MapIter.next
        simp only [bind_ok, uncurry_apply_pair]
      rw [hpe_obj, bind_ok]
      dsimp only
      have hpe_cons : instance.partial_evaluate_constraints ratScalar ex5Inst.constraints
          ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩ =
          ok (.Ok ⟨[(0#u64, ⟨.EqualToZero, lin [] (by decide) 0⟩)], by decide⟩) := by
        unfold instance.partial_evaluate_constraints collections.OrderedMap.new
          collections.OrderedMap.iter
        simp only [bind_ok]
        unfold instance.partial_evaluate_constraints_loop collections.MapIter.next
          constraint.Constraint.impl.function constraint.Constraint.impl.equality
          constraint.Constraint.new
        simp only [ex5Inst, constraintID_from_raw, bind_ok, uncurry_apply_pair]
        have hpe1 : linear.Linear.partial_evaluate ratScalar (lin [(1#u64, 1)] (by decide) 0)
            ⟨[(0#u64, 1), (1#u64, 0)], by decide⟩ = ok (.Ok (lin [] (by decide) 0)) := by
          unfold linear.Linear.partial_evaluate linear.partial_evaluate_terms
            collections.OrderedMap.new collections.OrderedMap.iter
          simp only [lin, ratScalar, ratClone, bind_ok]
          unfold linear.partial_evaluate_terms_loop collections.MapIter.next collections.OrderedMap.get
            coefficient.Coefficient.value
          simp only [variableID_from_raw, variableID_raw_id, mapLookup,
            bind_ok, uncurry_apply_pair,
            show (0#u64 : Std.U64) ≠ 1#u64 by decide,
            show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
            show (1 : ℚ) * 0 = 0 by norm_num, show (0 : ℚ) + 0 = 0 by norm_num, ↓reduceIte]
          unfold linear.partial_evaluate_terms_loop collections.MapIter.next
          simp only [bind_ok, uncurry_apply_pair]
        rw [hpe1, bind_ok]
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok,
          collections.OrderedMap.insert, constraintID_raw_id, mapInsertList, uncurry_apply_pair]
        unfold instance.partial_evaluate_constraints_loop collections.MapIter.next
        simp only [bind_ok, uncurry_apply_pair]
      rw [hpe_cons, bind_ok]
      dsimp only
      have hlin : ∀ f, instance.check_linear_unfixed ratScalar (lin [] (by decide) 0) f = ok (.Ok ()) := by
        intro f
        unfold instance.check_linear_unfixed instance.check_linear_unfixed_loop
        simp only [lin, linear.Linear.impl.terms, collections.OrderedMap.iter,
          collections.MapIter.next, bind_ok, uncurry_apply_pair]
      unfold instance.check_no_fixed_active
      simp only [hlin, bind_ok, core.result.Result.Insts.CoreOpsTry.branch]
      unfold instance.check_constraints_unfixed instance.check_constraints_unfixed_loop
      simp only [collections.OrderedMap.iter, collections.MapIter.next, constraintID_from_raw,
        constraint.Constraint.impl.function, hlin, bind_ok, uncurry_apply_pair,
        core.result.Result.Insts.CoreOpsTry.branch]
      unfold instance.check_constraints_unfixed_loop
      simp only [collections.MapIter.next, bind_ok, uncurry_apply_pair]
      unfold instance.check_indicators_unfixed instance.check_indicators_unfixed_loop
        instance.check_one_hots_unfixed instance.check_one_hots_unfixed_loop
        instance.check_sos1s_unfixed instance.check_sos1s_unfixed_loop
      simp only [ex5Inst, collections.OrderedMap.iter, collections.MapIter.next, bind_ok,
        uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch, ex5After]
    rw [happly, bind_ok]
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok]
    have hdet : promotion.is_one_hot_determined ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex5After ⟨[0#u64, 1#u64], by decide⟩ = ok true := by
      unfold promotion.is_one_hot_determined collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.is_one_hot_determined_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex5After, mapLookup,
        ratScalar, ratClone, core.option.Option.is_none, Option.isNone,
        Bool.false_eq_true, ↓reduceIte]
      unfold promotion.is_one_hot_determined_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        core.option.Option.is_none, Option.isNone, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.is_one_hot_determined_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair]
    unfold instance.upgrade_determined_outcomes collections.OrderedMap.new
      collections.OrderedMap.iter
    simp only [bind_ok]
    unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next
      collections.OrderedMap.get
    simp only [constraintID_from_raw, constraintID_raw_id, ex1Req, mapLookup, ↓reduceIte,
      bind_ok, uncurry_apply_pair]
    rw [hdet, bind_ok]
    simp only [↓reduceIte, collections.OrderedMap.insert, constraintID_raw_id, mapInsertList,
      bind_ok, uncurry_apply_pair]
    unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, ex5Report]
  have hwf_after := Spec.reify_promote_one_hot_preserves_wellFormed ex5_wellFormed ex1Req hreify
  have hhost := Spec.plan_reify_one_hot_view_sound
    (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar) ex5Inst ex5Inst
    (fun x => FullFeasible ex5Inst x ∧ x 99#u64 = 42) (fun _ h => h.1)
    (instance_view_consistent ex5Inst) ex5_wellFormed ex1Req ex5_plan_eval
  exact ⟨hreify, by simp [ex5After], hwf_after,
    fun x hx => hhost.2.1 (1#u64, 0) (by simp) x hx⟩

/-! ## Example 6: Non-Empty `fixed_values` Returning `Infeasible` -/

/-- Partially evaluated one-hot instance with two variables fixed to `1`
(`v0 = 1, v1 = 1` in `fixed_values`) and remaining row `v2 + 1 = 0`. -/
def ex6Inst : instance.Instance ℚ :=
  { sense := .Minimize
    objective := lin [(2#u64, 1)] (by decide) 0
    decision_variables := ⟨[(0#u64, dvB), (1#u64, dvB), (2#u64, dvB)], by decide⟩
    fixed_values := ⟨[(0#u64, 1), (1#u64, 1)], by decide⟩
    dependencies := ⟨[], by decide⟩
    constraints := ⟨[(0#u64, ⟨.EqualToZero, lin [(2#u64, 1)] (by decide) 1⟩)], by decide⟩
    indicator_constraints := ⟨[], by decide⟩
    one_hot_constraints := ⟨[], by decide⟩
    sos1_constraints := ⟨[], by decide⟩
    next_constraint_id := some 1#u64 }

def ex6Req : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID) :=
  ⟨[(0#u64, ⟨[0#u64, 1#u64, 2#u64], by decide⟩)], by decide⟩

def ex6Report : collections.OrderedMap id.ConstraintID
    (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)) :=
  ⟨[(0#u64, .Infeasible 0#u64)], by decide⟩

private theorem ex6_hostInvariants : HostInvariants ex6Inst := by
  refine
    { obj_vars := by intro p hp; simp [ex6Inst, lin] at hp; subst hp; simp [ex6Inst]
      fv_vars := by intro p hp; simp [ex6Inst] at hp; rcases hp with rfl | rfl <;> simp [ex6Inst]
      deps_wf := by intro _ h; cases h
      cons_vars := by
        intro p hp t ht
        simp [ex6Inst] at hp; subst hp
        simp [lin] at ht; subst ht; simp [ex6Inst]
      ind_vars := by intro _ h; cases h
      oh_vars := by intro _ h; cases h
      sos1_vars := by intro _ h; cases h
      obj_unfixed := by
        intro p hp v hq
        simp [ex6Inst, lin] at hp; subst hp
        simp [ex6Inst] at hq
      cons_unfixed := by
        intro p hp t ht v hq
        simp [ex6Inst] at hp; subst hp
        simp [lin] at ht; subst ht
        simp [ex6Inst] at hq
      ind_unfixed := by intro _ h; cases h
      oh_unfixed := by intro _ h; cases h
      sos1_unfixed := by intro _ h; cases h
      obj_nodep := by intro _ _ _ h; cases h
      cons_nodep := by intro _ _ _ _ _ h; cases h
      ind_nodep := by intro _ h; cases h
      oh_nodep := by intro _ h; cases h
      sos1_nodep := by intro _ h; cases h
      disj_ind_cons := by intro _ h; cases h
      disj_oh_cons := by intro _ h; cases h
      disj_oh_ind := by intro _ h; cases h
      disj_sos1_cons := by intro _ h; cases h
      disj_sos1_ind := by intro _ h; cases h
      disj_sos1_oh := by intro _ h; cases h
      next_id_bound := by
        intro nxt hnxt
        simp [ex6Inst] at hnxt; subst hnxt
        refine ⟨?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h)⟩
        intro p hp; simp [ex6Inst] at hp; subst hp; decide }

theorem ex6_wellFormed : WellFormed ex6Inst := by
  refine ⟨?_, ?_, ?_, (by intro _ h; cases h), (by intro _ h; cases h), (by intro _ h; cases h),
    hostInvariants_to_from_full_parts ex6_hostInvariants, ?_⟩
  · intro p hp; simp [ex6Inst, lin] at hp; subst hp; norm_num
  · intro p hp; simp [ex6Inst, dvB] at hp
    rcases hp with rfl | rfl | rfl <;> simp [ValidBound]
  · intro p hp; simp [ex6Inst] at hp; subst hp
    intro t ht; simp [lin] at ht; subst ht; norm_num
  · intro p hp dv hdv
    simp [ex6Inst] at hp
    rcases hp with rfl | rfl <;> (simp [ex6Inst] at hdv; subst hdv; simp [dvB, DomainHolds, BoundHolds])

private theorem usize_one_add_one : (1#usize : Std.Usize) + 1#usize = ok 2#usize := by
  have h2le : (2 : Nat) ≤ Usize.max := by
    have h := (2#usize : Std.Usize).hBounds
    have h2 : (2#usize : Std.Usize).val = 2 := by simp
    rw [h2] at h; simp only [Usize.max, Usize.numBits]; omega
  rcases usize_add_one_eq_ok 1#usize (by simp : (1#usize).val < 2) h2le with ⟨i2, heq, hval⟩
  have hi2 : i2 = 2#usize := UScalar.eq_of_val_eq (by simpa using hval)
  rwa [hi2] at heq

/-- Concrete witness with non-empty `fixed_values` (`v0 = 1, v1 = 1`) where
`reify_and_promote_one_hot` returns per-request `.Infeasible 0#u64` and
instantiates `Spec.reify_promote_one_hot_infeasible_honest`. -/
theorem ex6_reify_infeasible_and_honest :
    ex6Inst.fixed_values.entries ≠ [] ∧
    instance.Instance.reify_and_promote_one_hot ratScalar ex6Inst ex6Req exactTol =
      ok (.Ok (ex6Inst, ex6Report)) ∧
    (∀ x : Assignment, ¬ FullFeasible ex6Inst x) := by
  have hrow : promotion.reify_one_hot_row ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex6Inst 0#u64 ⟨[0#u64, 1#u64, 2#u64], by decide⟩ exactTol =
      ok (.Infeasible 0#u64) := by
    unfold promotion.reify_one_hot_row
    have hany : promotion.any_member_fixed ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex6Inst ⟨[0#u64, 1#u64, 2#u64], by decide⟩ = ok true := by
      unfold promotion.any_member_fixed collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.any_member_fixed_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex6Inst, mapLookup,
        ratScalar, ratClone, core.option.Option.is_some, Option.isSome, ↓reduceIte]
    rw [hany, bind_ok, if_pos rfl]
    have hrr : (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).regular_row
        ex6Inst 0#u64 = ok (.Linear ⟨.EqualToZero, lin [(2#u64, 1)] (by decide) 1⟩) := by
      have h := (instance_view_consistent ex6Inst).2.2.2.1 0#u64
      simpa [ex6Inst, mapLookup] using h
    rw [hrr, bind_ok]
    unfold constraint.Constraint.impl.equality constraint.Constraint.impl.function
    simp only [core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
      constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant, decide_true, bind_ok, Bind.bind,
      not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
    have hcard : promotion.check_cardinality ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex6Inst 0#u64 (lin [(2#u64, 1)] (by decide) 1) ⟨[0#u64, 1#u64, 2#u64], by decide⟩ exactTol =
        ok (.Ok (⟨[2#u64], by decide⟩, 2#usize)) := by
      unfold promotion.check_cardinality tolerance.Tolerance.impl.eps
      simp only [exactTol, ratScalar, bind_ok,
        show (0 : ℚ) + 0 < 1 by norm_num, decide_true, ↓reduceIte]
      unfold promotion.scan_cardinality_members collections.OrderedSet.new
        collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, ex6Inst, mapLookup,
        decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
        decision_variable.Kind.Insts.CoreCloneClone.clone,
        bound.Bound.Insts.CoreCloneClone.clone,
        decision_variable.DecisionVariable.impl.kind,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant, dvB, ratClone,
        show (1 : ℚ) ≠ 0 by norm_num, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte,
        usize_zero_sat_add_one, lift]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 1#u64 by decide,
        show ¬ ((1#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
        decision_variable.Kind.Insts.CoreCloneClone.clone,
        bound.Bound.Insts.CoreCloneClone.clone,
        decision_variable.DecisionVariable.impl.kind,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant,
        show (1 : ℚ) ≠ 0 by norm_num, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte,
        usize_one_sat_add_one, lift]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value,
        collections.OrderedMap.get, variableID_raw_id, mapLookup,
        show (0#u64 : Std.U64) ≠ 2#u64 by decide, show (1#u64 : Std.U64) ≠ 2#u64 by decide,
        show ¬ ((2#u64 : Std.U64).val < (0#u64 : Std.U64).val) by decide,
        show ¬ ((2#u64 : Std.U64).val < (1#u64 : Std.U64).val) by decide,
        decision_variable.DecisionVariable.Insts.CoreCloneClone.clone,
        decision_variable.Kind.Insts.CoreCloneClone.clone,
        bound.Bound.Insts.CoreCloneClone.clone,
        decision_variable.DecisionVariable.impl.kind,
        decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
        decision_variable.Kind.read_discriminant,
        collections.OrderedSet.insert, setInsertList,
        decide_true, ↓reduceIte]
      unfold promotion.scan_cardinality_members_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair, core.result.Result.Insts.CoreOpsTry.branch,
        linear.Linear.impl.terms, promotion.terms_keys_eq_set,
        collections.OrderedMap.iter, collections.OrderedSet.iter, lin]
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
      simp only [variableID_from_raw, bind_ok, Bind.bind, uncurry_apply_pair,
        core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
        id.VariableID.Insts.CoreCmpPartialEqVariableID.eq, decide_true,
        not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair, ↓reduceIte]
    rw [hcard, bind_ok]
    unfold linear.Linear.constant_term linear.Linear.impl.terms collections.OrderedMap.iter
      collections.MapIter.next coefficient.Coefficient.value
      promotion.check_common_coeff promotion.check_common_coeff_loop
      collections.OrderedSet.len
    simp only [lin, variableID_from_raw, ratScalar, ratClone, bind_ok, uncurry_apply_pair,
      decide_false, Bool.false_eq_true, ↓reduceIte,
      show ¬ ((1 : ℚ) = -(1 : ℚ)) by norm_num,
      show (2#usize : Std.Usize) ≠ 1#usize by decide,
      show ([2#u64] : List Std.U64).length = 1 by rfl]
    have hms : promotion.may_satisfy_binary_sum ratScalar 1 1 1#usize exactTol = ok false := by
      unfold promotion.may_satisfy_binary_sum tolerance.Tolerance.approx_is_zero
        tolerance.Tolerance.approx_eq
      simp only [exactTol, ratScalar, bind_ok,
        show (1 : ℚ) - 0 = 1 by norm_num, show |(1 : ℚ)| = 1 by norm_num,
        show ¬ ((1 : ℚ) ≤ 0) by norm_num, decide_false, Bool.false_eq_true, ↓reduceIte]
      unfold promotion.may_satisfy_binary_sum_loop tolerance.Tolerance.impl.eps
      simp only [ratClone, bind_ok, show -(0 : ℚ) = 0 by norm_num]
      unfold promotion.may_satisfy_binary_sum_loop_loop
      rw [if_pos (by rw [UScalar.lt_equiv]; simp)]
      simp only [bind_ok,
        show (0 : ℚ) + 1 = 1 by norm_num, show (1 : ℚ) + 1 = 2 by norm_num,
        promotion.min_scalar, promotion.max_scalar, decide_true, ↓reduceIte,
        show (2 : ℚ) ≤ 2 by norm_num, tolerance.Tolerance.impl.eps,
        show ¬ ((2 : ℚ) ≤ 0) by norm_num, decide_false, Bool.false_eq_true, usize_zero_add_one]
      unfold promotion.may_satisfy_binary_sum_loop_loop
      rw [if_neg (by rw [UScalar.lt_equiv]; simp)]
    unfold collections.OrderedMap.iter collections.MapIter.next coefficient.Coefficient.value
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, decide_true, ↓reduceIte]
    unfold promotion.check_common_coeff_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair, ↓reduceIte]
    rw [dif_pos (one_le_usize_cMax), bind_ok, usize_ofNat_one]
    dsimp only [ratScalar, ratClone] at hms
    rw [hms, bind_ok]
    simp only [Bool.false_eq_true, ↓reduceIte]
  have hplan : promotion.plan_reify_and_promote_one_hot ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      ex6Inst ex6Req exactTol =
      ok (.Ok {
        outcomes := ex6Report
        promotions := alloc.vec.Vec.new _
        derived_fixes := ⟨[], by decide⟩ }) := by
    unfold promotion.plan_reify_and_promote_one_hot
    have hreq : promotion.reify_one_hot_requests ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex6Inst ex6Req exactTol =
        ok (⟨[], by decide⟩, ex6Report, alloc.vec.Vec.new _) := by
      unfold promotion.reify_one_hot_requests collections.OrderedSet.new collections.OrderedMap.new
        collections.OrderedMap.iter
      simp only [bind_ok]
      unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
      simp only [ex6Req, constraintID_from_raw, bind_ok, uncurry_apply_pair]
      rw [hrow, bind_ok]
      unfold collections.OrderedMap.insert
      simp only [constraintID_raw_id, mapInsertList, bind_ok, uncurry_apply_pair]
      unfold promotion.reify_one_hot_requests_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair, ex6Report]
    rw [hreq, bind_ok]; simp only [uncurry_apply_pair]
    have hnat : promotion.plan_promote_one_hot ratScalar
        (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
        ex6Inst ⟨[], by decide⟩ = ok ⟨[], by decide⟩ := by
      unfold promotion.plan_promote_one_hot promotion.check_one_hot_candidates
        collections.OrderedMap.new collections.OrderedSet.iter
      simp only [bind_ok]
      unfold promotion.check_one_hot_candidates_loop collections.SetIter.next
      simp only [bind_ok, uncurry_apply_pair,
        instance.Instance.Insts.Ommx_corePromotionPromotionView,
        instance.Instance.Insts.Ommx_corePromotionPromotionView.next_constraint_id,
        ex6Inst, advance_next_id_check_zero, ↓reduceIte]
      unfold promotion.allocate_one_hot_ids collections.OrderedMap.new collections.OrderedMap.iter
      simp only [bind_ok]
      unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next
      simp only [bind_ok, uncurry_apply_pair]
    rw [hnat, bind_ok]
    unfold promotion.fold_native_one_hot_plan collections.OrderedMap.iter
    simp only [bind_ok]
    unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
    unfold promotion.merge_derived_fixes collections.OrderedMap.new
    simp only [bind_ok]
    unfold promotion.merge_derived_fixes_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [alloc.vec.Vec.len, alloc.vec.Vec.new])]
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok]
  have hreify : instance.Instance.reify_and_promote_one_hot ratScalar ex6Inst ex6Req exactTol =
      ok (.Ok (ex6Inst, ex6Report)) := by
    unfold instance.Instance.reify_and_promote_one_hot
    rw [hplan, bind_ok]
    dsimp only
    unfold instance.plan_has_sub_tol_source instance.plan_has_sub_tol_source_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, alloc.vec.Vec.deref, alloc.vec.Vec.new])]
    simp only [bind_ok]
    unfold instance.commit_one_hot_promotions instance.commit_one_hot_promotions_loop
    rw [if_neg (by rw [UScalar.lt_equiv]; simp [Slice.len, alloc.vec.Vec.deref, alloc.vec.Vec.new])]
    simp only [bind_ok, uncurry_apply_pair]
    unfold collections.OrderedMap.is_empty
    simp only [List.isEmpty, ↓reduceIte, bind_ok]
    unfold instance.upgrade_determined_outcomes collections.OrderedMap.new
      collections.OrderedMap.iter
    simp only [bind_ok]
    unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next
    simp only [ex6Report, constraintID_from_raw, bind_ok, uncurry_apply_pair,
      promotion.ReifiedPromotion.Insts.CoreCloneClone.clone,
      id.ConstraintID.Insts.CoreCloneClone.clone,
      collections.OrderedMap.insert, constraintID_raw_id, mapInsertList]
    unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
  have hhonest := (Spec.reify_promote_one_hot_infeasible_honest ex6_wellFormed ex6Req).1
    ex6Inst ex6Report 0#u64 0#u64 hreify (by simp [ex6Report])
  exact ⟨by simp [ex6Inst], hreify, hhonest.1⟩

end OmmxCore.Proofs.Examples
