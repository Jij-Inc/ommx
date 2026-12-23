import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.OrderedMap
import Proofs.Linear
import Proofs.OneHotPlan

/-! Native SOS1 candidate validation. -/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-! ## Section 1: Exact `Bound.intersection`, `DecisionVariable.clip_bound_exact`, and clone helpers -/

theorem bound_clone_rat_eq (b : bound.Bound ℚ) :
    bound.Bound.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst b = ok b := by
  unfold bound.Bound.Insts.CoreCloneClone.clone
  cases b with
  | mk lo hi => cases lo <;> cases hi <;> simp

theorem orderedMap_clone_bound_eq {K : Type} (cK : core.clone.Clone K)
    (m : collections.OrderedMap K (bound.Bound ℚ)) :
    collections.OrderedMap.Insts.CoreCloneClone.clone cK
      (bound.Bound.Insts.CoreCloneClone ratScalar.corecloneCloneInst) m = ok m := by
  unfold collections.OrderedMap.Insts.CoreCloneClone.clone
  rcases m with ⟨l, hs⟩
  induction l with
  | nil => rfl
  | cons hd tl ih =>
    rcases hd with ⟨k, v⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    unfold collections.cloneEntries
    simp only [bound.Bound.Insts.CoreCloneClone, bound_clone_rat_eq, bind_ok]
    rw [ih htl, bind_ok]
    congr 1
    cases tl with
    | nil => rfl
    | cons hd2 tl2 =>
      have hlt := hhd hd2 List.mem_cons_self
      simp [mapInsertList, hlt]

theorem orderedMap_clone_varid_eq {K : Type} (cK : core.clone.Clone K)
    (m : collections.OrderedMap K id.VariableID) :
    collections.OrderedMap.Insts.CoreCloneClone.clone cK
      id.VariableID.Insts.CoreCloneClone m = ok m := by
  unfold collections.OrderedMap.Insts.CoreCloneClone.clone
  rcases m with ⟨l, hs⟩
  induction l with
  | nil => rfl
  | cons hd tl ih =>
    rcases hd with ⟨k, v⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    unfold collections.cloneEntries
    simp only [id.VariableID.Insts.CoreCloneClone, id.VariableID.Insts.CoreCloneClone.clone, bind_ok]
    rw [ih htl, bind_ok]
    congr 1
    cases tl with
    | nil => rfl
    | cons hd2 tl2 =>
      have hlt := hhd hd2 List.mem_cons_self
      simp [mapInsertList, hlt]

theorem orderedMap_clone_claim_eq {K : Type} (cK : core.clone.Clone K)
    (m : collections.OrderedMap K sos1_promotion.Sos1BigMSelectorClaim) :
    collections.OrderedMap.Insts.CoreCloneClone.clone cK
      sos1_promotion.Sos1BigMSelectorClaim.Insts.CoreCloneClone m = ok m := by
  unfold collections.OrderedMap.Insts.CoreCloneClone.clone
  rcases m with ⟨l, hs⟩
  induction l with
  | nil => rfl
  | cons hd tl ih =>
    rcases hd with ⟨k, v⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    unfold collections.cloneEntries
    have hcl : sos1_promotion.Sos1BigMSelectorClaim.Insts.CoreCloneClone.clone v = ok v := by
      unfold sos1_promotion.Sos1BigMSelectorClaim.Insts.CoreCloneClone.clone
      cases v <;> rfl
    simp only [sos1_promotion.Sos1BigMSelectorClaim.Insts.CoreCloneClone, hcl, bind_ok]
    rw [ih htl, bind_ok]
    congr 1
    cases tl with
    | nil => rfl
    | cons hd2 tl2 =>
      have hlt := hhd hd2 List.mem_cons_self
      simp [mapInsertList, hlt]

theorem sos1Candidate_clone_eq (c : sos1_promotion.Sos1Candidate ℚ) :
    sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst c =
      ok c := by
  unfold sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone
  simp only [orderedMap_clone_bound_eq, orderedMap_clone_varid_eq,
    collections.OrderedSet.Insts.CoreCloneClone.clone, sos1Constraint_clone_eq_ok, bind_ok]

theorem bound_intersection_some_spec {b1 b2 b : bound.Bound ℚ}
    (h : bound.Bound.intersection ratScalar b1 b2 = ok (some b)) :
    ValidBound b ∧ ∀ v, BoundHolds b v ↔ BoundHolds b1 v ∧ BoundHolds b2 v := by
  rcases b1 with ⟨l1, u1⟩; rcases b2 with ⟨l2, u2⟩
  unfold bound.Bound.intersection at h
  cases l1 <;> cases l2 <;> cases u1 <;> cases u2 <;>
    simp only [ratScalar_clone, ratScalar_le_ref, bind_ok] at h
  · have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
    exact ⟨trivial, fun _ => by simp only [BoundHolds]; tauto⟩
  · have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
    exact ⟨trivial, fun _ => by simp only [BoundHolds]; tauto⟩
  · have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
    exact ⟨trivial, fun _ => by simp only [BoundHolds]; tauto⟩
  · rename_i a1 a2
    by_cases hle : a1 ≤ a2
    · simp only [hle, decide_true, ↓reduceIte, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨trivial, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨trivial, hv.2⟩, ⟨trivial, le_trans hv.2 hle⟩⟩, fun hv => ⟨trivial, hv.1.2⟩⟩⟩
    · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      have hlt : a2 ≤ a1 := le_of_not_ge hle
      exact ⟨trivial, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨trivial, le_trans hv.2 hlt⟩, ⟨trivial, hv.2⟩⟩, fun hv => ⟨trivial, hv.2.2⟩⟩⟩
  · have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
    exact ⟨trivial, fun _ => by simp only [BoundHolds]; tauto⟩
  · rename_i l2 u2
    by_cases hle : l2 ≤ u2
    · simp only [hle, decide_true, ↓reduceIte] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨hle, fun _ => by simp only [BoundHolds]; tauto⟩
    · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l2 u1
    by_cases hle : l2 ≤ u1
    · simp only [hle, decide_true, ↓reduceIte] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨hle, fun _ => by simp only [BoundHolds]; tauto⟩
    · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l2 u1 u2
    by_cases hu : u1 ≤ u2
    · simp only [hu, decide_true, ↓reduceIte, bind_ok] at h
      by_cases hlu : l2 ≤ u1
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨trivial, hv.2⟩, ⟨hv.1, le_trans hv.2 hu⟩⟩, fun hv => ⟨hv.2.1, hv.1.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · simp only [hu, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
      have hlt : u2 ≤ u1 := le_of_not_ge hu
      by_cases hlu : l2 ≤ u2
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨trivial, le_trans hv.2 hlt⟩, ⟨hv.1, hv.2⟩⟩, fun hv => ⟨hv.2.1, hv.2.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
    exact ⟨trivial, fun _ => by simp only [BoundHolds]; tauto⟩
  · rename_i l1 u2
    by_cases hle : l1 ≤ u2
    · simp only [hle, decide_true, ↓reduceIte] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨hle, fun _ => by simp only [BoundHolds]; tauto⟩
    · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l1 u1
    by_cases hle : l1 ≤ u1
    · simp only [hle, decide_true, ↓reduceIte] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨hle, fun _ => by simp only [BoundHolds]; tauto⟩
    · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l1 u1 u2
    by_cases hu : u1 ≤ u2
    · simp only [hu, decide_true, ↓reduceIte, bind_ok] at h
      by_cases hlu : l1 ≤ u1
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, hv.2⟩, ⟨trivial, le_trans hv.2 hu⟩⟩, fun hv => ⟨hv.1.1, hv.1.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · simp only [hu, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
      have hlt : u2 ≤ u1 := le_of_not_ge hu
      by_cases hlu : l1 ≤ u2
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, le_trans hv.2 hlt⟩, ⟨trivial, hv.2⟩⟩, fun hv => ⟨hv.1.1, hv.2.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l1 l2
    by_cases hl : l1 ≤ l2
    · simp only [hl, decide_true, ↓reduceIte, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨trivial, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨le_trans hl hv.1, trivial⟩, ⟨hv.1, trivial⟩⟩, fun hv => ⟨hv.2.1, trivial⟩⟩⟩
    · simp only [hl, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      have hlt : l2 ≤ l1 := le_of_not_ge hl
      exact ⟨trivial, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, trivial⟩, ⟨le_trans hlt hv.1, trivial⟩⟩, fun hv => ⟨hv.1.1, trivial⟩⟩⟩
  · rename_i l1 l2 u2
    by_cases hl : l1 ≤ l2
    · simp only [hl, decide_true, ↓reduceIte, bind_ok] at h
      by_cases hlu : l2 ≤ u2
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨le_trans hl hv.1, trivial⟩, ⟨hv.1, hv.2⟩⟩, fun hv => ⟨hv.2.1, hv.2.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · simp only [hl, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
      have hlt : l2 ≤ l1 := le_of_not_ge hl
      by_cases hlu : l1 ≤ u2
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, trivial⟩, ⟨le_trans hlt hv.1, hv.2⟩⟩, fun hv => ⟨hv.1.1, hv.2.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l1 l2 u1
    by_cases hl : l1 ≤ l2
    · simp only [hl, decide_true, ↓reduceIte, bind_ok] at h
      by_cases hlu : l2 ≤ u1
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨le_trans hl hv.1, hv.2⟩, ⟨hv.1, trivial⟩⟩, fun hv => ⟨hv.2.1, hv.1.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · simp only [hl, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
      have hlt : l2 ≤ l1 := le_of_not_ge hl
      by_cases hlu : l1 ≤ u1
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, hv.2⟩, ⟨le_trans hlt hv.1, trivial⟩⟩, fun hv => ⟨hv.1.1, hv.1.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
  · rename_i l1 l2 u1 u2
    by_cases hl : l1 ≤ l2 <;> by_cases hu : u1 ≤ u2 <;>
      simp only [hl, hu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok] at h
    · by_cases hlu : l2 ≤ u1
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨le_trans hl hv.1, hv.2⟩, ⟨hv.1, le_trans hv.2 hu⟩⟩, fun hv => ⟨hv.2.1, hv.1.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · have htu : u2 ≤ u1 := le_of_not_ge hu
      by_cases hlu : l2 ≤ u2
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨le_trans hl hv.1, le_trans hv.2 htu⟩, ⟨hv.1, hv.2⟩⟩, fun hv => ⟨hv.2.1, hv.2.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · have htl : l2 ≤ l1 := le_of_not_ge hl
      by_cases hlu : l1 ≤ u1
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, hv.2⟩, ⟨le_trans htl hv.1, le_trans hv.2 hu⟩⟩, fun hv => ⟨hv.1.1, hv.1.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h
    · have htl : l2 ≤ l1 := le_of_not_ge hl
      have htu : u2 ≤ u1 := le_of_not_ge hu
      by_cases hlu : l1 ≤ u2
      · simp only [hlu, decide_true, ↓reduceIte] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨hlu, fun v => by simp only [BoundHolds]; exact ⟨fun hv => ⟨⟨hv.1, le_trans hv.2 htu⟩, ⟨le_trans htl hv.1, hv.2⟩⟩, fun hv => ⟨hv.1.1, hv.2.2⟩⟩⟩
      · simp only [hlu, decide_false, Bool.false_eq_true, ↓reduceIte] at h; cases ok_eq_ok_iff.mp h

private theorem rat_eq_int_of_den_one {v : ℚ} (hd : v.den = 1) : (v.num : ℚ) = v := by
  simpa [hd] using (Rat.num_div_den v)

private theorem int_le_floor_of_den_one {v u : ℚ} (hd : v.den = 1) (hle : v ≤ u) :
    v ≤ ((⌊u⌋ : ℤ) : ℚ) := by
  have hv : (v.num : ℚ) = v := rat_eq_int_of_den_one hd
  rw [← hv] at hle ⊢
  exact_mod_cast Int.le_floor.mpr hle

private theorem neg_floor_neg_le_of_den_one {v l : ℚ} (hd : v.den = 1) (hle : l ≤ v) :
    -(((⌊-l⌋ : ℤ) : ℚ)) ≤ v := by
  have hv : ((-v.num : ℤ) : ℚ) = -v := by
    push_cast; rw [rat_eq_int_of_den_one hd]
  have h1 : (-v.num : ℤ) ≤ ⌊-l⌋ := Int.le_floor.mpr (by rw [hv]; linarith)
  have h2 : ((-v.num : ℤ) : ℚ) ≤ ((⌊-l⌋ : ℤ) : ℚ) := by exact_mod_cast h1
  rw [hv] at h2; linarith

private theorem integer_bound_exact_some_spec {interval b : bound.Bound ℚ}
    (h : decision_variable.integer_bound_exact ratScalar interval = ok (some b)) :
    ValidBound b ∧
    (∀ v, BoundHolds b v → BoundHolds interval v) ∧
    (∀ v, v.den = 1 → BoundHolds interval v → BoundHolds b v) := by
  rcases interval with ⟨lo, hi⟩
  unfold decision_variable.integer_bound_exact bound.Bound.impl.lower bound.Bound.impl.upper at h
  have hite : ∀ q : ℚ, (if decide (q = 0) = true then ok (0 : ℚ) else ok q) = ok q := by
    intro q; by_cases hq : q = 0 <;> simp [hq]
  cases lo with
  | none =>
    cases hi with
    | none =>
      simp only [bound_new_rat, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨trivial, fun _ hv => hv, fun _ _ hv => hv⟩
    | some u =>
      simp only [ratScalar_floor_ref, ratScalar_is_zero, ratScalar_zero, hite,
        bound_new_rat, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      refine ⟨trivial, fun v hv => ⟨trivial, le_trans hv.2 (Int.floor_le u)⟩,
        fun v hd hv => ⟨trivial, int_le_floor_of_den_one hd hv.2⟩⟩
  | some l =>
    cases hi with
    | none =>
      simp only [ratScalar_neg_ref, ratScalar_floor_ref, ratScalar_is_zero, ratScalar_zero,
        hite, bound_new_rat, bind_ok] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      have hfl : l ≤ -((⌊-l⌋ : ℤ) : ℚ) := by have := Int.floor_le (-l); linarith
      refine ⟨trivial, fun v hv => ⟨le_trans hfl hv.1, trivial⟩,
        fun v hd hv => ⟨neg_floor_neg_le_of_den_one hd hv.1, trivial⟩⟩
    | some u =>
      simp only [ratScalar_neg_ref, ratScalar_floor_ref, ratScalar_is_zero, ratScalar_zero,
        hite, bound_new_rat, bind_ok] at h
      by_cases hle : -((⌊-l⌋ : ℤ) : ℚ) ≤ ((⌊u⌋ : ℤ) : ℚ)
      · simp only [hle, ↓reduceIte, bind_ok] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        have hfl : l ≤ -((⌊-l⌋ : ℤ) : ℚ) := by have := Int.floor_le (-l); linarith
        refine ⟨hle, fun v hv => ⟨le_trans hfl hv.1, le_trans hv.2 (Int.floor_le u)⟩,
          fun v hd hv => ⟨neg_floor_neg_le_of_den_one hd hv.1, int_le_floor_of_den_one hd hv.2⟩⟩
      · simp only [hle, ↓reduceIte, bind_ok] at h; cases ok_eq_ok_iff.mp h

theorem clip_bound_exact_some_spec {dv : decision_variable.DecisionVariable ℚ}
    {interval b : bound.Bound ℚ}
    (h : decision_variable.DecisionVariable.clip_bound_exact ratScalar dv interval = ok (some b)) :
    ValidBound b ∧
    (Sos1MemberKind dv.kind → ∀ v, BoundHolds b v → BoundHolds dv.bound v) ∧
    (Sos1MemberKind dv.kind → ∀ v, DomainHolds dv v →
      BoundHolds interval v →
      BoundHolds b v) := by
  unfold decision_variable.DecisionVariable.clip_bound_exact at h
  rcases bind_eq_ok h with ⟨oint, hoint, h⟩
  cases oint with
  | none => cases ok_eq_ok_iff.mp h
  | some inter =>
    have ⟨hinter_val, hinter_iff⟩ := bound_intersection_some_spec hoint
    unfold decision_variable.Kind.consistent_bound_exact at h
    cases hk : dv.kind with
    | Continuous =>
      rw [hk] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      refine ⟨hinter_val, fun _ v hv => ((hinter_iff v).mp hv).1, fun _ v hd hi => ?_⟩
      simp only [DomainHolds, hk] at hd
      exact (hinter_iff v).mpr ⟨hd, hi⟩
    | Integer =>
      rw [hk] at h
      have ⟨hb_val, hb_to, hb_from⟩ := integer_bound_exact_some_spec h
      refine ⟨hb_val, fun _ v hv => ((hinter_iff v).mp (hb_to v hv)).1, fun _ v hd hi => ?_⟩
      simp only [DomainHolds, hk] at hd
      exact hb_from v hd.1 ((hinter_iff v).mpr ⟨hd.2, hi⟩)
    | Binary =>
      rw [hk] at h
      unfold bound.Bound.of_binary at h
      simp only [ratScalar_zero, ratScalar_one, bind_ok] at h
      rcases bind_eq_ok h with ⟨obin, hobin, h⟩
      cases obin with
      | none => cases ok_eq_ok_iff.mp h
      | some inter2 =>
        have ⟨_, hinter2_iff⟩ := bound_intersection_some_spec hobin
        have ⟨hb_val, hb_to, hb_from⟩ := integer_bound_exact_some_spec h
        refine ⟨hb_val, fun _ v hv => ((hinter_iff v).mp ((hinter2_iff v).mp (hb_to v hv)).1).1,
          fun _ v hd hi => ?_⟩
        simp only [DomainHolds, hk] at hd
        have hden : v.den = 1 := by rcases hd.1 with rfl | rfl <;> rfl
        have hbin : BoundHolds { lower := some 0, upper := some 1 } v := by
          rcases hd.1 with rfl | rfl <;> simp [BoundHolds]
        exact hb_from v hden ((hinter2_iff v).mpr ⟨(hinter_iff v).mpr ⟨hd.2, hi⟩, hbin⟩)
    | SemiContinuous =>
      rw [hk] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨hinter_val, fun hs => by simp [Sos1MemberKind] at hs,
        fun hs => by simp [Sos1MemberKind] at hs⟩
    | SemiInteger =>
      rw [hk] at h
      rcases bind_eq_ok h with ⟨oi, hoi, h⟩
      cases oi with
      | none =>
        simp only [bound_zero_rat, bind_ok] at h
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        exact ⟨by simp [ValidBound], fun hs => by simp [Sos1MemberKind] at hs,
          fun hs => by simp [Sos1MemberKind] at hs⟩
      | some b0 =>
        have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
        have ⟨hb_val, _, _⟩ := integer_bound_exact_some_spec hoi
        exact ⟨hb_val, fun hs => by simp [Sos1MemberKind] at hs,
          fun hs => by simp [Sos1MemberKind] at hs⟩
    | FiniteDomain =>
      rw [hk] at h
      have hb := Option.some.inj (ok_eq_ok_iff.mp h); subst hb
      exact ⟨hinter_val, fun _ v hv => ((hinter_iff v).mp hv).1,
        fun _ v hd hi => (hinter_iff v).mpr ⟨by simpa [DomainHolds, hk] using hd, hi⟩⟩

theorem instance_clip_variable_bound_sound (inst : instance.Instance ℚ) :
    ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar).clip_variable_bound
        inst v interval = ok (some b) →
      ∀ x, FullFeasible inst x → BoundHolds interval (x v) → BoundHolds b (x v) := by
  intro v dv interval b hdv hfd h x hf hint
  unfold instance.Instance.Insts.Ommx_corePromotionPromotionView
    instance.Instance.Insts.Ommx_corePromotionPromotionView.clip_variable_bound
    collections.OrderedMap.get at h
  simp only [variableID_raw_id, bind_ok] at h
  rw [(mapLookup_eq_some_iff inst.decision_variables.sorted v dv).mpr hdv] at h
  dsimp only at h
  exact (clip_bound_exact_some_spec h).2.2 (by simp [Sos1MemberKind, hfd])
    (x v) (hf.1 (v, dv) hdv) hint

/-! ## Section 2: Native SOS1 Big-M candidate validation -/

private theorem equality_ne_le_zero_spec (e : constraint.Equality) :
    ∃ b, core.cmp.PartialEq.ne.trait_default
        constraint.Equality.Insts.CoreCmpPartialEqEquality e .LessThanOrEqualToZero = ok b ∧
      (b = true ↔ e ≠ .LessThanOrEqualToZero) := by
  unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
  cases e with
  | EqualToZero =>
    exact ⟨true, by simp [constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant], by simp⟩
  | LessThanOrEqualToZero =>
    exact ⟨false, by simp [constraint.Equality.Insts.CoreCmpPartialEqEquality.eq,
      constraint.Equality.read_discriminant], by simp⟩

private theorem evalTerms_two_entries {l : List (Std.U64 × ℚ)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val))
    {k1 k2 : Std.U64} {v1 v2 : ℚ} (hne : k1 ≠ k2)
    (h1 : (k1, v1) ∈ l) (h2 : (k2, v2) ∈ l) (hlen : l.length = 2)
    (x : Assignment) :
    evalTerms l x = v1 * x k1 + v2 * x k2 := by
  cases l with
  | nil => simp at hlen
  | cons p1 rest =>
    cases rest with
    | nil => simp at hlen
    | cons p2 rest2 =>
      cases rest2 with
      | cons _ _ => simp at hlen
      | nil =>
        rcases List.pairwise_cons.mp hs with ⟨hhd, _⟩
        have hp12 : p1.1 ≠ p2.1 := fun heq => by
          have := hhd p2 List.mem_cons_self; rw [heq] at this; exact Nat.lt_irrefl _ this
        simp only [List.mem_cons, List.not_mem_nil, or_false] at h1 h2
        rcases h1 with h1 | h1 <;> rcases h2 with h2 | h2
        · exact absurd (Prod.mk.inj (h1.trans h2.symm)).1 hne
        · rw [← h1, ← h2]; simp [evalTerms_cons, evalTerms_nil]
        · rw [← h1, ← h2]; simp [evalTerms_cons, evalTerms_nil]; ring
        · exact absurd (Prod.mk.inj (h1.trans h2.symm)).1 hne

private theorem sos1_link_coefficients_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {link_cid : id.ConstraintID} {member selector : id.VariableID}
    {side : sos1_promotion.Sos1LinkSide} {a b : ℚ}
    (hne : member ≠ selector)
    (hok : sos1_promotion.sos1_link_coefficients ratScalar pvInst view link_cid member selector side =
      ok (.Ok (a, b))) :
    ∃ c, (link_cid, c) ∈ inst.constraints.entries ∧
      (side = .Upper → 0 < a) ∧
      (side = .Lower → a < 0) ∧
      b < 0 ∧
      (∀ x, ConstraintHolds c x ↔ a * x member + b * x selector ≤ 0) := by
  unfold sos1_promotion.sos1_link_coefficients at hok
  have hrow := hvc.2.2.2.1 link_cid
  cases hlu : mapLookup link_cid inst.constraints.entries with
  | none =>
    rw [hlu] at hrow
    rcases hrow with hmiss | ⟨eq, hnl⟩
    · rw [hmiss, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
    · rw [hnl, bind_ok] at hok
      dsimp only at hok
      rcases equality_ne_le_zero_spec eq with ⟨bn, hbn, _⟩
      rw [hbn, bind_ok] at hok
      cases bn <;> simp at hok
  | some c =>
    rw [hlu] at hrow
    have hc_mem : (link_cid, c) ∈ inst.constraints.entries :=
      (mapLookup_eq_some_iff inst.constraints.sorted link_cid c).mp hlu
    rw [hrow, bind_ok] at hok
    dsimp only at hok
    unfold constraint.Constraint.impl.equality at hok
    rcases equality_ne_le_zero_spec c.equality with ⟨bne, hbne_eq, hbne_iff⟩
    rw [bind_ok, hbne_eq, bind_ok] at hok
    cases bne with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      have hce : c.equality = .LessThanOrEqualToZero := by
        by_contra h; exact Bool.false_ne_true (hbne_iff.mpr h)
      rw [if_neg (by decide)] at hok
      unfold constraint.Constraint.impl.function linear.Linear.impl.terms
        collections.OrderedMap.get at hok
      simp only [variableID_raw_id, bind_ok] at hok
      cases hlu_m : mapLookup member c.function.terms.entries with
      | none => rw [hlu_m] at hok; cases ok_eq_ok_iff.mp hok
      | some cm =>
        rw [hlu_m] at hok
        simp only [coeff_value_rat, ratScalar_clone, bind_ok] at hok
        cases hlu_s : mapLookup selector c.function.terms.entries with
        | none => rw [hlu_s] at hok; cases ok_eq_ok_iff.mp hok
        | some cs =>
          rw [hlu_s] at hok; dsimp only at hok
          rcases bind_eq_ok hok with ⟨tlen, htlen, hok⟩
          unfold collections.OrderedMap.len at htlen
          split_ifs at htlen with hsz
          · have htlen_val : tlen.val = c.function.terms.entries.length := by
              have := ok_eq_ok_iff.mp htlen; rw [← this]; simp [UScalar.ofNat]
            by_cases h2 : tlen ≠ 2#usize
            · have h2b : (tlen != 2#usize) = true := bne_iff_ne.mpr h2
              rw [h2b, if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
            · push Not at h2
              have hlen2 : c.function.terms.entries.length = 2 := by
                rw [← htlen_val, h2]; rfl
              have h2b : (tlen != 2#usize) = false := bne_eq_false_iff_eq.mpr h2
              rw [h2b, if_neg (by decide)] at hok
              unfold linear.Linear.constant_term at hok
              simp only [ratScalar_is_zero, bind_ok] at hok
              by_cases hc0 : c.function.constant = 0
              · simp only [hc0, decide_true, ↓reduceIte] at hok
                have hup_lo :
                    (side = .Upper → 0 < cm) ∧ (side = .Lower → cm < 0) ∧
                    cs < 0 ∧ cm = a ∧ cs = b := by
                  rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
                  have hsign : (side = .Upper → 0 < cm) ∧ (side = .Lower → cm < 0) ∧ b2 = true := by
                    cases b2 with
                    | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
                    | true =>
                      unfold sos1_promotion.Sos1LinkSide.member_coefficient_has_expected_sign at hb2
                      cases side with
                      | Upper =>
                        simp only [ratScalar_zero, ratScalar_lt_ref, bind_ok] at hb2
                        have hpos : 0 < cm := of_decide_eq_true (ok_eq_ok_iff.mp hb2)
                        exact ⟨fun _ => hpos, (fun h => by cases h), rfl⟩
                      | Lower =>
                        simp only [ratScalar_zero, ratScalar_lt_ref, bind_ok] at hb2
                        have hneg : cm < 0 := of_decide_eq_true (ok_eq_ok_iff.mp hb2)
                        exact ⟨(fun h => by cases h), fun _ => hneg, rfl⟩
                  rcases hsign with ⟨hup, hlo, rfl⟩
                  rw [if_pos rfl] at hok
                  simp only [ratScalar_zero, ratScalar_lt_ref, bind_ok] at hok
                  by_cases hbneg : cs < 0
                  · simp only [hbneg, decide_true, ↓reduceIte, ratScalar_abs_ref, ratScalar_neg_ref,
                      ratScalar_div_outward_upper, ratScalar_is_finite, bind_ok] at hok
                    have hcm_ne : cm ≠ 0 := by
                      cases side with
                      | Upper => exact ne_of_gt (hup rfl)
                      | Lower => exact ne_of_lt (hlo rfl)
                    have habs_pos : 0 < |cm| := abs_pos.mpr hcm_ne
                    have hdiv_pos : 0 < (-cs) / |cm| := div_pos (by linarith) habs_pos
                    simp only [habs_pos, ↓reduceIte, Bool.false_eq_true, hdiv_pos,
                      decide_true] at hok
                    have hp := ok_eq_ok_iff.mp hok
                    injection hp with hp
                    rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
                    exact ⟨hup, hlo, hbneg, rfl, rfl⟩
                  · simp only [hbneg, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                    cases ok_eq_ok_iff.mp hok
                rcases hup_lo with ⟨hup, hlo, hbneg, rfl, rfl⟩
                refine ⟨c, hc_mem, hup, hlo, hbneg, fun x => ?_⟩
                have hm_mem := (mapLookup_eq_some_iff c.function.terms.sorted member cm).mp hlu_m
                have hs_mem := (mapLookup_eq_some_iff c.function.terms.sorted selector cs).mp hlu_s
                simp only [ConstraintHolds, EqualityHolds, hce, evalLinear_eq, hc0, add_zero]
                rw [evalTerms_two_entries c.function.terms.sorted hne hm_mem hs_mem hlen2 x]
              · simp only [hc0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                cases ok_eq_ok_iff.mp hok
          · exact absurd htlen (by simp)

private theorem setInsertList_fst_eq_true_not_mem {l : List Std.U64}
    (hs : l.Pairwise (fun a b => a.val < b.val)) (k : Std.U64)
    (h : (setInsertList k l).1 = true) : k ∉ l := by
  induction l with
  | nil => simp
  | cons a rest ih =>
    rcases List.pairwise_cons.mp hs with ⟨ha, hrest⟩
    unfold setInsertList at h
    by_cases hlt : k.val < a.val
    · simp only [hlt, ↓reduceIte] at h
      intro hmem
      rcases List.mem_cons.mp hmem with rfl | hmem'
      · exact Nat.lt_irrefl _ hlt
      · exact Nat.lt_asymm hlt (ha k hmem')
    · simp only [hlt, ↓reduceIte] at h
      by_cases heq : a = k
      · simp [heq] at h
      · simp only [heq, ↓reduceIte] at h
        intro hmem
        rcases List.mem_cons.mp hmem with rfl | hmem'
        · exact heq rfl
        · exact ih hrest h hmem'

private theorem mapLookup_mapInsertList {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val))
    (k : Std.U64) (v : V)
    (hs' : (mapInsertList k v l).2.Pairwise (fun a b => a.1.val < b.1.val))
    (k' : Std.U64) :
    mapLookup k' (mapInsertList k v l).2 = if k' = k then some v else mapLookup k' l := by
  by_cases hkk' : k' = k
  · subst hkk'
    rw [if_pos rfl]
    exact (mapLookup_eq_some_iff hs' k' v).mpr
      ((mapInsertList_mem_iff hs k' v (k', v)).mpr (Or.inl rfl))
  · rw [if_neg hkk']
    cases hlu : mapLookup k' l with
    | some v' =>
      have hmem := (mapLookup_eq_some_iff hs k' v').mp hlu
      exact (mapLookup_eq_some_iff hs' k' v').mpr
        ((mapInsertList_mem_iff hs k v (k', v')).mpr (Or.inr ⟨hmem, hkk'⟩))
    | none =>
      cases hlu2 : mapLookup k' (mapInsertList k v l).2 with
      | none => rfl
      | some v' =>
        exfalso
        have hmem := (mapLookup_eq_some_iff hs' k' v').mp hlu2
        rcases (mapInsertList_mem_iff hs k v (k', v')).mp hmem with heq | ⟨hmem_old, _⟩
        · exact hkk' (Prod.mk.inj heq).1
        · have := (mapLookup_eq_some_iff hs k' v').mpr hmem_old
          rw [hlu] at this; cases this

private theorem kind_ne_binary_iff (k : decision_variable.Kind) :
    ∃ b, core.cmp.PartialEq.ne.trait_default
        decision_variable.Kind.Insts.CoreCmpPartialEqKind k .Binary = ok b ∧
      (b = true ↔ k ≠ .Binary) := by
  unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
  cases k with
  | Binary =>
    exact ⟨false, by simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
      decision_variable.Kind.read_discriminant], by simp⟩
  | Continuous =>
    exact ⟨true, by simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
      decision_variable.Kind.read_discriminant], by simp⟩
  | Integer =>
    exact ⟨true, by simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
      decision_variable.Kind.read_discriminant], by simp⟩
  | SemiContinuous =>
    exact ⟨true, by simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
      decision_variable.Kind.read_discriminant], by simp⟩
  | SemiInteger =>
    exact ⟨true, by simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
      decision_variable.Kind.read_discriminant], by simp⟩
  | FiniteDomain =>
    exact ⟨true, by simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
      decision_variable.Kind.read_discriminant], by simp⟩

private theorem tighten_one_link_side_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {link_id : Option id.ConstraintID} {member selector : id.VariableID}
    {member_kind : decision_variable.Kind} {sel_upper : ℚ}
    {side : sos1_promotion.Sos1LinkSide} {lo0 hi0 lo1 hi1 : Option ℚ}
    (hne : member ≠ selector)
    (hok : sos1_promotion.tighten_one_link_side ratScalar pvInst view link_id member selector
      member_kind sel_upper side lo0 hi0 = ok (.Ok (lo1, hi1))) :
    (∀ x, FullFeasible inst x →
      (member_kind = .Integer → (x member).den = 1) →
      (x selector = 0 ∨ x selector = 1) →
      x selector ≤ sel_upper →
      BoundHolds { lower := lo0, upper := hi0 } (x member) →
      BoundHolds { lower := lo1, upper := hi1 } (x member)) ∧
    (0 ≤ sel_upper →
      (side = .Upper → lo1 = lo0 ∧
        (hi1 = hi0 ∨ ∃ u, hi1 = some u ∧ 0 ≤ u ∧ ∀ cur, hi0 = some cur → u ≤ cur)) ∧
      (side = .Lower → hi1 = hi0 ∧
        (lo1 = lo0 ∨ ∃ l, lo1 = some l ∧ l ≤ 0 ∧ ∀ cur, lo0 = some cur → cur ≤ l))) := by
  unfold sos1_promotion.tighten_one_link_side at hok
  cases link_id with
  | none =>
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp
    rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
    exact ⟨fun _ _ _ _ _ h => h, fun _ => ⟨fun _ => ⟨rfl, Or.inl rfl⟩, fun _ => ⟨rfl, Or.inl rfl⟩⟩⟩
  | some link_cid =>
    rcases bind_eq_ok hok with ⟨rcoef, hrcoef, hok⟩
    cases rcoef with
    | Err _ =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
      cases ok_eq_ok_iff.mp hok
    | Ok ab =>
      rcases ab with ⟨a0, b0⟩
      rcases sos1_link_coefficients_spec pvInst view inst hvc hne hrcoef with
        ⟨c, hc_mem, hup, hlo, hbneg, hc_iff⟩
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨b1, hb1, hok⟩
      rw [ratScalar_is_zero] at hb1
      have hb1_eq : b1 = decide (sel_upper = 0) := (ok_eq_ok_iff.mp hb1).symm
      subst hb1_eq
      by_cases hsu0 : sel_upper = 0
      · simp only [hsu0, decide_true, ↓reduceIte, ratScalar_zero, ratScalar_neg_ref, bind_ok] at hok
        cases side with
        | Upper =>
          have hstep : (∀ v, BoundHolds { lower := lo0, upper := hi0 } v → v ≤ 0 →
              BoundHolds { lower := lo1, upper := hi1 } v) ∧
            lo1 = lo0 ∧ (hi1 = hi0 ∨ (hi1 = some 0 ∧ ∀ cur, hi0 = some cur → 0 ≤ cur)) := by
            cases hi0 with
            | none =>
              have hp := ok_eq_ok_iff.mp hok; injection hp with hp
              rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
              exact ⟨fun _ h0 hv => ⟨h0.1, hv⟩, rfl, Or.inr ⟨rfl, fun _ hc => by cases hc⟩⟩
            | some cur =>
              simp only [ratScalar_le_ref, bind_ok] at hok
              by_cases hle : cur ≤ 0
              · simp only [hle, decide_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩; exact ⟨fun _ h0 _ => h0, rfl, Or.inl rfl⟩
              · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
                exact ⟨fun _ h0 hv => ⟨h0.1, hv⟩, rfl,
                  Or.inr ⟨rfl, fun _ hc => by cases hc; exact le_of_not_ge hle⟩⟩
          rcases hstep with ⟨happly, hlo_eq, hhi_disj⟩
          refine ⟨fun x hf _ hbin hle hbh => happly (x member) hbh ?_,
            fun _ => ⟨fun _ => ⟨hlo_eq, hhi_disj.imp id (fun ⟨heq, hle⟩ => ⟨0, heq, le_rfl, hle⟩)⟩,
              fun h => by cases h⟩⟩
          have hxs0 : x selector = 0 := by
            rcases hbin with h0 | h1
            · exact h0
            · rw [h1, hsu0] at hle; linarith
          have hch : a0 * x member + b0 * x selector ≤ 0 :=
            (hc_iff x).mp (hf.2.2.2.1 (link_cid, c) hc_mem)
          rw [hxs0, mul_zero, add_zero] at hch
          have ha := hup rfl
          by_contra hlt; push Not at hlt
          have : 0 < a0 * x member := mul_pos ha hlt; linarith
        | Lower =>
          have hstep : (∀ v, BoundHolds { lower := lo0, upper := hi0 } v → 0 ≤ v →
              BoundHolds { lower := lo1, upper := hi1 } v) ∧
            hi1 = hi0 ∧ (lo1 = lo0 ∨ (lo1 = some 0 ∧ ∀ cur, lo0 = some cur → cur ≤ 0)) := by
            cases lo0 with
            | none =>
              have hp := ok_eq_ok_iff.mp hok; injection hp with hp
              rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
              exact ⟨fun _ h0 hv => ⟨hv, h0.2⟩, rfl, Or.inr ⟨rfl, fun _ hc => by cases hc⟩⟩
            | some cur =>
              simp only [ratScalar_le_ref, bind_ok, neg_zero] at hok
              by_cases hle : (0 : ℚ) ≤ cur
              · simp only [hle, decide_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩; exact ⟨fun _ h0 _ => h0, rfl, Or.inl rfl⟩
              · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
                exact ⟨fun _ h0 hv => ⟨hv, h0.2⟩, rfl,
                  Or.inr ⟨rfl, fun _ hc => by cases hc; exact le_of_not_ge hle⟩⟩
          rcases hstep with ⟨happly, hhi_eq, hlo_disj⟩
          refine ⟨fun x hf _ hbin hle hbh => happly (x member) hbh ?_,
            fun _ => ⟨(fun h => by cases h),
              fun _ => ⟨hhi_eq, hlo_disj.imp id (fun ⟨heq, hle⟩ => ⟨0, heq, le_rfl, hle⟩)⟩⟩⟩
          have hxs0 : x selector = 0 := by
            rcases hbin with h0 | h1
            · exact h0
            · rw [h1, hsu0] at hle; linarith
          have hch : a0 * x member + b0 * x selector ≤ 0 :=
            (hc_iff x).mp (hf.2.2.2.1 (link_cid, c) hc_mem)
          rw [hxs0, mul_zero, add_zero] at hch
          have ha := hlo rfl
          by_contra hlt; push Not at hlt
          have : 0 < a0 * x member := mul_pos_of_neg_of_neg ha (by linarith); linarith
      · simp only [hsu0, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_neg_ref,
          ratScalar_mul_ref, ratScalar_abs_ref, bind_ok] at hok
        have ha_ne : a0 ≠ 0 := by
          cases side with
          | Upper => exact ne_of_gt (hup rfl)
          | Lower => exact ne_of_lt (hlo rfl)
        have habs_pos : 0 < |a0| := abs_pos.mpr ha_ne
        have hfk : ∃ fl : Bool,
            decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq member_kind .Integer = ok fl ∧
            (fl = true ↔ member_kind = .Integer) := by
          unfold decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq
          cases member_kind <;> exact ⟨_, rfl, by simp [decision_variable.Kind.read_discriminant]⟩
        rcases hfk with ⟨fl, hfl_eq, hfl_iff⟩
        rw [hfl_eq, bind_ok, ratScalar_div_outward_upper] at hok
        simp only [habs_pos, ↓reduceIte, bind_ok] at hok
        set outv : ℚ := if fl = true then ((⌊(-b0 * sel_upper) / |a0|⌋ : ℤ) : ℚ)
                        else (-b0 * sel_upper) / |a0|
        have hout_nn : 0 ≤ sel_upper → 0 ≤ outv := fun hsu_nn => by
          have hdiv_nn : 0 ≤ (-b0 * sel_upper) / |a0| :=
            div_nonneg (mul_nonneg (by linarith) hsu_nn) (le_of_lt habs_pos)
          cases fl with
          | false => simpa [outv] using hdiv_nn
          | true =>
            simp only [outv, ↓reduceIte]
            exact_mod_cast Int.floor_nonneg.mpr hdiv_nn
        cases side with
        | Upper =>
          have hstep : (∀ v, BoundHolds { lower := lo0, upper := hi0 } v → v ≤ outv →
              BoundHolds { lower := lo1, upper := hi1 } v) ∧
            lo1 = lo0 ∧ (hi1 = hi0 ∨ (hi1 = some outv ∧ ∀ cur, hi0 = some cur → outv ≤ cur)) := by
            cases hi0 with
            | none =>
              have hp := ok_eq_ok_iff.mp hok; injection hp with hp
              rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
              exact ⟨fun _ h0 hv => ⟨h0.1, hv⟩, rfl, Or.inr ⟨rfl, fun _ hc => by cases hc⟩⟩
            | some cur =>
              simp only [ratScalar_le_ref, bind_ok] at hok
              by_cases hle : cur ≤ outv
              · simp only [hle, decide_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩; exact ⟨fun _ h0 _ => h0, rfl, Or.inl rfl⟩
              · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
                exact ⟨fun _ h0 hv => ⟨h0.1, hv⟩, rfl,
                  Or.inr ⟨rfl, fun _ hc => by cases hc; exact le_of_not_ge hle⟩⟩
          rcases hstep with ⟨happly, hlo_eq, hhi_disj⟩
          refine ⟨fun x hf hint _ hle hbh => happly (x member) hbh ?_,
            fun hsu_nn => ⟨fun _ => ⟨hlo_eq, hhi_disj.imp id (fun ⟨heq, hle⟩ => ⟨outv, heq, hout_nn hsu_nn, hle⟩)⟩,
              fun h => by cases h⟩⟩
          have hch : a0 * x member + b0 * x selector ≤ 0 :=
            (hc_iff x).mp (hf.2.2.2.1 (link_cid, c) hc_mem)
          have hmul : -b0 * x selector ≤ -b0 * sel_upper :=
            mul_le_mul_of_nonneg_left hle (by linarith)
          have ha := hup rfl
          have habs_eq : |a0| = a0 := abs_of_pos ha
          have hxm_le : x member ≤ (-b0 * sel_upper) / |a0| := by
            rw [habs_eq, le_div_iff₀ ha]; linarith
          cases fl with
          | false => simpa [outv] using hxm_le
          | true =>
            simp only [outv, ↓reduceIte]
            exact int_le_floor_of_den_one (hint (hfl_iff.mp rfl)) hxm_le
        | Lower =>
          have hstep : (∀ v, BoundHolds { lower := lo0, upper := hi0 } v → -outv ≤ v →
              BoundHolds { lower := lo1, upper := hi1 } v) ∧
            hi1 = hi0 ∧ (lo1 = lo0 ∨ (lo1 = some (-outv) ∧ ∀ cur, lo0 = some cur → cur ≤ -outv)) := by
            cases lo0 with
            | none =>
              have hp := ok_eq_ok_iff.mp hok; injection hp with hp
              rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
              exact ⟨fun _ h0 hv => ⟨hv, h0.2⟩, rfl, Or.inr ⟨rfl, fun _ hc => by cases hc⟩⟩
            | some cur =>
              simp only [ratScalar_le_ref, bind_ok] at hok
              by_cases hle : -outv ≤ cur
              · simp only [hle, decide_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩; exact ⟨fun _ h0 _ => h0, rfl, Or.inl rfl⟩
              · simp only [hle, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                have hp := ok_eq_ok_iff.mp hok; injection hp with hp
                rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
                exact ⟨fun _ h0 hv => ⟨hv, h0.2⟩, rfl,
                  Or.inr ⟨rfl, fun _ hc => by cases hc; exact le_of_not_ge hle⟩⟩
          rcases hstep with ⟨happly, hhi_eq, hlo_disj⟩
          refine ⟨fun x hf hint _ hle hbh => happly (x member) hbh ?_,
            fun hsu_nn => ⟨(fun h => by cases h),
              fun _ => ⟨hhi_eq, hlo_disj.imp id (fun ⟨heq, hle⟩ => ⟨-outv, heq, by linarith [hout_nn hsu_nn], hle⟩)⟩⟩⟩
          have hch : a0 * x member + b0 * x selector ≤ 0 :=
            (hc_iff x).mp (hf.2.2.2.1 (link_cid, c) hc_mem)
          have hmul : -b0 * x selector ≤ -b0 * sel_upper :=
            mul_le_mul_of_nonneg_left hle (by linarith)
          have ha := hlo rfl
          have habs_eq : |a0| = -a0 := abs_of_neg ha
          have hnxm_le : -x member ≤ (-b0 * sel_upper) / |a0| := by
            rw [habs_eq, le_div_iff₀ (by linarith)]; linarith
          cases fl with
          | false =>
            have : -((-b0 * sel_upper) / |a0|) ≤ x member := by linarith
            simpa [outv] using this
          | true =>
            simp only [outv, ↓reduceIte]
            have hden_neg : (-x member).den = 1 := by
              have := hint (hfl_iff.mp rfl); simpa using this
            have := int_le_floor_of_den_one hden_neg hnxm_le
            linarith

/-- Effective bound of `v` using `tightened` when present, falling back to `fallback`. -/
private theorem lookup_effective_bound_eq
    (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (v : id.VariableID) (fallback : bound.Bound ℚ) :
    sos1_promotion.lookup_effective_bound ratScalar tightened v fallback =
      ok (effBound tightened v fallback) := by
  unfold sos1_promotion.lookup_effective_bound effBound collections.OrderedMap.get
  simp only [variableID_raw_id, bind_ok]
  cases mapLookup v tightened.entries <;> simp [bound_clone_rat_eq]

/-- Canonical lower/upper endpoint of a variable after integer rounding (for origin-invariant merging). -/
private def dvCanonLower (dv : decision_variable.DecisionVariable ℚ) : Option ℚ :=
  match dv.bound.lower with
  | none => none
  | some l =>
    some (match dv.kind with | .Integer => -((⌊-l⌋ : ℤ) : ℚ) | _ => l)

private def dvCanonUpper (dv : decision_variable.DecisionVariable ℚ) : Option ℚ :=
  match dv.bound.upper with
  | none => none
  | some u =>
    some (match dv.kind with | .Integer => ((⌊u⌋ : ℤ) : ℚ) | _ => u)

/-- Origin invariant for a non-Binary member's link-tightened bound:
each endpoint is either between 0 and the variable's canonical endpoint, or equals
the canonical endpoint. Any two bounds satisfying this invariant have nonempty intersection. -/
private def MemberOriginInv (dv : decision_variable.DecisionVariable ℚ) (b : bound.Bound ℚ) : Prop :=
  ValidBound b ∧
  (∀ l, b.lower = some l → l ≤ 0 ∨ dvCanonLower dv = some l) ∧
  (∀ L, dvCanonLower dv = some L → ∃ l, b.lower = some l ∧ L ≤ l) ∧
  (∀ u, b.upper = some u → 0 ≤ u ∨ dvCanonUpper dv = some u) ∧
  (∀ U, dvCanonUpper dv = some U → ∃ u, b.upper = some u ∧ u ≤ U)

private theorem memberOriginInv_intersection_nonempty
    {dv : decision_variable.DecisionVariable ℚ} {b1 b2 : bound.Bound ℚ}
    (h1 : MemberOriginInv dv b1) (h2 : MemberOriginInv dv b2) :
    ∃ inter, bound.Bound.intersection ratScalar b1 b2 = ok (some inter) ∧
      MemberOriginInv dv inter := by
  have h12 : ∀ l1 u2, b1.lower = some l1 → b2.upper = some u2 → l1 ≤ u2 := by
    intro l1 u2 hl1 hu2
    rcases h1.2.1 l1 hl1 with hl1_le0 | hL
    · rcases h2.2.2.2.1 u2 hu2 with hu2_ge0 | hU
      · linarith
      · rcases h1.2.2.2.2 u2 hU with ⟨u1, hu1, hu1_le⟩
        have hlu1 : l1 ≤ u1 := by have := h1.1; simp [ValidBound, hl1, hu1] at this; exact this
        linarith
    · rcases h2.2.2.1 l1 hL with ⟨l2, hl2, hl1_le⟩
      have hlu2 : l2 ≤ u2 := by have := h2.1; simp [ValidBound, hl2, hu2] at this; exact this
      linarith
  have h21 : ∀ l2 u1, b2.lower = some l2 → b1.upper = some u1 → l2 ≤ u1 := by
    intro l2 u1 hl2 hu1
    rcases h2.2.1 l2 hl2 with hl2_le0 | hL
    · rcases h1.2.2.2.1 u1 hu1 with hu1_ge0 | hU
      · linarith
      · rcases h2.2.2.2.2 u1 hU with ⟨u2, hu2, hu2_le⟩
        have hlu2 : l2 ≤ u2 := by have := h2.1; simp [ValidBound, hl2, hu2] at this; exact this
        linarith
    · rcases h1.2.2.1 l2 hL with ⟨l1, hl1, hl2_le⟩
      have hlu1 : l1 ≤ u1 := by have := h1.1; simp [ValidBound, hl1, hu1] at this; exact this
      linarith
  rcases b1 with ⟨lo1, hi1⟩; rcases b2 with ⟨lo2, hi2⟩
  unfold bound.Bound.intersection
  have hv1 := h1.1; have hv2 := h2.1
  have hfinish : ∀ (lo hi : Option ℚ),
      (lo = lo1 ∨ lo = lo2) → (hi = hi1 ∨ hi = hi2) →
      (∀ l, lo1 = some l → ∃ l', lo = some l' ∧ l ≤ l') →
      (∀ l, lo2 = some l → ∃ l', lo = some l' ∧ l ≤ l') →
      (∀ u, hi1 = some u → ∃ u', hi = some u' ∧ u' ≤ u) →
      (∀ u, hi2 = some u → ∃ u', hi = some u' ∧ u' ≤ u) →
      ValidBound { lower := lo, upper := hi } →
      MemberOriginInv dv { lower := lo, upper := hi } := by
    intro lo hi hlo hhi hge1 hge2 hle1 hle2 hv
    refine ⟨hv, ?_, ?_, ?_, ?_⟩
    · intro l hl; rcases hlo with rfl | rfl
      · exact h1.2.1 l hl
      · exact h2.2.1 l hl
    · intro L hL
      rcases h1.2.2.1 L hL with ⟨l1, hl1, hLl1⟩
      rcases hge1 l1 hl1 with ⟨l', hl', hl1l'⟩
      exact ⟨l', hl', le_trans hLl1 hl1l'⟩
    · intro u hu; rcases hhi with rfl | rfl
      · exact h1.2.2.2.1 u hu
      · exact h2.2.2.2.1 u hu
    · intro U hU
      rcases h1.2.2.2.2 U hU with ⟨u1, hu1, hu1U⟩
      rcases hle1 u1 hu1 with ⟨u', hu', hu'u1⟩
      exact ⟨u', hu', le_trans hu'u1 hu1U⟩
  cases lo1 <;> cases lo2 <;> cases hi1 <;> cases hi2 <;>
    simp only [ratScalar_clone, ratScalar_le_ref, bind_ok]
  · exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h) trivial⟩
  · exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inr rfl) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h) (fun u hu => ⟨u, hu, le_rfl⟩) trivial⟩
  · exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ h => by cases h) (fun _ h => by cases h) (fun u hu => ⟨u, hu, le_rfl⟩) (fun _ h => by cases h) trivial⟩
  · rename_i u1 u2; by_cases hu : u1 ≤ u2
    · simp only [hu, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, hu⟩) trivial⟩
    · simp only [hu, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inr rfl) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_of_not_ge hu⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) trivial⟩
  · exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inl rfl) (fun _ h => by cases h) (fun l hl => ⟨l, hl, le_rfl⟩) (fun _ h => by cases h) (fun _ h => by cases h) trivial⟩
  · rename_i l2 u2
    have hlu : l2 ≤ u2 := by simpa [ValidBound] using hv2
    simp only [hlu, decide_true, ↓reduceIte]
    exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inr rfl) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
  · rename_i l2 u1
    have hlu : l2 ≤ u1 := h21 l2 u1 rfl rfl
    simp only [hlu, decide_true, ↓reduceIte]
    exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inl rfl) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ h => by cases h) hlu⟩
  · rename_i l2 u1 u2; by_cases hu : u1 ≤ u2
    · have hlu : l2 ≤ u1 := h21 l2 u1 rfl rfl
      simp only [hu, hlu, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inl rfl) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, hu⟩) hlu⟩
    · have hlu : l2 ≤ u2 := by simpa [ValidBound] using hv2
      simp only [hu, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inr rfl) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_of_not_ge hu⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
  · exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun l hl => ⟨l, hl, le_rfl⟩) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h) trivial⟩
  · rename_i l1 u2
    have hlu : l1 ≤ u2 := h12 l1 u2 rfl rfl
    simp only [hlu, decide_true, ↓reduceIte]
    exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inr rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
  · rename_i l1 u1
    have hlu : l1 ≤ u1 := by simpa [ValidBound] using hv1
    simp only [hlu, decide_true, ↓reduceIte]
    exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ h => by cases h) hlu⟩
  · rename_i l1 u1 u2; by_cases hu : u1 ≤ u2
    · have hlu : l1 ≤ u1 := by simpa [ValidBound] using hv1
      simp only [hu, hlu, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, hu⟩) hlu⟩
    · have hlu : l1 ≤ u2 := h12 l1 u2 rfl rfl
      simp only [hu, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inr rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_of_not_ge hu⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
  · rename_i l1 l2; by_cases hl : l1 ≤ l2
    · simp only [hl, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l2, rfl, hl⟩) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ h => by cases h) trivial⟩
    · simp only [hl, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_of_not_ge hl⟩) (fun _ h => by cases h) (fun _ h => by cases h) trivial⟩
  · rename_i l1 l2 u2; by_cases hl : l1 ≤ l2
    · have hlu : l2 ≤ u2 := by simpa [ValidBound] using hv2
      simp only [hl, hlu, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inr rfl) (fun _ hc => by cases hc; exact ⟨l2, rfl, hl⟩) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
    · have hlu : l1 ≤ u2 := h12 l1 u2 rfl rfl
      simp only [hl, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inr rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_of_not_ge hl⟩) (fun _ h => by cases h) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
  · rename_i l1 l2 u1; by_cases hl : l1 ≤ l2
    · have hlu : l2 ≤ u1 := h21 l2 u1 rfl rfl
      simp only [hl, hlu, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l2, rfl, hl⟩) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ h => by cases h) hlu⟩
    · have hlu : l1 ≤ u1 := by simpa [ValidBound] using hv1
      simp only [hl, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_of_not_ge hl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ h => by cases h) hlu⟩
  · rename_i l1 l2 u1 u2; by_cases hl : l1 ≤ l2 <;> by_cases hu : u1 ≤ u2
    · have hlu : l2 ≤ u1 := h21 l2 u1 rfl rfl
      simp only [hl, hu, hlu, decide_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l2, rfl, hl⟩) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, hu⟩) hlu⟩
    · have hlu : l2 ≤ u2 := by simpa [ValidBound] using hv2
      simp only [hl, hu, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inr rfl) (Or.inr rfl) (fun _ hc => by cases hc; exact ⟨l2, rfl, hl⟩) (fun _ hc => by cases hc; exact ⟨l2, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_of_not_ge hu⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩
    · have hlu : l1 ≤ u1 := by simpa [ValidBound] using hv1
      simp only [hl, hu, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inl rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_of_not_ge hl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨u1, rfl, hu⟩) hlu⟩
    · have hlu : l1 ≤ u2 := h12 l1 u2 rfl rfl
      simp only [hl, hu, hlu, decide_true, decide_false, Bool.false_eq_true, ↓reduceIte, bind_ok]
      exact ⟨_, rfl, hfinish _ _ (Or.inl rfl) (Or.inr rfl) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_rfl⟩) (fun _ hc => by cases hc; exact ⟨l1, rfl, le_of_not_ge hl⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_of_not_ge hu⟩) (fun _ hc => by cases hc; exact ⟨u2, rfl, le_rfl⟩) hlu⟩

private theorem clip_member_origin_inv
    {dv : decision_variable.DecisionVariable ℚ} {lo hi : Option ℚ} {b : bound.Bound ℚ}
    (hk : dv.kind = .Continuous ∨ dv.kind = .Integer)
    (hlo : lo = dv.bound.lower ∨ ∃ l, lo = some l ∧ l ≤ 0 ∧ ∀ cur, dv.bound.lower = some cur → cur ≤ l)
    (hhi : hi = dv.bound.upper ∨ ∃ u, hi = some u ∧ 0 ≤ u ∧ ∀ cur, dv.bound.upper = some cur → u ≤ cur)
    (hclip : decision_variable.DecisionVariable.clip_bound_exact ratScalar dv { lower := lo, upper := hi } = ok (some b)) :
    MemberOriginInv dv b := by
  unfold decision_variable.DecisionVariable.clip_bound_exact at hclip
  rcases bind_eq_ok hclip with ⟨oint, hoint, hclip1⟩
  cases oint with
  | none => cases ok_eq_ok_iff.mp hclip1
  | some inter =>
    dsimp only at hclip1
    have ⟨hinter_val, hinter_iff⟩ := bound_intersection_some_spec hoint
    have hsub : ∀ v, BoundHolds { lower := lo, upper := hi } v → BoundHolds dv.bound v := by
      intro v hv
      constructor
      · cases hdl : dv.bound.lower with
        | none => trivial
        | some d =>
          rcases hlo with rfl | ⟨l, rfl, _, hge⟩
          · simpa [BoundHolds, hdl] using hv.1
          · exact le_trans (hge d hdl) hv.1
      · cases hdu : dv.bound.upper with
        | none => trivial
        | some d =>
          rcases hhi with rfl | ⟨u, rfl, _, hle⟩
          · simpa [BoundHolds, hdu] using hv.2
          · exact le_trans hv.2 (hle d hdu)
    have heq_iff : ∀ v, BoundHolds inter v ↔ BoundHolds { lower := lo, upper := hi } v :=
      fun v => ⟨fun h => ((hinter_iff v).mp h).2, fun h => (hinter_iff v).mpr ⟨hsub v h, h⟩⟩
    have hinter_lo : inter.lower = lo := by
      cases h1 : inter.lower with
      | none =>
        cases h2 : lo with
        | none => rfl
        | some l =>
          exfalso
          have : BoundHolds inter (match inter.upper with | none => l - 1 | some u => min u (l - 1)) := by
            cases hu : inter.upper with
            | none => simp [BoundHolds, h1, hu]
            | some u => simp [BoundHolds, h1, hu]
          have h2' := ((heq_iff _).mp this).1
          rw [h2] at h2'
          cases hu : inter.upper with
          | none => simp [hu] at h2'; linarith
          | some u => simp [hu] at h2'; linarith [min_le_right u (l - 1)]
      | some l1 =>
        cases h2 : lo with
        | none =>
          exfalso
          have hval : ∃ q, BoundHolds { lower := none, upper := hi } q ∧ q < l1 := by
            cases hi with
            | none => exact ⟨l1 - 1, by simp [BoundHolds], by linarith⟩
            | some u => exact ⟨min u (l1 - 1), by simp [BoundHolds], by linarith [min_le_right u (l1 - 1)]⟩
          rcases hval with ⟨q, hqin, hqlt⟩
          have h1' := ((heq_iff q).mpr (by rwa [h2])).1
          rw [h1] at h1'; linarith
        | some l2 =>
          congr 1
          have hl1_in : BoundHolds inter l1 := by
            refine ⟨by simp [h1], ?_⟩
            cases hu : inter.upper with
            | none => trivial
            | some u => simpa [ValidBound, h1, hu] using hinter_val
          have hl2_le : l2 ≤ l1 := by
            have := ((heq_iff l1).mp hl1_in).1; simpa [h2] using this
          have hhi_ge : ∀ u, hi = some u → l2 ≤ u := by
            intro u hu
            have := ((heq_iff l1).mp hl1_in).2
            rw [hu] at this; exact le_trans hl2_le this
          have hl2_in : BoundHolds { lower := lo, upper := hi } l2 := by
            refine ⟨by simp [h2], ?_⟩
            cases hu : hi with
            | none => trivial
            | some u => exact hhi_ge u hu
          have hl1_le : l1 ≤ l2 := by
            have := ((heq_iff l2).mpr hl2_in).1; simpa [h1] using this
          exact le_antisymm hl1_le hl2_le
    have hinter_hi : inter.upper = hi := by
      cases h1 : inter.upper with
      | none =>
        cases h2 : hi with
        | none => rfl
        | some u =>
          exfalso
          have : BoundHolds inter (match inter.lower with | none => u + 1 | some l => max l (u + 1)) := by
            cases hl : inter.lower with
            | none => simp [BoundHolds, h1, hl]
            | some l => simp [BoundHolds, h1, hl]
          have h2' := ((heq_iff _).mp this).2
          rw [h2] at h2'
          cases hl : inter.lower with
          | none => simp [hl] at h2'; linarith
          | some l => simp [hl] at h2'; linarith [le_max_right l (u + 1)]
      | some u1 =>
        cases h2 : hi with
        | none =>
          exfalso
          have hval : ∃ q, BoundHolds { lower := lo, upper := none } q ∧ u1 < q := by
            cases lo with
            | none => exact ⟨u1 + 1, by simp [BoundHolds], by linarith⟩
            | some l => exact ⟨max l (u1 + 1), by simp [BoundHolds], by linarith [le_max_right l (u1 + 1)]⟩
          rcases hval with ⟨q, hqin, hqgt⟩
          have h1' := ((heq_iff q).mpr (by rwa [h2])).2
          rw [h1] at h1'; linarith
        | some u2 =>
          congr 1
          have hu1_in : BoundHolds inter u1 := by
            refine ⟨?_, by simp [h1]⟩
            cases hl : inter.lower with
            | none => trivial
            | some l => simpa [ValidBound, h1, hl] using hinter_val
          have hu1_le : u1 ≤ u2 := by
            have := ((heq_iff u1).mp hu1_in).2; simpa [h2] using this
          have hlo_le : ∀ l, lo = some l → l ≤ u2 := by
            intro l hl
            have := ((heq_iff u1).mp hu1_in).1
            rw [hl] at this; exact le_trans this hu1_le
          have hu2_in : BoundHolds { lower := lo, upper := hi } u2 := by
            refine ⟨?_, by simp [h2]⟩
            cases hl : lo with
            | none => trivial
            | some l => exact hlo_le l hl
          have hu2_le : u2 ≤ u1 := by
            have := ((heq_iff u2).mpr hu2_in).2; simpa [h1] using this
          exact le_antisymm hu1_le hu2_le
    unfold decision_variable.Kind.consistent_bound_exact at hclip1
    rcases hk with hk | hk
    · rw [hk] at hclip1
      have hb := Option.some.inj (ok_eq_ok_iff.mp hclip1); subst hb
      refine ⟨hinter_val, ?_, ?_, ?_, ?_⟩
      · intro l hl; rw [hinter_lo] at hl
        rcases hlo with rfl | ⟨l', hl', hl0, _⟩
        · exact Or.inr (by simp [dvCanonLower, hk, hl])
        · cases hl'.symm.trans hl; exact Or.inl hl0
      · intro L hL
        simp only [dvCanonLower, hk] at hL
        cases hdl : dv.bound.lower with
        | none => simp [hdl] at hL
        | some d =>
          simp only [hdl, Option.some.injEq] at hL; subst hL
          rw [hinter_lo]
          rcases hlo with rfl | ⟨l', hl', _, hge⟩
          · exact ⟨d, hdl, le_rfl⟩
          · exact ⟨l', hl', hge d hdl⟩
      · intro u hu; rw [hinter_hi] at hu
        rcases hhi with rfl | ⟨u', hu', hu0, _⟩
        · exact Or.inr (by simp [dvCanonUpper, hk, hu])
        · cases hu'.symm.trans hu; exact Or.inl hu0
      · intro U hU
        simp only [dvCanonUpper, hk] at hU
        cases hdu : dv.bound.upper with
        | none => simp [hdu] at hU
        | some d =>
          simp only [hdu, Option.some.injEq] at hU; subst hU
          rw [hinter_hi]
          rcases hhi with rfl | ⟨u', hu', _, hle⟩
          · exact ⟨d, hdu, le_rfl⟩
          · exact ⟨u', hu', hle d hdu⟩
    · rw [hk] at hclip1
      have ⟨hb_val, _, _⟩ := integer_bound_exact_some_spec hclip1
      rcases inter with ⟨ilo, ihi⟩
      dsimp only at hinter_lo hinter_hi
      rw [hinter_lo, hinter_hi] at hclip1
      unfold decision_variable.integer_bound_exact bound.Bound.impl.lower bound.Bound.impl.upper at hclip1
      have hite : ∀ q : ℚ, (if decide (q = 0) = true then ok (0 : ℚ) else ok q) = ok q := by
        intro q; by_cases hq : q = 0 <;> simp [hq]
      have hb_lo : b.lower = lo.map (fun l => -((⌊-l⌋ : ℤ) : ℚ)) ∧
                   b.upper = hi.map (fun u => ((⌊u⌋ : ℤ) : ℚ)) := by
        cases lo <;> cases hi <;>
          simp only [ratScalar_neg_ref, ratScalar_floor_ref, ratScalar_is_zero, ratScalar_zero,
            hite, bound_new_rat, bind_ok] at hclip1
        · have := Option.some.inj (ok_eq_ok_iff.mp hclip1); subst this; exact ⟨rfl, rfl⟩
        · have := Option.some.inj (ok_eq_ok_iff.mp hclip1); subst this; exact ⟨rfl, rfl⟩
        · have := Option.some.inj (ok_eq_ok_iff.mp hclip1); subst this; exact ⟨rfl, rfl⟩
        · split_ifs at hclip1
          · simp only [bind_ok] at hclip1
            have := Option.some.inj (ok_eq_ok_iff.mp hclip1); subst this; exact ⟨rfl, rfl⟩
          · simp only [bind_ok] at hclip1; cases ok_eq_ok_iff.mp hclip1
      rcases hb_lo with ⟨hbl, hbu⟩
      refine ⟨hb_val, ?_, ?_, ?_, ?_⟩
      · intro l hl; rw [hbl] at hl
        rcases hlo with rfl | ⟨l', rfl, hl0, _⟩
        · cases hdl : dv.bound.lower with
          | none => simp [hdl] at hl
          | some d =>
            simp only [hdl, Option.map_some, Option.some.injEq] at hl
            exact Or.inr (by simp [dvCanonLower, hk, hdl, hl])
        · simp only [Option.map_some, Option.some.injEq] at hl; subst hl
          have : (0 : ℚ) ≤ ((⌊-l'⌋ : ℤ) : ℚ) := by
            exact_mod_cast Int.floor_nonneg.mpr (by linarith)
          exact Or.inl (by linarith)
      · intro L hL
        simp only [dvCanonLower, hk] at hL
        cases hdl : dv.bound.lower with
        | none => simp [hdl] at hL
        | some d =>
          simp only [hdl, Option.some.injEq] at hL; subst hL
          rw [hbl]
          rcases hlo with rfl | ⟨l', rfl, _, hge⟩
          · exact ⟨-((⌊-d⌋ : ℤ) : ℚ), by simp [hdl], le_rfl⟩
          · refine ⟨-((⌊-l'⌋ : ℤ) : ℚ), rfl, ?_⟩
            have hle : (⌊-l'⌋ : ℤ) ≤ ⌊-d⌋ := Int.floor_mono (by linarith [hge d hdl])
            have hq : ((⌊-l'⌋ : ℤ) : ℚ) ≤ ((⌊-d⌋ : ℤ) : ℚ) := by exact_mod_cast hle
            linarith
      · intro u hu; rw [hbu] at hu
        rcases hhi with rfl | ⟨u', rfl, hu0, _⟩
        · cases hdu : dv.bound.upper with
          | none => simp [hdu] at hu
          | some d =>
            simp only [hdu, Option.map_some, Option.some.injEq] at hu
            exact Or.inr (by simp [dvCanonUpper, hk, hdu, hu])
        · simp only [Option.map_some, Option.some.injEq] at hu; subst hu
          exact Or.inl (by exact_mod_cast Int.floor_nonneg.mpr hu0)
      · intro U hU
        simp only [dvCanonUpper, hk] at hU
        cases hdu : dv.bound.upper with
        | none => simp [hdu] at hU
        | some d =>
          simp only [hdu, Option.some.injEq] at hU; subst hU
          rw [hbu]
          rcases hhi with rfl | ⟨u', rfl, _, hle⟩
          · exact ⟨((⌊d⌋ : ℤ) : ℚ), by simp [hdu], le_rfl⟩
          · refine ⟨((⌊u'⌋ : ℤ) : ℚ), rfl, ?_⟩
            exact_mod_cast Int.floor_mono (hle d hdu)

/-! ### Link-bound preparation (`collect_sos1_link_bounds`, `clip_link_bounds`, `prepare_sos1_link_bounds`) -/

private def LinkBoundEntryInv (inst : instance.Instance ℚ)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (v : id.VariableID) (interval : bound.Bound ℚ) : Prop :=
  ValidBound interval ∧
  ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧
  ((∃ claim s ul ll dv_s,
      (v, claim) ∈ claims.entries ∧
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) ∧
      (s, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary ∧
      (Sos1MemberKind dv.kind → ∀ x, FullFeasible inst x → BoundHolds interval (x v)) ∧
      (0 ≤ (match dv_s.bound.upper with | none => (1 : ℚ) | some u => u) →
        (interval.lower = dv.bound.lower ∨
          ∃ l, interval.lower = some l ∧ l ≤ 0 ∧ ∀ cur, dv.bound.lower = some cur → cur ≤ l) ∧
        (interval.upper = dv.bound.upper ∨
          ∃ u, interval.upper = some u ∧ 0 ≤ u ∧ ∀ cur, dv.bound.upper = some cur → u ≤ cur))) ∨
   (dv.kind = .Binary ∧
    ∃ m claim ul ll,
      (m, claim) ∈ claims.entries ∧
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (v, ul, ll)) ∧
      interval.upper = some (match dv.bound.upper with | none => (1 : ℚ) | some u => u) ∧
      ((∀ dv_m, (m, dv_m) ∈ inst.decision_variables.entries → Sos1MemberKind dv_m.kind) →
        ∀ x, FullFeasible inst x → (x m ≠ 0 → x v = 1) → BoundHolds interval (x v))))

private theorem clone_bound_upper_or_rat (b : bound.Bound ℚ) (d : ℚ) :
    sos1_promotion.clone_bound_upper_or ratScalar b d =
      ok (match b.upper with | none => d | some u => u) := by
  unfold sos1_promotion.clone_bound_upper_or bound.Bound.impl.upper
  cases b.upper <;> simp [ratScalar_clone]

private theorem clone_bound_lower_rat (b : bound.Bound ℚ) :
    sos1_promotion.clone_bound_lower ratScalar b = ok b.lower := by
  unfold sos1_promotion.clone_bound_lower bound.Bound.impl.lower
  cases b.lower <;> simp [ratScalar_clone]

private theorem clone_bound_upper_rat (b : bound.Bound ℚ) :
    sos1_promotion.clone_bound_upper ratScalar b = ok b.upper := by
  unfold sos1_promotion.clone_bound_upper bound.Bound.impl.upper
  cases b.upper <;> simp [ratScalar_clone]

private theorem collect_sos1_link_bounds_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hsub : ∀ p ∈ l, p ∈ claims.entries)
    (link_bounds out : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (selectors : collections.OrderedSet id.VariableID)
    (hinv : ∀ p ∈ link_bounds.entries, LinkBoundEntryInv inst claims p.1 p.2)
    (hsel_not_cl : ∀ s ∈ selectors.entries, s ∉ claims.entries.map Prod.fst)
    (hsel_in_lb : ∀ s ∈ selectors.entries, ∃ b_s, (s, b_s) ∈ link_bounds.entries)
    (hok : sos1_promotion.collect_sos1_link_bounds_loop ratScalar pvInst l view claims
      link_bounds selectors 0 1 = ok (.Ok out)) :
    (∀ p ∈ out.entries, LinkBoundEntryInv inst claims p.1 p.2) ∧
    (∀ s ∈ selectors.entries, ∃ b_s, (s, b_s) ∈ out.entries) ∧
    (∀ m claim s ul ll, (m, claim) ∈ l →
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) →
      s ∉ selectors.entries ∧ m ≠ s ∧ s ∉ claims.entries.map Prod.fst ∧
      (∃ b_s, (s, b_s) ∈ out.entries) ∧
      (∀ m' claim' ul' ll', (m', claim') ∈ l →
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim' = ok (some (s, ul', ll')) →
        m' = m)) := by
  induction l generalizing link_bounds selectors with
  | nil =>
    unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp; subst hp
    exact ⟨hinv, hsel_in_lb, fun _ _ _ _ _ hm => by cases hm⟩
  | cons p rest ih =>
    rcases p with ⟨member, claim⟩
    unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hpmem : (member, claim) ∈ claims.entries := hsub (member, claim) List.mem_cons_self
    have hrest_sub : ∀ q ∈ rest, q ∈ claims.entries :=
      fun q hq => hsub q (List.mem_cons_of_mem _ hq)
    rcases bind_eq_ok hok with ⟨o1, ho1, hok⟩
    cases o1 with
    | none =>
      dsimp only at hok
      rcases ih hrest_sub link_bounds selectors hinv hsel_not_cl hsel_in_lb hok with
        ⟨hinv_out, hpres_out, hsel_rest⟩
      refine ⟨hinv_out, hpres_out, fun m c s ul ll hm hls => ?_⟩
      rcases List.mem_cons.mp hm with heq | hm'
      · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
        rw [ho1] at hls; cases ok_eq_ok_iff.mp hls
      · rcases hsel_rest m c s ul ll hm' hls with ⟨hns, hne, hnc, hbs, huniq⟩
        refine ⟨hns, hne, hnc, hbs, fun m' c' ul' ll' hm'2 hls' => ?_⟩
        rcases List.mem_cons.mp hm'2 with heq2 | hm'2'
        · rcases Prod.mk.inj heq2 with ⟨rfl, rfl⟩
          rw [ho1] at hls'; cases ok_eq_ok_iff.mp hls'
        · exact huniq m' c' ul' ll' hm'2' hls'
    | some parts =>
      rcases parts with ⟨selector, upper_link, lower_link⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.contains_key at hok
      simp only [variableID_raw_id, bind_ok] at hok
      cases hcl_s : mapLookup selector claims.entries with
      | some _ => rw [hcl_s] at hok; simp only [Option.isSome_some, ↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok
      | none =>
        rw [hcl_s] at hok; simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at hok
        have hnot_cl : selector ∉ claims.entries.map Prod.fst := by
          intro hin
          rcases List.mem_map.mp hin with ⟨⟨k, v⟩, hkv, rfl⟩
          have := (mapLookup_eq_some_iff claims.sorted k v).mpr hkv
          rw [hcl_s] at this; cases this
        have hne_ms : member ≠ selector := fun heq => by
          subst heq; exact hnot_cl (List.mem_map.mpr ⟨(member, claim), hpmem, rfl⟩)
        rcases bind_eq_ok hok with ⟨ins_sel, hins_sel, hok⟩
        rcases ins_sel with ⟨b1, selectors1⟩
        simp only [uncurry_apply_pair] at hok
        unfold collections.OrderedSet.insert at hins_sel
        simp only [variableID_raw_id, bind_ok] at hins_sel
        have hins_eq := ok_eq_ok_iff.mp hins_sel
        rcases Prod.mk.inj hins_eq with ⟨hb1_eq, hsel1_eq⟩
        cases b1 with
        | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
        | true =>
          rw [if_pos rfl] at hok
          have hsel_not_in : selector ∉ selectors.entries :=
            setInsertList_fst_eq_true_not_mem selectors.sorted selector hb1_eq
          have hsel1_mem : ∀ k, k ∈ selectors1.entries ↔ k = selector ∨ k ∈ selectors.entries := by
            intro k; rw [← hsel1_eq]; exact setInsertList_mem_iff selectors.sorted selector k
          rw [hvc.1 member, bind_ok] at hok
          cases hdv_m : mapLookup member inst.decision_variables.entries with
          | none => rw [hdv_m] at hok; cases ok_eq_ok_iff.mp hok
          | some dv =>
            rw [hdv_m] at hok; dsimp only at hok
            have hdv_m_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted member dv).mp hdv_m
            rw [hvc.1 selector, bind_ok] at hok
            cases hdv_s : mapLookup selector inst.decision_variables.entries with
            | none => rw [hdv_s] at hok; cases ok_eq_ok_iff.mp hok
            | some dv1 =>
              rw [hdv_s] at hok; dsimp only at hok
              have hdv_s_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted selector dv1).mp hdv_s
              unfold decision_variable.DecisionVariable.impl.kind at hok
              simp only [bind_ok] at hok
              rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
              cases b2 with
              | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
              | false =>
                rw [if_neg (by decide)] at hok
                have hdv1_bin : dv1.kind = .Binary := by
                  rcases kind_ne_binary_iff dv1.kind with ⟨bk, hbk_eq, hbk_iff⟩
                  rw [hbk_eq] at hb2
                  have hbf : bk = false := ok_eq_ok_iff.mp hb2
                  by_contra hne
                  exact Bool.false_ne_true (hbf ▸ hbk_iff.mpr hne)
                unfold decision_variable.DecisionVariable.impl.bound at hok
                simp only [bind_ok, clone_bound_upper_or_rat, clone_bound_lower_rat,
                  clone_bound_upper_rat] at hok
                set sel_upper : ℚ := match dv1.bound.upper with | none => 1 | some u => u
                rcases bind_eq_ok hok with ⟨rt1, hrt1, hok⟩
                cases rt1 with
                | Err _ =>
                  simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
                  cases ok_eq_ok_iff.mp hok
                | Ok lu1 =>
                  rcases lu1 with ⟨lo1, hi1⟩
                  simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
                  rcases bind_eq_ok hok with ⟨rt2, hrt2, hok⟩
                  cases rt2 with
                  | Err _ =>
                    simp only [from_residual_err_eq, bind_ok] at hok
                    cases ok_eq_ok_iff.mp hok
                  | Ok lu2 =>
                    rcases lu2 with ⟨lo2, hi2⟩
                    simp only [bind_ok] at hok
                    rcases bind_eq_ok hok with ⟨rb5, hrb5, hok⟩
                    cases rb5 with
                    | Err _ => dsimp only at hok; cases ok_eq_ok_iff.mp hok
                    | Ok b5 =>
                      dsimp only at hok
                      have ⟨hb5_val, hb5_eq⟩ : ValidBound b5 ∧ b5 = { lower := lo2, upper := hi2 } := by
                        rw [bound_new_rat] at hrb5
                        cases lo2 <;> cases hi2 <;> simp at hrb5
                        · subst hrb5; exact ⟨trivial, rfl⟩
                        · subst hrb5; exact ⟨trivial, rfl⟩
                        · subst hrb5; exact ⟨trivial, rfl⟩
                        · split_ifs at hrb5 with hle
                          · have := ok_eq_ok_iff.mp hrb5; injection this with this; subst this
                            exact ⟨hle, rfl⟩
                          · cases ok_eq_ok_iff.mp hrb5
                      have ⟨ht1_holds, ht1_orig⟩ := tighten_one_link_side_spec pvInst view inst hvc hne_ms hrt1
                      have ⟨ht2_holds, ht2_orig⟩ := tighten_one_link_side_spec pvInst view inst hvc hne_ms hrt2
                      have hb5_holds : Sos1MemberKind dv.kind → ∀ x, FullFeasible inst x → BoundHolds b5 (x member) := by
                        intro hsp x hf
                        have hdom_m := hf.1 (member, dv) hdv_m_mem
                        have hdom_s := hf.1 (selector, dv1) hdv_s_mem
                        simp only [DomainHolds, hdv1_bin] at hdom_s
                        have hxs_le : x selector ≤ sel_upper := by
                          cases hdu : dv1.bound.upper with
                          | none =>
                            simp only [sel_upper, hdu]
                            rcases hdom_s.1 with h0 | h1 <;> linarith
                          | some u =>
                            simp only [sel_upper, hdu]
                            have := hdom_s.2.2; simpa [hdu] using this
                        have hxm_bh : BoundHolds { lower := dv.bound.lower, upper := dv.bound.upper } (x member) := by
                          cases hk : dv.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hdom_m hsp
                          · exact hdom_m
                          · exact hdom_m.2
                          · exact hdom_m.2
                          · exact hdom_m
                        have hxm_int : dv.kind = .Integer → (x member).den = 1 := by
                          intro hk; simp [DomainHolds, hk] at hdom_m; exact hdom_m.1
                        rw [hb5_eq]
                        exact ht2_holds x hf hxm_int hdom_s.1 hxs_le
                          (ht1_holds x hf hxm_int hdom_s.1 hxs_le hxm_bh)
                      have hb5_orig : 0 ≤ sel_upper →
                          (b5.lower = dv.bound.lower ∨
                            ∃ l, b5.lower = some l ∧ l ≤ 0 ∧ ∀ cur, dv.bound.lower = some cur → cur ≤ l) ∧
                          (b5.upper = dv.bound.upper ∨
                            ∃ u, b5.upper = some u ∧ 0 ≤ u ∧ ∀ cur, dv.bound.upper = some cur → u ≤ cur) := by
                        intro hsu_nn
                        rcases (ht1_orig hsu_nn).1 rfl with ⟨hlo1_eq, hhi1_disj⟩
                        rcases (ht2_orig hsu_nn).2 rfl with ⟨hhi2_eq, hlo2_disj⟩
                        rw [hb5_eq, hhi2_eq]
                        refine ⟨?_, hhi1_disj⟩
                        rw [hlo1_eq] at hlo2_disj; exact hlo2_disj
                      rcases bind_eq_ok hok with ⟨b6, hb6, hok⟩
                      have hb6_iff : b6 = true ↔ BoundHolds b5 0 := by
                        unfold sos1_promotion.bound_contains_zero_exact
                          sos1_promotion.bound_lower_le_zero sos1_promotion.bound_upper_ge_zero
                          bound.Bound.impl.lower bound.Bound.impl.upper at hb6
                        cases hbl : b5.lower <;> cases hbu : b5.upper
                        · rw [hbl, hbu] at hb6; simp only [bind_ok, ↓reduceIte] at hb6
                          have := ok_eq_ok_iff.mp hb6; subst this; simp [BoundHolds, hbl, hbu]
                        · rename_i u; rw [hbl, hbu] at hb6
                          simp only [ratScalar_le_ref, bind_ok, ↓reduceIte] at hb6
                          have := ok_eq_ok_iff.mp hb6; subst this; simp [BoundHolds, hbl, hbu]
                        · rename_i l; rw [hbl, hbu] at hb6
                          simp only [ratScalar_le_ref, bind_ok] at hb6
                          by_cases hl : l ≤ 0 <;> simp [hl, BoundHolds, hbl, hbu] at hb6 ⊢
                          · exact hb6
                          · exact hb6
                        · rename_i l u; rw [hbl, hbu] at hb6
                          simp only [ratScalar_le_ref, bind_ok] at hb6
                          by_cases hl : l ≤ 0 <;> simp [hl, BoundHolds, hbl, hbu] at hb6 ⊢
                          · subst hb6; simp
                          · exact hb6
                      have hsel_lo_spec : ∃ sel_lo,
                          (if b6 = true then ok dv1.bound.lower
                           else do let t ← ratScalar.corecloneCloneInst.clone (1 : ℚ); ok (some t)) =
                            ok sel_lo ∧
                          ((∀ dv_m, (member, dv_m) ∈ inst.decision_variables.entries → Sos1MemberKind dv_m.kind) →
                            ∀ x, FullFeasible inst x → (x member ≠ 0 → x selector = 1) →
                              match sel_lo with | none => True | some l => l ≤ x selector) := by
                        cases b6 with
                        | true =>
                          simp only [↓reduceIte]
                          refine ⟨dv1.bound.lower, rfl, ?_⟩
                          intro _ x hf _
                          have hdom_s := hf.1 (selector, dv1) hdv_s_mem
                          simp only [DomainHolds, hdv1_bin] at hdom_s
                          exact hdom_s.2.1
                        | false =>
                          simp only [Bool.false_eq_true, ↓reduceIte, ratScalar_clone, bind_ok]
                          refine ⟨some 1, rfl, ?_⟩
                          intro hsp_m x hf himp
                          have hxm_ne0 : x member ≠ 0 := fun h0 => by
                            have := hb5_holds (hsp_m dv hdv_m_mem) x hf; rw [h0] at this
                            exact Bool.false_ne_true (hb6_iff.mpr this)
                          rw [himp hxm_ne0]
                      rcases hsel_lo_spec with ⟨sel_lo, hsel_lo_eq, hsel_lo_holds⟩
                      rw [hsel_lo_eq, bind_ok] at hok
                      rcases bind_eq_ok hok with ⟨rb7, hrb7, hok⟩
                      cases rb7 with
                      | Err _ => dsimp only at hok; cases ok_eq_ok_iff.mp hok
                      | Ok b7 =>
                        dsimp only at hok
                        have ⟨hb7_val, hb7_eq⟩ : ValidBound b7 ∧ b7 = { lower := sel_lo, upper := some sel_upper } := by
                          rw [bound_new_rat] at hrb7
                          cases sel_lo <;> simp at hrb7
                          · subst hrb7; exact ⟨trivial, rfl⟩
                          · split_ifs at hrb7 with hle
                            · have := ok_eq_ok_iff.mp hrb7; injection this with this; subst this
                              exact ⟨hle, rfl⟩
                            · cases ok_eq_ok_iff.mp hrb7
                        have hb7_holds : (∀ dv_m, (member, dv_m) ∈ inst.decision_variables.entries → Sos1MemberKind dv_m.kind) →
                            ∀ x, FullFeasible inst x →
                            (x member ≠ 0 → x selector = 1) → BoundHolds b7 (x selector) := by
                          intro hsp_m x hf himp
                          rw [hb7_eq]
                          refine ⟨hsel_lo_holds hsp_m x hf himp, ?_⟩
                          have hdom_s := hf.1 (selector, dv1) hdv_s_mem
                          simp only [DomainHolds, hdv1_bin] at hdom_s
                          cases hdu : dv1.bound.upper with
                          | none =>
                            simp only [sel_upper, hdu]
                            rcases hdom_s.1 with h0 | h1 <;> linarith
                          | some u =>
                            simp only [sel_upper, hdu]
                            have := hdom_s.2.2; simpa [hdu] using this
                        rcases bind_eq_ok hok with ⟨ins1, hins1, hok⟩
                        rcases ins1 with ⟨_, lb1⟩
                        rcases bind_eq_ok hok with ⟨ins2, hins2, hok⟩
                        rcases ins2 with ⟨_, lb2⟩
                        unfold collections.OrderedMap.insert at hins1 hins2
                        simp only [variableID_raw_id, bind_ok] at hins1 hins2
                        have hlb1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins1)).2
                        have hlb2_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins2)).2
                        have hinv_m : LinkBoundEntryInv inst claims member b5 :=
                          ⟨hb5_val, dv, hdv_m_mem, Or.inl ⟨claim, selector, upper_link, lower_link,
                            dv1, hpmem, ho1, hdv_s_mem, hdv1_bin, hb5_holds, hb5_orig⟩⟩
                        have hinv_s : LinkBoundEntryInv inst claims selector b7 :=
                          ⟨hb7_val, dv1, hdv_s_mem, Or.inr ⟨hdv1_bin, member, claim, upper_link,
                            lower_link, hpmem, ho1, by rw [hb7_eq], hb7_holds⟩⟩
                        have hinv2 : ∀ q ∈ lb2.entries, LinkBoundEntryInv inst claims q.1 q.2 := by
                          intro ⟨k, v⟩ hkv
                          have hlu2 := (mapLookup_eq_some_iff lb2.sorted k v).mpr hkv
                          have hlb2_s : (mapInsertList selector b7 lb1.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
                            have h2 := lb2.sorted; rw [← hlb2_eq] at h2; exact h2
                          have hlb1_s : (mapInsertList member b5 link_bounds.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
                            have h1 := lb1.sorted; rw [← hlb1_eq] at h1; exact h1
                          rw [← hlb2_eq, mapLookup_mapInsertList lb1.sorted selector b7 hlb2_s] at hlu2
                          by_cases hks : k = selector
                          · subst hks; simp at hlu2; subst hlu2; exact hinv_s
                          · simp [hks] at hlu2
                            rw [← hlb1_eq, mapLookup_mapInsertList link_bounds.sorted member b5 hlb1_s] at hlu2
                            by_cases hkm : k = member
                            · subst hkm; simp at hlu2; subst hlu2; exact hinv_m
                            · simp [hkm] at hlu2
                              exact hinv (k, v) ((mapLookup_eq_some_iff link_bounds.sorted k v).mp hlu2)
                        have hsel1_not_cl : ∀ s ∈ selectors1.entries, s ∉ claims.entries.map Prod.fst := by
                          intro s hs
                          rcases (hsel1_mem s).mp hs with rfl | hs'
                          · exact hnot_cl
                          · exact hsel_not_cl s hs'
                        have hsel1_in_lb2 : ∀ s ∈ selectors1.entries, ∃ b_s, (s, b_s) ∈ lb2.entries := by
                          intro s hs
                          have hlb2_s : (mapInsertList selector b7 lb1.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
                            have h2 := lb2.sorted; rw [← hlb2_eq] at h2; exact h2
                          have hlb1_s : (mapInsertList member b5 link_bounds.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
                            have h1 := lb1.sorted; rw [← hlb1_eq] at h1; exact h1
                          rcases (hsel1_mem s).mp hs with rfl | hs'
                          · refine ⟨b7, (mapLookup_eq_some_iff lb2.sorted s b7).mp ?_⟩
                            rw [← hlb2_eq, mapLookup_mapInsertList lb1.sorted s b7 hlb2_s]; simp
                          · rcases hsel_in_lb s hs' with ⟨b_old, hb_old⟩
                            have hne_s : s ≠ selector := fun heq => hsel_not_in (heq ▸ hs')
                            have hne_m : s ≠ member := fun heq =>
                              hsel_not_cl s hs' (heq ▸ List.mem_map.mpr ⟨(member, claim), hpmem, rfl⟩)
                            refine ⟨b_old, (mapLookup_eq_some_iff lb2.sorted s b_old).mp ?_⟩
                            rw [← hlb2_eq, mapLookup_mapInsertList lb1.sorted selector b7 hlb2_s, if_neg hne_s,
                              ← hlb1_eq, mapLookup_mapInsertList link_bounds.sorted member b5 hlb1_s, if_neg hne_m]
                            exact (mapLookup_eq_some_iff link_bounds.sorted s b_old).mpr hb_old
                        rcases ih hrest_sub lb2 selectors1 hinv2 hsel1_not_cl hsel1_in_lb2 hok with
                          ⟨hinv_out, hpres_out, hsel_rest⟩
                        refine ⟨hinv_out,
                          fun s hs => hpres_out s ((hsel1_mem s).mpr (Or.inr hs)),
                          fun m c s ul ll hm hls => ?_⟩
                        rcases List.mem_cons.mp hm with heq | hm'
                        · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
                          rw [ho1] at hls
                          have hsp := Option.some.inj (ok_eq_ok_iff.mp hls)
                          rcases Prod.mk.inj hsp with ⟨rfl, _⟩
                          refine ⟨hsel_not_in, hne_ms, hnot_cl,
                            hpres_out selector ((hsel1_mem selector).mpr (Or.inl rfl)),
                            fun m' c' ul' ll' hm'2 hls' => ?_⟩
                          rcases List.mem_cons.mp hm'2 with heq2 | hm'2'
                          · exact (Prod.mk.inj heq2).1
                          · exfalso
                            have hns' := (hsel_rest m' c' selector ul' ll' hm'2' hls').1
                            exact hns' ((hsel1_mem selector).mpr (Or.inl rfl))
                        · rcases hsel_rest m c s ul ll hm' hls with ⟨hns1, hne, hnc, hbs, huniq⟩
                          have hns : s ∉ selectors.entries :=
                            fun hin => hns1 ((hsel1_mem s).mpr (Or.inr hin))
                          have hne_sel : s ≠ selector :=
                            fun heq => hns1 ((hsel1_mem s).mpr (Or.inl heq))
                          refine ⟨hns, hne, hnc, hbs, fun m' c' ul' ll' hm'2 hls' => ?_⟩
                          rcases List.mem_cons.mp hm'2 with heq2 | hm'2'
                          · rcases Prod.mk.inj heq2 with ⟨rfl, rfl⟩
                            rw [ho1] at hls'
                            have := (Prod.mk.inj (Option.some.inj (ok_eq_ok_iff.mp hls'))).1
                            exact absurd this.symm hne_sel
                          · exact huniq m' c' ul' ll' hm'2' hls'

private theorem bound_impl_lower_rat (b : bound.Bound ℚ) :
    bound.Bound.impl.lower ratScalar b = ok b.lower := by
  unfold bound.Bound.impl.lower; cases b.lower <;> rfl

private theorem bound_impl_upper_rat (b : bound.Bound ℚ) :
    bound.Bound.impl.upper ratScalar b = ok b.upper := by
  unfold bound.Bound.impl.upper; cases b.upper <;> rfl

private theorem selector_id_reused (m : id.VariableID) :
    sos1_promotion.Sos1BigMSelectorClaim.selector_id .Reused m = ok m := by
  unfold sos1_promotion.Sos1BigMSelectorClaim.selector_id
    sos1_promotion.Sos1BigMSelectorClaim.linked_selector
  simp [bind_ok]

private theorem selector_id_fresh (s : id.VariableID) (ul ll : Option id.ConstraintID) (m : id.VariableID) :
    sos1_promotion.Sos1BigMSelectorClaim.selector_id (.Fresh s ul ll) m = ok s := by
  unfold sos1_promotion.Sos1BigMSelectorClaim.selector_id
    sos1_promotion.Sos1BigMSelectorClaim.linked_selector
  simp [bind_ok]

private theorem bound_eq_ref_rat_iff (b1 b2 : bound.Bound ℚ) :
    ∃ b, bound.Bound.eq_ref ratScalar b1 b2 = ok b ∧ (b = true → b1 = b2) := by
  rcases b1 with ⟨l1, u1⟩; rcases b2 with ⟨l2, u2⟩
  unfold bound.Bound.eq_ref
  cases l1 <;> cases l2 <;> cases u1 <;> cases u2 <;>
    simp only [ratScalar_eq_ref, bind_ok, Bool.false_eq_true, ↓reduceIte]
  · exact ⟨true, by simp, fun _ => by simp⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · rename_i a b; exact ⟨decide (a = b), by simp, fun h => by simp [of_decide_eq_true h]⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · exact ⟨false, by simp, fun h => by cases h⟩
  · rename_i a b
    by_cases h : a = b
    · subst h; exact ⟨true, by simp, fun _ => by simp⟩
    · exact ⟨false, by simp [h], fun hc => by cases hc⟩
  · rename_i a b _
    by_cases h : a = b <;> exact ⟨false, by simp [h], fun hc => by cases hc⟩
  · rename_i a b _
    by_cases h : a = b <;> exact ⟨false, by simp [h], fun hc => by cases hc⟩
  · rename_i a b c d
    by_cases h1 : a = b
    · subst h1
      by_cases h2 : c = d
      · subst h2; exact ⟨true, by simp, fun _ => by simp⟩
      · exact ⟨false, by simp [h2], fun hc => by cases hc⟩
    · exact ⟨false, by simp [h1], fun hc => by cases hc⟩

private theorem clip_bound_exact_binary_subset_unit
    {dv : decision_variable.DecisionVariable ℚ} {interval b : bound.Bound ℚ}
    (hbk : dv.kind = .Binary)
    (h : decision_variable.DecisionVariable.clip_bound_exact ratScalar dv interval = ok (some b)) :
    (∀ v, BoundHolds b v → 0 ≤ v ∧ v ≤ 1) ∧
    (∀ l, b.lower = some l → l ≤ 1) ∧ (∀ u, b.upper = some u → 0 ≤ u) := by
  unfold decision_variable.DecisionVariable.clip_bound_exact at h
  rcases bind_eq_ok h with ⟨oi, hoi, h'⟩
  cases oi with
  | none => cases ok_eq_ok_iff.mp h'
  | some inter =>
    dsimp only at h'
    unfold decision_variable.Kind.consistent_bound_exact at h'
    rw [hbk] at h'; dsimp only at h'
    unfold bound.Bound.of_binary at h'
    simp only [ratScalar_zero, ratScalar_one, bind_ok] at h'
    rcases bind_eq_ok h' with ⟨ob2, hob2, h''⟩
    cases ob2 with
    | none => cases ok_eq_ok_iff.mp h''
    | some inter2 =>
      have ⟨_, hinter2_iff⟩ := bound_intersection_some_spec hob2
      have ⟨hb_val, hb_to, _⟩ := integer_bound_exact_some_spec h''
      have hsub : ∀ v, BoundHolds b v → 0 ≤ v ∧ v ≤ 1 := fun v hv =>
        ((hinter2_iff v).mp (hb_to v hv)).2
      refine ⟨hsub, fun l hl => ?_, fun u hu => ?_⟩
      · have hlin : BoundHolds b l := by
          refine ⟨by simp [hl], ?_⟩
          cases hu : b.upper with
          | none => trivial
          | some u => simpa [ValidBound, hl, hu] using hb_val
        exact (hsub l hlin).2
      · have huin : BoundHolds b u := by
          refine ⟨?_, by simp [hu]⟩
          cases hl : b.lower with
          | none => trivial
          | some l => simpa [ValidBound, hl, hu] using hb_val
        exact (hsub u huin).1

private def ClipBoundInv (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (var_id : id.VariableID) (b : bound.Bound ℚ) : Prop :=
  ValidBound b ∧
  ∃ dv, (var_id, dv) ∈ inst.decision_variables.entries ∧
    (Sos1MemberKind dv.kind → ∀ v, BoundHolds b v → BoundHolds dv.bound v) ∧
    (dv.kind = .Binary → (∀ l0, b.lower = some l0 → l0 ≤ 1) ∧ (∀ u0, b.upper = some u0 → 0 ≤ u0)) ∧
    ((∃ claim s ul ll dv_s,
        (var_id, claim) ∈ claims.entries ∧
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) ∧
        (s, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary ∧
        (Sos1MemberKind dv.kind → ∀ x, HostFeasible x → BoundHolds b (x var_id))) ∨
     (dv.kind = .Binary ∧
      ∃ m claim ul ll,
        (m, claim) ∈ claims.entries ∧
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (var_id, ul, ll)) ∧
        ((∀ dv_m, (m, dv_m) ∈ inst.decision_variables.entries → Sos1MemberKind dv_m.kind) →
          ∀ x, HostFeasible x → (x m ≠ 0 → x var_id = 1) → BoundHolds b (x var_id))))

private theorem clip_link_bounds_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (l : List (id.VariableID × bound.Bound ℚ))
    (hlinv : ∀ p ∈ l, LinkBoundEntryInv inst claims p.1 p.2)
    (prep out : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hpinv : ∀ p ∈ prep.entries, ClipBoundInv inst HostFeasible claims p.1 p.2)
    (hok : sos1_promotion.clip_link_bounds_loop ratScalar pvInst l view prep = ok (.Ok out)) :
    (∀ p ∈ out.entries, ClipBoundInv inst HostFeasible claims p.1 p.2) ∧
    (∀ k, (∃ b0, (k, b0) ∈ prep.entries) → ∃ b1, (k, b1) ∈ out.entries) ∧
    (∀ s b_s, (s, b_s) ∈ l →
      ∀ dv_s, (s, dv_s) ∈ inst.decision_variables.entries → dv_s.kind = .Binary →
      (∀ l0, (effBound out s dv_s.bound).lower = some l0 → l0 ≤ 1) ∧
      (∀ u0, (effBound out s dv_s.bound).upper = some u0 → 0 ≤ u0)) := by
  induction l generalizing prep with
  | nil =>
    unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp; subst hp
    exact ⟨hpinv, (fun _ h => h), (fun _ _ hm => by cases hm)⟩
  | cons p rest ih =>
    rcases p with ⟨var_id, interval⟩
    unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hcur := hlinv (var_id, interval) List.mem_cons_self
    have hrest_inv : ∀ q ∈ rest, LinkBoundEntryInv inst claims q.1 q.2 :=
      fun q hq => hlinv q (List.mem_cons_of_mem _ hq)
    rw [hvc.1 var_id, bind_ok] at hok
    cases hdv : mapLookup var_id inst.decision_variables.entries with
    | none => rw [hdv] at hok; cases ok_eq_ok_iff.mp hok
    | some dv =>
      rw [hdv] at hok; dsimp only at hok
      have hdv_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted var_id dv).mp hdv
      rcases bind_eq_ok hok with ⟨o2, ho2, hok⟩
      cases o2 with
      | none => dsimp only at hok; cases ok_eq_ok_iff.mp hok
      | some b =>
        dsimp only at hok
        have hvc_clip := hvc.2.2.2.2.2.2 var_id interval
        rw [hdv] at hvc_clip; dsimp only at hvc_clip
        have hclip_props :
            ValidBound b ∧
            (Sos1MemberKind dv.kind → ∀ v, BoundHolds b v → BoundHolds dv.bound v) ∧
            (Sos1MemberKind dv.kind → ∀ x, HostFeasible x → BoundHolds interval (x var_id) → BoundHolds b (x var_id)) ∧
            (dv.kind = .Binary → (∀ l0, b.lower = some l0 → l0 ≤ 1) ∧ (∀ u0, b.upper = some u0 → 0 ≤ u0)) := by
          cases hk : dv.kind with
          | FiniteDomain =>
            rw [hk] at hvc_clip; dsimp only at hvc_clip
            rcases hvc_clip with ⟨oc, hoc, hspec⟩
            rw [ho2] at hoc; have hoc_eq := ok_eq_ok_iff.mp hoc
            rcases hspec b hoc_eq.symm with ⟨hb_val, hb_sub_both⟩
            exact ⟨hb_val, fun _ v hv => (hb_sub_both v hv).1,
              fun _ x hx hi => hclip var_id dv interval b hdv_mem hk ho2 x hx hi,
              fun hbin => by cases hbin⟩
          | Continuous | Integer | Binary | SemiContinuous | SemiInteger =>
            rw [hk] at hvc_clip; dsimp only at hvc_clip
            have ho2' : decision_variable.DecisionVariable.clip_bound_exact ratScalar dv interval = ok (some b) :=
              hvc_clip.symm.trans ho2
            have ⟨hb_val, hb_sub, hb_from⟩ := clip_bound_exact_some_spec ho2'
            refine ⟨hb_val,
              fun hsp => hb_sub (by rw [hk]; exact hsp),
              fun hsp x hx hi => hb_from (by rw [hk]; exact hsp) (x var_id) ((hrelax x hx).1 (var_id, dv) hdv_mem) hi,
              fun hbin => let ⟨_, hl1, hu0⟩ := clip_bound_exact_binary_subset_unit (hk.trans hbin) ho2'; ⟨hl1, hu0⟩⟩
        rcases hclip_props with ⟨hb_val, hb_sub, hb_from, hb_bin_u⟩
        have hb_inv : ClipBoundInv inst HostFeasible claims var_id b := by
          rcases hcur with ⟨_, dv0, hdv0_mem, hdisj⟩
          have hdv_eq : dv0 = dv := by
            have h1 := (mapLookup_eq_some_iff inst.decision_variables.sorted var_id dv0).mpr hdv0_mem
            rw [hdv] at h1; exact (Option.some.inj h1).symm
          subst hdv_eq
          refine ⟨hb_val, dv0, hdv_mem, hb_sub, hb_bin_u, ?_⟩
          rcases hdisj with ⟨claim, s, ul, ll, dv_s, hcm, hls, hds, hdsb, hint_holds, _⟩ |
                            ⟨hbin, m, claim, ul, ll, hcm, hls, _, hint_holds⟩
          · left
            exact ⟨claim, s, ul, ll, dv_s, hcm, hls, hds, hdsb,
              fun hsp x hx => hb_from hsp x hx (hint_holds hsp x (hrelax x hx))⟩
          · right
            exact ⟨hbin, m, claim, ul, ll, hcm, hls,
              fun hsp_m x hx himp => hb_from (by simp [Sos1MemberKind, hbin]) x hx
                (hint_holds hsp_m x (hrelax x hx) himp)⟩
        unfold decision_variable.DecisionVariable.impl.bound at hok
        simp only [bind_ok] at hok
        rcases bound_eq_ref_rat_iff b dv.bound with ⟨b2, hb2_eq, hb2_imp⟩
        rw [hb2_eq, bind_ok] at hok
        cases b2 with
        | true =>
          rw [if_pos rfl] at hok
          have hbeq : b = dv.bound := hb2_imp rfl
          rcases ih hrest_inv prep hpinv hok with ⟨hout_inv, hmono, hrest_unit⟩
          refine ⟨hout_inv, hmono, ?_⟩
          · intro s b_s hm dv_s hds hdsb
            rcases List.mem_cons.mp hm with heq | hm'
            · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
              have : dv_s = dv := by
                have h1 := (mapLookup_eq_some_iff inst.decision_variables.sorted s dv_s).mpr hds
                rw [hdv] at h1; exact (Option.some.inj h1).symm
              subst this
              unfold effBound
              cases hlu_o : mapLookup s out.entries with
              | none =>
                rw [← hbeq]
                exact hb_bin_u hdsb
              | some b_o =>
                rcases hout_inv (s, b_o) ((mapLookup_eq_some_iff out.sorted s b_o).mp hlu_o) with
                  ⟨_, dv', hdv', _, hbin_u, _⟩
                have : dv' = dv_s := by
                  have h1 := (mapLookup_eq_some_iff inst.decision_variables.sorted s dv').mpr hdv'
                  rw [hdv] at h1; exact (Option.some.inj h1).symm
                subst this; exact hbin_u hdsb
            · exact hrest_unit s b_s hm' dv_s hds hdsb
        | false =>
          rw [if_neg (by decide)] at hok
          rcases bind_eq_ok hok with ⟨ins1, hins1, hok⟩
          rcases ins1 with ⟨_, prep1⟩
          simp only [uncurry_apply_pair] at hok
          unfold collections.OrderedMap.insert at hins1
          simp only [variableID_raw_id, bind_ok] at hins1
          have hprep1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins1)).2
          have hprep1_s : (mapInsertList var_id b prep.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
            have h1 := prep1.sorted; rw [← hprep1_eq] at h1; exact h1
          have hprep1_mem : ∀ k, (∃ b0, (k, b0) ∈ prep.entries) → ∃ b0, (k, b0) ∈ prep1.entries := by
            intro k ⟨b0, hb0⟩
            by_cases hk : k = var_id
            · subst hk
              exact ⟨b, (mapLookup_eq_some_iff prep1.sorted k b).mp
                (by rw [← hprep1_eq, mapLookup_mapInsertList prep.sorted k b hprep1_s]; simp)⟩
            · refine ⟨b0, (mapLookup_eq_some_iff prep1.sorted k b0).mp ?_⟩
              rw [← hprep1_eq, mapLookup_mapInsertList prep.sorted var_id b hprep1_s, if_neg hk]
              exact (mapLookup_eq_some_iff prep.sorted k b0).mpr hb0
          have hvid_in_prep1 : ∃ b0, (var_id, b0) ∈ prep1.entries :=
            ⟨b, (mapLookup_eq_some_iff prep1.sorted var_id b).mp
              (by rw [← hprep1_eq, mapLookup_mapInsertList prep.sorted var_id b hprep1_s]; simp)⟩
          rcases ih hrest_inv prep1 (fun ⟨k, v⟩ hkv => by
            have hlu := (mapLookup_eq_some_iff prep1.sorted k v).mpr hkv
            rw [← hprep1_eq, mapLookup_mapInsertList prep.sorted var_id b hprep1_s] at hlu
            by_cases hkeq : k = var_id
            · subst hkeq; simp at hlu; subst hlu; exact hb_inv
            · simp [hkeq] at hlu
              exact hpinv (k, v) ((mapLookup_eq_some_iff prep.sorted k v).mp hlu)) hok with
            ⟨hout_inv, hmono, hrest_unit⟩
          refine ⟨hout_inv, fun k hk => hmono k (hprep1_mem k hk), ?_⟩
          · intro s b_s hm dv_s hds hdsb
            rcases List.mem_cons.mp hm with heq | hm'
            · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
              rcases hmono s hvid_in_prep1 with ⟨b_o, hbo_mem⟩
              have hlu_o := (mapLookup_eq_some_iff out.sorted s b_o).mpr hbo_mem
              simp only [effBound, hlu_o]
              rcases hout_inv (s, b_o) hbo_mem with ⟨_, dv', hdv', _, hbin_u, _⟩
              have : dv' = dv_s := by
                have h1 := (mapLookup_eq_some_iff inst.decision_variables.sorted s dv').mpr hdv'
                have h2 := (mapLookup_eq_some_iff inst.decision_variables.sorted s dv_s).mpr hds
                rw [h1] at h2; exact Option.some.inj h2
              subst this; exact hbin_u hdsb
            · exact hrest_unit s b_s hm' dv_s hds hdsb

private theorem prepare_sos1_link_bounds_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst)
    {claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim}
    {prepared : collections.OrderedMap id.VariableID (bound.Bound ℚ)}
    (hok : sos1_promotion.prepare_sos1_link_bounds ratScalar pvInst view claims = ok (.Ok prepared)) :
    (∀ p ∈ prepared.entries,
      ValidBound p.2 ∧
      ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧
        (Sos1MemberKind dv.kind → ∀ v, BoundHolds p.2 v → BoundHolds dv.bound v) ∧
        ((∃ claim s ul ll dv_s,
            (p.1, claim) ∈ claims.entries ∧
            sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) ∧
            (s, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary ∧
            (Sos1MemberKind dv.kind → ∀ x, HostFeasible x → BoundHolds p.2 (x p.1))) ∨
         (dv.kind = .Binary ∧
          ∃ m claim ul ll,
            (m, claim) ∈ claims.entries ∧
            sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (p.1, ul, ll)) ∧
            ((∀ dv_m, (m, dv_m) ∈ inst.decision_variables.entries → Sos1MemberKind dv_m.kind) →
              ∀ x, HostFeasible x → (x m ≠ 0 → x p.1 = 1) → BoundHolds p.2 (x p.1))))) ∧
    (∀ m claim s ul ll, (m, claim) ∈ claims.entries →
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) →
      m ≠ s ∧ s ∉ claims.entries.map Prod.fst ∧
      (∀ dv_s, (s, dv_s) ∈ inst.decision_variables.entries → dv_s.kind = .Binary →
        (∀ l0, (effBound prepared s dv_s.bound).lower = some l0 → l0 ≤ 1) ∧
        (∀ u0, (effBound prepared s dv_s.bound).upper = some u0 → 0 ≤ u0)) ∧
      (∀ m' claim' ul' ll', (m', claim') ∈ claims.entries →
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim' = ok (some (s, ul', ll')) →
        m' = m)) := by
  unfold sos1_promotion.prepare_sos1_link_bounds at hok
  rcases bind_eq_ok hok with ⟨rc, hrc, hok⟩
  cases rc with
  | Err _ =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
    cases ok_eq_ok_iff.mp hok
  | Ok link_bounds =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
    unfold sos1_promotion.collect_sos1_link_bounds collections.OrderedMap.new
      collections.OrderedSet.new collections.OrderedMap.iter at hrc
    simp only [ratScalar_zero, ratScalar_one, bind_ok] at hrc
    rcases collect_sos1_link_bounds_loop_spec pvInst view inst hvc claims claims.entries
      (fun _ h => h) ⟨[], List.Pairwise.nil⟩ link_bounds ⟨[], List.Pairwise.nil⟩
      (fun _ h => by cases h) (fun _ h => by cases h)
      (fun _ h => by cases h) hrc with ⟨hlb_inv, _, hsel_info⟩
    unfold sos1_promotion.clip_link_bounds collections.OrderedMap.new
      collections.OrderedMap.iter at hok
    simp only [bind_ok] at hok
    rcases clip_link_bounds_loop_spec pvInst view inst HostFeasible hrelax hclip hvc claims
      link_bounds.entries hlb_inv ⟨[], List.Pairwise.nil⟩ prepared (fun _ h => by cases h) hok with
      ⟨hprep_inv, _, hsel_unit⟩
    refine ⟨?_, fun m c s ul ll hm hls => ?_⟩
    · intro p hp
      rcases hprep_inv p hp with ⟨hv, dv, hdv, hsub, _, hdisj⟩
      exact ⟨hv, dv, hdv, hsub, hdisj⟩
    · rcases hsel_info m c s ul ll hm hls with ⟨_, hne, hnc, ⟨b_s, hbs_mem⟩, huniq⟩
      exact ⟨hne, hnc, fun dv_s hds hdsb => hsel_unit s b_s hbs_mem dv_s hds hdsb, huniq⟩

/-! ### Member validation, canonical cardinality, isolation, and candidate building -/

private theorem ensure_sufficient_sos1_link_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {link_cid : id.ConstraintID} {member selector : id.VariableID}
    {interval : bound.Bound ℚ} {side : sos1_promotion.Sos1LinkSide}
    (hne : member ≠ selector)
    (hok : sos1_promotion.ensure_sufficient_sos1_link ratScalar pvInst view link_cid
      member selector interval side = ok (.Ok ())) :
    ∃ c, (link_cid, c) ∈ inst.constraints.entries ∧
      (∀ x, FullFeasible inst x → (x selector = 0 ∨ x selector = 1) →
        (side = .Upper → 0 < x member → x selector = 1) ∧
        (side = .Lower → x member < 0 → x selector = 1)) ∧
      (∀ y, BoundHolds interval (y member) → (y selector = 0 ∨ y selector = 1) →
        (y member ≠ 0 → y selector = 1) → ConstraintHolds c y) := by
  unfold sos1_promotion.ensure_sufficient_sos1_link at hok
  rcases bind_eq_ok hok with ⟨rc, hrc, hok⟩
  cases rc with
  | Err _ =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
    cases ok_eq_ok_iff.mp hok
  | Ok ab =>
    rcases ab with ⟨a, b⟩
    rcases sos1_link_coefficients_spec pvInst view inst hvc hne hrc with
      ⟨c, hc_mem, hup, hlo, hbneg, hc_iff⟩
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, uncurry_apply_pair,
      bound_impl_lower_rat, bound_impl_upper_rat] at hok
    cases hl : interval.lower with
    | none => rw [hl] at hok; cases ok_eq_ok_iff.mp hok
    | some l =>
      rw [hl] at hok; dsimp only at hok
      cases hu : interval.upper with
      | none => rw [hu] at hok; cases ok_eq_ok_iff.mp hok
      | some u =>
        rw [hu] at hok; dsimp only at hok
        simp only [ratScalar_abs_ref, ratScalar_neg_ref, bind_ok] at hok
        have hple : (side = .Upper → |a| * u ≤ -b) ∧ (side = .Lower → |a| * (-l) ≤ -b) := by
          cases side with
          | Upper =>
            simp only [ratScalar_clone, ratScalar_product_le, bind_ok] at hok
            by_cases hp : |a| * u ≤ -b
            · exact ⟨fun _ => hp, fun h => by cases h⟩
            · simp only [hp, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
              cases ok_eq_ok_iff.mp hok
          | Lower =>
            simp only [ratScalar_product_le, bind_ok] at hok
            by_cases hp : |a| * (-l) ≤ -b
            · exact ⟨(fun h => by cases h), fun _ => hp⟩
            · simp only [hp, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
              cases ok_eq_ok_iff.mp hok
        refine ⟨c, hc_mem, ?_, ?_⟩
        · intro x hf hbin
          have hch : a * x member + b * x selector ≤ 0 :=
            (hc_iff x).mp (hf.2.2.2.1 (link_cid, c) hc_mem)
          constructor
          · intro hsu hpos
            rcases hbin with hs0 | hs1
            · rw [hs0, mul_zero, add_zero] at hch
              have := mul_pos (hup hsu) hpos; linarith
            · exact hs1
          · intro hsl hneg
            rcases hbin with hs0 | hs1
            · rw [hs0, mul_zero, add_zero] at hch
              have := mul_pos_of_neg_of_neg (hlo hsl) hneg; linarith
            · exact hs1
        · intro y hbh hbin himp
          rw [hc_iff y]
          by_cases hym0 : y member = 0
          · rw [hym0, mul_zero, zero_add]
            rcases hbin with hs0 | hs1
            · rw [hs0, mul_zero]
            · rw [hs1, mul_one]; linarith
          · have hys1 : y selector = 1 := himp hym0
            rw [hys1, mul_one]
            cases side with
            | Upper =>
              have ha := hup rfl
              have habs : |a| = a := abs_of_pos ha
              have hyu : y member ≤ u := by have := hbh.2; simpa [hu] using this
              have hep' : a * u ≤ -b := by rw [← habs]; exact hple.1 rfl
              have hmul : a * y member ≤ a * u := mul_le_mul_of_nonneg_left hyu (le_of_lt ha)
              linarith
            | Lower =>
              have ha := hlo rfl
              have habs : |a| = -a := abs_of_neg ha
              have hyl : l ≤ y member := by have := hbh.1; simpa [hl] using this
              have hep' : (-a) * (-l) ≤ -b := by rw [← habs]; exact hple.2 rfl
              have hmul : (-a) * (-y member) ≤ (-a) * (-l) :=
                mul_le_mul_of_nonneg_left (by linarith) (by linarith)
              linarith

private theorem validate_optional_sos1_link_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {member selector : id.VariableID} {actual_id : Option id.ConstraintID}
    {interval : bound.Bound ℚ} {side : sos1_promotion.Sos1LinkSide}
    {relaxed relaxed1 : collections.OrderedSet id.ConstraintID}
    (hne : member ≠ selector)
    (hok : sos1_promotion.validate_optional_sos1_link ratScalar pvInst view member selector
      actual_id interval side relaxed = ok (.Ok (), relaxed1)) :
    (∀ cid, cid ∈ relaxed1.entries ↔ cid ∈ relaxed.entries ∨ actual_id = some cid) ∧
    (actual_id = none →
      (side = .Upper → ∀ v, BoundHolds interval v → v ≤ 0) ∧
      (side = .Lower → ∀ v, BoundHolds interval v → 0 ≤ v)) ∧
    (∀ cid, actual_id = some cid →
      ∃ c, (cid, c) ∈ inst.constraints.entries ∧
        (∀ x, FullFeasible inst x → (x selector = 0 ∨ x selector = 1) →
          (side = .Upper → 0 < x member → x selector = 1) ∧
          (side = .Lower → x member < 0 → x selector = 1)) ∧
        (∀ y, BoundHolds interval (y member) → (y selector = 0 ∨ y selector = 1) →
          (y member ≠ 0 → y selector = 1) → ConstraintHolds c y)) := by
  unfold sos1_promotion.validate_optional_sos1_link at hok
  cases actual_id with
  | none =>
    rcases bind_eq_ok hok with ⟨b, hb, hok⟩
    cases b with
    | true =>
      rw [if_pos rfl] at hok
      have := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).1; cases this
    | false =>
      rw [if_neg (by decide)] at hok
      have hrel := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).2; subst hrel
      refine ⟨fun _ => by simp, fun _ => ?_, fun _ h => by cases h⟩
      unfold sos1_promotion.Sos1LinkSide.is_required at hb
      simp only [ratScalar_zero, bind_ok] at hb
      cases side with
      | Upper =>
        simp only [bound_impl_upper_rat, bind_ok] at hb
        refine ⟨fun _ v hv => ?_, fun h => by cases h⟩
        cases hu : interval.upper with
        | none => rw [hu] at hb; cases ok_eq_ok_iff.mp hb
        | some u =>
          rw [hu] at hb; dsimp only at hb; rw [ratScalar_lt_ref] at hb
          have hnot : ¬ (0 < u) := fun h => Bool.false_ne_true ((ok_eq_ok_iff.mp hb).symm ▸ decide_eq_true h)
          have hvu : v ≤ u := by have := hv.2; simpa [hu] using this
          linarith
      | Lower =>
        simp only [bound_impl_lower_rat, bind_ok] at hb
        refine ⟨(fun h => by cases h), fun _ v hv => ?_⟩
        cases hl : interval.lower with
        | none => rw [hl] at hb; cases ok_eq_ok_iff.mp hb
        | some l =>
          rw [hl] at hb; dsimp only at hb; rw [ratScalar_lt_ref] at hb
          have hnot : ¬ (l < 0) := fun h => Bool.false_ne_true ((ok_eq_ok_iff.mp hb).symm ▸ decide_eq_true h)
          have hlv : l ≤ v := by have := hv.1; simpa [hl] using this
          linarith
  | some link_cid =>
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨b, rel1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedSet.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hrel1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    cases b with
    | false =>
      rw [if_neg (by decide)] at hok
      have := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).1; cases this
    | true =>
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      have hp := ok_eq_ok_iff.mp hok
      rcases Prod.mk.inj hp with ⟨hr_eq, hrel_eq⟩
      subst hr_eq; subst hrel_eq
      refine ⟨fun cid => ?_, (fun h => by cases h), fun cid hcid => ?_⟩
      · rw [← hrel1_eq, setInsertList_mem_iff relaxed.sorted link_cid cid]
        simp [eq_comm, or_comm]
      · cases hcid
        exact ensure_sufficient_sos1_link_spec pvInst view inst hvc hne hr

private theorem selector_bound_covers_member_spec
    {member_bound sel_bound : bound.Bound ℚ}
    (hsel_lo : ∀ l0, sel_bound.lower = some l0 → l0 ≤ 1)
    (hsel_hi : ∀ u0, sel_bound.upper = some u0 → 0 ≤ u0)
    (hok : sos1_promotion.selector_bound_covers_member ratScalar member_bound sel_bound 0 1 = ok true) :
    ∀ v, BoundHolds member_bound v → BoundHolds sel_bound (if v = 0 then 0 else 1) := by
  unfold sos1_promotion.selector_bound_covers_member at hok
  simp only [bound_impl_lower_rat, bound_impl_upper_rat, bind_ok] at hok
  cases hl : member_bound.lower with
  | none => rw [hl] at hok; cases ok_eq_ok_iff.mp hok
  | some l =>
    rw [hl] at hok; dsimp only at hok
    cases hu : member_bound.upper with
    | none => rw [hu] at hok; cases ok_eq_ok_iff.mp hok
    | some u =>
      rw [hu] at hok; dsimp only at hok
      simp only [ratScalar_le_ref, ratScalar_lt_ref, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨cbz, hcbz, hok⟩
      rcases bind_eq_ok hok with ⟨cbn, hcbn, hok⟩
      rcases bind_eq_ok hok with ⟨sez, hsez, hok⟩
      rcases bind_eq_ok hok with ⟨seo, hseo, hok⟩
      rcases bind_eq_ok hok with ⟨bad, hbad, hok⟩
      have hbad_f : bad = false := by
        have := ok_eq_ok_iff.mp hok; cases bad <;> simp at this ⊢
      have hcbz_t : l ≤ 0 → 0 ≤ u → cbz = true := fun hl0 hu0 => by
        simp only [hl0, decide_true, ↓reduceIte, hu0] at hcbz
        exact (ok_eq_ok_iff.mp hcbz).symm
      have hcbn_t : (l < 0 ∨ 0 < u) → cbn = true := fun h => by
        rcases h with hlt | hgt
        · simp only [hlt, decide_true, ↓reduceIte] at hcbn
          exact (ok_eq_ok_iff.mp hcbn).symm
        · by_cases hlt : l < 0
          · simp only [hlt, decide_true, ↓reduceIte] at hcbn; exact (ok_eq_ok_iff.mp hcbn).symm
          · simp only [hlt, decide_false, Bool.false_eq_true, ↓reduceIte, hgt, decide_true] at hcbn
            exact (ok_eq_ok_iff.mp hcbn).symm
      have hsez_f : sez = false → BoundHolds sel_bound 0 := fun hf => by
        unfold sos1_promotion.bound_excludes_zero at hsez
        simp only [bound_impl_lower_rat, bind_ok] at hsez
        refine ⟨?_, ?_⟩
        · cases hsl : sel_bound.lower with
          | none => trivial
          | some sl =>
            rw [hsl] at hsez; dsimp only at hsez; rw [ratScalar_lt_ref] at hsez
            have hnot : ¬ (0 < sl) := fun h => by
              have := ok_eq_ok_iff.mp hsez; rw [hf] at this
              exact Bool.false_ne_true (this.symm ▸ decide_eq_true h)
            linarith
        · cases hsu : sel_bound.upper with
          | none => trivial
          | some su => exact hsel_hi su hsu
      have hseo_f : seo = false → BoundHolds sel_bound 1 := fun hf => by
        unfold sos1_promotion.bound_excludes_one at hseo
        simp only [bound_impl_upper_rat, bind_ok] at hseo
        refine ⟨?_, ?_⟩
        · cases hsl : sel_bound.lower with
          | none => trivial
          | some sl => exact hsel_lo sl hsl
        · cases hsu : sel_bound.upper with
          | none => trivial
          | some su =>
            rw [hsu] at hseo; dsimp only at hseo; rw [ratScalar_lt_ref] at hseo
            have hnot : ¬ (su < 1) := fun h => by
              have := ok_eq_ok_iff.mp hseo; rw [hf] at this
              exact Bool.false_ne_true (this.symm ▸ decide_eq_true h)
            linarith
      intro v hv
      have hlv : l ≤ v := by have := hv.1; simpa [hl] using this
      have hvu : v ≤ u := by have := hv.2; simpa [hu] using this
      by_cases hv0 : v = 0
      · simp only [hv0, ↓reduceIte]
        have h1 : cbz = true := hcbz_t (by linarith) (by linarith)
        rw [h1, if_pos rfl] at hbad
        cases hsz : sez with
        | true => rw [hsz, if_pos rfl] at hbad; rw [hbad_f] at hbad; cases ok_eq_ok_iff.mp hbad
        | false => exact hsez_f hsz
      · simp only [hv0, ↓reduceIte]
        have hne : l < 0 ∨ 0 < u := by
          rcases lt_or_gt_of_ne hv0 with hlt | hgt
          · exact Or.inl (by linarith)
          · exact Or.inr (by linarith)
        have h1 : cbn = true := hcbn_t hne
        cases hcz : cbz with
        | true =>
          rw [hcz, if_pos rfl] at hbad
          cases hsz : sez with
          | true => rw [hsz, if_pos rfl] at hbad; rw [hbad_f] at hbad; cases ok_eq_ok_iff.mp hbad
          | false =>
            rw [hsz, if_neg (by decide), h1, if_pos rfl] at hbad
            have hso : seo = false := (ok_eq_ok_iff.mp hbad).trans hbad_f
            exact hseo_f hso
        | false =>
          rw [hcz, if_neg (by decide), h1, if_pos rfl] at hbad
          have hso : seo = false := (ok_eq_ok_iff.mp hbad).trans hbad_f
          exact hseo_f hso

/-- Semantic invariant maintained for every validated member of an SOS1 candidate. -/
private def ValidatedMemberInv (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (fresh_selectors : collections.OrderedMap id.VariableID id.VariableID)
    (m : id.VariableID) : Prop :=
  ∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧
    Sos1MemberKind dv.kind ∧
    mapLookup m inst.fixed_values.entries = none ∧
    mapLookup m inst.dependencies.entries = none ∧
    (mapLookup m fresh_selectors.entries = none → dv.kind = .Binary) ∧
    (∀ s, mapLookup m fresh_selectors.entries = some s →
      dv.kind ≠ .Binary ∧
      ∃ dv_s, (s, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary ∧
        (∀ x, HostFeasible x → x m ≠ 0 → x s = 1) ∧
        (∀ v, BoundHolds (effBound tightened m dv.bound) v →
          BoundHolds (effBound tightened s dv_s.bound) (if v = 0 then 0 else 1)))

set_option maxHeartbeats 400000 in
private theorem validate_sos1_members_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hvc : ViewConsistent pvInst view inst)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (htight_member_fwd : ∀ m b, (m, b) ∈ tightened.entries →
      (∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧ Sos1MemberKind dv.kind ∧ dv.kind ≠ .Binary) →
      ∀ x, HostFeasible x → BoundHolds b (x m))
    (hprep_sel : ∀ m claim s ul ll, (m, claim) ∈ claims.entries →
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) →
      m ≠ s ∧ s ∉ claims.entries.map Prod.fst ∧
      (∀ dv_s, (s, dv_s) ∈ inst.decision_variables.entries → dv_s.kind = .Binary →
        (∀ l0, (effBound tightened s dv_s.bound).lower = some l0 → l0 ≤ 1) ∧
        (∀ u0, (effBound tightened s dv_s.bound).upper = some u0 → 0 ≤ u0)) ∧
      (∀ m' claim' ul' ll', (m', claim') ∈ claims.entries →
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim' = ok (some (s, ul', ll')) →
        m' = m))
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hl_nodup : l.Pairwise (fun a b => a.1 ≠ b.1))
    (hsub : ∀ p ∈ l, p ∈ claims.entries)
    (members : collections.OrderedSet id.VariableID)
    {members_out : collections.OrderedSet id.VariableID}
    (hdisj_l : ∀ p ∈ l, p.1 ∉ members.entries)
    (fresh : collections.OrderedMap id.VariableID id.VariableID)
    {fresh_out : collections.OrderedMap id.VariableID id.VariableID}
    (relaxed : collections.OrderedSet id.ConstraintID)
    {relaxed_out : collections.OrderedSet id.ConstraintID}
    (hfresh_sub : ∀ p ∈ fresh.entries, p.1 ∈ members.entries)
    (hmem_inv : ∀ m ∈ members.entries, ValidatedMemberInv inst HostFeasible tightened fresh m)
    (hrel_bwd : ∀ cid ∈ relaxed.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
      ∀ y, (∀ p ∈ inst.decision_variables.entries,
          DomainHolds p.2 (y p.1)) →
        (∀ p ∈ tightened.entries, BoundHolds p.2 (y p.1)) →
        (∀ p ∈ fresh.entries, y p.2 = if y p.1 = 0 then 0 else 1) →
        ConstraintHolds c y)
    (hfresh_claim : ∀ p ∈ fresh.entries, ∃ claim ul ll,
      (p.1, claim) ∈ claims.entries ∧
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (p.2, ul, ll)) ∧
      (∀ cid, ul = some cid → cid ∈ relaxed.entries) ∧
      (∀ cid, ll = some cid → cid ∈ relaxed.entries))
    (hok : sos1_promotion.validate_sos1_members_loop ratScalar pvInst l view tightened
      members fresh relaxed 0 1 = ok (.Ok (members_out, fresh_out, relaxed_out))) :
    (∀ m, m ∈ members_out.entries ↔ m ∈ members.entries ∨ m ∈ l.map Prod.fst) ∧
    (∀ p ∈ fresh_out.entries, p.1 ∈ members_out.entries) ∧
    (∀ m ∈ members_out.entries, ValidatedMemberInv inst HostFeasible tightened fresh_out m) ∧
    (∀ p ∈ fresh_out.entries, ∃ claim ul ll,
      (p.1, claim) ∈ claims.entries ∧
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (p.2, ul, ll)) ∧
      (∀ cid, ul = some cid → cid ∈ relaxed_out.entries) ∧
      (∀ cid, ll = some cid → cid ∈ relaxed_out.entries)) ∧
    (∀ m s, (m, s) ∈ fresh.entries → (m, s) ∈ fresh_out.entries) ∧
    (∀ m claim s ul ll, (m, claim) ∈ l →
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) →
      (m, s) ∈ fresh_out.entries) ∧
    (∀ cid ∈ relaxed_out.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
      ∀ y, (∀ p ∈ inst.decision_variables.entries,
          DomainHolds p.2 (y p.1)) →
        (∀ p ∈ tightened.entries, BoundHolds p.2 (y p.1)) →
        (∀ p ∈ fresh_out.entries, y p.2 = if y p.1 = 0 then 0 else 1) →
        ConstraintHolds c y) := by
  induction l generalizing members fresh relaxed with
  | nil =>
    unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp
    rcases Prod.mk.inj hp with ⟨rfl, hp2⟩
    rcases Prod.mk.inj hp2 with ⟨rfl, rfl⟩
    exact ⟨fun _ => by simp, hfresh_sub, hmem_inv, hfresh_claim,
      (fun _ _ h => h), (fun _ _ _ _ _ hm => by cases hm), hrel_bwd⟩
  | cons p rest ih =>
    rcases p with ⟨member, claim⟩
    rcases List.pairwise_cons.mp hl_nodup with ⟨hm_ne_rest, hrest_nodup⟩
    unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hpmem : (member, claim) ∈ claims.entries := hsub (member, claim) List.mem_cons_self
    have hrest_sub : ∀ q ∈ rest, q ∈ claims.entries :=
      fun q hq => hsub q (List.mem_cons_of_mem _ hq)
    have hm_not_in : member ∉ members.entries := hdisj_l (member, claim) List.mem_cons_self
    have hm_not_fresh : mapLookup member fresh.entries = none := by
      cases hlu : mapLookup member fresh.entries with
      | none => rfl
      | some s =>
        exfalso
        exact hm_not_in (hfresh_sub (member, s) ((mapLookup_eq_some_iff fresh.sorted member s).mp hlu))
    rw [hvc.1 member, bind_ok] at hok
    cases hdv : mapLookup member inst.decision_variables.entries with
    | none => rw [hdv] at hok; cases ok_eq_ok_iff.mp hok
    | some dv =>
      rw [hdv] at hok; dsimp only at hok
      have hdv_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted member dv).mp hdv
      unfold decision_variable.DecisionVariable.impl.bound at hok
      simp only [bind_ok, lookup_effective_bound_eq] at hok
      rcases bind_eq_ok hok with ⟨b1, _, hok⟩
      cases b1 with
      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
      | true =>
        rw [if_pos rfl] at hok
        unfold decision_variable.DecisionVariable.impl.kind at hok
        simp only [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
        cases b2 with
        | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
        | false =>
          rw [if_neg (by decide)] at hok
          have hsupp : Sos1MemberKind dv.kind := by
            cases hk : dv.kind <;> rw [hk] at hb2 <;> simp [Sos1MemberKind] at hb2 ⊢
          rw [hvc.2.1 member, bind_ok] at hok
          cases hfx : mapLookup member inst.fixed_values.entries with
          | some _ => rw [hfx] at hok; simp only [core.option.Option.is_some] at hok; cases ok_eq_ok_iff.mp hok
          | none =>
            rw [hfx] at hok; simp only [core.option.Option.is_some] at hok
            rw [if_neg (by decide)] at hok
            rcases hvc.2.2.1.1 member with ⟨bdep, hbdep⟩
            rw [hbdep, bind_ok] at hok
            cases bdep with
            | true => simp only [↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte] at hok
              have hdp : mapLookup member inst.dependencies.entries = none := by
                cases hlu : mapLookup member inst.dependencies.entries with
                | none => rfl
                | some d =>
                  have ht := hvc.2.2.1.2 member (by simp [hlu])
                  rw [hbdep] at ht; cases ok_eq_ok_iff.mp ht
              rcases bind_eq_ok hok with ⟨ins_m, hins_m, hok⟩
              rcases ins_m with ⟨_, members1⟩
              simp only [uncurry_apply_pair] at hok
              unfold collections.OrderedSet.insert at hins_m
              simp only [variableID_raw_id, bind_ok] at hins_m
              have hm1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins_m)).2
              have hm1_mem : ∀ k, k ∈ members1.entries ↔ k = member ∨ k ∈ members.entries := by
                intro k; rw [← hm1_eq]; exact setInsertList_mem_iff members.sorted member k
              have hdisj_rest : ∀ q ∈ rest, q.1 ∉ members1.entries := by
                intro q hq hqin
                rcases (hm1_mem q.1).mp hqin with heq | hqin'
                · exact hm_ne_rest q hq heq.symm
                · exact hdisj_l q (List.mem_cons_of_mem _ hq) hqin'
              rcases bind_eq_ok hok with ⟨o3, ho3, hok⟩
              cases o3 with
              | none =>
                dsimp only at hok
                rcases kind_ne_binary_iff dv.kind with ⟨b5, hb5_eq, hb5_iff⟩
                rw [hb5_eq, bind_ok] at hok
                cases b5 with
                | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [if_neg (by decide)] at hok
                  have hbin : dv.kind = .Binary := by
                    by_contra hne; exact Bool.false_ne_true (hb5_iff.mpr hne)
                  have hmem_inv1 : ∀ m ∈ members1.entries, ValidatedMemberInv inst HostFeasible tightened fresh m := by
                    intro m hm
                    rcases (hm1_mem m).mp hm with rfl | hm'
                    · exact ⟨dv, hdv_mem, hsupp, hfx, hdp, fun _ => hbin,
                        fun s hs => by rw [hm_not_fresh] at hs; cases hs⟩
                    · exact hmem_inv m hm'
                  rcases ih hrest_nodup hrest_sub members1 hdisj_rest fresh relaxed
                    (fun q hq => (hm1_mem q.1).mpr (Or.inr (hfresh_sub q hq)))
                    hmem_inv1 hrel_bwd hfresh_claim hok with
                    ⟨hmo_mem, hfo_sub, hmo_inv, hfo_cl, hfo_mono, hfo_rest, hro_bwd⟩
                  refine ⟨fun m => ?_, hfo_sub, hmo_inv, hfo_cl, hfo_mono, fun m c s ul ll hm hls => ?_, hro_bwd⟩
                  · rw [hmo_mem, hm1_mem, List.map_cons, List.mem_cons]; tauto
                  · rcases List.mem_cons.mp hm with heq | hm'
                    · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
                      rw [ho3] at hls; cases ok_eq_ok_iff.mp hls
                    · exact hfo_rest m c s ul ll hm' hls
              | some t =>
                rcases t with ⟨selector, upper_link, lower_link⟩
                have ⟨hne_ms, _, hsel_u, _⟩ := hprep_sel member claim selector upper_link lower_link hpmem ho3
                rcases bind_eq_ok hok with ⟨b5, hb5, hok⟩
                have hb5_iff : b5 = true ↔ dv.kind = .Binary := by
                  unfold decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq at hb5
                  cases hk : dv.kind <;> rw [hk] at hb5 <;>
                    simp [decision_variable.Kind.read_discriminant] at hb5 ⊢ <;>
                    exact hb5
                cases b5 with
                | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [if_neg (by decide)] at hok
                  have hne_bin : dv.kind ≠ .Binary := fun h => Bool.false_ne_true (hb5_iff.mpr h)
                  rw [hvc.1 selector, bind_ok] at hok
                  cases hdv1 : mapLookup selector inst.decision_variables.entries with
                  | none => rw [hdv1] at hok; cases ok_eq_ok_iff.mp hok
                  | some dv1 =>
                    rw [hdv1] at hok; dsimp only at hok
                    have hdv1_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted selector dv1).mp hdv1
                    rcases kind_ne_binary_iff dv1.kind with ⟨b6, hb6_eq, hb6_iff⟩
                    rw [hb6_eq, bind_ok] at hok
                    cases b6 with
                    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                    | false =>
                      rw [if_neg (by decide)] at hok
                      have hdv1_bin : dv1.kind = .Binary := by
                        by_contra hne; exact Bool.false_ne_true (hb6_iff.mpr hne)
                      rcases bind_eq_ok hok with ⟨b8, hb8, hok⟩
                      cases b8 with
                      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
                      | true =>
                        rw [if_pos rfl] at hok
                        have ⟨hsl1, hsu0⟩ := hsel_u dv1 hdv1_mem hdv1_bin
                        have hcover := selector_bound_covers_member_spec hsl1 hsu0 hb8
                        rcases bind_eq_ok hok with ⟨vr1, hvr1, hok⟩
                        rcases vr1 with ⟨r, rel1⟩
                        simp only [uncurry_apply_pair] at hok
                        cases r with
                        | Err _ =>
                          simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
                          cases ok_eq_ok_iff.mp hok
                        | Ok _ =>
                          simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
                          rcases validate_optional_sos1_link_spec pvInst view inst hvc hne_ms hvr1 with
                            ⟨hrel1_mem, hul_none, hul_some⟩
                          rcases bind_eq_ok hok with ⟨vr2, hvr2, hok⟩
                          rcases vr2 with ⟨r1, rel2⟩
                          simp only [uncurry_apply_pair] at hok
                          cases r1 with
                          | Err _ =>
                            simp only [bind_ok, from_residual_err_eq] at hok
                            cases ok_eq_ok_iff.mp hok
                          | Ok _ =>
                            simp only [bind_ok] at hok
                            rcases validate_optional_sos1_link_spec pvInst view inst hvc hne_ms hvr2 with
                              ⟨hrel2_mem, hll_none, hll_some⟩
                            rcases bind_eq_ok hok with ⟨ins_f, hins_f, hok⟩
                            rcases ins_f with ⟨_, fresh1⟩
                            simp only [uncurry_apply_pair] at hok
                            unfold collections.OrderedMap.insert at hins_f
                            simp only [variableID_raw_id, bind_ok] at hins_f
                            have hf1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins_f)).2
                            have hf1_s : (mapInsertList member selector fresh.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
                              have := fresh1.sorted; rw [← hf1_eq] at this; exact this
                            have hf1_lu : ∀ k, mapLookup k fresh1.entries =
                                if k = member then some selector else mapLookup k fresh.entries := fun k => by
                              rw [← hf1_eq, mapLookup_mapInsertList fresh.sorted member selector hf1_s k]
                            have hf1_mem_new : (member, selector) ∈ fresh1.entries :=
                              (mapLookup_eq_some_iff fresh1.sorted member selector).mp (by rw [hf1_lu]; simp)
                            have hf1_sub : ∀ q ∈ fresh1.entries, q.1 ∈ members1.entries := by
                              intro ⟨k, v⟩ hkv
                              have hlu := (mapLookup_eq_some_iff fresh1.sorted k v).mpr hkv
                              rw [hf1_lu] at hlu
                              by_cases hk : k = member
                              · subst hk; exact (hm1_mem k).mpr (Or.inl rfl)
                              · simp [hk] at hlu
                                exact (hm1_mem k).mpr (Or.inr (hfresh_sub (k, v)
                                  ((mapLookup_eq_some_iff fresh.sorted k v).mp hlu)))
                            have hm_imp_s : ∀ x, HostFeasible x → x member ≠ 0 → x selector = 1 := by
                              intro x hx hne0
                              have hf := hrelax x hx
                              have hdom_s := hf.1 (selector, dv1) hdv1_mem
                              simp only [DomainHolds, hdv1_bin] at hdom_s
                              have hdom_m := hf.1 (member, dv) hdv_mem
                              have hxm_bh : BoundHolds (effBound tightened member dv.bound) (x member) := by
                                unfold effBound
                                cases hlu_t : mapLookup member tightened.entries with
                                | none =>
                                  cases hk : dv.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hdom_m hsupp
                                  · exact hdom_m
                                  · exact hdom_m.2
                                  · exact hdom_m.2
                                  · exact hdom_m
                                | some bt =>
                                  exact htight_member_fwd member bt
                                    ((mapLookup_eq_some_iff tightened.sorted member bt).mp hlu_t)
                                    ⟨dv, hdv_mem, hsupp, hne_bin⟩ x hx
                              rcases lt_or_gt_of_ne hne0 with hneg | hpos
                              · cases hll : lower_link with
                                | none =>
                                  have hge0 := (hll_none hll).2 rfl (x member) hxm_bh
                                  linarith
                                | some llc =>
                                  rcases hll_some llc hll with ⟨_, _, hf_link, _⟩
                                  exact (hf_link x hf hdom_s.1).2 rfl hneg
                              · cases hul : upper_link with
                                | none =>
                                  have hle0 := (hul_none hul).1 rfl (x member) hxm_bh
                                  linarith
                                | some ulc =>
                                  rcases hul_some ulc hul with ⟨_, _, hf_link, _⟩
                                  exact (hf_link x hf hdom_s.1).1 rfl hpos
                            have hmem_inv1 : ∀ m ∈ members1.entries, ValidatedMemberInv inst HostFeasible tightened fresh1 m := by
                              intro m hm
                              rcases (hm1_mem m).mp hm with rfl | hm'
                              · refine ⟨dv, hdv_mem, hsupp, hfx, hdp, ?_, ?_⟩
                                · intro hnone; rw [hf1_lu] at hnone; simp at hnone
                                · intro s hs; rw [hf1_lu] at hs; simp at hs; subst hs
                                  exact ⟨hne_bin, dv1, hdv1_mem, hdv1_bin, hm_imp_s, hcover⟩
                              · have hne_m : m ≠ member := fun heq => hm_not_in (heq ▸ hm')
                                rcases hmem_inv m hm' with ⟨dv0, hdv0, hsp0, hfx0, hdp0, hre0, hfr0⟩
                                refine ⟨dv0, hdv0, hsp0, hfx0, hdp0, ?_, ?_⟩
                                · intro hnone; rw [hf1_lu, if_neg hne_m] at hnone; exact hre0 hnone
                                · intro s hs; rw [hf1_lu, if_neg hne_m] at hs; exact hfr0 s hs
                            have hrel2_bwd : ∀ cid ∈ rel2.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
                                ∀ y, (∀ p ∈ inst.decision_variables.entries,
                                    DomainHolds p.2 (y p.1)) →
                                  (∀ p ∈ tightened.entries, BoundHolds p.2 (y p.1)) →
                                  (∀ p ∈ fresh1.entries, y p.2 = if y p.1 = 0 then 0 else 1) →
                                  ConstraintHolds c y := by
                              intro cid hcid c hc_mem y hdom htigh hfr1
                              have hfr0 : ∀ q ∈ fresh.entries, y q.2 = if y q.1 = 0 then 0 else 1 := by
                                intro ⟨k, v⟩ hkv
                                have hne_k : k ≠ member := fun heq => hm_not_in (heq ▸ hfresh_sub (k, v) hkv)
                                apply hfr1 (k, v)
                                exact (mapLookup_eq_some_iff fresh1.sorted k v).mp
                                  (by rw [hf1_lu, if_neg hne_k]; exact (mapLookup_eq_some_iff fresh.sorted k v).mpr hkv)
                              have hym_eff : BoundHolds (effBound tightened member dv.bound) (y member) := by
                                unfold effBound
                                cases hlu_t : mapLookup member tightened.entries with
                                | some bt => exact htigh (member, bt) ((mapLookup_eq_some_iff tightened.sorted member bt).mp hlu_t)
                                | none =>
                                  have hd := hdom (member, dv) hdv_mem
                                  cases hk : dv.kind <;> simp [DomainHolds, Sos1MemberKind, hk] at hd hsupp
                                  · exact hd
                                  · exact hd.2
                                  · exact hd.2
                                  · exact hd
                              have hys_bin : y selector = 0 ∨ y selector = 1 := by
                                have hd := hdom (selector, dv1) hdv1_mem
                                simp [DomainHolds, hdv1_bin] at hd; exact hd.1
                              have hys_ind : y member ≠ 0 → y selector = 1 := fun hne0 => by
                                have := hfr1 (member, selector) hf1_mem_new
                                simp [hne0] at this; exact this
                              rcases (hrel2_mem cid).mp hcid with hcid1 | hll_eq
                              · rcases (hrel1_mem cid).mp hcid1 with hcid0 | hul_eq
                                · exact hrel_bwd cid hcid0 c hc_mem y hdom htigh hfr0
                                · rcases hul_some cid hul_eq with ⟨c', hc'_mem, _, hbwd⟩
                                  have : c' = c := by
                                    have h1 := (mapLookup_eq_some_iff inst.constraints.sorted cid c').mpr hc'_mem
                                    have h2 := (mapLookup_eq_some_iff inst.constraints.sorted cid c).mpr hc_mem
                                    rw [h1] at h2; exact Option.some.inj h2
                                  subst this; exact hbwd y hym_eff hys_bin hys_ind
                              · rcases hll_some cid hll_eq with ⟨c', hc'_mem, _, hbwd⟩
                                have : c' = c := by
                                  have h1 := (mapLookup_eq_some_iff inst.constraints.sorted cid c').mpr hc'_mem
                                  have h2 := (mapLookup_eq_some_iff inst.constraints.sorted cid c).mpr hc_mem
                                  rw [h1] at h2; exact Option.some.inj h2
                                subst this; exact hbwd y hym_eff hys_bin hys_ind
                            have hfresh1_claim : ∀ q ∈ fresh1.entries, ∃ cl ul ll,
                                (q.1, cl) ∈ claims.entries ∧
                                sos1_promotion.Sos1BigMSelectorClaim.linked_selector cl = ok (some (q.2, ul, ll)) ∧
                                (∀ cid, ul = some cid → cid ∈ rel2.entries) ∧
                                (∀ cid, ll = some cid → cid ∈ rel2.entries) := by
                              intro ⟨k, v⟩ hkv
                              have hlu := (mapLookup_eq_some_iff fresh1.sorted k v).mpr hkv
                              rw [hf1_lu] at hlu
                              by_cases hk : k = member
                              · subst hk; simp at hlu; subst hlu
                                refine ⟨claim, upper_link, lower_link, hpmem, ho3, ?_, ?_⟩
                                · intro cid hcid; exact (hrel2_mem cid).mpr (Or.inl ((hrel1_mem cid).mpr (Or.inr hcid)))
                                · intro cid hcid; exact (hrel2_mem cid).mpr (Or.inr hcid)
                              · simp [hk] at hlu
                                rcases hfresh_claim (k, v) ((mapLookup_eq_some_iff fresh.sorted k v).mp hlu) with
                                  ⟨cl, ul, ll, hclm, hls, hulm, hllm⟩
                                exact ⟨cl, ul, ll, hclm, hls,
                                  fun cid hcid => (hrel2_mem cid).mpr (Or.inl ((hrel1_mem cid).mpr (Or.inl (hulm cid hcid)))),
                                  fun cid hcid => (hrel2_mem cid).mpr (Or.inl ((hrel1_mem cid).mpr (Or.inl (hllm cid hcid))))⟩
                            rcases ih hrest_nodup hrest_sub members1 hdisj_rest fresh1 rel2
                              hf1_sub hmem_inv1 hrel2_bwd hfresh1_claim hok with
                              ⟨hmo_mem, hfo_sub, hmo_inv, hfo_cl, hfo_mono, hfo_rest, hro_bwd⟩
                            refine ⟨fun m => ?_, hfo_sub, hmo_inv, hfo_cl, ?_, ?_, hro_bwd⟩
                            · rw [hmo_mem, hm1_mem, List.map_cons, List.mem_cons]
                              constructor
                              · intro h
                                rcases h with (h | h) | h
                                · exact Or.inr (Or.inl h)
                                · exact Or.inl h
                                · exact Or.inr (Or.inr h)
                              · intro h
                                rcases h with h | h | h
                                · exact Or.inl (Or.inr h)
                                · exact Or.inl (Or.inl h)
                                · exact Or.inr h
                            · intro m s hms
                              have hne_m : m ≠ member := fun heq => hm_not_in (heq ▸ hfresh_sub (m, s) hms)
                              have hms1 : (m, s) ∈ fresh1.entries := by
                                rw [← hf1_eq]
                                exact (mapInsertList_mem_iff fresh.sorted member selector (m, s)).mpr (Or.inr ⟨hms, hne_m⟩)
                              exact hfo_mono m s hms1
                            · intro m c s ul ll hm hls
                              rcases List.mem_cons.mp hm with heq | hm'
                              · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
                                rw [ho3] at hls
                                have hs_eq := (Prod.mk.inj (Option.some.inj (ok_eq_ok_iff.mp hls))).1
                                subst hs_eq
                                exact hfo_mono m selector hf1_mem_new
                              · exact hfo_rest m c s ul ll hm' hls

private theorem terms_match_unit_set_loop_spec
    (l : List (Std.U64 × ℚ)) (expected : collections.OrderedSet id.VariableID)
    (hok : sos1_promotion.terms_match_unit_set_loop ratScalar l expected 1 = ok true) :
    ∀ p ∈ l, p.1 ∈ expected.entries ∧ p.2 = 1 := by
  induction l with
  | nil => intro _ hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨tk, tc⟩
    unfold sos1_promotion.terms_match_unit_set_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    unfold collections.OrderedSet.contains at hok
    simp only [variableID_raw_id, bind_ok] at hok
    cases hsc : expected.entries.contains tk with
    | false => rw [hsc] at hok; simp only [Bool.false_eq_true, ↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok
    | true =>
      rw [hsc] at hok; simp only [↓reduceIte, coeff_value_rat, ratScalar_eq_ref, bind_ok] at hok
      by_cases h1 : tc = 1
      · simp only [h1, decide_true, ↓reduceIte] at hok
        intro p hp
        rcases List.mem_cons.mp hp with rfl | hp'
        · exact ⟨List.contains_iff_mem.mp hsc, h1⟩
        · exact ih hok p hp'
      · simp only [h1, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        cases ok_eq_ok_iff.mp hok

private theorem pairwise_nodup_subset_len_eq {l1 l2 : List Std.U64}
    (hs1 : l1.Pairwise (fun a b => a.val < b.val))
    (hs2 : l2.Pairwise (fun a b => a.val < b.val))
    (hsub : ∀ x ∈ l1, x ∈ l2) (hlen : l1.length = l2.length) :
    ∀ x, x ∈ l1 ↔ x ∈ l2 := by
  have hnd1 : l1.Nodup := hs1.imp (fun h => by intro heq; rw [heq] at h; exact Nat.lt_irrefl _ h)
  have hnd2 : l2.Nodup := hs2.imp (fun h => by intro heq; rw [heq] at h; exact Nat.lt_irrefl _ h)
  have hsub_len : ∀ (a b : List Std.U64), a.Nodup → (∀ y ∈ a, y ∈ b) → a.length ≤ b.length := by
    intro a
    induction a with
    | nil => intro _ _ _; simp
    | cons hd tl ih =>
      intro b hnda hsub_a
      rcases List.nodup_cons.mp hnda with ⟨hnot, hnd_tl⟩
      have hhd_in : hd ∈ b := hsub_a hd List.mem_cons_self
      have hsub_er : ∀ y ∈ tl, y ∈ b.erase hd := fun y hy =>
        (List.mem_erase_of_ne (fun heq => by subst heq; exact hnot hy)).mpr
          (hsub_a y (List.mem_cons_of_mem _ hy))
      have hle := ih (b.erase hd) hnd_tl hsub_er
      have hlen_er := List.length_erase_of_mem hhd_in
      have hb_pos : 0 < b.length := List.length_pos_of_mem hhd_in
      simp only [List.length_cons]
      omega
  intro x
  refine ⟨hsub x, fun hx => ?_⟩
  by_contra hnot
  have hsub2 : ∀ y ∈ x :: l1, y ∈ l2 := fun y hy => by
    rcases List.mem_cons.mp hy with rfl | hy'
    · exact hx
    · exact hsub y hy'
  have hle := hsub_len (x :: l1) l2 (List.nodup_cons.mpr ⟨hnot, hnd1⟩) hsub2
  simp [hlen] at hle

private theorem collect_expected_selectors_loop_spec
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (acc out : collections.OrderedSet id.VariableID)
    (hok : sos1_promotion.collect_expected_selectors_loop l acc = ok out) :
    ∀ s, s ∈ out.entries ↔ s ∈ acc.entries ∨
      ∃ m c, (m, c) ∈ l ∧ sos1_promotion.Sos1BigMSelectorClaim.selector_id c m = ok s := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.collect_expected_selectors_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; subst this
    intro s; simp
  | cons p rest ih =>
    rcases p with ⟨m0, c0⟩
    unfold sos1_promotion.collect_expected_selectors_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨s0, hs0, hok⟩
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedSet.insert at hins
    simp only [variableID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    have hacc1_mem : ∀ k, k ∈ acc1.entries ↔ k = s0 ∨ k ∈ acc.entries := by
      intro k; rw [← hacc1_eq]; exact setInsertList_mem_iff acc.sorted s0 k
    have hrest := ih acc1 hok
    intro s
    rw [hrest s, hacc1_mem s]
    constructor
    · intro h
      rcases h with (rfl | hacc) | ⟨m, c, hm, hsel⟩
      · exact Or.inr ⟨m0, c0, List.mem_cons_self, hs0⟩
      · exact Or.inl hacc
      · exact Or.inr ⟨m, c, List.mem_cons_of_mem _ hm, hsel⟩
    · intro h
      rcases h with hacc | ⟨m, c, hm, hsel⟩
      · exact Or.inl (Or.inr hacc)
      · rcases List.mem_cons.mp hm with heq | hm'
        · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
          rw [hs0] at hsel; exact Or.inl (Or.inl (ok_eq_ok_iff.mp hsel).symm)
        · exact Or.inr ⟨m, c, hm', hsel⟩

private theorem evalTerms_unit_eq_sum (l : List (Std.U64 × ℚ)) (x : Assignment)
    (h1 : ∀ p ∈ l, p.2 = 1) :
    evalTerms l x = (l.map (fun p => x p.1)).sum := by
  induction l with
  | nil => simp [evalTerms_nil]
  | cons hd tl ih =>
    rw [evalTerms_cons, h1 hd List.mem_cons_self, one_mul,
      ih (fun p hp => h1 p (List.mem_cons_of_mem _ hp))]
    simp

private theorem sum_binary_le_one_of_at_most_one {l : List Std.U64}
    (hnd : l.Nodup) (x : Assignment)
    (hbin : ∀ u ∈ l, x u = 0 ∨ x u = 1)
    (hamo : ∀ u ∈ l, ∀ v ∈ l, x u ≠ 0 → x v ≠ 0 → u = v) :
    (l.map x).sum ≤ 1 := by
  induction l with
  | nil => simp
  | cons hd tl ih =>
    rcases List.nodup_cons.mp hnd with ⟨hnot, hnd_tl⟩
    simp only [List.map_cons, List.sum_cons]
    rcases hbin hd List.mem_cons_self with h0 | h1
    · rw [h0, zero_add]
      exact ih hnd_tl (fun u hu => hbin u (List.mem_cons_of_mem _ hu))
        (fun u hu v hv => hamo u (List.mem_cons_of_mem _ hu) v (List.mem_cons_of_mem _ hv))
    · have htl0 : (tl.map x).sum = 0 := by
        apply List.sum_eq_zero
        intro q hq
        rcases List.mem_map.mp hq with ⟨v, hv, rfl⟩
        by_contra hne0
        have heq := hamo hd List.mem_cons_self v (List.mem_cons_of_mem _ hv) (by rw [h1]; norm_num) hne0
        exact hnot (heq ▸ hv)
      rw [h1, htl0, add_zero]

private theorem at_most_one_of_sum_binary_le_one {l : List Std.U64}
    (hnd : l.Nodup) (x : Assignment)
    (hbin : ∀ u ∈ l, x u = 0 ∨ x u = 1)
    (hsum : (l.map x).sum ≤ 1) :
    ∀ u ∈ l, ∀ v ∈ l, x u ≠ 0 → x v ≠ 0 → u = v := by
  induction l with
  | nil => intro _ hu; cases hu
  | cons hd tl ih =>
    rcases List.nodup_cons.mp hnd with ⟨hnot, hnd_tl⟩
    simp only [List.map_cons, List.sum_cons] at hsum
    have htl_nn : ∀ q ∈ tl.map x, (0 : ℚ) ≤ q := by
      intro q hq
      rcases List.mem_map.mp hq with ⟨w, hw, rfl⟩
      rcases hbin w (List.mem_cons_of_mem _ hw) with h0 | h1 <;> linarith
    have htl_sum_nn : 0 ≤ (tl.map x).sum := List.sum_nonneg htl_nn
    intro u hu v hv hxu hxv
    rcases List.mem_cons.mp hu with rfl | hu' <;> rcases List.mem_cons.mp hv with rfl | hv'
    · rfl
    · exfalso
      have hhd1 : x u = 1 := by
        rcases hbin u List.mem_cons_self with h0 | h1
        · exact absurd h0 hxu
        · exact h1
      have hv1 : x v = 1 := by
        rcases hbin v (List.mem_cons_of_mem _ hv') with h0 | h1
        · exact absurd h0 hxv
        · exact h1
      have hv_le : x v ≤ (tl.map x).sum :=
        List.single_le_sum htl_nn (x v) (List.mem_map.mpr ⟨v, hv', rfl⟩)
      linarith
    · exfalso
      have hhd1 : x v = 1 := by
        rcases hbin v List.mem_cons_self with h0 | h1
        · exact absurd h0 hxv
        · exact h1
      have hu1 : x u = 1 := by
        rcases hbin u (List.mem_cons_of_mem _ hu') with h0 | h1
        · exact absurd h0 hxu
        · exact h1
      have hu_le : x u ≤ (tl.map x).sum :=
        List.single_le_sum htl_nn (x u) (List.mem_map.mpr ⟨u, hu', rfl⟩)
      linarith
    · have hhd_nn : 0 ≤ x hd := by
        rcases hbin hd List.mem_cons_self with h0 | h1 <;> linarith
      exact ih hnd_tl (fun w hw => hbin w (List.mem_cons_of_mem _ hw)) (by linarith) u hu' v hv' hxu hxv

private theorem ensure_canonical_sos1_cardinality_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {cardinality_id : id.ConstraintID}
    {claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim}
    (hok : sos1_promotion.ensure_canonical_sos1_cardinality ratScalar pvInst view
      cardinality_id claims = ok (.Ok ())) :
    ∃ c, (cardinality_id, c) ∈ inst.constraints.entries ∧
      c.equality = .LessThanOrEqualToZero ∧
      c.function.constant = -1 ∧
      (∀ p ∈ c.function.terms.entries, p.2 = 1) ∧
      (∀ s, s ∈ c.function.terms.entries.map Prod.fst ↔
        ∃ m cl, (m, cl) ∈ claims.entries ∧
          sos1_promotion.Sos1BigMSelectorClaim.selector_id cl m = ok s) := by
  unfold sos1_promotion.ensure_canonical_sos1_cardinality at hok
  have hrow := hvc.2.2.2.1 cardinality_id
  cases hlu : mapLookup cardinality_id inst.constraints.entries with
  | none =>
    rw [hlu] at hrow
    rcases hrow with hm | ⟨eq, hnl⟩
    · rw [hm, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
    · rw [hnl, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
  | some c =>
    rw [hlu] at hrow
    have hc_mem := (mapLookup_eq_some_iff inst.constraints.sorted cardinality_id c).mp hlu
    rw [hrow, bind_ok] at hok; dsimp only at hok
    unfold constraint.Constraint.impl.equality at hok
    rcases equality_ne_le_zero_spec c.equality with ⟨bne, hbne_eq, hbne_iff⟩
    rw [bind_ok, hbne_eq, bind_ok] at hok
    cases bne with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      have hce : c.equality = .LessThanOrEqualToZero := by
        by_contra h; exact Bool.false_ne_true (hbne_iff.mpr h)
      rw [if_neg (by decide)] at hok
      unfold constraint.Constraint.impl.function linear.Linear.constant_term at hok
      simp only [ratScalar_one, ratScalar_neg_ref, ratScalar_eq_ref, bind_ok] at hok
      by_cases hc1 : c.function.constant = -1
      · simp only [hc1, decide_true, ↓reduceIte] at hok
        rcases bind_eq_ok hok with ⟨expected, hexp, hok⟩
        unfold sos1_promotion.collect_expected_selectors collections.OrderedSet.new
          collections.OrderedMap.iter at hexp
        simp only [bind_ok] at hexp
        have hexp_mem := collect_expected_selectors_loop_spec claims.entries
          ⟨[], List.Pairwise.nil⟩ expected hexp
        unfold linear.Linear.impl.terms at hok; simp only [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
        cases b2 with
        | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
        | true =>
          unfold sos1_promotion.terms_match_unit_set at hb2
          rcases bind_eq_ok hb2 with ⟨len1, hlen1, hb2⟩
          rcases bind_eq_ok hb2 with ⟨len2, hlen2, hb2⟩
          unfold collections.OrderedMap.len at hlen1
          unfold collections.OrderedSet.len at hlen2
          split_ifs at hlen1 with hsz1
          · split_ifs at hlen2 with hsz2
            · have hl1_val : len1.val = c.function.terms.entries.length := by
                have := ok_eq_ok_iff.mp hlen1; rw [← this]; simp [UScalar.ofNat]
              have hl2_val : len2.val = expected.entries.length := by
                have := ok_eq_ok_iff.mp hlen2; rw [← this]; simp [UScalar.ofNat]
              by_cases hlen_ne : len1 ≠ len2
              · have hb : (len1 != len2) = true := bne_iff_ne.mpr hlen_ne
                rw [hb, if_pos rfl] at hb2; cases ok_eq_ok_iff.mp hb2
              · push Not at hlen_ne
                have hb : (len1 != len2) = false := bne_eq_false_iff_eq.mpr hlen_ne
                rw [hb, if_neg (by decide)] at hb2
                unfold collections.OrderedMap.iter at hb2
                simp only [ratScalar_one, bind_ok] at hb2
                have hterms := terms_match_unit_set_loop_spec c.function.terms.entries expected hb2
                have hlen_eq : (c.function.terms.entries.map Prod.fst).length = expected.entries.length := by
                  rw [List.length_map, ← hl1_val, hlen_ne, hl2_val]
                have hs_keys : (c.function.terms.entries.map Prod.fst).Pairwise (fun a b => a.val < b.val) :=
                  List.pairwise_map.mpr c.function.terms.sorted
                have hsub : ∀ s ∈ c.function.terms.entries.map Prod.fst, s ∈ expected.entries := by
                  intro s hs
                  rcases List.mem_map.mp hs with ⟨p, hp, rfl⟩
                  exact (hterms p hp).1
                have hiff := pairwise_nodup_subset_len_eq hs_keys expected.sorted hsub hlen_eq
                refine ⟨c, hc_mem, hce, hc1, fun p hp => (hterms p hp).2, fun s => ?_⟩
                rw [hiff s, hexp_mem s]; simp
            · exact absurd hlen2 (by simp)
          · exact absurd hlen1 (by simp)
      · simp only [hc1, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        cases ok_eq_ok_iff.mp hok

private theorem selector_obstacle_none_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {s : id.VariableID} {card : id.ConstraintID} {ul ll : Option id.ConstraintID}
    (hok : sos1_promotion.selector_obstacle ratScalar pvInst view s card ul ll = ok none) :
    mapLookup s inst.fixed_values.entries = none ∧
    mapLookup s inst.dependencies.entries = none ∧
    (∀ p ∈ inst.objective.terms.entries, p.1 ≠ s) ∧
    (∀ p ∈ inst.constraints.entries, p.1 ≠ card → ul ≠ some p.1 → ll ≠ some p.1 →
      ∀ q ∈ p.2.function.terms.entries, q.1 ≠ s) ∧
    (∀ p ∈ inst.indicator_constraints.entries,
      p.2.indicator_variable ≠ s ∧ ∀ q ∈ p.2.function.terms.entries, q.1 ≠ s) ∧
    (∀ p ∈ inst.one_hot_constraints.entries, s ∉ p.2.variables.entries) ∧
    (∀ p ∈ inst.sos1_constraints.entries, s ∉ p.2.variables.entries) := by
  unfold sos1_promotion.selector_obstacle at hok
  rw [hvc.2.1 s, bind_ok] at hok
  cases hfx : mapLookup s inst.fixed_values.entries with
  | some _ => rw [hfx] at hok; simp only [core.option.Option.is_some] at hok; cases ok_eq_ok_iff.mp hok
  | none =>
    rw [hfx] at hok; simp only [core.option.Option.is_some] at hok
    rw [if_neg (by decide)] at hok
    rcases hvc.2.2.1.1 s with ⟨bdep, hbdep⟩
    rw [hbdep, bind_ok] at hok
    cases bdep with
    | true => simp only [↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte] at hok
      have hdp : mapLookup s inst.dependencies.entries = none := by
        cases hlu : mapLookup s inst.dependencies.entries with
        | none => rfl
        | some d =>
          have ht := hvc.2.2.1.2 s (by simp [hlu])
          rw [hbdep] at ht; cases ok_eq_ok_iff.mp ht
      rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
      cases b2 with
      | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        have hiso := hvc.2.2.2.2.1 s card ul ll hb2
        exact ⟨rfl, hdp, hiso.1, hiso.2.1, hiso.2.2.1, hiso.2.2.2.1, hiso.2.2.2.2⟩

private theorem check_surviving_fresh_obstacles_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (card : id.ConstraintID)
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hok : sos1_promotion.check_surviving_fresh_obstacles_loop ratScalar pvInst l view card = ok (.Ok ())) :
    ∀ m s ul ll, (m, .Fresh s ul ll) ∈ l →
      sos1_promotion.selector_obstacle ratScalar pvInst view s card ul ll = ok none := by
  induction l with
  | nil => intro _ _ _ _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨m0, c0⟩
    unfold sos1_promotion.check_surviving_fresh_obstacles_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases c0 with
    | Reused =>
      intro m s ul ll hmem
      rcases List.mem_cons.mp hmem with heq | hmem'
      · cases (Prod.mk.inj heq).2
      · exact ih hok m s ul ll hmem'
    | Fresh s0 ul0 ll0 =>
      rcases bind_eq_ok hok with ⟨o1, ho1, hok⟩
      cases o1 with
      | some _ => dsimp only at hok; cases ok_eq_ok_iff.mp hok
      | none =>
        dsimp only at hok
        intro m s ul ll hmem
        rcases List.mem_cons.mp hmem with heq | hmem'
        · rcases Prod.mk.inj heq with ⟨_, hc⟩; cases hc; exact ho1
        · exact ih hok m s ul ll hmem'

/-- Complete semantic soundness predicate for a single validated `Sos1Candidate`. -/
theorem build_sos1_candidate_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst)
    {cardinality : id.ConstraintID}
    {claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim}
    {cand : sos1_promotion.Sos1Candidate ℚ}
    (hok : sos1_promotion.build_sos1_candidate ratScalar pvInst view cardinality claims = ok (.Ok cand)) :
    Sos1CandidateSound inst HostFeasible cardinality cand := by
  unfold sos1_promotion.build_sos1_candidate at hok
  rcases bind_eq_ok hok with ⟨be, _, hok⟩
  cases be with
  | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
  | false =>
    rw [if_neg (by decide)] at hok
    rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
    cases r1 with
    | Err _ =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
      cases ok_eq_ok_iff.mp hok
    | Ok tightened =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
      rcases prepare_sos1_link_bounds_spec pvInst view inst HostFeasible hrelax hclip hvc hr1 with
        ⟨hprep_inv, hprep_sel⟩
      rcases bind_eq_ok hok with ⟨r2, hr2, hok⟩
      cases r2 with
      | Err _ =>
        simp only [bind_ok, from_residual_err_eq] at hok
        cases ok_eq_ok_iff.mp hok
      | Ok trip =>
        rcases trip with ⟨members, fresh_sels, relaxed0⟩
        simp only [bind_ok, uncurry_apply_pair] at hok
        unfold sos1_promotion.validate_sos1_members collections.OrderedSet.new
          collections.OrderedMap.new collections.OrderedMap.iter at hr2
        simp only [ratScalar_zero, ratScalar_one, bind_ok] at hr2
        have hres_nodup : claims.entries.Pairwise (fun a b => a.1 ≠ b.1) :=
          claims.sorted.imp (fun h => by intro heq; rw [heq] at h; exact Nat.lt_irrefl _ h)
        have htm_fwd : ∀ m b, (m, b) ∈ tightened.entries →
            (∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧ Sos1MemberKind dv.kind ∧ dv.kind ≠ .Binary) →
            ∀ x, HostFeasible x → BoundHolds b (x m) := by
          intro m b hmb ⟨dv0, hdv0, hsp0, hne0⟩ x hx
          rcases hprep_inv (m, b) hmb with ⟨_, dv1, hdv1, _, hdisj⟩
          have hdv_eq : dv1 = dv0 := by
            have h1 := (mapLookup_eq_some_iff inst.decision_variables.sorted m dv1).mpr hdv1
            have h2 := (mapLookup_eq_some_iff inst.decision_variables.sorted m dv0).mpr hdv0
            rw [h1] at h2; exact Option.some.inj h2
          subst hdv_eq
          rcases hdisj with ⟨_, _, _, _, _, _, _, _, _, hholds⟩ | ⟨hbin, _⟩
          · exact hholds hsp0 x hx
          · exact absurd hbin hne0
        rcases validate_sos1_members_loop_spec pvInst view inst HostFeasible hrelax hvc claims
          tightened htm_fwd hprep_sel claims.entries hres_nodup (fun _ h => h)
          ⟨[], List.Pairwise.nil⟩ (fun _ _ h => by cases h) ⟨[], List.Pairwise.nil⟩
          ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) (fun _ h => by cases h)
          (fun _ h => by cases h) (fun _ h => by cases h) hr2 with
          ⟨hmem_iff, hfr_sub, hmem_inv, hfr_claim, _, hfr_from_res, hrel0_bwd⟩
        rcases bind_eq_ok hok with ⟨ins_c, hins_c, hok⟩
        rcases ins_c with ⟨b1, relaxed1⟩
        simp only [uncurry_apply_pair] at hok
        unfold collections.OrderedSet.insert at hins_c
        simp only [constraintID_raw_id, bind_ok] at hins_c
        have hrel1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins_c)).2
        have hrel1_mem : ∀ cid, cid ∈ relaxed1.entries ↔ cid = cardinality ∨ cid ∈ relaxed0.entries := by
          intro cid; rw [← hrel1_eq]; exact setInsertList_mem_iff relaxed0.sorted cardinality cid
        cases b1 with
        | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
        | true =>
          rw [if_pos rfl] at hok
          rcases bind_eq_ok hok with ⟨r3, hr3, hok⟩
          cases r3 with
          | Err _ =>
            simp only [bind_ok, from_residual_err_eq] at hok
            cases ok_eq_ok_iff.mp hok
          | Ok _ =>
            simp only [bind_ok] at hok
            rcases ensure_canonical_sos1_cardinality_spec pvInst view inst hvc hr3 with
              ⟨c_card, hcard_mem, hcard_eq, hcard_const, hcard_unit, hcard_keys⟩
            rcases bind_eq_ok hok with ⟨r4, hr4, hok⟩
            cases r4 with
            | Err _ =>
              simp only [bind_ok, from_residual_err_eq] at hok
              cases ok_eq_ok_iff.mp hok
            | Ok _ =>
              simp only [bind_ok] at hok
              unfold sos1_promotion.check_surviving_fresh_obstacles collections.OrderedMap.iter at hr4
              simp only [bind_ok] at hr4
              have hf_iso := check_surviving_fresh_obstacles_loop_spec pvInst view cardinality
                claims.entries hr4
              rcases bind_eq_ok hok with ⟨r5, hr5, hok⟩
              cases r5 with
              | Err _ => dsimp only at hok; cases ok_eq_ok_iff.mp hok
              | Ok sos1_c =>
                dsimp only at hok
                have hcand_eq := ok_eq_ok_iff.mp hok; injection hcand_eq with hcand_eq; subst hcand_eq
                have hsos1_ne : sos1_c.variables.entries ≠ [] := by
                  unfold sos1.Sos1Constraint.new collections.OrderedSet.is_empty at hr5
                  simp only [bind_ok] at hr5
                  cases hme : members.entries with
                  | nil => rw [hme] at hr5; simp at hr5
                  | cons _ _ =>
                    rw [hme] at hr5; simp only [List.isEmpty_cons, Bool.false_eq_true, ↓reduceIte] at hr5
                    have hs := ok_eq_ok_iff.mp hr5; injection hs with hs; subst hs; simp [hme]
                have hsos1_vars : sos1_c.variables = members := by
                  unfold sos1.Sos1Constraint.new collections.OrderedSet.is_empty at hr5
                  simp only [bind_ok] at hr5
                  cases hme : members.entries with
                  | nil => rw [hme] at hr5; simp at hr5
                  | cons _ _ =>
                    rw [hme] at hr5; simp only [List.isEmpty_cons, Bool.false_eq_true, ↓reduceIte] at hr5
                    have hs := ok_eq_ok_iff.mp hr5; injection hs with hs; subst hs; rfl
                -- Helper: selector_id of claims claim matches fresh_sels lookup
                have hsel_lookup : ∀ m cl, (m, cl) ∈ claims.entries →
                    ∃ s, sos1_promotion.Sos1BigMSelectorClaim.selector_id cl m = ok s ∧
                      (match mapLookup m fresh_sels.entries with
                       | some sf => sf = s
                       | none => m = s) := by
                  intro m cl hcl
                  cases cl with
                  | Reused =>
                    refine ⟨m, selector_id_reused m, ?_⟩
                    cases hlu : mapLookup m fresh_sels.entries with
                    | none => rfl
                    | some sf =>
                      exfalso
                      rcases hfr_claim (m, sf) ((mapLookup_eq_some_iff fresh_sels.sorted m sf).mp hlu) with
                        ⟨cl', ul', ll', hcl', hls', _, _⟩
                      have : cl' = .Reused := by
                        have h1 := (mapLookup_eq_some_iff claims.sorted m cl').mpr hcl'
                        have h2 := (mapLookup_eq_some_iff claims.sorted m .Reused).mpr hcl
                        rw [h1] at h2; exact Option.some.inj h2
                      subst this; unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls'
                      cases ok_eq_ok_iff.mp hls'
                  | Fresh s ul ll =>
                    have hmem_f := hfr_from_res m (.Fresh s ul ll) s ul ll hcl
                      (by unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector; rfl)
                    have hlu := (mapLookup_eq_some_iff fresh_sels.sorted m s).mpr hmem_f
                    exact ⟨s, selector_id_fresh s ul ll m, by simp [hlu]⟩
                -- Every selector in c_card is Binary and comes from a unique member
                have hcard_sel_unique : ∀ m1 cl1 m2 cl2 s,
                    (m1, cl1) ∈ claims.entries → (m2, cl2) ∈ claims.entries →
                    sos1_promotion.Sos1BigMSelectorClaim.selector_id cl1 m1 = ok s →
                    sos1_promotion.Sos1BigMSelectorClaim.selector_id cl2 m2 = ok s →
                    m1 = m2 := by
                  intro m1 cl1 m2 cl2 s hm1 hm2 hs1 hs2
                  have hls_f : ∀ s' ul' ll',
                      sos1_promotion.Sos1BigMSelectorClaim.linked_selector (.Fresh s' ul' ll') = ok (some (s', ul', ll')) :=
                    fun _ _ _ => rfl
                  cases cl1 <;> cases cl2 <;>
                    simp only [selector_id_reused, selector_id_fresh] at hs1 hs2
                  · exact (ok_eq_ok_iff.mp hs1).trans (ok_eq_ok_iff.mp hs2).symm
                  · exfalso
                    have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                    exact (hprep_sel m2 _ _ _ _ hm2 (hls_f _ _ _)).2.1 (List.mem_map.mpr ⟨(_, .Reused), hm1, rfl⟩)
                  · exfalso
                    have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                    exact (hprep_sel m1 _ _ _ _ hm1 (hls_f _ _ _)).2.1 (List.mem_map.mpr ⟨(_, .Reused), hm2, rfl⟩)
                  · have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                    exact ((hprep_sel m1 _ _ _ _ hm1 (hls_f _ _ _)).2.2.2 m2 _ _ _ hm2 (hls_f _ _ _)).symm
                refine ⟨hsos1_ne, (hrel1_mem cardinality).mpr (Or.inl rfl), ?_, ?_, ?_, ?_, ?_, ?_⟩
                · -- c_card contains every member's selector
                  refine ⟨c_card, hcard_mem, fun m hm => ?_⟩
                  rw [hsos1_vars] at hm
                  have hm_res : m ∈ claims.entries.map Prod.fst := by
                    rcases (hmem_iff m).mp hm with h0 | h1
                    · cases h0
                    · exact h1
                  rcases List.mem_map.mp hm_res with ⟨⟨m', cl⟩, hcl, hm_eq⟩
                  dsimp only at hm_eq; subst hm_eq
                  rcases hsel_lookup m' cl hcl with ⟨s, hs_eq, hmatch⟩
                  cases hlu : mapLookup m' fresh_sels.entries with
                  | none =>
                    rw [hlu] at hmatch; subst hmatch
                    exact (hcard_keys m').mpr ⟨m', cl, hcl, hs_eq⟩
                  | some sf =>
                    rw [hlu] at hmatch; subst hmatch
                    exact (hcard_keys sf).mpr ⟨m', cl, hcl, hs_eq⟩
                · -- members invariant
                  intro m hm; rw [hsos1_vars] at hm
                  rcases hmem_inv m hm with ⟨dv, hdv, hsp, hfx, hdp, hre, hfr⟩
                  exact ⟨dv, hdv, hsp, hfx, hdp, hre, fun s hs => (hfr s hs).1⟩
                · -- fresh_selectors isolation and properties
                  intro ⟨m, s⟩ hms
                  have hm_in : m ∈ members.entries := hfr_sub (m, s) hms
                  rcases hfr_claim (m, s) hms with ⟨cl, ul, ll, hclm, hls, hul_in, hll_in⟩
                  have ⟨_, hs_not_res, _, huniq⟩ := hprep_sel m cl s ul ll hclm hls
                  have hs_not_mem : s ∉ members.entries := fun hin => by
                    rcases (hmem_iff s).mp hin with h0 | h1
                    · cases h0
                    · exact hs_not_res h1
                  have hobs : sos1_promotion.selector_obstacle ratScalar pvInst view s cardinality ul ll = ok none := by
                    cases cl with
                    | Reused => unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls; cases ok_eq_ok_iff.mp hls
                    | Fresh s' ul' ll' =>
                      unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls
                      have heq := Option.some.inj (ok_eq_ok_iff.mp hls)
                      rcases Prod.mk.inj heq with ⟨rfl, hp2⟩; rcases Prod.mk.inj hp2 with ⟨rfl, rfl⟩
                      exact hf_iso m s' ul' ll' hclm
                  rcases selector_obstacle_none_spec pvInst view inst hvc hobs with
                    ⟨hs_fx, hs_dp, hs_obj, hs_cons, hs_ind, hs_oh, hs_sos⟩
                  rcases hmem_inv m hm_in with ⟨dv_m, hdv_m, hsp_m, _, _, _, hfr_m⟩
                  rcases hfr_m s ((mapLookup_eq_some_iff fresh_sels.sorted m s).mpr hms) with
                    ⟨hne_bin, dv_s, hdv_s, hbin_s, _, hcov⟩
                  refine ⟨by rw [hsos1_vars]; exact hm_in, by rw [hsos1_vars]; exact hs_not_mem, ?_,
                    ⟨dv_m, hdv_m, hne_bin, hsp_m, dv_s, hdv_s, hbin_s, hcov⟩,
                    hs_fx, hs_dp, hs_obj, ?_, hs_ind, hs_oh, hs_sos⟩
                  · intro ⟨m', s'⟩ hms' hs_eq
                    dsimp only at hs_eq; subst hs_eq
                    rcases hfr_claim (m', s') hms' with ⟨cl', ul', ll', hclm', hls', _, _⟩
                    exact huniq m' cl' ul' ll' hclm' hls'
                  · intro q hq hq_not_rel
                    have hne_c : q.1 ≠ cardinality := fun heq =>
                      hq_not_rel ((hrel1_mem q.1).mpr (Or.inl heq))
                    have hne_u : ul ≠ some q.1 := fun heq =>
                      hq_not_rel ((hrel1_mem q.1).mpr (Or.inr (hul_in q.1 heq)))
                    have hne_l : ll ≠ some q.1 := fun heq =>
                      hq_not_rel ((hrel1_mem q.1).mpr (Or.inr (hll_in q.1 heq)))
                    exact hs_cons q hq hne_c hne_u hne_l
                · -- tightened_bounds invariant
                  intro ⟨v, b⟩ hvb
                  rcases hprep_inv (v, b) hvb with ⟨hval, dv, hdv, hsub, hdisj⟩
                  refine ⟨hval, dv, hdv, hsub, ?_, ?_⟩
                  · intro x hx
                    rcases hdisj with ⟨cl, s, ul, ll, _, hclm, hls, _, _, hholds⟩ |
                                      ⟨_, m, cl, ul, ll, hclm, hls, hholds⟩
                    · have hms := hfr_from_res v cl s ul ll hclm hls
                      have hv_in := hfr_sub (v, s) hms
                      rcases hmem_inv v hv_in with ⟨dv0, hdv0, hsp0, _, _, _, _⟩
                      have : dv0 = dv := orderedMap_val_eq inst.decision_variables hdv0 hdv
                      subst this
                      exact hholds hsp0 x hx
                    · have hms := hfr_from_res m cl v ul ll hclm hls
                      have hm_in := hfr_sub (m, v) hms
                      rcases hmem_inv m hm_in with ⟨dv_m, hdv_m, hsp_m, _, _, _, hfr_m⟩
                      apply hholds (fun dv0 hdv0 => by
                        have : dv0 = dv_m := orderedMap_val_eq inst.decision_variables hdv0 hdv_m
                        subst this; exact hsp_m) x hx
                      rcases hfr_m v ((mapLookup_eq_some_iff fresh_sels.sorted m v).mpr hms) with
                        ⟨_, _, _, _, himp, _⟩
                      exact himp x hx
                  · rcases hdisj with ⟨cl, s, ul, ll, _, hclm, hls, _, _, _⟩ |
                                      ⟨hbin, m, cl, ul, ll, hclm, hls, _⟩
                    · have hms := hfr_from_res v cl s ul ll hclm hls
                      have hv_in := hfr_sub (v, s) hms
                      rcases hmem_inv v hv_in with ⟨dv0, hdv0, hsp0, _, _, _, hfr0⟩
                      have : dv0 = dv := orderedMap_val_eq inst.decision_variables hdv0 hdv
                      subst this
                      have hne_b := (hfr0 s ((mapLookup_eq_some_iff fresh_sels.sorted v s).mpr hms)).1
                      exact ⟨hsp0, fun hb => absurd hb hne_b⟩
                    · exact ⟨by simp [Sos1MemberKind, hbin], fun _ => ⟨m, hfr_from_res m cl v ul ll hclm hls⟩⟩
                · -- forward Sos1Holds
                  intro x hx
                  have hf := hrelax x hx
                  have hcard_h := hf.2.2.2.1 (cardinality, c_card) hcard_mem
                  simp only [ConstraintHolds, EqualityHolds, hcard_eq, evalLinear_eq, hcard_const] at hcard_h
                  rw [evalTerms_unit_eq_sum c_card.function.terms.entries x hcard_unit] at hcard_h
                  have hsum_le : ((c_card.function.terms.entries.map Prod.fst).map x).sum ≤ 1 := by
                    rw [List.map_map]; simpa [Function.comp_def] using (by linarith : (c_card.function.terms.entries.map (fun p => x p.1)).sum ≤ 1)
                  have hkeys_nd : (c_card.function.terms.entries.map Prod.fst).Nodup :=
                    List.pairwise_map.mpr (c_card.function.terms.sorted.imp
                      (fun {a b} h => by intro heq; rw [heq] at h; exact Nat.lt_irrefl _ h))
                  have hkeys_bin : ∀ s ∈ c_card.function.terms.entries.map Prod.fst, x s = 0 ∨ x s = 1 := by
                    intro s hs
                    rcases (hcard_keys s).mp hs with ⟨m, cl, hcl, hsel⟩
                    have hm_in : m ∈ members.entries :=
                      (hmem_iff m).mpr (Or.inr (List.mem_map.mpr ⟨(m, cl), hcl, rfl⟩))
                    rcases hsel_lookup m cl hcl with ⟨s', hs', hmatch⟩
                    have : s' = s := ok_eq_ok_iff.mp (hs'.symm.trans hsel)
                    subst this
                    rcases hmem_inv m hm_in with ⟨dv, hdv, _, _, _, hre, hfr⟩
                    cases hlu : mapLookup m fresh_sels.entries with
                    | none =>
                      rw [hlu] at hmatch; subst hmatch
                      have hd := hf.1 (m, dv) hdv
                      simp [DomainHolds, hre hlu] at hd; exact hd.1
                    | some sf =>
                      rw [hlu] at hmatch; subst hmatch
                      rcases hfr sf hlu with ⟨_, dv_s, hdv_s, hbin_s, _, _⟩
                      have hd := hf.1 (sf, dv_s) hdv_s
                      simp [DomainHolds, hbin_s] at hd; exact hd.1
                  have hamo_sel := at_most_one_of_sum_binary_le_one hkeys_nd x hkeys_bin hsum_le
                  simp only [Sos1Holds]
                  rw [hsos1_vars]
                  intro u hu v hv hxu hxv
                  have hu_res : u ∈ claims.entries.map Prod.fst := by
                    rcases (hmem_iff u).mp hu with h0 | h1
                    · cases h0
                    · exact h1
                  have hv_res : v ∈ claims.entries.map Prod.fst := by
                    rcases (hmem_iff v).mp hv with h0 | h1
                    · cases h0
                    · exact h1
                  rcases List.mem_map.mp hu_res with ⟨⟨u', clu⟩, hclu, hueq⟩; dsimp only at hueq; subst u'
                  rcases List.mem_map.mp hv_res with ⟨⟨v', clv⟩, hclv, hveq⟩; dsimp only at hveq; subst v'
                  rcases hsel_lookup u clu hclu with ⟨su, hsu_eq, hmu⟩
                  rcases hsel_lookup v clv hclv with ⟨sv, hsv_eq, hmv⟩
                  have hxsu : x su ≠ 0 := by
                    cases hlu : mapLookup u fresh_sels.entries with
                    | none => rw [hlu] at hmu; subst hmu; exact hxu
                    | some sf =>
                      rw [hlu] at hmu; subst hmu
                      rcases hmem_inv u hu with ⟨_, _, _, _, _, _, hfr⟩
                      rcases hfr sf hlu with ⟨_, _, _, _, himp, _⟩
                      rw [himp x hx hxu]; norm_num
                  have hxsv : x sv ≠ 0 := by
                    cases hlu : mapLookup v fresh_sels.entries with
                    | none => rw [hlu] at hmv; subst hmv; exact hxv
                    | some sf =>
                      rw [hlu] at hmv; subst hmv
                      rcases hmem_inv v hv with ⟨_, _, _, _, _, _, hfr⟩
                      rcases hfr sf hlu with ⟨_, _, _, _, himp, _⟩
                      rw [himp x hx hxv]; norm_num
                  have hsu_sv : su = sv := hamo_sel su ((hcard_keys su).mpr ⟨u, clu, hclu, hsu_eq⟩)
                    sv ((hcard_keys sv).mpr ⟨v, clv, hclv, hsv_eq⟩) hxsu hxsv
                  subst hsu_sv
                  exact hcard_sel_unique u clu v clv su hclu hclv hsu_eq hsv_eq
                · -- backward ConstraintHolds for all relaxed constraints
                  intro y hdom htigh hfr_y hsos_y cid hcid c hc_mem
                  rcases (hrel1_mem cid).mp hcid with rfl | hcid0
                  · -- cardinality constraint
                    have hc_eq : c = c_card := by
                      have h1 := (mapLookup_eq_some_iff inst.constraints.sorted cid c).mpr hc_mem
                      have h2 := (mapLookup_eq_some_iff inst.constraints.sorted cid c_card).mpr hcard_mem
                      rw [h1] at h2; exact Option.some.inj h2
                    subst c
                    simp only [ConstraintHolds, EqualityHolds, hcard_eq, evalLinear_eq, hcard_const]
                    rw [evalTerms_unit_eq_sum c_card.function.terms.entries y hcard_unit]
                    have hkeys_nd : (c_card.function.terms.entries.map Prod.fst).Nodup :=
                      List.pairwise_map.mpr (c_card.function.terms.sorted.imp
                        (fun {a b} h => by intro heq; rw [heq] at h; exact Nat.lt_irrefl _ h))
                    have hkeys_bin : ∀ s ∈ c_card.function.terms.entries.map Prod.fst, y s = 0 ∨ y s = 1 := by
                      intro s hs
                      rcases (hcard_keys s).mp hs with ⟨m, cl, hcl, hsel⟩
                      have hm_in : m ∈ members.entries :=
                        (hmem_iff m).mpr (Or.inr (List.mem_map.mpr ⟨(m, cl), hcl, rfl⟩))
                      rcases hsel_lookup m cl hcl with ⟨s', hs', hmatch⟩
                      have : s' = s := ok_eq_ok_iff.mp (hs'.symm.trans hsel)
                      subst this
                      rcases hmem_inv m hm_in with ⟨dv, hdv, _, _, _, hre, hfr⟩
                      cases hlu : mapLookup m fresh_sels.entries with
                      | none =>
                        rw [hlu] at hmatch; subst hmatch
                        have hd := hdom (m, dv) hdv
                        simp [DomainHolds, hre hlu] at hd; exact hd.1
                      | some sf =>
                        rw [hlu] at hmatch; subst hmatch
                        rcases hfr sf hlu with ⟨_, dv_s, hdv_s, hbin_s, _, _⟩
                        have hd := hdom (sf, dv_s) hdv_s
                        simp [DomainHolds, hbin_s] at hd; exact hd.1
                    have hamo_sel : ∀ s1 ∈ c_card.function.terms.entries.map Prod.fst,
                        ∀ s2 ∈ c_card.function.terms.entries.map Prod.fst,
                        y s1 ≠ 0 → y s2 ≠ 0 → s1 = s2 := by
                      intro s1 hs1 s2 hs2 hy1 hy2
                      rcases (hcard_keys s1).mp hs1 with ⟨m1, cl1, hcl1, hsel1⟩
                      rcases (hcard_keys s2).mp hs2 with ⟨m2, cl2, hcl2, hsel2⟩
                      have hm1_in : m1 ∈ members.entries :=
                        (hmem_iff m1).mpr (Or.inr (List.mem_map.mpr ⟨(m1, cl1), hcl1, rfl⟩))
                      have hm2_in : m2 ∈ members.entries :=
                        (hmem_iff m2).mpr (Or.inr (List.mem_map.mpr ⟨(m2, cl2), hcl2, rfl⟩))
                      have hym1 : y m1 ≠ 0 := by
                        rcases hsel_lookup m1 cl1 hcl1 with ⟨s1', hs1', hm1⟩
                        have : s1' = s1 := ok_eq_ok_iff.mp (hs1'.symm.trans hsel1)
                        subst this
                        cases hlu : mapLookup m1 fresh_sels.entries with
                        | none => rw [hlu] at hm1; subst hm1; exact hy1
                        | some sf =>
                          rw [hlu] at hm1; subst hm1
                          have hfy := hfr_y (m1, sf) ((mapLookup_eq_some_iff fresh_sels.sorted m1 sf).mp hlu)
                          intro h0; rw [h0] at hfy; simp at hfy; exact hy1 hfy
                      have hym2 : y m2 ≠ 0 := by
                        rcases hsel_lookup m2 cl2 hcl2 with ⟨s2', hs2', hm2⟩
                        have : s2' = s2 := ok_eq_ok_iff.mp (hs2'.symm.trans hsel2)
                        subst this
                        cases hlu : mapLookup m2 fresh_sels.entries with
                        | none => rw [hlu] at hm2; subst hm2; exact hy2
                        | some sf =>
                          rw [hlu] at hm2; subst hm2
                          have hfy := hfr_y (m2, sf) ((mapLookup_eq_some_iff fresh_sels.sorted m2 sf).mp hlu)
                          intro h0; rw [h0] at hfy; simp at hfy; exact hy2 hfy
                      simp only [Sos1Holds] at hsos_y
                      rw [hsos1_vars] at hsos_y
                      have hm12 := hsos_y m1 hm1_in m2 hm2_in hym1 hym2
                      subst hm12
                      have : cl1 = cl2 := by
                        have h1 := (mapLookup_eq_some_iff claims.sorted m1 cl1).mpr hcl1
                        have h2 := (mapLookup_eq_some_iff claims.sorted m1 cl2).mpr hcl2
                        rw [h1] at h2; exact Option.some.inj h2
                      subst this
                      rw [hsel1] at hsel2; exact ok_eq_ok_iff.mp hsel2
                    have hsum := sum_binary_le_one_of_at_most_one hkeys_nd y hkeys_bin hamo_sel
                    rw [List.map_map] at hsum
                    have hsum' : (c_card.function.terms.entries.map (fun p => y p.1)).sum ≤ 1 := by
                      simpa [Function.comp_def] using hsum
                    linarith
                  · exact hrel0_bwd cid hcid0 c hc_mem y hdom htigh hfr_y


end OmmxCore.Proofs
