import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.OrderedMap
import Proofs.Linear
import Proofs.IndicatorBigM

/-!
# AI-Maintained Proofs for View-Generic One-Hot Reification and Promotion Planning

Proves `plan_reify_one_hot_view_sound` for any `V` satisfying `ViewConsistent`,
covering both `ommx_core::Instance` and `ommx`'s `OmmxPromotionView`.
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-! ## Basic helpers on `ℚ`, `DecisionVariable`, and `OneHotHolds` -/

theorem from_residual_err_eq {α β : Type} (e : β) :
    core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual α
      (core.convert.FromSame β) (core.result.Result.Err e) =
      ok (core.result.Result.Err e) := by
  simp [core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual,
    core.convert.FromSame.from]

private theorem is_allowed_row_false (cid card : id.ConstraintID)
    (u l : Option id.ConstraintID)
    (hne_c : cid ≠ card) (hne_u : u ≠ some cid) (hne_l : l ≠ some cid) :
    instance.is_allowed_row cid card u l = ok false := by
  unfold instance.is_allowed_row
  have hc : id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq cid card = ok false := by
    simp [id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, hne_c]
  rw [hc, bind_ok, if_neg (by decide)]
  cases u with
  | none =>
    cases l with
    | none => rfl
    | some lid =>
      have hl : cid ≠ lid := fun h => hne_l (by rw [h])
      simp [id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, hl]
  | some uid =>
    have hu : cid ≠ uid := fun h => hne_u (by rw [h])
    simp only [id.ConstraintID.Insts.CoreCmpPartialEqConstraintID.eq, hu, decide_false,
      bind_ok, Bool.false_eq_true, ↓reduceIte]
    cases l with
    | none => rfl
    | some lid =>
      have hl : cid ≠ lid := fun h => hne_l (by rw [h])
      simp [hl]

private theorem selector_in_other_constraints_false
    (it : List (Std.U64 × constraint.Constraint ℚ)) (s : id.VariableID)
    (card : id.ConstraintID) (u l : Option id.ConstraintID)
    (h : instance.selector_in_other_constraints_loop ratScalar it s card u l = ok false) :
    ∀ p ∈ it, p.1 ≠ card → u ≠ some p.1 → l ≠ some p.1 →
      ∀ q ∈ p.2.function.terms.entries, q.1 ≠ s := by
  induction it with
  | nil => intro _ hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨cid, c⟩
    unfold instance.selector_in_other_constraints_loop collections.MapIter.next at h
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at h
    rcases bind_eq_ok h with ⟨ballow, hallow, h⟩
    cases ballow with
    | true =>
      rw [if_pos rfl] at h
      intro p hp hnc hnu hnl q hq
      rcases List.mem_cons.mp hp with rfl | hp'
      · rw [is_allowed_row_false cid card u l hnc hnu hnl] at hallow
        exact absurd (ok_eq_ok_iff.mp hallow) (by decide)
      · exact ih h p hp' hnc hnu hnl q hq
    | false =>
      rw [if_neg (by decide)] at h
      unfold constraint.Constraint.impl.function linear.Linear.impl.terms
        collections.OrderedMap.contains_key at h
      simp only [variableID_raw_id, bind_ok] at h
      cases hlu : mapLookup s c.function.terms.entries with
      | some _ =>
        rw [hlu] at h; simp at h
      | none =>
        rw [hlu] at h; simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at h
        intro p hp hnc hnu hnl q hq
        rcases List.mem_cons.mp hp with rfl | hp'
        · intro heq
          have hmem : (s, q.2) ∈ c.function.terms.entries := by rw [← heq]; exact hq
          have := (mapLookup_eq_some_iff c.function.terms.sorted s q.2).mpr hmem
          rw [hlu] at this; cases this
        · exact ih h p hp' hnc hnu hnl q hq

private theorem selector_in_indicators_false
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ)) (s : id.VariableID)
    (h : instance.selector_in_indicators_loop ratScalar it s = ok false) :
    ∀ p ∈ it, p.2.indicator_variable ≠ s ∧ ∀ q ∈ p.2.function.terms.entries, q.1 ≠ s := by
  induction it with
  | nil => intro _ hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨iid, ic⟩
    unfold instance.selector_in_indicators_loop collections.MapIter.next
      indicator.IndicatorConstraint.impl.indicator_variable at h
    simp only [indicatorConstraintID_from_raw, bind_ok, uncurry_apply_pair,
      id.VariableID.Insts.CoreCmpPartialEqVariableID.eq] at h
    by_cases heq : ic.indicator_variable = s
    · rw [heq] at h; simp at h
    · simp only [heq, decide_false, Bool.false_eq_true, ↓reduceIte] at h
      unfold indicator.IndicatorConstraint.impl.function linear.Linear.impl.terms
        collections.OrderedMap.contains_key at h
      simp only [variableID_raw_id, bind_ok] at h
      cases hlu : mapLookup s ic.function.terms.entries with
      | some _ => rw [hlu] at h; simp at h
      | none =>
        rw [hlu] at h; simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at h
        intro p hp
        rcases List.mem_cons.mp hp with rfl | hp'
        · refine ⟨heq, fun q hq hqs => ?_⟩
          have := (mapLookup_eq_some_iff ic.function.terms.sorted s q.2).mpr (by rw [← hqs]; exact hq)
          rw [hlu] at this; cases this
        · exact ih h p hp'

private theorem selector_in_one_hots_false
    (it : List (Std.U64 × one_hot.OneHotConstraint)) (s : id.VariableID)
    (h : instance.selector_in_one_hots_loop it s = ok false) :
    ∀ p ∈ it, s ∉ p.2.variables.entries := by
  induction it with
  | nil => intro _ hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨oid, oh⟩
    unfold instance.selector_in_one_hots_loop collections.MapIter.next
      one_hot.OneHotConstraint.impl.variables collections.OrderedSet.contains at h
    simp only [oneHotConstraintID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at h
    by_cases hmem : s ∈ oh.variables.entries
    · have hc : oh.variables.entries.contains s = true := List.contains_iff_mem.mpr hmem
      rw [hc] at h; simp at h
    · have hc : oh.variables.entries.contains s = false :=
        Bool.eq_false_iff.mpr fun ht => hmem (List.contains_iff_mem.mp ht)
      rw [hc] at h; simp only [Bool.false_eq_true, ↓reduceIte] at h
      intro p hp
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact hmem
      · exact ih h p hp'

private theorem selector_in_sos1s_false
    (it : List (Std.U64 × sos1.Sos1Constraint)) (s : id.VariableID)
    (h : instance.selector_in_sos1s_loop it s = ok false) :
    ∀ p ∈ it, s ∉ p.2.variables.entries := by
  induction it with
  | nil => intro _ hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨sid, sos⟩
    unfold instance.selector_in_sos1s_loop collections.MapIter.next
      sos1.Sos1Constraint.impl.variables collections.OrderedSet.contains at h
    simp only [sos1ConstraintID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at h
    by_cases hmem : s ∈ sos.variables.entries
    · have hc : sos.variables.entries.contains s = true := List.contains_iff_mem.mpr hmem
      rw [hc] at h; simp at h
    · have hc : sos.variables.entries.contains s = false :=
        Bool.eq_false_iff.mpr fun ht => hmem (List.contains_iff_mem.mp ht)
      rw [hc] at h; simp only [Bool.false_eq_true, ↓reduceIte] at h
      intro p hp
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact hmem
      · exact ih h p hp'

private theorem bound_intersection_rat_total (b1 b2 : bound.Bound ℚ) :
    ∃ ob, bound.Bound.intersection ratScalar b1 b2 = ok ob ∧
      ∀ b, ob = some b → ValidBound b ∧ ∀ v, BoundHolds b v ↔ BoundHolds b1 v ∧ BoundHolds b2 v := by
  rcases b1 with ⟨l1, u1⟩; rcases b2 with ⟨l2, u2⟩
  unfold bound.Bound.intersection
  cases l1 <;> cases l2 <;> cases u1 <;> cases u2 <;>
    simp only [ratScalar_clone, ratScalar_le_ref, bind_ok]
  all_goals ((try split_ifs) <;> (try simp only [bind_ok]))
  all_goals (try split_ifs)
  all_goals
    refine ⟨_, rfl, fun b hb => ?_⟩
    cases hb <;> (
      simp only [ValidBound, BoundHolds, decide_eq_true_eq, not_le] at *;
      refine ⟨by trivial, fun v =>
        ⟨fun hv => ⟨⟨by first | trivial | linarith, by first | trivial | linarith⟩,
                    ⟨by first | trivial | linarith, by first | trivial | linarith⟩⟩,
         fun hv => ⟨by first | trivial | linarith, by first | trivial | linarith⟩⟩⟩)

theorem instance_view_consistent (inst : instance.Instance ℚ) :
    ViewConsistent (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar) inst inst := by
  refine ⟨?_, ?_, ?_, ?_, ?_, rfl, ?_⟩
  · intro v
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
      instance.Instance.Insts.Ommx_corePromotionPromotionView.decision_variable
      collections.OrderedMap.get
    simp only [variableID_raw_id, bind_ok]
    cases mapLookup v inst.decision_variables.entries with
    | none => rfl
    | some dv =>
      unfold decision_variable.DecisionVariable.Insts.CoreCloneClone.clone
        decision_variable.Kind.Insts.CoreCloneClone.clone
        bound.Bound.Insts.CoreCloneClone.clone
      cases dv with
      | mk k b =>
        cases b with
        | mk lo hi => cases lo <;> cases hi <;> simp
  · intro v
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
      instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value
      collections.OrderedMap.get
    simp only [variableID_raw_id, bind_ok]
    cases mapLookup v inst.fixed_values.entries <;> simp
  · refine ⟨fun v => ⟨(mapLookup v inst.dependencies.entries).isSome, ?_⟩, fun v hv => ?_⟩
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.is_dependent
        collections.OrderedMap.contains_key
      simp only [variableID_raw_id, bind_ok]
    · unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
        instance.Instance.Insts.Ommx_corePromotionPromotionView.is_dependent
        collections.OrderedMap.contains_key
      simp only [variableID_raw_id, bind_ok, hv]
  · intro cid
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
      instance.Instance.Insts.Ommx_corePromotionPromotionView.regular_row
      collections.OrderedMap.get
    simp only [constraintID_raw_id, bind_ok]
    cases mapLookup cid inst.constraints.entries with
    | none => exact Or.inl rfl
    | some c =>
      have hcl : constraint.Constraint.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst c =
          ok c := constraint_clone_eq_ok c
      simp [hcl]
  · intro s card u l h
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
      instance.Instance.Insts.Ommx_corePromotionPromotionView.selector_used_outside
      linear.Linear.impl.terms collections.OrderedMap.contains_key at h
    simp only [variableID_raw_id, bind_ok] at h
    cases hlu : mapLookup s inst.objective.terms.entries with
    | some _ => rw [hlu] at h; simp at h
    | none =>
      rw [hlu] at h; simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at h
      rcases bind_eq_ok h with ⟨b1, hb1, h⟩
      cases b1 with
      | true => rw [if_pos rfl] at h; simp at h
      | false =>
        rw [if_neg (by decide)] at h
        rcases bind_eq_ok h with ⟨b2, hb2, h⟩
        cases b2 with
        | true => rw [if_pos rfl] at h; simp at h
        | false =>
          rw [if_neg (by decide)] at h
          rcases bind_eq_ok h with ⟨b3, hb3, h⟩
          cases b3 with
          | true => rw [if_pos rfl] at h; simp at h
          | false =>
            rw [if_neg (by decide)] at h
            unfold instance.selector_in_other_constraints collections.OrderedMap.iter at hb1
            rw [bind_ok] at hb1
            unfold instance.selector_in_indicators collections.OrderedMap.iter at hb2
            rw [bind_ok] at hb2
            unfold instance.selector_in_one_hots collections.OrderedMap.iter at hb3
            rw [bind_ok] at hb3
            unfold instance.selector_in_sos1s collections.OrderedMap.iter at h
            rw [bind_ok] at h
            refine ⟨fun p hp hps => ?_,
              selector_in_other_constraints_false inst.constraints.entries s card u l hb1,
              selector_in_indicators_false inst.indicator_constraints.entries s hb2,
              selector_in_one_hots_false inst.one_hot_constraints.entries s hb3,
              selector_in_sos1s_false inst.sos1_constraints.entries s h⟩
            have := (mapLookup_eq_some_iff inst.objective.terms.sorted s p.2).mpr
              (by rw [← hps]; exact hp)
            rw [hlu] at this; cases this
  · intro v interval
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
      instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
      collections.OrderedMap.get
    simp only [variableID_raw_id, bind_ok]
    cases hlu : mapLookup v inst.decision_variables.entries with
    | none => rfl
    | some dv =>
      dsimp only
      cases hkd : dv.kind with
      | FiniteDomain =>
        unfold decision_variable.DecisionVariable.clip_bound_exact
        rcases bound_intersection_rat_total dv.bound interval with ⟨ob, hob, hspec⟩
        rw [hob, bind_ok]
        cases ob with
        | none => exact ⟨none, rfl, fun _ h => by cases h⟩
        | some b0 =>
          unfold decision_variable.Kind.consistent_bound_exact
          rw [hkd]
          refine ⟨some b0, rfl, fun b hb => ?_⟩
          have heq := Option.some.inj hb; subst heq
          rcases hspec b0 rfl with ⟨hval, hiff⟩
          exact ⟨hval, fun val hv => (hiff val).mp hv⟩
      | Continuous | Integer | Binary | SemiContinuous | SemiInteger => rfl

theorem domain_holds_of_feasible {inst : instance.Instance ℚ} {x : Assignment}
    (hf : FullFeasible inst x) {v : id.VariableID} {dv : decision_variable.DecisionVariable ℚ}
    (hdv : (v, dv) ∈ inst.decision_variables.entries) :
    DomainHolds dv (x v) :=
  hf.1 (v, dv) hdv

theorem binary_val_of_feasible {inst : instance.Instance ℚ} {x : Assignment}
    (hf : FullFeasible inst x) {v : id.VariableID} {dv : decision_variable.DecisionVariable ℚ}
    (hdv : (v, dv) ∈ inst.decision_variables.entries)
    (hbin : dv.kind = .Binary) :
    (x v = 0 ∨ x v = 1) ∧ BoundHolds dv.bound (x v) := by
  have h := domain_holds_of_feasible hf hdv
  simpa [DomainHolds, hbin] using h

theorem check_value_consistency_of_domain {dv : decision_variable.DecisionVariable ℚ} {val : ℚ}
    (hdom : DomainHolds dv val) :
    decision_variable.DecisionVariable.check_value_consistency ratScalar dv val exactTol =
      ok true := by
  unfold decision_variable.DecisionVariable.check_value_consistency
  simp only [ratScalar_is_finite, ↓reduceIte, bind_ok]
  rcases bound_contains_spec dv.bound val with ⟨bc, hbc_eq, hbc_iff⟩
  cases hk : dv.kind with
  | Continuous | FiniteDomain =>
    simp only [DomainHolds, hk] at hdom
    have hbc_true : bc = true := hbc_iff.mpr hdom
    subst hbc_true
    simp [hbc_eq]
  | Integer =>
    simp only [DomainHolds, hk] at hdom
    have hbc_true : bc = true := hbc_iff.mpr hdom.2
    subst hbc_true
    simp [hbc_eq]
  | Binary =>
    simp only [DomainHolds, hk] at hdom
    have hbc_true : bc = true := hbc_iff.mpr hdom.2
    subst hbc_true
    rcases hdom.1 with rfl | rfl
    · simp [hbc_eq, tolerance.Tolerance.approx_is_zero]
    · simp [hbc_eq, tolerance.Tolerance.approx_is_zero]
  | SemiContinuous =>
    simp only [DomainHolds, hk] at hdom
    rcases hdom with rfl | hbh
    · simp [hbc_eq, tolerance.Tolerance.approx_is_zero]
    · have hbc_true : bc = true := hbc_iff.mpr hbh
      subst hbc_true
      by_cases h0 : val = 0 <;> simp [hbc_eq, tolerance.Tolerance.approx_is_zero, h0]
  | SemiInteger =>
    simp only [DomainHolds, hk] at hdom
    rcases hdom with rfl | hbh
    · simp [hbc_eq, tolerance.Tolerance.approx_is_zero]
    · have hbc_true : bc = true := hbc_iff.mpr hbh.2
      subst hbc_true
      by_cases h0 : val = 0 <;> simp [hbc_eq, tolerance.Tolerance.approx_is_zero, h0]

theorem check_value_consistency_rat_spec (dv : decision_variable.DecisionVariable ℚ) (val : ℚ) :
    ∃ b, decision_variable.DecisionVariable.check_value_consistency ratScalar dv val exactTol =
      ok b ∧ (b = false → ¬ DomainHolds dv val) := by
  by_cases h : DomainHolds dv val
  · exact ⟨true, check_value_consistency_of_domain h, fun hf => by cases hf⟩
  · unfold decision_variable.DecisionVariable.check_value_consistency
    simp only [ratScalar_is_finite, ↓reduceIte, bind_ok]
    rcases bound_contains_spec dv.bound val with ⟨bc, hbc_eq, _⟩
    cases dv.kind <;> simp [hbc_eq, tolerance.Tolerance.approx_is_zero]
    · exact fun _ => h
    · exact fun _ => h
    · by_cases h0 : val = 0
      · subst h0; cases bc <;> simp [h]
      · by_cases h1 : val = 1
        · subst h1; cases bc <;> simp [h0, h]
        · cases bc <;> simp [h0, h1, h]
    · by_cases h0 : val = 0
      · subst h0; cases bc <;> simp [h]
      · cases bc <;> simp [h0, h]
    · by_cases h0 : val = 0
      · subst h0; cases bc <;> simp [h]
      · cases bc <;> simp [h0, h]
    · exact fun _ => h

private theorem equality_ne_eq_zero_spec (e : constraint.Equality) :
    ∃ b, core.cmp.PartialEq.ne.trait_default
        constraint.Equality.Insts.CoreCmpPartialEqEquality e .EqualToZero = ok b ∧
      (b = true ↔ e ≠ .EqualToZero) := by
  unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
  cases e with
  | EqualToZero =>
    exact ⟨false, by simp [constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant], by simp⟩
  | LessThanOrEqualToZero =>
    exact ⟨true, by simp [constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant], by simp⟩

private theorem kind_eq_binary_spec (k : decision_variable.Kind) :
    ∃ b, decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq k .Binary = ok b ∧
      (b = true ↔ k = .Binary) := by
  unfold decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq
  cases k <;> refine ⟨_, rfl, ?_⟩ <;> simp [decision_variable.Kind.read_discriminant]

private theorem var_id_ne_spec (a b : id.VariableID) :
    ∃ res, core.cmp.PartialEq.ne.trait_default
        id.VariableID.Insts.CoreCmpPartialEqVariableID a b = ok res ∧
      (res = true ↔ a ≠ b) := by
  unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
  by_cases h : a = b
  · subst h; exact ⟨false, by simp [id.VariableID.Insts.CoreCmpPartialEqVariableID.eq], by simp⟩
  · exact ⟨true, by simp [id.VariableID.Insts.CoreCmpPartialEqVariableID.eq, h], by simp [h]⟩

/-! ## Binary sum and One-Hot algebraic equivalences -/

private theorem evalTerms_common_binary (l : List (Std.U64 × ℚ)) (a : ℚ) (x : Assignment)
    (hcoeff : ∀ p ∈ l, p.2 = a)
    (hbin : ∀ p ∈ l, x p.1 = 0 ∨ x p.1 = 1) :
    evalTerms l x = ((l.filter (fun p => decide (x p.1 = 1))).length : ℚ) * a := by
  induction l with
  | nil => simp
  | cons hd tl ih =>
    rcases hd with ⟨k, c⟩
    have hc : c = a := hcoeff (k, c) List.mem_cons_self
    have hxk : x k = 0 ∨ x k = 1 := hbin (k, c) List.mem_cons_self
    have htl := ih (fun p hp => hcoeff p (List.mem_cons_of_mem _ hp))
      (fun p hp => hbin p (List.mem_cons_of_mem _ hp))
    subst hc
    rcases hxk with h0 | h1
    · simp only [evalTerms_cons, h0, List.filter_cons, show ¬ ((0 : ℚ) = 1) by norm_num,
        decide_false, Bool.false_eq_true, ↓reduceIte, htl]
      ring
    · simp only [evalTerms_cons, h1, List.filter_cons, decide_true, ↓reduceIte,
        List.length_cons, Nat.cast_add, Nat.cast_one, htl]
      ring

private theorem filter_ones_eq_zero_iff (l : List (Std.U64 × ℚ)) (x : Assignment)
    (hbin : ∀ p ∈ l, x p.1 = 0 ∨ x p.1 = 1) :
    (l.filter (fun p => decide (x p.1 = 1))).length = 0 ↔ ∀ p ∈ l, x p.1 = 0 := by
  induction l with
  | nil => simp
  | cons hd tl ih =>
    rcases hd with ⟨k, c⟩
    have hxk := hbin (k, c) List.mem_cons_self
    have htl := ih (fun p hp => hbin p (List.mem_cons_of_mem _ hp))
    rcases hxk with h0 | h1
    · simp [h0, htl]
    · simp [h1]

private theorem filter_ones_eq_one_iff (l : List (Std.U64 × ℚ))
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (x : Assignment)
    (hbin : ∀ p ∈ l, x p.1 = 0 ∨ x p.1 = 1) :
    (l.filter (fun p => decide (x p.1 = 1))).length = 1 ↔
      ∃ u ∈ l.map Prod.fst, x u = 1 ∧ ∀ v ∈ l.map Prod.fst, v ≠ u → x v = 0 := by
  induction l with
  | nil => simp
  | cons hd tl ih =>
    rcases hd with ⟨k, c⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    have hxk := hbin (k, c) List.mem_cons_self
    have hbin_tl : ∀ p ∈ tl, x p.1 = 0 ∨ x p.1 = 1 :=
      fun p hp => hbin p (List.mem_cons_of_mem _ hp)
    rcases hxk with h0 | h1
    · simp only [List.filter_cons, h0, show ¬ ((0 : ℚ) = 1) by norm_num, decide_false,
        Bool.false_eq_true, ↓reduceIte]
      rw [ih htl hbin_tl]
      constructor
      · rintro ⟨u, hu, hxu, hall⟩
        refine ⟨u, List.mem_cons_of_mem _ hu, hxu, fun v hv hvu => ?_⟩
        rcases List.mem_cons.mp hv with rfl | hv'
        · exact h0
        · exact hall v hv' hvu
      · rintro ⟨u, hu, hxu, hall⟩
        rcases List.mem_cons.mp hu with rfl | hu'
        · rw [h0] at hxu; norm_num at hxu
        · exact ⟨u, hu', hxu, fun v hv hvu => hall v (List.mem_cons_of_mem _ hv) hvu⟩
    · simp only [List.filter_cons, h1, decide_true, ↓reduceIte, List.length_cons, Nat.add_eq_right]
      rw [filter_ones_eq_zero_iff tl x hbin_tl]
      constructor
      · intro htl0
        refine ⟨k, List.mem_cons_self, h1, fun v hv hvk => ?_⟩
        rcases List.mem_cons.mp hv with rfl | hv'
        · exact absurd rfl hvk
        · rcases List.mem_map.mp hv' with ⟨p, hp, rfl⟩
          exact htl0 p hp
      · rintro ⟨u, hu, hxu, hall⟩ p hp
        rcases List.mem_cons.mp hu with hu_eq | hu'
        · have hne : p.1 ≠ u := fun heq => by
            have := hhd p hp; rw [heq, hu_eq] at this; exact Nat.lt_irrefl _ this
          exact hall p.1 (List.mem_cons_of_mem _ (List.mem_map.mpr ⟨p, hp, rfl⟩)) hne
        · have hku : k ≠ u := fun heq => by
            rcases List.mem_map.mp hu' with ⟨q, hq, rfl⟩
            have := hhd q hq; rw [heq] at this; exact Nat.lt_irrefl _ this
          have hk0 := hall k List.mem_cons_self hku
          rw [h1] at hk0; norm_num at hk0

private theorem common_coeff_one_hot_iff (f : linear.Linear ℚ) (a : ℚ) (ha : a ≠ 0)
    (hcoeff : ∀ p ∈ f.terms.entries, p.2 = a) (hconst : f.constant = -a)
    (x : Assignment) (hbin : ∀ p ∈ f.terms.entries, x p.1 = 0 ∨ x p.1 = 1) :
    evalLinear f x = 0 ↔
      ∃ u ∈ f.terms.entries.map Prod.fst,
        x u = 1 ∧ ∀ v ∈ f.terms.entries.map Prod.fst, v ≠ u → x v = 0 := by
  rw [evalLinear_eq, evalTerms_common_binary f.terms.entries a x hcoeff hbin, hconst]
  rw [← filter_ones_eq_one_iff f.terms.entries f.terms.sorted x hbin]
  set k := (f.terms.entries.filter (fun p => decide (x p.1 = 1))).length
  have hfactor : (k : ℚ) * a + -a = ((k : ℚ) - 1) * a := by ring
  rw [hfactor, mul_eq_zero]
  constructor
  · rintro (hk | h0)
    · have : (k : ℚ) = (1 : Nat) := by push_cast; linarith
      exact Nat.cast_injective this
    · exact absurd h0 ha
  · intro hk; left; simp [hk]

/-! ## `may_satisfy_binary_sum` exact-rational soundness -/

@[simp] private theorem min_scalar_rat (a b : ℚ) :
    promotion.min_scalar ratScalar a b = ok (if a ≤ b then a else b) := by
  unfold promotion.min_scalar
  by_cases h : a ≤ b <;> simp [h]

@[simp] private theorem max_scalar_rat (a b : ℚ) :
    promotion.max_scalar ratScalar a b = ok (if a ≤ b then b else a) := by
  unfold promotion.max_scalar
  by_cases h : a ≤ b <;> simp [h]

private theorem may_satisfy_binary_sum_loop_false (a c : ℚ) (count i : Usize)
    (hi : i.val ≤ count.val)
    (hfalse : promotion.may_satisfy_binary_sum_loop_loop ratScalar a c count exactTol 0
      ((i.val : ℚ) * a) ((i.val : ℚ) * a + c) ((i.val : ℚ) * a + c) i = ok false) :
    ∀ k : Nat, i.val < k → k ≤ count.val → (k : ℚ) * a + c ≠ 0 := by
  unfold promotion.may_satisfy_binary_sum_loop_loop at hfalse
  by_cases hlt : i.val < count.val
  · have hlt_u : i < count := by rw [UScalar.lt_equiv]; exact hlt
    rw [if_pos hlt_u] at hfalse
    have heq_step : ((i.val : ℚ) * a + c) + a = ((i.val : ℚ) * a + a) + c := by ring
    have heps0 : exactTol.eps = 0 := rfl
    simp only [ratScalar_add_ref, min_scalar_rat, max_scalar_rat,
      heq_step, le_refl, ↓reduceIte, tolerance.Tolerance.impl.eps, heps0,
      ratScalar_le_ref, bind_ok] at hfalse
    set v := (i.val : ℚ) * a + a + c
    have hv_eq : v = ((i.val + 1 : Nat) : ℚ) * a + c := by
      simp only [v, Nat.cast_add, Nat.cast_one]; ring
    have hv_ne : v ≠ 0 := by
      intro hv0
      simp [v, hv0] at hfalse
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    have hrec_call : promotion.may_satisfy_binary_sum_loop_loop ratScalar a c count exactTol 0
        ((i1.val : ℚ) * a) ((i1.val : ℚ) * a + c) ((i1.val : ℚ) * a + c) i1 = ok false := by
      have hsum1 : (i.val : ℚ) * a + a = (i1.val : ℚ) * a := by
        rw [hi1_val, Nat.cast_add, Nat.cast_one]; ring
      have hlo1 : (i.val : ℚ) * a + a + c = (i1.val : ℚ) * a + c := by
        rw [hsum1]
      by_cases hle : v ≤ 0
      · have hnotge : ¬ (0 : ℚ) ≤ v := fun hge => hv_ne (le_antisymm hle hge)
        simp only [v, hle, hnotge, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte,
          hi1_eq, bind_ok] at hfalse
        simpa [hsum1, hlo1] using hfalse
      · simp only [v, hle, decide_false, Bool.false_eq_true, ↓reduceIte, hi1_eq, bind_ok] at hfalse
        simpa [hsum1, hlo1] using hfalse
    have hrest := may_satisfy_binary_sum_loop_false a c count i1 (by omega) hrec_call
    intro k hk_gt hk_le
    by_cases hk1 : k = i.val + 1
    · subst hk1; rw [← hv_eq]; exact hv_ne
    · exact hrest k (by omega) hk_le
  · intro k hk_gt hk_le; omega
termination_by count.val - i.val
decreasing_by omega

theorem may_satisfy_binary_sum_false_spec (a c : ℚ) (count : Usize)
    (hfalse : promotion.may_satisfy_binary_sum ratScalar a c count exactTol = ok false) :
    ∀ k : Nat, k ≤ count.val → (k : ℚ) * a + c ≠ 0 := by
  unfold promotion.may_satisfy_binary_sum tolerance.Tolerance.approx_is_zero at hfalse
  simp only [ratScalar_zero, approx_eq_exact, bind_ok] at hfalse
  by_cases hc0 : c = 0
  · simp [hc0] at hfalse
  · simp only [hc0, decide_false, Bool.false_eq_true, ↓reduceIte] at hfalse
    unfold promotion.may_satisfy_binary_sum_loop tolerance.Tolerance.impl.eps at hfalse
    have heps0 : exactTol.eps = 0 := rfl
    simp only [heps0, ratScalar_neg_ref, neg_zero, ratScalar_zero, ratScalar_clone,
      bind_ok] at hfalse
    have hloop := may_satisfy_binary_sum_loop_false a c count 0#usize (Nat.zero_le _)
      (by simpa using hfalse)
    intro k hk
    by_cases hk0 : k = 0
    · subst hk0; simpa using hc0
    · exact hloop k (by simp; omega) hk

/-! ## Small loop lemmas for `promotion.rs` -/

private theorem check_common_coeff_loop_true (it : List (Std.U64 × ℚ)) (expected : ℚ)
    (htrue : promotion.check_common_coeff_loop ratScalar it expected = ok true) :
    ∀ p ∈ it, p.2 = expected := by
  induction it with
  | nil => intro p hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨k, v⟩
    unfold promotion.check_common_coeff_loop collections.MapIter.next at htrue
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, coeff_value_rat,
      ratScalar_eq_ref] at htrue
    by_cases heq : v = expected
    · simp only [heq, decide_true, ↓reduceIte] at htrue
      intro p hp
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact heq
      · exact ih htrue p hp'
    · simp only [heq, decide_false, Bool.false_eq_true, ↓reduceIte] at htrue
      exact absurd (ok_eq_ok_iff.mp htrue) (by decide)

private theorem terms_keys_eq_set_loop_true (t_it : List (Std.U64 × ℚ)) (s_it : List Std.U64)
    (htrue : promotion.terms_keys_eq_set_loop t_it s_it = ok true) :
    t_it.map Prod.fst = s_it := by
  induction t_it generalizing s_it with
  | nil =>
    cases s_it with
    | nil => rfl
    | cons sk stl =>
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
        at htrue
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at htrue
      exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
  | cons hd tl ih =>
    rcases hd with ⟨tk, tv⟩
    cases s_it with
    | nil =>
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
        at htrue
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at htrue
      exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
    | cons sk stl =>
      unfold promotion.terms_keys_eq_set_loop collections.MapIter.next collections.SetIter.next
        at htrue
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at htrue
      rcases var_id_ne_spec tk sk with ⟨b, hb_eq, hb_iff⟩
      rw [hb_eq, bind_ok] at htrue
      cases b with
      | true =>
        rw [if_pos rfl] at htrue
        exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
      | false =>
        have heq : tk = sk := Classical.byContradiction (fun hne => by
          have := hb_iff.mpr hne; cases this)
        rw [if_neg (by decide)] at htrue
        simp [heq, ih stl htrue]

private theorem collect_binary_support_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (it : List (Std.U64 × ℚ)) (acc : collections.OrderedSet id.VariableID)
    {out : collections.OrderedSet id.VariableID}
    (hok : promotion.collect_binary_support_loop ratScalar pvInst it view acc = ok (.Ok out)) :
    (∀ p ∈ it, ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
      (∀ v, v ∈ out.entries ↔ v ∈ acc.entries ∨ v ∈ it.map Prod.fst) := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.collect_binary_support_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok
    injection hr with hout
    subst hout
    exact ⟨(fun p hp => by cases hp), fun v => by simp⟩
  | cons hd tl ih =>
    rcases hd with ⟨k, val⟩
    unfold promotion.collect_binary_support_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rw [hvc.1 k, bind_ok] at hok
    cases hlu : mapLookup k inst.decision_variables.entries with
    | none =>
      rw [hlu] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | some dv =>
      rw [hlu] at hok
      dsimp only at hok
      unfold decision_variable.DecisionVariable.impl.kind at hok
      rw [bind_ok] at hok
      rcases kind_eq_binary_spec dv.kind with ⟨b, hb_eq, hb_iff⟩
      have hne_eq : core.cmp.PartialEq.ne.trait_default
          decision_variable.Kind.Insts.CoreCmpPartialEqKind dv.kind .Binary = ok (!b) := by
        unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
        simp [hb_eq]
      rw [hne_eq, bind_ok] at hok
      cases b with
      | false =>
        simp only [Bool.not_false, ↓reduceIte] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | true =>
        have hbin : dv.kind = .Binary := hb_iff.mp rfl
        simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte] at hok
        unfold collections.OrderedSet.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set acc1 : collections.OrderedSet id.VariableID := ⟨(setInsertList k acc.entries).2, _⟩
        have ⟨htl_bin, htl_mem⟩ := ih acc1 hok
        refine ⟨fun p hp => ?_, fun v => ?_⟩
        · rcases List.mem_cons.mp hp with rfl | hp'
          · exact ⟨dv, (mapLookup_eq_some_iff inst.decision_variables.sorted k dv).mp hlu, hbin⟩
          · exact htl_bin p hp'
        · rw [htl_mem v]
          change (v ∈ (setInsertList k acc.entries).2 ∨ v ∈ tl.map Prod.fst) ↔ _
          rw [setInsertList_mem_iff acc.sorted k v]
          simp [List.mem_cons]
          tauto

private theorem list_eq_of_pairwise_lt_mem_iff {l₁ l₂ : List Std.U64}
    (hs₁ : l₁.Pairwise (fun a b => a.val < b.val))
    (hs₂ : l₂.Pairwise (fun a b => a.val < b.val))
    (hmem : ∀ x, x ∈ l₁ ↔ x ∈ l₂) : l₁ = l₂ := by
  induction l₁ generalizing l₂ with
  | nil =>
    cases l₂ with
    | nil => rfl
    | cons y ys => exact absurd ((hmem y).mpr List.mem_cons_self) (by simp)
  | cons x xs ih =>
    cases l₂ with
    | nil => exact absurd ((hmem x).mp List.mem_cons_self) (by simp)
    | cons y ys =>
      rcases List.pairwise_cons.mp hs₁ with ⟨hx, hxs⟩
      rcases List.pairwise_cons.mp hs₂ with ⟨hy, hys⟩
      have hxy : x = y := by
        have hx_in := (hmem x).mp List.mem_cons_self
        have hy_in := (hmem y).mpr List.mem_cons_self
        rcases List.mem_cons.mp hx_in with h1 | h1
        · exact h1
        · rcases List.mem_cons.mp hy_in with h2 | h2
          · exact h2.symm
          · have hlt1 := hy x h1
            have hlt2 := hx y h2
            omega
      subst hxy
      congr 1
      apply ih hxs hys
      intro z
      constructor
      · intro hz
        rcases List.mem_cons.mp ((hmem z).mp (List.mem_cons_of_mem _ hz)) with rfl | hz'
        · exact absurd (hx z hz) (Nat.lt_irrefl _)
        · exact hz'
      · intro hz
        rcases List.mem_cons.mp ((hmem z).mpr (List.mem_cons_of_mem _ hz)) with rfl | hz'
        · exact absurd (hy z hz) (Nat.lt_irrefl _)
        · exact hz'

private theorem scan_cardinality_members_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (it : List Std.U64) (row_id : id.ConstraintID)
    (acc : collections.OrderedSet id.VariableID) (ones_acc : Usize)
    {live : collections.OrderedSet id.VariableID} {ones : Usize}
    (hok : promotion.scan_cardinality_members_loop ratScalar pvInst it view row_id 1 acc ones_acc =
      ok (.Ok (live, ones))) :
    (∀ v ∈ it, ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
      (∀ v ∈ live.entries, v ∈ acc.entries ∨ v ∈ it) := by
  induction it generalizing acc ones_acc with
  | nil =>
    unfold promotion.scan_cardinality_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok
    injection hr with hpair
    have hlive : acc = live := (Prod.mk.inj hpair).1
    subst hlive
    exact ⟨(fun v hv => by cases hv), fun v hv => Or.inl hv⟩
  | cons cur tl ih =>
    unfold promotion.scan_cardinality_members_loop collections.SetIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rw [hvc.1 cur, bind_ok] at hok
    cases hlu : mapLookup cur inst.decision_variables.entries with
    | none =>
      rw [hlu] at hok
      simp only [bind_ok, Bool.false_eq_true, ↓reduceIte] at hok
      exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | some dv =>
      rw [hlu] at hok
      dsimp only at hok
      unfold decision_variable.DecisionVariable.impl.kind at hok
      rcases kind_eq_binary_spec dv.kind with ⟨b, hb_eq, hb_iff⟩
      rw [bind_ok, hb_eq, bind_ok] at hok
      cases b with
      | false =>
        rw [if_neg (by decide)] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | true =>
        have hbin : dv.kind = .Binary := hb_iff.mp rfl
        rw [if_pos rfl, hvc.2.1 cur, bind_ok] at hok
        have hcur_dv : (cur, dv) ∈ inst.decision_variables.entries :=
          (mapLookup_eq_some_iff inst.decision_variables.sorted cur dv).mp hlu
        cases hf : mapLookup cur inst.fixed_values.entries with
        | none =>
          rw [hf] at hok
          unfold collections.OrderedSet.insert at hok
          simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set acc1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur acc.entries).2, _⟩
          have ⟨htl_bin, htl_mem⟩ := ih acc1 ones_acc hok
          refine ⟨fun v hv => ?_, fun v hv => ?_⟩
          · rcases List.mem_cons.mp hv with rfl | hv'
            · exact ⟨dv, hcur_dv, hbin⟩
            · exact htl_bin v hv'
          · rcases htl_mem v hv with h1 | h2
            · rcases (setInsertList_mem_iff acc.sorted cur v).mp h1 with rfl | hacc
              · exact Or.inr List.mem_cons_self
              · exact Or.inl hacc
            · exact Or.inr (List.mem_cons_of_mem _ h2)
        | some fval =>
          rw [hf] at hok
          simp only [ratScalar_is_zero, bind_ok] at hok
          by_cases hf0 : fval = 0
          · simp only [hf0, decide_true, ↓reduceIte] at hok
            have ⟨htl_bin, htl_mem⟩ := ih acc ones_acc hok
            refine ⟨fun v hv => ?_, fun v hv => ?_⟩
            · rcases List.mem_cons.mp hv with rfl | hv'
              · exact ⟨dv, hcur_dv, hbin⟩
              · exact htl_bin v hv'
            · rcases htl_mem v hv with h1 | h2
              · exact Or.inl h1
              · exact Or.inr (List.mem_cons_of_mem _ h2)
          · simp only [hf0, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_eq_ref,
              bind_ok] at hok
            by_cases hf1 : fval = 1
            · simp only [hf1, decide_true, ↓reduceIte, lift, bind_ok] at hok
              have ⟨htl_bin, htl_mem⟩ := ih acc _ hok
              refine ⟨fun v hv => ?_, fun v hv => ?_⟩
              · rcases List.mem_cons.mp hv with rfl | hv'
                · exact ⟨dv, hcur_dv, hbin⟩
                · exact htl_bin v hv'
              · rcases htl_mem v hv with h1 | h2
                · exact Or.inl h1
                · exact Or.inr (List.mem_cons_of_mem _ h2)
            · simp only [hf1, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
              exact absurd (ok_eq_ok_iff.mp hok) (by simp)

private theorem stage_zeros_for_live_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (it : List Std.U64) (acc : collections.OrderedMap id.VariableID ℚ)
    (hmem_dv : ∀ v ∈ it, ∃ dv, (v, dv) ∈ inst.decision_variables.entries)
    {res : Option (collections.OrderedMap id.VariableID ℚ)}
    (hok : promotion.stage_zeros_for_live_loop ratScalar pvInst it view exactTol 0 acc = ok res) :
    match res with
    | none => ∃ v ∈ it, ∀ x, FullFeasible inst x → x v ≠ 0
    | some out => ∀ p ∈ out.entries, p ∈ acc.entries ∨ (p.1 ∈ it ∧ p.2 = 0) := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.stage_zeros_for_live_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hres := ok_eq_ok_iff.mp hok
    subst hres
    intro p hp; exact Or.inl hp
  | cons cur tl ih =>
    unfold promotion.stage_zeros_for_live_loop collections.SetIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rw [hvc.1 cur, bind_ok] at hok
    rcases hmem_dv cur List.mem_cons_self with ⟨dv, hdv_mem⟩
    have hlu : mapLookup cur inst.decision_variables.entries = some dv :=
      (mapLookup_eq_some_iff inst.decision_variables.sorted cur dv).mpr hdv_mem
    rw [hlu] at hok
    dsimp only at hok
    rcases check_value_consistency_rat_spec dv 0 with ⟨b, hb_eq, hb_false⟩
    rw [hb_eq, bind_ok] at hok
    cases b with
    | false =>
      rw [if_neg (by decide)] at hok
      have hres := ok_eq_ok_iff.mp hok
      subst hres
      refine ⟨cur, List.mem_cons_self, fun x hf h0 => ?_⟩
      have hdom := domain_holds_of_feasible hf hdv_mem
      rw [h0] at hdom
      exact hb_false rfl hdom
    | true =>
      rw [if_pos rfl] at hok
      simp only [ratScalar_clone, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.VariableID ℚ := ⟨(mapInsertList cur 0 acc.entries).2, _⟩
      have hrec := ih acc1 (fun v hv => hmem_dv v (List.mem_cons_of_mem _ hv)) hok
      cases res with
      | none =>
        rcases hrec with ⟨v, hv, hne⟩
        exact ⟨v, List.mem_cons_of_mem _ hv, hne⟩
      | some out =>
        intro p hp
        rcases hrec p hp with h1 | ⟨h2, h3⟩
        · rcases (mapInsertList_mem_iff acc.sorted cur 0 p).mp h1 with rfl | ⟨hacc, _⟩
          · exact Or.inr ⟨List.mem_cons_self, rfl⟩
          · exact Or.inl hacc
        · exact Or.inr ⟨List.mem_cons_of_mem _ h2, h3⟩

/-! ## `build_one_hot_promotion_candidate` & `plan_promote_one_hot` -/

theorem build_one_hot_promotion_candidate_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (source_id : id.ConstraintID) {oh : one_hot.OneHotConstraint}
    (hok : promotion.build_one_hot_promotion_candidate ratScalar pvInst view source_id =
      ok (.Ok oh)) :
    ∃ c, (source_id, c) ∈ inst.constraints.entries ∧
      oh.variables.entries ≠ [] ∧
      (∀ x, FullFeasible inst x → OneHotHolds oh x) ∧
      (∀ x,
        (∀ p ∈ inst.decision_variables.entries,
          DomainHolds p.2 (x p.1)) →
        OneHotHolds oh x → ConstraintHolds c x) := by
  unfold promotion.build_one_hot_promotion_candidate at hok
  have hrow := hvc.2.2.2.1 source_id
  cases hlu : mapLookup source_id inst.constraints.entries with
  | none =>
    rw [hlu] at hrow
    rcases hrow with hmiss | ⟨eq, hnl⟩
    · rw [hmiss, bind_ok] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    · rw [hnl, bind_ok] at hok
      dsimp only at hok
      rcases equality_ne_eq_zero_spec eq with ⟨b, hb_eq, _⟩
      rw [hb_eq, bind_ok] at hok
      cases b <;> simp at hok
  | some c =>
    rw [hlu] at hrow
    have hc_mem : (source_id, c) ∈ inst.constraints.entries :=
      (mapLookup_eq_some_iff inst.constraints.sorted source_id c).mp hlu
    have hwf_c : WellFormedLinear c.function := hwf.2.2.1 (source_id, c) hc_mem
    rw [hrow, bind_ok] at hok
    dsimp only at hok
    unfold constraint.Constraint.impl.equality at hok
    rcases equality_ne_eq_zero_spec c.equality with ⟨b_eq, hb_eq, hb_iff⟩
    rw [bind_ok, hb_eq, bind_ok] at hok
    cases b_eq with
    | true => rw [if_pos rfl] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | false =>
      have hce : c.equality = .EqualToZero := Classical.byContradiction (fun hne => by
        have := hb_iff.mpr hne; cases this)
      rw [if_neg (by decide)] at hok
      unfold constraint.Constraint.impl.function linear.Linear.impl.terms
        collections.OrderedMap.iter collections.MapIter.next at hok
      simp only [bind_ok] at hok
      cases hterms : c.function.terms.entries with
      | nil =>
        rw [hterms] at hok
        simp only [bind_ok, uncurry_apply_pair] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | cons first rest =>
        rcases first with ⟨fk, fc⟩
        rw [hterms] at hok
        simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, coeff_value_rat,
          ratScalar_clone] at hok
        have hfc_ne : fc ≠ 0 := hwf_c (fk, fc) (by rw [hterms]; exact List.mem_cons_self)
        rcases bind_eq_ok hok with ⟨rsup, hrsup, hok⟩
        cases rsup with
        | Err e =>
          unfold core.result.Result.Insts.CoreOpsTry.branch
            core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual
            core.convert.FromSame at hok
          simp at hok
        | Ok sup =>
          simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
          unfold promotion.collect_binary_support collections.OrderedSet.new
            collections.OrderedMap.iter at hrsup
          simp only [bind_ok] at hrsup
          have ⟨hbin_all, hsup_mem⟩ :=
            collect_binary_support_loop_spec pvInst view inst hvc c.function.terms.entries
              ⟨[], List.Pairwise.nil⟩ hrsup
          rcases bind_eq_ok hok with ⟨b_cc, hb_cc, hok⟩
          cases b_cc with
          | false =>
            rw [if_neg (by decide)] at hok
            exact absurd (ok_eq_ok_iff.mp hok) (by simp)
          | true =>
            rw [if_pos rfl] at hok
            unfold promotion.check_common_coeff collections.OrderedMap.iter at hb_cc
            rw [bind_ok] at hb_cc
            have hcommon := check_common_coeff_loop_true c.function.terms.entries fc hb_cc
            unfold linear.Linear.constant_term at hok
            simp only [ratScalar_neg_ref, ratScalar_eq_ref, bind_ok] at hok
            by_cases hconst : c.function.constant = -fc
            · simp only [hconst, decide_true, ↓reduceIte] at hok
              unfold one_hot.OneHotConstraint.new collections.OrderedSet.is_empty at hok
              simp only [bind_ok] at hok
              by_cases hemp : sup.entries.isEmpty = true
              · simp [hemp] at hok
              · simp only [hemp, Bool.false_eq_true, ↓reduceIte, bind_ok] at hok
                have hr := ok_eq_ok_iff.mp hok
                injection hr with hoh_eq
                subst hoh_eq
                have hkeys_pw : (c.function.terms.entries.map Prod.fst).Pairwise
                    (fun a b => a.val < b.val) := by
                  rw [List.pairwise_map]
                  exact c.function.terms.sorted
                have hsup_eq : sup.entries = c.function.terms.entries.map Prod.fst :=
                  list_eq_of_pairwise_lt_mem_iff sup.sorted hkeys_pw
                    (fun v => by simpa using hsup_mem v)
                have hnonempty : sup.entries ≠ [] := by
                  rw [hsup_eq, hterms]; simp
                refine ⟨c, hc_mem, hnonempty, ?_, ?_⟩
                · intro x hf
                  have hxb : ∀ p ∈ c.function.terms.entries, x p.1 = 0 ∨ x p.1 = 1 := by
                    intro p hp
                    rcases hbin_all p hp with ⟨dv, hdv_mem, hdv_bin⟩
                    exact (binary_val_of_feasible hf hdv_mem hdv_bin).1
                  have hch : evalLinear c.function x = 0 := by
                    have h := hf.2.2.2.1 (source_id, c) hc_mem
                    simpa [ConstraintHolds, EqualityHolds, hce] using h
                  have hiff := common_coeff_one_hot_iff c.function fc hfc_ne hcommon hconst x hxb
                  simpa [OneHotHolds, hsup_eq] using hiff.mp hch
                · intro x hdom hoh
                  have hxb : ∀ p ∈ c.function.terms.entries, x p.1 = 0 ∨ x p.1 = 1 := by
                    intro p hp
                    rcases hbin_all p hp with ⟨dv, hdv_mem, hdv_bin⟩
                    have h := hdom (p.1, dv) hdv_mem
                    simp only [DomainHolds, hdv_bin] at h
                    exact h.1
                  have hiff := common_coeff_one_hot_iff c.function fc hfc_ne hcommon hconst x hxb
                  have hoh' : ∃ u ∈ c.function.terms.entries.map Prod.fst,
                      x u = 1 ∧ ∀ v ∈ c.function.terms.entries.map Prod.fst, v ≠ u → x v = 0 := by
                    simpa [OneHotHolds, hsup_eq] using hoh
                  have hev := hiff.mpr hoh'
                  simpa [ConstraintHolds, EqualityHolds, hce] using hev
            · simp only [hconst, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
              exact absurd (ok_eq_ok_iff.mp hok) (by simp)

/-- Property satisfied by every planned promotion in a validated `OneHotReificationPlan`. -/
def ValidPlannedOneHot (inst : instance.Instance ℚ) (pl : promotion.PlannedOneHot) : Prop :=
  ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
    pl.one_hot_constraint.variables.entries ≠ [] ∧
    (∀ x, FullFeasible inst x → OneHotHolds pl.one_hot_constraint x) ∧
    (∀ x,
      (∀ p ∈ inst.decision_variables.entries,
        DomainHolds p.2 (x p.1)) →
      OneHotHolds pl.one_hot_constraint x → ConstraintHolds c x)

private theorem check_one_hot_candidates_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (it : List Std.U64)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result one_hot.OneHotConstraint (promotion.OneHotPromotionError ℚ)))
    (cnt : Usize)
    (hacc : ∀ p ∈ acc.entries, ∀ oh, p.2 = .Ok oh →
      ∃ c, (p.1, c) ∈ inst.constraints.entries ∧ oh.variables.entries ≠ [] ∧
        (∀ x, FullFeasible inst x → OneHotHolds oh x) ∧
        (∀ x, (∀ q ∈ inst.decision_variables.entries,
          DomainHolds q.2 (x q.1)) →
          OneHotHolds oh x → ConstraintHolds c x))
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result one_hot.OneHotConstraint (promotion.OneHotPromotionError ℚ))}
    {out_cnt : Usize}
    (hok : promotion.check_one_hot_candidates_loop ratScalar pvInst it view acc cnt =
      ok (out, out_cnt)) :
    ∀ p ∈ out.entries, ∀ oh, p.2 = .Ok oh →
      ∃ c, (p.1, c) ∈ inst.constraints.entries ∧ oh.variables.entries ≠ [] ∧
        (∀ x, FullFeasible inst x → OneHotHolds oh x) ∧
        (∀ x, (∀ q ∈ inst.decision_variables.entries,
          DomainHolds q.2 (x q.1)) →
          OneHotHolds oh x → ConstraintHolds c x) := by
  induction it generalizing acc cnt with
  | nil =>
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok
    have hout : acc = out := (Prod.mk.inj hp).1
    subst hout
    exact hacc
  | cons cur tl ih =>
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨res, hres, hok⟩
    rcases bind_eq_ok hok with ⟨b, _, hok⟩
    rcases bind_eq_ok hok with ⟨cnt1, _, hok⟩
    unfold collections.OrderedMap.insert at hok
    simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
    set acc1 : collections.OrderedMap id.ConstraintID _ :=
      ⟨(mapInsertList cur res acc.entries).2, _⟩
    have hacc1 : ∀ p ∈ acc1.entries, ∀ oh, p.2 = .Ok oh →
        ∃ c, (p.1, c) ∈ inst.constraints.entries ∧ oh.variables.entries ≠ [] ∧
          (∀ x, FullFeasible inst x → OneHotHolds oh x) ∧
          (∀ x, (∀ q ∈ inst.decision_variables.entries,
            DomainHolds q.2 (x q.1)) →
            OneHotHolds oh x → ConstraintHolds c x) := by
      intro p hp oh hok_p
      rcases (mapInsertList_mem_iff acc.sorted cur res p).mp hp with rfl | ⟨hprev, _⟩
      · dsimp only at hok_p
        subst hok_p
        exact build_one_hot_promotion_candidate_spec pvInst view inst hvc hwf cur hres
      · exact hacc p hprev oh hok_p
    exact ih acc1 cnt1 hacc1 hok

private theorem reject_for_id_exhaustion_loop_no_ok
    (it : List (Std.U64 × core.result.Result one_hot.OneHotConstraint
      (promotion.OneHotPromotionError ℚ)))
    (cnt : Usize)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ)))
    (hacc : ∀ p ∈ acc.entries, ∀ pl, p.2 ≠ .Ok pl)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ))}
    (hok : promotion.reject_for_id_exhaustion_loop ratScalar it cnt acc = ok out) :
    ∀ p ∈ out.entries, ∀ pl, p.2 ≠ .Ok pl := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.reject_for_id_exhaustion_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hout := ok_eq_ok_iff.mp hok
    subst hout
    exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨k, r⟩
    unfold promotion.reject_for_id_exhaustion_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨ohpe, _, hok⟩
    unfold collections.OrderedMap.insert at hok
    simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
    set acc1 : collections.OrderedMap id.ConstraintID _ :=
      ⟨(mapInsertList k (.Err ohpe) acc.entries).2, _⟩
    have hacc1 : ∀ p ∈ acc1.entries, ∀ pl, p.2 ≠ .Ok pl := by
      intro p hp pl
      rcases (mapInsertList_mem_iff acc.sorted k (.Err ohpe) p).mp hp with rfl | ⟨hprev, _⟩
      · intro h; cases h
      · exact hacc p hprev pl
    exact ih acc1 hacc1 hok

private theorem allocate_one_hot_ids_loop_none
    (it : List (Std.U64 × core.result.Result one_hot.OneHotConstraint
      (promotion.OneHotPromotionError ℚ)))
    (cnt : Usize)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ)))
    (hacc : ∀ p ∈ acc.entries, ∀ pl, p.2 ≠ .Ok pl)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ))}
    (hok : promotion.allocate_one_hot_ids_loop ratScalar it none cnt acc = ok out) :
    ∀ p ∈ out.entries, ∀ pl, p.2 ≠ .Ok pl := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hout := ok_eq_ok_iff.mp hok; subst hout
    exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨k, r⟩
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases r with
    | Err e =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨triple, htriple, hok⟩
      rcases triple with ⟨next1, it2, entry⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok htriple with ⟨e', _, htriple⟩
      have hp := ok_eq_ok_iff.mp htriple
      rcases Prod.mk.inj hp with ⟨hn1, hp2⟩
      rcases Prod.mk.inj hp2 with ⟨hi2, he1⟩
      rw [← hn1, ← hi2, ← he1] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      exact ih ⟨_, _⟩ (fun p hp pl => by
        rcases (mapInsertList_mem_iff acc.sorted k (.Err e') p).mp hp with rfl | ⟨h, _⟩
        · intro hc; cases hc
        · exact hacc p h pl) hok
    | Ok oh =>
      dsimp only at hok
      simp only [bind_ok, uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      exact ih ⟨_, _⟩ (fun p hp pl => by
        rcases (mapInsertList_mem_iff acc.sorted k (.Err (.ConstraintIDExhausted k cnt)) p).mp hp
          with rfl | ⟨h, _⟩
        · intro hc; cases hc
        · exact hacc p h pl) hok

/-- Strengthened `allocate_one_hot_ids_loop` spec tracking both `ValidPlannedOneHot`
and monotonic ID allocation (`lo_bound ≤ one_hot_constraint_id < next_id`,
strictly increasing with `source_constraint_id`). -/
private theorem allocate_one_hot_ids_loop_full (inst : instance.Instance ℚ)
    (it : List (Std.U64 × core.result.Result one_hot.OneHotConstraint
      (promotion.OneHotPromotionError ℚ)))
    (next_id : Option Std.U64) (cnt : Usize)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ)))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (hsep : ∀ p ∈ acc.entries, ∀ q ∈ it, p.1.val < q.1.val)
    (hit_valid : ∀ p ∈ it, ∀ oh, p.2 = .Ok oh →
      ∃ c, (p.1, c) ∈ inst.constraints.entries ∧ oh.variables.entries ≠ [] ∧
        (∀ x, FullFeasible inst x → OneHotHolds oh x) ∧
        (∀ x, (∀ q ∈ inst.decision_variables.entries,
          DomainHolds q.2 (x q.1)) →
          OneHotHolds oh x → ConstraintHolds c x))
    (hacc_valid : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ValidPlannedOneHot inst pl ∧ pl.source_constraint_id = p.1)
    (hacc_lt : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ∀ nxt, next_id = some nxt → pl.one_hot_constraint_id.val < nxt.val)
    (hacc_mono : ∀ p ∈ acc.entries, ∀ q ∈ acc.entries, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.one_hot_constraint_id.val < ql.one_hot_constraint_id.val)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ))}
    (hok : promotion.allocate_one_hot_ids_loop ratScalar it next_id cnt acc = ok out) :
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      ValidPlannedOneHot inst pl ∧ pl.source_constraint_id = p.1) ∧
    (∀ p ∈ out.entries, ∀ q ∈ out.entries, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.one_hot_constraint_id.val < ql.one_hot_constraint_id.val) ∧
    (∀ lo : Std.U64,
      (∀ nxt, next_id = some nxt → lo.val ≤ nxt.val) →
      (∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl → lo.val ≤ pl.one_hot_constraint_id.val) →
      ∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl → lo.val ≤ pl.one_hot_constraint_id.val) := by
  induction it generalizing next_id acc with
  | nil =>
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hout := ok_eq_ok_iff.mp hok; subst hout
    exact ⟨hacc_valid, hacc_mono, fun _ _ h => h⟩
  | cons hd tl ih =>
    rcases hd with ⟨k, r⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hit_tl : ∀ p ∈ tl, ∀ oh, p.2 = .Ok oh → _ :=
      fun p hp => hit_valid p (List.mem_cons_of_mem _ hp)
    have hsep_insert : ∀ (entry : core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ)),
        ∀ p ∈ (mapInsertList k entry acc.entries).2, ∀ q ∈ tl, p.1.val < q.1.val := by
      intro entry p hp q hq
      rcases (mapInsertList_mem_iff acc.sorted k entry p).mp hp with rfl | ⟨hprev, _⟩
      · exact hhd q hq
      · exact hsep p hprev q (List.mem_cons_of_mem _ hq)
    cases r with
    | Err e =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨triple, htriple, hok⟩
      rcases triple with ⟨next1, it2, entry⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok htriple with ⟨e', _, htriple⟩
      have hp := ok_eq_ok_iff.mp htriple
      rcases Prod.mk.inj hp with ⟨hn1, hp2⟩
      rcases Prod.mk.inj hp2 with ⟨hi2, he1⟩
      rw [← hn1, ← hi2, ← he1] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList k (.Err e') acc.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff acc.sorted k (.Err e') p).mp hp
      have hrec := ih next_id acc1 htl (hsep_insert _) hit_tl
        (fun p hp pl hpl => by
          rcases hm p hp with rfl | ⟨h, _⟩
          · cases hpl
          · exact hacc_valid p h pl hpl)
        (fun p hp pl hpl => by
          rcases hm p hp with rfl | ⟨h, _⟩
          · cases hpl
          · exact hacc_lt p h pl hpl)
        (fun p hp q hq pl ql hpl hql hlt => by
          rcases hm p hp with rfl | ⟨hp', _⟩
          · cases hpl
          · rcases hm q hq with rfl | ⟨hq', _⟩
            · cases hql
            · exact hacc_mono p hp' q hq' pl ql hpl hql hlt) hok
      refine ⟨hrec.1, hrec.2.1, fun lo hlo_n hlo_a => hrec.2.2 lo hlo_n ?_⟩
      intro p hp pl hpl
      rcases hm p hp with rfl | ⟨h, _⟩
      · cases hpl
      · exact hlo_a p h pl hpl
    | Ok oh =>
      dsimp only at hok
      cases hnid : next_id with
      | none =>
        rw [hnid] at hok
        simp only [bind_ok, uncurry_apply_pair] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set e_ex : core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ) :=
          .Err (.ConstraintIDExhausted k cnt)
        set acc1 : collections.OrderedMap id.ConstraintID _ :=
          ⟨(mapInsertList k e_ex acc.entries).2, _⟩
        have hm := fun p hp => (mapInsertList_mem_iff acc.sorted k e_ex p).mp hp
        have hrec := ih none acc1 htl (hsep_insert _) hit_tl
          (fun p hp pl hpl => by
            rcases hm p hp with rfl | ⟨h, _⟩
            · cases hpl
            · exact hacc_valid p h pl hpl)
          (fun _ _ _ _ _ h => by cases h)
          (fun p hp q hq pl ql hpl hql hlt => by
            rcases hm p hp with rfl | ⟨hp', _⟩
            · cases hpl
            · rcases hm q hq with rfl | ⟨hq', _⟩
              · cases hql
              · exact hacc_mono p hp' q hq' pl ql hpl hql hlt) hok
        refine ⟨hrec.1, hrec.2.1, fun lo _ hlo_a => hrec.2.2 lo (fun _ h => by cases h) ?_⟩
        intro p hp pl hpl
        rcases hm p hp with rfl | ⟨h, _⟩
        · cases hpl
        · exact hlo_a p h pl hpl
      | some raw =>
        rw [hnid] at hok
        simp only [lift, id.OneHotConstraintID.new, oneHotConstraint_clone_eq_ok,
          bind_ok, uncurry_apply_pair] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set pl_new : promotion.PlannedOneHot :=
          { source_constraint_id := k, one_hot_constraint_id := raw, one_hot_constraint := oh }
        set acc1 : collections.OrderedMap id.ConstraintID _ :=
          ⟨(mapInsertList k (.Ok pl_new) acc.entries).2, _⟩
        have hm := fun p hp => (mapInsertList_mem_iff acc.sorted k (.Ok pl_new) p).mp hp
        have hstep : ∀ nxt, U64.checked_add raw 1#u64 = some nxt → raw.val < nxt.val := by
          intro nxt hchk
          have hspec := U64.checked_add_bv_spec raw 1#u64
          rw [hchk] at hspec
          have hval : nxt.val = raw.val + 1 := by simpa using hspec.2.1
          omega
        have hpl_valid : ValidPlannedOneHot inst pl_new :=
          hit_valid (k, .Ok oh) List.mem_cons_self oh rfl
        have hrec := ih (U64.checked_add raw 1#u64) acc1 htl (hsep_insert _) hit_tl
          (fun p hp pl hpl => by
            rcases hm p hp with rfl | ⟨h, _⟩
            · dsimp only at hpl; injection hpl with hpl; subst hpl; exact ⟨hpl_valid, rfl⟩
            · exact hacc_valid p h pl hpl)
          (fun p hp pl hpl nxt hchk => by
            rcases hm p hp with rfl | ⟨h, _⟩
            · dsimp only at hpl; injection hpl with hpl; subst hpl; exact hstep nxt hchk
            · exact Nat.lt_trans (hacc_lt p h pl hpl raw hnid) (hstep nxt hchk))
          (fun p hp q hq pl ql hpl hql hlt => by
            rcases hm p hp with rfl | ⟨hp', _⟩ <;> rcases hm q hq with rfl | ⟨hq', _⟩
            · exact absurd hlt (Nat.lt_irrefl _)
            · exfalso
              have := hsep q hq' (k, .Ok oh) List.mem_cons_self
              dsimp only at hlt this; omega
            · dsimp only at hql; injection hql with hql; subst hql
              exact hacc_lt p hp' pl hpl raw hnid
            · exact hacc_mono p hp' q hq' pl ql hpl hql hlt) hok
        refine ⟨hrec.1, hrec.2.1, fun lo hlo_n hlo_a => hrec.2.2 lo ?_ ?_⟩
        · intro nxt hchk; exact le_of_lt (Nat.lt_of_le_of_lt (hlo_n raw rfl) (hstep nxt hchk))
        · intro p hp pl hpl
          rcases hm p hp with rfl | ⟨h, _⟩
          · dsimp only at hpl; injection hpl with hpl; subst hpl; exact hlo_n raw rfl
          · exact hlo_a p h pl hpl

/-! ## `reify_one_hot_row` and `reify_one_hot_requests` -/

private def OneHotRowReifySpec (inst : instance.Instance ℚ)
    (res : promotion.OneHotRowReify ℚ) : Prop :=
  match res with
  | .PendingNative => True
  | .Rejected _ => True
  | .Infeasible _ => ∀ x, ¬ FullFeasible inst x
  | .LeftRegular loc =>
    ∀ p ∈ loc.entries, (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2

theorem reify_one_hot_row_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (row_id : id.ConstraintID) (members : collections.OrderedSet id.VariableID)
    {res : promotion.OneHotRowReify ℚ}
    (hok : promotion.reify_one_hot_row ratScalar pvInst view row_id members exactTol = ok res) :
    OneHotRowReifySpec inst res := by
  unfold promotion.reify_one_hot_row at hok
  rcases bind_eq_ok hok with ⟨b_any, _, hok⟩
  cases b_any with
  | false =>
    rw [if_neg (by decide)] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
  | true =>
    rw [if_pos rfl] at hok
    have hrow := hvc.2.2.2.1 row_id
    cases hlu : mapLookup row_id inst.constraints.entries with
    | none =>
      rw [hlu] at hrow
      rcases hrow with hmiss | ⟨eq, hnl⟩
      · rw [hmiss, bind_ok] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
      · rw [hnl, bind_ok] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
    | some c =>
      rw [hlu] at hrow
      have hc_mem : (row_id, c) ∈ inst.constraints.entries :=
        (mapLookup_eq_some_iff inst.constraints.sorted row_id c).mp hlu
      have hwf_c : WellFormedLinear c.function := hwf.2.2.1 (row_id, c) hc_mem
      rw [hrow, bind_ok] at hok
      dsimp only at hok
      unfold constraint.Constraint.impl.equality at hok
      rcases equality_ne_eq_zero_spec c.equality with ⟨b_eq, hb_eq, hb_iff⟩
      rw [bind_ok, hb_eq, bind_ok] at hok
      cases b_eq with
      | true =>
        rw [if_pos rfl] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
      | false =>
        have hce : c.equality = .EqualToZero := Classical.byContradiction (fun hne => by
          have := hb_iff.mpr hne; cases this)
        rw [if_neg (by decide)] at hok
        unfold constraint.Constraint.impl.function at hok
        rw [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨rcard, hrcard, hok⟩
        cases rcard with
        | Err err =>
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | Ok pair =>
          rcases pair with ⟨live, ones⟩
          simp only [uncurry_apply_pair] at hok
          -- Extract `check_cardinality` guarantees: `c.function.terms` keys = `live.entries`,
          -- and every variable in `live` is a Binary decision variable in `inst`.
          have ⟨hlive_bin, hterms_keys⟩ :
              (∀ v ∈ live.entries, ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧
                dv.kind = .Binary) ∧
              c.function.terms.entries.map Prod.fst = live.entries := by
            unfold promotion.check_cardinality tolerance.Tolerance.impl.eps at hrcard
            simp only [exactTol, ratScalar_add_ref, add_zero, ratScalar_one, ratScalar_lt_ref,
              show (0 : ℚ) < 1 by norm_num, decide_true, ↓reduceIte, bind_ok] at hrcard
            rcases bind_eq_ok hrcard with ⟨rscan, hrscan, hrcard⟩
            cases rscan with
            | Err e =>
              unfold core.result.Result.Insts.CoreOpsTry.branch
                core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual
                core.convert.FromSame at hrcard
              simp at hrcard
            | Ok pair' =>
              rcases pair' with ⟨live', ones'⟩
              simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok,
                uncurry_apply_pair] at hrcard
              unfold linear.Linear.impl.terms at hrcard
              rw [bind_ok] at hrcard
              rcases bind_eq_ok hrcard with ⟨b_eqk, hb_eqk, hrcard⟩
              cases b_eqk with
              | false =>
                rw [if_neg (by decide)] at hrcard
                exact absurd (ok_eq_ok_iff.mp hrcard) (by simp)
              | true =>
                rw [if_pos rfl] at hrcard
                have hp := ok_eq_ok_iff.mp hrcard
                injection hp with hp
                have hle : live' = live := (Prod.mk.inj hp).1
                subst hle
                unfold promotion.scan_cardinality_members collections.OrderedSet.new
                  collections.OrderedSet.iter at hrscan
                simp only [ratScalar_one, bind_ok] at hrscan
                have ⟨hmem_bin, hlive_sub⟩ :=
                  scan_cardinality_members_loop_spec pvInst view inst hvc
                    members.entries row_id ⟨[], List.Pairwise.nil⟩ 0#usize hrscan
                unfold promotion.terms_keys_eq_set collections.OrderedMap.iter
                  collections.OrderedSet.iter at hb_eqk
                simp only [bind_ok] at hb_eqk
                have hkeys := terms_keys_eq_set_loop_true c.function.terms.entries live'.entries hb_eqk
                refine ⟨fun v hv => ?_, hkeys⟩
                rcases hlive_sub v hv with hnil | hsel
                · cases hnil
                · exact hmem_bin v hsel
          have hbin_terms : ∀ x, FullFeasible inst x →
              ∀ p ∈ c.function.terms.entries, x p.1 = 0 ∨ x p.1 = 1 := by
            intro x hf p hp
            have hp_live : p.1 ∈ live.entries := by
              rw [← hterms_keys]; exact List.mem_map.mpr ⟨p, hp, rfl⟩
            rcases hlive_bin p.1 hp_live with ⟨dv, hdv_mem, hdv_bin⟩
            exact (binary_val_of_feasible hf hdv_mem hdv_bin).1
          unfold linear.Linear.constant_term linear.Linear.impl.terms
            collections.OrderedMap.iter collections.MapIter.next at hok
          simp only [bind_ok] at hok
          cases hterms : c.function.terms.entries with
          | nil =>
            rw [hterms] at hok
            simp only [bind_ok, uncurry_apply_pair, tolerance.Tolerance.approx_is_zero,
              ratScalar_zero, approx_eq_exact] at hok
            by_cases hc0 : c.function.constant = 0
            · simp only [hc0, decide_true, ↓reduceIte] at hok
              unfold collections.OrderedMap.new at hok
              rw [bind_ok] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr
              intro p hp; cases hp
            · simp only [hc0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr
              intro x hf
              have hch := hf.2.2.2.1 (row_id, c) hc_mem
              simp [ConstraintHolds, EqualityHolds, hce, evalLinear_eq, hterms] at hch
              exact hc0 hch
          | cons first rest =>
            rcases first with ⟨fk, fc⟩
            rw [hterms] at hok
            simp only [variableID_from_raw, bind_ok, uncurry_apply_pair, coeff_value_rat,
              ratScalar_clone] at hok
            have hfc_ne : fc ≠ 0 := hwf_c (fk, fc) (by rw [hterms]; exact List.mem_cons_self)
            rcases bind_eq_ok hok with ⟨b_cc, hb_cc, hok⟩
            cases b_cc with
            | false =>
              rw [if_neg (by decide)] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
            | true =>
              rw [if_pos rfl] at hok
              unfold promotion.check_common_coeff collections.OrderedMap.iter at hb_cc
              rw [bind_ok] at hb_cc
              have hcommon := check_common_coeff_loop_true c.function.terms.entries fc hb_cc
              simp only [ratScalar_neg_ref, ratScalar_eq_ref, bind_ok] at hok
              by_cases hconst : c.function.constant = -fc
              · simp only [hconst, decide_true, ↓reduceIte] at hok
                rcases bind_eq_ok hok with ⟨len_u, hlen_u, hok⟩
                have hlen_val : len_u.val = live.entries.length := by
                  unfold collections.OrderedSet.len at hlen_u
                  split_ifs at hlen_u with hle
                  · have h := ok_eq_ok_iff.mp hlen_u; subst h; simp
                  · simp [Result.fail_eq_vis] at hlen_u
                by_cases hgt1 : len_u > 1#usize
                · rw [if_pos hgt1] at hok
                  have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
                · rw [if_neg hgt1] at hok
                  simp only [tolerance.Tolerance.approx_is_zero, ratScalar_zero, approx_eq_exact,
                    hfc_ne, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_one,
                    bind_ok] at hok
                  have hrest_nil : rest = [] := by
                    have hlen_le : live.entries.length ≤ 1 := by
                      have hnot : ¬ (1 < len_u.val) := by
                        simpa [GT.gt, UScalar.lt_equiv] using hgt1
                      omega
                    have hlen_eq : c.function.terms.entries.length = live.entries.length := by
                      simpa using congrArg List.length hterms_keys
                    rw [hterms] at hlen_eq
                    cases rest with
                    | nil => rfl
                    | cons _ _ => simp at hlen_eq; omega
                  have hfk_live : fk ∈ live.entries := by
                    rw [← hterms_keys, hterms]; exact List.mem_cons_self
                  rcases hlive_bin fk hfk_live with ⟨dv, hdv_mem, _⟩
                  have hlu_dv : mapLookup fk inst.decision_variables.entries = some dv :=
                    (mapLookup_eq_some_iff inst.decision_variables.sorted fk dv).mpr hdv_mem
                  rw [hvc.1 fk, bind_ok, hlu_dv] at hok
                  dsimp only at hok
                  rcases check_value_consistency_rat_spec dv 1 with ⟨b_ok, hb_ok, hb_ok_false⟩
                  rw [hb_ok, bind_ok] at hok
                  have hforce_one : ∀ x, FullFeasible inst x → x fk = 1 := by
                    intro x hf
                    have hch := hf.2.2.2.1 (row_id, c) hc_mem
                    simp only [ConstraintHolds, EqualityHolds, hce, evalLinear_eq, hterms,
                      hrest_nil, evalTerms_cons, evalTerms_nil, add_zero, hconst] at hch
                    have hmul : fc * (x fk - 1) = 0 := by linarith
                    rcases mul_eq_zero.mp hmul with h0 | h1
                    · exact absurd h0 hfc_ne
                    · linarith
                  cases b_ok with
                  | true =>
                    rw [if_pos rfl] at hok
                    unfold collections.OrderedMap.new collections.OrderedMap.insert at hok
                    simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
                    have hr := ok_eq_ok_iff.mp hok; subst hr
                    intro p hp
                    simp only [mapInsertList, List.mem_singleton] at hp
                    subst hp
                    exact ⟨⟨dv, hdv_mem⟩, hforce_one⟩
                  | false =>
                    rw [if_neg (by decide)] at hok
                    have hr := ok_eq_ok_iff.mp hok; subst hr
                    intro x hf
                    have hdom := domain_holds_of_feasible hf hdv_mem
                    rw [hforce_one x hf] at hdom
                    exact hb_ok_false rfl hdom
              · simp only [hconst, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                -- Helper for the `may_satisfy_binary_sum` fallback used in all 3 remaining branches.
                have hfallback :
                    ∀ {r_out : promotion.OneHotRowReify ℚ},
                      (do
                        let i ← collections.OrderedSet.len id.VariableID.Insts.Ommx_coreIdIdKey live
                        let b ← promotion.may_satisfy_binary_sum ratScalar fc c.function.constant i exactTol
                        if b then ok (promotion.OneHotRowReify.Rejected (.UnexpectedConstant row_id))
                        else ok (promotion.OneHotRowReify.Infeasible row_id)) = ok r_out →
                      OneHotRowReifySpec inst r_out := by
                  intro r_out hf_ok
                  rcases bind_eq_ok hf_ok with ⟨len_u, hlen_u, hf_ok⟩
                  have hlen_val : len_u.val = live.entries.length := by
                    unfold collections.OrderedSet.len at hlen_u
                    split_ifs at hlen_u with hle
                    · have h := ok_eq_ok_iff.mp hlen_u; subst h; simp
                    · simp [Result.fail_eq_vis] at hlen_u
                  rcases bind_eq_ok hf_ok with ⟨b_ms, hb_ms, hf_ok⟩
                  cases b_ms with
                  | true =>
                    rw [if_pos rfl] at hf_ok
                    have hr := ok_eq_ok_iff.mp hf_ok; subst hr; trivial
                  | false =>
                    rw [if_neg (by decide)] at hf_ok
                    have hr := ok_eq_ok_iff.mp hf_ok; subst hr
                    have hno := may_satisfy_binary_sum_false_spec fc c.function.constant len_u hb_ms
                    intro x hf
                    have hch : evalLinear c.function x = 0 := by
                      have h := hf.2.2.2.1 (row_id, c) hc_mem
                      simpa [ConstraintHolds, EqualityHolds, hce] using h
                    rw [evalLinear_eq, evalTerms_common_binary c.function.terms.entries fc x hcommon
                      (hbin_terms x hf)] at hch
                    have hk_le : (c.function.terms.entries.filter (fun p => decide (x p.1 = 1))).length
                        ≤ len_u.val := by
                      rw [hlen_val, ← (by simpa using congrArg List.length hterms_keys :
                        c.function.terms.entries.length = live.entries.length)]
                      exact List.length_filter_le _ _
                    exact hno _ hk_le hch
                by_cases hones : ones = 1#usize
                · rw [if_pos hones] at hok
                  simp only [ratScalar_is_zero, bind_ok] at hok
                  by_cases hc0 : c.function.constant = 0
                  · simp only [hc0, decide_true, ↓reduceIte, tolerance.Tolerance.approx_is_zero,
                      ratScalar_zero, approx_eq_exact, hfc_ne, decide_false, bind_ok] at hok
                    rcases bind_eq_ok hok with ⟨ost, host, hok⟩
                    unfold promotion.stage_zeros_for_live collections.OrderedMap.new
                      collections.OrderedSet.iter at host
                    simp only [ratScalar_zero, bind_ok] at host
                    have hst_spec := stage_zeros_for_live_loop_spec pvInst view inst hvc
                      live.entries ⟨[], List.Pairwise.nil⟩
                      (fun v hv => let ⟨dv, hdv, _⟩ := hlive_bin v hv; ⟨dv, hdv⟩) host
                    have hall_zero : ∀ x, FullFeasible inst x → ∀ v ∈ live.entries, x v = 0 := by
                      intro x hf v hv
                      have hch : evalLinear c.function x = 0 := by
                        have h := hf.2.2.2.1 (row_id, c) hc_mem
                        simpa [ConstraintHolds, EqualityHolds, hce] using h
                      rw [evalLinear_eq, evalTerms_common_binary c.function.terms.entries fc x hcommon
                        (hbin_terms x hf), hc0, add_zero] at hch
                      rcases mul_eq_zero.mp hch with hk0 | h0
                      · have hlen0 : (c.function.terms.entries.filter
                            (fun p => decide (x p.1 = 1))).length = 0 := Nat.cast_eq_zero.mp hk0
                        have hz := (filter_ones_eq_zero_iff c.function.terms.entries x
                          (hbin_terms x hf)).mp hlen0
                        rw [← hterms_keys] at hv
                        rcases List.mem_map.mp hv with ⟨p, hp, rfl⟩
                        exact hz p hp
                      · exact absurd h0 hfc_ne
                    cases ost with
                    | none =>
                      have hr := ok_eq_ok_iff.mp hok; subst hr
                      rcases hst_spec with ⟨v, hv, hne⟩
                      exact fun x hf => hne x hf (hall_zero x hf v hv)
                    | some loc =>
                      have hr := ok_eq_ok_iff.mp hok; subst hr
                      intro p hp
                      rcases hst_spec p hp with hnil | ⟨hv, hp2⟩
                      · cases hnil
                      · rcases hlive_bin p.1 hv with ⟨dv, hdv, _⟩
                        exact ⟨⟨dv, hdv⟩, fun x hf => by rw [hp2]; exact hall_zero x hf p.1 hv⟩
                  · simp only [hc0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                    exact hfallback hok
                · rw [if_neg hones] at hok
                  exact hfallback hok

/-! ## Batch Planner: `reify_one_hot_requests`, `fold_native_one_hot_plan`, `merge_derived_fixes`, and `plan_reify_one_hot_view_sound` -/

private theorem reify_one_hot_requests_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (it : List (Std.U64 × collections.OrderedSet id.VariableID))
    (pend : collections.OrderedSet id.ConstraintID)
    (outs : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
    (der : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ))
    (houts_inf : ∀ p ∈ outs.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x)
    (houts_nodet : ∀ p ∈ outs.entries, p.2 ≠ .Determined)
    (hder : ∀ d ∈ der.val, ∀ p ∈ d.2.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    {pend' : collections.OrderedSet id.ConstraintID}
    {outs' : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    {der' : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ)}
    (hok : promotion.reify_one_hot_requests_loop ratScalar pvInst it view exactTol
      pend outs der = ok (pend', outs', der')) :
    (∀ p ∈ outs'.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ outs'.entries, p.2 ≠ .Determined) ∧
    (∀ d ∈ der'.val, ∀ p ∈ d.2.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2) := by
  induction it generalizing pend outs der with
  | nil =>
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok
    have h1 := (Prod.mk.inj hp).1
    have h2 := (Prod.mk.inj (Prod.mk.inj hp).2).1
    have h3 := (Prod.mk.inj (Prod.mk.inj hp).2).2
    subst h1; subst h2; subst h3
    exact ⟨houts_inf, houts_nodet, hder⟩
  | cons hd tl ih =>
    rcases hd with ⟨rid, members⟩
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨ohrr, hohrr, hok⟩
    have hspec := reify_one_hot_row_spec pvInst view inst hvc hwf rid members hohrr
    cases ohrr with
    | PendingNative =>
      unfold collections.OrderedSet.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      exact ih ⟨_, _⟩ outs der houts_inf houts_nodet hder hok
    | LeftRegular loc =>
      unfold collections.OrderedMap.insert collections.OrderedMap.is_empty at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set outs1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid .LeftRegular outs.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff outs.sorted rid .LeftRegular p).mp hp
      have hinf1 : ∀ p ∈ outs1.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x := by
        intro p hp cid' h
        rcases hm p hp with rfl | ⟨h', _⟩
        · cases h
        · exact houts_inf p h' cid' h
      have hnd1 : ∀ p ∈ outs1.entries, p.2 ≠ .Determined := by
        intro p hp
        rcases hm p hp with rfl | ⟨h', _⟩
        · simp
        · exact houts_nodet p h'
      by_cases hemp : loc.entries.isEmpty = true
      · simp only [hemp, ↓reduceIte] at hok
        exact ih pend outs1 der hinf1 hnd1 hder hok
      · simp only [hemp, Bool.false_eq_true, ↓reduceIte] at hok
        rcases bind_eq_ok hok with ⟨der1, hpush, hok⟩
        have hder1 : ∀ d ∈ der1.val, ∀ p ∈ d.2.entries,
            (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
            ∀ x, FullFeasible inst x → x p.1 = p.2 := by
          intro d hd
          rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hd
          rcases hd with hd_old | rfl
          · exact hder d hd_old
          · exact hspec
        exact ih pend outs1 der1 hinf1 hnd1 hder1 hok
    | Infeasible cid =>
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set outs1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Infeasible cid) outs.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff outs.sorted rid (.Infeasible cid) p).mp hp
      have hinf1 : ∀ p ∈ outs1.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x := by
        intro p hp cid' h
        rcases hm p hp with rfl | ⟨h', _⟩
        · exact hspec
        · exact houts_inf p h' cid' h
      have hnd1 : ∀ p ∈ outs1.entries, p.2 ≠ .Determined := by
        intro p hp
        rcases hm p hp with rfl | ⟨h', _⟩
        · simp
        · exact houts_nodet p h'
      exact ih pend outs1 der hinf1 hnd1 hder hok
    | Rejected err =>
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set outs1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Rejected err) outs.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff outs.sorted rid (.Rejected err) p).mp hp
      have hinf1 : ∀ p ∈ outs1.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x := by
        intro p hp cid' h
        rcases hm p hp with rfl | ⟨h', _⟩
        · cases h
        · exact houts_inf p h' cid' h
      have hnd1 : ∀ p ∈ outs1.entries, p.2 ≠ .Determined := by
        intro p hp
        rcases hm p hp with rfl | ⟨h', _⟩
        · simp
        · exact houts_nodet p h'
      exact ih pend outs1 der hinf1 hnd1 hder hok

private theorem fold_native_one_hot_plan_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × core.result.Result promotion.PlannedOneHot
      (promotion.OneHotPromotionError ℚ)))
    (outs : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
    (promos : alloc.vec.Vec promotion.PlannedOneHot)
    (hit_valid : ∀ p ∈ it, ∀ pl, p.2 = .Ok pl →
      ValidPlannedOneHot inst pl ∧ pl.source_constraint_id = p.1)
    (hit_mono : ∀ p ∈ it, ∀ q ∈ it, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.one_hot_constraint_id.val < ql.one_hot_constraint_id.val)
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (houts_inf : ∀ p ∈ outs.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x)
    (houts_nodet : ∀ p ∈ outs.entries, p.2 ≠ .Determined)
    (hpromos_valid : ∀ pl ∈ promos.val, ValidPlannedOneHot inst pl)
    (hpromos_src_pw : promos.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val))
    (hpromos_oh_pw : promos.val.Pairwise (fun a b => a.one_hot_constraint_id.val < b.one_hot_constraint_id.val))
    (hsep_src : ∀ pl ∈ promos.val, ∀ q ∈ it, pl.source_constraint_id.val < q.1.val)
    (hsep_oh : ∀ pl ∈ promos.val, ∀ q ∈ it, ∀ ql, q.2 = .Ok ql →
      pl.one_hot_constraint_id.val < ql.one_hot_constraint_id.val)
    {outs' : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    {promos' : alloc.vec.Vec promotion.PlannedOneHot}
    (hok : promotion.fold_native_one_hot_plan_loop ratScalar it outs promos = ok (outs', promos')) :
    (∀ p ∈ outs'.entries, ∀ cid', p.2 = .Infeasible cid' → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ outs'.entries, p.2 ≠ .Determined) ∧
    (∀ pl ∈ promos'.val, ValidPlannedOneHot inst pl) ∧
    promos'.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val) ∧
    promos'.val.Pairwise (fun a b => a.one_hot_constraint_id.val < b.one_hot_constraint_id.val) ∧
    (∀ pl ∈ promos'.val, pl ∈ promos.val ∨ ∃ p ∈ it, p.2 = .Ok pl) := by
  induction it generalizing outs promos with
  | nil =>
    unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok
    have h1 := (Prod.mk.inj hp).1
    have h2 := (Prod.mk.inj hp).2
    subst h1; subst h2
    exact ⟨houts_inf, houts_nodet, hpromos_valid, hpromos_src_pw, hpromos_oh_pw, fun pl h => Or.inl h⟩
  | cons hd tl ih =>
    rcases hd with ⟨rid, r⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hit_tl := fun p hp => hit_valid p (List.mem_cons_of_mem _ hp)
    have hmono_tl := fun p hp q hq => hit_mono p (List.mem_cons_of_mem _ hp) q (List.mem_cons_of_mem _ hq)
    cases r with
    | Err err =>
      rcases bind_eq_ok hok with ⟨err', _, hok⟩
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set outs1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Rejected (.Promotion err')) outs.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff outs.sorted rid (.Rejected (.Promotion err')) p).mp hp
      have hrec := ih outs1 promos hit_tl hmono_tl htl
        (fun p hp cid' h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact houts_inf p h' cid' h)
        (fun p hp => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · simp
          · exact houts_nodet p h')
        hpromos_valid hpromos_src_pw hpromos_oh_pw
        (fun pl hpl q hq => hsep_src pl hpl q (List.mem_cons_of_mem _ hq))
        (fun pl hpl q hq => hsep_oh pl hpl q (List.mem_cons_of_mem _ hq)) hok
      refine ⟨hrec.1, hrec.2.1, hrec.2.2.1, hrec.2.2.2.1, hrec.2.2.2.2.1, fun pl hpl => ?_⟩
      rcases hrec.2.2.2.2.2 pl hpl with h1 | ⟨p, hp, heq⟩
      · exact Or.inl h1
      · exact Or.inr ⟨p, List.mem_cons_of_mem _ hp, heq⟩
    | Ok pl =>
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, plannedOneHot_clone_eq_ok, bind_ok, uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨promos1, hpush, hok⟩
      set outs1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Promoted pl.one_hot_constraint_id) outs.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff outs.sorted rid (.Promoted pl.one_hot_constraint_id) p).mp hp
      have ⟨hpl_val, hpl_src⟩ := hit_valid (rid, .Ok pl) List.mem_cons_self pl rfl
      have hpush_val := vec_push_eq_ok hpush
      have hsrc_pw1 : promos1.val.Pairwise
          (fun a b => a.source_constraint_id.val < b.source_constraint_id.val) := by
        rw [hpush_val, List.pairwise_append]
        refine ⟨hpromos_src_pw, List.pairwise_singleton _ _, fun a ha b hb => ?_⟩
        rw [List.mem_singleton] at hb; rw [hb, hpl_src]
        exact hsep_src a ha (rid, .Ok pl) List.mem_cons_self
      have hoh_pw1 : promos1.val.Pairwise
          (fun a b => a.one_hot_constraint_id.val < b.one_hot_constraint_id.val) := by
        rw [hpush_val, List.pairwise_append]
        refine ⟨hpromos_oh_pw, List.pairwise_singleton _ _, fun a ha b hb => ?_⟩
        rw [List.mem_singleton] at hb; rw [hb]
        exact hsep_oh a ha (rid, .Ok pl) List.mem_cons_self pl rfl
      have hrec := ih outs1 promos1 hit_tl hmono_tl htl
        (fun p hp cid' h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact houts_inf p h' cid' h)
        (fun p hp => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · simp
          · exact houts_nodet p h')
        (fun pl' hx => by
          rw [hpush_val, List.mem_append, List.mem_singleton] at hx
          rcases hx with hx' | hx'
          · exact hpromos_valid pl' hx'
          · rw [hx']; exact hpl_val)
        hsrc_pw1 hoh_pw1
        (fun a ha q hq => by
          rw [hpush_val, List.mem_append, List.mem_singleton] at ha
          rcases ha with ha' | ha'
          · exact hsep_src a ha' q (List.mem_cons_of_mem _ hq)
          · rw [ha', hpl_src]; exact hhd q hq)
        (fun a ha q hq ql hql => by
          rw [hpush_val, List.mem_append, List.mem_singleton] at ha
          rcases ha with ha' | ha'
          · exact hsep_oh a ha' q (List.mem_cons_of_mem _ hq) ql hql
          · rw [ha']; exact hit_mono (rid, .Ok pl) List.mem_cons_self q (List.mem_cons_of_mem _ hq)
              pl ql rfl hql (hhd q hq)) hok
      refine ⟨hrec.1, hrec.2.1, hrec.2.2.1, hrec.2.2.2.1, hrec.2.2.2.2.1, fun pl' hx => ?_⟩
      rcases hrec.2.2.2.2.2 pl' hx with h1 | ⟨p, hp, heq⟩
      · rw [hpush_val, List.mem_append, List.mem_singleton] at h1
        rcases h1 with h1' | h1'
        · exact Or.inl h1'
        · rw [h1']; exact Or.inr ⟨(rid, .Ok pl), List.mem_cons_self, rfl⟩
      · exact Or.inr ⟨p, List.mem_cons_of_mem _ hp, heq⟩

def MergeResultSpec (inst : instance.Instance ℚ)
    (res : core.result.Result (collections.OrderedMap id.VariableID ℚ)
      (promotion.BatchInfeasibility ℚ)) : Prop :=
  match res with
  | .Err _ => ∀ x, ¬ FullFeasible inst x
  | .Ok out => ∀ p ∈ out.entries,
    (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
    ∀ x, FullFeasible inst x → x p.1 = p.2

private theorem merge_one_local_map_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (it : List (Std.U64 × ℚ)) (acc : collections.OrderedMap id.VariableID ℚ)
    (hit : ∀ p ∈ it, (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hacc : ∀ p ∈ acc.entries, (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    {res : core.result.Result (collections.OrderedMap id.VariableID ℚ) (promotion.BatchInfeasibility ℚ)}
    (hok : promotion.merge_one_local_map_loop ratScalar pvInst it view exactTol acc = ok res) :
    MergeResultSpec inst res := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.merge_one_local_map_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨vid, val⟩
    unfold promotion.merge_one_local_map_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rw [hvc.1 vid, bind_ok] at hok
    rcases hit (vid, val) List.mem_cons_self with ⟨⟨dv, hdv_mem⟩, hvid_eq⟩
    have hlu : mapLookup vid inst.decision_variables.entries = some dv :=
      (mapLookup_eq_some_iff inst.decision_variables.sorted vid dv).mpr hdv_mem
    rw [hlu] at hok
    dsimp only at hok
    rcases check_value_consistency_rat_spec dv val with ⟨b_dom, hb_dom, hb_dom_false⟩
    rw [hb_dom, bind_ok] at hok
    cases b_dom with
    | false =>
      rw [if_neg (by decide)] at hok
      simp only [ratScalar_clone, bind_ok] at hok
      have hr := ok_eq_ok_iff.mp hok; subst hr
      intro x hf
      have hdom := domain_holds_of_feasible hf hdv_mem
      rw [hvid_eq x hf] at hdom
      exact hb_dom_false rfl hdom
    | true =>
      rw [if_pos rfl] at hok
      unfold promotion.check_derived_fix_conflict collections.OrderedMap.get at hok
      simp only [variableID_raw_id, bind_ok] at hok
      have hstep_ok :
          (do
            let t ← ratScalar.corecloneCloneInst.clone val
            let (_, fixes1) ← collections.OrderedMap.insert id.VariableID.Insts.Ommx_coreIdIdKey acc vid t
            promotion.merge_one_local_map_loop ratScalar pvInst tl view exactTol fixes1) = ok res →
          MergeResultSpec inst res := by
        intro hcont
        unfold collections.OrderedMap.insert at hcont
        simp only [ratScalar_clone, variableID_raw_id, bind_ok, uncurry_apply_pair] at hcont
        set acc1 : collections.OrderedMap id.VariableID ℚ :=
          ⟨(mapInsertList vid val acc.entries).2, _⟩
        have hacc1 : ∀ p ∈ acc1.entries,
            (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
            ∀ x, FullFeasible inst x → x p.1 = p.2 := by
          intro p hp
          rcases (mapInsertList_mem_iff acc.sorted vid val p).mp hp with rfl | ⟨hprev, _⟩
          · exact ⟨⟨dv, hdv_mem⟩, hvid_eq⟩
          · exact hacc p hprev
        exact ih acc1 (fun p hp => hit p (List.mem_cons_of_mem _ hp)) hacc1 hcont
      cases hlu_acc : mapLookup vid acc.entries with
      | none =>
        rw [hlu_acc] at hok
        simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch] at hok
        exact hstep_ok hok
      | some old =>
        rw [hlu_acc] at hok
        simp only [ratScalar_eq_ref, bind_ok] at hok
        by_cases heq : old = val
        · simp only [heq, decide_true, ↓reduceIte, bind_ok,
            core.result.Result.Insts.CoreOpsTry.branch] at hok
          exact hstep_ok hok
        · simp only [heq, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone, bind_ok,
            core.result.Result.Insts.CoreOpsTry.branch, from_residual_err_eq] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          have hold_mem : (vid, old) ∈ acc.entries :=
            (mapLookup_eq_some_iff acc.sorted vid old).mp hlu_acc
          intro x hf
          have h1 := (hacc (vid, old) hold_mem).2 x hf
          have h2 := hvid_eq x hf
          exact heq (h1.symm.trans h2)

theorem merge_derived_fixes_loop_spec {V ID E : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (outs : collections.OrderedMap id.ConstraintID (promotion.ReifiedPromotion ID E))
    (derived : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ))
    (hder : ∀ d ∈ derived.val, ∀ p ∈ d.2.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    (fixes : collections.OrderedMap id.VariableID ℚ)
    (hfixes : ∀ p ∈ fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    (i : Usize) (_ : i.val ≤ derived.val.length)
    {res : core.result.Result (collections.OrderedMap id.VariableID ℚ) (promotion.BatchInfeasibility ℚ)}
    (hok : promotion.merge_derived_fixes_loop ratScalar pvInst view outs derived exactTol
      fixes i = ok res) :
    MergeResultSpec inst res := by
  unfold promotion.merge_derived_fixes_loop at hok
  by_cases hlt : i.val < derived.val.length
  · have hlt_u : i < alloc.vec.Vec.len derived := by
      rw [UScalar.lt_equiv]; simpa [alloc.vec.Vec.len] using hlt
    rw [if_pos hlt_u] at hok
    rcases bind_eq_ok hok with ⟨pair, hidx, hok⟩
    rcases pair with ⟨row_id, om⟩
    simp only [uncurry_apply_pair] at hok
    have hmem : (row_id, om) ∈ derived.val := by
      rw [vec_index_eq_ok derived i hlt] at hidx
      have hget := ok_eq_ok_iff.mp hidx
      rw [← hget]
      exact List.getElem_mem hlt
    rcases bind_eq_ok hok with ⟨b_rej, _, hok⟩
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    cases b_rej with
    | true =>
      rw [if_pos rfl, hi1_eq, bind_ok] at hok
      exact merge_derived_fixes_loop_spec pvInst view inst hvc outs derived hder fixes hfixes
        i1 (by omega) hok
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨rm, hrm, hok⟩
      unfold promotion.merge_one_local_map collections.OrderedMap.iter at hrm
      rw [bind_ok] at hrm
      have hspec := merge_one_local_map_loop_spec pvInst view inst hvc om.entries fixes
        (hder (row_id, om) hmem) hfixes hrm
      cases rm with
      | Err inf =>
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok,
          from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        exact hspec
      | Ok fixes1 =>
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, hi1_eq] at hok
        exact merge_derived_fixes_loop_spec pvInst view inst hvc outs derived hder fixes1 hspec
          i1 (by omega) hok
  · have hnot : ¬ (i < alloc.vec.Vec.len derived) := by
      rw [UScalar.lt_equiv]; simpa [alloc.vec.Vec.len] using hlt
    rw [if_neg hnot] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact hfixes
termination_by derived.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

/-- Internal postcondition for `plan_reify_and_promote_one_hot`, exposing
pairwise strictly increasing promotion IDs, lower bound `inst.next_constraint_id`,
and absence of `.Determined` outcomes prior to `upgrade_determined_outcomes`. -/
def PlanInternalSpec (inst : instance.Instance ℚ)
    (res : core.result.Result (promotion.OneHotReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)) : Prop :=
  match res with
  | .Err _ => ∀ x, ¬ FullFeasible inst x
  | .Ok plan =>
    (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ plan.outcomes.entries, p.2 ≠ .Determined) ∧
    (∀ pl ∈ plan.promotions.val, ValidPlannedOneHot inst pl) ∧
    plan.promotions.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val) ∧
    plan.promotions.val.Pairwise (fun a b => a.one_hot_constraint_id.val < b.one_hot_constraint_id.val) ∧
    (∀ pl ∈ plan.promotions.val,
      ∃ lo : Std.U64, inst.next_constraint_id = some lo ∧ lo.val ≤ pl.one_hot_constraint_id.val) ∧
    (∀ p ∈ plan.derived_fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)

theorem plan_reify_one_hot_view_internal {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    {res : core.result.Result (promotion.OneHotReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)}
    (hplan : promotion.plan_reify_and_promote_one_hot ratScalar pvInst view request exactTol =
      ok res) :
    PlanInternalSpec inst res := by
  unfold promotion.plan_reify_and_promote_one_hot at hplan
  rcases bind_eq_ok hplan with ⟨triple, hreq, hplan⟩
  rcases triple with ⟨pend, init_outs, der⟩
  simp only [uncurry_apply_pair] at hplan
  unfold promotion.reify_one_hot_requests collections.OrderedSet.new
    collections.OrderedMap.new collections.OrderedMap.iter at hreq
  simp only [bind_ok] at hreq
  have ⟨hinit_inf, hinit_nd, hder_spec⟩ :=
    reify_one_hot_requests_loop_spec pvInst view inst hvc hwf request.entries
      ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩ (alloc.vec.Vec.new _)
      (fun p hp => by cases hp) (fun p hp => by cases hp)
      (fun d hd => by simp [alloc.vec.Vec.new] at hd) hreq
  rcases bind_eq_ok hplan with ⟨native, hnative, hplan⟩
  -- Analyze `plan_promote_one_hot`:
  have ⟨hnat_valid, hnat_mono, hnat_ge⟩ :
      (∀ p ∈ native.entries, ∀ pl, p.2 = .Ok pl →
        ValidPlannedOneHot inst pl ∧ pl.source_constraint_id = p.1) ∧
      (∀ p ∈ native.entries, ∀ q ∈ native.entries, ∀ pl ql,
        p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
        pl.one_hot_constraint_id.val < ql.one_hot_constraint_id.val) ∧
      (∀ p ∈ native.entries, ∀ pl, p.2 = .Ok pl →
        ∃ lo : Std.U64, inst.next_constraint_id = some lo ∧
          lo.val ≤ pl.one_hot_constraint_id.val) := by
    unfold promotion.plan_promote_one_hot at hnative
    rcases bind_eq_ok hnative with ⟨chk_pair, hchk, hnative⟩
    rcases chk_pair with ⟨checked, pcount⟩
    simp only [uncurry_apply_pair] at hnative
    unfold promotion.check_one_hot_candidates collections.OrderedMap.new
      collections.OrderedSet.iter at hchk
    simp only [bind_ok] at hchk
    have hchk_spec := check_one_hot_candidates_loop_spec pvInst view inst hvc hwf pend.entries
      ⟨[], List.Pairwise.nil⟩ 0#usize (fun p hp => by cases hp) hchk
    rw [hvc.2.2.2.2.2.1, bind_ok] at hnative
    rcases bind_eq_ok hnative with ⟨b_cap, _, hnative⟩
    cases b_cap with
    | true =>
      rw [if_pos rfl] at hnative
      unfold promotion.allocate_one_hot_ids collections.OrderedMap.new
        collections.OrderedMap.iter at hnative
      simp only [bind_ok] at hnative
      have ⟨hv, hm, hge⟩ := allocate_one_hot_ids_loop_full inst checked.entries
        inst.next_constraint_id pcount ⟨[], List.Pairwise.nil⟩ checked.sorted
        (fun p hp => by cases hp) hchk_spec
        (fun p hp => by cases hp) (fun p hp => by cases hp)
        (fun p hp => by cases hp) hnative
      refine ⟨hv, hm, fun p hp pl hpl => ?_⟩
      cases hnid : inst.next_constraint_id with
      | none =>
        rw [hnid] at hnative
        exact absurd hpl (allocate_one_hot_ids_loop_none checked.entries pcount
          ⟨[], List.Pairwise.nil⟩ (fun q hq => by cases hq) hnative p hp pl)
      | some lo =>
        exact ⟨lo, rfl, hge lo (fun nxt hnxt => by
          rw [hnid] at hnxt; injection hnxt with h; subst h; exact le_refl _)
          (fun q hq => by cases hq) p hp pl hpl⟩
    | false =>
      rw [if_neg (by decide)] at hnative
      unfold promotion.reject_for_id_exhaustion collections.OrderedMap.new
        collections.OrderedMap.iter at hnative
      simp only [bind_ok] at hnative
      have hno := reject_for_id_exhaustion_loop_no_ok checked.entries pcount
        ⟨[], List.Pairwise.nil⟩ (fun p hp => by cases hp) hnative
      exact ⟨fun p hp pl hpl => absurd hpl (hno p hp pl),
        fun p hp _ _ pl _ hpl => absurd hpl (hno p hp pl),
        fun p hp pl hpl => absurd hpl (hno p hp pl)⟩
  rcases bind_eq_ok hplan with ⟨fold_pair, hfold, hplan⟩
  rcases fold_pair with ⟨outs, promos⟩
  simp only [uncurry_apply_pair] at hplan
  unfold promotion.fold_native_one_hot_plan collections.OrderedMap.iter at hfold
  simp only [bind_ok] at hfold
  have ⟨houts_inf, houts_nd, hpromos_val, hsrc_pw, hoh_pw, hpromos_from⟩ :=
    fold_native_one_hot_plan_loop_spec inst native.entries init_outs (alloc.vec.Vec.new _)
      hnat_valid hnat_mono native.sorted hinit_inf hinit_nd
      (fun pl hpl => by simp [alloc.vec.Vec.new] at hpl)
      (by simp [alloc.vec.Vec.new]) (by simp [alloc.vec.Vec.new])
      (fun pl hpl => by simp [alloc.vec.Vec.new] at hpl)
      (fun pl hpl => by simp [alloc.vec.Vec.new] at hpl) hfold
  rcases bind_eq_ok hplan with ⟨rmerge, hmerge, hplan⟩
  unfold promotion.merge_derived_fixes collections.OrderedMap.new at hmerge
  rw [bind_ok] at hmerge
  have hmerge_spec := merge_derived_fixes_loop_spec pvInst view inst hvc outs der hder_spec
    ⟨[], List.Pairwise.nil⟩ (fun p hp => by cases hp) 0#usize (Nat.zero_le _) hmerge
  cases rmerge with
  | Err inf =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok,
      from_residual_err_eq] at hplan
    have hr := ok_eq_ok_iff.mp hplan; subst hr
    exact hmerge_spec
  | Ok fixes =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hplan
    have hr := ok_eq_ok_iff.mp hplan; subst hr
    refine ⟨houts_inf, houts_nd, hpromos_val, hsrc_pw, hoh_pw, ?_, hmerge_spec⟩
    intro pl hpl
    rcases hpromos_from pl hpl with hnil | ⟨p, hp, hpeq⟩
    · simp [alloc.vec.Vec.new] at hnil
    · exact hnat_ge p hp pl hpeq

/-- Main public theorem for view-generic One-Hot reification and promotion planning
(delegated to by `Spec.Theorems.plan_reify_one_hot_view_sound`). -/
theorem plan_reify_one_hot_view_sound {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    {res : core.result.Result (promotion.OneHotReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)}
    (hplan : promotion.plan_reify_and_promote_one_hot ratScalar pvInst view request exactTol =
      ok res) :
    match res with
    | .Err _ => ∀ x, ¬ FullFeasible inst x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
      (∀ p ∈ plan.derived_fixes.entries, ∀ x, FullFeasible inst x → x p.1 = p.2) ∧
      (∀ pl ∈ plan.promotions.val,
        ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
          (∀ x, FullFeasible inst x → OneHotHolds pl.one_hot_constraint x) ∧
          (∀ x,
            (∀ q ∈ inst.decision_variables.entries,
              DomainHolds q.2 (x q.1)) →
            OneHotHolds pl.one_hot_constraint x → ConstraintHolds c x)) := by
  have h := plan_reify_one_hot_view_internal pvInst view inst hvc hwf request hplan
  cases res with
  | Err inf => exact h
  | Ok plan =>
    rcases h with ⟨hinf, _, hval, _, _, _, hfix⟩
    refine ⟨hinf, fun p hp => (hfix p hp).2, fun pl hpl => ?_⟩
    rcases hval pl hpl with ⟨c, hc, _, h1, h2⟩
    exact ⟨c, hc, h1, h2⟩

end OmmxCore.Proofs
