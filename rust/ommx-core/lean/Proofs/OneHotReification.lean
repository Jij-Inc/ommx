import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.OrderedMap
import Proofs.Linear
import Proofs.IndicatorBigM
import Proofs.OneHotPlan

/-!
# AI-Maintained Proofs for End-to-End One-Hot Reification and Promotion

Proves the two main `Instance::reify_and_promote_one_hot` specification theorems:
- `(a)` `reify_promote_one_hot_observable_sound` (observable feasibility, objective,
  `populateState` round-trip, and `Determined` postcondition), and
- `(c)` `reify_promote_one_hot_infeasible_honest` (honesty of both per-request
  `ReifiedPromotion.Infeasible` and outer `ReifyBatchError.Infeasible`).
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

private theorem mapInsertList_cons_lt {V : Type} (k : Std.U64) (v : V) (l : List (Std.U64 × V))
    (hlt : ∀ p ∈ l, k.val < p.1.val) :
    (mapInsertList k v l).2 = (k, v) :: l := by
  cases l with
  | nil => rfl
  | cons hd tl =>
    have h := hlt hd List.mem_cons_self
    simp [mapInsertList, h]

private theorem cloneEntries_rat_eq {K : Type} {l : List (Std.U64 × ℚ)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) :
    collections.cloneEntries (K := K) ratScalar.corecloneCloneInst l = ok ⟨l, hs⟩ := by
  induction l with
  | nil => rfl
  | cons hd tl ih =>
    rcases hd with ⟨k, v⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    unfold collections.cloneEntries
    simp only [ratScalar_clone, bind_ok]
    rw [ih htl, bind_ok]
    congr 1
    simp only [mapInsertList_cons_lt k v tl hhd]

private theorem orderedMap_clone_eq_ok_rat {K : Type} (cK : core.clone.Clone K)
    (m : collections.OrderedMap K ℚ) {m' : collections.OrderedMap K ℚ}
    (h : collections.OrderedMap.Insts.CoreCloneClone.clone cK ratScalar.corecloneCloneInst m =
      ok m') :
    m' = m := by
  unfold collections.OrderedMap.Insts.CoreCloneClone.clone at h
  rw [cloneEntries_rat_eq (K := K) m.sorted] at h
  exact (ok_eq_ok_iff.mp h).symm

private theorem reifiedPromotion_clone_promoted (oh_id : id.OneHotConstraintID) :
    promotion.ReifiedPromotion.Insts.CoreCloneClone.clone
      id.OneHotConstraintID.Insts.CoreCloneClone
      (promotion.OneHotReifyError.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
      (.Promoted oh_id) = ok (.Promoted oh_id) := by
  simp [promotion.ReifiedPromotion.Insts.CoreCloneClone.clone,
    id.OneHotConstraintID.Insts.CoreCloneClone.clone]

private theorem reifiedPromotion_clone_infeasible (cid : id.ConstraintID) :
    promotion.ReifiedPromotion.Insts.CoreCloneClone.clone
      id.OneHotConstraintID.Insts.CoreCloneClone
      (promotion.OneHotReifyError.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
      (.Infeasible cid) = ok (.Infeasible cid) := by
  simp [promotion.ReifiedPromotion.Insts.CoreCloneClone.clone,
    id.ConstraintID.Insts.CoreCloneClone.clone]

/-! ## Observable `populateState` helpers -/

theorem populateState_eq_self_of_fixed
    (inst : instance.Instance ℚ) (x : Assignment)
    (hfix : ∀ p ∈ inst.fixed_values.entries, x p.1 = p.2)
    (hdeps : ∀ p ∈ inst.dependencies.entries, x p.1 = evalDep p.2 x) :
    populateState inst x = x := by
  have hfx : ∀ v, (match mapLookup v inst.fixed_values.entries with
      | some c => c | none => x v) = x v := by
    intro v
    cases hlu : mapLookup v inst.fixed_values.entries with
    | none => rfl
    | some c =>
      exact (hfix (v, c) ((mapLookup_eq_some_iff inst.fixed_values.sorted v c).mp hlu)).symm
  funext v
  unfold populateState
  dsimp only
  split
  · rename_i dep hlu
    have h1 := (hdeps (v, dep) ((mapLookup_eq_some_iff inst.dependencies.sorted v dep).mp hlu)).symm
    cases dep with
    | NonzeroIndicator m =>
      simp only [evalDep] at h1 ⊢
      have hm := hfx m
      split
      · rename_i h0
        have h0' : x m = 0 := hm.symm.trans h0
        simpa [h0'] using h1
      · rename_i h0
        have h0' : x m ≠ 0 := fun h => h0 (hm.trans h)
        simpa [h0'] using h1
  · exact hfx v

theorem not_activeFeasible_of_not_fullFeasible
    {inst : instance.Instance ℚ} (h : ∀ x, ¬ FullFeasible inst x) :
    ∀ raw, ¬ ActiveFeasible inst raw :=
  fun raw hact => h (populateState inst raw) hact

/-! ## `OneHotConstraint.propagate` exact-rational soundness -/

private theorem set_all_zero_loop_spec
    (it : List Std.U64) (acc : collections.OrderedMap id.VariableID ℚ)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : one_hot.set_all_zero_loop ratScalar it acc = ok out) :
    (∀ p ∈ out.entries, p ∈ acc.entries ∨ (p.1 ∈ it ∧ p.2 = 0)) ∧
    (∀ v ∈ it, (v, (0 : ℚ)) ∈ out.entries) ∧
    (∀ p ∈ acc.entries, p.1 ∉ it → p ∈ out.entries) := by
  induction it generalizing acc with
  | nil =>
    unfold one_hot.set_all_zero_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨(fun p hp => Or.inl hp), (fun _ hv => by cases hv), fun p hp _ => hp⟩
  | cons cur tl ih =>
    unfold one_hot.set_all_zero_loop collections.SetIter.next collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, ratScalar_zero, bind_ok,
      uncurry_apply_pair] at hok
    set acc1 : collections.OrderedMap id.VariableID ℚ :=
      ⟨(mapInsertList cur 0 acc.entries).2, _⟩
    have ⟨hsub, htl_in, hkeep⟩ := ih acc1 hok
    refine ⟨fun p hp => ?_, fun v hv => ?_, fun p hp hnot => ?_⟩
    · rcases hsub p hp with h1 | ⟨h2, h3⟩
      · rcases (mapInsertList_mem_iff acc.sorted cur 0 p).mp h1 with rfl | ⟨hacc, _⟩
        · exact Or.inr ⟨List.mem_cons_self, rfl⟩
        · exact Or.inl hacc
      · exact Or.inr ⟨List.mem_cons_of_mem _ h2, h3⟩
    · rcases List.mem_cons.mp hv with hv_eq | hv'
      · subst hv_eq
        by_cases hcur_tl : v ∈ tl
        · exact htl_in v hcur_tl
        · exact hkeep (v, 0) ((mapInsertList_mem_iff acc.sorted v 0 (v, 0)).mpr (Or.inl rfl))
            hcur_tl
      · exact htl_in v hv'
    · have hne : p.1 ≠ cur := fun h => hnot (by rw [h]; exact List.mem_cons_self)
      have hnt : p.1 ∉ tl := fun h => hnot (List.mem_cons_of_mem _ h)
      exact hkeep p ((mapInsertList_mem_iff acc.sorted cur 0 p).mpr (Or.inr ⟨hp, hne⟩)) hnt

private theorem retain_nonzero_members_loop_spec
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List Std.U64) (acc : collections.OrderedSet id.VariableID)
    {out : collections.OrderedSet id.VariableID}
    (hok : one_hot.retain_nonzero_members_loop ratScalar it state acc = ok out) :
    ∀ v, v ∈ out.entries ↔ v ∈ acc.entries ∨ (v ∈ it ∧ mapLookup v state.entries ≠ some 0) := by
  induction it generalizing acc with
  | nil =>
    unfold one_hot.retain_nonzero_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    intro v; simp
  | cons cur tl ih =>
    unfold one_hot.retain_nonzero_members_loop collections.SetIter.next
      one_hot.is_fixed_exact_zero collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup cur state.entries with
    | none =>
      rw [hlu] at hok
      simp only [Bool.false_eq_true, ↓reduceIte, collections.OrderedSet.insert,
        variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur acc.entries).2, _⟩
      have hrec := ih acc1 hok
      intro v
      rw [hrec v]
      change (v ∈ (setInsertList cur acc.entries).2 ∨ _) ↔ _
      rw [setInsertList_mem_iff acc.sorted cur v]
      constructor
      · rintro ((rfl | hacc) | ⟨hv, hne⟩)
        · exact Or.inr ⟨List.mem_cons_self, by rw [hlu]; simp⟩
        · exact Or.inl hacc
        · exact Or.inr ⟨List.mem_cons_of_mem _ hv, hne⟩
      · rintro (hacc | ⟨hv, hne⟩)
        · exact Or.inl (Or.inr hacc)
        · rcases List.mem_cons.mp hv with rfl | hv'
          · exact Or.inl (Or.inl rfl)
          · exact Or.inr ⟨hv', hne⟩
    | some val =>
      rw [hlu] at hok
      simp only [ratScalar_is_zero, bind_ok] at hok
      by_cases hv0 : val = 0
      · subst hv0
        simp only [decide_true, ↓reduceIte] at hok
        have hrec := ih acc hok
        intro v
        rw [hrec v]
        constructor
        · rintro (hacc | ⟨hv, hne⟩)
          · exact Or.inl hacc
          · exact Or.inr ⟨List.mem_cons_of_mem _ hv, hne⟩
        · rintro (hacc | ⟨hv, hne⟩)
          · exact Or.inl hacc
          · rcases List.mem_cons.mp hv with rfl | hv'
            · exact absurd hlu hne
            · exact Or.inr ⟨hv', hne⟩
      · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte,
          collections.OrderedSet.insert, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set acc1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur acc.entries).2, _⟩
        have hrec := ih acc1 hok
        intro v
        rw [hrec v]
        change (v ∈ (setInsertList cur acc.entries).2 ∨ _) ↔ _
        rw [setInsertList_mem_iff acc.sorted cur v]
        constructor
        · rintro ((rfl | hacc) | ⟨hv, hne⟩)
          · exact Or.inr ⟨List.mem_cons_self, by rw [hlu]; simpa using hv0⟩
          · exact Or.inl hacc
          · exact Or.inr ⟨List.mem_cons_of_mem _ hv, hne⟩
        · rintro (hacc | ⟨hv, hne⟩)
          · exact Or.inl (Or.inr hacc)
          · rcases List.mem_cons.mp hv with rfl | hv'
            · exact Or.inl (Or.inl rfl)
            · exact Or.inr ⟨hv', hne⟩

private def ScanOneHotSpec (oh : one_hot.OneHotConstraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result (Option id.VariableID × collections.OrderedSet id.VariableID)
      (one_hot.OneHotPropagateError ℚ)) : Prop :=
  match res with
  | .Err err =>
    (one_hot.OneHotPropagateError.is_conflict err = ok true) →
      ∀ x, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ OneHotHolds oh x
  | .Ok (f1, unf) =>
    (∀ u, f1 = some u → u ∈ oh.variables.entries ∧ (u, (1 : ℚ)) ∈ state.entries) ∧
    (∀ v ∈ unf.entries, v ∈ oh.variables.entries ∧ mapLookup v state.entries = none) ∧
    (∀ v ∈ oh.variables.entries, v ∉ unf.entries → f1 ≠ some v → (v, (0 : ℚ)) ∈ state.entries)

private theorem scan_one_hot_members_loop_spec (oh : one_hot.OneHotConstraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List Std.U64) (hit_pw : it.Pairwise (fun a b => a.val < b.val))
    (hit_sub : ∀ v ∈ it, v ∈ oh.variables.entries)
    (f1_acc : Option id.VariableID) (unf_acc : collections.OrderedSet id.VariableID)
    (hf1 : ∀ u, f1_acc = some u → u ∈ oh.variables.entries ∧ (u, (1 : ℚ)) ∈ state.entries ∧ u ∉ it)
    (hunf : ∀ v ∈ unf_acc.entries, v ∈ oh.variables.entries ∧ mapLookup v state.entries = none)
    (hzero : ∀ v ∈ oh.variables.entries, v ∉ it → v ∉ unf_acc.entries → f1_acc ≠ some v →
      (v, (0 : ℚ)) ∈ state.entries)
    {res : core.result.Result (Option id.VariableID × collections.OrderedSet id.VariableID)
      (one_hot.OneHotPropagateError ℚ)}
    (hok : one_hot.scan_one_hot_members_loop ratScalar it state exactTol 1 f1_acc unf_acc =
      ok res) :
    ScanOneHotSpec oh state res := by
  induction it generalizing f1_acc unf_acc with
  | nil =>
    unfold one_hot.scan_one_hot_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨fun u hu => let ⟨h1, h2, _⟩ := hf1 u hu; ⟨h1, h2⟩,
      hunf, fun v hv hnu hnf => hzero v hv (by simp) hnu hnf⟩
  | cons cur tl ih =>
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have hcur_mem : cur ∈ oh.variables.entries := hit_sub cur List.mem_cons_self
    have hcur_not_tl : cur ∉ tl := fun h => Nat.lt_irrefl _ (hhd cur h)
    have htl_sub : ∀ v ∈ tl, v ∈ oh.variables.entries :=
      fun v hv => hit_sub v (List.mem_cons_of_mem _ hv)
    unfold one_hot.scan_one_hot_members_loop collections.SetIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup cur state.entries with
    | none =>
      rw [hlu] at hok
      unfold collections.OrderedSet.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set unf1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur unf_acc.entries).2, _⟩
      exact ih htl htl_sub f1_acc unf1
        (fun u hu => let ⟨h1, h2, h3⟩ := hf1 u hu; ⟨h1, h2, fun ht => h3 (List.mem_cons_of_mem _ ht)⟩)
        (fun v hv => by
          rcases (setInsertList_mem_iff unf_acc.sorted cur v).mp hv with rfl | hv'
          · exact ⟨hcur_mem, hlu⟩
          · exact hunf v hv')
        (fun v hv hntl hnu hnf => by
          have hv_ne : v ≠ cur := fun heq => hnu ((setInsertList_mem_iff unf_acc.sorted cur v).mpr (Or.inl heq))
          have hv_nold : v ∉ unf_acc.entries :=
            fun ho => hnu ((setInsertList_mem_iff unf_acc.sorted cur v).mpr (Or.inr ho))
          exact hzero v hv (fun h => by rcases List.mem_cons.mp h with rfl | ht; exact hv_ne rfl; exact hntl ht)
            hv_nold hnf) hok
    | some val =>
      rw [hlu] at hok
      have hval_mem : (cur, val) ∈ state.entries :=
        (mapLookup_eq_some_iff state.sorted cur val).mp hlu
      simp only [ratScalar_add_ref, ratScalar_le_ref, bind_ok] at hok
      by_cases hge : (1 : ℚ) ≤ val + val
      · simp only [hge, decide_true, ↓reduceIte, approx_eq_exact, bind_ok] at hok
        by_cases hv1 : val = 1
        · subst hv1
          simp only [decide_true, ↓reduceIte] at hok
          cases hf1_eq : f1_acc with
          | none =>
            rw [hf1_eq] at hok
            exact ih htl htl_sub (some cur) unf_acc
              (fun u hu => by injection hu with hu; subst hu; exact ⟨hcur_mem, hval_mem, hcur_not_tl⟩)
              hunf
              (fun v hv hntl hnu hnf => by
                have hv_ne : v ≠ cur := fun h => hnf (by rw [h])
                exact hzero v hv
                  (fun h => by rcases List.mem_cons.mp h with rfl | ht; exact hv_ne rfl; exact hntl ht)
                  hnu (by rw [hf1_eq]; simp)) hok
          | some first =>
            rw [hf1_eq] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr
            intro _ x hx hoh
            rcases hf1 first hf1_eq with ⟨hfirst_mem, hfirst_st, hfirst_not_it⟩
            have hne : first ≠ cur := fun h => hfirst_not_it (by rw [h]; exact List.mem_cons_self)
            have hxf : x first = 1 := hx (first, 1) hfirst_st
            have hxc : x cur = 1 := hx (cur, 1) hval_mem
            rcases hoh with ⟨u, _, _, hall⟩
            by_cases huf : first = u
            · subst huf
              have hc0 := hall cur hcur_mem hne.symm
              rw [hxc] at hc0; norm_num at hc0
            · have hf0 := hall first hfirst_mem huf
              rw [hxf] at hf0; norm_num at hf0
        · simp only [hv1, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_lt_ref,
            show ¬ (val + val < (1 : ℚ)) by linarith, ratScalar_clone, bind_ok] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro hconf; simp [one_hot.OneHotPropagateError.is_conflict] at hconf
      · have hlt : val + val < (1 : ℚ) := by linarith
        simp only [hge, hlt, decide_false, decide_true, Bool.false_eq_true, ↓reduceIte,
          ratScalar_lt_ref, tolerance.Tolerance.approx_is_zero, ratScalar_zero, approx_eq_exact,
          bind_ok] at hok
        by_cases hv0 : val = 0
        · subst hv0
          simp only [decide_true, ↓reduceIte] at hok
          exact ih htl htl_sub f1_acc unf_acc
            (fun u hu => let ⟨h1, h2, h3⟩ := hf1 u hu; ⟨h1, h2, fun ht => h3 (List.mem_cons_of_mem _ ht)⟩)
            hunf
            (fun v hv hntl hnu hnf => by
              by_cases hvc : v = cur
              · subst hvc; exact hval_mem
              · exact hzero v hv
                  (fun h => by rcases List.mem_cons.mp h with rfl | ht; exact hvc rfl; exact hntl ht)
                  hnu hnf) hok
        · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
            bind_ok] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro hconf; simp [one_hot.OneHotPropagateError.is_conflict] at hconf

def OneHotPropagateSpec (oh : one_hot.OneHotConstraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result (one_hot.OneHotPropagateOutcome × collections.OrderedMap id.VariableID ℚ)
      (one_hot.OneHotPropagateError ℚ)) : Prop :=
  match res with
  | .Err err =>
    (one_hot.OneHotPropagateError.is_conflict err = ok true) →
      ∀ x, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ OneHotHolds oh x
  | .Ok (outcome, additional) =>
    (∀ x, (∀ p ∈ state.entries, x p.1 = p.2) → OneHotHolds oh x →
      ∀ p ∈ additional.entries, x p.1 = p.2) ∧
    match outcome with
    | .Consumed _ =>
      ∀ x, (∀ p ∈ state.entries, x p.1 = p.2) →
        (∀ p ∈ additional.entries, x p.1 = p.2) → OneHotHolds oh x
    | .Active kept =>
      ∀ x, (∀ p ∈ state.entries, x p.1 = p.2) →
        (OneHotHolds kept x ↔ OneHotHolds oh x)

theorem oneHot_propagate_spec (oh : one_hot.OneHotConstraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    {res : core.result.Result (one_hot.OneHotPropagateOutcome × collections.OrderedMap id.VariableID ℚ)
      (one_hot.OneHotPropagateError ℚ)}
    (hok : one_hot.OneHotConstraint.propagate ratScalar oh state exactTol = ok res) :
    OneHotPropagateSpec oh state res := by
  unfold one_hot.OneHotConstraint.propagate tolerance.Tolerance.impl.eps at hok
  have heps0 : exactTol.eps = 0 := rfl
  simp only [heps0, ratScalar_add_ref, add_zero, ratScalar_one, ratScalar_lt_ref,
    show (0 : ℚ) < 1 by norm_num, decide_true, ↓reduceIte, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨rscan, hrscan, hok⟩
  unfold one_hot.scan_one_hot_members collections.OrderedSet.new collections.OrderedSet.iter at hrscan
  simp only [ratScalar_one, bind_ok] at hrscan
  have hscan := scan_one_hot_members_loop_spec oh state oh.variables.entries oh.variables.sorted
    (fun _ h => h) none ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h)
    (fun _ h => by cases h) (fun v hv hnot => absurd hv hnot) hrscan
  cases rscan with
  | Err err =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact hscan
  | Ok pair =>
    rcases pair with ⟨f1, unf⟩
    rcases hscan with ⟨hf1_spec, hunf_spec, hzero_spec⟩
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair] at hok
    cases f1 with
    | some u =>
      dsimp only [core.option.Option.is_some, Option.isSome] at hok
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨add, hadd, hok⟩
      have hr := ok_eq_ok_iff.mp hok; subst hr
      unfold one_hot.set_all_zero collections.OrderedMap.new collections.OrderedSet.iter at hadd
      simp only [bind_ok] at hadd
      have ⟨hadd_sub, hadd_in, _⟩ :=
        set_all_zero_loop_spec unf.entries ⟨[], List.Pairwise.nil⟩ hadd
      rcases hf1_spec u rfl with ⟨hu_mem, hu_st⟩
      refine ⟨fun x hx hoh p hp => ?_, fun x hx hxa => ?_⟩
      · rcases hadd_sub p hp with hnil | ⟨hv_unf, hp2⟩
        · cases hnil
        · rcases hunf_spec p.1 hv_unf with ⟨hp_mem, hp_none⟩
          have hp_ne : p.1 ≠ u := fun heq => by
            rw [heq] at hp_none
            have hsome := (mapLookup_eq_some_iff state.sorted u 1).mpr hu_st
            rw [hsome] at hp_none; cases hp_none
          rcases hoh with ⟨w, _, hxw, hall⟩
          have hwu : w = u := Classical.byContradiction (fun hne => by
            have hu0 := hall u hu_mem (Ne.symm hne)
            have hu1 := hx (u, 1) hu_st
            rw [hu1] at hu0; norm_num at hu0)
          subst hwu
          rw [hp2]; exact hall p.1 hp_mem hp_ne
      · refine ⟨u, hu_mem, hx (u, 1) hu_st, fun v hv hvu => ?_⟩
        by_cases hv_unf : v ∈ unf.entries
        · exact hxa (v, 0) (hadd_in v hv_unf)
        · exact hx (v, 0) (hzero_spec v hv hv_unf (fun h => hvu (Option.some.inj h).symm))
    | none =>
      dsimp only [core.option.Option.is_some, Option.isSome] at hok
      rw [if_neg (by decide)] at hok
      simp only [collections.OrderedSet.is_empty, bind_ok] at hok
      by_cases hemp : unf.entries.isEmpty = true
      · simp only [hemp, ↓reduceIte] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        have hunf_nil : unf.entries = [] := List.isEmpty_iff.mp hemp
        intro _ x hx ⟨u, hu_mem, hxu, _⟩
        have hu0 := hx (u, 0) (hzero_spec u hu_mem (by rw [hunf_nil]; simp) (by simp))
        rw [hu0] at hxu; norm_num at hxu
      · simp only [hemp, Bool.false_eq_true, ↓reduceIte] at hok
        rcases bind_eq_ok hok with ⟨len_u, hlen_u, hok⟩
        have hlen_val : len_u.val = unf.entries.length := by
          unfold collections.OrderedSet.len at hlen_u
          split_ifs at hlen_u with hle
          · have h := ok_eq_ok_iff.mp hlen_u; subst h; simp
          · simp [Result.fail_eq_vis] at hlen_u
        -- Helper for the `Active` branch used in both `len ≠ 1` and unreachable `none`.
        have hactive : ∀ {r_out},
            (do
              let remaining ← one_hot.retain_nonzero_members ratScalar oh.variables state
              let om ← collections.OrderedMap.new ℚ id.VariableID.Insts.Ommx_coreIdIdKey
              ok (core.result.Result.Ok
                (one_hot.OneHotPropagateOutcome.Active { «variables» := remaining }, om))) =
              ok r_out →
            OneHotPropagateSpec oh state r_out := by
          intro r_out hact
          rcases bind_eq_ok hact with ⟨rem, hrem, hact⟩
          unfold collections.OrderedMap.new at hact
          rw [bind_ok] at hact
          have hr := ok_eq_ok_iff.mp hact; subst hr
          unfold one_hot.retain_nonzero_members collections.OrderedSet.new
            collections.OrderedSet.iter at hrem
          simp only [bind_ok] at hrem
          have hrem_iff := retain_nonzero_members_loop_spec state oh.variables.entries
            ⟨[], List.Pairwise.nil⟩ hrem
          refine ⟨(fun _ _ _ p hp => by cases hp), fun x hx => ?_⟩
          constructor
          · rintro ⟨u, hu_rem, hxu, hall⟩
            have hu_oh : u ∈ oh.variables.entries := by
              rcases (hrem_iff u).mp hu_rem with hnil | ⟨h1, _⟩
              · cases hnil
              · exact h1
            refine ⟨u, hu_oh, hxu, fun v hv hvu => ?_⟩
            by_cases hlu0 : mapLookup v state.entries = some 0
            · exact hx (v, 0) ((mapLookup_eq_some_iff state.sorted v 0).mp hlu0)
            · exact hall v ((hrem_iff v).mpr (Or.inr ⟨hv, hlu0⟩)) hvu
          · rintro ⟨u, hu_oh, hxu, hall⟩
            have hu_n0 : mapLookup u state.entries ≠ some 0 := fun hlu0 => by
              have h0 := hx (u, 0) ((mapLookup_eq_some_iff state.sorted u 0).mp hlu0)
              rw [h0] at hxu; norm_num at hxu
            refine ⟨u, (hrem_iff u).mpr (Or.inr ⟨hu_oh, hu_n0⟩), hxu, fun v hv hvu => ?_⟩
            rcases (hrem_iff v).mp hv with hnil | ⟨hv_oh, _⟩
            · cases hnil
            · exact hall v hv_oh hvu
        by_cases h1 : len_u = 1#usize
        · rw [if_pos h1] at hok
          unfold collections.OrderedSet.iter collections.SetIter.next at hok
          simp only [bind_ok] at hok
          cases hunf_eq : unf.entries with
          | nil =>
            rw [hunf_eq] at hok
            simp only [bind_ok, uncurry_apply_pair] at hok
            exact hactive hok
          | cons sole rest =>
            have hrest_nil : rest = [] := by
              have : unf.entries.length = 1 := by rw [← hlen_val, h1]; rfl
              rw [hunf_eq] at this
              cases rest with
              | nil => rfl
              | cons _ _ => simp at this
            rw [hunf_eq] at hok
            simp only [variableID_from_raw, bind_ok, uncurry_apply_pair,
              collections.OrderedMap.new, collections.OrderedMap.insert, variableID_raw_id] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr
            have hsole_mem : sole ∈ oh.variables.entries :=
              (hunf_spec sole (by rw [hunf_eq]; exact List.mem_cons_self)).1
            have hother_zero : ∀ v ∈ oh.variables.entries, v ≠ sole → (v, (0 : ℚ)) ∈ state.entries :=
              fun v hv hvs => hzero_spec v hv
                (by rw [hunf_eq, hrest_nil, List.mem_singleton]; exact hvs) (by simp)
            refine ⟨fun x hx ⟨u, hu_oh, hxu, _⟩ p hp => ?_, fun x hx hxa => ?_⟩
            · simp only [mapInsertList, List.mem_singleton] at hp; subst hp
              have hus : u = sole := Classical.byContradiction (fun hne => by
                have h0 := hx (u, 0) (hother_zero u hu_oh hne)
                rw [h0] at hxu; norm_num at hxu)
              subst hus; exact hxu
            · refine ⟨sole, hsole_mem, hxa (sole, 1) (by simp [mapInsertList]),
                fun v hv hvs => hx (v, 0) (hother_zero v hv hvs)⟩
        · rw [if_neg h1] at hok
          exact hactive hok

/-! ## `IndicatorConstraint.propagate` exact-rational soundness -/

private def IndicatorPropagateSpec (ic : indicator.IndicatorConstraint ℚ)
    (fixed : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result (indicator.IndicatorPropagateOutcome ℚ)
      (indicator.IndicatorPropagateError ℚ)) : Prop :=
  match res with
  | .Err _ => True
  | .Ok (.Active kept) =>
    ∀ x, (∀ p ∈ fixed.entries, x p.1 = p.2) → (IndicatorHolds kept x ↔ IndicatorHolds ic x)
  | .Ok .Deactivated =>
    ∀ x, (∀ p ∈ fixed.entries, x p.1 = p.2) → IndicatorHolds ic x
  | .Ok (.PromotedToRegular row) =>
    ∀ x, (∀ p ∈ fixed.entries, x p.1 = p.2) → (ConstraintHolds row x ↔ IndicatorHolds ic x)

theorem indicator_propagate_spec (ic : indicator.IndicatorConstraint ℚ)
    (fixed : collections.OrderedMap id.VariableID ℚ)
    {res : core.result.Result (indicator.IndicatorPropagateOutcome ℚ)
      (indicator.IndicatorPropagateError ℚ)}
    (hok : indicator.IndicatorConstraint.propagate ratScalar ic fixed exactTol = ok res) :
    IndicatorPropagateSpec ic fixed res := by
  unfold indicator.IndicatorConstraint.propagate collections.OrderedMap.get at hok
  simp only [variableID_raw_id, bind_ok] at hok
  rcases linear_partial_evaluate_spec ic.function fixed with ⟨f', hf'_eq, _, hf'_eval⟩
  cases hlu : mapLookup ic.indicator_variable fixed.entries with
  | none =>
    rw [hlu] at hok
    simp only [hf'_eq, bind_ok, indicator.IndicatorConstraint.new] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    intro x hx
    simp only [IndicatorHolds, hf'_eval x hx]
  | some val =>
    rw [hlu] at hok
    have hmem : (ic.indicator_variable, val) ∈ fixed.entries :=
      (mapLookup_eq_some_iff fixed.sorted ic.indicator_variable val).mp hlu
    simp only [ratScalar_zero, ratScalar_one, approx_eq_exact, ratScalar_is_finite, ↓reduceIte,
      bind_ok] at hok
    by_cases hv0 : val = 0
    · subst hv0
      simp only [decide_true, show ¬ ((0 : ℚ) = 1) by norm_num, decide_false, ↓reduceIte] at hok
      cases htr : ic.trigger_value with
      | Zero =>
        rw [htr] at hok
        simp only [bind_ok, ↓reduceIte, hf'_eq, constraint.Constraint.new] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        intro x hx
        have hxv : x ic.indicator_variable = 0 := hx (ic.indicator_variable, 0) hmem
        simp only [ConstraintHolds, IndicatorHolds, TriggerActive, htr, hxv, hf'_eval x hx,
          true_implies]
      | One =>
        rw [htr] at hok
        simp only [bind_ok, Bool.false_eq_true, ↓reduceIte] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        intro x hx hact
        have hxv : x ic.indicator_variable = 0 := hx (ic.indicator_variable, 0) hmem
        simp only [TriggerActive, htr, hxv] at hact
        norm_num at hact
    · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
      by_cases hv1 : val = 1
      · subst hv1
        simp only [decide_true, ↓reduceIte] at hok
        cases htr : ic.trigger_value with
        | Zero =>
          rw [htr] at hok
          simp only [bind_ok, Bool.false_eq_true, ↓reduceIte] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro x hx hact
          have hxv : x ic.indicator_variable = 1 := hx (ic.indicator_variable, 1) hmem
          simp only [TriggerActive, htr, hxv] at hact
          norm_num at hact
        | One =>
          rw [htr] at hok
          simp only [bind_ok, ↓reduceIte, hf'_eq, constraint.Constraint.new] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro x hx
          have hxv : x ic.indicator_variable = 1 := hx (ic.indicator_variable, 1) hmem
          simp only [ConstraintHolds, IndicatorHolds, TriggerActive, htr, hxv, hf'_eval x hx,
            true_implies]
      · simp only [hv1, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
          bind_ok] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        trivial

/-! ## `commit_one_hot_promotions` soundness -/

theorem step_next_id_mono {n n' : Option Std.U64}
    (h : instance.step_next_id n = ok n') :
    ∀ w, n' = some w → ∃ v, n = some v ∧ v.val < w.val := by
  unfold instance.step_next_id at h
  cases n with
  | none =>
    have heq := ok_eq_ok_iff.mp h; subst heq; intro _ hc; cases hc
  | some v =>
    have heq := ok_eq_ok_iff.mp h; subst heq
    intro w hw
    have hspec := U64.checked_add_bv_spec v 1#u64
    rw [hw] at hspec
    have hval : w.val = v.val + 1 := by simpa using hspec.2.1
    exact ⟨v, rfl, by omega⟩

private theorem commit_one_hot_promotions_loop_spec
    (inst : instance.Instance ℚ)
    (promotions : Slice promotion.PlannedOneHot)
    (hpromos_valid : ∀ pl ∈ promotions.val, ValidPlannedOneHot inst pl)
    (hpromos_oh_pw : promotions.val.Pairwise
      (fun a b => a.one_hot_constraint_id.val < b.one_hot_constraint_id.val))
    (i : Usize) (_ : i.val ≤ promotions.val.length)
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (nid : Option Std.U64)
    (hcons_sub : ∀ p ∈ cons.entries, p ∈ inst.constraints.entries)
    (hcons_lt : ∀ w, nid = some w → ∀ p ∈ cons.entries, p.1.val < w.val)
    (hohs_lt : ∀ j : Nat, (hj : j < promotions.val.length) → i.val ≤ j →
      ∀ p ∈ ohs.entries, p.1.val < (promotions.val[j]'hj).one_hot_constraint_id.val)
    (hfeas_cur : ∀ x,
      FullFeasible
        { inst with constraints := cons, one_hot_constraints := ohs, next_constraint_id := nid } x ↔
        FullFeasible inst x)
    {cons' : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {ohs' : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {nid' : Option Std.U64}
    (hok : instance.commit_one_hot_promotions_loop cons ohs nid promotions i =
      ok (cons', ohs', nid')) :
    (∀ w, nid' = some w → ∀ p ∈ cons'.entries, p.1.val < w.val) ∧
    (∀ x,
      FullFeasible
        { inst with constraints := cons', one_hot_constraints := ohs', next_constraint_id := nid' } x ↔
        FullFeasible inst x) := by
  unfold instance.commit_one_hot_promotions_loop at hok
  by_cases hlt : i.val < promotions.val.length
  · have hlt_u : i < Slice.len promotions := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u, slice_index_eq_ok promotions i hlt, bind_ok] at hok
    set pl := promotions.val[i.val]'hlt
    have hpl_mem : pl ∈ promotions.val := List.getElem_mem hlt
    rcases hpromos_valid pl hpl_mem with ⟨c_src, hc_src_mem, _, hsrc_to_oh, hoh_to_src⟩
    unfold collections.OrderedMap.remove collections.OrderedMap.insert at hok
    simp only [constraintID_raw_id, oneHotConstraintID_raw_id, oneHotConstraint_clone_eq_ok,
      bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨nid1, hstep, hok⟩
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    set cons1 : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
      ⟨(mapRemoveList pl.source_constraint_id cons.entries).2, _⟩
    set ohs1 : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint :=
      ⟨(mapInsertList pl.one_hot_constraint_id pl.one_hot_constraint ohs.entries).2, _⟩
    have hcons1_sub : ∀ p ∈ cons1.entries, p ∈ inst.constraints.entries := fun p hp =>
      hcons_sub p ((mapRemoveList_mem_iff cons.sorted pl.source_constraint_id p).mp hp).1
    have hcons1_lt : ∀ w, nid1 = some w → ∀ p ∈ cons1.entries, p.1.val < w.val := by
      intro w hw p hp
      rcases step_next_id_mono hstep w hw with ⟨v, hv, hvw⟩
      have hp_old : p ∈ cons.entries :=
        ((mapRemoveList_mem_iff cons.sorted pl.source_constraint_id p).mp hp).1
      exact Nat.lt_trans (hcons_lt v hv p hp_old) hvw
    have hohs1_lt : ∀ j : Nat, (hj : j < promotions.val.length) → i1.val ≤ j →
        ∀ p ∈ ohs1.entries, p.1.val < (promotions.val[j]'hj).one_hot_constraint_id.val := by
      intro j hj hij p hp
      rcases (mapInsertList_mem_iff ohs.sorted pl.one_hot_constraint_id
          pl.one_hot_constraint p).mp hp with rfl | ⟨hp_old, _⟩
      · exact List.pairwise_iff_getElem.mp hpromos_oh_pw i.val j hlt hj (by omega)
      · exact hohs_lt j hj (by omega) p hp_old
    have hfresh_oh : ∀ p ∈ ohs.entries, p.1 ≠ pl.one_hot_constraint_id := fun p hp heq => by
      have := hohs_lt i.val hlt (le_refl _) p hp
      rw [heq] at this; exact Nat.lt_irrefl _ this
    have hfeas1 : ∀ x,
        FullFeasible
          { inst with constraints := cons1, one_hot_constraints := ohs1, next_constraint_id := nid1 } x ↔
          FullFeasible inst x := by
      intro x
      constructor
      · intro hf1
        rw [← hfeas_cur x]
        refine ⟨hf1.1, hf1.2.1, hf1.2.2.1, ?_, hf1.2.2.2.2.1, ?_, hf1.2.2.2.2.2.2⟩
        · intro p hp
          by_cases hpk : p.1 = pl.source_constraint_id
          · have hoh_holds : OneHotHolds pl.one_hot_constraint x :=
              hf1.2.2.2.2.2.1 (pl.one_hot_constraint_id, pl.one_hot_constraint)
                ((mapInsertList_mem_iff ohs.sorted pl.one_hot_constraint_id
                  pl.one_hot_constraint _).mpr (Or.inl rfl))
            have hp_eq : p.2 = c_src :=
              orderedMap_val_eq inst.constraints (hcons_sub p hp) (by rw [hpk]; exact hc_src_mem)
            rw [hp_eq]
            exact hoh_to_src x hf1.1 hoh_holds
          · exact hf1.2.2.2.1 p
              ((mapRemoveList_mem_iff cons.sorted pl.source_constraint_id p).mpr ⟨hp, hpk⟩)
        · intro p hp
          exact hf1.2.2.2.2.2.1 p ((mapInsertList_mem_iff ohs.sorted pl.one_hot_constraint_id
            pl.one_hot_constraint p).mpr (Or.inr ⟨hp, hfresh_oh p hp⟩))
      · intro hf_inst
        have hf_cur := (hfeas_cur x).mpr hf_inst
        refine ⟨hf_cur.1, hf_cur.2.1, hf_cur.2.2.1, ?_, hf_cur.2.2.2.2.1, ?_, hf_cur.2.2.2.2.2.2⟩
        · intro p hp
          exact hf_cur.2.2.2.1 p
            ((mapRemoveList_mem_iff cons.sorted pl.source_constraint_id p).mp hp).1
        · intro p hp
          rcases (mapInsertList_mem_iff ohs.sorted pl.one_hot_constraint_id
              pl.one_hot_constraint p).mp hp with rfl | ⟨hp_old, _⟩
          · exact hsrc_to_oh x hf_inst
          · exact hf_cur.2.2.2.2.2.1 p hp_old
    exact commit_one_hot_promotions_loop_spec inst promotions hpromos_valid hpromos_oh_pw
      i1 (by omega) cons1 ohs1 nid1 hcons1_sub hcons1_lt hohs1_lt hfeas1 hok
  · have hnot : ¬ (i < Slice.len promotions) := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have hp := ok_eq_ok_iff.mp hok
    rcases Prod.mk.inj hp with ⟨h1, hp2⟩
    rcases Prod.mk.inj hp2 with ⟨h2, h3⟩
    subst h1; subst h2; subst h3
    exact ⟨hcons_lt, hfeas_cur⟩
termination_by promotions.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

private theorem commit_one_hot_promotions_spec
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    (promotions : Slice promotion.PlannedOneHot)
    (hpromos_valid : ∀ pl ∈ promotions.val, ValidPlannedOneHot inst pl)
    (hpromos_oh_pw : promotions.val.Pairwise
      (fun a b => a.one_hot_constraint_id.val < b.one_hot_constraint_id.val))
    (hpromos_lo : ∀ pl ∈ promotions.val,
      ∃ lo : Std.U64, inst.next_constraint_id = some lo ∧ lo.val ≤ pl.one_hot_constraint_id.val)
    {cons' : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {ohs' : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {nid' : Option Std.U64}
    (hok : instance.commit_one_hot_promotions ratScalar inst.constraints
      inst.one_hot_constraints inst.next_constraint_id promotions = ok (cons', ohs', nid')) :
    (∀ w, nid' = some w → ∀ p ∈ cons'.entries, p.1.val < w.val) ∧
    (∀ x,
      FullFeasible
        { inst with constraints := cons', one_hot_constraints := ohs', next_constraint_id := nid' } x ↔
        FullFeasible inst x) := by
  have ⟨_, hcons_lt, hohs_lt0, _⟩ := wellFormed_host_invariants hwf
  apply commit_one_hot_promotions_loop_spec inst promotions hpromos_valid hpromos_oh_pw
    0#usize (Nat.zero_le _) inst.constraints inst.one_hot_constraints inst.next_constraint_id
    (fun _ h => h) hcons_lt
    (fun j hj _ p hp => by
      rcases hpromos_lo (promotions.val[j]'hj) (List.getElem_mem hj) with ⟨lo, hlo, hle⟩
      exact Nat.lt_of_lt_of_le (hohs_lt0 lo hlo p hp) hle)
    (fun _ => Iff.rfl) hok

/-! ## `apply_derived_fixes` components -/

private theorem validate_incoming_fixes_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × ℚ))
    (hit : ∀ p ∈ it, (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    {err : promotion.BatchInfeasibility ℚ}
    (herr : instance.validate_incoming_fixes_loop ratScalar it inst.decision_variables
      inst.fixed_values exactTol = ok (.Err err)) :
    ∀ x, ¬ FullFeasible inst x := by
  induction it with
  | nil =>
    unfold instance.validate_incoming_fixes_loop collections.MapIter.next at herr
    simp only [bind_ok, uncurry_apply_pair] at herr
    exact absurd (ok_eq_ok_iff.mp herr) (by simp)
  | cons hd tl ih =>
    rcases hd with ⟨vid, val⟩
    unfold instance.validate_incoming_fixes_loop collections.MapIter.next
      instance.is_variable_value_consistent collections.OrderedMap.get at herr
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at herr
    rcases hit (vid, val) List.mem_cons_self with ⟨⟨dv, hdv_mem⟩, hvid_eq⟩
    have hlu : mapLookup vid inst.decision_variables.entries = some dv :=
      (mapLookup_eq_some_iff inst.decision_variables.sorted vid dv).mpr hdv_mem
    rw [hlu] at herr
    dsimp only at herr
    rcases check_value_consistency_rat_spec dv val with ⟨b_dom, hb_dom, hb_dom_false⟩
    rw [hb_dom, bind_ok] at herr
    cases b_dom with
    | false =>
      rw [if_neg (by decide)] at herr
      intro x hf
      have hdom := domain_holds_of_feasible hf hdv_mem
      rw [hvid_eq x hf] at hdom
      exact hb_dom_false rfl hdom
    | true =>
      rw [if_pos rfl] at herr
      cases hlu_f : mapLookup vid inst.fixed_values.entries with
      | none =>
        rw [hlu_f] at herr
        exact ih (fun p hp => hit p (List.mem_cons_of_mem _ hp)) herr
      | some prev =>
        rw [hlu_f] at herr
        simp only [approx_eq_exact, bind_ok] at herr
        by_cases heq : prev = val
        · simp only [heq, decide_true, ↓reduceIte] at herr
          exact ih (fun p hp => hit p (List.mem_cons_of_mem _ hp)) herr
        · simp only [heq, decide_false, Bool.false_eq_true, ↓reduceIte] at herr
          have hprev_mem : (vid, prev) ∈ inst.fixed_values.entries :=
            (mapLookup_eq_some_iff inst.fixed_values.sorted vid prev).mp hlu_f
          intro x hf
          exact heq ((hf.2.1 (vid, prev) hprev_mem).symm.trans (hvid_eq x hf))

private def MergePropFixesSpec (inst : instance.Instance ℚ)
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (it : List (Std.U64 × ℚ))
    (res : core.result.Result (collections.OrderedMap id.VariableID ℚ × Bool)
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok (exp', _) =>
    (∀ p ∈ expanded.entries, p ∈ exp'.entries) ∧
    (∀ p ∈ it, p ∈ exp'.entries) ∧
    (∀ p ∈ exp'.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)

private theorem merge_propagated_fixes_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × ℚ))
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (changed guarded : Bool)
    (hexp : ∀ p ∈ expanded.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hit : ∀ p ∈ it, ∀ x, FullFeasible inst x → x p.1 = p.2)
    {res : core.result.Result (collections.OrderedMap id.VariableID ℚ × Bool)
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.merge_propagated_fixes_loop ratScalar it expanded exactTol changed guarded =
      ok res) :
    MergePropFixesSpec inst expanded it res := by
  induction it generalizing expanded changed with
  | nil =>
    unfold instance.merge_propagated_fixes_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨(fun _ h => h), (fun _ h => by cases h), hexp⟩
  | cons hd tl ih =>
    rcases hd with ⟨vid, val⟩
    have hvid_eq : ∀ x, FullFeasible inst x → x vid = val := hit (vid, val) List.mem_cons_self
    have hit_tl : ∀ p ∈ tl, ∀ x, FullFeasible inst x → x p.1 = p.2 :=
      fun p hp => hit p (List.mem_cons_of_mem _ hp)
    unfold instance.merge_propagated_fixes_loop collections.MapIter.next
      instance.check_existing_expanded collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup vid expanded.entries with
    | none =>
      rw [hlu] at hok
      simp only [↓reduceIte, ratScalar_clone, collections.OrderedMap.insert,
        variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set exp1 : collections.OrderedMap id.VariableID ℚ :=
        ⟨(mapInsertList vid val expanded.entries).2, _⟩
      have hnone := (mapLookup_eq_none_iff expanded.sorted vid).mp hlu
      have hexp1 : ∀ p ∈ exp1.entries, ∀ x, FullFeasible inst x → x p.1 = p.2 := by
        intro p hp x hf
        rcases (mapInsertList_mem_iff expanded.sorted vid val p).mp hp with rfl | ⟨hp_old, _⟩
        · exact hvid_eq x hf
        · exact hexp p hp_old x hf
      have hrec := ih exp1 true hexp1 hit_tl hok
      cases res with
      | Err e => cases e <;> exact hrec
      | Ok pair =>
        rcases hrec with ⟨hsub1, htl_in, hsound⟩
        refine ⟨fun p hp => hsub1 p ((mapInsertList_mem_iff expanded.sorted vid val p).mpr
            (Or.inr ⟨hp, fun heq => hnone p.2 (by rw [← heq]; exact hp)⟩)),
          fun p hp => ?_, hsound⟩
        rcases List.mem_cons.mp hp with rfl | hp'
        · exact hsub1 (vid, val) ((mapInsertList_mem_iff expanded.sorted vid val _).mpr (Or.inl rfl))
        · exact htl_in p hp'
    | some existing =>
      rw [hlu] at hok
      have hex_mem : (vid, existing) ∈ expanded.entries :=
        (mapLookup_eq_some_iff expanded.sorted vid existing).mp hlu
      simp only [approx_eq_exact, bind_ok] at hok
      by_cases heq : existing = val
      · subst heq
        simp only [decide_true, ↓reduceIte, bind_ok] at hok
        rw [if_neg (by decide)] at hok
        have hrec := ih expanded changed hexp hit_tl hok
        cases res with
        | Err e => cases e <;> exact hrec
        | Ok pair =>
          rcases hrec with ⟨hsub1, htl_in, hsound⟩
          refine ⟨hsub1, fun p hp => ?_, hsound⟩
          rcases List.mem_cons.mp hp with rfl | hp'
          · exact hsub1 (vid, existing) hex_mem
          · exact htl_in p hp'
      · simp only [heq, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
          bind_ok] at hok
        cases guarded with
        | true =>
          simp only [↓reduceIte] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro x hf
          exact heq ((hexp (vid, existing) hex_mem x hf).symm.trans (hvid_eq x hf))

private def PropOneHotPassSpec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (next_ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result
      (collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint ×
        collections.OrderedMap id.VariableID ℚ × Bool)
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok (ohs', exp', _) =>
    (∀ p ∈ expanded.entries, p ∈ exp'.entries) ∧
    (∀ p ∈ exp'.entries, ∀ x, FullFeasible inst x → x p.1 = p.2) ∧
    (∀ x, (∀ p ∈ exp'.entries, x p.1 = p.2) →
      ((∀ p ∈ ohs'.entries, OneHotHolds p.2 x) ↔
        (∀ p ∈ next_ohs.entries, OneHotHolds p.2 x) ∧
        (∀ p ∈ it, OneHotHolds p.2 x)))

private theorem propagate_one_hot_pass_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (hit_feas : ∀ p ∈ it, ∀ x, FullFeasible inst x → OneHotHolds p.2 x)
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (changed guarded : Bool)
    (next_ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (hsep : ∀ p ∈ next_ohs.entries, ∀ q ∈ it, p.1.val < q.1.val)
    (hexp : ∀ p ∈ expanded.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)
    {res : core.result.Result
      (collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint ×
        collections.OrderedMap id.VariableID ℚ × Bool)
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.propagate_one_hot_pass_loop ratScalar it expanded exactTol changed guarded
      next_ohs = ok res) :
    PropOneHotPassSpec inst it next_ohs expanded res := by
  induction it generalizing expanded changed next_ohs with
  | nil =>
    unfold instance.propagate_one_hot_pass_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨fun _ h => h, hexp, fun x _ => by simp⟩
  | cons hd tl ih =>
    rcases hd with ⟨oh_id, oh⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have hoh_feas : ∀ x, FullFeasible inst x → OneHotHolds oh x := hit_feas (oh_id, oh) List.mem_cons_self
    have htl_feas : ∀ p ∈ tl, ∀ x, FullFeasible inst x → OneHotHolds p.2 x :=
      fun p hp => hit_feas p (List.mem_cons_of_mem _ hp)
    unfold instance.propagate_one_hot_pass_loop collections.MapIter.next at hok
    simp only [oneHotConstraintID_from_raw, oneHotConstraint_clone_eq_ok, bind_ok,
      uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rprop, hrprop, hok⟩
    have hprop := oneHot_propagate_spec oh expanded hrprop
    cases rprop with
    | Err err =>
      rcases bind_eq_ok hok with ⟨b_conf, hb_conf, hok⟩
      cases b_conf with
      | false =>
        rw [if_neg (by decide)] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
      | true =>
        rw [if_pos rfl] at hok
        cases guarded with
        | true =>
          rw [if_pos rfl] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | false =>
          rw [if_neg (by decide)] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro x hf
          exact hprop hb_conf x (fun p hp => hexp p hp x hf) (hoh_feas x hf)
    | Ok pair =>
      rcases pair with ⟨outcome, additional⟩
      rcases hprop with ⟨hadd_forced, hout_spec⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨rmerge, hrmerge, hok⟩
      unfold instance.merge_propagated_fixes collections.OrderedMap.iter at hrmerge
      rw [bind_ok] at hrmerge
      have hmerge := merge_propagated_fixes_loop_spec inst additional.entries expanded
        changed guarded hexp
        (fun p hp x hf => hadd_forced x (fun q hq => hexp q hq x hf) (hoh_feas x hf) p hp) hrmerge
      cases rmerge with
      | Err err =>
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        cases err <;> exact hmerge
      | Ok mpair =>
        rcases mpair with ⟨exp1, chg1⟩
        rcases hmerge with ⟨hexp_sub1, hadd_sub1, hexp1_sound⟩
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair] at hok
        cases outcome with
        | Consumed _ =>
          have hsep_tl : ∀ p ∈ next_ohs.entries, ∀ q ∈ tl, p.1.val < q.1.val :=
            fun p hp q hq => hsep p hp q (List.mem_cons_of_mem _ hq)
          have hrec := ih htl htl_feas exp1 chg1 next_ohs hsep_tl hexp1_sound hok
          cases res with
          | Err e => cases e <;> exact hrec
          | Ok triple =>
            rcases triple with ⟨ohs', exp', _⟩
            rcases hrec with ⟨hexp1_sub', hexp'_sound, hiff⟩
            refine ⟨fun p hp => hexp1_sub' p (hexp_sub1 p hp), hexp'_sound, fun x hx => ?_⟩
            rw [hiff x hx]
            have hx_exp : ∀ p ∈ expanded.entries, x p.1 = p.2 :=
              fun p hp => hx p (hexp1_sub' p (hexp_sub1 p hp))
            have hx_add : ∀ p ∈ additional.entries, x p.1 = p.2 :=
              fun p hp => hx p (hexp1_sub' p (hadd_sub1 p hp))
            have hoh_holds : OneHotHolds oh x := hout_spec x hx_exp hx_add
            simp [hoh_holds]
        | Active kept =>
          unfold collections.OrderedMap.insert at hok
          simp only [oneHotConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set next_ohs1 : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint :=
            ⟨(mapInsertList oh_id kept next_ohs.entries).2, _⟩
          have hfresh : ∀ p ∈ next_ohs.entries, p.1 ≠ oh_id := fun p hp heq => by
            have := hsep p hp (oh_id, oh) List.mem_cons_self
            rw [heq] at this; exact Nat.lt_irrefl _ this
          have hsep1 : ∀ p ∈ next_ohs1.entries, ∀ q ∈ tl, p.1.val < q.1.val := by
            intro p hp q hq
            rcases (mapInsertList_mem_iff next_ohs.sorted oh_id kept p).mp hp with rfl | ⟨hp_old, _⟩
            · exact hhd q hq
            · exact hsep p hp_old q (List.mem_cons_of_mem _ hq)
          have hrec := ih htl htl_feas exp1 chg1 next_ohs1 hsep1 hexp1_sound hok
          cases res with
          | Err e => cases e <;> exact hrec
          | Ok triple =>
            rcases triple with ⟨ohs', exp', _⟩
            rcases hrec with ⟨hexp1_sub', hexp'_sound, hiff⟩
            refine ⟨fun p hp => hexp1_sub' p (hexp_sub1 p hp), hexp'_sound, fun x hx => ?_⟩
            rw [hiff x hx]
            have hx_exp : ∀ p ∈ expanded.entries, x p.1 = p.2 :=
              fun p hp => hx p (hexp1_sub' p (hexp_sub1 p hp))
            have hkept_iff : OneHotHolds kept x ↔ OneHotHolds oh x := hout_spec x hx_exp
            constructor
            · rintro ⟨hno1, htl_h⟩
              refine ⟨fun p hp => hno1 p ((mapInsertList_mem_iff next_ohs.sorted oh_id kept p).mpr
                  (Or.inr ⟨hp, hfresh p hp⟩)), fun p hp => ?_⟩
              rcases List.mem_cons.mp hp with rfl | hp'
              · exact hkept_iff.mp (hno1 (oh_id, kept)
                  ((mapInsertList_mem_iff next_ohs.sorted oh_id kept _).mpr (Or.inl rfl)))
              · exact htl_h p hp'
            · rintro ⟨hno, hall⟩
              refine ⟨fun p hp => ?_, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩
              rcases (mapInsertList_mem_iff next_ohs.sorted oh_id kept p).mp hp with rfl | ⟨hp_old, _⟩
              · exact hkept_iff.mpr (hall (oh_id, oh) List.mem_cons_self)
              · exact hno p hp_old

private def PropIndPassSpec
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (next_ind : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result
      (collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ) ×
        collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) ×
        Option Std.U64)
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => False
  | .Err (.Operational _) => True
  | .Ok (ind', cons', nid') =>
    (∀ w, nid' = some w → ∀ p ∈ cons'.entries, p.1.val < w.val) ∧
    (∀ x, (∀ p ∈ expanded.entries, x p.1 = p.2) →
      (((∀ p ∈ ind'.entries, IndicatorHolds p.2 x) ∧
        (∀ p ∈ cons'.entries, ConstraintHolds p.2 x)) ↔
       ((∀ p ∈ next_ind.entries, IndicatorHolds p.2 x) ∧
        (∀ p ∈ it, IndicatorHolds p.2 x) ∧
        (∀ p ∈ cons.entries, ConstraintHolds p.2 x))))

private theorem propagate_indicators_pass_loop_spec
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (nid : Option Std.U64)
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (next_ind : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (hcons_lt : ∀ w, nid = some w → ∀ p ∈ cons.entries, p.1.val < w.val)
    (hsep : ∀ p ∈ next_ind.entries, ∀ q ∈ it, p.1.val < q.1.val)
    {res : core.result.Result
      (collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ) ×
        collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) ×
        Option Std.U64)
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.propagate_indicators_pass_loop ratScalar it cons nid expanded exactTol
      next_ind = ok res) :
    PropIndPassSpec it next_ind cons expanded res := by
  induction it generalizing cons nid next_ind with
  | nil =>
    unfold instance.propagate_indicators_pass_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨hcons_lt, fun x _ => by simp⟩
  | cons hd tl ih =>
    rcases hd with ⟨ic_id, ic⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    unfold instance.propagate_indicators_pass_loop collections.MapIter.next at hok
    simp only [indicatorConstraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rprop, hrprop, hok⟩
    have hprop := indicator_propagate_spec ic expanded hrprop
    cases rprop with
    | Err err =>
      have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
    | Ok outcome =>
      cases outcome with
      | Active kept =>
        unfold collections.OrderedMap.insert at hok
        simp only [indicatorConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set next_ind1 : collections.OrderedMap id.IndicatorConstraintID
            (indicator.IndicatorConstraint ℚ) :=
          ⟨(mapInsertList ic_id kept next_ind.entries).2, _⟩
        have hfresh : ∀ p ∈ next_ind.entries, p.1 ≠ ic_id := fun p hp heq => by
          have := hsep p hp (ic_id, ic) List.mem_cons_self
          rw [heq] at this; exact Nat.lt_irrefl _ this
        have hsep1 : ∀ p ∈ next_ind1.entries, ∀ q ∈ tl, p.1.val < q.1.val := by
          intro p hp q hq
          rcases (mapInsertList_mem_iff next_ind.sorted ic_id kept p).mp hp with rfl | ⟨hp_old, _⟩
          · exact hhd q hq
          · exact hsep p hp_old q (List.mem_cons_of_mem _ hq)
        have hrec := ih htl cons nid next_ind1 hcons_lt hsep1 hok
        cases res with
        | Err e => cases e <;> exact hrec
        | Ok triple =>
          rcases triple with ⟨ind', cons', nid'⟩
          rcases hrec with ⟨hcons'_lt, hiff⟩
          refine ⟨hcons'_lt, fun x hx => ?_⟩
          rw [hiff x hx]
          have hk_iff := hprop x hx
          constructor
          · rintro ⟨hni1, htl_h, hc_h⟩
            refine ⟨fun p hp => hni1 p ((mapInsertList_mem_iff next_ind.sorted ic_id kept p).mpr
                (Or.inr ⟨hp, hfresh p hp⟩)), fun p hp => ?_, hc_h⟩
            rcases List.mem_cons.mp hp with rfl | hp'
            · exact hk_iff.mp (hni1 (ic_id, kept)
                ((mapInsertList_mem_iff next_ind.sorted ic_id kept _).mpr (Or.inl rfl)))
            · exact htl_h p hp'
          · rintro ⟨hni, hall, hc_h⟩
            refine ⟨fun p hp => ?_, fun p hp => hall p (List.mem_cons_of_mem _ hp), hc_h⟩
            rcases (mapInsertList_mem_iff next_ind.sorted ic_id kept p).mp hp with rfl | ⟨hp_old, _⟩
            · exact hk_iff.mpr (hall (ic_id, ic) List.mem_cons_self)
            · exact hni p hp_old
      | Deactivated =>
        have hsep_tl : ∀ p ∈ next_ind.entries, ∀ q ∈ tl, p.1.val < q.1.val :=
          fun p hp q hq => hsep p hp q (List.mem_cons_of_mem _ hq)
        have hrec := ih htl cons nid next_ind hcons_lt hsep_tl hok
        cases res with
        | Err e => cases e <;> exact hrec
        | Ok triple =>
          rcases triple with ⟨ind', cons', nid'⟩
          rcases hrec with ⟨hcons'_lt, hiff⟩
          refine ⟨hcons'_lt, fun x hx => ?_⟩
          rw [hiff x hx]
          have hic_holds := hprop x hx
          simp [hic_holds]
      | PromotedToRegular row =>
        cases hnid : nid with
        | none =>
          rw [hnid] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | some v =>
          rw [hnid] at hok
          simp only [lift, id.ConstraintID.new, collections.OrderedMap.insert,
            constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set cons1 : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
            ⟨(mapInsertList v row cons.entries).2, _⟩
          have hfresh_c : ∀ p ∈ cons.entries, p.1 ≠ v := fun p hp heq => by
            have := hcons_lt v hnid p hp
            rw [heq] at this; exact Nat.lt_irrefl _ this
          have hcons1_lt : ∀ w, U64.checked_add v 1#u64 = some w →
              ∀ p ∈ cons1.entries, p.1.val < w.val := by
            intro w hw p hp
            have hspec := U64.checked_add_bv_spec v 1#u64
            rw [hw] at hspec
            have hval : w.val = v.val + 1 := by simpa using hspec.2.1
            rcases (mapInsertList_mem_iff cons.sorted v row p).mp hp with rfl | ⟨hp_old, _⟩
            · dsimp only; omega
            · exact Nat.lt_trans (hcons_lt v hnid p hp_old) (by omega)
          have hsep_tl : ∀ p ∈ next_ind.entries, ∀ q ∈ tl, p.1.val < q.1.val :=
            fun p hp q hq => hsep p hp q (List.mem_cons_of_mem _ hq)
          have hrec := ih htl cons1 (U64.checked_add v 1#u64) next_ind hcons1_lt hsep_tl hok
          cases res with
          | Err e => cases e <;> exact hrec
          | Ok triple =>
            rcases triple with ⟨ind', cons', nid'⟩
            rcases hrec with ⟨hcons'_lt, hiff⟩
            refine ⟨hcons'_lt, fun x hx => ?_⟩
            rw [hiff x hx]
            have hrow_iff := hprop x hx
            constructor
            · rintro ⟨hni, htl_h, hc1_h⟩
              refine ⟨hni, fun p hp => ?_, fun p hp =>
                hc1_h p ((mapInsertList_mem_iff cons.sorted v row p).mpr (Or.inr ⟨hp, hfresh_c p hp⟩))⟩
              rcases List.mem_cons.mp hp with rfl | hp'
              · exact hrow_iff.mp (hc1_h (v, row)
                  ((mapInsertList_mem_iff cons.sorted v row _).mpr (Or.inl rfl)))
              · exact htl_h p hp'
            · rintro ⟨hni, hall, hc_h⟩
              refine ⟨hni, fun p hp => hall p (List.mem_cons_of_mem _ hp), fun p hp => ?_⟩
              rcases (mapInsertList_mem_iff cons.sorted v row p).mp hp with rfl | ⟨hp_old, _⟩
              · exact hrow_iff.mpr (hall (ic_id, ic) List.mem_cons_self)
              · exact hc_h p hp_old

/-! ## `Sos1Constraint.propagate`, `propagate_sos1_pass`, and `normalize_constant_dependencies` -/

private theorem set_all_zero_sos1_loop_spec
    (it : List Std.U64) (acc : collections.OrderedMap id.VariableID ℚ)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : sos1.set_all_zero_sos1_loop ratScalar it acc = ok out) :
    (∀ p ∈ out.entries, p ∈ acc.entries ∨ (p.1 ∈ it ∧ p.2 = 0)) ∧
    (∀ v ∈ it, (v, (0 : ℚ)) ∈ out.entries) ∧
    (∀ p ∈ acc.entries, p.1 ∉ it → p ∈ out.entries) := by
  induction it generalizing acc with
  | nil =>
    unfold sos1.set_all_zero_sos1_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨(fun p hp => Or.inl hp), (fun _ hv => by cases hv), fun p hp _ => hp⟩
  | cons cur tl ih =>
    unfold sos1.set_all_zero_sos1_loop collections.SetIter.next collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, ratScalar_zero, bind_ok,
      uncurry_apply_pair] at hok
    set acc1 : collections.OrderedMap id.VariableID ℚ :=
      ⟨(mapInsertList cur 0 acc.entries).2, _⟩
    have ⟨hsub, htl_in, hkeep⟩ := ih acc1 hok
    refine ⟨fun p hp => ?_, fun v hv => ?_, fun p hp hnot => ?_⟩
    · rcases hsub p hp with h1 | ⟨h2, h3⟩
      · rcases (mapInsertList_mem_iff acc.sorted cur 0 p).mp h1 with rfl | ⟨hacc, _⟩
        · exact Or.inr ⟨List.mem_cons_self, rfl⟩
        · exact Or.inl hacc
      · exact Or.inr ⟨List.mem_cons_of_mem _ h2, h3⟩
    · rcases List.mem_cons.mp hv with hv_eq | hv'
      · subst hv_eq
        by_cases hcur_tl : v ∈ tl
        · exact htl_in v hcur_tl
        · exact hkeep (v, 0) ((mapInsertList_mem_iff acc.sorted v 0 (v, 0)).mpr (Or.inl rfl))
            hcur_tl
      · exact htl_in v hv'
    · have hne : p.1 ≠ cur := fun h => hnot (by rw [h]; exact List.mem_cons_self)
      have hnt : p.1 ∉ tl := fun h => hnot (List.mem_cons_of_mem _ h)
      exact hkeep p ((mapInsertList_mem_iff acc.sorted cur 0 p).mpr (Or.inr ⟨hp, hne⟩)) hnt

private def ScanSos1Spec (sos : sos1.Sos1Constraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result (Option id.VariableID × collections.OrderedSet id.VariableID × ℚ)
      (sos1.Sos1PropagateError ℚ)) : Prop :=
  match res with
  | .Err err =>
    (sos1.Sos1PropagateError.is_conflict err = ok true) →
      ∀ x, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ Sos1Holds sos x
  | .Ok (fnz, unf, _) =>
    (∀ u, fnz = some u → u ∈ sos.variables.entries ∧ ∃ val, (u, val) ∈ state.entries ∧ val ≠ 0) ∧
    (∀ v ∈ unf.entries, v ∈ sos.variables.entries ∧ mapLookup v state.entries = none) ∧
    (∀ v ∈ sos.variables.entries, v ∉ unf.entries → fnz ≠ some v → (v, (0 : ℚ)) ∈ state.entries)

private theorem scan_sos1_members_loop_spec (sos : sos1.Sos1Constraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List Std.U64) (hit_pw : it.Pairwise (fun a b => a.val < b.val))
    (hit_sub : ∀ v ∈ it, v ∈ sos.variables.entries)
    (fnz_acc : Option id.VariableID) (unf_acc : collections.OrderedSet id.VariableID) (dev : ℚ)
    (hfnz : ∀ u, fnz_acc = some u →
      u ∈ sos.variables.entries ∧ (∃ val, (u, val) ∈ state.entries ∧ val ≠ 0) ∧ u ∉ it)
    (hunf : ∀ v ∈ unf_acc.entries, v ∈ sos.variables.entries ∧ mapLookup v state.entries = none)
    (hzero : ∀ v ∈ sos.variables.entries, v ∉ it → v ∉ unf_acc.entries → fnz_acc ≠ some v →
      (v, (0 : ℚ)) ∈ state.entries)
    {res : core.result.Result (Option id.VariableID × collections.OrderedSet id.VariableID × ℚ)
      (sos1.Sos1PropagateError ℚ)}
    (hok : sos1.scan_sos1_members_loop ratScalar it state exactTol fnz_acc unf_acc dev =
      ok res) :
    ScanSos1Spec sos state res := by
  induction it generalizing fnz_acc unf_acc dev with
  | nil =>
    unfold sos1.scan_sos1_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨fun u hu => let ⟨h1, h2, _⟩ := hfnz u hu; ⟨h1, h2⟩,
      hunf, fun v hv hnu hnf => hzero v hv (by simp) hnu hnf⟩
  | cons cur tl ih =>
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have hcur_mem : cur ∈ sos.variables.entries := hit_sub cur List.mem_cons_self
    have hcur_not_tl : cur ∉ tl := fun h => Nat.lt_irrefl _ (hhd cur h)
    have htl_sub : ∀ v ∈ tl, v ∈ sos.variables.entries :=
      fun v hv => hit_sub v (List.mem_cons_of_mem _ hv)
    unfold sos1.scan_sos1_members_loop collections.SetIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup cur state.entries with
    | none =>
      rw [hlu] at hok
      unfold collections.OrderedSet.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set unf1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur unf_acc.entries).2, _⟩
      exact ih htl htl_sub fnz_acc unf1 dev
        (fun u hu => let ⟨h1, h2, h3⟩ := hfnz u hu; ⟨h1, h2, fun h => h3 (List.mem_cons_of_mem _ h)⟩)
        (fun v hv => by
          rcases (setInsertList_mem_iff unf_acc.sorted cur v).mp hv with rfl | hv_old
          · exact ⟨hcur_mem, hlu⟩
          · exact hunf v hv_old)
        (fun v hv hntl hnunf1 hnf => by
          have hncur : v ≠ cur := fun heq => hnunf1
            ((setInsertList_mem_iff unf_acc.sorted cur v).mpr (Or.inl heq))
          have hnold : v ∉ unf_acc.entries := fun hold => hnunf1
            ((setInsertList_mem_iff unf_acc.sorted cur v).mpr (Or.inr hold))
          exact hzero v hv (fun h => (List.mem_cons.mp h).elim hncur hntl) hnold hnf)
        hok
    | some val =>
      rw [hlu] at hok
      have hcur_state : (cur, val) ∈ state.entries :=
        (mapLookup_eq_some_iff state.sorted cur val).mp hlu
      unfold tolerance.Tolerance.approx_is_zero at hok
      simp only [ratScalar_is_finite, ↓reduceIte, ratScalar_zero, approx_eq_exact, bind_ok] at hok
      by_cases hv0 : val = 0
      · subst hv0
        simp only [decide_true, ↓reduceIte, ratScalar_abs_ref, ratScalar_lt_ref, bind_ok] at hok
        have hstep := fun (dev' : ℚ) (hok' : sos1.scan_sos1_members_loop ratScalar tl state
            exactTol fnz_acc unf_acc dev' = ok res) =>
          ih htl htl_sub fnz_acc unf_acc dev'
            (fun u hu => let ⟨h1, h2, h3⟩ := hfnz u hu; ⟨h1, h2, fun h => h3 (List.mem_cons_of_mem _ h)⟩)
            hunf
            (fun v hv hntl hnunf hnf => by
              by_cases hvc : v = cur
              · subst hvc; exact hcur_state
              · exact hzero v hv (fun h => (List.mem_cons.mp h).elim hvc hntl) hnunf hnf)
            hok'
        by_cases hlt : dev < |(0 : ℚ)|
        · simp only [hlt, decide_true, ↓reduceIte] at hok; exact hstep |(0 : ℚ)| hok
        · simp only [hlt, decide_false, Bool.false_eq_true, ↓reduceIte] at hok; exact hstep dev hok
      · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        cases hfnz_cur : fnz_acc with
        | none =>
          rw [hfnz_cur] at hok
          exact ih htl htl_sub (some cur) unf_acc dev
            (fun u hu => by
              injection hu with hu; subst hu
              exact ⟨hcur_mem, ⟨val, hcur_state, hv0⟩, hcur_not_tl⟩)
            hunf
            (fun v hv hntl hnunf hnf => by
              have hvc : v ≠ cur := fun h => hnf (by rw [h])
              exact hzero v hv (fun h => (List.mem_cons.mp h).elim hvc hntl) hnunf
                (by rw [hfnz_cur]; simp))
            hok
        | some first =>
          rw [hfnz_cur] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro _ x hx hsos
          rcases hfnz first hfnz_cur with ⟨hfirst_mem, ⟨fval, hfirst_st, hfval_ne⟩, hfirst_not_in⟩
          have hne : first ≠ cur := fun h => hfirst_not_in (by rw [h]; exact List.mem_cons_self)
          have hxf : x first ≠ 0 := by rw [hx (first, fval) hfirst_st]; exact hfval_ne
          have hxc : x cur ≠ 0 := by rw [hx (cur, val) hcur_state]; exact hv0
          exact hne (hsos first hfirst_mem cur hcur_mem hxf hxc)

def Sos1PropagateSpec (sos : sos1.Sos1Constraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    (res : core.result.Result (sos1.Sos1PropagateOutcome × collections.OrderedMap id.VariableID ℚ)
      (sos1.Sos1PropagateError ℚ)) : Prop :=
  match res with
  | .Err err =>
    (sos1.Sos1PropagateError.is_conflict err = ok true) →
      ∀ x, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ Sos1Holds sos x
  | .Ok (outcome, additional) =>
    (∀ p ∈ additional.entries, ∀ x, (∀ q ∈ state.entries, x q.1 = q.2) →
      Sos1Holds sos x → x p.1 = p.2) ∧
    (∀ x, (∀ q ∈ state.entries, x q.1 = q.2) → (∀ p ∈ additional.entries, x p.1 = p.2) →
      match outcome with
      | .Active rem => Sos1Holds rem x ↔ Sos1Holds sos x
      | .Consumed _ => Sos1Holds sos x)

theorem sos1_propagate_spec (sos : sos1.Sos1Constraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    {res : core.result.Result (sos1.Sos1PropagateOutcome × collections.OrderedMap id.VariableID ℚ)
      (sos1.Sos1PropagateError ℚ)}
    (hok : sos1.Sos1Constraint.propagate ratScalar sos state exactTol = ok res) :
    Sos1PropagateSpec sos state res := by
  unfold sos1.Sos1Constraint.propagate sos1.scan_sos1_members
    collections.OrderedSet.new collections.OrderedSet.iter at hok
  simp only [ratScalar_zero, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨rscan, hrscan, hok⟩
  have hscan := scan_sos1_members_loop_spec sos state sos.variables.entries sos.variables.sorted
    (fun _ h => h) none ⟨[], List.Pairwise.nil⟩ 0
    (fun _ h => by cases h) (fun _ h => by cases h) (fun _ hv hnot _ _ => absurd hv hnot) hrscan
  cases rscan with
  | Err err =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact hscan
  | Ok triple =>
    rcases triple with ⟨fnz, unf, dev⟩
    rcases hscan with ⟨hfnz, hunf, hzero⟩
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair,
      core.option.Option.is_some] at hok
    cases fnz with
    | some u =>
      simp only [Option.isSome_some, ↓reduceIte, tolerance.Tolerance.impl.eps, exactTol,
        ratScalar_le_ref, bind_ok] at hok
      by_cases hdev : dev ≤ 0
      · simp only [hdev, decide_true, ↓reduceIte] at hok
        rcases bind_eq_ok hok with ⟨add_m, hadd_m, hok⟩
        have hr := ok_eq_ok_iff.mp hok; subst hr
        unfold sos1.set_all_zero_sos1 collections.OrderedMap.new
          collections.OrderedSet.iter at hadd_m
        simp only [bind_ok] at hadd_m
        have ⟨hadd_sub, hadd_in, _⟩ := set_all_zero_sos1_loop_spec unf.entries
          ⟨[], List.Pairwise.nil⟩ hadd_m
        rcases hfnz u rfl with ⟨hu_mem, ⟨uval, hu_st, hu_ne⟩⟩
        refine ⟨fun p hp x hx hsos => ?_, fun x hx hadd => ?_⟩
        · rcases hadd_sub p hp with hnil | ⟨hp_unf, hp0⟩
          · cases hnil
          · have ⟨hp_mem, hp_none⟩ := hunf p.1 hp_unf
            have hp_ne_u : p.1 ≠ u := fun heq => by
              rw [heq] at hp_none
              have := (mapLookup_eq_some_iff state.sorted u uval).mpr hu_st
              rw [hp_none] at this; cases this
            by_contra hnz
            rw [hp0] at hnz
            have hxu : x u ≠ 0 := by rw [hx (u, uval) hu_st]; exact hu_ne
            exact hp_ne_u (hsos p.1 hp_mem u hu_mem hnz hxu)
        · intro a ha b hb hxa hxb
          have h_eq_u : ∀ v ∈ sos.variables.entries, x v ≠ 0 → v = u := by
            intro v hv hxv
            by_contra hvu
            by_cases hv_unf : v ∈ unf.entries
            · exact hxv (hadd (v, 0) (hadd_in v hv_unf))
            · exact hxv (hx (v, 0) (hzero v hv hv_unf (fun h => hvu (Option.some.inj h.symm))))
          rw [h_eq_u a ha hxa, h_eq_u b hb hxb]
      · simp only [hdev, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        intro hconf; simp [sos1.Sos1PropagateError.is_conflict] at hconf
    | none =>
      simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte,
        collections.OrderedSet.is_empty, bind_ok] at hok
      cases hunf_empty : unf.entries.isEmpty with
      | true =>
        rw [hunf_empty] at hok
        have hunf_nil : unf.entries = [] := List.isEmpty_iff.mp hunf_empty
        simp only [↓reduceIte, tolerance.Tolerance.impl.eps, exactTol, ratScalar_le_ref,
          bind_ok] at hok
        by_cases hdev : dev ≤ 0
        · simp only [hdev, decide_true, ↓reduceIte, collections.OrderedMap.new, bind_ok] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          refine ⟨(fun _ hp => by cases hp), ?_⟩
          intro x hx _ a ha _ _ hxa _
          have ha0 : (a, (0 : ℚ)) ∈ state.entries :=
            hzero a ha (by rw [hunf_nil]; simp) (by simp)
          exact absurd (hx (a, 0) ha0) hxa
        · simp only [hdev, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro hconf; simp [sos1.Sos1PropagateError.is_conflict] at hconf
      | false =>
        rw [hunf_empty] at hok
        simp only [Bool.false_eq_true, ↓reduceIte, collections.OrderedMap.new, bind_ok] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        refine ⟨(fun _ hp => by cases hp), ?_⟩
        intro x hx _
        constructor
        · intro hrem a ha b hb hxa hxb
          have ha_u : a ∈ unf.entries := by
            by_contra hna
            exact hxa (hx (a, 0) (hzero a ha hna (by simp)))
          have hb_u : b ∈ unf.entries := by
            by_contra hnb
            exact hxb (hx (b, 0) (hzero b hb hnb (by simp)))
          exact hrem a ha_u b hb_u hxa hxb
        · intro hsos a ha b hb hxa hxb
          exact hsos a (hunf a ha).1 b (hunf b hb).1 hxa hxb

private def PropSos1PassSpec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (acc : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (res : core.result.Result
      (collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint ×
        collections.OrderedMap id.VariableID ℚ × Bool)
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok (next_sos1s, next_exp, _) =>
    (∀ p ∈ expanded.entries, p ∈ next_exp.entries) ∧
    (∀ p ∈ next_exp.entries, ∀ x, FullFeasible inst x → x p.1 = p.2) ∧
    (∀ x, (∀ p ∈ next_exp.entries, x p.1 = p.2) →
      ((∀ p ∈ next_sos1s.entries, Sos1Holds p.2 x) ↔
        (∀ p ∈ acc.entries, Sos1Holds p.2 x) ∧ (∀ p ∈ it, Sos1Holds p.2 x)))

private theorem propagate_sos1_pass_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (hit_feas : ∀ p ∈ it, ∀ x, FullFeasible inst x → Sos1Holds p.2 x)
    (expanded : collections.OrderedMap id.VariableID ℚ)
    (changed guarded : Bool)
    (acc : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (hacc_disj : ∀ p ∈ acc.entries, ∀ q ∈ it, p.1 ≠ q.1)
    (hexp : ∀ p ∈ expanded.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)
    {res : core.result.Result
      (collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint ×
        collections.OrderedMap id.VariableID ℚ × Bool)
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.propagate_sos1_pass_loop ratScalar it expanded exactTol changed guarded acc =
      ok res) :
    PropSos1PassSpec inst it expanded acc res := by
  induction it generalizing expanded changed acc with
  | nil =>
    unfold instance.propagate_sos1_pass_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨fun _ h => h, hexp, fun _ _ => by simp⟩
  | cons hd tl ih =>
    rcases hd with ⟨sid, s⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have htl_feas : ∀ p ∈ tl, ∀ x, FullFeasible inst x → Sos1Holds p.2 x :=
      fun p hp => hit_feas p (List.mem_cons_of_mem _ hp)
    have hcur_feas : ∀ x, FullFeasible inst x → Sos1Holds s x := hit_feas (sid, s) List.mem_cons_self
    unfold instance.propagate_sos1_pass_loop collections.MapIter.next at hok
    simp only [sos1ConstraintID_from_raw, sos1Constraint_clone_eq_ok, bind_ok,
      uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rprop, hrprop, hok⟩
    have hprop := sos1_propagate_spec s expanded hrprop
    cases rprop with
    | Err err =>
      rcases bind_eq_ok hok with ⟨bconf, hbconf, hok⟩
      cases bconf with
      | false =>
        rw [if_neg (by decide)] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
      | true =>
        rw [if_pos rfl] at hok
        cases guarded with
        | true =>
          rw [if_pos rfl] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | false =>
          rw [if_neg (by decide)] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          intro x hf
          exact hprop hbconf x (fun p hp => hexp p hp x hf) (hcur_feas x hf)
    | Ok pair =>
      rcases pair with ⟨outcome, additional⟩
      rcases hprop with ⟨hadd_sound, hout_spec⟩
      rcases bind_eq_ok hok with ⟨rmerge, hrmerge, hok⟩
      unfold instance.merge_propagated_fixes collections.OrderedMap.iter at hrmerge
      rw [bind_ok] at hrmerge
      have hmerge := merge_propagated_fixes_loop_spec inst additional.entries expanded changed guarded
        hexp (fun p hp x hf => hadd_sound p hp x (fun q hq => hexp q hq x hf) (hcur_feas x hf))
        hrmerge
      cases rmerge with
      | Err err =>
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        cases err <;> exact hmerge
      | Ok mp =>
        rcases mp with ⟨exp1, chg1⟩
        rcases hmerge with ⟨hexp_sub1, hadd_sub1, hexp1_sound⟩
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair] at hok
        cases outcome with
        | Active kept =>
          unfold collections.OrderedMap.insert at hok
          simp only [sos1ConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set acc1 : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint :=
            ⟨(mapInsertList sid kept acc.entries).2, _⟩
          have hacc1_disj : ∀ p ∈ acc1.entries, ∀ q ∈ tl, p.1 ≠ q.1 := by
            intro p hp q hq
            rcases (mapInsertList_mem_iff acc.sorted sid kept p).mp hp with rfl | ⟨hp_old, _⟩
            · intro heq; have := hhd q hq; rw [heq] at this; exact Nat.lt_irrefl _ this
            · exact hacc_disj p hp_old q (List.mem_cons_of_mem _ hq)
          have hrec := ih htl htl_feas exp1 chg1 acc1 hacc1_disj hexp1_sound hok
          cases res with
          | Err err => cases err <;> exact hrec
          | Ok triple =>
            rcases triple with ⟨ns, ne, nc⟩
            rcases hrec with ⟨hsub2, hne_sound, hiff⟩
            refine ⟨fun p hp => hsub2 p (hexp_sub1 p hp), hne_sound, fun x hx => ?_⟩
            rw [hiff x hx]
            have hkept_iff : Sos1Holds kept x ↔ Sos1Holds s x :=
              hout_spec x (fun q hq => hx q (hsub2 q (hexp_sub1 q hq)))
                (fun p hp => hx p (hsub2 p (hadd_sub1 p hp)))
            constructor
            · rintro ⟨hacc1, htl_h⟩
              refine ⟨fun p hp => hacc1 p ((mapInsertList_mem_iff acc.sorted sid kept p).mpr
                (Or.inr ⟨hp, hacc_disj p hp (sid, s) List.mem_cons_self⟩)), fun p hp => ?_⟩
              rcases List.mem_cons.mp hp with rfl | hp'
              · exact hkept_iff.mp (hacc1 (sid, kept)
                  ((mapInsertList_mem_iff acc.sorted sid kept _).mpr (Or.inl rfl)))
              · exact htl_h p hp'
            · rintro ⟨hacc0, hall⟩
              refine ⟨fun p hp => ?_, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩
              rcases (mapInsertList_mem_iff acc.sorted sid kept p).mp hp with rfl | ⟨hp_old, _⟩
              · exact hkept_iff.mpr (hall (sid, s) List.mem_cons_self)
              · exact hacc0 p hp_old
        | Consumed _ =>
          have hrec := ih htl htl_feas exp1 chg1 acc
            (fun p hp q hq => hacc_disj p hp q (List.mem_cons_of_mem _ hq)) hexp1_sound hok
          cases res with
          | Err err => cases err <;> exact hrec
          | Ok triple =>
            rcases triple with ⟨ns, ne, nc⟩
            rcases hrec with ⟨hsub2, hne_sound, hiff⟩
            refine ⟨fun p hp => hsub2 p (hexp_sub1 p hp), hne_sound, fun x hx => ?_⟩
            rw [hiff x hx]
            have hcur_ok : Sos1Holds s x :=
              hout_spec x (fun q hq => hx q (hsub2 q (hexp_sub1 q hq)))
                (fun p hp => hx p (hsub2 p (hadd_sub1 p hp)))
            constructor
            · rintro ⟨hacc0, htl_h⟩
              refine ⟨hacc0, fun p hp => ?_⟩
              rcases List.mem_cons.mp hp with rfl | hp'
              · exact hcur_ok
              · exact htl_h p hp'
            · rintro ⟨hacc0, hall⟩
              exact ⟨hacc0, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩

private def NormalizeDepsSpec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × sos1.DependencyExpr))
    (fv : collections.OrderedMap id.VariableID ℚ)
    (rem : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (res : core.result.Result
      (collections.OrderedMap id.VariableID sos1.DependencyExpr ×
        collections.OrderedMap id.VariableID ℚ)
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => False
  | .Err (.Operational _) => True
  | .Ok (rem', fv') =>
    (∀ p ∈ fv.entries, p ∈ fv'.entries) ∧
    (∀ p ∈ fv'.entries, ∀ x, FullFeasible inst x → x p.1 = p.2) ∧
    (∀ p ∈ rem'.entries, p ∈ rem.entries ∨ p ∈ it) ∧
    (∀ p ∈ rem.entries, p ∈ rem'.entries) ∧
    (∀ p ∈ it, p ∈ rem'.entries ∨ ∃ c, (p.1, c) ∈ fv'.entries) ∧
    (∀ x, (∀ p ∈ fv'.entries, x p.1 = p.2) →
      ((∀ p ∈ rem'.entries, x p.1 = evalDep p.2 x) ↔
        (∀ p ∈ rem.entries, x p.1 = evalDep p.2 x) ∧
        (∀ p ∈ it, x p.1 = evalDep p.2 x)))

private theorem normalize_constant_dependencies_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × sos1.DependencyExpr))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (hit_feas : ∀ p ∈ it, ∀ x, FullFeasible inst x → x p.1 = evalDep p.2 x)
    (fv : collections.OrderedMap id.VariableID ℚ)
    (hfv : ∀ p ∈ fv.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)
    (rem : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (hrem_disj : ∀ p ∈ rem.entries, ∀ q ∈ it, p.1 ≠ q.1)
    {res : core.result.Result
      (collections.OrderedMap id.VariableID sos1.DependencyExpr ×
        collections.OrderedMap id.VariableID ℚ)
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.normalize_constant_dependencies_loop ratScalar it inst.decision_variables
      fv exactTol rem = ok res) :
    NormalizeDepsSpec inst it fv rem res := by
  induction it generalizing fv rem with
  | nil =>
    unfold instance.normalize_constant_dependencies_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨fun _ h => h, hfv, fun _ h => Or.inl h, fun _ h => h, (fun _ h => by cases h), (fun _ _ => by simp)⟩
  | cons hd tl ih =>
    rcases hd with ⟨sel_id, dep⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have htl_feas : ∀ p ∈ tl, ∀ x, FullFeasible inst x → x p.1 = evalDep p.2 x :=
      fun p hp => hit_feas p (List.mem_cons_of_mem _ hp)
    have hcur_feas : ∀ x, FullFeasible inst x → x sel_id = evalDep dep x :=
      hit_feas (sel_id, dep) List.mem_cons_self
    unfold instance.normalize_constant_dependencies_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases dep with
    | NonzeroIndicator m =>
      have heval_dep : instance.eval_fixed_dependency ratScalar fv (.NonzeroIndicator m) exactTol =
          ok (match mapLookup m fv.entries with
              | none => none
              | some mval => some (if mval = 0 then (0 : ℚ) else 1)) := by
        unfold instance.eval_fixed_dependency sos1.DependencyExpr.source_variable
          collections.OrderedMap.get
        simp only [variableID_raw_id, bind_ok]
        cases mapLookup m fv.entries with
        | none => rfl
        | some mval =>
          unfold sos1.DependencyExpr.evaluate_value tolerance.Tolerance.approx_is_zero
          simp only [ratScalar_zero, ratScalar_one, approx_eq_exact, bind_ok]
          by_cases hm0 : mval = 0 <;> simp [hm0]
      rw [heval_dep, bind_ok] at hok
      cases hlu : mapLookup m fv.entries with
      | none =>
        rw [hlu] at hok
        rcases bind_eq_ok hok with ⟨b_ck, _, hok⟩
        cases b_ck with
        | true =>
          rw [if_pos rfl] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          trivial
        | false =>
          rw [if_neg (by decide)] at hok
          unfold collections.OrderedMap.insert at hok
          simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set rem1 : collections.OrderedMap id.VariableID sos1.DependencyExpr :=
            ⟨(mapInsertList sel_id (.NonzeroIndicator m) rem.entries).2, _⟩
          have hrem1_disj : ∀ p ∈ rem1.entries, ∀ q ∈ tl, p.1 ≠ q.1 := by
            intro p hp q hq
            rcases (mapInsertList_mem_iff rem.sorted sel_id (.NonzeroIndicator m) p).mp hp with
              rfl | ⟨hp_old, _⟩
            · intro heq; have := hhd q hq; rw [heq] at this; exact Nat.lt_irrefl _ this
            · exact hrem_disj p hp_old q (List.mem_cons_of_mem _ hq)
          have hrec := ih htl htl_feas fv hfv rem1 hrem1_disj hok
          cases res with
          | Err err => cases err <;> exact hrec
          | Ok pair =>
            rcases pair with ⟨rem', fv'⟩
            rcases hrec with ⟨hfv_sub, hfv'_s, hrem'_sub, hrem1_sub, htl_cov, hiff⟩
            refine ⟨hfv_sub, hfv'_s, ?_, ?_, ?_, fun x hx => ?_⟩
            · intro p hp
              rcases hrem'_sub p hp with hp1 | hpt
              · rcases (mapInsertList_mem_iff rem.sorted sel_id (.NonzeroIndicator m) p).mp hp1 with rfl | ⟨hpo, _⟩
                · exact Or.inr List.mem_cons_self
                · exact Or.inl hpo
              · exact Or.inr (List.mem_cons_of_mem _ hpt)
            · intro p hp
              exact hrem1_sub p ((mapInsertList_mem_iff rem.sorted sel_id _ p).mpr
                (Or.inr ⟨hp, hrem_disj p hp (sel_id, _) List.mem_cons_self⟩))
            · intro p hp
              rcases List.mem_cons.mp hp with rfl | hp'
              · exact Or.inl (hrem1_sub _ ((mapInsertList_mem_iff rem.sorted sel_id _ _).mpr (Or.inl rfl)))
              · exact htl_cov p hp'
            · rw [hiff x hx]
              constructor
              · rintro ⟨hrem1, htl_h⟩
                refine ⟨fun p hp => hrem1 p ((mapInsertList_mem_iff rem.sorted sel_id _ p).mpr
                  (Or.inr ⟨hp, hrem_disj p hp (sel_id, _) List.mem_cons_self⟩)), fun p hp => ?_⟩
                rcases List.mem_cons.mp hp with rfl | hp'
                · exact hrem1 (sel_id, .NonzeroIndicator m)
                    ((mapInsertList_mem_iff rem.sorted sel_id _ _).mpr (Or.inl rfl))
                · exact htl_h p hp'
              · rintro ⟨hrem0, hall⟩
                refine ⟨fun p hp => ?_, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩
                rcases (mapInsertList_mem_iff rem.sorted sel_id _ p).mp hp with rfl | ⟨hp_old, _⟩
                · exact hall (sel_id, .NonzeroIndicator m) List.mem_cons_self
                · exact hrem0 p hp_old
      | some mval =>
        rw [hlu] at hok
        have hm_mem : (m, mval) ∈ fv.entries := (mapLookup_eq_some_iff fv.sorted m mval).mp hlu
        set sel_val : ℚ := if mval = 0 then 0 else 1 with hsel_def
        rcases bind_eq_ok hok with ⟨bcons, _, hok⟩
        cases bcons with
        | false =>
          rw [if_neg (by decide)] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | true =>
          rw [if_pos rfl] at hok
          unfold instance.fixed_value_conflicts collections.OrderedMap.get at hok
          simp only [variableID_raw_id, bind_ok] at hok
          cases hprev : mapLookup sel_id fv.entries with
          | some prev =>
            rw [hprev] at hok
            simp only [approx_eq_exact, bind_ok] at hok
            by_cases hp_eq : prev = sel_val
            · have hdec : (decide ¬decide (prev = sel_val) = true) = false := by simp [hp_eq]
              rw [hdec] at hok
              simp only [Bool.false_eq_true, ↓reduceIte,
                collections.OrderedMap.insert, variableID_raw_id, bind_ok,
                uncurry_apply_pair] at hok
              set fv1 : collections.OrderedMap id.VariableID ℚ :=
                ⟨(mapInsertList sel_id sel_val fv.entries).2, _⟩
              have hfv_sub1 : ∀ p ∈ fv.entries, p ∈ fv1.entries := by
                intro p hp
                rw [mapInsertList_mem_iff fv.sorted sel_id sel_val p]
                by_cases hps : p.1 = sel_id
                · left
                  have hp' : (sel_id, p.2) ∈ fv.entries := by rw [← hps]; exact hp
                  have hprev_m : (sel_id, prev) ∈ fv.entries :=
                    (mapLookup_eq_some_iff fv.sorted sel_id prev).mp hprev
                  exact Prod.ext hps ((orderedMap_val_eq fv hp' hprev_m).trans hp_eq)
                · exact Or.inr ⟨hp, hps⟩
              have hfv1_s : ∀ p ∈ fv1.entries, ∀ x, FullFeasible inst x → x p.1 = p.2 := by
                intro p hp x hf
                rcases (mapInsertList_mem_iff fv.sorted sel_id sel_val p).mp hp with rfl | ⟨hp_old, _⟩
                · have hxm := hfv (m, mval) hm_mem x hf
                  rw [hcur_feas x hf]; simp [evalDep, hxm, hsel_def]
                · exact hfv p hp_old x hf
              have hrec := ih htl htl_feas fv1 hfv1_s rem
                (fun p hp q hq => hrem_disj p hp q (List.mem_cons_of_mem _ hq)) hok
              cases res with
              | Err err => cases err <;> exact hrec
              | Ok pair =>
                rcases pair with ⟨rem', fv'⟩
                rcases hrec with ⟨hsub2, hfv'_s, hrem'_sub, hrem0_sub, htl_cov, hiff⟩
                refine ⟨fun p hp => hsub2 p (hfv_sub1 p hp), hfv'_s,
                  fun p hp => (hrem'_sub p hp).imp id (List.mem_cons_of_mem _),
                  hrem0_sub, ?_, fun x hx => ?_⟩
                · intro p hp
                  rcases List.mem_cons.mp hp with rfl | hp'
                  · exact Or.inr ⟨sel_val, hsub2 _ ((mapInsertList_mem_iff fv.sorted sel_id sel_val _).mpr (Or.inl rfl))⟩
                  · exact htl_cov p hp'
                · rw [hiff x hx]
                  have hxm : x m = mval := hx (m, mval) (hsub2 _ (hfv_sub1 _ hm_mem))
                  have hxs : x sel_id = sel_val := hx (sel_id, sel_val)
                    (hsub2 _ ((mapInsertList_mem_iff fv.sorted sel_id sel_val _).mpr (Or.inl rfl)))
                  have hcur_ok : x sel_id = evalDep (.NonzeroIndicator m) x := by
                    simp [evalDep, hxm, hxs, hsel_def]
                  constructor
                  · rintro ⟨hrem0, htl_h⟩
                    refine ⟨hrem0, fun p hp => ?_⟩
                    rcases List.mem_cons.mp hp with rfl | hp'
                    · exact hcur_ok
                    · exact htl_h p hp'
                  · rintro ⟨hrem0, hall⟩
                    exact ⟨hrem0, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩
            · have hdec : (decide ¬decide (prev = sel_val) = true) = true := by simp [hp_eq]
              rw [hdec] at hok
              simp only [↓reduceIte] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
          | none =>
            rw [hprev] at hok
            simp only [Bool.false_eq_true, ↓reduceIte, collections.OrderedMap.insert,
              variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
            set fv1 : collections.OrderedMap id.VariableID ℚ :=
              ⟨(mapInsertList sel_id sel_val fv.entries).2, _⟩
            have hfv_sub1 : ∀ p ∈ fv.entries, p ∈ fv1.entries := by
              intro p hp
              rw [mapInsertList_mem_iff fv.sorted sel_id sel_val p]
              refine Or.inr ⟨hp, fun hps => ?_⟩
              have := (mapLookup_eq_some_iff fv.sorted sel_id p.2).mpr (by rw [← hps]; exact hp)
              rw [hprev] at this; cases this
            have hfv1_s : ∀ p ∈ fv1.entries, ∀ x, FullFeasible inst x → x p.1 = p.2 := by
              intro p hp x hf
              rcases (mapInsertList_mem_iff fv.sorted sel_id sel_val p).mp hp with rfl | ⟨hp_old, _⟩
              · have hxm := hfv (m, mval) hm_mem x hf
                rw [hcur_feas x hf]; simp [evalDep, hxm, sel_val]
              · exact hfv p hp_old x hf
            have hrec := ih htl htl_feas fv1 hfv1_s rem
              (fun p hp q hq => hrem_disj p hp q (List.mem_cons_of_mem _ hq)) hok
            cases res with
            | Err err => cases err <;> exact hrec
            | Ok pair =>
              rcases pair with ⟨rem', fv'⟩
              rcases hrec with ⟨hsub2, hfv'_s, hrem'_sub, hrem0_sub, htl_cov, hiff⟩
              refine ⟨fun p hp => hsub2 p (hfv_sub1 p hp), hfv'_s,
                fun p hp => (hrem'_sub p hp).imp id (List.mem_cons_of_mem _),
                hrem0_sub, ?_, fun x hx => ?_⟩
              · intro p hp
                rcases List.mem_cons.mp hp with rfl | hp'
                · exact Or.inr ⟨sel_val, hsub2 _ ((mapInsertList_mem_iff fv.sorted sel_id sel_val _).mpr (Or.inl rfl))⟩
                · exact htl_cov p hp'
              · rw [hiff x hx]
                have hxm : x m = mval := hx (m, mval) (hsub2 _ (hfv_sub1 _ hm_mem))
                have hxs : x sel_id = sel_val := hx (sel_id, sel_val)
                  (hsub2 _ ((mapInsertList_mem_iff fv.sorted sel_id sel_val _).mpr (Or.inl rfl)))
                have hcur_ok : x sel_id = evalDep (.NonzeroIndicator m) x := by
                  simp [evalDep, hxm, hxs, sel_val]
                constructor
                · rintro ⟨hrem0, htl_h⟩
                  refine ⟨hrem0, fun p hp => ?_⟩
                  rcases List.mem_cons.mp hp with rfl | hp'
                  · exact hcur_ok
                  · exact htl_h p hp'
                · rintro ⟨hrem0, hall⟩
                  exact ⟨hrem0, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩

private def PropFixedPointSpec (inst : instance.Instance ℚ)
    (res : core.result.Result (instance.PropagationState ℚ) (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok st' =>
    (∀ p ∈ st'.expanded.entries, ∀ x, FullFeasible inst x → x p.1 = p.2) ∧
    (∀ x, (∀ p ∈ st'.expanded.entries, x p.1 = p.2) →
      (FullFeasible
        { inst with
          constraints := st'.constraints,
          indicator_constraints := st'.indicators,
          one_hot_constraints := st'.one_hots,
          sos1_constraints := st'.sos1s,
          next_constraint_id := st'.next_id } x ↔ FullFeasible inst x))

private theorem propagate_fixed_point_loop_spec (inst : instance.Instance ℚ)
    (st : instance.PropagationState ℚ) (guarded : Bool) (fuel : Usize)
    (hexp : ∀ p ∈ st.expanded.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hcons_lt : ∀ w, st.next_id = some w → ∀ p ∈ st.constraints.entries, p.1.val < w.val)
    (hfeas : ∀ x, (∀ p ∈ st.expanded.entries, x p.1 = p.2) →
      (FullFeasible
        { inst with
          constraints := st.constraints,
          indicator_constraints := st.indicators,
          one_hot_constraints := st.one_hots,
          sos1_constraints := st.sos1s,
          next_constraint_id := st.next_id } x ↔ FullFeasible inst x))
    {res : core.result.Result (instance.PropagationState ℚ) (promotion.ReifyBatchError ℚ)}
    (hok : instance.propagate_fixed_point_loop ratScalar st exactTol guarded fuel = ok res) :
    PropFixedPointSpec inst res := by
  unfold instance.propagate_fixed_point_loop at hok
  by_cases hgt : fuel > 0#usize
  · rw [if_pos hgt] at hok
    have hgt_val : 0 < fuel.val := by simpa [GT.gt, UScalar.lt_equiv] using hgt
    rcases bind_eq_ok hok with ⟨roh, hroh, hok⟩
    unfold instance.propagate_one_hot_pass collections.OrderedMap.new
      collections.OrderedMap.iter at hroh
    simp only [bind_ok] at hroh
    have hoh_feas : ∀ p ∈ st.one_hots.entries, ∀ x, FullFeasible inst x → OneHotHolds p.2 x :=
      fun p hp x hf => ((hfeas x (fun q hq => hexp q hq x hf)).mpr hf).2.2.2.2.2.1 p hp
    have hoh_spec := propagate_one_hot_pass_loop_spec inst st.one_hots.entries st.one_hots.sorted
      hoh_feas st.expanded false guarded ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hexp hroh
    cases roh with
    | Err err =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
      have hr := ok_eq_ok_iff.mp hok; subst hr
      cases err <;> exact hoh_spec
    | Ok oh_triple =>
      rcases oh_triple with ⟨next_oh, exp1, chg1⟩
      rcases hoh_spec with ⟨hexp_sub1, hexp1_sound, hoh_iff⟩
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨rsos, hrsos, hok⟩
      unfold instance.propagate_sos1_pass collections.OrderedMap.new
        collections.OrderedMap.iter at hrsos
      simp only [bind_ok] at hrsos
      have hsos_feas : ∀ p ∈ st.sos1s.entries, ∀ x, FullFeasible inst x → Sos1Holds p.2 x :=
        fun p hp x hf => ((hfeas x (fun q hq => hexp q hq x hf)).mpr hf).2.2.2.2.2.2 p hp
      have hsos_spec := propagate_sos1_pass_loop_spec inst st.sos1s.entries st.sos1s.sorted
        hsos_feas exp1 chg1 guarded ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hexp1_sound hrsos
      cases rsos with
      | Err err =>
        simp only [bind_ok, from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        cases err <;> exact hsos_spec
      | Ok sos_triple =>
        rcases sos_triple with ⟨next_sos, next_exp, changed⟩
        rcases hsos_spec with ⟨hexp_sub2, hnext_exp_sound, hsos_iff⟩
        simp only [bind_ok, uncurry_apply_pair] at hok
        rcases bind_eq_ok hok with ⟨rind, hrind, hok⟩
        unfold instance.propagate_indicators_pass collections.OrderedMap.new
          collections.OrderedMap.iter at hrind
        simp only [bind_ok] at hrind
        have hind_spec := propagate_indicators_pass_loop_spec st.indicators.entries
          st.indicators.sorted st.constraints st.next_id next_exp ⟨[], List.Pairwise.nil⟩
          hcons_lt (fun _ h => by cases h) hrind
        cases rind with
        | Err err =>
          simp only [bind_ok, from_residual_err_eq] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          cases err with
          | Infeasible _ => exact False.elim hind_spec
          | Operational _ => trivial
        | Ok ind_triple =>
          rcases ind_triple with ⟨next_ind, next_cons, next_nid⟩
          rcases hind_spec with ⟨hnext_cons_lt, hind_iff⟩
          simp only [bind_ok, uncurry_apply_pair] at hok
          set st1 : instance.PropagationState ℚ :=
            { one_hots := next_oh, sos1s := next_sos, indicators := next_ind,
              constraints := next_cons, next_id := next_nid, expanded := next_exp }
          have hfeas1 : ∀ x, (∀ p ∈ st1.expanded.entries, x p.1 = p.2) →
              (FullFeasible
                { inst with
                  constraints := st1.constraints,
                  indicator_constraints := st1.indicators,
                  one_hot_constraints := st1.one_hots,
                  sos1_constraints := st1.sos1s,
                  next_constraint_id := st1.next_id } x ↔ FullFeasible inst x) := by
            intro x hx
            have hx_exp1 : ∀ p ∈ exp1.entries, x p.1 = p.2 :=
              fun p hp => hx p (hexp_sub2 p hp)
            have hx_old : ∀ p ∈ st.expanded.entries, x p.1 = p.2 :=
              fun p hp => hx_exp1 p (hexp_sub1 p hp)
            rw [← hfeas x hx_old]
            have hoh_x := hoh_iff x hx_exp1
            have hsos_x := hsos_iff x hx
            have hind_x := hind_iff x hx
            simp only [List.not_mem_nil, IsEmpty.forall_iff, implies_true, true_and] at hoh_x hsos_x hind_x
            constructor
            · intro h1
              have ⟨h1_ind, h1_cons⟩ := hind_x.mp ⟨h1.2.2.2.2.1, h1.2.2.2.1⟩
              exact ⟨h1.1, h1.2.1, h1.2.2.1, h1_cons, h1_ind,
                hoh_x.mp h1.2.2.2.2.2.1, hsos_x.mp h1.2.2.2.2.2.2⟩
            · intro h0
              have ⟨h0_ind, h0_cons⟩ := hind_x.mpr ⟨h0.2.2.2.2.1, h0.2.2.2.1⟩
              exact ⟨h0.1, h0.2.1, h0.2.2.1, h0_cons, h0_ind,
                hoh_x.mpr h0.2.2.2.2.2.1, hsos_x.mpr h0.2.2.2.2.2.2⟩
          cases changed with
          | false =>
            rw [if_neg (by decide)] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr
            exact ⟨hnext_exp_sound, hfeas1⟩
          | true =>
            rw [if_pos rfl] at hok
            have hsub_ge : (1#usize).val ≤ fuel.val := by scalar_tac
            rcases eq_ok_of_spec (UScalar.sub_spec (x := fuel) (y := 1#usize) hsub_ge) with
              ⟨fuel1, hfuel1_eq, hfuel1_val⟩
            rw [hfuel1_eq, bind_ok] at hok
            have hfuel1_lt : fuel1.val < fuel.val := by
              have : fuel1.val = fuel.val - 1 := by simpa using hfuel1_val.1
              omega
            exact propagate_fixed_point_loop_spec inst st1 guarded fuel1
              hnext_exp_sound hnext_cons_lt hfeas1 hok
  · rw [if_neg hgt] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
termination_by fuel.val
decreasing_by exact hfuel1_lt

private def CommitExpandedSpec (inst : instance.Instance ℚ)
    (fixed_values : collections.OrderedMap id.VariableID ℚ)
    (it : List (Std.U64 × ℚ))
    (res : core.result.Result (collections.OrderedMap id.VariableID ℚ)
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok fv' =>
    (∀ p ∈ fixed_values.entries, p ∈ fv'.entries) ∧
    (∀ p ∈ it, p ∈ fv'.entries) ∧
    (∀ p ∈ fv'.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)

private theorem commit_expanded_fixed_values_loop_spec (inst : instance.Instance ℚ)
    (it : List (Std.U64 × ℚ))
    (fixed_values : collections.OrderedMap id.VariableID ℚ)
    (guarded : Bool)
    (hfixed : ∀ p ∈ fixed_values.entries, ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hit : ∀ p ∈ it, ∀ x, FullFeasible inst x → x p.1 = p.2)
    {res : core.result.Result (collections.OrderedMap id.VariableID ℚ)
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.commit_expanded_fixed_values_loop ratScalar it inst.decision_variables
      fixed_values exactTol guarded = ok res) :
    CommitExpandedSpec inst fixed_values it res := by
  induction it generalizing fixed_values with
  | nil =>
    unfold instance.commit_expanded_fixed_values_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨(fun _ h => h), (fun _ h => by cases h), hfixed⟩
  | cons hd tl ih =>
    rcases hd with ⟨vid, val⟩
    have hvid_eq : ∀ x, FullFeasible inst x → x vid = val := hit (vid, val) List.mem_cons_self
    have hit_tl : ∀ p ∈ tl, ∀ x, FullFeasible inst x → x p.1 = p.2 :=
      fun p hp => hit p (List.mem_cons_of_mem _ hp)
    unfold instance.commit_expanded_fixed_values_loop collections.MapIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup vid inst.decision_variables.entries with
    | none =>
      rw [hlu] at hok
      have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
    | some dv =>
      rw [hlu] at hok
      dsimp only at hok
      have hdv_mem : (vid, dv) ∈ inst.decision_variables.entries :=
        (mapLookup_eq_some_iff inst.decision_variables.sorted vid dv).mp hlu
      rcases check_value_consistency_rat_spec dv val with ⟨b_dom, hb_dom, hb_dom_false⟩
      rw [hb_dom, bind_ok] at hok
      cases b_dom with
      | false =>
        rw [if_neg (by decide)] at hok
        have hnot_feas : ∀ x, ¬ FullFeasible inst x := fun x hf => by
          have hdom := domain_holds_of_feasible hf hdv_mem
          rw [hvid_eq x hf] at hdom
          exact hb_dom_false rfl hdom
        cases guarded with
        | true =>
          simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte, decision_variable.DecisionVariable.impl.kind,
            bind_ok] at hok
          rcases bind_eq_ok hok with ⟨b1, _, hok⟩
          cases b1 with
          | true =>
            simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr; exact hnot_feas
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte] at hok
            rcases bind_eq_ok hok with ⟨b2, _, hok⟩
            cases b2 with
            | true =>
              simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr; exact hnot_feas
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte, ratScalar_clone, bind_ok] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
      | true =>
        rw [if_pos rfl] at hok
        unfold instance.check_existing_expanded collections.OrderedMap.get at hok
        simp only [variableID_raw_id, bind_ok] at hok
        cases hlu_f : mapLookup vid fixed_values.entries with
        | none =>
          rw [hlu_f] at hok
          simp only [↓reduceIte, ratScalar_clone, collections.OrderedMap.insert,
            variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set fv1 : collections.OrderedMap id.VariableID ℚ :=
            ⟨(mapInsertList vid val fixed_values.entries).2, _⟩
          have hnone := (mapLookup_eq_none_iff fixed_values.sorted vid).mp hlu_f
          have hfv1 : ∀ p ∈ fv1.entries, ∀ x, FullFeasible inst x → x p.1 = p.2 := by
            intro p hp x hf
            rcases (mapInsertList_mem_iff fixed_values.sorted vid val p).mp hp with rfl | ⟨hp_old, _⟩
            · exact hvid_eq x hf
            · exact hfixed p hp_old x hf
          have hrec := ih fv1 hfv1 hit_tl hok
          cases res with
          | Err e => cases e <;> exact hrec
          | Ok fv' =>
            rcases hrec with ⟨hsub1, htl_in, hsound⟩
            refine ⟨fun p hp => hsub1 p ((mapInsertList_mem_iff fixed_values.sorted vid val p).mpr
                (Or.inr ⟨hp, fun heq => hnone p.2 (by rw [← heq]; exact hp)⟩)),
              fun p hp => ?_, hsound⟩
            rcases List.mem_cons.mp hp with rfl | hp'
            · exact hsub1 (vid, val)
                ((mapInsertList_mem_iff fixed_values.sorted vid val _).mpr (Or.inl rfl))
            · exact htl_in p hp'
        | some existing =>
          rw [hlu_f] at hok
          have hex_mem : (vid, existing) ∈ fixed_values.entries :=
            (mapLookup_eq_some_iff fixed_values.sorted vid existing).mp hlu_f
          simp only [approx_eq_exact, bind_ok] at hok
          by_cases heq : existing = val
          · subst heq
            simp only [decide_true, ↓reduceIte, bind_ok] at hok
            rw [if_neg (by decide)] at hok
            have hrec := ih fixed_values hfixed hit_tl hok
            cases res with
            | Err e => cases e <;> exact hrec
            | Ok fv' =>
              rcases hrec with ⟨hsub1, htl_in, hsound⟩
              refine ⟨hsub1, fun p hp => ?_, hsound⟩
              rcases List.mem_cons.mp hp with rfl | hp'
              · exact hsub1 (vid, existing) hex_mem
              · exact htl_in p hp'
          · simp only [heq, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
              bind_ok] at hok
            have hnot_feas : ∀ x, ¬ FullFeasible inst x := fun x hf =>
              heq ((hfixed (vid, existing) hex_mem x hf).symm.trans (hvid_eq x hf))
            cases guarded with
            | true =>
              simp only [↓reduceIte] at hok
              have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte,
                decision_variable.DecisionVariable.impl.kind, bind_ok] at hok
              rcases bind_eq_ok hok with ⟨b1, _, hok⟩
              cases b1 with
              | true =>
                simp only [↓reduceIte] at hok
                have hr := ok_eq_ok_iff.mp hok; subst hr; exact hnot_feas
              | false =>
                simp only [Bool.false_eq_true, ↓reduceIte] at hok
                rcases bind_eq_ok hok with ⟨b2, _, hok⟩
                cases b2 with
                | true =>
                  simp only [↓reduceIte] at hok
                  have hr := ok_eq_ok_iff.mp hok; subst hr; exact hnot_feas
                | false =>
                  simp only [Bool.false_eq_true, ↓reduceIte] at hok
                  have hr := ok_eq_ok_iff.mp hok; subst hr; trivial

private theorem partial_evaluate_constraints_loop_spec
    (fixed : collections.OrderedMap id.VariableID ℚ)
    (it : List (Std.U64 × constraint.Constraint ℚ))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (acc : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (hsep : ∀ p ∈ acc.entries, ∀ q ∈ it, p.1.val < q.1.val)
    {out : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    (hok : instance.partial_evaluate_constraints_loop ratScalar it fixed acc = ok (.Ok out)) :
    ∀ x, (∀ p ∈ fixed.entries, x p.1 = p.2) →
      ((∀ p ∈ out.entries, ConstraintHolds p.2 x) ↔
        (∀ p ∈ acc.entries, ConstraintHolds p.2 x) ∧
        (∀ p ∈ it, ConstraintHolds p.2 x)) := by
  induction it generalizing acc with
  | nil =>
    unfold instance.partial_evaluate_constraints_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok
    injection hr with hout; subst hout
    intro x _; simp
  | cons hd tl ih =>
    rcases hd with ⟨rid, c⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    unfold instance.partial_evaluate_constraints_loop collections.MapIter.next
      constraint.Constraint.impl.function at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases linear_partial_evaluate_spec c.function fixed with ⟨f', hf'_eq, _, hf'_eval⟩
    rw [hf'_eq, bind_ok] at hok
    simp only [core.result.Result.Insts.CoreOpsTry.branch, constraint.Constraint.impl.equality,
      constraint.Constraint.new, collections.OrderedMap.insert, constraintID_raw_id,
      bind_ok, uncurry_apply_pair] at hok
    set c' : constraint.Constraint ℚ := { equality := c.equality, function := f' }
    set acc1 : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
      ⟨(mapInsertList rid c' acc.entries).2, _⟩
    have hfresh : ∀ p ∈ acc.entries, p.1 ≠ rid := fun p hp heq => by
      have := hsep p hp (rid, c) List.mem_cons_self
      rw [heq] at this; exact Nat.lt_irrefl _ this
    have hsep1 : ∀ p ∈ acc1.entries, ∀ q ∈ tl, p.1.val < q.1.val := by
      intro p hp q hq
      rcases (mapInsertList_mem_iff acc.sorted rid c' p).mp hp with rfl | ⟨hp_old, _⟩
      · exact hhd q hq
      · exact hsep p hp_old q (List.mem_cons_of_mem _ hq)
    have hrec := ih htl acc1 hsep1 hok
    intro x hx
    rw [hrec x hx]
    have hc_iff : ConstraintHolds c' x ↔ ConstraintHolds c x := by
      simp only [ConstraintHolds, c', hf'_eval x hx]
    constructor
    · rintro ⟨ha1, htl_h⟩
      refine ⟨fun p hp => ha1 p ((mapInsertList_mem_iff acc.sorted rid c' p).mpr
          (Or.inr ⟨hp, hfresh p hp⟩)), fun p hp => ?_⟩
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact hc_iff.mp (ha1 (rid, c') ((mapInsertList_mem_iff acc.sorted rid c' _).mpr (Or.inl rfl)))
      · exact htl_h p hp'
    · rintro ⟨ha, hall⟩
      refine ⟨fun p hp => ?_, fun p hp => hall p (List.mem_cons_of_mem _ hp)⟩
      rcases (mapInsertList_mem_iff acc.sorted rid c' p).mp hp with rfl | ⟨hp_old, _⟩
      · exact hc_iff.mpr (hall (rid, c) List.mem_cons_self)
      · exact ha p hp_old

def ApplyDerivedFixesSpec (inst : instance.Instance ℚ)
    (res : core.result.Result (instance.Instance ℚ) (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok inst_after =>
    inst_after.sense = inst.sense ∧
    (∀ x, FullFeasible inst_after x ↔ FullFeasible inst x) ∧
    (∀ x, FullFeasible inst x → ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
    (∀ p ∈ inst_after.dependencies.entries, p ∈ inst.dependencies.entries) ∧
    (∀ p ∈ inst.dependencies.entries,
      p ∈ inst_after.dependencies.entries ∨ ∃ c, (p.1, c) ∈ inst_after.fixed_values.entries)

theorem apply_derived_fixes_spec (inst : instance.Instance ℚ)
    (fixes : collections.OrderedMap id.VariableID ℚ) (guarded : Bool)
    (hfixes : ∀ p ∈ fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hcons_lt : ∀ w, inst.next_constraint_id = some w → ∀ p ∈ inst.constraints.entries, p.1.val < w.val)
    {res : core.result.Result (instance.Instance ℚ) (promotion.ReifyBatchError ℚ)}
    (hok : instance.Instance.apply_derived_fixes ratScalar inst fixes exactTol guarded = ok res) :
    ApplyDerivedFixesSpec inst res := by
  unfold instance.Instance.apply_derived_fixes at hok
  rcases bind_eq_ok hok with ⟨rval, hrval, hok⟩
  cases rval with
  | Err inf =>
    have hr := ok_eq_ok_iff.mp hok; subst hr
    unfold instance.validate_incoming_fixes collections.OrderedMap.iter at hrval
    rw [bind_ok] at hrval
    exact validate_incoming_fixes_loop_spec inst fixes.entries hfixes hrval
  | Ok _ =>
    rcases bind_eq_ok hok with ⟨nvars, _, hok⟩
    simp only [lift, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨om, hom, hok⟩
    have hom_eq : om = fixes := orderedMap_clone_eq_ok_rat id.VariableID.Insts.CoreCloneClone fixes hom
    rw [hom_eq] at hok
    rcases bind_eq_ok hok with ⟨rfp, hrfp, hok⟩
    have hfp := propagate_fixed_point_loop_spec inst
      { one_hots := inst.one_hot_constraints, sos1s := inst.sos1_constraints,
        indicators := inst.indicator_constraints, constraints := inst.constraints,
        next_id := inst.next_constraint_id, expanded := fixes }
      guarded _ (fun p hp => (hfixes p hp).2) hcons_lt (fun _ _ => Iff.rfl) hrfp
    cases rfp with
    | Err err =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
      have hr := ok_eq_ok_iff.mp hok; subst hr
      cases err <;> exact hfp
    | Ok st' =>
      rcases hfp with ⟨hst'_exp, hst'_feas⟩
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨rcom, hrcom, hok⟩
      unfold instance.commit_expanded_fixed_values collections.OrderedMap.iter at hrcom
      rw [bind_ok] at hrcom
      have hcom := commit_expanded_fixed_values_loop_spec inst st'.expanded.entries
        inst.fixed_values guarded (fun p hp x hf => hf.2.1 p hp) hst'_exp hrcom
      cases rcom with
      | Err err =>
        simp only [bind_ok, from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        cases err <;> exact hcom
      | Ok fv1 =>
        rcases hcom with ⟨hfixed_sub1, hexp_sub1, hfv1_sound⟩
        simp only [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨rnorm, hrnorm, hok⟩
        unfold instance.normalize_constant_dependencies collections.OrderedMap.new
          collections.OrderedMap.iter at hrnorm
        simp only [bind_ok] at hrnorm
        have hnorm := normalize_constant_dependencies_loop_spec inst inst.dependencies.entries
          inst.dependencies.sorted (fun p hp x hf => hf.2.2.1 p hp) fv1 hfv1_sound
          ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hrnorm
        cases rnorm with
        | Err err =>
          simp only [bind_ok, from_residual_err_eq] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          cases err with
          | Infeasible _ => exact False.elim hnorm
          | Operational _ => trivial
        | Ok norm_pair =>
          rcases norm_pair with ⟨deps', fv'⟩
          rcases hnorm with ⟨hfv1_sub, hfv'_sound, hdeps'_sub, _, hdeps_cov, hdeps_iff⟩
          simp only [bind_ok, uncurry_apply_pair] at hok
          rcases linear_partial_evaluate_spec inst.objective fv' with ⟨obj', hobj'_eq, _, hobj'_eval⟩
          rw [hobj'_eq, bind_ok] at hok
          rcases bind_eq_ok hok with ⟨rcons, hrcons, hok⟩
          cases rcons with
          | Err _ =>
            have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
          | Ok cons' =>
            rcases bind_eq_ok hok with ⟨rchk, _, hok⟩
            cases rchk with
            | Err _ =>
              have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
            | Ok _ =>
              have hr := ok_eq_ok_iff.mp hok; subst hr
              unfold instance.partial_evaluate_constraints collections.OrderedMap.new
                collections.OrderedMap.iter at hrcons
              simp only [bind_ok] at hrcons
              have hcons_iff := partial_evaluate_constraints_loop_spec fv' st'.constraints.entries
                st'.constraints.sorted ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hrcons
              refine ⟨rfl, fun x => ?_, fun x hf => hobj'_eval x (fun p hp => hfv'_sound p hp x hf),
                fun p hp => (hdeps'_sub p hp).resolve_left (by simp), hdeps_cov⟩
              constructor
              · intro hfa
                have hx_fv' : ∀ p ∈ fv'.entries, x p.1 = p.2 := hfa.2.1
                have hx_exp : ∀ p ∈ st'.expanded.entries, x p.1 = p.2 :=
                  fun p hp => hx_fv' p (hfv1_sub p (hexp_sub1 p hp))
                rw [← hst'_feas x hx_exp]
                have hdeps_orig : ∀ p ∈ inst.dependencies.entries, x p.1 = evalDep p.2 x :=
                  ((hdeps_iff x hx_fv').mp hfa.2.2.1).2
                have hcons_st' : ∀ p ∈ st'.constraints.entries, ConstraintHolds p.2 x :=
                  ((hcons_iff x hx_fv').mp hfa.2.2.2.1).2
                exact ⟨hfa.1, fun p hp => hx_fv' p (hfv1_sub p (hfixed_sub1 p hp)), hdeps_orig,
                  hcons_st', hfa.2.2.2.2.1, hfa.2.2.2.2.2.1, hfa.2.2.2.2.2.2⟩
              · intro hf
                have hx_fv' : ∀ p ∈ fv'.entries, x p.1 = p.2 := fun p hp => hfv'_sound p hp x hf
                have hx_exp : ∀ p ∈ st'.expanded.entries, x p.1 = p.2 :=
                  fun p hp => hx_fv' p (hfv1_sub p (hexp_sub1 p hp))
                have hst_hf := (hst'_feas x hx_exp).mpr hf
                have hdeps_after : ∀ p ∈ deps'.entries, x p.1 = evalDep p.2 x :=
                  (hdeps_iff x hx_fv').mpr ⟨(fun _ h => by cases h), hst_hf.2.2.1⟩
                have hcons_after : ∀ p ∈ cons'.entries, ConstraintHolds p.2 x :=
                  (hcons_iff x hx_fv').mpr ⟨(fun _ h => by cases h), hst_hf.2.2.2.1⟩
                exact ⟨hst_hf.1, hx_fv', hdeps_after, hcons_after,
                  hst_hf.2.2.2.2.1, hst_hf.2.2.2.2.2.1, hst_hf.2.2.2.2.2.2⟩

/-! ## `upgrade_determined_outcomes` specification -/

private theorem is_one_hot_determined_loop_true (inst : instance.Instance ℚ)
    (it : List Std.U64)
    (htrue : promotion.is_one_hot_determined_loop
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar) it inst = ok true) :
    ∀ v ∈ it, ∃ val, (v, val) ∈ inst.fixed_values.entries := by
  induction it with
  | nil => intro _ hv; cases hv
  | cons cur tl ih =>
    unfold promotion.is_one_hot_determined_loop collections.SetIter.next at htrue
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at htrue
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView.fixed_value
      collections.OrderedMap.get at htrue
    simp only [variableID_raw_id, bind_ok] at htrue
    cases hlu : mapLookup cur inst.fixed_values.entries with
    | none =>
      rw [hlu] at htrue
      simp only [bind_ok, core.option.Option.is_none, Option.isNone, ↓reduceIte] at htrue
      exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
    | some val =>
      rw [hlu] at htrue
      simp only [ratScalar_clone, bind_ok, core.option.Option.is_none, Option.isNone,
        Bool.false_eq_true, ↓reduceIte] at htrue
      have hrest := ih htrue
      intro v hv
      rcases List.mem_cons.mp hv with hv_eq | hv'
      · subst hv_eq; exact ⟨val, (mapLookup_eq_some_iff inst.fixed_values.sorted v val).mp hlu⟩
      · exact hrest v hv'

private theorem upgrade_determined_outcomes_loop_spec'
    (InfPred : Prop)
    (inst_after : instance.Instance ℚ)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    (it : List (Std.U64 × promotion.ReifiedPromotion id.OneHotConstraintID
      (promotion.OneHotReifyError ℚ)))
    (acc : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
    (hit_nodet : ∀ p ∈ it, p.2 ≠ .Determined)
    (hit_inf : ∀ p ∈ it, ∀ cid, p.2 = .Infeasible cid → InfPred)
    (hacc_inf : ∀ p ∈ acc.entries, ∀ cid, p.2 = .Infeasible cid → InfPred)
    (hacc_det : ∀ p ∈ acc.entries, p.2 = .Determined →
      ∀ members, (p.1, members) ∈ request.entries →
        ∀ v ∈ members.entries, ∃ val, (v, val) ∈ inst_after.fixed_values.entries)
    {out : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    (hok : instance.upgrade_determined_outcomes_loop ratScalar it inst_after request acc = ok out) :
    (∀ p ∈ out.entries, ∀ cid, p.2 = .Infeasible cid → InfPred) ∧
    (∀ p ∈ out.entries, p.2 = .Determined →
      ∀ members, (p.1, members) ∈ request.entries →
        ∀ v ∈ members.entries, ∃ val, (v, val) ∈ inst_after.fixed_values.entries) := by
  induction it generalizing acc with
  | nil =>
    unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨hacc_inf, hacc_det⟩
  | cons hd tl ih =>
    rcases hd with ⟨rid, outc⟩
    have htl_nd : ∀ p ∈ tl, p.2 ≠ .Determined := fun p hp => hit_nodet p (List.mem_cons_of_mem _ hp)
    have htl_inf : ∀ p ∈ tl, ∀ cid, p.2 = .Infeasible cid → InfPred :=
      fun p hp => hit_inf p (List.mem_cons_of_mem _ hp)
    unfold instance.upgrade_determined_outcomes_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases outc with
    | Determined => exact absurd rfl (hit_nodet (rid, .Determined) List.mem_cons_self)
    | Promoted oh_id =>
      dsimp only at hok
      simp only [reifiedPromotion_clone_promoted, collections.OrderedMap.insert, constraintID_raw_id,
        bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Promoted oh_id) acc.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff acc.sorted rid (.Promoted oh_id) p).mp hp
      exact ih acc1 htl_nd htl_inf
        (fun p hp cid h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact hacc_inf p h' cid h)
        (fun p hp h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact hacc_det p h' h) hok
    | Infeasible cid0 =>
      dsimp only at hok
      simp only [reifiedPromotion_clone_infeasible, collections.OrderedMap.insert,
        constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Infeasible cid0) acc.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff acc.sorted rid (.Infeasible cid0) p).mp hp
      exact ih acc1 htl_nd htl_inf
        (fun p hp cid h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · exact hit_inf (rid, .Infeasible cid0) List.mem_cons_self cid0 rfl
          · exact hacc_inf p h' cid h)
        (fun p hp h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact hacc_det p h' h) hok
    | Rejected err =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨pair, hpair, hok⟩
      rcases pair with ⟨it2, upg⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok hpair with ⟨upg1, hcl, hpair⟩
      have hp := ok_eq_ok_iff.mp hpair
      rcases Prod.mk.inj hp with ⟨hit2, hupg⟩
      rw [← hit2, ← hupg] at hok
      have hupg_rej : ∃ e', upg1 = .Rejected e' := by
        unfold promotion.ReifiedPromotion.Insts.CoreCloneClone.clone at hcl
        rcases bind_eq_ok hcl with ⟨e', _, hcl⟩
        exact ⟨e', (ok_eq_ok_iff.mp hcl).symm⟩
      rcases hupg_rej with ⟨e', rfl⟩
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.ConstraintID _ :=
        ⟨(mapInsertList rid (.Rejected e') acc.entries).2, _⟩
      have hm := fun p hp => (mapInsertList_mem_iff acc.sorted rid (.Rejected e') p).mp hp
      exact ih acc1 htl_nd htl_inf
        (fun p hp cid h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact hacc_inf p h' cid h)
        (fun p hp h => by
          rcases hm p hp with rfl | ⟨h', _⟩
          · cases h
          · exact hacc_det p h' h) hok
    | LeftRegular =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨pair, hpair, hok⟩
      rcases pair with ⟨it2, upg⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.get at hpair
      simp only [constraintID_raw_id, bind_ok] at hpair
      cases hlu : mapLookup rid request.entries with
      | none =>
        rw [hlu] at hpair
        have hp := ok_eq_ok_iff.mp hpair
        rcases Prod.mk.inj hp with ⟨hit2, hupg⟩
        rw [← hit2, ← hupg] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set acc1 : collections.OrderedMap id.ConstraintID _ :=
          ⟨(mapInsertList rid .LeftRegular acc.entries).2, _⟩
        have hm := fun p hp => (mapInsertList_mem_iff acc.sorted rid .LeftRegular p).mp hp
        exact ih acc1 htl_nd htl_inf
          (fun p hp cid h => by
            rcases hm p hp with rfl | ⟨h', _⟩
            · cases h
            · exact hacc_inf p h' cid h)
          (fun p hp h => by
            rcases hm p hp with rfl | ⟨h', _⟩
            · cases h
            · exact hacc_det p h' h) hok
      | some mems =>
        rw [hlu] at hpair
        dsimp only at hpair
        rcases bind_eq_ok hpair with ⟨b_det, hb_det, hpair⟩
        cases b_det with
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte, bind_ok] at hpair
          have hp := ok_eq_ok_iff.mp hpair
          rcases Prod.mk.inj hp with ⟨hit2, hupg⟩
          rw [← hit2, ← hupg] at hok
          unfold collections.OrderedMap.insert at hok
          simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set acc1 : collections.OrderedMap id.ConstraintID _ :=
            ⟨(mapInsertList rid .LeftRegular acc.entries).2, _⟩
          have hm := fun p hp => (mapInsertList_mem_iff acc.sorted rid .LeftRegular p).mp hp
          exact ih acc1 htl_nd htl_inf
            (fun p hp cid h => by
              rcases hm p hp with rfl | ⟨h', _⟩
              · cases h
              · exact hacc_inf p h' cid h)
            (fun p hp h => by
              rcases hm p hp with rfl | ⟨h', _⟩
              · cases h
              · exact hacc_det p h' h) hok
        | true =>
          simp only [↓reduceIte, bind_ok] at hpair
          have hp := ok_eq_ok_iff.mp hpair
          rcases Prod.mk.inj hp with ⟨hit2, hupg⟩
          rw [← hit2, ← hupg] at hok
          unfold collections.OrderedMap.insert at hok
          simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          unfold promotion.is_one_hot_determined collections.OrderedSet.iter at hb_det
          rw [bind_ok] at hb_det
          have hall_fixed := is_one_hot_determined_loop_true inst_after mems.entries hb_det
          have hmems_mem : (rid, mems) ∈ request.entries :=
            (mapLookup_eq_some_iff request.sorted rid mems).mp hlu
          set acc1 : collections.OrderedMap id.ConstraintID _ :=
            ⟨(mapInsertList rid .Determined acc.entries).2, _⟩
          have hm := fun p hp => (mapInsertList_mem_iff acc.sorted rid .Determined p).mp hp
          exact ih acc1 htl_nd htl_inf
            (fun p hp cid h => by
              rcases hm p hp with rfl | ⟨h', _⟩
              · cases h
              · exact hacc_inf p h' cid h)
            (fun p hp h members hmem_req => by
              rcases hm p hp with rfl | ⟨h', _⟩
              · have heq : members = mems := orderedMap_val_eq request hmem_req hmems_mem
                subst heq; exact hall_fixed
              · exact hacc_det p h' h members hmem_req) hok

/-! ## Main End-to-End Theorems (a) and (c) -/

private def ReifyOneHotEndToEndSpec (inst : instance.Instance ℚ)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    (res : core.result.Result
      (instance.Instance ℚ × collections.OrderedMap id.ConstraintID
        (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok (inst_after, report) =>
    inst_after.sense = inst.sense ∧
    (∀ x, FullFeasible inst_after x ↔ FullFeasible inst x) ∧
    (∀ x, FullFeasible inst x → ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
    (∀ p ∈ report.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ report.entries, p.2 = .Determined →
      ∀ members, (p.1, members) ∈ request.entries →
        ∀ v ∈ members.entries, ∃ val, (v, val) ∈ inst_after.fixed_values.entries)

private theorem reify_and_promote_one_hot_internal
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    {res : core.result.Result
      (instance.Instance ℚ × collections.OrderedMap id.ConstraintID
        (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.Instance.reify_and_promote_one_hot ratScalar inst request exactTol = ok res) :
    ReifyOneHotEndToEndSpec inst request res := by
  unfold instance.Instance.reify_and_promote_one_hot at hok
  rcases bind_eq_ok hok with ⟨rplan, hrplan, hok⟩
  have hplan := plan_reify_one_hot_view_internal
    (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar) inst inst
    (instance_view_consistent inst) hwf request hrplan
  cases rplan with
  | Err inf =>
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact hplan
  | Ok plan =>
    rcases hplan with ⟨hplan_inf, hplan_nodet, hpromos_val, _, hpromos_oh_pw, hpromos_lo, hderived⟩
    rcases bind_eq_ok hok with ⟨guarded, _, hok⟩
    rcases bind_eq_ok hok with ⟨ctriple, hcommit, hok⟩
    rcases ctriple with ⟨next_cons, next_ohs, next_nid⟩
    simp only [uncurry_apply_pair] at hok
    have hderef : (alloc.vec.Vec.deref plan.promotions).val = plan.promotions.val := by
      simp [alloc.vec.Vec.deref]
    have ⟨hnext_cons_lt, hmid_feas⟩ := commit_one_hot_promotions_spec hwf
      (alloc.vec.Vec.deref plan.promotions)
      (by simpa [hderef] using hpromos_val)
      (by simpa [hderef] using hpromos_oh_pw)
      (by simpa [hderef] using hpromos_lo) hcommit
    set inst_mid : instance.Instance ℚ :=
      { inst with
        constraints := next_cons,
        one_hot_constraints := next_ohs,
        next_constraint_id := next_nid }
    unfold collections.OrderedMap.is_empty at hok
    rw [bind_ok] at hok
    by_cases hemp : plan.derived_fixes.entries.isEmpty = true
    · simp only [hemp, ↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨report, hrep, hok⟩
      have hr := ok_eq_ok_iff.mp hok; subst hr
      unfold instance.upgrade_determined_outcomes collections.OrderedMap.new
        collections.OrderedMap.iter at hrep
      simp only [bind_ok] at hrep
      have ⟨hrep_inf, hrep_det⟩ := upgrade_determined_outcomes_loop_spec'
        (∀ x, ¬ FullFeasible inst x) inst_mid request plan.outcomes.entries
        ⟨[], List.Pairwise.nil⟩ hplan_nodet hplan_inf
        (fun _ h => by cases h) (fun _ h => by cases h) hrep
      exact ⟨rfl, hmid_feas, fun _ _ => rfl, hrep_inf, hrep_det⟩
    · simp only [hemp, Bool.false_eq_true, ↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨rapply, hrapply, hok⟩
      have hderived_mid : ∀ p ∈ plan.derived_fixes.entries,
          (∃ dv, (p.1, dv) ∈ inst_mid.decision_variables.entries) ∧
          ∀ x, FullFeasible inst_mid x → x p.1 = p.2 :=
        fun p hp => ⟨(hderived p hp).1, fun x hfm => (hderived p hp).2 x ((hmid_feas x).mp hfm)⟩
      have happly := apply_derived_fixes_spec inst_mid plan.derived_fixes guarded
        hderived_mid hnext_cons_lt hrapply
      cases rapply with
      | Err err =>
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        cases err with
        | Operational _ => trivial
        | Infeasible _ => exact fun x hf => happly x ((hmid_feas x).mpr hf)
      | Ok inst_after =>
        rcases happly with ⟨hsense, hafter_feas, hafter_obj, _, _⟩
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨report, hrep, hok⟩
        have hr := ok_eq_ok_iff.mp hok; subst hr
        unfold instance.upgrade_determined_outcomes collections.OrderedMap.new
          collections.OrderedMap.iter at hrep
        simp only [bind_ok] at hrep
        have ⟨hrep_inf, hrep_det⟩ := upgrade_determined_outcomes_loop_spec'
          (∀ x, ¬ FullFeasible inst x) inst_after request plan.outcomes.entries
          ⟨[], List.Pairwise.nil⟩ hplan_nodet hplan_inf
          (fun _ h => by cases h) (fun _ h => by cases h) hrep
        exact ⟨hsense, fun x => (hafter_feas x).trans (hmid_feas x),
          fun x hf => hafter_obj x ((hmid_feas x).mpr hf), hrep_inf, hrep_det⟩

/-- Theorem (a): Observable feasibility, objective, `populateState` round-trip,
and `Determined` postcondition for `Instance::reify_and_promote_one_hot`
(delegated to by `Spec.Theorems.reify_promote_one_hot_observable_sound`). -/
theorem reify_promote_one_hot_observable_sound
    {inst inst_after : instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    {report : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    (hok : instance.Instance.reify_and_promote_one_hot ratScalar inst request exactTol =
      ok (.Ok (inst_after, report))) :
    inst_after.sense = inst.sense ∧
    (∀ x, FullFeasible inst_after x ↔ FullFeasible inst x) ∧
    (∀ x, FullFeasible inst x → ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
    (∀ raw, ActiveFeasible inst_after raw →
      FullFeasible inst (populateState inst_after raw) ∧
      ObjectiveValue inst (populateState inst_after raw) = EvalObjective inst_after raw) ∧
    (∀ x, FullFeasible inst x →
      ActiveFeasible inst_after x ∧
      EvalObjective inst_after x = ObjectiveValue inst x ∧
      populateState inst_after x = x) ∧
    (∀ p ∈ report.entries, p.2 = .Determined →
      ∀ members, (p.1, members) ∈ request.entries →
        ∀ v ∈ members.entries, ∃ val, (v, val) ∈ inst_after.fixed_values.entries) := by
  rcases reify_and_promote_one_hot_internal hwf request hok with
    ⟨hsense, hfeas, hobj, _, hdet⟩
  refine ⟨hsense, hfeas, hobj, ?_, ?_, hdet⟩
  · intro raw hact
    have hf_src : FullFeasible inst (populateState inst_after raw) := (hfeas _).mp hact
    exact ⟨hf_src, (hobj _ hf_src).symm⟩
  · intro x hf
    have hfa : FullFeasible inst_after x := (hfeas x).mpr hf
    have hpop : populateState inst_after x = x :=
      populateState_eq_self_of_fixed inst_after x hfa.2.1 hfa.2.2.1
    refine ⟨by simpa [ActiveFeasible, hpop] using hfa, ?_, hpop⟩
    simp only [EvalObjective, hpop]
    exact hobj x hf

/-- Theorem (c): Honesty of typed `Infeasible` for `Instance::reify_and_promote_one_hot`
— both per-request `ReifiedPromotion.Infeasible` and outer `ReifyBatchError.Infeasible`
imply the input instance `inst` has no feasible assignment
(delegated to by `Spec.Theorems.reify_promote_one_hot_infeasible_honest`). -/
theorem reify_promote_one_hot_infeasible_honest
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID)) :
    (∀ inst_after report row_id cid,
      instance.Instance.reify_and_promote_one_hot ratScalar inst request exactTol =
        ok (.Ok (inst_after, report)) →
      (row_id, .Infeasible cid) ∈ report.entries →
      (∀ x, ¬ FullFeasible inst x) ∧ (∀ raw, ¬ ActiveFeasible inst raw)) ∧
    (∀ inf,
      instance.Instance.reify_and_promote_one_hot ratScalar inst request exactTol =
        ok (.Err (.Infeasible inf)) →
      (∀ x, ¬ FullFeasible inst x) ∧ (∀ raw, ¬ ActiveFeasible inst raw)) := by
  constructor
  · intro inst_after report row_id cid hok hmem
    rcases reify_and_promote_one_hot_internal hwf request hok with ⟨_, _, _, hinf, _⟩
    have hnf := hinf (row_id, .Infeasible cid) hmem cid rfl
    exact ⟨hnf, not_activeFeasible_of_not_fullFeasible hnf⟩
  · intro inf hok
    have hnf := reify_and_promote_one_hot_internal hwf request hok
    exact ⟨hnf, not_activeFeasible_of_not_fullFeasible hnf⟩

end OmmxCore.Proofs
