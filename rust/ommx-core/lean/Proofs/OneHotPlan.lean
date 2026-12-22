import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.OrderedMap
import Proofs.Linear

/-! Native OneHot candidate validation. -/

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

/-! ## `build_one_hot_promotion_candidate` -/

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


end OmmxCore.Proofs
