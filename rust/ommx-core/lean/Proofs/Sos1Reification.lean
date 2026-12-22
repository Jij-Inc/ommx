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
import Proofs.OneHotReification
import Proofs.Sos1Plan

/-!
# AI-Maintained Proofs for End-to-End SOS1 Big-M Reification & Promotion

Proves exact-rational soundness of `Instance::reify_and_promote_sos1_big_m`:
1. `commit_sos1_promotions_spec`: tightened variable bounds, relaxed constraints,
   inserted `Sos1Constraint`s, and added `NonzeroIndicator` fresh-selector
   dependencies preserve feasibility via exact reduction (`FullFeasible mid y →
   FullFeasible inst y`) and canonical fresh-selector relaxation (`FullFeasible
   inst x → FullFeasible mid (canon x)`), with zero `0 ∈ [l_i, u_i]` assumption.
2. `reify_promote_sos1_observable_sound` (Theorem (a)) and
   `reify_promote_sos1_infeasible_honest` (Theorem (c)).
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result
open OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-! ## `commit_sos1_promotions` helper lemmas -/

private theorem evalLinear_congr (f : linear.Linear ℚ) {x y : Assignment}
    (h : ∀ p ∈ f.terms.entries, x p.1 = y p.1) :
    evalLinear f x = evalLinear f y := by
  unfold evalLinear
  congr 1
  exact congrArg List.sum (List.map_congr_left fun p hp => by rw [h p hp])

private theorem apply_tightened_bounds_loop_spec
    (l : List (id.VariableID × bound.Bound ℚ))
    (hl_sorted : l.Pairwise (fun a b => a.1.val < b.1.val))
    (acc out : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hok : instance.apply_tightened_bounds_loop ratScalar l acc = ok out) :
    ∀ v, mapLookup v out.entries =
      (mapLookup v acc.entries).map (fun dv =>
        { dv with bound := (mapLookup v l).getD dv.bound }) := by
  induction l generalizing acc with
  | nil =>
    unfold instance.apply_tightened_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    intro v; cases mapLookup v acc.entries <;> rfl
  | cons p rest ih =>
    rcases p with ⟨var_id, interval⟩
    rcases List.pairwise_cons.mp hl_sorted with ⟨hhd, htl⟩
    unfold instance.apply_tightened_bounds_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rem, hrem, hok⟩
    rcases rem with ⟨o1, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.remove at hrem
    simp only [variableID_raw_id, bind_ok] at hrem
    have hrem_p := Prod.mk.inj (ok_eq_ok_iff.mp hrem)
    have hacc1_eq : acc1.entries = (mapRemoveList var_id acc.entries).2 :=
      congrArg (·.entries) hrem_p.2.symm
    have hacc1_lu : ∀ v, mapLookup v acc1.entries =
        if v = var_id then none else mapLookup v acc.entries := by
      intro v
      by_cases hv : v = var_id
      · subst hv; rw [if_pos rfl]
        exact (mapLookup_eq_none_iff acc1.sorted v).mpr (fun dv hdv => by
          rw [hacc1_eq] at hdv
          exact ((mapRemoveList_mem_iff acc.sorted v (v, dv)).mp hdv).2 rfl)
      · rw [if_neg hv]
        cases h1 : mapLookup v acc1.entries with
        | some dv =>
          have hm := (mapLookup_eq_some_iff acc1.sorted v dv).mp h1
          rw [hacc1_eq] at hm
          exact ((mapLookup_eq_some_iff acc.sorted v dv).mpr
            ((mapRemoveList_mem_iff acc.sorted var_id (v, dv)).mp hm).1).symm
        | none =>
          cases h2 : mapLookup v acc.entries with
          | none => rfl
          | some dv =>
            have hm := (mapLookup_eq_some_iff acc.sorted v dv).mp h2
            have hm1 : (v, dv) ∈ acc1.entries := by
              rw [hacc1_eq]; exact (mapRemoveList_mem_iff acc.sorted var_id (v, dv)).mpr ⟨hm, hv⟩
            rw [(mapLookup_eq_some_iff acc1.sorted v dv).mpr hm1] at h1; cases h1
    have hrest_none : mapLookup var_id rest = none :=
      (mapLookup_eq_none_iff htl var_id).mpr (fun b hb => Nat.lt_irrefl _ (hhd (var_id, b) hb))
    have hlu_cons : ∀ v, mapLookup v ((var_id, interval) :: rest) =
        if v = var_id then some interval else mapLookup v rest := by
      intro v
      simp only [mapLookup]
      by_cases hv : v = var_id
      · subst hv; simp
      · have hne : var_id ≠ v := Ne.symm hv
        simp only [hv, hne, ↓reduceIte]
        by_cases hlt : v.val < var_id.val
        · simp only [hlt, ↓reduceIte]
          exact ((mapLookup_eq_none_iff htl v).mpr (fun b hb =>
            Nat.lt_irrefl _ (Nat.lt_trans hlt (hhd (v, b) hb)))).symm
        · simp only [hlt, ↓reduceIte]
    cases o1 with
    | none =>
      have hvar_none : mapLookup var_id acc.entries = none := by
        cases h2 : mapLookup var_id acc.entries with
        | none => rfl
        | some dv =>
          have hfst := (mapRemoveList_fst_iff acc.sorted var_id dv).mpr
            ((mapLookup_eq_some_iff acc.sorted var_id dv).mp h2)
          rw [hrem_p.1] at hfst; cases hfst
      have hrec := ih htl acc1 hok
      intro v
      rw [hrec v, hacc1_lu v, hlu_cons v]
      by_cases hv : v = var_id
      · subst hv; simp [hvar_none]
      · simp [hv]
    | some dv =>
      have hvar_some : mapLookup var_id acc.entries = some dv :=
        (mapLookup_eq_some_iff acc.sorted var_id dv).mpr
          ((mapRemoveList_fst_iff acc.sorted var_id dv).mp hrem_p.1)
      dsimp only at hok
      rw [bound_clone_rat_eq, bind_ok] at hok
      unfold decision_variable.DecisionVariable.with_bound at hok
      simp only [bind_ok] at hok
      rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
      rcases ins with ⟨_, acc2⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hins
      simp only [variableID_raw_id, bind_ok] at hins
      have hacc2_eq : acc2.entries =
          (mapInsertList var_id { dv with bound := interval } acc1.entries).2 :=
        congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
      have hacc2_lu : ∀ v, mapLookup v acc2.entries =
          if v = var_id then some { dv with bound := interval } else mapLookup v acc.entries := by
        intro v
        by_cases hv : v = var_id
        · subst hv
          rw [if_pos rfl]
          exact (mapLookup_eq_some_iff acc2.sorted v _).mpr
            (by rw [hacc2_eq]; exact (mapInsertList_mem_iff acc1.sorted v _ _).mpr (Or.inl rfl))
        · rw [if_neg hv]
          cases hlu_old : mapLookup v acc.entries with
          | some dv0 =>
            have hmem1 : (v, dv0) ∈ acc1.entries :=
              (mapLookup_eq_some_iff acc1.sorted v dv0).mp (by rw [hacc1_lu v, if_neg hv, hlu_old])
            exact (mapLookup_eq_some_iff acc2.sorted v dv0).mpr
              (by rw [hacc2_eq]; exact (mapInsertList_mem_iff acc1.sorted var_id _ _).mpr (Or.inr ⟨hmem1, hv⟩))
          | none =>
            cases hlu2 : mapLookup v acc2.entries with
            | none => rfl
            | some dv2 =>
              exfalso
              have hmem2 := (mapLookup_eq_some_iff acc2.sorted v dv2).mp hlu2
              rw [hacc2_eq] at hmem2
              rcases (mapInsertList_mem_iff acc1.sorted var_id _ _).mp hmem2 with heq | ⟨hmem1, _⟩
              · exact hv (Prod.mk.inj heq).1
              · have := (mapLookup_eq_some_iff acc1.sorted v dv2).mpr hmem1
                rw [hacc1_lu v, if_neg hv, hlu_old] at this; cases this
      have hrec := ih htl acc2 hok
      intro v
      rw [hrec v, hacc2_lu v, hlu_cons v]
      by_cases hv : v = var_id
      · subst hv; simp [hvar_some, hrest_none]
      · simp [hv]

private theorem remove_constraint_set_loop_spec
    (l : List id.ConstraintID)
    (acc out : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (hok : instance.remove_constraint_set_loop l acc = ok out) :
    ∀ p, p ∈ out.entries ↔ p ∈ acc.entries ∧ p.1 ∉ l := by
  induction l generalizing acc with
  | nil =>
    unfold instance.remove_constraint_set_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    intro p; simp
  | cons cid rest ih =>
    unfold instance.remove_constraint_set_loop collections.SetIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rem, hrem, hok⟩
    rcases rem with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.remove at hrem
    simp only [constraintID_raw_id, bind_ok] at hrem
    have hacc1_eq : acc1.entries = (mapRemoveList cid acc.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hrem)).2.symm
    have hrec := ih acc1 hok
    intro p
    rw [hrec p, hacc1_eq, mapRemoveList_mem_iff acc.sorted cid p, List.mem_cons]
    tauto

private theorem insert_fresh_selector_deps_loop_spec'
    (l : List (id.VariableID × id.VariableID))
    (hl_inj : ∀ p ∈ l, ∀ q ∈ l, p.2 = q.2 → p.1 = q.1)
    (acc out : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (hacc_agree : ∀ p ∈ l, ∀ d, (p.2, d) ∈ acc.entries → d = .NonzeroIndicator p.1)
    (hok : instance.insert_fresh_selector_deps_loop l acc = ok out) :
    ∀ p, p ∈ out.entries ↔ p ∈ acc.entries ∨ ∃ m, (m, p.1) ∈ l ∧ p.2 = .NonzeroIndicator m := by
  induction l generalizing acc with
  | nil =>
    unfold instance.insert_fresh_selector_deps_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    intro p; simp
  | cons hd rest ih =>
    rcases hd with ⟨member, selector⟩
    unfold instance.insert_fresh_selector_deps_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins
    simp only [variableID_raw_id, bind_ok] at hins
    have hacc1_eq : acc1.entries = (mapInsertList selector (.NonzeroIndicator member) acc.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
    have hacc1_mem : ∀ p, p ∈ acc1.entries ↔
        p = (selector, .NonzeroIndicator member) ∨ p ∈ acc.entries := by
      intro p; rw [hacc1_eq, mapInsertList_mem_iff acc.sorted selector (.NonzeroIndicator member) p]
      constructor
      · rintro (h | ⟨h, _⟩); exact Or.inl h; exact Or.inr h
      · rintro (h | h)
        · exact Or.inl h
        · by_cases hps : p.1 = selector
          · left
            have hd := hacc_agree (member, selector) List.mem_cons_self p.2 (by rw [← hps]; exact h)
            exact Prod.ext hps hd
          · exact Or.inr ⟨h, hps⟩
    have hrest_inj : ∀ p ∈ rest, ∀ q ∈ rest, p.2 = q.2 → p.1 = q.1 :=
      fun p hp q hq => hl_inj p (List.mem_cons_of_mem _ hp) q (List.mem_cons_of_mem _ hq)
    have hacc1_agree : ∀ p ∈ rest, ∀ d, (p.2, d) ∈ acc1.entries → d = .NonzeroIndicator p.1 := by
      intro p hp d hd
      rcases (hacc1_mem (p.2, d)).mp hd with heq | hold
      · rcases Prod.mk.inj heq with ⟨hp2, rfl⟩
        have hm := hl_inj p (List.mem_cons_of_mem _ hp) (member, selector) List.mem_cons_self hp2
        rw [hm]
      · exact hacc_agree p (List.mem_cons_of_mem _ hp) d hold
    have hrec := ih hrest_inj acc1 hacc1_agree hok
    intro p
    rw [hrec p, hacc1_mem p]
    constructor
    · rintro ((rfl | ha) | ⟨m, hm, hd⟩)
      · exact Or.inr ⟨member, List.mem_cons_self, rfl⟩
      · exact Or.inl ha
      · exact Or.inr ⟨m, List.mem_cons_of_mem _ hm, hd⟩
    · rintro (ha | ⟨m, hm, hd⟩)
      · exact Or.inl (Or.inr ha)
      · rcases List.mem_cons.mp hm with heq | hm'
        · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩; exact Or.inl (Or.inl (Prod.ext rfl hd))
        · exact Or.inr ⟨m, hm', hd⟩

private theorem commit_sos1_promotions_loop_spec
    (inst : instance.Instance ℚ)
    (promotions : Slice (sos1_promotion.PlannedSos1BigM ℚ))
    (hpromos_val : ∀ pl ∈ promotions.val, ValidPlannedSos1 inst (FullFeasible inst) pl)
    (hpromos_disj : ∀ pl1 ∈ promotions.val, ∀ pl2 ∈ promotions.val,
      pl1.source_constraint_id ≠ pl2.source_constraint_id →
      ∀ r ∈ pl1.relaxed_constraint_ids.entries, r ∉ pl2.relaxed_constraint_ids.entries)
    (hpromos_src_pw : promotions.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val))
    (hpromos_id_pw : promotions.val.Pairwise (fun a b => a.sos1_constraint_id.val < b.sos1_constraint_id.val))
    (cons cons_out : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (sos1s sos1s_out : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (deps deps_out : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (nid nid_out : Option Std.U64)
    (i : Usize) (hi : i.val ≤ promotions.val.length)
    (hcons_lt : ∀ w, nid = some w → ∀ p ∈ cons.entries, p.1.val < w.val)
    (hsos_disj : ∀ j (hj : j < promotions.val.length), i.val ≤ j →
      ∀ s, (promotions.val[j].sos1_constraint_id, s) ∉ sos1s.entries)
    (hdeps_disj : ∀ j (hj : j < promotions.val.length), i.val ≤ j →
      ∀ f ∈ promotions.val[j].fresh_selectors.entries, ∀ d, (f.2, d) ∉ deps.entries)
    (hok : instance.commit_sos1_promotions_loop cons sos1s deps nid promotions i =
      ok (cons_out, sos1s_out, deps_out, nid_out)) :
    (∀ w, nid_out = some w → ∀ p ∈ cons_out.entries, p.1.val < w.val) ∧
    (∀ p, p ∈ cons_out.entries ↔ p ∈ cons.entries ∧
      ∀ j (hj : j < promotions.val.length), i.val ≤ j →
        p.1 ∉ promotions.val[j].relaxed_constraint_ids.entries) ∧
    (∀ p, p ∈ sos1s_out.entries ↔ p ∈ sos1s.entries ∨
      ∃ (j : Nat) (hj : j < promotions.val.length), i.val ≤ j ∧
        p = (promotions.val[j].sos1_constraint_id, promotions.val[j].sos1_constraint)) ∧
    (∀ p, p ∈ deps_out.entries ↔ p ∈ deps.entries ∨
      ∃ (j : Nat) (hj : j < promotions.val.length), i.val ≤ j ∧
        ∃ m, (m, p.1) ∈ promotions.val[j].fresh_selectors.entries ∧
          p.2 = .NonzeroIndicator m) := by
  unfold instance.commit_sos1_promotions_loop at hok
  by_cases hlt : i.val < promotions.val.length
  · have hlt_u : i < Slice.len promotions := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u] at hok
    rcases bind_eq_ok hok with ⟨planned, hidx, hok⟩
    set pl := promotions.val[i.val]'hlt with hpl_def
    have hpl_eq : planned = pl := by
      rw [slice_index_eq_ok promotions i hlt] at hidx
      exact (ok_eq_ok_iff.mp hidx).symm
    subst planned
    have hpl_mem : pl ∈ promotions.val := List.getElem_mem hlt
    have hpl_val := hpromos_val pl hpl_mem
    rcases bind_eq_ok hok with ⟨cons1, hcons1, hok⟩
    unfold instance.remove_constraint_set collections.OrderedSet.iter at hcons1
    simp only [bind_ok] at hcons1
    have hcons1_mem := remove_constraint_set_loop_spec pl.relaxed_constraint_ids.entries
      cons cons1 hcons1
    unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
      collections.OrderedSet.Insts.CoreCloneClone.clone at hok
    simp only [bind_ok] at hok
    rcases bind_eq_ok hok with ⟨ins_s, hins_s, hok⟩
    rcases ins_s with ⟨_, sos1s1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins_s
    simp only [sos1ConstraintID_raw_id, bind_ok] at hins_s
    have hsos1_eq : sos1s1.entries =
        (mapInsertList pl.sos1_constraint_id pl.sos1_constraint sos1s.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins_s)).2.symm
    have hsos1_mem : ∀ p, p ∈ sos1s1.entries ↔
        p = (pl.sos1_constraint_id, pl.sos1_constraint) ∨ p ∈ sos1s.entries := by
      intro p
      rw [hsos1_eq, mapInsertList_mem_iff sos1s.sorted pl.sos1_constraint_id pl.sos1_constraint p]
      constructor
      · rintro (h | ⟨h, _⟩); exact Or.inl h; exact Or.inr h
      · rintro (h | h)
        · exact Or.inl h
        · refine Or.inr ⟨h, fun heq => hsos_disj i.val hlt (le_refl _) p.2 (by rw [← hpl_def, ← heq]; exact h)⟩
    rcases bind_eq_ok hok with ⟨deps1, hdeps1, hok⟩
    unfold instance.insert_fresh_selector_deps collections.OrderedMap.iter at hdeps1
    simp only [bind_ok] at hdeps1
    have hpl_fr_inj : ∀ p ∈ pl.fresh_selectors.entries, ∀ q ∈ pl.fresh_selectors.entries,
        p.2 = q.2 → p.1 = q.1 :=
      fun p hp q hq heq => ((hpl_val.2.2.2.2.1 p hp).2.2.1 q hq heq.symm).symm
    have hdeps1_mem := insert_fresh_selector_deps_loop_spec' pl.fresh_selectors.entries
      hpl_fr_inj deps deps1
      (fun f hf d hd => False.elim (hdeps_disj i.val hlt (le_refl _) f hf d hd)) hdeps1
    rcases bind_eq_ok hok with ⟨nid1, hnid1, hok⟩
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    have hcons1_lt : ∀ w, nid1 = some w → ∀ p ∈ cons1.entries, p.1.val < w.val := by
      intro w hw p hp
      rcases step_next_id_mono hnid1 w hw with ⟨v, hv, hvw⟩
      exact Nat.lt_trans (hcons_lt v hv p ((hcons1_mem p).mp hp).1) hvw
    have hsos1_disj : ∀ j (hj : j < promotions.val.length), i1.val ≤ j →
        ∀ s, (promotions.val[j].sos1_constraint_id, s) ∉ sos1s1.entries := by
      intro j hj hij s hs
      rcases (hsos1_mem _).mp hs with heq | hold
      · have hij_lt : i.val < j := by omega
        have hlt_id : pl.sos1_constraint_id.val < promotions.val[j].sos1_constraint_id.val :=
          List.pairwise_iff_getElem.mp hpromos_id_pw i.val j hlt hj hij_lt
        have heq_id := (Prod.mk.inj heq).1
        rw [heq_id] at hlt_id
        exact Nat.lt_irrefl _ hlt_id
      · exact hsos_disj j hj (by omega) s hold
    have hdeps1_disj : ∀ j (hj : j < promotions.val.length), i1.val ≤ j →
        ∀ f ∈ promotions.val[j].fresh_selectors.entries, ∀ d, (f.2, d) ∉ deps1.entries := by
      intro j hj hij f hf d hd
      rcases (hdeps1_mem _).mp hd with hold | ⟨m, hm, _⟩
      · exact hdeps_disj j hj (by omega) f hf d hold
      · have hij_lt : i.val < j := by omega
        have hsrc_lt : pl.source_constraint_id.val < promotions.val[j].source_constraint_id.val :=
          List.pairwise_iff_getElem.mp hpromos_src_pw i.val j hlt hj hij_lt
        have hsrc_ne : pl.source_constraint_id ≠ promotions.val[j].source_constraint_id := by
          intro heq; rw [heq] at hsrc_lt; exact Nat.lt_irrefl _ hsrc_lt
        have hplj_val := hpromos_val promotions.val[j] (List.getElem_mem hj)
        have hdisj_ij := hpromos_disj pl hpl_mem promotions.val[j] (List.getElem_mem hj) hsrc_ne
        exact (fresh_selector_disjoint_of_disjoint_relaxed hpl_val hplj_val hdisj_ij hm).1 f.1 hf
    rcases commit_sos1_promotions_loop_spec inst promotions hpromos_val hpromos_disj
      hpromos_src_pw hpromos_id_pw cons1 cons_out sos1s1 sos1s_out deps1 deps_out nid1 nid_out
      i1 (by omega) hcons1_lt hsos1_disj hdeps1_disj hok with
      ⟨hout_lt, hout_cons, hout_sos1, hout_deps⟩
    refine ⟨hout_lt, fun p => ?_, fun p => ?_, fun p => ?_⟩
    · rw [hout_cons p, hcons1_mem p]
      constructor
      · rintro ⟨⟨hpc, hp_i⟩, hp_rest⟩
        refine ⟨hpc, fun j hj hij => ?_⟩
        by_cases hji : j = i.val
        · subst hji; exact hp_i
        · exact hp_rest j hj (by omega)
      · rintro ⟨hpc, hall⟩
        refine ⟨⟨hpc, hall i.val hlt (le_refl _)⟩, fun j hj hij => hall j hj (by omega)⟩
    · rw [hout_sos1 p, hsos1_mem p]
      constructor
      · rintro ((rfl | hs) | ⟨j, hj, hij, hpeq⟩)
        · exact Or.inr ⟨i.val, hlt, le_refl _, rfl⟩
        · exact Or.inl hs
        · exact Or.inr ⟨j, hj, by omega, hpeq⟩
      · rintro (hs | ⟨j, hj, hij, hpeq⟩)
        · exact Or.inl (Or.inr hs)
        · by_cases hji : j = i.val
          · subst hji; exact Or.inl (Or.inl hpeq)
          · exact Or.inr ⟨j, hj, by omega, hpeq⟩
    · rw [hout_deps p, hdeps1_mem p]
      constructor
      · rintro ((hd | ⟨m, hm, hdep⟩) | ⟨j, hj, hij, m, hm, hdep⟩)
        · exact Or.inl hd
        · exact Or.inr ⟨i.val, hlt, le_refl _, m, hm, hdep⟩
        · exact Or.inr ⟨j, hj, by omega, m, hm, hdep⟩
      · rintro (hd | ⟨j, hj, hij, m, hm, hdep⟩)
        · exact Or.inl (Or.inl hd)
        · by_cases hji : j = i.val
          · subst hji; exact Or.inl (Or.inr ⟨m, hm, hdep⟩)
          · exact Or.inr ⟨j, hj, by omega, m, hm, hdep⟩
  · have hnot : ¬ (i < Slice.len promotions) := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have hp := ok_eq_ok_iff.mp hok
    rcases Prod.mk.inj hp with ⟨rfl, h2⟩
    rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
    rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
    exact ⟨hcons_lt,
      fun p => ⟨fun h => ⟨h, fun j hj hij => by omega⟩, fun h => h.1⟩,
      fun p => ⟨fun h => Or.inl h, fun h => h.elim id (fun ⟨j, hj, hij, _⟩ => by omega)⟩,
      fun p => ⟨fun h => Or.inl h, fun h => h.elim id (fun ⟨j, hj, hij, _⟩ => by omega)⟩⟩
termination_by promotions.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

/-- Canonical fresh-selector assignment for `inst_mid`: evaluates every dependency
in `inst_mid.dependencies` on `x` and leaves all other variables equal to `x`. -/
private def canonAssign (mid : instance.Instance ℚ) (x : Assignment) : Assignment :=
  fun v =>
    match mapLookup v mid.dependencies.entries with
    | some dep => evalDep dep x
    | none => x v

private theorem commit_sos1_promotions_spec
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    {plan : sos1_promotion.Sos1ReificationPlan ℚ}
    (hplan : Sos1PlanInternalSpec inst (FullFeasible inst) (.Ok plan))
    {next_vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)}
    {next_cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {next_sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint}
    {next_deps : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    {next_nid : Option Std.U64}
    (hcom : instance.commit_sos1_promotions ratScalar inst.decision_variables inst.constraints
      inst.sos1_constraints inst.dependencies inst.next_constraint_id plan.tightened_bounds
      (alloc.vec.Vec.deref plan.promotions) =
      ok (next_vars, next_cons, next_sos1s, next_deps, next_nid)) :
    let mid : instance.Instance ℚ :=
      { inst with
        decision_variables := next_vars,
        dependencies := next_deps,
        constraints := next_cons,
        sos1_constraints := next_sos1s,
        next_constraint_id := next_nid }
    (∀ w, mid.next_constraint_id = some w → ∀ p ∈ mid.constraints.entries, p.1.val < w.val) ∧
    (∀ p ∈ mid.dependencies.entries,
      ∃ m, p.2 = .NonzeroIndicator m ∧
        ∃ dv_m, (m, dv_m) ∈ inst.decision_variables.entries ∧ dv_m.kind ≠ .Binary) ∧
    (∀ pl ∈ plan.promotions.val, ∀ f ∈ pl.fresh_selectors.entries,
      (f.2, .NonzeroIndicator f.1) ∈ mid.dependencies.entries) ∧
    (∀ y, FullFeasible mid y → FullFeasible inst y) ∧
    (∀ x, FullFeasible inst x →
      FullFeasible mid (canonAssign mid x) ∧
      ObjectiveValue mid (canonAssign mid x) = ObjectiveValue inst x ∧
      (∀ v, (∀ pl ∈ plan.promotions.val, ∀ m, (m, v) ∉ pl.fresh_selectors.entries) →
        canonAssign mid x v = x v) ∧
      (∀ v dv, (v, dv) ∈ inst.decision_variables.entries → dv.kind ≠ .Binary →
        canonAssign mid x v = x v)) := by
  rcases hplan with ⟨_, _, hpromos_val, hsrc_pw, hid_pw, hlo, hdisj, htb_inv, htb_sub, htb_fr, _⟩
  have ⟨_, hcons_lt0, _, hsos_lt0⟩ := wellFormed_host_invariants hwf
  have ⟨hdeps_bip0, _⟩ := wellFormed_fixed_and_dep_invariants hwf
  have hderef : (alloc.vec.Vec.deref plan.promotions).val = plan.promotions.val := by
    simp [alloc.vec.Vec.deref]
  unfold instance.commit_sos1_promotions at hcom
  rcases bind_eq_ok hcom with ⟨nv, hnv, hcom⟩
  rcases bind_eq_ok hcom with ⟨quad, hloop, hcom⟩
  rcases quad with ⟨nc, ns, nd, nn⟩
  simp only [uncurry_apply_pair] at hcom
  have hp := ok_eq_ok_iff.mp hcom
  rcases Prod.mk.inj hp with ⟨rfl, hp2⟩
  rcases Prod.mk.inj hp2 with ⟨rfl, hp3⟩
  rcases Prod.mk.inj hp3 with ⟨rfl, hp4⟩
  rcases Prod.mk.inj hp4 with ⟨rfl, rfl⟩
  unfold instance.apply_tightened_bounds collections.OrderedMap.iter at hnv
  simp only [bind_ok] at hnv
  have hnv_lu := apply_tightened_bounds_loop_spec plan.tightened_bounds.entries
    plan.tightened_bounds.sorted inst.decision_variables nv hnv
  have hsos_disj0 : ∀ j (hj : j < (alloc.vec.Vec.deref plan.promotions).val.length), 0 ≤ j →
      ∀ s, ((alloc.vec.Vec.deref plan.promotions).val[j].sos1_constraint_id, s) ∉
        inst.sos1_constraints.entries := by
    intro j hj _ s hs
    have hpl_mem : (alloc.vec.Vec.deref plan.promotions).val[j] ∈ plan.promotions.val := by
      rw [← hderef]; exact List.getElem_mem hj
    rcases hlo _ hpl_mem with ⟨lo, hlo_eq, hge⟩
    have hlt := hsos_lt0 lo hlo_eq _ hs
    dsimp only at hlt
    omega
  have hdeps_disj0 : ∀ j (hj : j < (alloc.vec.Vec.deref plan.promotions).val.length), 0 ≤ j →
      ∀ f ∈ (alloc.vec.Vec.deref plan.promotions).val[j].fresh_selectors.entries,
        ∀ d, (f.2, d) ∉ inst.dependencies.entries := by
    intro j hj _ f hf d hd
    have hpl_mem : (alloc.vec.Vec.deref plan.promotions).val[j] ∈ plan.promotions.val := by
      rw [← hderef]; exact List.getElem_mem hj
    have hnone := (hpromos_val _ hpl_mem).2.2.2.2.1 f hf |>.2.2.2.2.2.1
    have hlu := (mapLookup_eq_some_iff inst.dependencies.sorted f.2 d).mpr hd
    rw [hnone] at hlu; cases hlu
  rcases commit_sos1_promotions_loop_spec inst (alloc.vec.Vec.deref plan.promotions)
    (by simpa [hderef] using hpromos_val)
    (by simpa [hderef] using hdisj)
    (by simpa [hderef] using hsrc_pw)
    (by simpa [hderef] using hid_pw)
    inst.constraints nc inst.sos1_constraints ns inst.dependencies nd inst.next_constraint_id nn
    0#usize (Nat.zero_le _) hcons_lt0 hsos_disj0 hdeps_disj0 hloop with
    ⟨hnn_lt, hnc_mem, hns_mem, hnd_mem⟩
  dsimp only
  set mid : instance.Instance ℚ :=
    { inst with
      decision_variables := nv,
      dependencies := nd,
      constraints := nc,
      sos1_constraints := ns,
      next_constraint_id := nn }
  have hnd_iff : ∀ p, p ∈ nd.entries ↔ p ∈ inst.dependencies.entries ∨
      ∃ pl ∈ plan.promotions.val, ∃ m, (m, p.1) ∈ pl.fresh_selectors.entries ∧
        p.2 = .NonzeroIndicator m := by
    intro p; rw [hnd_mem p]; constructor
    · rintro (h | ⟨j, hj, _, m, hm, hd⟩)
      · exact Or.inl h
      · exact Or.inr ⟨_, by rw [← hderef]; exact List.getElem_mem hj, m, hm, hd⟩
    · rintro (h | ⟨pl, hpl, m, hm, hd⟩)
      · exact Or.inl h
      · rw [← hderef] at hpl
        rcases List.getElem_of_mem hpl with ⟨j, hj, rfl⟩
        exact Or.inr ⟨j, hj, Nat.zero_le _, m, hm, hd⟩
  have hnc_iff : ∀ p, p ∈ nc.entries ↔ p ∈ inst.constraints.entries ∧
      ∀ pl ∈ plan.promotions.val, p.1 ∉ pl.relaxed_constraint_ids.entries := by
    intro p; rw [hnc_mem p]; constructor
    · rintro ⟨hp, hall⟩; refine ⟨hp, fun pl hpl => ?_⟩
      rw [← hderef] at hpl; rcases List.getElem_of_mem hpl with ⟨j, hj, rfl⟩
      exact hall j hj (Nat.zero_le _)
    · rintro ⟨hp, hall⟩; refine ⟨hp, fun j hj _ => ?_⟩
      exact hall _ (by rw [← hderef]; exact List.getElem_mem hj)
  have hns_iff : ∀ p, p ∈ ns.entries ↔ p ∈ inst.sos1_constraints.entries ∨
      ∃ pl ∈ plan.promotions.val, p = (pl.sos1_constraint_id, pl.sos1_constraint) := by
    intro p; rw [hns_mem p]; constructor
    · rintro (h | ⟨j, hj, _, hpeq⟩)
      · exact Or.inl h
      · exact Or.inr ⟨_, by rw [← hderef]; exact List.getElem_mem hj, hpeq⟩
    · rintro (h | ⟨pl, hpl, hpeq⟩)
      · exact Or.inl h
      · rw [← hderef] at hpl; rcases List.getElem_of_mem hpl with ⟨j, hj, rfl⟩
        exact Or.inr ⟨j, hj, Nat.zero_le _, hpeq⟩
  have hmid_bip : ∀ p ∈ nd.entries,
      ∃ m, p.2 = .NonzeroIndicator m ∧
        ∃ dv_m, (m, dv_m) ∈ inst.decision_variables.entries ∧ dv_m.kind ≠ .Binary := by
    intro p hp
    rcases (hnd_iff p).mp hp with h0 | ⟨pl, hpl, m, hm, hd⟩
    · cases hdep : p.2 with
      | NonzeroIndicator m =>
        exact ⟨m, rfl, (hdeps_bip0 p h0).2.2 m hdep⟩
    · rcases ((hpromos_val pl hpl).2.2.2.2.1 (m, p.1) hm).2.2.2.1 with ⟨dv_m, hdv_m, hne, _⟩
      exact ⟨m, hd, dv_m, hdv_m, hne⟩
  have hfr_in_nd : ∀ pl ∈ plan.promotions.val, ∀ f ∈ pl.fresh_selectors.entries,
      (f.2, .NonzeroIndicator f.1) ∈ nd.entries :=
    fun pl hpl f hf => (hnd_iff _).mpr (Or.inr ⟨pl, hpl, f.1, hf, rfl⟩)
  -- Helper: `canonAssign mid x` agrees with `x` outside newly-added fresh selectors
  have hcanon_agree : ∀ x, FullFeasible inst x →
      ∀ v, (∀ pl ∈ plan.promotions.val, ∀ m, (m, v) ∉ pl.fresh_selectors.entries) →
        canonAssign mid x v = x v := by
    intro x hf v hnot_fr
    unfold canonAssign
    cases hlu : mapLookup v nd.entries with
    | none => rfl
    | some dep =>
      have hmem := (mapLookup_eq_some_iff nd.sorted v dep).mp hlu
      rcases (hnd_iff (v, dep)).mp hmem with h0 | ⟨pl, hpl, m, hm, _⟩
      · exact (hf.2.2.1 (v, dep) h0).symm
      · exact absurd hm (hnot_fr pl hpl m)
  have hcanon_nonbin : ∀ x, FullFeasible inst x →
      ∀ v dv, (v, dv) ∈ inst.decision_variables.entries → dv.kind ≠ .Binary →
        canonAssign mid x v = x v := by
    intro x hf v dv hdv hne
    apply hcanon_agree x hf v
    intro pl hpl m hm
    rcases ((hpromos_val pl hpl).2.2.2.2.1 (m, v) hm).2.2.2.1 with ⟨_, _, _, _, dv_s, hdv_s, hbin_s, _⟩
    have : dv_s = dv := orderedMap_val_eq inst.decision_variables hdv_s hdv
    rw [← this] at hne; exact hne hbin_s
  refine ⟨hnn_lt, hmid_bip, hfr_in_nd, ?_, ?_⟩
  · -- Reduction: FullFeasible mid y → FullFeasible inst y
    intro y hfy
    have hdom_inst : ∀ p ∈ inst.decision_variables.entries, DomainHolds p.2 (y p.1) := by
      intro ⟨v, dv⟩ hdv
      have hlu_nv := hnv_lu v
      rw [(mapLookup_eq_some_iff inst.decision_variables.sorted v dv).mpr hdv] at hlu_nv
      simp only [Option.map_some] at hlu_nv
      have hmem_nv := (mapLookup_eq_some_iff nv.sorted v _).mp hlu_nv
      have hdom_y := hfy.1 _ hmem_nv
      cases hlu_tb : mapLookup v plan.tightened_bounds.entries with
      | none =>
        rw [hlu_tb] at hdom_y
        simp only [Option.getD_none] at hdom_y
        cases dv; exact hdom_y
      | some bt =>
        rw [hlu_tb] at hdom_y; simp only [Option.getD_some] at hdom_y
        have hbt_mem := (mapLookup_eq_some_iff plan.tightened_bounds.sorted v bt).mp hlu_tb
        rcases htb_inv (v, bt) hbt_mem with ⟨_, dv0, hdv0, hsp0, hsub, _⟩
        have : dv0 = dv := orderedMap_val_eq inst.decision_variables hdv0 hdv
        subst dv0
        cases hk : dv.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hdom_y hsp0 ⊢
        · exact hsub (by simp [Sos1MemberKind, hk]) (y v) hdom_y
        · exact ⟨hdom_y.1, hsub (by simp [Sos1MemberKind, hk]) (y v) hdom_y.2⟩
        · exact ⟨hdom_y.1, hsub (by simp [Sos1MemberKind, hk]) (y v) hdom_y.2⟩
        · exact hsub (by simp [Sos1MemberKind, hk]) (y v) hdom_y
    refine ⟨hdom_inst, hfy.2.1, fun p hp => hfy.2.2.1 p ((hnd_iff p).mpr (Or.inl hp)),
      ?_, hfy.2.2.2.2.1, hfy.2.2.2.2.2.1,
      fun p hp => hfy.2.2.2.2.2.2 p ((hns_iff p).mpr (Or.inl hp))⟩
    intro ⟨cid, c⟩ hc
    by_cases hrem : ∀ pl ∈ plan.promotions.val, cid ∉ pl.relaxed_constraint_ids.entries
    · exact hfy.2.2.2.1 (cid, c) ((hnc_iff (cid, c)).mpr ⟨hc, hrem⟩)
    · push Not at hrem
      rcases hrem with ⟨pl, hpl, hcid_rel⟩
      have hpl_s := hpromos_val pl hpl
      have hpl_tb : ∀ q ∈ pl.tightened_bounds.entries, BoundHolds q.2 (y q.1) := by
        intro q hq
        rcases htb_sub pl hpl q hq with ⟨b', hb', hsub'⟩
        rcases htb_inv (q.1, b') hb' with ⟨_, dv, hdv, hsp, _, _⟩
        have hlu_nv := hnv_lu q.1
        rw [(mapLookup_eq_some_iff inst.decision_variables.sorted q.1 dv).mpr hdv,
          (mapLookup_eq_some_iff plan.tightened_bounds.sorted q.1 b').mpr hb'] at hlu_nv
        simp only [Option.map_some, Option.getD_some] at hlu_nv
        have hdom_y := hfy.1 _ ((mapLookup_eq_some_iff nv.sorted q.1 _).mp hlu_nv)
        apply hsub'
        cases hk : dv.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hdom_y hsp
        · exact hdom_y
        · exact hdom_y.2
        · exact hdom_y.2
        · exact hdom_y
      have hpl_fr : ∀ q ∈ pl.fresh_selectors.entries, y q.2 = if y q.1 = 0 then 0 else 1 := by
        intro q hq
        exact hfy.2.2.1 (q.2, .NonzeroIndicator q.1) (hfr_in_nd pl hpl q hq)
      have hpl_sos : Sos1Holds pl.sos1_constraint y :=
        hfy.2.2.2.2.2.2 (pl.sos1_constraint_id, pl.sos1_constraint)
          ((hns_iff _).mpr (Or.inr ⟨pl, hpl, rfl⟩))
      exact hpl_s.2.2.2.2.2.2.2 y hdom_inst hpl_tb hpl_fr hpl_sos cid hcid_rel c hc
  · -- Relaxation: FullFeasible inst x → FullFeasible mid (canonAssign mid x) ∧ ...
    intro x hf
    set y : Assignment := canonAssign mid x
    have hy_agree : ∀ v, (∀ pl ∈ plan.promotions.val, ∀ m, (m, v) ∉ pl.fresh_selectors.entries) → y v = x v :=
      hcanon_agree x hf
    have hy_nonbin : ∀ v dv, (v, dv) ∈ inst.decision_variables.entries → dv.kind ≠ .Binary → y v = x v :=
      hcanon_nonbin x hf
    have hobj : ObjectiveValue mid y = ObjectiveValue inst x := by
      apply evalLinear_congr inst.objective
      intro p hp
      apply hy_agree p.1
      intro pl hpl m hm
      exact ((hpromos_val pl hpl).2.2.2.2.1 (m, p.1) hm).2.2.2.2.2.2.1 p hp rfl
    have hmid_feas : FullFeasible mid y := by
      refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
      · -- decision_variables domains
        intro ⟨v, dv_new⟩ hmem_nv
        have hlu_nv := (mapLookup_eq_some_iff nv.sorted v dv_new).mpr hmem_nv
        rw [hnv_lu v] at hlu_nv
        cases hlu_orig : mapLookup v inst.decision_variables.entries with
        | none => rw [hlu_orig] at hlu_nv; cases hlu_nv
        | some dv =>
          rw [hlu_orig] at hlu_nv; simp only [Option.map_some] at hlu_nv
          injection hlu_nv with hdv_new_eq; subst dv_new
          have hdv_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted v dv).mp hlu_orig
          have hdom_x := hf.1 (v, dv) hdv_mem
          by_cases hfr_v : ∃ pl ∈ plan.promotions.val, ∃ m, (m, v) ∈ pl.fresh_selectors.entries
          · rcases hfr_v with ⟨pl, hpl, m, hm⟩
            have hfr_inv := (hpromos_val pl hpl).2.2.2.2.1 (m, v) hm
            rcases hfr_inv.2.2.2.1 with ⟨dv_m, hdv_m, hne_m, hsp_m, dv_s, hdv_s, hbin_s, hcov⟩
            have : dv_s = dv := orderedMap_val_eq inst.decision_variables hdv_s hdv_mem
            subst dv_s
            have hyv : y v = if x m = 0 then 0 else 1 := by
              have hlu_nd : mapLookup v mid.dependencies.entries = some (.NonzeroIndicator m) :=
                (mapLookup_eq_some_iff nd.sorted v (.NonzeroIndicator m)).mpr
                  (hfr_in_nd pl hpl (m, v) hm)
              simp only [y, canonAssign, hlu_nd, evalDep]
            have hxm_eff : BoundHolds (effBound pl.tightened_bounds m dv_m.bound) (x m) := by
              unfold effBound
              cases hlu_m : mapLookup m pl.tightened_bounds.entries with
              | none =>
                have hdm := hf.1 (m, dv_m) hdv_m
                cases hk : dv_m.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hdm hsp_m
                · exact hdm
                · exact hdm.2
                · exact hdm.2
                · exact hdm
              | some bm =>
                have hbm_mem := (mapLookup_eq_some_iff pl.tightened_bounds.sorted m bm).mp hlu_m
                rcases htb_sub pl hpl (m, bm) hbm_mem with ⟨b', hb', hsub'⟩
                exact hsub' (x m) ((htb_inv (m, b') hb').2.choose_spec.2.2.2 x hf)
            have hys_eff : BoundHolds (effBound pl.tightened_bounds v dv.bound) (y v) := by
              rw [hyv]; exact hcov (x m) hxm_eff
            have htb_eq := htb_fr pl hpl (m, v) hm
            have hbound_eq : (mapLookup v plan.tightened_bounds.entries).getD dv.bound =
                effBound pl.tightened_bounds v dv.bound := by
              unfold effBound; rw [htb_eq]
              cases mapLookup v pl.tightened_bounds.entries <;> rfl
            simp only [DomainHolds, hbin_s, hbound_eq]
            exact ⟨by rw [hyv]; split_ifs <;> simp, hys_eff⟩
          · push Not at hfr_v
            have hyv : y v = x v := hy_agree v hfr_v
            rw [hyv]
            cases hlu_tb : mapLookup v plan.tightened_bounds.entries with
            | none =>
              simp only [Option.getD_none]
              cases dv; exact hdom_x
            | some bt =>
              simp only [Option.getD_some]
              have hbt_mem := (mapLookup_eq_some_iff plan.tightened_bounds.sorted v bt).mp hlu_tb
              rcases htb_inv (v, bt) hbt_mem with ⟨_, dv0, hdv0, hsp0, _, hfwd⟩
              have : dv0 = dv := orderedMap_val_eq inst.decision_variables hdv0 hdv_mem
              subst dv0
              have hbh : BoundHolds bt (x v) := hfwd x hf
              cases hk : dv.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hdom_x hsp0 ⊢
              · exact hbh
              · exact ⟨hdom_x.1, hbh⟩
              · exact ⟨hdom_x.1, hbh⟩
              · exact hbh
      · -- fixed_values
        intro p hp
        have hyp : y p.1 = x p.1 := by
          apply hy_agree p.1
          intro pl hpl m hm
          have hnone := ((hpromos_val pl hpl).2.2.2.2.1 (m, p.1) hm).2.2.2.2.1
          have hlu := (mapLookup_eq_some_iff inst.fixed_values.sorted p.1 p.2).mpr hp
          rw [hnone] at hlu; cases hlu
        rw [hyp]; exact hf.2.1 p hp
      · -- dependencies
        intro ⟨s, dep⟩ hsd
        rcases hmid_bip (s, dep) hsd with ⟨m, rfl, dv_m, hdv_m, hne_m⟩
        have hlu_nd : mapLookup s mid.dependencies.entries = some (.NonzeroIndicator m) :=
          (mapLookup_eq_some_iff nd.sorted s (.NonzeroIndicator m)).mpr hsd
        have hys : y s = evalDep (.NonzeroIndicator m) x := by simp only [y, canonAssign, hlu_nd]
        have hym : y m = x m := hy_nonbin m dv_m hdv_m hne_m
        rw [hys]; simp only [evalDep, hym]
      · -- remaining regular constraints
        intro ⟨cid, c⟩ hc
        rcases (hnc_iff (cid, c)).mp hc with ⟨hc_orig, hc_not_rel⟩
        have hev : evalLinear c.function y = evalLinear c.function x := by
          apply evalLinear_congr c.function
          intro t ht
          apply hy_agree t.1
          intro pl hpl m hm
          exact ((hpromos_val pl hpl).2.2.2.2.1 (m, t.1) hm).2.2.2.2.2.2.2.1
            (cid, c) hc_orig (hc_not_rel pl hpl) t ht rfl
        have hch := hf.2.2.2.1 (cid, c) hc_orig
        simpa [ConstraintHolds, hev] using hch
      · -- indicator_constraints
        intro ⟨iid, ic⟩ hic
        have hy_ind : y ic.indicator_variable = x ic.indicator_variable := by
          apply hy_agree ic.indicator_variable
          intro pl hpl m hm
          exact ((hpromos_val pl hpl).2.2.2.2.1 (m, ic.indicator_variable) hm).2.2.2.2.2.2.2.2.1
            (iid, ic) hic |>.1 rfl
        have hev : evalLinear ic.function y = evalLinear ic.function x := by
          apply evalLinear_congr ic.function
          intro t ht
          apply hy_agree t.1
          intro pl hpl m hm
          exact ((hpromos_val pl hpl).2.2.2.2.1 (m, t.1) hm).2.2.2.2.2.2.2.2.1
            (iid, ic) hic |>.2 t ht rfl
        have hih := hf.2.2.2.2.1 (iid, ic) hic
        simpa [IndicatorHolds, hy_ind, hev] using hih
      · -- one_hot_constraints
        intro ⟨ohid, oh⟩ hoh
        have hy_oh : ∀ v ∈ oh.variables.entries, y v = x v := by
          intro v hv
          apply hy_agree v
          intro pl hpl m hm
          exact ((hpromos_val pl hpl).2.2.2.2.1 (m, v) hm).2.2.2.2.2.2.2.2.2.1 (ohid, oh) hoh hv
        rcases hf.2.2.2.2.2.1 (ohid, oh) hoh with ⟨u, hu, hxu, hrest⟩
        exact ⟨u, hu, by rw [hy_oh u hu, hxu], fun v hv hne => by rw [hy_oh v hv, hrest v hv hne]⟩
      · -- sos1_constraints (existing + newly added)
        intro ⟨sid, sos⟩ hsos
        rcases (hns_iff (sid, sos)).mp hsos with h0 | ⟨pl, hpl, heq⟩
        · have hy_s : ∀ v ∈ sos.variables.entries, y v = x v := by
            intro v hv
            apply hy_agree v
            intro pl hpl m hm
            exact ((hpromos_val pl hpl).2.2.2.2.1 (m, v) hm).2.2.2.2.2.2.2.2.2.2 (sid, sos) h0 hv
          intro u hu v hv hyu hyv
          exact hf.2.2.2.2.2.2 (sid, sos) h0 u hu v hv (by rwa [← hy_s u hu]) (by rwa [← hy_s v hv])
        · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
          have hy_s : ∀ v ∈ pl.sos1_constraint.variables.entries, y v = x v := by
            intro v hv
            apply hy_agree v
            intro pl' hpl' m hm
            by_cases hsame : pl'.source_constraint_id = pl.source_constraint_id
            · have hpl_eq : pl' = pl := by
                have hnd := hsrc_pw
                have hget1 := List.getElem_of_mem hpl'
                have hget2 := List.getElem_of_mem hpl
                rcases hget1 with ⟨i1, hi1, rfl⟩
                rcases hget2 with ⟨i2, hi2, rfl⟩
                by_cases hij : i1 = i2
                · subst hij; rfl
                · rcases lt_or_gt_of_ne hij with hlt | hgt
                  · have := List.pairwise_iff_getElem.mp hnd i1 i2 hi1 hi2 hlt
                    rw [hsame] at this; exact absurd this (Nat.lt_irrefl _)
                  · have := List.pairwise_iff_getElem.mp hnd i2 i1 hi2 hi1 hgt
                    rw [hsame] at this; exact absurd this (Nat.lt_irrefl _)
              subst pl'
              exact ((hpromos_val pl hpl).2.2.2.2.1 (m, v) hm).2.1 hv
            · exact (fresh_selector_disjoint_of_disjoint_relaxed (hpromos_val pl' hpl')
                (hpromos_val pl hpl) (hdisj pl' hpl' pl hpl hsame) hm).2.2 hv
          have hsos_x := (hpromos_val pl hpl).2.2.2.2.2.2.1 x hf
          intro u hu v hv hyu hyv
          exact hsos_x u hu v hv (by rwa [← hy_s u hu]) (by rwa [← hy_s v hv])
    exact ⟨hmid_feas, hobj, hy_agree, hy_nonbin⟩

/-! ## `upgrade_determined_sos1_outcomes` specification -/

private theorem is_sos1_determined_loop_true (inst_after : instance.Instance ℚ)
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hok : sos1_promotion.is_sos1_determined_loop
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar) l inst_after = ok true) :
    ∀ q ∈ l,
      (∃ val, (q.1, val) ∈ inst_after.fixed_values.entries) ∧
      (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries) := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨member, claim⟩
    unfold sos1_promotion.is_sos1_determined_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨o1, ho1, hok⟩
    have ho1_eq : o1 = mapLookup member inst_after.fixed_values.entries := by
      have hvc := (instance_view_consistent inst_after).2.1 member
      exact ok_eq_ok_iff.mp (ho1.symm.trans hvc)
    subst o1
    cases hfv1 : mapLookup member inst_after.fixed_values.entries with
    | none => rw [hfv1] at hok; simp [core.option.Option.is_none] at hok
    | some v1 =>
      rw [hfv1] at hok
      simp only [core.option.Option.is_none, Option.isNone_some, Bool.false_eq_true, ↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨sel, hsel, hok⟩
      rcases bind_eq_ok hok with ⟨o2, ho2, hok⟩
      have ho2_eq : o2 = mapLookup sel inst_after.fixed_values.entries := by
        have hvc := (instance_view_consistent inst_after).2.1 sel
        exact ok_eq_ok_iff.mp (ho2.symm.trans hvc)
      subst o2
      cases hfv2 : mapLookup sel inst_after.fixed_values.entries with
      | none => rw [hfv2] at hok; simp at hok
      | some v2 =>
        rw [hfv2] at hok
        simp only [Option.isNone_some, Bool.false_eq_true, ↓reduceIte] at hok
        have hrest := ih hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'
        · refine ⟨⟨v1, (mapLookup_eq_some_iff inst_after.fixed_values.sorted member v1).mp hfv1⟩,
            fun s hs => ?_⟩
          have : s = sel := ok_eq_ok_iff.mp (hs.symm.trans hsel)
          subst s
          exact ⟨v2, (mapLookup_eq_some_iff inst_after.fixed_values.sorted sel v2).mp hfv2⟩
        · exact hrest q hq'

private theorem upgrade_determined_sos1_outcomes_loop_spec
    (InfProp : Prop) (inst_after : instance.Instance ℚ)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (it : List (Std.U64 × promotion.ReifiedPromotion id.Sos1ConstraintID
      (sos1_promotion.Sos1ReifyError ℚ)))
    (acc : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
    (hit_nodet : ∀ p ∈ it, p.2 ≠ .Determined)
    (hit_inf : ∀ p ∈ it, ∀ cid, p.2 = .Infeasible cid → InfProp)
    (hacc_inf : ∀ p ∈ acc.entries, ∀ cid, p.2 = .Infeasible cid → InfProp)
    (hacc_det : ∀ p ∈ acc.entries, p.2 = .Determined →
      ∀ claims, (p.1, claims) ∈ request.entries →
        ∀ q ∈ claims.entries,
          (∃ val, (q.1, val) ∈ inst_after.fixed_values.entries) ∧
          (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries))
    {out : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ))}
    (hok : instance.upgrade_determined_sos1_outcomes_loop ratScalar it inst_after request acc =
      ok out) :
    (∀ p ∈ out.entries, ∀ cid, p.2 = .Infeasible cid → InfProp) ∧
    (∀ p ∈ out.entries, p.2 = .Determined →
      ∀ claims, (p.1, claims) ∈ request.entries →
        ∀ q ∈ claims.entries,
          (∃ val, (q.1, val) ∈ inst_after.fixed_values.entries) ∧
          (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries)) := by
  induction it generalizing acc with
  | nil =>
    unfold instance.upgrade_determined_sos1_outcomes_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    exact ⟨hacc_inf, hacc_det⟩
  | cons hd tl ih =>
    rcases hd with ⟨rid, outc⟩
    have htl_nd : ∀ p ∈ tl, p.2 ≠ .Determined := fun p hp => hit_nodet p (List.mem_cons_of_mem _ hp)
    have htl_inf : ∀ p ∈ tl, ∀ cid, p.2 = .Infeasible cid → InfProp :=
      fun p hp => hit_inf p (List.mem_cons_of_mem _ hp)
    unfold instance.upgrade_determined_sos1_outcomes_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨pair, hpair, hok1⟩
    rcases pair with ⟨it2, upg⟩
    simp only [uncurry_apply_pair] at hok1
    have hstep : it2 = tl ∧
        (∀ cid, upg = .Infeasible cid → InfProp) ∧
        (upg = .Determined →
          ∀ claims, (rid, claims) ∈ request.entries →
            ∀ q ∈ claims.entries,
              (∃ val, (q.1, val) ∈ inst_after.fixed_values.entries) ∧
              (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries)) := by
      cases outc with
      | Determined => exact absurd rfl (hit_nodet (rid, .Determined) List.mem_cons_self)
      | Promoted sid =>
        simp only [promotion.ReifiedPromotion.Insts.CoreCloneClone.clone,
          id.Sos1ConstraintID.Insts.CoreCloneClone.clone, bind_ok] at hpair
        rcases Prod.mk.inj (ok_eq_ok_iff.mp hpair) with ⟨rfl, rfl⟩
        exact ⟨rfl, (fun _ h => by cases h), (fun h => by cases h)⟩
      | Infeasible cid0 =>
        simp only [promotion.ReifiedPromotion.Insts.CoreCloneClone.clone,
          id.ConstraintID.Insts.CoreCloneClone.clone, bind_ok] at hpair
        rcases Prod.mk.inj (ok_eq_ok_iff.mp hpair) with ⟨rfl, rfl⟩
        exact ⟨rfl, fun _ _ => hit_inf (rid, .Infeasible cid0) List.mem_cons_self cid0 rfl,
          (fun h => by cases h)⟩
      | Rejected err =>
        rcases bind_eq_ok hpair with ⟨upg1, hcl, hpair⟩
        rcases Prod.mk.inj (ok_eq_ok_iff.mp hpair) with ⟨rfl, rfl⟩
        unfold promotion.ReifiedPromotion.Insts.CoreCloneClone.clone at hcl
        rcases bind_eq_ok hcl with ⟨e', _, hcl⟩
        have heq := ok_eq_ok_iff.mp hcl; subst upg1
        exact ⟨rfl, (fun _ h => by cases h), (fun h => by cases h)⟩
      | LeftRegular =>
        unfold collections.OrderedMap.get at hpair
        simp only [constraintID_raw_id, bind_ok] at hpair
        cases hlu : mapLookup rid request.entries with
        | none =>
          rw [hlu] at hpair
          rcases Prod.mk.inj (ok_eq_ok_iff.mp hpair) with ⟨rfl, rfl⟩
          exact ⟨rfl, (fun _ h => by cases h), (fun h => by cases h)⟩
        | some cls =>
          rw [hlu] at hpair; dsimp only at hpair
          rcases bind_eq_ok hpair with ⟨b_det, hb_det, hpair⟩
          cases b_det with
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte, bind_ok] at hpair
            rcases Prod.mk.inj (ok_eq_ok_iff.mp hpair) with ⟨rfl, rfl⟩
            exact ⟨rfl, (fun _ h => by cases h), (fun h => by cases h)⟩
          | true =>
            simp only [↓reduceIte, bind_ok] at hpair
            rcases Prod.mk.inj (ok_eq_ok_iff.mp hpair) with ⟨rfl, rfl⟩
            unfold sos1_promotion.is_sos1_determined collections.OrderedMap.iter at hb_det
            rw [bind_ok] at hb_det
            have hdet_cls := is_sos1_determined_loop_true inst_after cls.entries hb_det
            have hcls_mem := (mapLookup_eq_some_iff request.sorted rid cls).mp hlu
            refine ⟨rfl, (fun _ h => by cases h), fun _ claims hcl => ?_⟩
            have : claims = cls := orderedMap_val_eq request hcl hcls_mem
            subst this; exact hdet_cls
    rcases hstep with ⟨hit2_eq, hupg_inf, hupg_det⟩
    subst it2
    rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok2
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq : acc1.entries = (mapInsertList rid upg acc.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
    apply ih acc1 htl_nd htl_inf
      (fun p hp cid hc => by
        rw [hacc1_eq] at hp
        rcases (mapInsertList_mem_iff acc.sorted rid upg p).mp hp with rfl | ⟨h', _⟩
        · exact hupg_inf cid hc
        · exact hacc_inf p h' cid hc)
      (fun p hp hdet claims hcl => by
        rw [hacc1_eq] at hp
        rcases (mapInsertList_mem_iff acc.sorted rid upg p).mp hp with rfl | ⟨h', _⟩
        · exact hupg_det hdet claims hcl
        · exact hacc_det p h' hdet claims hcl) hok2

/-! ## Main End-to-End SOS1 Theorems (a) and (c) -/

/-- Helper: `populateState inst_after x = canonAssign mid x` whenever `FullFeasible inst x`,
`FullFeasible inst_after (canonAssign mid x)`, and `inst_after.dependencies` is obtained
from `mid.dependencies` by normalizing constant-source dependencies into `fixed_values`. -/
private theorem populateState_eq_canonAssign
    (inst mid inst_after : instance.Instance ℚ) (x : Assignment)
    (hfa : FullFeasible inst_after (canonAssign mid x))
    (hmid_bip : ∀ p ∈ mid.dependencies.entries,
      ∃ m, p.2 = .NonzeroIndicator m ∧
        ∃ dv_m, (m, dv_m) ∈ inst.decision_variables.entries ∧ dv_m.kind ≠ .Binary)
    (hcanon_nonbin : ∀ v dv, (v, dv) ∈ inst.decision_variables.entries → dv.kind ≠ .Binary →
      canonAssign mid x v = x v)
    (hdeps_sub : ∀ p ∈ inst_after.dependencies.entries, p ∈ mid.dependencies.entries)
    (hdeps_cov : ∀ p ∈ mid.dependencies.entries,
      p ∈ inst_after.dependencies.entries ∨ ∃ c, (p.1, c) ∈ inst_after.fixed_values.entries) :
    populateState inst_after x = canonAssign mid x := by
  have hself : populateState inst_after (canonAssign mid x) = canonAssign mid x :=
    populateState_eq_self_of_fixed inst_after (canonAssign mid x) hfa.2.1 hfa.2.2.1
  rw [← hself]
  funext v
  unfold populateState
  dsimp only
  cases hdep : mapLookup v inst_after.dependencies.entries with
  | some dep =>
    have hmem_a := (mapLookup_eq_some_iff inst_after.dependencies.sorted v dep).mp hdep
    have hmem_m := hdeps_sub (v, dep) hmem_a
    rcases hmid_bip (v, dep) hmem_m with ⟨m, rfl, dv_m, hdv_m, hne_m⟩
    simp only [evalDep, hcanon_nonbin m dv_m hdv_m hne_m]
  | none =>
    cases hfv : mapLookup v inst_after.fixed_values.entries with
    | some c => rfl
    | none =>
      -- Since `v ∉ inst_after.dependencies` and `v ∉ inst_after.fixed_values`, `v ∉ mid.dependencies`!
      have hnot_mid : mapLookup v mid.dependencies.entries = none := by
        cases hm : mapLookup v mid.dependencies.entries with
        | none => rfl
        | some d =>
          exfalso
          have hmem_m := (mapLookup_eq_some_iff mid.dependencies.sorted v d).mp hm
          rcases hdeps_cov (v, d) hmem_m with hda | ⟨c, hfc⟩
          · rw [(mapLookup_eq_some_iff inst_after.dependencies.sorted v d).mpr hda] at hdep
            cases hdep
          · rw [(mapLookup_eq_some_iff inst_after.fixed_values.sorted v c).mpr hfc] at hfv
            cases hfv
      simp only [canonAssign, hnot_mid]

private def ReifySos1EndToEndSpec (inst : instance.Instance ℚ)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (res : core.result.Result
      (instance.Instance ℚ × collections.OrderedMap id.ConstraintID
        (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
      (promotion.ReifyBatchError ℚ)) : Prop :=
  match res with
  | .Err (.Infeasible _) => ∀ x, ¬ FullFeasible inst x
  | .Err (.Operational _) => True
  | .Ok (inst_after, report) =>
    inst_after.sense = inst.sense ∧
    (∀ y, FullFeasible inst_after y →
      FullFeasible inst y ∧ ObjectiveValue inst y = ObjectiveValue inst_after y) ∧
    (∀ x, FullFeasible inst x →
      ActiveFeasible inst_after x ∧
      EvalObjective inst_after x = ObjectiveValue inst x ∧
      (∀ v, (v ∉ inst_after.dependencies.entries.map Prod.fst ∧
             v ∉ inst_after.fixed_values.entries.map Prod.fst) →
        populateState inst_after x v = x v) ∧
      (∀ v dv, (v, dv) ∈ inst.decision_variables.entries → dv.kind ≠ .Binary →
        populateState inst_after x v = x v)) ∧
    (∀ p ∈ report.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ report.entries, p.2 = .Determined →
      ∀ claims, (p.1, claims) ∈ request.entries →
        ∀ q ∈ claims.entries,
          (∃ val, (q.1, val) ∈ inst_after.fixed_values.entries) ∧
          (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries))

private theorem reify_and_promote_sos1_internal
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {res : core.result.Result
      (instance.Instance ℚ × collections.OrderedMap id.ConstraintID
        (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
      (promotion.ReifyBatchError ℚ)}
    (hok : instance.Instance.reify_and_promote_sos1_big_m ratScalar inst request exactTol = ok res) :
    ReifySos1EndToEndSpec inst request res := by
  unfold instance.Instance.reify_and_promote_sos1_big_m at hok
  rcases bind_eq_ok hok with ⟨rplan, hrplan, hok⟩
  have hplan := plan_reify_sos1_view_internal
    (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar) inst inst
    (FullFeasible inst) (fun _ h => h) (instance_clip_variable_bound_sound inst)
    (instance_view_consistent inst) hwf request hrplan
  cases rplan with
  | Err inf =>
    have hr := ok_eq_ok_iff.mp hok; subst hr; exact hplan
  | Ok plan =>
    have ⟨hplan_inf, hplan_nodet, _, _, _, _, _, _, _, _, hderived⟩ := hplan
    rcases bind_eq_ok hok with ⟨guarded, _, hok⟩
    rcases bind_eq_ok hok with ⟨c5, hcommit, hok⟩
    rcases c5 with ⟨next_vars, next_cons, next_sos1s, next_deps, next_nid⟩
    simp only [uncurry_apply_pair] at hok
    have hcom_spec := commit_sos1_promotions_spec hwf hplan hcommit
    dsimp only at hcom_spec
    rcases hcom_spec with ⟨hmid_lt, hmid_bip, _, hmid_red, hmid_relax⟩
    set mid : instance.Instance ℚ :=
      { inst with
        decision_variables := next_vars,
        dependencies := next_deps,
        constraints := next_cons,
        sos1_constraints := next_sos1s,
        next_constraint_id := next_nid }
    unfold collections.OrderedMap.is_empty at hok
    rw [bind_ok] at hok
    by_cases hemp : plan.derived_fixes.entries.isEmpty = true
    · simp only [hemp, ↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨report, hrep, hok⟩
      have hr := ok_eq_ok_iff.mp hok; subst hr
      unfold instance.upgrade_determined_sos1_outcomes collections.OrderedMap.new
        collections.OrderedMap.iter at hrep
      simp only [bind_ok] at hrep
      have ⟨hrep_inf, hrep_det⟩ := upgrade_determined_sos1_outcomes_loop_spec
        (∀ x, ¬ FullFeasible inst x) mid request plan.outcomes.entries
        ⟨[], List.Pairwise.nil⟩ hplan_nodet hplan_inf
        (fun _ h => by cases h) (fun _ h => by cases h) hrep
      refine ⟨rfl, fun y hfy => ⟨hmid_red y hfy, rfl⟩, fun x hf => ?_, hrep_inf, hrep_det⟩
      rcases hmid_relax x hf with ⟨hf_mid, hobj_mid, _, hnonbin⟩
      have hpop : populateState mid x = canonAssign mid x :=
        populateState_eq_canonAssign inst mid mid x hf_mid hmid_bip hnonbin
          (fun _ h => h) (fun _ h => Or.inl h)
      refine ⟨by simpa [ActiveFeasible, hpop] using hf_mid,
        by simpa [EvalObjective, hpop] using hobj_mid, fun v ⟨hnd, hnf⟩ => ?_,
        fun v dv hdv hne => by rw [hpop]; exact hnonbin v dv hdv hne⟩
      have hlu_d : mapLookup v mid.dependencies.entries = none :=
        (mapLookup_eq_none_iff mid.dependencies.sorted v).mpr (fun d hd =>
          hnd (List.mem_map.mpr ⟨(v, d), hd, rfl⟩))
      have hlu_f : mapLookup v mid.fixed_values.entries = none :=
        (mapLookup_eq_none_iff mid.fixed_values.sorted v).mpr (fun c hc =>
          hnf (List.mem_map.mpr ⟨(v, c), hc, rfl⟩))
      simp [populateState, hlu_d, hlu_f]
    · simp only [hemp, Bool.false_eq_true, ↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨rapply, hrapply, hok⟩
      have hderived_mid : ∀ p ∈ plan.derived_fixes.entries,
          (∃ dv, (p.1, dv) ∈ mid.decision_variables.entries) ∧
          ∀ x, FullFeasible mid x → x p.1 = p.2 := by
        intro p hp
        rcases hderived p hp with ⟨⟨dv, hdv⟩, hfix⟩
        refine ⟨?_, fun y hfy => hfix y (hmid_red y hfy)⟩
        unfold instance.commit_sos1_promotions at hcommit
        rcases bind_eq_ok hcommit with ⟨nv0, hnv0, hcommit'⟩
        rcases bind_eq_ok hcommit' with ⟨_, _, hcommit''⟩
        have hnv_eq : nv0 = next_vars := (Prod.mk.inj (ok_eq_ok_iff.mp hcommit'')).1
        subst hnv_eq
        unfold instance.apply_tightened_bounds collections.OrderedMap.iter at hnv0
        simp only [bind_ok] at hnv0
        have hlu := apply_tightened_bounds_loop_spec plan.tightened_bounds.entries
          plan.tightened_bounds.sorted inst.decision_variables nv0 hnv0 p.1
        rw [(mapLookup_eq_some_iff inst.decision_variables.sorted p.1 dv).mpr hdv] at hlu
        simp only [Option.map_some] at hlu
        exact ⟨_, (mapLookup_eq_some_iff nv0.sorted p.1 _).mp hlu⟩
      have happly := apply_derived_fixes_spec mid plan.derived_fixes guarded
        hderived_mid hmid_lt hrapply
      cases rapply with
      | Err err =>
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        cases err with
        | Operational _ => trivial
        | Infeasible _ =>
          intro x hf
          exact happly (canonAssign mid x) (hmid_relax x hf).1
      | Ok inst_after =>
        rcases happly with ⟨hsense, hafter_feas, hafter_obj, hdeps_sub, hdeps_cov⟩
        simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨report, hrep, hok⟩
        have hr := ok_eq_ok_iff.mp hok; subst hr
        unfold instance.upgrade_determined_sos1_outcomes collections.OrderedMap.new
          collections.OrderedMap.iter at hrep
        simp only [bind_ok] at hrep
        have ⟨hrep_inf, hrep_det⟩ := upgrade_determined_sos1_outcomes_loop_spec
          (∀ x, ¬ FullFeasible inst x) inst_after request plan.outcomes.entries
          ⟨[], List.Pairwise.nil⟩ hplan_nodet hplan_inf
          (fun _ h => by cases h) (fun _ h => by cases h) hrep
        refine ⟨hsense, fun y hfy => ?_, fun x hf => ?_, hrep_inf, hrep_det⟩
        · have hf_mid : FullFeasible mid y := (hafter_feas y).mp hfy
          exact ⟨hmid_red y hf_mid, (hafter_obj y hf_mid).symm⟩
        · rcases hmid_relax x hf with ⟨hf_mid, hobj_mid, _, hnonbin⟩
          have hf_after : FullFeasible inst_after (canonAssign mid x) := (hafter_feas _).mpr hf_mid
          have hpop : populateState inst_after x = canonAssign mid x :=
            populateState_eq_canonAssign inst mid inst_after x hf_after hmid_bip hnonbin
              hdeps_sub hdeps_cov
          refine ⟨by simpa [ActiveFeasible, hpop] using hf_after, ?_, fun v ⟨hnd, hnf⟩ => ?_,
            fun v dv hdv hne => by rw [hpop]; exact hnonbin v dv hdv hne⟩
          · simp only [EvalObjective, hpop]
            exact (hafter_obj _ hf_mid).trans hobj_mid
          · have hlu_d : mapLookup v inst_after.dependencies.entries = none :=
              (mapLookup_eq_none_iff inst_after.dependencies.sorted v).mpr (fun d hd =>
                hnd (List.mem_map.mpr ⟨(v, d), hd, rfl⟩))
            have hlu_f : mapLookup v inst_after.fixed_values.entries = none :=
              (mapLookup_eq_none_iff inst_after.fixed_values.sorted v).mpr (fun c hc =>
                hnf (List.mem_map.mpr ⟨(v, c), hc, rfl⟩))
            simp [populateState, hlu_d, hlu_f]

/-- Theorem (a) for SOS1: Observable feasibility, objective preservation,
`populateState` canonicalization & agreement outside newly-dependent fresh
selectors, and `Determined` postcondition for
`Instance::reify_and_promote_sos1_big_m` (without assuming `0 ∈ [l_i, u_i]`).
Delegated to by `Spec.Theorems.reify_promote_sos1_observable_sound`. -/
theorem reify_promote_sos1_observable_sound
    {inst inst_after : instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {report : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ))}
    (hok : instance.Instance.reify_and_promote_sos1_big_m ratScalar inst request exactTol =
      ok (.Ok (inst_after, report))) :
    inst_after.sense = inst.sense ∧
    (∀ y : Assignment, FullFeasible inst_after y →
      FullFeasible inst y ∧ ObjectiveValue inst y = ObjectiveValue inst_after y) ∧
    (∀ raw : Assignment, ActiveFeasible inst_after raw →
      FullFeasible inst (populateState inst_after raw) ∧
      ObjectiveValue inst (populateState inst_after raw) = EvalObjective inst_after raw) ∧
    (∀ x : Assignment, FullFeasible inst x →
      ActiveFeasible inst_after x ∧
      EvalObjective inst_after x = ObjectiveValue inst x ∧
      (∀ v, (v ∉ inst_after.dependencies.entries.map Prod.fst ∧
             v ∉ inst_after.fixed_values.entries.map Prod.fst) →
        populateState inst_after x v = x v) ∧
      (∀ v dv, (v, dv) ∈ inst.decision_variables.entries → dv.kind ≠ .Binary →
        populateState inst_after x v = x v)) ∧
    (∀ p ∈ report.entries, p.2 = .Determined →
      ∀ claims, (p.1, claims) ∈ request.entries →
        ∀ q ∈ claims.entries,
          (∃ val, (q.1, val) ∈ inst_after.fixed_values.entries) ∧
          (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries)) := by
  rcases reify_and_promote_sos1_internal hwf request hok with
    ⟨hsense, hred, hrelax, _, hdet⟩
  exact ⟨hsense, hred, fun raw hact => hred (populateState inst_after raw) hact, hrelax, hdet⟩

/-- Theorem (c) for SOS1: Honesty of typed `Infeasible` for
`Instance::reify_and_promote_sos1_big_m` — both per-request
`ReifiedPromotion.Infeasible` and outer `ReifyBatchError.Infeasible` imply
the input instance `inst` has no feasible assignment.
Delegated to by `Spec.Theorems.reify_promote_sos1_infeasible_honest`. -/
theorem reify_promote_sos1_infeasible_honest
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)) :
    (∀ inst_after report row_id cid,
      instance.Instance.reify_and_promote_sos1_big_m ratScalar inst request exactTol =
        ok (.Ok (inst_after, report)) →
      (row_id, .Infeasible cid) ∈ report.entries →
      (∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ raw : Assignment, ¬ ActiveFeasible inst raw)) ∧
    (∀ inf,
      instance.Instance.reify_and_promote_sos1_big_m ratScalar inst request exactTol =
        ok (.Err (.Infeasible inf)) →
      (∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ raw : Assignment, ¬ ActiveFeasible inst raw)) := by
  constructor
  · intro inst_after report row_id cid hok hmem
    rcases reify_and_promote_sos1_internal hwf request hok with ⟨_, _, _, hinf, _⟩
    have hnf := hinf (row_id, .Infeasible cid) hmem cid rfl
    exact ⟨hnf, not_activeFeasible_of_not_fullFeasible hnf⟩
  · intro inf hok
    have hnf := reify_and_promote_sos1_internal hwf request hok
    exact ⟨hnf, not_activeFeasible_of_not_fullFeasible hnf⟩

end OmmxCore.Proofs
