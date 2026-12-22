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
# AI-Maintained Proofs for View-Generic SOS1 Big-M Promotion & Reification Planning

Proves exact rational soundness of:
1. `Bound.intersection`, `DecisionVariable.clip_bound_exact`,
2. Native SOS1 Big-M promotion (`plan_promote_sos1_big_m`) including link bound
   tightening, integer floor rounding, exact link sufficiency, canonical
   cardinality equivalence, selector isolation, and cross-candidate row
   conflict reconciliation,
3. Substitution-aware SOS1 reification (`reify_sos1_row`, `reify_sos1_requests`),
4. `plan_reify_sos1_view_sound` for any `V` satisfying `ViewConsistent`.
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-- Decision-variable kinds allowed as SOS1 Big-M promotion members:
`Continuous`, `Integer`, `Binary`, and `FiniteDomain` (excluding `SemiContinuous`
and `SemiInteger`). -/
def Sos1MemberKind : decision_variable.Kind → Prop
  | .SemiContinuous | .SemiInteger => False
  | .Continuous | .Integer | .Binary | .FiniteDomain => True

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

theorem plannedSos1_clone_eq (p : sos1_promotion.PlannedSos1BigM ℚ) :
    sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst p =
      ok p := by
  unfold sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone
  simp only [id.ConstraintID.Insts.CoreCloneClone.clone,
    id.Sos1ConstraintID.Insts.CoreCloneClone.clone, sos1Constraint_clone_eq_ok,
    collections.OrderedSet.Insts.CoreCloneClone.clone, orderedMap_clone_varid_eq,
    orderedMap_clone_bound_eq, bind_ok]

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

/-! ## Section 2: Native SOS1 Big-M promotion planner -/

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
def effBound (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (v : id.VariableID) (fallback : bound.Bound ℚ) : bound.Bound ℚ :=
  match mapLookup v tightened.entries with
  | some b => b
  | none => fallback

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

private theorem selector_id_fii (s : id.VariableID) (ul ll : Option id.ConstraintID) (m : id.VariableID) :
    sos1_promotion.Sos1BigMSelectorClaim.selector_id (.FreshIfIsolated s ul ll) m = ok s := by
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
    (resolved : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (htight_member_fwd : ∀ m b, (m, b) ∈ tightened.entries →
      (∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧ Sos1MemberKind dv.kind ∧ dv.kind ≠ .Binary) →
      ∀ x, HostFeasible x → BoundHolds b (x m))
    (hprep_sel : ∀ m claim s ul ll, (m, claim) ∈ resolved.entries →
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (s, ul, ll)) →
      m ≠ s ∧ s ∉ resolved.entries.map Prod.fst ∧
      (∀ dv_s, (s, dv_s) ∈ inst.decision_variables.entries → dv_s.kind = .Binary →
        (∀ l0, (effBound tightened s dv_s.bound).lower = some l0 → l0 ≤ 1) ∧
        (∀ u0, (effBound tightened s dv_s.bound).upper = some u0 → 0 ≤ u0)) ∧
      (∀ m' claim' ul' ll', (m', claim') ∈ resolved.entries →
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim' = ok (some (s, ul', ll')) →
        m' = m))
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hl_nodup : l.Pairwise (fun a b => a.1 ≠ b.1))
    (hsub : ∀ p ∈ l, p ∈ resolved.entries)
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
      (p.1, claim) ∈ resolved.entries ∧
      sos1_promotion.Sos1BigMSelectorClaim.linked_selector claim = ok (some (p.2, ul, ll)) ∧
      (∀ cid, ul = some cid → cid ∈ relaxed.entries) ∧
      (∀ cid, ll = some cid → cid ∈ relaxed.entries))
    (hok : sos1_promotion.validate_sos1_members_loop ratScalar pvInst l view tightened
      members fresh relaxed 0 1 = ok (.Ok (members_out, fresh_out, relaxed_out))) :
    (∀ m, m ∈ members_out.entries ↔ m ∈ members.entries ∨ m ∈ l.map Prod.fst) ∧
    (∀ p ∈ fresh_out.entries, p.1 ∈ members_out.entries) ∧
    (∀ m ∈ members_out.entries, ValidatedMemberInv inst HostFeasible tightened fresh_out m) ∧
    (∀ p ∈ fresh_out.entries, ∃ claim ul ll,
      (p.1, claim) ∈ resolved.entries ∧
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
    have hpmem : (member, claim) ∈ resolved.entries := hsub (member, claim) List.mem_cons_self
    have hrest_sub : ∀ q ∈ rest, q ∈ resolved.entries :=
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
                                (q.1, cl) ∈ resolved.entries ∧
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

private theorem resolve_fresh_if_isolated_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (card : id.ConstraintID)
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (acc out : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (hacc : ∀ m s ul ll, (m, .FreshIfIsolated s ul ll) ∈ acc.entries →
      sos1_promotion.selector_obstacle ratScalar pvInst view s card ul ll = ok none)
    (hok : sos1_promotion.resolve_fresh_if_isolated_loop ratScalar pvInst l view card acc = ok (.Ok out)) :
    ∀ m s ul ll, (m, .FreshIfIsolated s ul ll) ∈ out.entries →
      sos1_promotion.selector_obstacle ratScalar pvInst view s card ul ll = ok none := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.resolve_fresh_if_isolated_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp; subst hp; exact hacc
  | cons p rest ih =>
    rcases p with ⟨member, claim⟩
    unfold sos1_promotion.resolve_fresh_if_isolated_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨trip, htrip, hok1⟩
    rcases trip with ⟨it2, key, role⟩
    have hstep : it2 = rest ∧
        (∀ s ul ll, role = .FreshIfIsolated s ul ll →
          sos1_promotion.selector_obstacle ratScalar pvInst view s card ul ll = ok none) := by
      cases claim with
      | Reused =>
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨_, rfl⟩
        exact ⟨rfl, fun _ _ _ hc => by cases hc⟩
      | Fresh s ul ll =>
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨_, rfl⟩
        exact ⟨rfl, fun _ _ _ hc => by cases hc⟩
      | FreshIfIsolated s ul ll =>
        rcases bind_eq_ok htrip with ⟨o1, ho1, htrip⟩
        rcases bind_eq_ok htrip with ⟨pr, hpr, htrip⟩
        rcases pr with ⟨vi, sbmc⟩
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        cases o1 with
        | some _ =>
          simp only [core.option.Option.is_some, Option.isSome_some, ↓reduceIte] at hpr
          have hp := ok_eq_ok_iff.mp hpr; rcases Prod.mk.inj hp with ⟨_, rfl⟩
          exact ⟨rfl, fun _ _ _ hc => by cases hc⟩
        | none =>
          simp only [core.option.Option.is_some, Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at hpr
          have hp := ok_eq_ok_iff.mp hpr; rcases Prod.mk.inj hp with ⟨_, rfl⟩
          exact ⟨rfl, fun s' ul' ll' hc => by cases hc; exact ho1⟩
    rcases hstep with ⟨rfl, hrole_iso⟩
    rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
    rcases ins with ⟨o1, acc1⟩
    simp only [uncurry_apply_pair] at hok2
    unfold collections.OrderedMap.insert at hins
    simp only [variableID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    have hacc1_s : (mapInsertList key role acc.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
      have := acc1.sorted; rw [← hacc1_eq] at this; exact this
    cases o1 with
    | some _ => simp only [core.option.Option.is_some] at hok2; cases ok_eq_ok_iff.mp hok2
    | none =>
      simp only [core.option.Option.is_some] at hok2
      apply ih acc1 (fun m s ul ll hmem => ?_) hok2
      have hlu := (mapLookup_eq_some_iff acc1.sorted m (.FreshIfIsolated s ul ll)).mpr hmem
      rw [← hacc1_eq, mapLookup_mapInsertList acc.sorted key role hacc1_s] at hlu
      by_cases hmk : m = key
      · subst hmk; simp at hlu; exact hrole_iso s ul ll hlu
      · simp [hmk] at hlu
        exact hacc m s ul ll ((mapLookup_eq_some_iff acc.sorted m (.FreshIfIsolated s ul ll)).mp hlu)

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
    | FreshIfIsolated _ _ _ =>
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
def Sos1CandidateSound (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (cardinality : id.ConstraintID) (cand : sos1_promotion.Sos1Candidate ℚ) : Prop :=
  cand.sos1_constraint.variables.entries ≠ [] ∧
  cardinality ∈ cand.relaxed_constraint_ids.entries ∧
  (∃ c_card, (cardinality, c_card) ∈ inst.constraints.entries ∧
    (∀ m ∈ cand.sos1_constraint.variables.entries,
      match mapLookup m cand.fresh_selectors.entries with
      | some s => s ∈ c_card.function.terms.entries.map Prod.fst
      | none => m ∈ c_card.function.terms.entries.map Prod.fst)) ∧
  (∀ m ∈ cand.sos1_constraint.variables.entries,
    ∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧
      Sos1MemberKind dv.kind ∧
      mapLookup m inst.fixed_values.entries = none ∧
      mapLookup m inst.dependencies.entries = none ∧
      (mapLookup m cand.fresh_selectors.entries = none → dv.kind = .Binary) ∧
      (∀ s, mapLookup m cand.fresh_selectors.entries = some s → dv.kind ≠ .Binary)) ∧
  (∀ p ∈ cand.fresh_selectors.entries,
    p.1 ∈ cand.sos1_constraint.variables.entries ∧
    p.2 ∉ cand.sos1_constraint.variables.entries ∧
    (∀ q ∈ cand.fresh_selectors.entries, q.2 = p.2 → q.1 = p.1) ∧
    (∃ dv_m, (p.1, dv_m) ∈ inst.decision_variables.entries ∧ dv_m.kind ≠ .Binary ∧ Sos1MemberKind dv_m.kind ∧
      ∃ dv_s, (p.2, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary ∧
        (∀ v, BoundHolds (effBound cand.tightened_bounds p.1 dv_m.bound) v →
          BoundHolds (effBound cand.tightened_bounds p.2 dv_s.bound) (if v = 0 then 0 else 1))) ∧
    mapLookup p.2 inst.fixed_values.entries = none ∧
    mapLookup p.2 inst.dependencies.entries = none ∧
    (∀ q ∈ inst.objective.terms.entries, q.1 ≠ p.2) ∧
    (∀ q ∈ inst.constraints.entries, q.1 ∉ cand.relaxed_constraint_ids.entries →
      ∀ r ∈ q.2.function.terms.entries, r.1 ≠ p.2) ∧
    (∀ q ∈ inst.indicator_constraints.entries,
      q.2.indicator_variable ≠ p.2 ∧ ∀ r ∈ q.2.function.terms.entries, r.1 ≠ p.2) ∧
    (∀ q ∈ inst.one_hot_constraints.entries, p.2 ∉ q.2.variables.entries) ∧
    (∀ q ∈ inst.sos1_constraints.entries, p.2 ∉ q.2.variables.entries)) ∧
  (∀ p ∈ cand.tightened_bounds.entries,
    ValidBound p.2 ∧
    ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧
      (Sos1MemberKind dv.kind → ∀ v, BoundHolds p.2 v → BoundHolds dv.bound v) ∧
      (∀ x, HostFeasible x → BoundHolds p.2 (x p.1)) ∧
      (Sos1MemberKind dv.kind ∧ (dv.kind = .Binary → ∃ m, (m, p.1) ∈ cand.fresh_selectors.entries))) ∧
  (∀ x, HostFeasible x → Sos1Holds cand.sos1_constraint x) ∧
  (∀ y,
    (∀ p ∈ inst.decision_variables.entries,
      DomainHolds p.2 (y p.1)) →
    (∀ p ∈ cand.tightened_bounds.entries, BoundHolds p.2 (y p.1)) →
    (∀ p ∈ cand.fresh_selectors.entries, y p.2 = if y p.1 = 0 then 0 else 1) →
    Sos1Holds cand.sos1_constraint y →
    ∀ cid ∈ cand.relaxed_constraint_ids.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
      ConstraintHolds c y)

private theorem build_sos1_candidate_spec {V : Type}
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
  rcases bind_eq_ok hok with ⟨r0, hr0, hok⟩
  cases r0 with
  | Err _ =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
    cases ok_eq_ok_iff.mp hok
  | Ok resolved =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
    unfold sos1_promotion.resolve_fresh_if_isolated collections.OrderedMap.new
      collections.OrderedMap.iter at hr0
    simp only [bind_ok] at hr0
    have hfii_iso := resolve_fresh_if_isolated_loop_spec pvInst view cardinality
      claims.entries ⟨[], List.Pairwise.nil⟩ resolved (fun _ _ _ _ h => by cases h) hr0
    rcases bind_eq_ok hok with ⟨be, _, hok⟩
    cases be with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
      cases r1 with
      | Err _ =>
        simp only [bind_ok, from_residual_err_eq] at hok
        cases ok_eq_ok_iff.mp hok
      | Ok tightened =>
        simp only [bind_ok] at hok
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
          have hres_nodup : resolved.entries.Pairwise (fun a b => a.1 ≠ b.1) :=
            resolved.sorted.imp (fun h => by intro heq; rw [heq] at h; exact Nat.lt_irrefl _ h)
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
          rcases validate_sos1_members_loop_spec pvInst view inst HostFeasible hrelax hvc resolved
            tightened htm_fwd hprep_sel resolved.entries hres_nodup (fun _ h => h)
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
                  resolved.entries hr4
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
                  -- Helper: selector_id of resolved claim matches fresh_sels lookup
                  have hsel_lookup : ∀ m cl, (m, cl) ∈ resolved.entries →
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
                          have h1 := (mapLookup_eq_some_iff resolved.sorted m cl').mpr hcl'
                          have h2 := (mapLookup_eq_some_iff resolved.sorted m .Reused).mpr hcl
                          rw [h1] at h2; exact Option.some.inj h2
                        subst this; unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls'
                        cases ok_eq_ok_iff.mp hls'
                    | Fresh s ul ll =>
                      have hmem_f := hfr_from_res m (.Fresh s ul ll) s ul ll hcl
                        (by unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector; rfl)
                      have hlu := (mapLookup_eq_some_iff fresh_sels.sorted m s).mpr hmem_f
                      exact ⟨s, selector_id_fresh s ul ll m, by simp [hlu]⟩
                    | FreshIfIsolated s ul ll =>
                      have hmem_f := hfr_from_res m (.FreshIfIsolated s ul ll) s ul ll hcl
                        (by unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector; rfl)
                      have hlu := (mapLookup_eq_some_iff fresh_sels.sorted m s).mpr hmem_f
                      exact ⟨s, selector_id_fii s ul ll m, by simp [hlu]⟩
                  -- Every selector in c_card is Binary and comes from a unique member
                  have hcard_sel_unique : ∀ m1 cl1 m2 cl2 s,
                      (m1, cl1) ∈ resolved.entries → (m2, cl2) ∈ resolved.entries →
                      sos1_promotion.Sos1BigMSelectorClaim.selector_id cl1 m1 = ok s →
                      sos1_promotion.Sos1BigMSelectorClaim.selector_id cl2 m2 = ok s →
                      m1 = m2 := by
                    intro m1 cl1 m2 cl2 s hm1 hm2 hs1 hs2
                    have hls_f : ∀ s' ul' ll',
                        sos1_promotion.Sos1BigMSelectorClaim.linked_selector (.Fresh s' ul' ll') = ok (some (s', ul', ll')) :=
                      fun _ _ _ => rfl
                    have hls_fi : ∀ s' ul' ll',
                        sos1_promotion.Sos1BigMSelectorClaim.linked_selector (.FreshIfIsolated s' ul' ll') = ok (some (s', ul', ll')) :=
                      fun _ _ _ => rfl
                    cases cl1 <;> cases cl2 <;>
                      simp only [selector_id_reused, selector_id_fresh, selector_id_fii] at hs1 hs2
                    · exact (ok_eq_ok_iff.mp hs1).trans (ok_eq_ok_iff.mp hs2).symm
                    · exfalso
                      have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact (hprep_sel m2 _ _ _ _ hm2 (hls_f _ _ _)).2.1 (List.mem_map.mpr ⟨(_, .Reused), hm1, rfl⟩)
                    · exfalso
                      have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact (hprep_sel m2 _ _ _ _ hm2 (hls_fi _ _ _)).2.1 (List.mem_map.mpr ⟨(_, .Reused), hm1, rfl⟩)
                    · exfalso
                      have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact (hprep_sel m1 _ _ _ _ hm1 (hls_f _ _ _)).2.1 (List.mem_map.mpr ⟨(_, .Reused), hm2, rfl⟩)
                    · have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact ((hprep_sel m1 _ _ _ _ hm1 (hls_f _ _ _)).2.2.2 m2 _ _ _ hm2 (hls_f _ _ _)).symm
                    · have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact ((hprep_sel m1 _ _ _ _ hm1 (hls_f _ _ _)).2.2.2 m2 _ _ _ hm2 (hls_fi _ _ _)).symm
                    · exfalso
                      have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact (hprep_sel m1 _ _ _ _ hm1 (hls_fi _ _ _)).2.1 (List.mem_map.mpr ⟨(_, .Reused), hm2, rfl⟩)
                    · have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact ((hprep_sel m1 _ _ _ _ hm1 (hls_fi _ _ _)).2.2.2 m2 _ _ _ hm2 (hls_f _ _ _)).symm
                    · have h1 := ok_eq_ok_iff.mp hs1; have h2 := ok_eq_ok_iff.mp hs2; subst h1; subst h2
                      exact ((hprep_sel m1 _ _ _ _ hm1 (hls_fi _ _ _)).2.2.2 m2 _ _ _ hm2 (hls_fi _ _ _)).symm
                  refine ⟨hsos1_ne, (hrel1_mem cardinality).mpr (Or.inl rfl), ?_, ?_, ?_, ?_, ?_, ?_⟩
                  · -- c_card contains every member's selector
                    refine ⟨c_card, hcard_mem, fun m hm => ?_⟩
                    rw [hsos1_vars] at hm
                    have hm_res : m ∈ resolved.entries.map Prod.fst := by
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
                      | FreshIfIsolated s' ul' ll' =>
                        unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls
                        have heq := Option.some.inj (ok_eq_ok_iff.mp hls)
                        rcases Prod.mk.inj heq with ⟨rfl, hp2⟩; rcases Prod.mk.inj hp2 with ⟨rfl, rfl⟩
                        exact hfii_iso m s' ul' ll' hclm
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
                    have hu_res : u ∈ resolved.entries.map Prod.fst := by
                      rcases (hmem_iff u).mp hu with h0 | h1
                      · cases h0
                      · exact h1
                    have hv_res : v ∈ resolved.entries.map Prod.fst := by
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
                          have h1 := (mapLookup_eq_some_iff resolved.sorted m1 cl1).mpr hcl1
                          have h2 := (mapLookup_eq_some_iff resolved.sorted m1 cl2).mpr hcl2
                          rw [h1] at h2; exact Option.some.inj h2
                        subst this
                        rw [hsel1] at hsel2; exact ok_eq_ok_iff.mp hsel2
                      have hsum := sum_binary_le_one_of_at_most_one hkeys_nd y hkeys_bin hamo_sel
                      rw [List.map_map] at hsum
                      have hsum' : (c_card.function.terms.entries.map (fun p => y p.1)).sum ≤ 1 := by
                        simpa [Function.comp_def] using hsum
                      linarith
                    · exact hrel0_bwd cid hcid0 c hc_mem y hdom htigh hfr_y

/-- Helper: if two candidates have disjoint `relaxed_constraint_ids` and both satisfy
`Sos1CandidateSound`, then no fresh selector of the first appears in the second's
`fresh_selectors`, `tightened_bounds`, or `sos1_constraint.variables`. -/
theorem fresh_selector_disjoint_of_disjoint_relaxed
    {inst : instance.Instance ℚ} {HostFeasible : Assignment → Prop} {c1 c2 : id.ConstraintID}
    {cand1 cand2 : sos1_promotion.Sos1Candidate ℚ}
    (hs1 : Sos1CandidateSound inst HostFeasible c1 cand1)
    (hs2 : Sos1CandidateSound inst HostFeasible c2 cand2)
    (hdisj : ∀ r, r ∈ cand1.relaxed_constraint_ids.entries → r ∉ cand2.relaxed_constraint_ids.entries)
    {m1 s : id.VariableID} (hms1 : (m1, s) ∈ cand1.fresh_selectors.entries) :
    (∀ m2, (m2, s) ∉ cand2.fresh_selectors.entries) ∧
    (∀ b, (s, b) ∉ cand2.tightened_bounds.entries) ∧
    s ∉ cand2.sos1_constraint.variables.entries := by
  have hf1 := hs1.2.2.2.2.1 (m1, s) hms1
  rcases hf1.2.2.2.1 with ⟨_, _, _, _, dv_s, hdv_s, hbin_s, _⟩
  have hcons_out := hf1.2.2.2.2.2.2.2.1
  rcases hs2.2.2.1 with ⟨cc2, hcc2_mem, hcc2_terms⟩
  have hc2_not_rel1 : c2 ∉ cand1.relaxed_constraint_ids.entries :=
    fun h => hdisj c2 h hs2.2.1
  have hs_not_cc2 : s ∉ cc2.function.terms.entries.map Prod.fst := by
    intro hmem
    rcases List.mem_map.mp hmem with ⟨q, hq, hqs⟩
    exact hcons_out (c2, cc2) hcc2_mem hc2_not_rel1 q hq hqs
  have hno_fr2 : ∀ m2, (m2, s) ∉ cand2.fresh_selectors.entries := by
    intro m2 hm2
    have hm2_mem := (hs2.2.2.2.2.1 (m2, s) hm2).1
    have hlu := (mapLookup_eq_some_iff cand2.fresh_selectors.sorted m2 s).mpr hm2
    have hterm := hcc2_terms m2 hm2_mem
    rw [hlu] at hterm
    exact hs_not_cc2 hterm
  have hno_tb2 : ∀ b, (s, b) ∉ cand2.tightened_bounds.entries := by
    intro b hsb
    rcases hs2.2.2.2.2.2.1 (s, b) hsb with ⟨_, dv, hdv, _, _, _, hbin_fr⟩
    have hdv_eq : dv = dv_s := orderedMap_val_eq inst.decision_variables hdv hdv_s
    subst hdv_eq
    rcases hbin_fr hbin_s with ⟨m2, hm2⟩
    exact hno_fr2 m2 hm2
  have hno_var2 : s ∉ cand2.sos1_constraint.variables.entries := by
    intro hs_mem
    rcases hs2.2.2.2.1 s hs_mem with ⟨dv, hdv, _, _, _, _, hfr2⟩
    have hdv_eq : dv = dv_s := orderedMap_val_eq inst.decision_variables hdv hdv_s
    subst hdv_eq
    have hlu_none : mapLookup s cand2.fresh_selectors.entries = none := by
      cases hlu : mapLookup s cand2.fresh_selectors.entries with
      | none => rfl
      | some s' =>
        exfalso; exact hfr2 s' hlu hbin_s
    have hterm := hcc2_terms s hs_mem
    rw [hlu_none] at hterm
    exact hs_not_cc2 hterm
  exact ⟨hno_fr2, hno_tb2, hno_var2⟩

private theorem check_sos1_candidates_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst)
    (l : List (id.ConstraintID × collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (acc out : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hacc : ∀ cid cand, (cid, .Ok cand) ∈ acc.entries → Sos1CandidateSound inst HostFeasible cid cand)
    (hok : sos1_promotion.check_sos1_candidates_loop ratScalar pvInst l view acc = ok out) :
    ∀ cid cand, (cid, .Ok cand) ∈ out.entries → Sos1CandidateSound inst HostFeasible cid cand := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp; exact hacc
  | cons p rest ih =>
    rcases p with ⟨card, claims⟩
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨res, hres, hok⟩
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    apply ih acc1 (fun cid cand hmem => ?_) hok
    rw [← hacc1_eq] at hmem
    rcases (mapInsertList_mem_iff acc.sorted card res (cid, .Ok cand)).mp hmem with heq | ⟨hprev, _⟩
    · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
      exact build_sos1_candidate_spec pvInst view inst HostFeasible hrelax hclip hvc hres
    · exact hacc cid cand hprev

private theorem mapRemoveList_fst_eq_mapLookup {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) :
    (mapRemoveList k l).1 = mapLookup k l := by
  cases h1 : (mapRemoveList k l).1 with
  | some v =>
    exact ((mapLookup_eq_some_iff hs k v).mpr ((mapRemoveList_fst_iff hs k v).mp h1)).symm
  | none =>
    cases h2 : mapLookup k l with
    | none => rfl
    | some v =>
      have := (mapRemoveList_fst_iff hs k v).mpr ((mapLookup_eq_some_iff hs k v).mp h2)
      rw [h1] at this; cases this

private theorem mapLookup_mapRemoveList_ne {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k k' : Std.U64)
    (hs' : (mapRemoveList k l).2.Pairwise (fun a b => a.1.val < b.1.val))
    (hne : k' ≠ k) :
    mapLookup k' (mapRemoveList k l).2 = mapLookup k' l := by
  cases h1 : mapLookup k' (mapRemoveList k l).2 with
  | some v =>
    have hm := ((mapRemoveList_mem_iff hs k (k', v)).mp ((mapLookup_eq_some_iff hs' k' v).mp h1)).1
    exact ((mapLookup_eq_some_iff hs k' v).mpr hm).symm
  | none =>
    cases h2 : mapLookup k' l with
    | none => rfl
    | some v =>
      have hm := (mapRemoveList_mem_iff hs k (k', v)).mpr ⟨(mapLookup_eq_some_iff hs k' v).mp h2, hne⟩
      have := (mapLookup_eq_some_iff hs' k' v).mpr hm
      rw [h1] at this; cases this

private theorem orderedSet_clone_eq {K : Type} (cK : core.clone.Clone K)
    (s : collections.OrderedSet K) :
    collections.OrderedSet.Insts.CoreCloneClone.clone cK s = ok s := rfl

private theorem record_row_claimants_for_set_loop_spec
    (l : List id.ConstraintID) (card : id.ConstraintID)
    (acc out : collections.OrderedMap id.ConstraintID (alloc.vec.Vec id.ConstraintID))
    (hok : sos1_promotion.record_row_claimants_for_set_loop l card acc = ok out) :
    (∀ r v0 c, (r, v0) ∈ acc.entries → c ∈ v0.val →
      ∃ v, (r, v) ∈ out.entries ∧ c ∈ v.val) ∧
    (∀ r ∈ l, ∃ v, (r, v) ∈ out.entries ∧ card ∈ v.val) := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.record_row_claimants_for_set_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    exact ⟨fun r v0 c h1 h2 => ⟨v0, h1, h2⟩, fun _ h => by cases h⟩
  | cons row_id rest ih =>
    unfold sos1_promotion.record_row_claimants_for_set_loop collections.SetIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rem, hrem, hok⟩
    rcases rem with ⟨o1, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.remove at hrem
    simp only [constraintID_raw_id, bind_ok] at hrem
    have hrem_p := Prod.mk.inj (ok_eq_ok_iff.mp hrem)
    have ho1_eq : o1 = (mapRemoveList row_id acc.entries).1 := hrem_p.1.symm
    have hacc1_eq : acc1.entries = (mapRemoveList row_id acc.entries).2 :=
      congrArg (·.entries) hrem_p.2.symm
    rcases bind_eq_ok hok with ⟨list0, hlist0, hok⟩
    rcases bind_eq_ok hok with ⟨list1, hlist1, hok⟩
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨_, acc2⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc2_eq : acc2.entries = (mapInsertList row_id list1 acc1.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
    have hlist1_val : list1.val = list0.val ++ [card] := vec_push_eq_ok hlist1
    have hstep_old : ∀ r v0 c, (r, v0) ∈ acc.entries → c ∈ v0.val →
        ∃ v, (r, v) ∈ acc2.entries ∧ c ∈ v.val := by
      intro r v0 c hr hc
      by_cases heq : r = row_id
      · subst heq
        have hlu := (mapLookup_eq_some_iff acc.sorted r v0).mpr hr
        have hfst : (mapRemoveList r acc.entries).1 = some v0 := by
          rw [mapRemoveList_fst_eq_mapLookup acc.sorted r, hlu]
        rw [hfst] at ho1_eq; subst ho1_eq
        have hlist0_eq : list0 = v0 := (ok_eq_ok_iff.mp hlist0).symm
        subst hlist0_eq
        refine ⟨list1, ?_, by rw [hlist1_val]; exact List.mem_append_left _ hc⟩
        rw [hacc2_eq]; exact (mapInsertList_mem_iff acc1.sorted r list1 (r, list1)).mpr (Or.inl rfl)
      · refine ⟨v0, ?_, hc⟩
        rw [hacc2_eq]
        refine (mapInsertList_mem_iff acc1.sorted row_id list1 (r, v0)).mpr (Or.inr ⟨?_, heq⟩)
        rw [hacc1_eq]; exact (mapRemoveList_mem_iff acc.sorted row_id (r, v0)).mpr ⟨hr, heq⟩
    have hstep_new : ∃ v, (row_id, v) ∈ acc2.entries ∧ card ∈ v.val := by
      refine ⟨list1, ?_, by rw [hlist1_val]; exact List.mem_append_right _ List.mem_cons_self⟩
      rw [hacc2_eq]; exact (mapInsertList_mem_iff acc1.sorted row_id list1 (row_id, list1)).mpr (Or.inl rfl)
    rcases ih acc2 hok with ⟨hrec_old, hrec_new⟩
    refine ⟨fun r v0 c hr hc => ?_, fun r hr => ?_⟩
    · rcases hstep_old r v0 c hr hc with ⟨v1, hv1, hc1⟩
      exact hrec_old r v1 c hv1 hc1
    · rcases List.mem_cons.mp hr with rfl | hr'
      · rcases hstep_new with ⟨v1, hv1, hc1⟩
        exact hrec_old r v1 card hv1 hc1
      · exact hrec_new r hr'

private theorem collect_row_claimants_loop_spec
    (l : List (id.ConstraintID × core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (acc out : collections.OrderedMap id.ConstraintID (alloc.vec.Vec id.ConstraintID))
    (hok : sos1_promotion.collect_row_claimants_loop l acc = ok out) :
    (∀ r v0 c, (r, v0) ∈ acc.entries → c ∈ v0.val →
      ∃ v, (r, v) ∈ out.entries ∧ c ∈ v.val) ∧
    (∀ card cand r, (card, .Ok cand) ∈ l → r ∈ cand.relaxed_constraint_ids.entries →
      ∃ v, (r, v) ∈ out.entries ∧ card ∈ v.val) := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.collect_row_claimants_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    exact ⟨fun r v0 c h1 h2 => ⟨v0, h1, h2⟩, fun _ _ _ h => by cases h⟩
  | cons p rest ih =>
    rcases p with ⟨card, res⟩
    unfold sos1_promotion.collect_row_claimants_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases res with
    | Err _ =>
      dsimp only at hok
      rcases ih acc hok with ⟨hold, hnew⟩
      exact ⟨hold, fun c cd r hm hr => by
        rcases List.mem_cons.mp hm with heq | hm'
        · cases (Prod.mk.inj heq).2
        · exact hnew c cd r hm' hr⟩
    | Ok cand =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨acc1, hacc1, hok⟩
      unfold sos1_promotion.record_row_claimants_for_set collections.OrderedSet.iter at hacc1
      simp only [bind_ok] at hacc1
      rcases record_row_claimants_for_set_loop_spec cand.relaxed_constraint_ids.entries card acc acc1 hacc1 with
        ⟨hstep_old, hstep_new⟩
      rcases ih acc1 hok with ⟨hrec_old, hrec_new⟩
      refine ⟨fun r v0 c hv0 hc => ?_, fun c cd r hm hr => ?_⟩
      · rcases hstep_old r v0 c hv0 hc with ⟨v1, hv1, hc1⟩
        exact hrec_old r v1 c hv1 hc1
      · rcases List.mem_cons.mp hm with heq | hm'
        · rcases Prod.mk.inj heq with ⟨rfl, hcd⟩; cases hcd
          rcases hstep_new r hr with ⟨v1, hv1, hc1⟩
          exact hrec_old r v1 c hv1 hc1
        · exact hrec_new c cd r hm' hr

private theorem insert_conflict_rows_loop_spec
    (claimant_list : Slice id.ConstraintID) (row_id : id.ConstraintID)
    (acc out : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.ConstraintID))
    (i : Usize) (_ : i.val ≤ claimant_list.val.length)
    (hok : sos1_promotion.insert_conflict_rows_loop claimant_list row_id acc i = ok out) :
    (∀ c, mapLookup c acc.entries ≠ none → mapLookup c out.entries ≠ none) ∧
    (∀ j (hj : j < claimant_list.val.length), i.val ≤ j →
      mapLookup claimant_list.val[j] out.entries ≠ none) := by
  unfold sos1_promotion.insert_conflict_rows_loop at hok
  by_cases hlt : i.val < claimant_list.val.length
  · have hlt_u : i < Slice.len claimant_list := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u] at hok
    rcases bind_eq_ok hok with ⟨card, hcard, hok⟩
    have hcard_eq : card = claimant_list.val[i.val] := by
      rw [slice_index_eq_ok claimant_list i hlt] at hcard
      exact (ok_eq_ok_iff.mp hcard).symm
    rcases bind_eq_ok hok with ⟨rem, hrem, hok⟩
    rcases rem with ⟨o, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.remove at hrem
    simp only [constraintID_raw_id, bind_ok] at hrem
    have hacc1_eq : acc1.entries = (mapRemoveList card acc.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hrem)).2.symm
    rcases bind_eq_ok hok with ⟨set0, _, hok⟩
    rcases bind_eq_ok hok with ⟨ins_s, _, hok⟩
    rcases ins_s with ⟨_, set1⟩
    simp only [uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨ins_m, hins_m, hok⟩
    rcases ins_m with ⟨_, acc2⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins_m
    simp only [constraintID_raw_id, bind_ok] at hins_m
    have hacc2_eq : acc2.entries = (mapInsertList card set1 acc1.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins_m)).2.symm
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    have hstep_old : ∀ c, mapLookup c acc.entries ≠ none → mapLookup c acc2.entries ≠ none := by
      intro c hc
      by_cases heq : c = card
      · subst heq
        have hmem : (c, set1) ∈ acc2.entries := by
          rw [hacc2_eq]; exact (mapInsertList_mem_iff acc1.sorted c set1 (c, set1)).mpr (Or.inl rfl)
        rw [(mapLookup_eq_some_iff acc2.sorted c set1).mpr hmem]; simp
      · cases hlu : mapLookup c acc.entries with
        | none => exact absurd hlu hc
        | some s0 =>
          have hmem0 := (mapLookup_eq_some_iff acc.sorted c s0).mp hlu
          have hmem2 : (c, s0) ∈ acc2.entries := by
            rw [hacc2_eq]
            refine (mapInsertList_mem_iff acc1.sorted card set1 (c, s0)).mpr (Or.inr ⟨?_, heq⟩)
            rw [hacc1_eq]; exact (mapRemoveList_mem_iff acc.sorted card (c, s0)).mpr ⟨hmem0, heq⟩
          rw [(mapLookup_eq_some_iff acc2.sorted c s0).mpr hmem2]; simp
    have hstep_cur : mapLookup card acc2.entries ≠ none := by
      have hmem : (card, set1) ∈ acc2.entries := by
        rw [hacc2_eq]; exact (mapInsertList_mem_iff acc1.sorted card set1 (card, set1)).mpr (Or.inl rfl)
      rw [(mapLookup_eq_some_iff acc2.sorted card set1).mpr hmem]; simp
    rcases insert_conflict_rows_loop_spec claimant_list row_id acc2 out i1 (by omega) hok with
      ⟨hrec_old, hrec_new⟩
    refine ⟨fun c hc => hrec_old c (hstep_old c hc), fun j hj hij => ?_⟩
    by_cases hji : j = i.val
    · subst hji; have h := hrec_old card hstep_cur; rw [hcard_eq] at h; exact h
    · exact hrec_new j hj (by omega)
  · have hnot : ¬ (i < Slice.len claimant_list) := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    exact ⟨fun _ h => h, fun j hj hij => by omega⟩
termination_by claimant_list.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

private theorem find_sos1_row_conflicts_loop_spec
    (l : List (id.ConstraintID × alloc.vec.Vec id.ConstraintID))
    (acc out : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.ConstraintID))
    (hok : sos1_promotion.find_sos1_row_conflicts_loop l acc = ok out) :
    (∀ c, mapLookup c acc.entries ≠ none → mapLookup c out.entries ≠ none) ∧
    (∀ r v, (r, v) ∈ l → 1 < v.val.length → ∀ c ∈ v.val, mapLookup c out.entries ≠ none) := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.find_sos1_row_conflicts_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    exact ⟨fun _ h => h, fun _ _ h => by cases h⟩
  | cons p rest ih =>
    rcases p with ⟨row_id, list⟩
    unfold sos1_promotion.find_sos1_row_conflicts_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    by_cases hgt : 1 < list.val.length
    · have hgt_u : alloc.vec.Vec.len list > 1#usize := by
        simpa [GT.gt, UScalar.lt_equiv, alloc.vec.Vec.len] using hgt
      rw [if_pos hgt_u] at hok
      rcases bind_eq_ok hok with ⟨acc1, hacc1, hok⟩
      unfold sos1_promotion.insert_conflict_rows at hacc1
      rcases insert_conflict_rows_loop_spec (alloc.vec.Vec.deref list) row_id acc acc1 0#usize
        (Nat.zero_le _) hacc1 with ⟨hstep_old, hstep_new⟩
      rcases ih acc1 hok with ⟨hrec_old, hrec_new⟩
      refine ⟨fun c hc => hrec_old c (hstep_old c hc), fun r v hm hlen c hc => ?_⟩
      rcases List.mem_cons.mp hm with heq | hm'
      · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
        rcases List.getElem_of_mem hc with ⟨j, hj, rfl⟩
        have hj' : j < (alloc.vec.Vec.deref v).val.length := by simpa [alloc.vec.Vec.deref] using hj
        simpa [alloc.vec.Vec.deref] using hrec_old _ (hstep_new j hj' (Nat.zero_le _))
      · exact hrec_new r v hm' hlen c hc
    · have hnot : ¬ (alloc.vec.Vec.len list > 1#usize) := by
        simpa [GT.gt, UScalar.lt_equiv, alloc.vec.Vec.len] using hgt
      rw [if_neg hnot] at hok
      rcases ih acc hok with ⟨hrec_old, hrec_new⟩
      refine ⟨hrec_old, fun r v hm hlen c hc => ?_⟩
      rcases List.mem_cons.mp hm with heq | hm'
      · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩; omega
      · exact hrec_new r v hm' hlen c hc

private theorem find_sos1_row_conflicts_spec
    {initial : collections.OrderedMap id.ConstraintID (core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ))}
    {conflicts : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.ConstraintID)}
    (hok : sos1_promotion.find_sos1_row_conflicts initial = ok conflicts)
    {c1 c2 : id.ConstraintID} {cand1 cand2 : sos1_promotion.Sos1Candidate ℚ}
    (h1 : (c1, .Ok cand1) ∈ initial.entries) (h2 : (c2, .Ok cand2) ∈ initial.entries)
    (hne : c1 ≠ c2) {r : id.ConstraintID}
    (hr1 : r ∈ cand1.relaxed_constraint_ids.entries)
    (hr2 : r ∈ cand2.relaxed_constraint_ids.entries) :
    mapLookup c1 conflicts.entries ≠ none ∧ mapLookup c2 conflicts.entries ≠ none := by
  unfold sos1_promotion.find_sos1_row_conflicts sos1_promotion.collect_row_claimants
    collections.OrderedMap.new collections.OrderedMap.iter at hok
  simp only [bind_ok] at hok
  rcases bind_eq_ok hok with ⟨claimants, hcl, hok⟩
  have hcl_s := (collect_row_claimants_loop_spec initial.entries ⟨[], List.Pairwise.nil⟩ claimants hcl).2
  rcases hcl_s c1 cand1 r h1 hr1 with ⟨v1, hv1, hc1⟩
  rcases hcl_s c2 cand2 r h2 hr2 with ⟨v2, hv2, hc2⟩
  have hv_eq : v1 = v2 := orderedMap_val_eq claimants hv1 hv2
  subst hv_eq
  have hlen : 1 < v1.val.length := by
    cases hl : v1.val with
    | nil => rw [hl] at hc1; cases hc1
    | cons a tl =>
      cases tl with
      | nil =>
        rw [hl] at hc1 hc2
        simp only [List.mem_singleton] at hc1 hc2
        exact absurd (hc1.trans hc2.symm) hne
      | cons b _ => simp
  have hconf := (find_sos1_row_conflicts_loop_spec claimants.entries ⟨[], List.Pairwise.nil⟩
    conflicts hok).2 r v1 hv1 hlen
  exact ⟨hconf c1 hc1, hconf c2 hc2⟩

private theorem clone_sos1_candidate_rat (cand : sos1_promotion.Sos1Candidate ℚ) :
    sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone ratClone cand = ok cand := by
  unfold sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone
    sos1.Sos1Constraint.Insts.CoreCloneClone.clone
  rw [orderedMap_clone_eq_ok _ _ (fun b => bound_clone_rat_eq b)]
  simp only [orderedMap_clone_varid_eq, orderedSet_clone_eq, bind_ok]

private theorem apply_sos1_conflicts_loop_spec
    (l : List (id.ConstraintID × core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (conflicts : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.ConstraintID))
    (acc out : collections.OrderedMap id.ConstraintID (core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (cnt out_cnt : Usize)
    (hacc_p : ∀ c cand, (c, .Ok cand) ∈ acc.entries → mapLookup c conflicts.entries = none)
    (P : id.ConstraintID → sos1_promotion.Sos1Candidate ℚ → Prop)
    (hP_acc : ∀ c cand, (c, .Ok cand) ∈ acc.entries → P c cand)
    (hP_l : ∀ c cand, (c, .Ok cand) ∈ l → P c cand)
    (hok : sos1_promotion.apply_sos1_conflicts_loop ratClone l conflicts acc cnt = ok (out, out_cnt)) :
    ∀ c cand, (c, .Ok cand) ∈ out.entries → P c cand ∧ mapLookup c conflicts.entries = none := by
  induction l generalizing acc cnt with
  | nil =>
    unfold sos1_promotion.apply_sos1_conflicts_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).1; subst hp
    exact fun c cand h => ⟨hP_acc c cand h, hacc_p c cand h⟩
  | cons p rest ih =>
    rcases p with ⟨card, res⟩
    unfold sos1_promotion.apply_sos1_conflicts_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨o1, ho1, hok⟩
    rcases bind_eq_ok hok with ⟨trip, htrip, hok1⟩
    rcases trip with ⟨cnt1, it2, next_res⟩
    have ho1_eq : o1 = mapLookup card conflicts.entries := by
      unfold sos1_promotion.lookup_conflict_rows collections.OrderedMap.get at ho1
      simp only [constraintID_raw_id, bind_ok] at ho1
      cases hlu : mapLookup card conflicts.entries with
      | none => rw [hlu] at ho1; exact (ok_eq_ok_iff.mp ho1).symm
      | some rows =>
        rw [hlu] at ho1; simp only [orderedSet_clone_eq, bind_ok] at ho1
        exact (ok_eq_ok_iff.mp ho1).symm
    have hstep : it2 = rest ∧
        (∀ cand, next_res = .Ok cand → res = .Ok cand ∧ mapLookup card conflicts.entries = none) := by
      cases o1 with
      | some rows =>
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        exact ⟨rfl, fun _ hc => by cases hc⟩
      | none =>
        rcases bind_eq_ok htrip with ⟨pr, hpr, htrip⟩
        rcases pr with ⟨i, r⟩
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        cases res with
        | Err e =>
          rcases bind_eq_ok hpr with ⟨_, _, hpr⟩
          have hp := ok_eq_ok_iff.mp hpr; rcases Prod.mk.inj hp with ⟨_, rfl⟩
          exact ⟨rfl, fun _ hc => by cases hc⟩
        | Ok cand =>
          rcases bind_eq_ok hpr with ⟨_, _, hpr⟩
          rw [clone_sos1_candidate_rat, bind_ok] at hpr
          have hp := ok_eq_ok_iff.mp hpr; rcases Prod.mk.inj hp with ⟨_, rfl⟩
          exact ⟨rfl, fun cd hc => ⟨congrArg _ (by injection hc), ho1_eq.symm⟩⟩
    rcases hstep with ⟨rfl, hnext_ok⟩
    rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok2
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    apply ih acc1 cnt1 (fun c cand hm => ?_) (fun c cand hm => ?_)
      (fun c cand hm => hP_l c cand (List.mem_cons_of_mem _ hm)) hok2
    · rw [← hacc1_eq] at hm
      rcases (mapInsertList_mem_iff acc.sorted card next_res (c, .Ok cand)).mp hm with heq | ⟨hprev, _⟩
      · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩; exact (hnext_ok cand rfl).2
      · exact hacc_p c cand hprev
    · rw [← hacc1_eq] at hm
      rcases (mapInsertList_mem_iff acc.sorted card next_res (c, .Ok cand)).mp hm with heq | ⟨hprev, _⟩
      · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
        exact hP_l c cand (by rw [(hnext_ok cand rfl).1]; exact List.mem_cons_self)
      · exact hP_acc c cand hprev

/-- Accumulator invariant for merged `tightened_bounds` across surviving SOS1 candidates. -/
private def MergedBoundsInv (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (acc : collections.OrderedMap id.VariableID (bound.Bound ℚ)) : Prop :=
  ∀ p ∈ acc.entries,
    ValidBound p.2 ∧
    ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧
      Sos1MemberKind dv.kind ∧
      (Sos1MemberKind dv.kind → ∀ v, BoundHolds p.2 v → BoundHolds dv.bound v) ∧
      (∀ x, HostFeasible x → BoundHolds p.2 (x p.1))

private theorem check_tightened_bounds_compatible_loop_spec
    (l : List (id.VariableID × bound.Bound ℚ))
    (acc : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hok : sos1_promotion.check_tightened_bounds_compatible_loop ratScalar l acc = ok (.Ok ())) :
    ∀ p ∈ l, ∀ prev, (p.1, prev) ∈ acc.entries →
      ∃ inter, bound.Bound.intersection ratScalar prev p.2 = ok (some inter) := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨var_id, interval⟩
    unfold sos1_promotion.check_tightened_bounds_compatible_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    unfold collections.OrderedMap.get at hok
    simp only [variableID_raw_id, bind_ok] at hok
    cases hlu : mapLookup var_id acc.entries with
    | none =>
      rw [hlu] at hok; dsimp only at hok
      intro q hq prev hprev
      rcases List.mem_cons.mp hq with rfl | hq'
      · have h1 := (mapLookup_eq_some_iff acc.sorted var_id prev).mpr hprev
        rw [hlu] at h1; cases h1
      · exact ih hok q hq' prev hprev
    | some prev0 =>
      rw [hlu] at hok; dsimp only at hok
      rcases bind_eq_ok hok with ⟨oi, hoi, hok⟩
      cases oi with
      | none => dsimp only at hok; cases ok_eq_ok_iff.mp hok
      | some inter =>
        dsimp only at hok
        intro q hq prev hprev
        rcases List.mem_cons.mp hq with rfl | hq'
        · have hprev_mem := (mapLookup_eq_some_iff acc.sorted var_id prev0).mp hlu
          have : prev = prev0 := orderedMap_val_eq acc hprev hprev_mem
          subst this; exact ⟨inter, hoi⟩
        · exact ih hok q hq' prev hprev

private theorem merge_tightened_bounds_one_loop_spec
    {inst : instance.Instance ℚ} {HostFeasible : Assignment → Prop} {card : id.ConstraintID}
    {cand : sos1_promotion.Sos1Candidate ℚ}
    (hs : Sos1CandidateSound inst HostFeasible card cand)
    (l : List (id.VariableID × bound.Bound ℚ))
    (hl_sub : ∀ p ∈ l, p ∈ cand.tightened_bounds.entries)
    (hl_nd : l.Pairwise (fun a b => a.1 ≠ b.1))
    (acc out : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hacc : MergedBoundsInv inst HostFeasible acc)
    (hcompat : ∀ p ∈ l, ∀ prev, (p.1, prev) ∈ acc.entries →
      ∃ inter, bound.Bound.intersection ratScalar prev p.2 = ok (some inter))
    (hok : sos1_promotion.merge_tightened_bounds_one_loop ratScalar l acc = ok out) :
    MergedBoundsInv inst HostFeasible out ∧
    (∀ p ∈ acc.entries, ∃ b', (p.1, b') ∈ out.entries ∧ ∀ v, BoundHolds b' v → BoundHolds p.2 v) ∧
    (∀ p ∈ l, ∃ b', (p.1, b') ∈ out.entries ∧ ∀ v, BoundHolds b' v → BoundHolds p.2 v) ∧
    (∀ k, (∀ p ∈ l, p.1 ≠ k) → mapLookup k out.entries = mapLookup k acc.entries) ∧
    (∀ p ∈ out.entries, (∃ b0, (p.1, b0) ∈ acc.entries) ∨ (∃ b0, (p.1, b0) ∈ l)) ∧
    (∀ p ∈ l, mapLookup p.1 acc.entries = none → mapLookup p.1 out.entries = some p.2) := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.merge_tightened_bounds_one_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    exact ⟨hacc, fun p hp => ⟨p.2, hp, fun _ h => h⟩, (fun _ h => by cases h), fun _ _ => rfl,
      fun p hp => Or.inl ⟨p.2, hp⟩, (fun _ h => by cases h)⟩
  | cons p rest ih =>
    rcases p with ⟨var_id, interval⟩
    rcases List.pairwise_cons.mp hl_nd with ⟨hhead_ne, hrest_nd⟩
    have hrest_sub : ∀ q ∈ rest, q ∈ cand.tightened_bounds.entries :=
      fun q hq => hl_sub q (List.mem_cons_of_mem _ hq)
    have hcur_inv := hs.2.2.2.2.2.1 (var_id, interval) (hl_sub _ List.mem_cons_self)
    rcases hcur_inv with ⟨hint_val, dv, hdv, hint_sub, hint_fwd, hint_sp, _⟩
    unfold sos1_promotion.merge_tightened_bounds_one_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rem, hrem, hok⟩
    rcases rem with ⟨o1, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.remove at hrem
    simp only [variableID_raw_id, bind_ok] at hrem
    have hrem_p := Prod.mk.inj (ok_eq_ok_iff.mp hrem)
    have ho1_eq : o1 = mapLookup var_id acc.entries := by
      rw [← hrem_p.1, mapRemoveList_fst_eq_mapLookup acc.sorted var_id]
    have hacc1_eq : acc1.entries = (mapRemoveList var_id acc.entries).2 :=
      congrArg (·.entries) hrem_p.2.symm
    rcases bind_eq_ok hok with ⟨trip, htrip, hok1⟩
    rcases trip with ⟨acc2, it2, merged⟩
    have hstep : acc2 = acc1 ∧ it2 = rest ∧ ValidBound merged ∧
        (Sos1MemberKind dv.kind → ∀ v, BoundHolds merged v → BoundHolds dv.bound v) ∧
        (∀ x, HostFeasible x → BoundHolds merged (x var_id)) ∧
        (∀ v, BoundHolds merged v → BoundHolds interval v) ∧
        (∀ prev, (var_id, prev) ∈ acc.entries → ∀ v, BoundHolds merged v → BoundHolds prev v) ∧
        (mapLookup var_id acc.entries = none → merged = interval) := by
      cases o1 with
      | none =>
        rw [bound_clone_rat_eq, bind_ok] at htrip
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        refine ⟨rfl, rfl, hint_val, hint_sub, hint_fwd, fun _ h => h, fun prev hprev => ?_, fun _ => rfl⟩
        have hlu := (mapLookup_eq_some_iff acc.sorted var_id prev).mpr hprev
        rw [← ho1_eq] at hlu; cases hlu
      | some prev =>
        have hprev_mem : (var_id, prev) ∈ acc.entries :=
          (mapLookup_eq_some_iff acc.sorted var_id prev).mp ho1_eq.symm
        rcases hacc (var_id, prev) hprev_mem with ⟨_, dv0, hdv0, _, _, hprev_fwd⟩
        have hdv_eq : dv0 = dv := orderedMap_val_eq inst.decision_variables hdv0 hdv
        subst dv0
        rcases hcompat (var_id, interval) List.mem_cons_self prev hprev_mem with ⟨inter, hinter_eq⟩
        rcases bind_eq_ok htrip with ⟨o2, ho2, htrip⟩
        rw [hinter_eq] at ho2
        have ho2_eq := ok_eq_ok_iff.mp ho2; subst o2
        simp only [bind_ok] at htrip
        have h := ok_eq_ok_iff.mp htrip
        rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        rcases bound_intersection_some_spec hinter_eq with ⟨hinter_val, hinter_iff⟩
        refine ⟨rfl, rfl, hinter_val, fun hsk v hv => hint_sub hsk v ((hinter_iff v).mp hv).2,
          fun x hx => (hinter_iff _).mpr ⟨hprev_fwd x hx, hint_fwd x hx⟩,
          fun v hv => ((hinter_iff v).mp hv).2,
          fun prev' hprev' v hv => ?_,
          fun hnone => by rw [hnone] at ho1_eq; cases ho1_eq⟩
        have : prev' = prev := orderedMap_val_eq acc hprev' hprev_mem
        subst this; exact ((hinter_iff v).mp hv).1
    rcases hstep with ⟨hacc2_id, hit2_id, hm_val, hm_sub, hm_fwd, hm_int, hm_prev, hm_fresh⟩
    subst acc2; subst it2
    rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
    rcases ins with ⟨_, acc3⟩
    simp only [uncurry_apply_pair] at hok2
    unfold collections.OrderedMap.insert at hins
    simp only [variableID_raw_id, bind_ok] at hins
    have hacc3_eq : acc3.entries = (mapInsertList var_id merged acc1.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
    have hacc3_inv : MergedBoundsInv inst HostFeasible acc3 := by
      intro q hq
      rw [hacc3_eq] at hq
      rcases (mapInsertList_mem_iff acc1.sorted var_id merged q).mp hq with rfl | ⟨hq1, _⟩
      · exact ⟨hm_val, dv, hdv, hint_sp, hm_sub, hm_fwd⟩
      · rw [hacc1_eq] at hq1
        exact hacc q ((mapRemoveList_mem_iff acc.sorted var_id q).mp hq1).1
    have hcompat3 : ∀ q ∈ rest, ∀ prev, (q.1, prev) ∈ acc3.entries →
        ∃ inter, bound.Bound.intersection ratScalar prev q.2 = ok (some inter) := by
      intro q hq prev hprev
      have hne : q.1 ≠ var_id := fun heq => hhead_ne q hq heq.symm
      rw [hacc3_eq] at hprev
      rcases (mapInsertList_mem_iff acc1.sorted var_id merged (q.1, prev)).mp hprev with heq | ⟨hm1, _⟩
      · exact absurd (Prod.mk.inj heq).1 hne
      · rw [hacc1_eq] at hm1
        exact hcompat q (List.mem_cons_of_mem _ hq) prev
          ((mapRemoveList_mem_iff acc.sorted var_id (q.1, prev)).mp hm1).1
    rcases ih hrest_sub hrest_nd acc3 hacc3_inv hcompat3 hok2 with
      ⟨hout_inv, hout_acc3, hout_rest, hout_other, hout_src, hout_fresh⟩
    have hvar_in3 : (var_id, merged) ∈ acc3.entries := by
      rw [hacc3_eq]; exact (mapInsertList_mem_iff acc1.sorted var_id merged (var_id, merged)).mpr (Or.inl rfl)
    refine ⟨hout_inv, fun q hq => ?_, fun q hq => ?_, fun k hk => ?_, fun q hq => ?_, fun q hq hnone => ?_⟩
    · by_cases heq : q.1 = var_id
      · rcases hout_acc3 (var_id, merged) hvar_in3 with ⟨b', hb', hsub'⟩
        refine ⟨b', by rw [heq]; exact hb', fun v hv => ?_⟩
        have hq' : (var_id, q.2) ∈ acc.entries := by rw [← heq]; exact hq
        exact hm_prev q.2 hq' v (hsub' v hv)
      · have hq3 : q ∈ acc3.entries := by
          rw [hacc3_eq]
          refine (mapInsertList_mem_iff acc1.sorted var_id merged q).mpr (Or.inr ⟨?_, heq⟩)
          rw [hacc1_eq]; exact (mapRemoveList_mem_iff acc.sorted var_id q).mpr ⟨hq, heq⟩
        exact hout_acc3 q hq3
    · rcases List.mem_cons.mp hq with rfl | hq'
      · rcases hout_acc3 (var_id, merged) hvar_in3 with ⟨b', hb', hsub'⟩
        exact ⟨b', hb', fun v hv => hm_int v (hsub' v hv)⟩
      · exact hout_rest q hq'
    · have hne_k : var_id ≠ k := hk (var_id, interval) List.mem_cons_self
      rw [hout_other k (fun q hq => hk q (List.mem_cons_of_mem _ hq))]
      have hacc3_s : (mapInsertList var_id merged acc1.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
        rw [← hacc3_eq]; exact acc3.sorted
      have hacc1_s : (mapRemoveList var_id acc.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
        rw [← hacc1_eq]; exact acc1.sorted
      rw [hacc3_eq, mapLookup_mapInsertList acc1.sorted var_id merged hacc3_s, if_neg (Ne.symm hne_k)]
      rw [hacc1_eq]
      exact mapLookup_mapRemoveList_ne acc.sorted var_id k hacc1_s (Ne.symm hne_k)
    · rcases hout_src q hq with ⟨b0, hb0⟩ | ⟨b0, hb0⟩
      · rw [hacc3_eq] at hb0
        rcases (mapInsertList_mem_iff acc1.sorted var_id merged (q.1, b0)).mp hb0 with heq | ⟨hb1, _⟩
        · have hq1 := (Prod.mk.inj heq).1; rw [hq1]
          exact Or.inr ⟨interval, List.mem_cons_self⟩
        · rw [hacc1_eq] at hb1
          exact Or.inl ⟨b0, ((mapRemoveList_mem_iff acc.sorted var_id (q.1, b0)).mp hb1).1⟩
      · exact Or.inr ⟨b0, List.mem_cons_of_mem _ hb0⟩
    · rcases List.mem_cons.mp hq with rfl | hq'
      · rw [hout_other var_id (fun z hz => Ne.symm (hhead_ne z hz))]
        rw [(mapLookup_eq_some_iff acc3.sorted var_id merged).mpr hvar_in3, hm_fresh hnone]
      · have hne : q.1 ≠ var_id := fun heq => hhead_ne q hq' heq.symm
        apply hout_fresh q hq'
        have hacc3_s : (mapInsertList var_id merged acc1.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
          rw [← hacc3_eq]; exact acc3.sorted
        have hacc1_s : (mapRemoveList var_id acc.entries).2.Pairwise (fun a b => a.1.val < b.1.val) := by
          rw [← hacc1_eq]; exact acc1.sorted
        rw [hacc3_eq, mapLookup_mapInsertList acc1.sorted var_id merged hacc3_s, if_neg hne,
          hacc1_eq, mapLookup_mapRemoveList_ne acc.sorted var_id q.1 hacc1_s hne, hnone]

/-- Validated `PlannedSos1BigM` soundness predicate (identical to `Sos1CandidateSound`
applied to the candidate fields). -/
def ValidPlannedSos1 (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (pl : sos1_promotion.PlannedSos1BigM ℚ) : Prop :=
  Sos1CandidateSound inst HostFeasible pl.source_constraint_id
    { tightened_bounds := pl.tightened_bounds,
      fresh_selectors := pl.fresh_selectors,
      relaxed_constraint_ids := pl.relaxed_constraint_ids,
      sos1_constraint := pl.sos1_constraint }

private theorem reject_sos1_for_id_exhaustion_loop_no_ok
    (l : List (id.ConstraintID × core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (cnt : Usize)
    (acc out : collections.OrderedMap id.ConstraintID (core.result.Result
      (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hacc : ∀ p ∈ acc.entries, ∀ pl, p.2 ≠ .Ok pl)
    (hok : sos1_promotion.reject_sos1_for_id_exhaustion_loop ratClone l cnt acc = ok out) :
    ∀ p ∈ out.entries, ∀ pl, p.2 ≠ .Ok pl := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.reject_sos1_for_id_exhaustion_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp; exact hacc
  | cons p rest ih =>
    rcases p with ⟨card, res⟩
    unfold sos1_promotion.reject_sos1_for_id_exhaustion_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨err, _, hok⟩
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    apply ih acc1 (fun q hq pl => ?_) hok
    rw [← hacc1_eq] at hq
    rcases (mapInsertList_mem_iff acc.sorted card (.Err err) q).mp hq with rfl | ⟨hprev, _⟩
    · intro h; cases h
    · exact hacc q hprev pl

private theorem allocate_sos1_ids_and_bounds_loop_none
    (l : List (id.ConstraintID × core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (cnt : Usize)
    (acc out : collections.OrderedMap id.ConstraintID (core.result.Result
      (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (tb tb_out : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hacc : ∀ p ∈ acc.entries, ∀ pl, p.2 ≠ .Ok pl)
    (hok : sos1_promotion.allocate_sos1_ids_and_bounds_loop ratScalar l none cnt acc tb =
      ok (out, tb_out)) :
    ∀ p ∈ out.entries, ∀ pl, p.2 ≠ .Ok pl := by
  induction l generalizing acc tb with
  | nil =>
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).1; subst hp; exact hacc
  | cons p rest ih =>
    rcases p with ⟨card, res⟩
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨quad, hquad, hok1⟩
    rcases quad with ⟨nid1, tb1, it2, entry⟩
    have hstep : nid1 = none ∧ it2 = rest ∧ (∀ pl, entry ≠ .Ok pl) := by
      cases res with
      | Ok _ =>
        rcases bind_eq_ok hquad with ⟨rc, _, hquad⟩
        cases rc with
        | Err _ =>
          have h := ok_eq_ok_iff.mp hquad
          rcases Prod.mk.inj h with ⟨rfl, h2⟩
          rcases Prod.mk.inj h2 with ⟨_, h3⟩
          rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
          exact ⟨rfl, rfl, fun _ hc => by cases hc⟩
        | Ok _ =>
          have h := ok_eq_ok_iff.mp hquad
          rcases Prod.mk.inj h with ⟨rfl, h2⟩
          rcases Prod.mk.inj h2 with ⟨_, h3⟩
          rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
          exact ⟨rfl, rfl, fun _ hc => by cases hc⟩
      | Err e =>
        rcases bind_eq_ok hquad with ⟨_, _, hquad⟩
        have h := ok_eq_ok_iff.mp hquad
        rcases Prod.mk.inj h with ⟨rfl, h2⟩
        rcases Prod.mk.inj h2 with ⟨_, h3⟩
        rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
        exact ⟨rfl, rfl, fun _ hc => by cases hc⟩
    rcases hstep with ⟨rfl, rfl, hne_ok⟩
    rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok2
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    apply ih acc1 tb1 (fun q hq pl => ?_) hok2
    rw [← hacc1_eq] at hq
    rcases (mapInsertList_mem_iff acc.sorted card entry q).mp hq with rfl | ⟨hprev, _⟩
    · exact hne_ok pl
    · exact hacc q hprev pl

set_option maxHeartbeats 400000 in
private theorem allocate_sos1_ids_and_bounds_loop_spec
    (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (l : List (id.ConstraintID × core.result.Result
      (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hl_sorted : l.Pairwise (fun a b => a.1.val < b.1.val))
    (hl_sound : ∀ c cand, (c, .Ok cand) ∈ l → Sos1CandidateSound inst HostFeasible c cand)
    (hl_disj : ∀ c1 cand1 c2 cand2, (c1, .Ok cand1) ∈ l → (c2, .Ok cand2) ∈ l → c1 ≠ c2 →
      ∀ r, r ∈ cand1.relaxed_constraint_ids.entries → r ∉ cand2.relaxed_constraint_ids.entries)
    (next_id : Option Std.U64) (cnt : Usize)
    (acc out : collections.OrderedMap id.ConstraintID (core.result.Result
      (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (tb tb_out : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hacc_lt : ∀ p ∈ acc.entries, ∀ q ∈ l, p.1.val < q.1.val)
    (hacc_sound : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ValidPlannedSos1 inst HostFeasible pl ∧ pl.source_constraint_id = p.1)
    (hacc_mono : ∀ p ∈ acc.entries, ∀ q ∈ acc.entries, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.sos1_constraint_id.val < ql.sos1_constraint_id.val)
    (hacc_id_lt : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ∀ raw, next_id = some raw → pl.sos1_constraint_id.val < raw.val)
    (hacc_disj : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl → ∀ q ∈ acc.entries, ∀ ql, q.2 = .Ok ql →
      p.1 ≠ q.1 → ∀ r, r ∈ pl.relaxed_constraint_ids.entries → r ∉ ql.relaxed_constraint_ids.entries)
    (hacc_l_disj : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl → ∀ c cand, (c, .Ok cand) ∈ l →
      ∀ r, r ∈ pl.relaxed_constraint_ids.entries → r ∉ cand.relaxed_constraint_ids.entries)
    (htb_inv : MergedBoundsInv inst HostFeasible tb)
    (htb_src : ∀ q ∈ tb.entries, ∃ p ∈ acc.entries, ∃ pl, p.2 = .Ok pl ∧
      ∃ b0, (q.1, b0) ∈ pl.tightened_bounds.entries)
    (htb_acc : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ pl.tightened_bounds.entries, ∃ b', (q.1, b') ∈ tb.entries ∧
        ∀ v, BoundHolds b' v → BoundHolds q.2 v)
    (htb_fr_acc : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ pl.fresh_selectors.entries,
        mapLookup q.2 tb.entries = mapLookup q.2 pl.tightened_bounds.entries)
    (lo : Std.U64)
    (hlo_next : ∀ raw, next_id = some raw → lo.val ≤ raw.val)
    (hlo_acc : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl → lo.val ≤ pl.sos1_constraint_id.val)
    (hok : sos1_promotion.allocate_sos1_ids_and_bounds_loop ratScalar l next_id cnt acc tb =
      ok (out, tb_out)) :
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      ValidPlannedSos1 inst HostFeasible pl ∧ pl.source_constraint_id = p.1) ∧
    (∀ p ∈ out.entries, ∀ q ∈ out.entries, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.sos1_constraint_id.val < ql.sos1_constraint_id.val) ∧
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl → lo.val ≤ pl.sos1_constraint_id.val) ∧
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl → ∀ q ∈ out.entries, ∀ ql, q.2 = .Ok ql →
      p.1 ≠ q.1 → ∀ r, r ∈ pl.relaxed_constraint_ids.entries → r ∉ ql.relaxed_constraint_ids.entries) ∧
    MergedBoundsInv inst HostFeasible tb_out ∧
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ pl.tightened_bounds.entries, ∃ b', (q.1, b') ∈ tb_out.entries ∧
        ∀ v, BoundHolds b' v → BoundHolds q.2 v) ∧
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ pl.fresh_selectors.entries,
        mapLookup q.2 tb_out.entries = mapLookup q.2 pl.tightened_bounds.entries) := by
  induction l generalizing next_id acc tb with
  | nil =>
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := Prod.mk.inj (ok_eq_ok_iff.mp hok)
    rcases hp with ⟨rfl, rfl⟩
    exact ⟨hacc_sound, hacc_mono, hlo_acc, hacc_disj, htb_inv, htb_acc, htb_fr_acc⟩
  | cons p rest ih =>
    rcases p with ⟨card, res⟩
    rcases List.pairwise_cons.mp hl_sorted with ⟨hcard_lt_rest, hrest_sorted⟩
    have hrest_sound : ∀ c cand, (c, .Ok cand) ∈ rest → Sos1CandidateSound inst HostFeasible c cand :=
      fun c cand h => hl_sound c cand (List.mem_cons_of_mem _ h)
    have hrest_disj : ∀ c1 cand1 c2 cand2, (c1, .Ok cand1) ∈ rest → (c2, .Ok cand2) ∈ rest →
        c1 ≠ c2 → ∀ r, r ∈ cand1.relaxed_constraint_ids.entries → r ∉ cand2.relaxed_constraint_ids.entries :=
      fun c1 cd1 c2 cd2 h1 h2 => hl_disj c1 cd1 c2 cd2 (List.mem_cons_of_mem _ h1) (List.mem_cons_of_mem _ h2)
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨quad, hquad, hok1⟩
    rcases quad with ⟨nid1, tb1, it2, entry⟩
    cases res with
    | Err e =>
      rcases bind_eq_ok hquad with ⟨e', _, hquad⟩
      have hq := ok_eq_ok_iff.mp hquad
      rcases Prod.mk.inj hq with ⟨rfl, h2⟩
      rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
      rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
      rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
      rcases ins with ⟨_, acc1⟩
      simp only [uncurry_apply_pair] at hok2
      unfold collections.OrderedMap.insert at hins
      simp only [constraintID_raw_id, bind_ok] at hins
      have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
      have hmem_acc1 : ∀ q, q ∈ acc1.entries ↔ q = (card, .Err e') ∨ q ∈ acc.entries ∧ q.1 ≠ card := by
        intro q; rw [← hacc1_eq]; exact mapInsertList_mem_iff acc.sorted card (.Err e') q
      apply ih hrest_sorted hrest_sound hrest_disj next_id acc1 tb
        (fun q hq r hr => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · exact hcard_lt_rest r hr
          · exact hacc_lt q hq' r (List.mem_cons_of_mem _ hr))
        (fun q hq pl hpl => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · cases hpl
          · exact hacc_sound q hq' pl hpl)
        (fun q1 hq1 q2 hq2 pl1 pl2 h1 h2 => by
          rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
          · cases h1
          · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
            · cases h2
            · exact hacc_mono q1 hq1' q2 hq2' pl1 pl2 h1 h2)
        (fun q hq pl hpl => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · cases hpl
          · exact hacc_id_lt q hq' pl hpl)
        (fun q1 hq1 pl1 h1 q2 hq2 pl2 h2 => by
          rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
          · cases h1
          · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
            · cases h2
            · exact hacc_disj q1 hq1' pl1 h1 q2 hq2' pl2 h2)
        (fun q hq pl hpl c cd hc => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · cases hpl
          · exact hacc_l_disj q hq' pl hpl c cd (List.mem_cons_of_mem _ hc))
        htb_inv
        (fun z hz => by
          rcases htb_src z hz with ⟨p0, hp0, pl0, hpl0, b0, hb0⟩
          have hne0 : p0.1 ≠ card := fun heq => by
            have := hacc_lt p0 hp0 (card, .Err e) List.mem_cons_self
            rw [heq] at this; exact Nat.lt_irrefl _ this
          exact ⟨p0, (hmem_acc1 p0).mpr (Or.inr ⟨hp0, hne0⟩), pl0, hpl0, b0, hb0⟩)
        (fun q hq pl hpl => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · cases hpl
          · exact htb_acc q hq' pl hpl)
        (fun q hq pl hpl => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · cases hpl
          · exact htb_fr_acc q hq' pl hpl)
        hlo_next
        (fun q hq pl hpl => by
          rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
          · cases hpl
          · exact hlo_acc q hq' pl hpl) hok2
    | Ok cand =>
      have hcand_sound := hl_sound card cand List.mem_cons_self
      rcases bind_eq_ok hquad with ⟨rc, hrc, hquad⟩
      cases rc with
      | Err member =>
        have hq := ok_eq_ok_iff.mp hquad
        rcases Prod.mk.inj hq with ⟨rfl, h2⟩
        rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
        rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
        rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
        rcases ins with ⟨_, acc1⟩
        simp only [uncurry_apply_pair] at hok2
        unfold collections.OrderedMap.insert at hins
        simp only [constraintID_raw_id, bind_ok] at hins
        have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
        have hmem_acc1 : ∀ q, q ∈ acc1.entries ↔
            q = (card, .Err (.InfeasibleLinkBounds member)) ∨ q ∈ acc.entries ∧ q.1 ≠ card := by
          intro q; rw [← hacc1_eq]; exact mapInsertList_mem_iff acc.sorted card _ q
        apply ih hrest_sorted hrest_sound hrest_disj next_id acc1 tb
          (fun q hq r hr => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · exact hcard_lt_rest r hr
            · exact hacc_lt q hq' r (List.mem_cons_of_mem _ hr))
          (fun q hq pl hpl => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · cases hpl
            · exact hacc_sound q hq' pl hpl)
          (fun q1 hq1 q2 hq2 pl1 pl2 h1 h2 => by
            rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
            · cases h1
            · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
              · cases h2
              · exact hacc_mono q1 hq1' q2 hq2' pl1 pl2 h1 h2)
          (fun q hq pl hpl => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · cases hpl
            · exact hacc_id_lt q hq' pl hpl)
          (fun q1 hq1 pl1 h1 q2 hq2 pl2 h2 => by
            rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
            · cases h1
            · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
              · cases h2
              · exact hacc_disj q1 hq1' pl1 h1 q2 hq2' pl2 h2)
          (fun q hq pl hpl c cd hc => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · cases hpl
            · exact hacc_l_disj q hq' pl hpl c cd (List.mem_cons_of_mem _ hc))
          htb_inv
          (fun z hz => by
            rcases htb_src z hz with ⟨p0, hp0, pl0, hpl0, b0, hb0⟩
            have hne0 : p0.1 ≠ card := fun heq => by
              have := hacc_lt p0 hp0 (card, .Ok cand) List.mem_cons_self
              rw [heq] at this; exact Nat.lt_irrefl _ this
            exact ⟨p0, (hmem_acc1 p0).mpr (Or.inr ⟨hp0, hne0⟩), pl0, hpl0, b0, hb0⟩)
          (fun q hq pl hpl => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · cases hpl
            · exact htb_acc q hq' pl hpl)
          (fun q hq pl hpl => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · cases hpl
            · exact htb_fr_acc q hq' pl hpl)
          hlo_next
          (fun q hq pl hpl => by
            rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
            · cases hpl
            · exact hlo_acc q hq' pl hpl) hok2
      | Ok _ =>
        unfold sos1_promotion.check_tightened_bounds_compatible collections.OrderedMap.iter at hrc
        simp only [bind_ok] at hrc
        have hcompat := check_tightened_bounds_compatible_loop_spec cand.tightened_bounds.entries tb hrc
        cases next_id with
        | none =>
          dsimp only at hquad
          simp only [bind_ok, uncurry_apply_pair] at hquad
          have hq := ok_eq_ok_iff.mp hquad
          rcases Prod.mk.inj hq with ⟨rfl, h2⟩
          rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
          rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
          rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
          rcases ins with ⟨_, acc1⟩
          simp only [uncurry_apply_pair] at hok2
          unfold collections.OrderedMap.insert at hins
          simp only [constraintID_raw_id, bind_ok] at hins
          have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
          have hmem_acc1 : ∀ q, q ∈ acc1.entries ↔
              q = (card, .Err (.ConstraintIDExhausted card cnt)) ∨ q ∈ acc.entries ∧ q.1 ≠ card := by
            intro q; rw [← hacc1_eq]; exact mapInsertList_mem_iff acc.sorted card _ q
          apply ih hrest_sorted hrest_sound hrest_disj none acc1 tb
            (fun q hq r hr => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · exact hcard_lt_rest r hr
              · exact hacc_lt q hq' r (List.mem_cons_of_mem _ hr))
            (fun q hq pl hpl => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
              · exact hacc_sound q hq' pl hpl)
            (fun q1 hq1 q2 hq2 pl1 pl2 h1 h2 => by
              rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
              · cases h1
              · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
                · cases h2
                · exact hacc_mono q1 hq1' q2 hq2' pl1 pl2 h1 h2)
            (fun _ _ _ _ _ h => by cases h)
            (fun q1 hq1 pl1 h1 q2 hq2 pl2 h2 => by
              rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
              · cases h1
              · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
                · cases h2
                · exact hacc_disj q1 hq1' pl1 h1 q2 hq2' pl2 h2)
            (fun q hq pl hpl c cd hc => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
              · exact hacc_l_disj q hq' pl hpl c cd (List.mem_cons_of_mem _ hc))
            htb_inv
            (fun z hz => by
              rcases htb_src z hz with ⟨p0, hp0, pl0, hpl0, b0, hb0⟩
              have hne0 : p0.1 ≠ card := fun heq => by
                have := hacc_lt p0 hp0 (card, .Ok cand) List.mem_cons_self
                rw [heq] at this; exact Nat.lt_irrefl _ this
              exact ⟨p0, (hmem_acc1 p0).mpr (Or.inr ⟨hp0, hne0⟩), pl0, hpl0, b0, hb0⟩)
            (fun q hq pl hpl => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
              · exact htb_acc q hq' pl hpl)
            (fun q hq pl hpl => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
              · exact htb_fr_acc q hq' pl hpl)
            (fun _ h => by cases h)
            (fun q hq pl hpl => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
              · exact hlo_acc q hq' pl hpl) hok2
        | some raw =>
          rcases bind_eq_ok hquad with ⟨tr3, htr3, hquad⟩
          rcases tr3 with ⟨o1, om, r_entry⟩
          have hq := ok_eq_ok_iff.mp hquad
          rcases Prod.mk.inj hq with ⟨rfl, h2⟩
          rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
          rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
          rcases bind_eq_ok htr3 with ⟨nid_next, hnid_next, htr3⟩
          rcases bind_eq_ok htr3 with ⟨tb_next, htb_next, htr3⟩
          unfold id.Sos1ConstraintID.new sos1.Sos1Constraint.Insts.CoreCloneClone.clone at htr3
          simp only [orderedSet_clone_eq, orderedMap_clone_varid_eq, orderedMap_clone_bound_eq, bind_ok] at htr3
          have ht3 := ok_eq_ok_iff.mp htr3
          rcases Prod.mk.inj ht3 with ⟨rfl, ht3'⟩
          rcases Prod.mk.inj ht3' with ⟨rfl, rfl⟩
          set pl_new : sos1_promotion.PlannedSos1BigM ℚ :=
            { source_constraint_id := card,
              sos1_constraint_id := raw,
              sos1_constraint := cand.sos1_constraint,
              relaxed_constraint_ids := cand.relaxed_constraint_ids,
              fresh_selectors := cand.fresh_selectors,
              tightened_bounds := cand.tightened_bounds }
          unfold sos1_promotion.merge_tightened_bounds_one collections.OrderedMap.iter at htb_next
          simp only [bind_ok] at htb_next
          have hcand_tb_nd : cand.tightened_bounds.entries.Pairwise (fun a b => a.1 ≠ b.1) :=
            cand.tightened_bounds.sorted.imp (fun {a b} h heq => by rw [heq] at h; exact Nat.lt_irrefl _ h)
          rcases merge_tightened_bounds_one_loop_spec hcand_sound cand.tightened_bounds.entries
            (fun _ h => h) hcand_tb_nd tb tb_next htb_inv hcompat htb_next with
            ⟨htb1_inv, htb1_old, htb1_new, htb1_other, htb1_src, htb1_fresh⟩
          have hnid_gt : ∀ raw', nid_next = some raw' → raw.val < raw'.val := by
            intro raw' hraw'
            have hlift : U64.checked_add raw 1#u64 = some raw' := by
              rw [← hraw']; exact ok_eq_ok_iff.mp hnid_next
            have hspec := U64.checked_add_bv_spec raw 1#u64
            rw [hlift] at hspec
            have hval : raw'.val = raw.val + 1 := by simpa using hspec.2.1
            omega
          rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
          rcases ins with ⟨_, acc1⟩
          simp only [uncurry_apply_pair] at hok2
          unfold collections.OrderedMap.insert at hins
          simp only [constraintID_raw_id, bind_ok] at hins
          have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
          have hmem_acc1 : ∀ q, q ∈ acc1.entries ↔
              q = (card, .Ok pl_new) ∨ q ∈ acc.entries ∧ q.1 ≠ card := by
            intro q; rw [← hacc1_eq]; exact mapInsertList_mem_iff acc.sorted card (.Ok pl_new) q
          have hacc_ne_card : ∀ q ∈ acc.entries, q.1 ≠ card := fun q hq heq => by
            have := hacc_lt q hq (card, .Ok cand) List.mem_cons_self
            rw [heq] at this; exact Nat.lt_irrefl _ this
          apply ih hrest_sorted hrest_sound hrest_disj nid_next acc1 tb_next
            (fun q hq r hr => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · exact hcard_lt_rest r hr
              · exact hacc_lt q hq' r (List.mem_cons_of_mem _ hr))
            (fun q hq pl hpl => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl; exact ⟨hcand_sound, rfl⟩
              · exact hacc_sound q hq' pl hpl)
            (fun q1 hq1 q2 hq2 pl1 pl2 h1 h2 hlt => by
              rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
              · cases h1
                rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
                · exact absurd hlt (Nat.lt_irrefl _)
                · have := hacc_lt q2 hq2' (card, .Ok cand) List.mem_cons_self
                  exact absurd (Nat.lt_trans hlt this) (Nat.lt_irrefl _)
              · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
                · cases h2; exact hacc_id_lt q1 hq1' pl1 h1 raw rfl
                · exact hacc_mono q1 hq1' q2 hq2' pl1 pl2 h1 h2 hlt)
            (fun q hq pl hpl raw' hraw' => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl; exact hnid_gt raw' hraw'
              · exact Nat.lt_trans (hacc_id_lt q hq' pl hpl raw rfl) (hnid_gt raw' hraw'))
            (fun q1 hq1 pl1 h1 q2 hq2 pl2 h2 hne r hr1 => by
              rcases (hmem_acc1 q1).mp hq1 with rfl | ⟨hq1', _⟩
              · cases h1
                rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
                · exact absurd rfl hne
                · intro hr2; exact hacc_l_disj q2 hq2' pl2 h2 card cand List.mem_cons_self r hr2 hr1
              · rcases (hmem_acc1 q2).mp hq2 with rfl | ⟨hq2', _⟩
                · cases h2; exact hacc_l_disj q1 hq1' pl1 h1 card cand List.mem_cons_self r hr1
                · exact hacc_disj q1 hq1' pl1 h1 q2 hq2' pl2 h2 hne r hr1)
            (fun q hq pl hpl c cd hc r hr => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
                have hne : card ≠ c := fun heq => by
                  have := hcard_lt_rest (c, .Ok cd) hc; rw [heq] at this; exact Nat.lt_irrefl _ this
                exact hl_disj card cand c cd List.mem_cons_self (List.mem_cons_of_mem _ hc) hne r hr
              · exact hacc_l_disj q hq' pl hpl c cd (List.mem_cons_of_mem _ hc) r hr)
            htb1_inv
            (fun z hz => by
              rcases htb1_src z hz with ⟨b0, hb0⟩ | ⟨b0, hb0⟩
              · rcases htb_src (z.1, b0) hb0 with ⟨p0, hp0, pl0, hpl0, b1, hb1⟩
                exact ⟨p0, (hmem_acc1 p0).mpr (Or.inr ⟨hp0, hacc_ne_card p0 hp0⟩), pl0, hpl0, b1, hb1⟩
              · exact ⟨(card, .Ok pl_new), (hmem_acc1 _).mpr (Or.inl rfl), pl_new, rfl, b0, hb0⟩)
            (fun q hq pl hpl t ht => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl; exact htb1_new t ht
              · rcases htb_acc q hq' pl hpl t ht with ⟨b0, hb0, hsub0⟩
                rcases htb1_old (t.1, b0) hb0 with ⟨b1, hb1, hsub1⟩
                exact ⟨b1, hb1, fun v hv => hsub0 v (hsub1 v hv)⟩)
            (fun q hq pl hpl f hf => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl
                have hnone_tb : mapLookup f.2 tb.entries = none := by
                  cases hlu_tb : mapLookup f.2 tb.entries with
                  | none => rfl
                  | some b_old =>
                    exfalso
                    have hmem_tb := (mapLookup_eq_some_iff tb.sorted f.2 b_old).mp hlu_tb
                    rcases htb_src (f.2, b_old) hmem_tb with ⟨p0, hp0, pl0, hpl0, b0, hb0⟩
                    have hpl0_s := (hacc_sound p0 hp0 pl0 hpl0).1
                    have hdisj_c0 : ∀ r, r ∈ cand.relaxed_constraint_ids.entries →
                        r ∉ pl0.relaxed_constraint_ids.entries :=
                      fun r hr1 hr2 => hacc_l_disj p0 hp0 pl0 hpl0 card cand List.mem_cons_self r hr2 hr1
                    exact (fresh_selector_disjoint_of_disjoint_relaxed hcand_sound hpl0_s hdisj_c0 hf).2.1 b0 hb0
                cases hlu : mapLookup f.2 cand.tightened_bounds.entries with
                | none =>
                  rw [htb1_other f.2 (fun z hz heq => by
                    have := (mapLookup_eq_some_iff cand.tightened_bounds.sorted f.2 z.2).mpr (by rw [← heq]; exact hz)
                    rw [hlu] at this; cases this)]
                  exact hnone_tb
                | some b0 =>
                  have hb0_mem := (mapLookup_eq_some_iff cand.tightened_bounds.sorted f.2 b0).mp hlu
                  exact htb1_fresh (f.2, b0) hb0_mem hnone_tb
              · have hpl_s := (hacc_sound q hq' pl hpl).1
                have hdisj_pc : ∀ r, r ∈ pl.relaxed_constraint_ids.entries → r ∉ cand.relaxed_constraint_ids.entries :=
                  hacc_l_disj q hq' pl hpl card cand List.mem_cons_self
                have hno_tb := (fresh_selector_disjoint_of_disjoint_relaxed hpl_s hcand_sound hdisj_pc hf).2.1
                rw [htb1_other f.2 (fun z hz heq => hno_tb z.2 (by rw [← heq]; exact hz))]
                exact htb_fr_acc q hq' pl hpl f hf)
            (fun raw' hraw' => Nat.le_of_lt (Nat.lt_of_le_of_lt (hlo_next raw rfl) (hnid_gt raw' hraw')))
            (fun q hq pl hpl => by
              rcases (hmem_acc1 q).mp hq with rfl | ⟨hq', _⟩
              · cases hpl; exact hlo_next raw rfl
              · exact hlo_acc q hq' pl hpl) hok2

private theorem plan_promote_sos1_big_m_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst)
    {request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)}
    {plan : sos1_promotion.Sos1BatchPlan ℚ}
    (hok : sos1_promotion.plan_promote_sos1_big_m ratScalar pvInst view request = ok plan) :
    (∀ p ∈ plan.entries.entries, ∀ pl, p.2 = .Ok pl →
      ValidPlannedSos1 inst HostFeasible pl ∧ pl.source_constraint_id = p.1) ∧
    (∀ p ∈ plan.entries.entries, ∀ q ∈ plan.entries.entries, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.sos1_constraint_id.val < ql.sos1_constraint_id.val) ∧
    (∀ p ∈ plan.entries.entries, ∀ pl, p.2 = .Ok pl →
      ∃ lo : Std.U64, inst.next_constraint_id = some lo ∧ lo.val ≤ pl.sos1_constraint_id.val) ∧
    (∀ p ∈ plan.entries.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ plan.entries.entries, ∀ ql, q.2 = .Ok ql →
      p.1 ≠ q.1 → ∀ r, r ∈ pl.relaxed_constraint_ids.entries → r ∉ ql.relaxed_constraint_ids.entries) ∧
    MergedBoundsInv inst HostFeasible plan.tightened_bounds ∧
    (∀ p ∈ plan.entries.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ pl.tightened_bounds.entries, ∃ b', (q.1, b') ∈ plan.tightened_bounds.entries ∧
        ∀ v, BoundHolds b' v → BoundHolds q.2 v) ∧
    (∀ p ∈ plan.entries.entries, ∀ pl, p.2 = .Ok pl →
      ∀ q ∈ pl.fresh_selectors.entries,
        mapLookup q.2 plan.tightened_bounds.entries = mapLookup q.2 pl.tightened_bounds.entries) := by
  unfold sos1_promotion.plan_promote_sos1_big_m at hok
  rcases bind_eq_ok hok with ⟨initial, hinit, hok⟩
  unfold sos1_promotion.check_sos1_candidates collections.OrderedMap.new
    collections.OrderedMap.iter at hinit
  simp only [bind_ok] at hinit
  have hinit_s := check_sos1_candidates_loop_spec pvInst view inst HostFeasible hrelax hclip hvc
    request.entries ⟨[], List.Pairwise.nil⟩ initial (fun _ _ h => by cases h) hinit
  rcases bind_eq_ok hok with ⟨conflicts, hconf, hok⟩
  rcases bind_eq_ok hok with ⟨rec_pair, hrec, hok⟩
  rcases rec_pair with ⟨reconciled, scnt⟩
  simp only [uncurry_apply_pair] at hok
  unfold sos1_promotion.apply_sos1_conflicts collections.OrderedMap.new
    collections.OrderedMap.iter at hrec
  simp only [bind_ok] at hrec
  have hrec_s := apply_sos1_conflicts_loop_spec initial.entries conflicts
    ⟨[], List.Pairwise.nil⟩ reconciled 0#usize scnt
    (fun _ _ h => by cases h)
    (fun c cand => (c, .Ok cand) ∈ initial.entries)
    (fun _ _ h => by cases h) (fun _ _ h => h) hrec
  have hrec_sound : ∀ c cand, (c, .Ok cand) ∈ reconciled.entries →
      Sos1CandidateSound inst HostFeasible c cand :=
    fun c cand h => hinit_s c cand (hrec_s c cand h).1
  have hrec_disj : ∀ c1 cand1 c2 cand2,
      (c1, .Ok cand1) ∈ reconciled.entries → (c2, .Ok cand2) ∈ reconciled.entries → c1 ≠ c2 →
      ∀ r, r ∈ cand1.relaxed_constraint_ids.entries → r ∉ cand2.relaxed_constraint_ids.entries := by
    intro c1 cd1 c2 cd2 h1 h2 hne r hr1 hr2
    have hconf_ne := (find_sos1_row_conflicts_spec hconf (hrec_s c1 cd1 h1).1 (hrec_s c2 cd2 h2).1
      hne hr1 hr2).1
    exact hconf_ne (hrec_s c1 cd1 h1).2
  rw [hvc.2.2.2.2.2.1, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨bcap, _, hok⟩
  cases bcap with
  | false =>
    rw [if_neg (by decide)] at hok
    rcases bind_eq_ok hok with ⟨om, hom, hok⟩
    unfold collections.OrderedMap.new at hok; simp only [bind_ok] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    unfold sos1_promotion.reject_sos1_for_id_exhaustion collections.OrderedMap.new
      collections.OrderedMap.iter at hom
    simp only [bind_ok] at hom
    have hno := reject_sos1_for_id_exhaustion_loop_no_ok reconciled.entries scnt
      ⟨[], List.Pairwise.nil⟩ om (fun _ h => by cases h) hom
    exact ⟨fun p hp pl hpl => absurd hpl (hno p hp pl),
      fun p hp _ _ pl _ hpl => absurd hpl (hno p hp pl),
      fun p hp pl hpl => absurd hpl (hno p hp pl),
      fun p hp pl hpl => absurd hpl (hno p hp pl),
      (fun _ h => by cases h),
      fun p hp pl hpl => absurd hpl (hno p hp pl),
      fun p hp pl hpl => absurd hpl (hno p hp pl)⟩
  | true =>
    rw [if_pos rfl] at hok
    unfold sos1_promotion.allocate_sos1_ids_and_bounds collections.OrderedMap.new
      collections.OrderedMap.iter at hok
    simp only [bind_ok] at hok
    rcases bind_eq_ok hok with ⟨pr, hpr, hok⟩
    rcases pr with ⟨entries1, tb1⟩
    simp only [uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp
    cases hnid : inst.next_constraint_id with
    | none =>
      rw [hnid] at hpr
      have hno := allocate_sos1_ids_and_bounds_loop_none reconciled.entries scnt
        ⟨[], List.Pairwise.nil⟩ entries1 ⟨[], List.Pairwise.nil⟩ tb1
        (fun _ h => by cases h) hpr
      have hall := allocate_sos1_ids_and_bounds_loop_spec inst HostFeasible reconciled.entries
        reconciled.sorted hrec_sound hrec_disj none scnt ⟨[], List.Pairwise.nil⟩ entries1
        ⟨[], List.Pairwise.nil⟩ tb1
        (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
        (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
        (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
        (fun _ h => by cases h) 0#u64
        (fun _ h => by cases h) (fun _ h => by cases h) hpr
      exact ⟨hall.1, hall.2.1, fun p hp pl hpl => absurd hpl (hno p hp pl),
        hall.2.2.2.1, hall.2.2.2.2.1, hall.2.2.2.2.2.1, hall.2.2.2.2.2.2⟩
    | some lo =>
      rw [hnid] at hpr
      have hall := allocate_sos1_ids_and_bounds_loop_spec inst HostFeasible reconciled.entries
        reconciled.sorted hrec_sound hrec_disj (some lo) scnt ⟨[], List.Pairwise.nil⟩ entries1
        ⟨[], List.Pairwise.nil⟩ tb1
        (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
        (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
        (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
        (fun _ h => by cases h) lo
        (fun raw hraw => by injection hraw with h; subst h; exact le_refl _)
        (fun _ h => by cases h) hpr
      exact ⟨hall.1, hall.2.1, fun p hp pl hpl => ⟨lo, rfl, hall.2.2.1 p hp pl hpl⟩,
        hall.2.2.2.1, hall.2.2.2.2.1, hall.2.2.2.2.2.1, hall.2.2.2.2.2.2⟩

/-! ## Section 3: Substitution-Aware SOS1 Reification (`reify_sos1_row`, `reify_sos1_requests`) -/

private theorem check_dependencies_loop_spec
    {vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)}
    {fvs : collections.OrderedMap id.VariableID ℚ}
    (l : List (id.VariableID × sos1.DependencyExpr))
    (hok : instance.check_dependencies_loop ratScalar l vars fvs = ok (.Ok ())) :
    ∀ p ∈ l,
      (∃ dv_s, (p.1, dv_s) ∈ vars.entries ∧ dv_s.kind = .Binary) ∧
      mapLookup p.1 fvs.entries = none ∧
      ∀ m, p.2 = .NonzeroIndicator m →
        ∃ dv_m, (m, dv_m) ∈ vars.entries ∧ dv_m.kind ≠ .Binary := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨sel_id, dep⟩
    unfold instance.check_dependencies_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    unfold collections.OrderedMap.get at hok
    simp only [variableID_raw_id, bind_ok] at hok
    cases hdv : mapLookup sel_id vars.entries with
    | none => rw [hdv] at hok; cases ok_eq_ok_iff.mp hok
    | some dv =>
      rw [hdv] at hok
      have hdv_mem := (mapLookup_eq_some_iff vars.sorted sel_id dv).mp hdv
      unfold decision_variable.DecisionVariable.impl.kind at hok
      simp only [bind_ok] at hok
      rcases kind_ne_binary_iff dv.kind with ⟨b, hb_eq, hb_iff⟩
      rw [hb_eq, bind_ok] at hok
      cases b with
      | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        rw [if_neg (by decide)] at hok
        have hdv_bin : dv.kind = .Binary := by
          by_contra hne; exact Bool.false_ne_true (hb_iff.mpr hne)
        unfold collections.OrderedMap.contains_key at hok
        simp only [variableID_raw_id, bind_ok] at hok
        cases hfv : mapLookup sel_id fvs.entries with
        | some _ => rw [hfv] at hok; simp at hok
        | none =>
          rw [hfv] at hok; simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at hok
          cases dep with
          | NonzeroIndicator src_id =>
            unfold sos1.DependencyExpr.source_variable at hok
            simp only [bind_ok] at hok
            cases hdv1 : mapLookup src_id vars.entries with
            | none => rw [hdv1] at hok; cases ok_eq_ok_iff.mp hok
            | some dv1 =>
              rw [hdv1] at hok
              dsimp only at hok
              have hdv1_mem := (mapLookup_eq_some_iff vars.sorted src_id dv1).mp hdv1
              rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
              have hb2_iff : b2 = true ↔ dv1.kind = .Binary := by
                unfold decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq at hb2
                cases hk : dv1.kind <;> rw [hk] at hb2 <;>
                  simp [decision_variable.Kind.read_discriminant] at hb2 ⊢ <;> exact hb2
              cases b2 with
              | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
              | false =>
                rw [if_neg (by decide)] at hok
                have hdv1_ne : dv1.kind ≠ .Binary := fun h => Bool.false_ne_true (hb2_iff.mpr h)
                have hrest := ih hok
                intro q hq
                rcases List.mem_cons.mp hq with rfl | hq'
                · refine ⟨⟨dv, hdv_mem, hdv_bin⟩, hfv, fun m hm => ?_⟩
                  injection hm with hm; subst hm; exact ⟨dv1, hdv1_mem, hdv1_ne⟩
                · exact hrest q hq'

private theorem check_linear_unfixed_loop_spec
    {fvs : collections.OrderedMap id.VariableID ℚ}
    (l : List (id.VariableID × ℚ))
    (hok : instance.check_linear_unfixed_loop l fvs = ok (.Ok ())) :
    ∀ p ∈ l, mapLookup p.1 fvs.entries = none := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨var_id, _⟩
    unfold instance.check_linear_unfixed_loop collections.MapIter.next
      collections.OrderedMap.contains_key at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hfv : mapLookup var_id fvs.entries with
    | some _ => rw [hfv] at hok; simp at hok
    | none =>
      rw [hfv] at hok; simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at hok
      intro q hq
      rcases List.mem_cons.mp hq with rfl | hq'
      · exact hfv
      · exact ih hok q hq'

private theorem check_constraints_unfixed_loop_spec
    {fvs : collections.OrderedMap id.VariableID ℚ}
    (l : List (id.ConstraintID × constraint.Constraint ℚ))
    (hok : instance.check_constraints_unfixed_loop ratScalar l fvs = ok (.Ok ())) :
    ∀ p ∈ l, ∀ t ∈ p.2.function.terms.entries, mapLookup t.1 fvs.entries = none := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨_, c⟩
    unfold instance.check_constraints_unfixed_loop collections.MapIter.next
      constraint.Constraint.impl.function at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨r, hr, hok⟩
    cases r with
    | Err _ =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok
      cases ok_eq_ok_iff.mp hok
    | Ok _ =>
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
      unfold instance.check_linear_unfixed linear.Linear.impl.terms
        collections.OrderedMap.iter at hr
      simp only [bind_ok] at hr
      have hc_ok := check_linear_unfixed_loop_spec c.function.terms.entries hr
      have hrest := ih hok
      intro q hq
      rcases List.mem_cons.mp hq with rfl | hq'
      · exact hc_ok
      · exact hrest q hq'

/-- Bipartite dependency invariant and unfixed-active-constraint invariant from `WellFormed inst`. -/
theorem wellFormed_fixed_and_dep_invariants {inst : instance.Instance ℚ} (hwf : WellFormed inst) :
    (∀ p ∈ inst.dependencies.entries,
      (∃ dv_s, (p.1, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary) ∧
      mapLookup p.1 inst.fixed_values.entries = none ∧
      ∀ m, p.2 = .NonzeroIndicator m →
        ∃ dv_m, (m, dv_m) ∈ inst.decision_variables.entries ∧ dv_m.kind ≠ .Binary) ∧
    (∀ p ∈ inst.constraints.entries, ∀ t ∈ p.2.function.terms.entries,
      mapLookup t.1 inst.fixed_values.entries = none) := by
  rcases hwf with ⟨_, _, _, _, _, _, ⟨reserved, hhost⟩, _⟩
  unfold instance.Instance.from_full_parts at hhost
  rcases bind_eq_ok hhost with ⟨r0, _, hhost⟩
  cases r0 with
  | Err _ => simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r1, _, hhost⟩
  cases r1 with
  | Err _ => simp only [bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r2, hr2, hhost⟩
  cases r2 with
  | Err _ => simp only [bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r3, _, hhost⟩
  cases r3 with
  | Err _ => simp only [bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r4, _, hhost⟩
  cases r4 with
  | Err _ => simp only [bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r5, _, hhost⟩
  cases r5 with
  | Err _ => simp only [bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r6, _, hhost⟩
  cases r6 with
  | Err _ => simp only [bind_ok, from_residual_err_eq] at hhost; cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  simp only [bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r7, hr7, hhost⟩
  cases r7 with
  | Err _ => cases ok_eq_ok_iff.mp hhost
  | Ok _ => ?_
  constructor
  · unfold instance.check_dependencies collections.OrderedMap.iter at hr2
    simp only [bind_ok] at hr2
    exact check_dependencies_loop_spec inst.dependencies.entries hr2
  · unfold instance.check_no_fixed_active at hr7
    rcases bind_eq_ok hr7 with ⟨a0, _, hr7⟩
    cases a0 with
    | Err _ => simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hr7; cases ok_eq_ok_iff.mp hr7
    | Ok _ => ?_
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hr7
    rcases bind_eq_ok hr7 with ⟨a1, ha1, hr7⟩
    cases a1 with
    | Err _ => simp only [bind_ok, from_residual_err_eq] at hr7; cases ok_eq_ok_iff.mp hr7
    | Ok _ => ?_
    unfold instance.check_constraints_unfixed collections.OrderedMap.iter at ha1
    simp only [bind_ok] at ha1
    exact check_constraints_unfixed_loop_spec inst.constraints.entries ha1

private theorem scalar_from_usize_loop_spec (n : Usize) (acc : ℚ) (i : Usize)
    (hi : i.val ≤ n.val) {res : ℚ}
    (hok : sos1_promotion.scalar_from_usize_loop ratScalar n acc 1 i = ok res) :
    res = acc + ((n.val - i.val : Nat) : ℚ) := by
  unfold sos1_promotion.scalar_from_usize_loop at hok
  by_cases hlt : i.val < n.val
  · have hlt_u : i < n := by rw [UScalar.lt_equiv]; exact hlt
    rw [if_pos hlt_u] at hok
    simp only [ratScalar_add_ref, bind_ok] at hok
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    have hrec := scalar_from_usize_loop_spec n (acc + 1) i1 (by omega) hok
    rw [hrec, hi1_val]
    have hsub : n.val - i.val = (n.val - (i.val + 1)) + 1 := by omega
    rw [hsub]; push_cast; ring
  · have hnot : ¬ (i < n) := by rw [UScalar.lt_equiv]; exact hlt
    rw [if_neg hnot] at hok
    have heq := ok_eq_ok_iff.mp hok; subst heq
    have : n.val - i.val = 0 := by omega
    rw [this]; simp
termination_by n.val - i.val
decreasing_by all_goals (dsimp only at *; omega)

private theorem scalar_from_usize_spec (n : Usize) {res : ℚ}
    (hok : sos1_promotion.scalar_from_usize ratScalar n = ok res) :
    res = (n.val : ℚ) := by
  unfold sos1_promotion.scalar_from_usize at hok
  simp only [ratScalar_zero, ratScalar_one, bind_ok] at hok
  have h := scalar_from_usize_loop_spec n 0 0#usize (Nat.zero_le _) hok
  simpa using h

private theorem collect_distinct_selectors_loop_spec
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (row_id : id.ConstraintID)
    (acc out : collections.OrderedSet id.VariableID)
    (hok : sos1_promotion.collect_distinct_selectors_loop ℚ l row_id acc = ok (.Ok out)) :
    ∀ s, s ∈ out.entries ↔ s ∈ acc.entries ∨
      ∃ m cl, (m, cl) ∈ l ∧ cl.selector_id m = ok s := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.collect_distinct_selectors_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp; subst hp
    intro s; simp
  | cons p rest ih =>
    rcases p with ⟨member, claim⟩
    unfold sos1_promotion.collect_distinct_selectors_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨vi, hvi, hok⟩
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨b, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedSet.insert at hins
    simp only [variableID_raw_id, bind_ok] at hins
    have hacc1_eq : acc1.entries = (setInsertList vi acc.entries).2 :=
      congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
    cases b with
    | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
    | true =>
      rw [if_pos rfl] at hok
      have hrec := ih acc1 hok
      intro s
      rw [hrec, hacc1_eq, setInsertList_mem_iff acc.sorted vi s]
      constructor
      · rintro ((rfl | ha) | ⟨m, cl, hm, hcl⟩)
        · exact Or.inr ⟨member, claim, List.mem_cons_self, hvi⟩
        · exact Or.inl ha
        · exact Or.inr ⟨m, cl, List.mem_cons_of_mem _ hm, hcl⟩
      · rintro (ha | ⟨m, cl, hm, hcl⟩)
        · exact Or.inl (Or.inr ha)
        · rcases List.mem_cons.mp hm with heq | hm'
          · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
            exact Or.inl (Or.inl (ok_eq_ok_iff.mp (hcl.symm.trans hvi)))
          · exact Or.inr ⟨m, cl, hm', hcl⟩

private theorem varid_ne_rat (a b : id.VariableID) :
    ∃ r : Bool,
      core.cmp.PartialEq.ne.trait_default id.VariableID.Insts.CoreCmpPartialEqVariableID a b = ok r ∧
      (r = true ↔ a ≠ b) := by
  unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
    id.VariableID.Insts.CoreCmpPartialEqVariableID
    id.VariableID.Insts.CoreCmpPartialEqVariableID.eq
  refine ⟨decide (¬ decide (a = b) = true), ?_, by simp⟩
  dsimp only; simp [Bind.bind, UScalar.eq_equiv]

private theorem coeff_or_zero_rat (f : linear.Linear ℚ) (v : id.VariableID) :
    sos1_promotion.coeff_or_zero ratScalar f v = ok ((mapLookup v f.terms.entries).getD 0) := by
  unfold sos1_promotion.coeff_or_zero linear.Linear.impl.terms collections.OrderedMap.get
  simp only [variableID_raw_id, bind_ok]
  cases mapLookup v f.terms.entries with
  | none => rfl
  | some c =>
    unfold coefficient.Coefficient.value
    simp only [ratScalar_clone, bind_ok]; rfl

private theorem terms_keys_eq_set_sos1_loop_spec
    (tl : List (id.VariableID × ℚ)) (sl : List id.VariableID)
    (hok : sos1_promotion.terms_keys_eq_set_sos1_loop tl sl = ok true) :
    tl.map Prod.fst = sl := by
  induction tl generalizing sl with
  | nil =>
    cases sl with
    | nil => rfl
    | cons _ _ =>
      unfold sos1_promotion.terms_keys_eq_set_sos1_loop collections.MapIter.next
        collections.SetIter.next at hok
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
      cases ok_eq_ok_iff.mp hok
  | cons p tre ih =>
    rcases p with ⟨tk, _⟩
    cases sl with
    | nil =>
      unfold sos1_promotion.terms_keys_eq_set_sos1_loop collections.MapIter.next
        collections.SetIter.next at hok
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
      cases ok_eq_ok_iff.mp hok
    | cons sk sre =>
      unfold sos1_promotion.terms_keys_eq_set_sos1_loop collections.MapIter.next
        collections.SetIter.next at hok
      simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
      rcases varid_ne_rat tk sk with ⟨b, hb_eq, hb_iff⟩
      rw [hb_eq, bind_ok] at hok
      cases b with
      | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        rw [if_neg (by decide)] at hok
        have htk : tk = sk := by by_contra hne; exact Bool.false_ne_true (hb_iff.mpr hne)
        subst htk
        simp only [List.map_cons, ih sre hok]

private theorem all_terms_eq_one_loop_spec
    (l : List (id.VariableID × ℚ))
    (hok : sos1_promotion.all_terms_eq_one_loop ratScalar l 1 = ok true) :
    ∀ p ∈ l, p.2 = 1 := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨v, c⟩
    unfold sos1_promotion.all_terms_eq_one_loop collections.MapIter.next
      coefficient.Coefficient.value at hok
    simp only [variableID_from_raw, ratScalar_eq_ref, bind_ok, uncurry_apply_pair] at hok
    by_cases hc : c = 1
    · subst hc; simp only [decide_true, ↓reduceIte] at hok
      intro q hq
      rcases List.mem_cons.mp hq with rfl | hq'
      · rfl
      · exact ih hok q hq'
    · simp only [hc, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
      cases ok_eq_ok_iff.mp hok

private theorem scan_sos1_cardinality_selectors_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (row_id : id.ConstraintID)
    (l : List id.VariableID)
    (acc_live out_live : collections.OrderedSet id.VariableID)
    (acc_ones out_ones : Usize)
    (hacc_bin : ∀ s ∈ acc_live.entries,
      ∃ dv, (s, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    (hok : sos1_promotion.scan_sos1_cardinality_selectors_loop ratScalar pvInst l view
      row_id 1 acc_live acc_ones = ok (.Ok (out_live, out_ones))) :
    (∀ s ∈ out_live.entries,
      ∃ dv, (s, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
    (∀ s, s ∈ out_live.entries ↔
      s ∈ acc_live.entries ∨ s ∈ l ∧ mapLookup s inst.fixed_values.entries = none) ∧
    (∀ s ∈ l,
      (∃ dv, (s, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
      ∀ v, mapLookup s inst.fixed_values.entries = some v → v = 0 ∨ v = 1) := by
  induction l generalizing acc_live acc_ones with
  | nil =>
    unfold sos1_promotion.scan_sos1_cardinality_selectors_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp
    rcases Prod.mk.inj hp with ⟨rfl, rfl⟩
    exact ⟨hacc_bin, fun s => by simp, fun _ h => by cases h⟩
  | cons var_id rest ih =>
    unfold sos1_promotion.scan_sos1_cardinality_selectors_loop collections.SetIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rw [hvc.1 var_id, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨is_bin, his_bin, hok⟩
    cases is_bin with
    | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
    | true =>
      rw [if_pos rfl] at hok
      have hdv_bin : ∃ dv, (var_id, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary := by
        cases hlu : mapLookup var_id inst.decision_variables.entries with
        | none => rw [hlu] at his_bin; cases ok_eq_ok_iff.mp his_bin
        | some dv =>
          rw [hlu] at his_bin
          unfold decision_variable.DecisionVariable.impl.kind at his_bin
          simp only [bind_ok] at his_bin
          refine ⟨dv, (mapLookup_eq_some_iff inst.decision_variables.sorted var_id dv).mp hlu, ?_⟩
          unfold decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq at his_bin
          cases hk : dv.kind <;> rw [hk] at his_bin <;>
            simp [decision_variable.Kind.read_discriminant] at his_bin ⊢
      rw [hvc.2.1 var_id, bind_ok] at hok
      cases hfv : mapLookup var_id inst.fixed_values.entries with
      | none =>
        rw [hfv] at hok
        rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
        rcases ins with ⟨_, live1⟩
        simp only [uncurry_apply_pair] at hok
        unfold collections.OrderedSet.insert at hins
        simp only [variableID_raw_id, bind_ok] at hins
        have hlive1_eq : live1.entries = (setInsertList var_id acc_live.entries).2 :=
          congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
        have hlive1_bin : ∀ s ∈ live1.entries,
            ∃ dv, (s, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary := by
          intro s hs; rw [hlive1_eq, setInsertList_mem_iff acc_live.sorted var_id s] at hs
          rcases hs with rfl | hs'
          · exact hdv_bin
          · exact hacc_bin s hs'
        rcases ih live1 acc_ones hlive1_bin hok with ⟨hout_bin, hout_iff, hrest_info⟩
        refine ⟨hout_bin, fun s => ?_, fun s hs => ?_⟩
        · rw [hout_iff, hlive1_eq, setInsertList_mem_iff acc_live.sorted var_id s]
          constructor
          · rintro ((rfl | ha) | ⟨hr, hn⟩)
            · exact Or.inr ⟨List.mem_cons_self, hfv⟩
            · exact Or.inl ha
            · exact Or.inr ⟨List.mem_cons_of_mem _ hr, hn⟩
          · rintro (ha | ⟨hm, hn⟩)
            · exact Or.inl (Or.inr ha)
            · rcases List.mem_cons.mp hm with rfl | hr
              · exact Or.inl (Or.inl rfl)
              · exact Or.inr ⟨hr, hn⟩
        · rcases List.mem_cons.mp hs with rfl | hs'
          · exact ⟨hdv_bin, fun v hv => by rw [hfv] at hv; cases hv⟩
          · exact hrest_info s hs'
      | some val =>
        rw [hfv] at hok
        simp only [ratScalar_is_zero, bind_ok] at hok
        by_cases hz : val = 0
        · subst hz; simp only [decide_true, ↓reduceIte] at hok
          rcases ih acc_live acc_ones hacc_bin hok with ⟨hout_bin, hout_iff, hrest_info⟩
          refine ⟨hout_bin, fun s => ?_, fun s hs => ?_⟩
          · rw [hout_iff]; constructor
            · rintro (ha | ⟨hr, hn⟩); exact Or.inl ha; exact Or.inr ⟨List.mem_cons_of_mem _ hr, hn⟩
            · rintro (ha | ⟨hm, hn⟩)
              · exact Or.inl ha
              · rcases List.mem_cons.mp hm with rfl | hr
                · rw [hfv] at hn; cases hn
                · exact Or.inr ⟨hr, hn⟩
          · rcases List.mem_cons.mp hs with rfl | hs'
            · exact ⟨hdv_bin, fun v hv => by rw [hfv] at hv; injection hv with h; exact Or.inl h.symm⟩
            · exact hrest_info s hs'
        · simp only [hz, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_eq_ref, bind_ok] at hok
          by_cases h1 : val = 1
          · subst h1; simp only [decide_true, ↓reduceIte] at hok
            rcases bind_eq_ok hok with ⟨ones1, _, hok⟩
            rcases ih acc_live ones1 hacc_bin hok with ⟨hout_bin, hout_iff, hrest_info⟩
            refine ⟨hout_bin, fun s => ?_, fun s hs => ?_⟩
            · rw [hout_iff]; constructor
              · rintro (ha | ⟨hr, hn⟩); exact Or.inl ha; exact Or.inr ⟨List.mem_cons_of_mem _ hr, hn⟩
              · rintro (ha | ⟨hm, hn⟩)
                · exact Or.inl ha
                · rcases List.mem_cons.mp hm with rfl | hr
                  · rw [hfv] at hn; cases hn
                  · exact Or.inr ⟨hr, hn⟩
            · rcases List.mem_cons.mp hs with rfl | hs'
              · exact ⟨hdv_bin, fun v hv => by rw [hfv] at hv; injection hv with h; exact Or.inr h.symm⟩
              · exact hrest_info s hs'
          · simp only [h1, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
            cases ok_eq_ok_iff.mp hok

private theorem all_terms_neg_on_var_loop_spec
    (l : List (id.VariableID × ℚ)) (target : id.VariableID)
    (hok : sos1_promotion.all_terms_neg_on_var_loop ratScalar l target 0 = ok true) :
    ∀ p ∈ l, p.1 = target ∧ p.2 < 0 := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨v, c⟩
    unfold sos1_promotion.all_terms_neg_on_var_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases varid_ne_rat v target with ⟨b, hb_eq, hb_iff⟩
    rw [hb_eq, bind_ok] at hok
    cases b with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      rw [if_neg (by decide)] at hok
      have hv : v = target := by by_contra hne; exact Bool.false_ne_true (hb_iff.mpr hne)
      unfold coefficient.Coefficient.value at hok
      simp only [ratScalar_lt_ref, bind_ok] at hok
      by_cases hlt : c < 0
      · simp only [hlt, decide_true, ↓reduceIte] at hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'
        · exact ⟨hv, hlt⟩
        · exact ih hok q hq'
      · simp only [hlt, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        cases ok_eq_ok_iff.mp hok

private theorem evalTerms_only_target {l : List (id.VariableID × ℚ)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (target : id.VariableID)
    (hall : ∀ p ∈ l, p.1 = target) (x : Assignment) :
    (l.map (fun p => p.2 * x p.1)).sum = (mapLookup target l).getD 0 * x target := by
  cases l with
  | nil => simp [mapLookup]
  | cons p rest =>
    rcases p with ⟨v, c⟩
    have hv : v = target := hall (v, c) List.mem_cons_self
    subst hv
    rcases List.pairwise_cons.mp hs with ⟨hhd, _⟩
    cases rest with
    | nil => simp [mapLookup]
    | cons q _ =>
      exfalso
      have hq : q.1 = v := hall q (List.mem_cons_of_mem _ List.mem_cons_self)
      have hlt := hhd q List.mem_cons_self
      rw [hq] at hlt; exact Nat.lt_irrefl _ hlt

private theorem check_substituted_link_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    {link_id : Option id.ConstraintID} {y : id.VariableID}
    (hy_bin : ∃ dv, (y, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    {res : sos1_promotion.SubLinkCheck ℚ}
    (hok : sos1_promotion.check_substituted_link ratScalar pvInst view link_id y exactTol = ok res) :
    (∀ cid, res = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (res = .Ok true →
      (mapLookup y inst.fixed_values.entries = none) ∧
      ∀ x, FullFeasible inst x → x y = 1) := by
  unfold sos1_promotion.check_substituted_link at hok
  cases link_id with
  | none =>
    have h := ok_eq_ok_iff.mp hok; subst h
    exact ⟨(fun _ hc => by cases hc), (fun hc => by cases hc)⟩
  | some cid =>
    rcases bind_eq_ok hok with ⟨rrl, hrrl, hok⟩
    cases rrl with
    | Missing => have h := ok_eq_ok_iff.mp hok; subst h; exact ⟨(fun _ hc => by cases hc), (fun hc => by cases hc)⟩
    | NonLinear _ => have h := ok_eq_ok_iff.mp hok; subst h; exact ⟨(fun _ hc => by cases hc), (fun hc => by cases hc)⟩
    | Linear c =>
      have hc_mem : (cid, c) ∈ inst.constraints.entries := by
        have hvc_c := hvc.2.2.2.1 cid
        cases hlu : mapLookup cid inst.constraints.entries with
        | none =>
          rw [hlu] at hvc_c
          rcases hvc_c with h1 | ⟨_, h2⟩ <;> rw [hrrl] at * <;> cases ok_eq_ok_iff.mp ‹_›
        | some c0 =>
          rw [hlu] at hvc_c; rw [hrrl] at hvc_c
          have hc_eq := ok_eq_ok_iff.mp hvc_c; injection hc_eq with hc_eq; subst c
          exact (mapLookup_eq_some_iff inst.constraints.sorted cid c0).mp hlu
      unfold constraint.Constraint.impl.equality at hok
      simp only [bind_ok] at hok
      rcases equality_ne_le_zero_spec c.equality with ⟨b, hb_eq, hb_iff⟩
      rw [hb_eq, bind_ok] at hok
      cases b with
      | true => rw [if_pos rfl] at hok; have h := ok_eq_ok_iff.mp hok; subst h; exact ⟨(fun _ hc => by cases hc), (fun hc => by cases hc)⟩
      | false =>
        rw [if_neg (by decide)] at hok
        have hc_eq : c.equality = .LessThanOrEqualToZero := by
          by_contra hne; exact Bool.false_ne_true (hb_iff.mpr hne)
        unfold constraint.Constraint.impl.function linear.Linear.impl.terms at hok
        simp only [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨b1, hb1, hok⟩
        cases b1 with
        | false => rw [if_neg (by decide)] at hok; have h := ok_eq_ok_iff.mp hok; subst h; exact ⟨(fun _ hc => by cases hc), (fun hc => by cases hc)⟩
        | true =>
          rw [if_pos rfl] at hok
          unfold sos1_promotion.all_terms_neg_on_var collections.OrderedMap.iter at hb1
          simp only [ratScalar_zero, bind_ok] at hb1
          have hneg_all := all_terms_neg_on_var_loop_spec c.function.terms.entries y hb1
          unfold linear.Linear.constant_term at hok
          rw [bind_ok, coeff_or_zero_rat, bind_ok] at hok
          set coeff_y : ℚ := (mapLookup y c.function.terms.entries).getD 0
          unfold tolerance.Tolerance.impl.eps at hok
          simp only [ratScalar_add_ref, ratScalar_lt_ref, exactTol, bind_ok] at hok
          have hcoeff_le0 : coeff_y ≤ 0 := by
            dsimp only [coeff_y]
            cases hlu : mapLookup y c.function.terms.entries with
            | none => simp
            | some cy =>
              have hmem := (mapLookup_eq_some_iff c.function.terms.sorted y cy).mp hlu
              exact le_of_lt (hneg_all (y, cy) hmem).2
          have heval_c : ∀ x, evalLinear c.function x = coeff_y * x y + c.function.constant := by
            intro x; unfold evalLinear
            rw [evalTerms_only_target c.function.terms.sorted y (fun p hp => (hneg_all p hp).1) x]
          by_cases hsum : (0 : ℚ) < c.function.constant + coeff_y
          · simp only [hsum, decide_true, ↓reduceIte] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr
            refine ⟨fun _ _ x hf => ?_, fun hc => by cases hc⟩
            have hch := hf.2.2.2.1 (cid, c) hc_mem
            simp only [ConstraintHolds, EqualityHolds, hc_eq, heval_c] at hch
            rcases hy_bin with ⟨dv, hdv, hbk⟩
            have hd := hf.1 (y, dv) hdv
            simp only [DomainHolds, hbk] at hd
            rcases hd.1 with h | h <;> rw [h] at hch <;> linarith
          · simp only [hsum, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr
            refine ⟨(fun _ hc => by cases hc), fun htrue => ?_⟩
            have hct : (0 : ℚ) < c.function.constant := of_decide_eq_true (by injection htrue)
            have hcoeff_neg : coeff_y < 0 := by linarith
            have hy_unfixed : mapLookup y inst.fixed_values.entries = none := by
              cases hlu : mapLookup y c.function.terms.entries with
              | none => simp [coeff_y, hlu] at hcoeff_neg
              | some cy =>
                have hmem := (mapLookup_eq_some_iff c.function.terms.sorted y cy).mp hlu
                exact (wellFormed_fixed_and_dep_invariants hwf).2 (cid, c) hc_mem (y, cy) hmem
            refine ⟨hy_unfixed, fun x hf => ?_⟩
            have hch := hf.2.2.2.1 (cid, c) hc_mem
            simp only [ConstraintHolds, EqualityHolds, hc_eq, heval_c] at hch
            rcases hy_bin with ⟨dv, hdv, hbk⟩
            have hd := hf.1 (y, dv) hdv
            simp only [DomainHolds, hbk] at hd
            rcases hd.1 with h0 | h1
            · rw [h0] at hch; linarith
            · exact h1

private theorem all_terms_in_pair_loop_spec
    (l : List (id.VariableID × ℚ)) (a b : id.VariableID)
    (hok : sos1_promotion.all_terms_in_pair_loop l a b = ok true) :
    ∀ p ∈ l, p.1 = a ∨ p.1 = b := by
  induction l with
  | nil => intro _ h; cases h
  | cons p rest ih =>
    rcases p with ⟨v, _⟩
    unfold sos1_promotion.all_terms_in_pair_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases varid_ne_rat v a with ⟨b1, hb1_eq, hb1_iff⟩
    rw [hb1_eq, bind_ok] at hok
    cases b1 with
    | false =>
      rw [if_neg (by decide)] at hok
      have hva : v = a := by by_contra hne; exact Bool.false_ne_true (hb1_iff.mpr hne)
      intro q hq
      rcases List.mem_cons.mp hq with rfl | hq'
      · exact Or.inl hva
      · exact ih hok q hq'
    | true =>
      rw [if_pos rfl] at hok
      rcases varid_ne_rat v b with ⟨b2, hb2_eq, hb2_iff⟩
      rw [hb2_eq, bind_ok] at hok
      cases b2 with
      | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        rw [if_neg (by decide)] at hok
        have hvb : v = b := by by_contra hne; exact Bool.false_ne_true (hb2_iff.mpr hne)
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'
        · exact Or.inr hvb
        · exact ih hok q hq'

private theorem evalTerms_in_pair_at_zero {l : List (id.VariableID × ℚ)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (a b : id.VariableID)
    (hall : ∀ p ∈ l, p.1 = a ∨ p.1 = b) (x : Assignment) (hxb : x b = 0) :
    (l.map (fun p => p.2 * x p.1)).sum = (mapLookup a l).getD 0 * x a := by
  induction l with
  | nil => simp [mapLookup]
  | cons p rest ih =>
    rcases p with ⟨v, c⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    have hrest : ∀ q ∈ rest, q.1 = a ∨ q.1 = b := fun q hq => hall q (List.mem_cons_of_mem _ hq)
    simp only [List.map_cons, List.sum_cons, mapLookup]
    rcases hall (v, c) List.mem_cons_self with rfl | rfl
    · simp only [↓reduceIte, Option.getD_some]
      have ha_not_in : mapLookup v rest = none :=
        (mapLookup_eq_none_iff htl v).mpr (fun q hq => Nat.lt_irrefl _ (hhd (v, q) hq))
      rw [ih htl hrest, ha_not_in]; simp
    · by_cases hba : v = a
      · subst hba; simp only [↓reduceIte, Option.getD_some, hxb, mul_zero, zero_add]
        have ha_not_in : mapLookup v rest = none :=
          (mapLookup_eq_none_iff htl v).mpr (fun q hq => Nat.lt_irrefl _ (hhd (v, q) hq))
        rw [ih htl hrest, ha_not_in]; simp
      · simp only [hba, ↓reduceIte, hxb, mul_zero, zero_add]
        rw [ih htl hrest]
        by_cases hlt : a.val < v.val
        · simp only [hlt, ↓reduceIte]
          have ha_none : mapLookup a rest = none :=
            (mapLookup_eq_none_iff htl a).mpr (fun q hq =>
              Nat.lt_irrefl _ (Nat.lt_trans hlt (hhd (a, q) hq)))
          rw [ha_none]
        · simp only [hlt, ↓reduceIte]

private theorem check_off_link_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {link_id : Option id.ConstraintID} {x_id y_id : id.VariableID}
    {pos0 neg0 pos1 neg1 : Bool}
    (hpos0 : pos0 = true → ∀ x, FullFeasible inst x → x y_id = 0 → x x_id ≤ 0)
    (hneg0 : neg0 = true → ∀ x, FullFeasible inst x → x y_id = 0 → 0 ≤ x x_id)
    (hok : sos1_promotion.check_off_link ratScalar pvInst view link_id x_id y_id exactTol pos0 neg0 =
      ok (pos1, neg1)) :
    (pos1 = true → ∀ x, FullFeasible inst x → x y_id = 0 → x x_id ≤ 0) ∧
    (neg1 = true → ∀ x, FullFeasible inst x → x y_id = 0 → 0 ≤ x x_id) := by
  unfold sos1_promotion.check_off_link at hok
  cases link_id with
  | none =>
    rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩; exact ⟨hpos0, hneg0⟩
  | some cid =>
    rcases bind_eq_ok hok with ⟨rrl, hrrl, hok⟩
    cases rrl with
    | Missing => rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩; exact ⟨hpos0, hneg0⟩
    | NonLinear _ => rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩; exact ⟨hpos0, hneg0⟩
    | Linear c =>
      have hc_mem : (cid, c) ∈ inst.constraints.entries := by
        have hvc_c := hvc.2.2.2.1 cid
        cases hlu : mapLookup cid inst.constraints.entries with
        | none =>
          rw [hlu] at hvc_c
          rcases hvc_c with h1 | ⟨_, h2⟩ <;> rw [hrrl] at * <;> cases ok_eq_ok_iff.mp ‹_›
        | some c0 =>
          rw [hlu] at hvc_c; rw [hrrl] at hvc_c
          have hc_eq := ok_eq_ok_iff.mp hvc_c; injection hc_eq with hc_eq; subst c
          exact (mapLookup_eq_some_iff inst.constraints.sorted cid c0).mp hlu
      unfold constraint.Constraint.impl.equality at hok
      simp only [bind_ok] at hok
      rcases equality_ne_le_zero_spec c.equality with ⟨b, hb_eq, hb_iff⟩
      rw [hb_eq, bind_ok] at hok
      cases b with
      | true => rw [if_pos rfl] at hok; rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩; exact ⟨hpos0, hneg0⟩
      | false =>
        rw [if_neg (by decide)] at hok
        have hc_eq : c.equality = .LessThanOrEqualToZero := by
          by_contra hne; exact Bool.false_ne_true (hb_iff.mpr hne)
        unfold constraint.Constraint.impl.function linear.Linear.constant_term at hok
        simp only [ratScalar_is_zero, bind_ok] at hok
        by_cases hcz : c.function.constant = 0
        · simp only [hcz, decide_true, ↓reduceIte] at hok
          unfold linear.Linear.impl.terms at hok; simp only [bind_ok] at hok
          rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
          cases b2 with
          | false => rw [if_neg (by decide)] at hok; rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩; exact ⟨hpos0, hneg0⟩
          | true =>
            rw [if_pos rfl] at hok
            unfold sos1_promotion.all_terms_in_pair collections.OrderedMap.iter at hb2
            simp only [bind_ok] at hb2
            have hpair := all_terms_in_pair_loop_spec c.function.terms.entries x_id y_id hb2
            rw [coeff_or_zero_rat, bind_ok] at hok
            set res_c : ℚ := (mapLookup x_id c.function.terms.entries).getD 0
            unfold tolerance.Tolerance.impl.eps at hok
            simp only [exactTol, ratScalar_lt_ref, ratScalar_neg_ref, bind_ok] at hok
            have heval_le : ∀ x, FullFeasible inst x → x y_id = 0 → res_c * x x_id ≤ 0 := by
              intro x hf hy0
              have hch := hf.2.2.2.1 (cid, c) hc_mem
              simp only [ConstraintHolds, EqualityHolds, hc_eq, evalLinear, hcz, add_zero] at hch
              rw [evalTerms_in_pair_at_zero c.function.terms.sorted x_id y_id hpair x hy0] at hch
              exact hch
            rcases bind_eq_ok hok with ⟨pos1', hpos1', hok⟩
            have hpos1'_spec : pos1' = true → ∀ x, FullFeasible inst x → x y_id = 0 → x x_id ≤ 0 := by
              by_cases hgt : (0 : ℚ) < res_c
              · simp only [hgt, decide_true, ↓reduceIte] at hpos1'
                intro _ x hf hy0
                have hmul := heval_le x hf hy0
                nlinarith
              · simp only [hgt, decide_false, Bool.false_eq_true, ↓reduceIte] at hpos1'
                rw [← ok_eq_ok_iff.mp hpos1']; exact hpos0
            by_cases hneg : (0 : ℚ) < -res_c
            · simp only [hneg, decide_true, ↓reduceIte] at hok
              rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩
              refine ⟨hpos1'_spec, fun _ x hf hy0 => ?_⟩
              have hmul := heval_le x hf hy0
              nlinarith
            · simp only [hneg, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
              rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩
              exact ⟨hpos1'_spec, hneg0⟩
        · simp only [hcz, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
          rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩; exact ⟨hpos0, hneg0⟩

private theorem off_implies_zero_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {x_id y_id : id.VariableID} {ul ll : Option id.ConstraintID}
    (hok : sos1_promotion.off_implies_zero ratScalar pvInst view x_id y_id ul ll exactTol = ok true) :
    (∃ dv, (x_id, dv) ∈ inst.decision_variables.entries) ∧
    ∀ x, FullFeasible inst x → x y_id = 0 → x x_id = 0 := by
  unfold sos1_promotion.off_implies_zero at hok
  rw [hvc.1 x_id, bind_ok] at hok
  cases hdv : mapLookup x_id inst.decision_variables.entries with
  | none => rw [hdv] at hok; cases ok_eq_ok_iff.mp hok
  | some dv =>
    rw [hdv] at hok; dsimp only at hok
    have hdv_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted x_id dv).mp hdv
    rcases hvc.2.2.1.1 x_id with ⟨bdep, hbdep⟩
    rw [hbdep, bind_ok] at hok
    cases bdep with
    | true => simp only [↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte] at hok
      unfold decision_variable.DecisionVariable.impl.kind at hok
      simp only [bind_ok] at hok
      rcases bind_eq_ok hok with ⟨b1, hb1, hok⟩
      cases b1 with
      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
      | true =>
        rw [if_pos rfl] at hok
        have hdom_bound : ∀ x, FullFeasible inst x → BoundHolds dv.bound (x x_id) := by
          intro x hf
          have hd := hf.1 (x_id, dv) hdv_mem
          cases hk : dv.kind <;> rw [hk] at hb1 <;>
            simp [DomainHolds, hk] at hd hb1
          · exact hd.2
          · exact hd.2
        unfold decision_variable.DecisionVariable.impl.bound at hok
        simp only [ratScalar_zero, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨pos0, hpos0, hok⟩
        rcases bind_eq_ok hok with ⟨neg0, hneg0, hok⟩
        have hp0 : pos0 = true → ∀ x, FullFeasible inst x → x y_id = 0 → x x_id ≤ 0 := by
          intro htr x hf _
          unfold sos1_promotion.bound_upper_le_zero at hpos0
          rw [bound_impl_upper_rat, bind_ok] at hpos0
          cases hu : dv.bound.upper with
          | none => rw [hu] at hpos0; rw [← ok_eq_ok_iff.mp hpos0] at htr; cases htr
          | some u =>
            rw [hu] at hpos0; simp only [ratScalar_le_ref] at hpos0
            have hu_le : u ≤ 0 := of_decide_eq_true (by rw [← htr]; exact ok_eq_ok_iff.mp hpos0)
            have hbh := (hdom_bound x hf).2; simp [hu] at hbh; linarith
        have hn0 : neg0 = true → ∀ x, FullFeasible inst x → x y_id = 0 → 0 ≤ x x_id := by
          intro htr x hf _
          unfold sos1_promotion.bound_lower_ge_zero at hneg0
          rw [bound_impl_lower_rat, bind_ok] at hneg0
          cases hl : dv.bound.lower with
          | none => rw [hl] at hneg0; rw [← ok_eq_ok_iff.mp hneg0] at htr; cases htr
          | some l =>
            rw [hl] at hneg0; simp only [ratScalar_le_ref] at hneg0
            have hl_ge : 0 ≤ l := of_decide_eq_true (by rw [← htr]; exact ok_eq_ok_iff.mp hneg0)
            have hbh := (hdom_bound x hf).1; simp [hl] at hbh; linarith
        rcases bind_eq_ok hok with ⟨pr1, hpr1, hok⟩
        rcases pr1 with ⟨pos1, neg1⟩
        simp only [uncurry_apply_pair] at hok
        rcases check_off_link_spec pvInst view inst hvc hp0 hn0 hpr1 with ⟨hp1, hn1⟩
        rcases bind_eq_ok hok with ⟨pr2, hpr2, hok⟩
        rcases pr2 with ⟨pos2, neg2⟩
        simp only [uncurry_apply_pair] at hok
        rcases check_off_link_spec pvInst view inst hvc hp1 hn1 hpr2 with ⟨hp2, hn2⟩
        cases pos2 with
        | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
        | true =>
          rw [if_pos rfl] at hok
          have hneg2 : neg2 = true := ok_eq_ok_iff.mp hok
          refine ⟨⟨dv, hdv_mem⟩, fun x hf hy0 => ?_⟩
          linarith [hp2 rfl x hf hy0, hn2 hneg2 x hf hy0]

private theorem selector_lower_is_one_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) {y : id.VariableID}
    (hy_bin : ∃ dv, (y, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    (hok : sos1_promotion.selector_lower_is_one ratScalar pvInst view y 1 = ok true) :
    ∀ x, FullFeasible inst x → x y = 1 := by
  unfold sos1_promotion.selector_lower_is_one at hok
  rw [hvc.1 y, bind_ok] at hok
  cases hlu : mapLookup y inst.decision_variables.entries with
  | none => rw [hlu] at hok; cases ok_eq_ok_iff.mp hok
  | some dv =>
    rw [hlu] at hok; dsimp only at hok
    unfold decision_variable.DecisionVariable.impl.bound at hok
    rw [bind_ok, bound_impl_lower_rat, bind_ok] at hok
    cases hl : dv.bound.lower with
    | none => rw [hl] at hok; cases ok_eq_ok_iff.mp hok
    | some lo =>
      rw [hl] at hok; simp only [ratScalar_eq_ref] at hok
      have hlo : lo = 1 := of_decide_eq_true (ok_eq_ok_iff.mp hok)
      intro x hf
      rcases hy_bin with ⟨dv0, hdv0, hbk⟩
      have hdv_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted y dv).mp hlu
      have : dv0 = dv := orderedMap_val_eq inst.decision_variables hdv0 hdv_mem
      subst dv0
      have hd := hf.1 (y, dv) hdv_mem
      simp only [DomainHolds, hbk, BoundHolds, hl, hlo] at hd
      rcases hd.1 with h0 | h1
      · linarith [hd.2.1]
      · exact h1

private theorem is_fixed_equal_to_iff {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (v : id.VariableID) (target : ℚ) :
    ∃ b : Bool, sos1_promotion.is_fixed_equal_to ratScalar pvInst view v target = ok b ∧
      (b = true ↔ mapLookup v inst.fixed_values.entries = some target) := by
  unfold sos1_promotion.is_fixed_equal_to
  rw [hvc.2.1 v, bind_ok]
  cases hlu : mapLookup v inst.fixed_values.entries with
  | none => exact ⟨false, rfl, by simp⟩
  | some val =>
    simp only [ratScalar_eq_ref]
    exact ⟨decide (val = target), rfl, by simp⟩

set_option maxHeartbeats 400000 in
private theorem scan_sos1_reify_claims_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst) (row_id : id.ConstraintID)
    (live : collections.OrderedSet id.VariableID)
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hl_sel : ∀ p ∈ l, ∀ y, p.2.selector_id p.1 = ok y →
      (∃ dv, (y, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
      (y ∈ live.entries ↔ mapLookup y inst.fixed_values.entries = none) ∧
      (∀ v, mapLookup y inst.fixed_values.entries = some v → v = 0 ∨ v = 1))
    (acc_red : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (acc_forced : collections.OrderedSet id.VariableID)
    (acc_off : alloc.vec.Vec (id.VariableID × id.VariableID))
    (hacc_forced : ∀ y ∈ acc_forced.entries,
      y ∈ live.entries ∧ ∀ x, FullFeasible inst x → x y = 1)
    (hacc_off : ∀ p ∈ acc_off.val,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      mapLookup p.2 inst.fixed_values.entries ≠ some 1 ∧
      (p.2 ∈ live.entries ∨ mapLookup p.2 inst.fixed_values.entries = some 0) ∧
      ∀ x, FullFeasible inst x → x p.2 = 0 → x p.1 = 0)
    {res : sos1_promotion.ScanSos1ClaimsResult ℚ}
    (hok : sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst l view row_id live exactTol
      0 1 acc_red acc_forced acc_off = ok res) :
    (∀ cid, res = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ red forced off, res = .Ok red forced off →
      (∀ y ∈ forced.entries, y ∈ live.entries ∧ ∀ x, FullFeasible inst x → x y = 1) ∧
      (∀ p ∈ off.val,
        (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
        mapLookup p.2 inst.fixed_values.entries ≠ some 1 ∧
        (p.2 ∈ live.entries ∨ mapLookup p.2 inst.fixed_values.entries = some 0) ∧
        ∀ x, FullFeasible inst x → x p.2 = 0 → x p.1 = 0)) := by
  induction l generalizing acc_red acc_forced acc_off with
  | nil =>
    unfold sos1_promotion.scan_sos1_reify_claims_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    refine ⟨(fun _ hc => by cases hc), fun r f o h => ?_⟩
    injection h with h1 h2 h3; subst h1; subst h2; subst h3
    exact ⟨hacc_forced, hacc_off⟩
  | cons p rest ih =>
    rcases p with ⟨x_id, claim⟩
    have hrest_sel : ∀ q ∈ rest, ∀ y, q.2.selector_id q.1 = ok y →
        (∃ dv, (y, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
        (y ∈ live.entries ↔ mapLookup y inst.fixed_values.entries = none) ∧
        (∀ v, mapLookup y inst.fixed_values.entries = some v → v = 0 ∨ v = 1) :=
      fun q hq => hl_sel q (List.mem_cons_of_mem _ hq)
    unfold sos1_promotion.scan_sos1_reify_claims_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨y, hy_eq, hok⟩
    rcases hl_sel (x_id, claim) List.mem_cons_self y hy_eq with ⟨hy_bin, hy_live_iff, hy_fv_01⟩
    rw [hvc.2.1 x_id, bind_ok] at hok
    unfold collections.OrderedSet.contains at hok
    simp only [variableID_raw_id, bind_ok] at hok
    -- Shared tactic for the post-`if live.contains y` `match claim.linked_selector` tail
    -- (identical in both `y ∈ live` and `y ∉ live` branches).
    have hrun_tail :
        ∀ (red1 : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
          (forced1 : collections.OrderedSet id.VariableID),
          (∀ z ∈ forced1.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1) →
          (∀ (ul ll : Option id.ConstraintID)
            (slc : sos1_promotion.SubLinkCheck ℚ) (force_y : Bool),
            sos1_promotion.check_substituted_link ratScalar pvInst view ul y exactTol = ok (.Ok force_y) →
            ∀ (forced2 : collections.OrderedSet id.VariableID),
            (if force_y = true then do
              let (_, forced3) ← collections.OrderedSet.insert id.VariableID.Insts.Ommx_coreIdIdKey forced1 y
              ok forced3
            else ok forced1) = ok forced2 →
            ∀ z ∈ forced2.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1) := by
      intro _ forced1 hf1 ul _ _ force_y hslc forced2 hforced2
      have ⟨_, hslc_ok⟩ := check_substituted_link_spec pvInst view inst hvc hwf hy_bin hslc
      cases force_y with
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte] at hforced2
        rw [← ok_eq_ok_iff.mp hforced2]; exact hf1
      | true =>
        simp only [↓reduceIte] at hforced2
        rcases hslc_ok rfl with ⟨hy_unfix, hy_one⟩
        unfold collections.OrderedSet.insert at hforced2
        simp only [variableID_raw_id, bind_ok] at hforced2
        have hf2_eq : forced2.entries = (setInsertList y forced1.entries).2 :=
          congrArg (·.entries) (ok_eq_ok_iff.mp hforced2).symm
        intro z hz; rw [hf2_eq, setInsertList_mem_iff forced1.sorted y z] at hz
        rcases hz with rfl | hz'
        · exact ⟨hy_live_iff.mpr hy_unfix, hy_one⟩
        · exact hf1 z hz'
    -- Solve either branch given `(red1, forced1, hf1, hsub)` via local tactic:
    have hsolve_branch :
        ∀ (red1 : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
          (forced1 : collections.OrderedSet id.VariableID),
          (∀ z ∈ forced1.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1) →
          (∀ (ul ll : Option id.ConstraintID),
            sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
              0 1 red1 forced1 acc_off = ok res →
            (∀ cid, res = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
            (∀ red forced off, res = .Ok red forced off →
              (∀ z ∈ forced.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1) ∧
              (∀ q ∈ off.val,
                (∃ dv, (q.1, dv) ∈ inst.decision_variables.entries) ∧
                mapLookup q.2 inst.fixed_values.entries ≠ some 1 ∧
                (q.2 ∈ live.entries ∨ mapLookup q.2 inst.fixed_values.entries = some 0) ∧
                ∀ x, FullFeasible inst x → x q.2 = 0 → x q.1 = 0))) :=
      fun red1 forced1 hf1 _ _ h => ih hrest_sel red1 forced1 acc_off hf1 hacc_off h
    clear hsolve_branch
    -- Compute `(red1, forced1)` before handling the shared `claim.linked_selector` tail:
    have hpre :
        ((∀ cid, res = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
         (∀ red forced off, res = .Ok red forced off →
           (∀ z ∈ forced.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1) ∧
           (∀ q ∈ off.val,
             (∃ dv, (q.1, dv) ∈ inst.decision_variables.entries) ∧
             mapLookup q.2 inst.fixed_values.entries ≠ some 1 ∧
             (q.2 ∈ live.entries ∨ mapLookup q.2 inst.fixed_values.entries = some 0) ∧
             ∀ x, FullFeasible inst x → x q.2 = 0 → x q.1 = 0))) ∨
        ∃ (red1 : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
          (forced1 : collections.OrderedSet id.VariableID),
          (∀ z ∈ forced1.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1) ∧
          ∃ (o3 : Option (id.VariableID × Option id.ConstraintID × Option id.ConstraintID)),
          claim.linked_selector = ok o3 ∧
          (match o3 with
           | none =>
             sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
               0 1 red1 forced1 acc_off = ok res
           | some (_, upper_link, lower_link) =>
             if (mapLookup x_id inst.fixed_values.entries).isSome = true then
               ∃ slc, sos1_promotion.check_substituted_link ratScalar pvInst view upper_link y exactTol = ok slc ∧
                 match slc with
                 | .Infeasible cid => res = .Infeasible cid
                 | .Rejected e => res = .Rejected e
                 | .Ok force_y =>
                   ∃ forced2,
                     (if force_y = true then do
                       let (_, forced3) ← collections.OrderedSet.insert id.VariableID.Insts.Ommx_coreIdIdKey forced1 y
                       ok forced3
                     else ok forced1) = ok forced2 ∧
                     ∃ slc1, sos1_promotion.check_substituted_link ratScalar pvInst view lower_link y exactTol = ok slc1 ∧
                       match slc1 with
                       | .Infeasible cid => res = .Infeasible cid
                       | .Rejected e => res = .Rejected e
                       | .Ok force_y1 =>
                         if force_y1 = true then
                           ∃ forced3,
                             forced3.entries = (setInsertList y forced2.entries).2 ∧
                             sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
                               0 1 red1 forced3 acc_off = ok res
                         else
                           sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
                             0 1 red1 forced2 acc_off = ok res
             else
               ∃ b3, sos1_promotion.is_fixed_equal_to ratScalar pvInst view y 1 = ok b3 ∧
                 if b3 = true then
                   sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
                     0 1 red1 forced1 acc_off = ok res
                 else
                   ∃ b4, sos1_promotion.off_implies_zero ratScalar pvInst view x_id y upper_link lower_link exactTol = ok b4 ∧
                     if b4 = true then
                       ∃ off1, alloc.vec.Vec.push acc_off (x_id, y) = ok off1 ∧
                         ∃ zero_ok,
                           (∀ dv_x, mapLookup x_id inst.decision_variables.entries = some dv_x →
                             decision_variable.DecisionVariable.check_value_consistency ratScalar dv_x 0 exactTol = ok zero_ok) ∧
                           if zero_ok = true then
                             sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
                               0 1 red1 forced1 off1 = ok res
                           else
                             ∃ b5, sos1_promotion.is_fixed_equal_to ratScalar pvInst view y 0 = ok b5 ∧
                               if b5 = true then res = .Infeasible row_id
                               else
                                 ∃ forced2,
                                   forced2.entries = (setInsertList y forced1.entries).2 ∧
                                   sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
                                     0 1 red1 forced2 off1 = ok res
                     else
                       sos1_promotion.scan_sos1_reify_claims_loop ratScalar pvInst rest view row_id live exactTol
                         0 1 red1 forced1 acc_off = ok res) := by
      by_cases hcont : live.entries.contains y = true
      · simp only [hcont, ↓reduceIte] at hok
        have hy_in_live : y ∈ live.entries := List.contains_iff_mem.mp hcont
        rcases bind_eq_ok hok with ⟨pr, _, hok⟩
        rcases pr with ⟨key, role⟩
        simp only [uncurry_apply_pair] at hok
        rcases bind_eq_ok hok with ⟨ins, _, hok⟩
        rcases ins with ⟨o2, red1⟩
        simp only [uncurry_apply_pair] at hok
        cases ho2 : core.option.Option.is_some o2 with
        | true =>
          simp only [ho2, ↓reduceIte] at hok
          have hr := ok_eq_ok_iff.mp hok; subst hr
          exact Or.inl ⟨(fun _ hc => by cases hc), (fun _ _ _ hc => by cases hc)⟩
        | false =>
          simp only [ho2, Bool.false_eq_true, ↓reduceIte] at hok
          rcases bind_eq_ok hok with ⟨b2, hb2, hok⟩
          rcases bind_eq_ok hok with ⟨forced1, hforced1, hok⟩
          have hf1 : ∀ z ∈ forced1.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1 := by
            cases b2 with
            | false =>
              rw [if_neg (by decide)] at hforced1
              rw [← ok_eq_ok_iff.mp hforced1]; exact hacc_forced
            | true =>
              rw [if_pos rfl] at hforced1
              have hy1 := selector_lower_is_one_spec pvInst view inst hvc hy_bin hb2
              unfold collections.OrderedSet.insert at hforced1
              simp only [variableID_raw_id, bind_ok] at hforced1
              have hf1_eq : forced1.entries = (setInsertList y acc_forced.entries).2 :=
                congrArg (·.entries) (ok_eq_ok_iff.mp hforced1).symm
              intro z hz; rw [hf1_eq, setInsertList_mem_iff acc_forced.sorted y z] at hz
              rcases hz with rfl | hz'
              · exact ⟨hy_in_live, hy1⟩
              · exact hacc_forced z hz'
          right
          rcases bind_eq_ok hok with ⟨o3, ho3, hok⟩
          refine ⟨red1, forced1, hf1, o3, ho3, ?_⟩
          cases o3 with
          | none => exact hok
          | some parts =>
            rcases parts with ⟨_, upper_link, lower_link⟩
            dsimp only at hok
            cases hxf : (mapLookup x_id inst.fixed_values.entries).isSome with
            | true =>
              simp only [core.option.Option.is_some, hxf, ↓reduceIte] at hok ⊢
              rcases bind_eq_ok hok with ⟨slc, hslc, hok⟩
              refine ⟨slc, hslc, ?_⟩
              cases slc with
              | Infeasible cid => exact (ok_eq_ok_iff.mp hok).symm
              | Rejected e => exact (ok_eq_ok_iff.mp hok).symm
              | Ok force_y =>
                rcases bind_eq_ok hok with ⟨forced2, hforced2, hok⟩
                rcases bind_eq_ok hok with ⟨slc1, hslc1, hok⟩
                refine ⟨forced2, hforced2, slc1, hslc1, ?_⟩
                cases slc1 with
                | Infeasible cid => exact (ok_eq_ok_iff.mp hok).symm
                | Rejected e => exact (ok_eq_ok_iff.mp hok).symm
                | Ok force_y1 =>
                  cases force_y1 with
                  | false => simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢; exact hok
                  | true =>
                    simp only [↓reduceIte] at hok ⊢
                    rcases bind_eq_ok hok with ⟨ins3, hins3, hok⟩
                    rcases ins3 with ⟨_, forced3⟩
                    simp only [uncurry_apply_pair] at hok
                    unfold collections.OrderedSet.insert at hins3
                    simp only [variableID_raw_id, bind_ok] at hins3
                    exact ⟨forced3, congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins3)).2.symm, hok⟩
            | false =>
              simp only [core.option.Option.is_some, hxf, Bool.false_eq_true, ↓reduceIte] at hok ⊢
              rcases bind_eq_ok hok with ⟨b3, hb3, hok⟩
              refine ⟨b3, hb3, ?_⟩
              cases b3 with
              | true => simp only [↓reduceIte] at hok ⊢; exact hok
              | false =>
                simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢
                rcases bind_eq_ok hok with ⟨b4, hb4, hok⟩
                refine ⟨b4, hb4, ?_⟩
                cases b4 with
                | false => simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢; exact hok
                | true =>
                  simp only [↓reduceIte] at hok ⊢
                  rcases bind_eq_ok hok with ⟨off1, hoff1, hok⟩
                  rw [hvc.1 x_id, bind_ok] at hok
                  rcases bind_eq_ok hok with ⟨zero_ok, hzero_ok, hok⟩
                  refine ⟨off1, hoff1, zero_ok, (fun dv_x hlu_x => by rw [hlu_x] at hzero_ok; exact hzero_ok), ?_⟩
                  cases zero_ok with
                  | true => simp only [↓reduceIte] at hok ⊢; exact hok
                  | false =>
                    simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢
                    rcases bind_eq_ok hok with ⟨b5, hb5, hok⟩
                    refine ⟨b5, hb5, ?_⟩
                    cases b5 with
                    | true => simp only [↓reduceIte] at hok ⊢; exact (ok_eq_ok_iff.mp hok).symm
                    | false =>
                      simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢
                      rcases bind_eq_ok hok with ⟨ins2, hins2, hok⟩
                      rcases ins2 with ⟨_, forced2⟩
                      simp only [uncurry_apply_pair] at hok
                      unfold collections.OrderedSet.insert at hins2
                      simp only [variableID_raw_id, bind_ok] at hins2
                      exact ⟨forced2, congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins2)).2.symm, hok⟩
      · simp only [hcont] at hok
        right
        rcases bind_eq_ok hok with ⟨o3, ho3, hok⟩
        refine ⟨acc_red, acc_forced, hacc_forced, o3, ho3, ?_⟩
        cases o3 with
        | none => exact hok
        | some parts =>
          rcases parts with ⟨_, upper_link, lower_link⟩
          dsimp only at hok
          cases hxf : (mapLookup x_id inst.fixed_values.entries).isSome with
          | true =>
            simp only [core.option.Option.is_some, hxf, ↓reduceIte] at hok ⊢
            rcases bind_eq_ok hok with ⟨slc, hslc, hok⟩
            refine ⟨slc, hslc, ?_⟩
            cases slc with
            | Infeasible cid => exact (ok_eq_ok_iff.mp hok).symm
            | Rejected e => exact (ok_eq_ok_iff.mp hok).symm
            | Ok force_y =>
              rcases bind_eq_ok hok with ⟨forced2, hforced2, hok⟩
              rcases bind_eq_ok hok with ⟨slc1, hslc1, hok⟩
              refine ⟨forced2, hforced2, slc1, hslc1, ?_⟩
              cases slc1 with
              | Infeasible cid => exact (ok_eq_ok_iff.mp hok).symm
              | Rejected e => exact (ok_eq_ok_iff.mp hok).symm
              | Ok force_y1 =>
                cases force_y1 with
                | false => simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢; exact hok
                | true =>
                  simp only [↓reduceIte] at hok ⊢
                  rcases bind_eq_ok hok with ⟨ins3, hins3, hok⟩
                  rcases ins3 with ⟨_, forced3⟩
                  simp only [uncurry_apply_pair] at hok
                  unfold collections.OrderedSet.insert at hins3
                  simp only [variableID_raw_id, bind_ok] at hins3
                  exact ⟨forced3, congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins3)).2.symm, hok⟩
          | false =>
            simp only [core.option.Option.is_some, hxf, Bool.false_eq_true, ↓reduceIte] at hok ⊢
            rcases bind_eq_ok hok with ⟨b3, hb3, hok⟩
            refine ⟨b3, hb3, ?_⟩
            cases b3 with
            | true => simp only [↓reduceIte] at hok ⊢; exact hok
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢
              rcases bind_eq_ok hok with ⟨b4, hb4, hok⟩
              refine ⟨b4, hb4, ?_⟩
              cases b4 with
              | false => simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢; exact hok
              | true =>
                simp only [↓reduceIte] at hok ⊢
                rcases bind_eq_ok hok with ⟨off1, hoff1, hok⟩
                rw [hvc.1 x_id, bind_ok] at hok
                rcases bind_eq_ok hok with ⟨zero_ok, hzero_ok, hok⟩
                refine ⟨off1, hoff1, zero_ok, (fun dv_x hlu_x => by rw [hlu_x] at hzero_ok; exact hzero_ok), ?_⟩
                cases zero_ok with
                | true => simp only [↓reduceIte] at hok ⊢; exact hok
                | false =>
                  simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢
                  rcases bind_eq_ok hok with ⟨b5, hb5, hok⟩
                  refine ⟨b5, hb5, ?_⟩
                  cases b5 with
                  | true => simp only [↓reduceIte] at hok ⊢; exact (ok_eq_ok_iff.mp hok).symm
                  | false =>
                    simp only [Bool.false_eq_true, ↓reduceIte] at hok ⊢
                    rcases bind_eq_ok hok with ⟨ins2, hins2, hok⟩
                    rcases ins2 with ⟨_, forced2⟩
                    simp only [uncurry_apply_pair] at hok
                    unfold collections.OrderedSet.insert at hins2
                    simp only [variableID_raw_id, bind_ok] at hins2
                    exact ⟨forced2, congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins2)).2.symm, hok⟩
    rcases hpre with hdone | ⟨red1, forced1, hf1, o3, _, hbody⟩
    · exact hdone
    · cases o3 with
      | none => exact ih hrest_sel red1 forced1 acc_off hf1 hacc_off hbody
      | some parts =>
          rcases parts with ⟨_, upper_link, lower_link⟩
          cases hxf : (mapLookup x_id inst.fixed_values.entries).isSome with
          | true =>
            simp only [hxf, ↓reduceIte] at hbody
            rcases hbody with ⟨slc, hslc, hbody⟩
            have ⟨hslc_inf, _⟩ := check_substituted_link_spec pvInst view inst hvc hwf hy_bin hslc
            cases slc with
            | Infeasible cid => subst hbody; exact ⟨fun _ _ => hslc_inf cid rfl, (fun _ _ _ hc => by cases hc)⟩
            | Rejected _ => subst hbody; exact ⟨(fun _ hc => by cases hc), (fun _ _ _ hc => by cases hc)⟩
            | Ok force_y =>
              rcases hbody with ⟨forced2, hforced2, slc1, hslc1, hbody⟩
              have hf2 := hrun_tail red1 forced1 hf1 upper_link lower_link (.Ok force_y) force_y hslc forced2 hforced2
              have ⟨hslc1_inf, hslc1_ok⟩ := check_substituted_link_spec pvInst view inst hvc hwf hy_bin hslc1
              cases slc1 with
              | Infeasible cid => subst hbody; exact ⟨fun _ _ => hslc1_inf cid rfl, (fun _ _ _ hc => by cases hc)⟩
              | Rejected _ => subst hbody; exact ⟨(fun _ hc => by cases hc), (fun _ _ _ hc => by cases hc)⟩
              | Ok force_y1 =>
                cases force_y1 with
                | false => simp only [Bool.false_eq_true, ↓reduceIte] at hbody; exact ih hrest_sel red1 forced2 acc_off hf2 hacc_off hbody
                | true =>
                  simp only [↓reduceIte] at hbody
                  rcases hbody with ⟨forced3, hf3_eq, hrec⟩
                  rcases hslc1_ok rfl with ⟨hy_unfix1, hy_one1⟩
                  have hf3 : ∀ z ∈ forced3.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1 := by
                    intro z hz; rw [hf3_eq, setInsertList_mem_iff forced2.sorted y z] at hz
                    rcases hz with rfl | hz'
                    · exact ⟨hy_live_iff.mpr hy_unfix1, hy_one1⟩
                    · exact hf2 z hz'
                  exact ih hrest_sel red1 forced3 acc_off hf3 hacc_off hrec
          | false =>
            simp only [hxf, Bool.false_eq_true, ↓reduceIte] at hbody
            rcases hbody with ⟨b3, hb3, hbody⟩
            rcases is_fixed_equal_to_iff pvInst view inst hvc y 1 with ⟨b3', hb3'_eq, hb3'_iff⟩
            rw [hb3'_eq] at hb3; have := ok_eq_ok_iff.mp hb3; subst b3'
            cases b3 with
            | true => simp only [↓reduceIte] at hbody; exact ih hrest_sel red1 forced1 acc_off hf1 hacc_off hbody
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte] at hbody
              have hy_ne_fix1 : mapLookup y inst.fixed_values.entries ≠ some 1 :=
                fun h => Bool.false_ne_true (hb3'_iff.mpr h)
              have hy_live_or_fix0 : y ∈ live.entries ∨ mapLookup y inst.fixed_values.entries = some 0 := by
                cases hfv : mapLookup y inst.fixed_values.entries with
                | none => exact Or.inl (hy_live_iff.mpr hfv)
                | some v =>
                  rcases hy_fv_01 v hfv with rfl | rfl
                  · exact Or.inr rfl
                  · exact absurd hfv hy_ne_fix1
              rcases hbody with ⟨b4, hb4, hbody⟩
              cases b4 with
              | false => simp only [Bool.false_eq_true, ↓reduceIte] at hbody; exact ih hrest_sel red1 forced1 acc_off hf1 hacc_off hbody
              | true =>
                simp only [↓reduceIte] at hbody
                rcases off_implies_zero_spec pvInst view inst hvc hb4 with ⟨hx_dv, hoff_z⟩
                rcases hbody with ⟨off1, hoff1, zero_ok, hzero_ok, hbody⟩
                have hoff1_val : off1.val = acc_off.val ++ [(x_id, y)] := vec_push_eq_ok hoff1
                have hoff1_inv : ∀ q ∈ off1.val,
                    (∃ dv, (q.1, dv) ∈ inst.decision_variables.entries) ∧
                    mapLookup q.2 inst.fixed_values.entries ≠ some 1 ∧
                    (q.2 ∈ live.entries ∨ mapLookup q.2 inst.fixed_values.entries = some 0) ∧
                    ∀ x, FullFeasible inst x → x q.2 = 0 → x q.1 = 0 := by
                  intro q hq; rw [hoff1_val, List.mem_append, List.mem_singleton] at hq
                  rcases hq with hq' | rfl
                  · exact hacc_off q hq'
                  · exact ⟨hx_dv, hy_ne_fix1, hy_live_or_fix0, hoff_z⟩
                cases zero_ok with
                | true => simp only [↓reduceIte] at hbody; exact ih hrest_sel red1 forced1 off1 hf1 hoff1_inv hbody
                | false =>
                  simp only [Bool.false_eq_true, ↓reduceIte] at hbody
                  have hx_not_zero : ∀ x, FullFeasible inst x → x x_id ≠ 0 := by
                    intro x hf hx0
                    rcases hx_dv with ⟨dv_x, hdv_x_mem⟩
                    have hlu_x := (mapLookup_eq_some_iff inst.decision_variables.sorted x_id dv_x).mpr hdv_x_mem
                    have hzk := hzero_ok dv_x hlu_x
                    have hdom_x := hf.1 (x_id, dv_x) hdv_x_mem
                    rw [hx0] at hdom_x
                    rw [check_value_consistency_of_domain hdom_x] at hzk
                    cases ok_eq_ok_iff.mp hzk
                  have hy_must_be_one : ∀ x, FullFeasible inst x → x y = 1 := by
                    intro x hf
                    rcases hy_bin with ⟨dv_y, hdv_y, hbk_y⟩
                    have hdom_y := hf.1 (y, dv_y) hdv_y
                    simp only [DomainHolds, hbk_y] at hdom_y
                    rcases hdom_y.1 with h0 | h1
                    · exact absurd (hoff_z x hf h0) (hx_not_zero x hf)
                    · exact h1
                  rcases hbody with ⟨b5, hb5, hbody⟩
                  rcases is_fixed_equal_to_iff pvInst view inst hvc y 0 with ⟨b5', hb5'_eq, hb5'_iff⟩
                  rw [hb5'_eq] at hb5; have := ok_eq_ok_iff.mp hb5; subst b5'
                  cases b5 with
                  | true =>
                    simp only [↓reduceIte] at hbody; subst hbody
                    refine ⟨fun _ _ x hf => ?_, (fun _ _ _ hc => by cases hc)⟩
                    have hfv0 := (mapLookup_eq_some_iff inst.fixed_values.sorted y 0).mp (hb5'_iff.mp rfl)
                    have hy0 := hf.2.1 (y, 0) hfv0
                    have hy1 := hy_must_be_one x hf
                    rw [hy0] at hy1; norm_num at hy1
                  | false =>
                    simp only [Bool.false_eq_true, ↓reduceIte] at hbody
                    have hy_ne_fix0 : mapLookup y inst.fixed_values.entries ≠ some 0 :=
                      fun h => Bool.false_ne_true (hb5'_iff.mpr h)
                    have hy_in_live : y ∈ live.entries := by
                      rcases hy_live_or_fix0 with hl | hf0
                      · exact hl
                      · exact absurd hf0 hy_ne_fix0
                    rcases hbody with ⟨forced2, hf2_eq, hrec⟩
                    have hf2 : ∀ z ∈ forced2.entries, z ∈ live.entries ∧ ∀ x, FullFeasible inst x → x z = 1 := by
                      intro z hz; rw [hf2_eq, setInsertList_mem_iff forced1.sorted y z] at hz
                      rcases hz with rfl | hz'
                      · exact ⟨hy_in_live, hy_must_be_one⟩
                      · exact hf1 z hz'
                    exact ih hrest_sel red1 forced2 off1 hf2 hoff1_inv hrec

private theorem stage_local_fix_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    {var_id : id.VariableID} {val : ℚ}
    {fixes fixes1 : collections.OrderedMap id.VariableID ℚ} {b : Bool}
    (hdv_var : ∃ dv, (var_id, dv) ∈ inst.decision_variables.entries)
    (hfixes : ∀ p ∈ fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hval_forced : ∀ x, FullFeasible inst x → x var_id = val)
    (hok : sos1_promotion.stage_local_fix ratScalar pvInst view var_id val exactTol fixes =
      ok (b, fixes1)) :
    (b = false → ∀ x, ¬ FullFeasible inst x) ∧
    (b = true → ∀ p ∈ fixes1.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2) := by
  unfold sos1_promotion.stage_local_fix at hok
  rw [hvc.1 var_id, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨dom_ok, hdom_ok, hok⟩
  cases dom_ok with
  | false =>
    rw [if_neg (by decide)] at hok
    rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩
    refine ⟨fun _ x hf => ?_, fun hc => by cases hc⟩
    rcases hdv_var with ⟨dv, hdv_mem⟩
    have hlu := (mapLookup_eq_some_iff inst.decision_variables.sorted var_id dv).mpr hdv_mem
    rw [hlu] at hdom_ok; dsimp only at hdom_ok
    have hdom := hf.1 (var_id, dv) hdv_mem
    rw [hval_forced x hf] at hdom
    have hcons := check_value_consistency_of_domain hdom
    rw [hcons] at hdom_ok; cases ok_eq_ok_iff.mp hdom_ok
  | true =>
    rw [if_pos rfl] at hok
    have hdv_ex : ∃ dv, (var_id, dv) ∈ inst.decision_variables.entries := by
      cases hlu : mapLookup var_id inst.decision_variables.entries with
      | none => rw [hlu] at hdom_ok; cases ok_eq_ok_iff.mp hdom_ok
      | some dv => exact ⟨dv, (mapLookup_eq_some_iff inst.decision_variables.sorted var_id dv).mp hlu⟩
    unfold sos1_promotion.conflicts_with_local collections.OrderedMap.get at hok
    simp only [variableID_raw_id, bind_ok] at hok
    cases hlu : mapLookup var_id fixes.entries with
    | none =>
      rw [hlu] at hok; simp only [bind_ok, Bool.false_eq_true, ↓reduceIte] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, hf1_eq⟩
      refine ⟨(fun hc => by cases hc), fun _ p hp => ?_⟩
      rw [← hf1_eq] at hp
      rcases (mapInsertList_mem_iff fixes.sorted var_id val p).mp hp with rfl | ⟨hp', _⟩
      · exact ⟨hdv_ex, hval_forced⟩
      · exact hfixes p hp'
    | some old =>
      rw [hlu] at hok; simp only [ratScalar_eq_ref, bind_ok] at hok
      have hold_mem := (mapLookup_eq_some_iff fixes.sorted var_id old).mp hlu
      by_cases heq : old = val
      · simp only [heq, decide_true, not_true_eq_false, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, hf1_eq⟩
        refine ⟨(fun hc => by cases hc), fun _ p hp => ?_⟩
        rw [← hf1_eq] at hp
        rcases (mapInsertList_mem_iff fixes.sorted var_id val p).mp hp with rfl | ⟨hp', _⟩
        · exact ⟨hdv_ex, hval_forced⟩
        · exact hfixes p hp'
      · simp only [heq, decide_false, Bool.false_eq_true, not_false_eq_true, decide_true, ↓reduceIte] at hok
        rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩
        refine ⟨fun _ x hf => ?_, fun hc => by cases hc⟩
        have h1 := (hfixes (var_id, old) hold_mem).2 x hf
        have h2 := hval_forced x hf
        exact heq (h1.symm.trans h2)

private theorem mem_erase_ne_of_nodup {α : Type} [DecidableEq α]
    {l : List α} (hnd : l.Nodup) {a z : α} (hz : z ∈ l.erase a) : z ≠ a := by
  induction l with
  | nil => simp at hz
  | cons hd tl ih =>
    rcases List.nodup_cons.mp hnd with ⟨hnot, htl⟩
    by_cases hha : hd = a
    · subst hha
      simp only [List.erase_cons_head] at hz
      intro hza; subst hza; exact hnot hz
    · have hbeq : (hd == a) = false := beq_false_of_ne hha
      rw [List.erase_cons, hbeq] at hz
      rcases List.mem_cons.mp hz with rfl | hzt
      · exact hha
      · exact ih htl hzt

/-- Helper: if `sub ⊆ sup` are both `Nodup`, `f` is `0` or `1` on `sup`, and `f = 1` on `sub`,
then `(sub.length : ℚ) ≤ (sup.map f).sum`, and if `(sup.map f).sum ≤ (sub.length : ℚ)` then
`f y = 0` for every `y ∈ sup` with `y ∉ sub`. -/
private theorem sum_binary_ge_forced_len {α : Type} [DecidableEq α]
    {sup sub : List α} (hsup : sup.Nodup) (hsub : sub.Nodup)
    (hinc : ∀ z ∈ sub, z ∈ sup) (f : α → ℚ)
    (h01 : ∀ z ∈ sup, f z = 0 ∨ f z = 1) (h1 : ∀ z ∈ sub, f z = 1) :
    (sub.length : ℚ) ≤ (sup.map f).sum ∧
    ((sup.map f).sum ≤ (sub.length : ℚ) → ∀ z ∈ sup, z ∉ sub → f z = 0) := by
  induction sup generalizing sub with
  | nil =>
    cases sub with
    | nil => simp
    | cons a _ => exact absurd (hinc a List.mem_cons_self) (by simp)
  | cons a tl ih =>
    rcases List.nodup_cons.mp hsup with ⟨ha_not_tl, htl_nd⟩
    have h01_tl : ∀ z ∈ tl, f z = 0 ∨ f z = 1 := fun z hz => h01 z (List.mem_cons_of_mem _ hz)
    by_cases ha_sub : a ∈ sub
    · have hfa : f a = 1 := h1 a ha_sub
      have her_nd : (sub.erase a).Nodup := hsub.erase a
      have her_inc : ∀ z ∈ sub.erase a, z ∈ tl := by
        intro z hz
        have hne : z ≠ a := mem_erase_ne_of_nodup hsub hz
        rcases List.mem_cons.mp (hinc z (List.mem_of_mem_erase hz)) with rfl | hzt
        · exact absurd rfl hne
        · exact hzt
      have her_1 : ∀ z ∈ sub.erase a, f z = 1 := fun z hz => h1 z (List.mem_of_mem_erase hz)
      have hlen : sub.length = (sub.erase a).length + 1 := by
        have := List.length_erase_of_mem ha_sub
        have hpos : 0 < sub.length := List.length_pos_of_mem ha_sub
        omega
      rcases ih htl_nd her_nd her_inc h01_tl her_1 with ⟨hle_tl, hzero_tl⟩
      simp only [List.map_cons, List.sum_cons, hfa, hlen, Nat.cast_add, Nat.cast_one]
      refine ⟨by linarith, fun hsum z hz hz_not => ?_⟩
      rcases List.mem_cons.mp hz with rfl | hzt
      · exact absurd ha_sub hz_not
      · exact hzero_tl (by linarith) z hzt (fun h => hz_not (List.mem_of_mem_erase h))
    · have hinc_tl : ∀ z ∈ sub, z ∈ tl := by
        intro z hz
        rcases List.mem_cons.mp (hinc z hz) with rfl | hzt
        · exact absurd hz ha_sub
        · exact hzt
      rcases ih htl_nd hsub hinc_tl h01_tl h1 with ⟨hle_tl, hzero_tl⟩
      have hfa_ge0 : 0 ≤ f a := by rcases h01 a List.mem_cons_self with h | h <;> linarith
      simp only [List.map_cons, List.sum_cons]
      refine ⟨by linarith, fun hsum z hz hz_not => ?_⟩
      have hfa0 : f a = 0 := by
        rcases h01 a List.mem_cons_self with h | h
        · exact h
        · linarith
      rcases List.mem_cons.mp hz with rfl | hzt
      · exact hfa0
      · exact hzero_tl (by linarith) z hzt hz_not

private theorem stage_live_selector_fixes_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (l : List id.VariableID) (forced : collections.OrderedSet id.VariableID)
    (hl_inv : ∀ y ∈ l,
      (∃ dv, (y, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x y = if forced.entries.contains y then 1 else 0)
    (fixes : collections.OrderedMap id.VariableID ℚ)
    (hfixes : ∀ p ∈ fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2)
    {res : Option (collections.OrderedMap id.VariableID ℚ)}
    (hok : sos1_promotion.stage_live_selector_fixes_loop ratScalar pvInst l view forced exactTol fixes =
      ok res) :
    (res = none → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ out, res = some out → ∀ p ∈ out.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2) := by
  induction l generalizing fixes with
  | nil =>
    unfold sos1_promotion.stage_live_selector_fixes_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨(fun hc => by cases hc), fun out h => by injection h with h; subst h; exact hfixes⟩
  | cons y rest ih =>
    unfold sos1_promotion.stage_live_selector_fixes_loop collections.SetIter.next
      collections.OrderedSet.contains at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨val, hval, hok⟩
    have hval_eq : val = if forced.entries.contains y then (1 : ℚ) else 0 := by
      cases hcy : forced.entries.contains y <;>
        simp only [hcy, ↓reduceIte, Bool.false_eq_true, ratScalar_one, ratScalar_zero] at hval ⊢ <;>
        exact (ok_eq_ok_iff.mp hval).symm
    rcases bind_eq_ok hok with ⟨pr, hpr, hok⟩
    rcases pr with ⟨b1, fixes1⟩
    simp only [uncurry_apply_pair] at hok
    have hy_forced : ∀ x, FullFeasible inst x → x y = val := by
      rw [hval_eq]; exact (hl_inv y List.mem_cons_self).2
    have hdv_y := (hl_inv y List.mem_cons_self).1
    have ⟨hbf, hbt⟩ := stage_local_fix_spec pvInst view inst hvc hdv_y hfixes hy_forced hpr
    cases b1 with
    | false =>
      rw [if_neg (by decide)] at hok
      have hr := ok_eq_ok_iff.mp hok; subst hr
      exact ⟨fun _ => hbf rfl, fun _ hc => by cases hc⟩
    | true =>
      rw [if_pos rfl] at hok
      exact ih (fun z hz => hl_inv z (List.mem_cons_of_mem _ hz)) fixes1 (hbt rfl) hok

private theorem stage_off_member_fixes_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst)
    (off_members : Slice (id.VariableID × id.VariableID))
    (full : Bool) (forced : collections.OrderedSet id.VariableID)
    (hoff_inv : ∀ p ∈ off_members.val,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      (mapLookup p.2 inst.fixed_values.entries = some 0 → ∀ x, FullFeasible inst x → x p.1 = 0) ∧
      (full = true → p.2 ∉ forced.entries → ∀ x, FullFeasible inst x → x p.1 = 0))
    (fixes : collections.OrderedMap id.VariableID ℚ)
    (hfixes : ∀ p ∈ fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2)
    (i : Usize) (_ : i.val ≤ off_members.val.length)
    {res : Option (collections.OrderedMap id.VariableID ℚ)}
    (hok : sos1_promotion.stage_off_member_fixes_loop ratScalar pvInst 0 view off_members full forced
      exactTol fixes 0 i = ok res) :
    (res = none → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ out, res = some out → ∀ p ∈ out.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2) := by
  unfold sos1_promotion.stage_off_member_fixes_loop at hok
  by_cases hlt : i.val < off_members.val.length
  · have hlt_u : i < Slice.len off_members := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u] at hok
    rcases bind_eq_ok hok with ⟨pair, hidx, hok⟩
    rcases pair with ⟨x_id, y_id⟩
    have hmem : (x_id, y_id) ∈ off_members.val := by
      rw [slice_index_eq_ok off_members i hlt] at hidx
      have heq : (x_id, y_id) = off_members.val[i.val] := (ok_eq_ok_iff.mp hidx).symm
      rw [heq]; exact List.getElem_mem hlt
    rcases hoff_inv (x_id, y_id) hmem with ⟨hdv_x, hfix0, hfull0⟩
    rcases bind_eq_ok hok with ⟨y0, hy0, hok⟩
    rcases is_fixed_equal_to_iff pvInst view inst hvc y_id 0 with ⟨y0', hy0'_eq, hy0_iff⟩
    rw [hy0'_eq] at hy0; have hy0_eq := ok_eq_ok_iff.mp hy0; subst y0'
    rcases usize_add_one_eq_ok i hlt (by scalar_tac) with ⟨i1, hi1_eq, hi1_val⟩
    cases y0 with
    | true =>
      simp only [↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨pr, hpr, hok⟩
      rcases pr with ⟨b, fixes1⟩
      simp only [uncurry_apply_pair] at hok
      have ⟨hbf, hbt⟩ := stage_local_fix_spec pvInst view inst hvc hdv_x hfixes (hfix0 (hy0_iff.mp rfl)) hpr
      cases b with
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte] at hok
        have hr := ok_eq_ok_iff.mp hok; subst hr
        exact ⟨fun _ => hbf rfl, (fun _ hc => by cases hc)⟩
      | true =>
        simp only [↓reduceIte, hi1_eq, bind_ok] at hok
        exact stage_off_member_fixes_loop_spec pvInst view inst hvc off_members full forced hoff_inv
          fixes1 (hbt rfl) i1 (by omega) hok
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte] at hok
      cases full with
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte, hi1_eq, bind_ok] at hok
        exact stage_off_member_fixes_loop_spec pvInst view inst hvc off_members false forced hoff_inv
          fixes hfixes i1 (by omega) hok
      | true =>
        simp only [↓reduceIte] at hok
        unfold collections.OrderedSet.contains at hok
        simp only [variableID_raw_id, bind_ok] at hok
        cases hcf : forced.entries.contains y_id with
        | true =>
          simp only [hcf, ↓reduceIte, hi1_eq, bind_ok] at hok
          exact stage_off_member_fixes_loop_spec pvInst view inst hvc off_members true forced hoff_inv
            fixes hfixes i1 (by omega) hok
        | false =>
          simp only [hcf, Bool.false_eq_true, ↓reduceIte] at hok
          have hy_not_f : y_id ∉ forced.entries := fun hm => Bool.false_ne_true (hcf ▸ List.contains_iff_mem.mpr hm)
          rcases bind_eq_ok hok with ⟨pr, hpr, hok⟩
          rcases pr with ⟨b1, fixes1⟩
          simp only [uncurry_apply_pair] at hok
          have ⟨hbf, hbt⟩ := stage_local_fix_spec pvInst view inst hvc hdv_x hfixes (hfull0 rfl hy_not_f) hpr
          cases b1 with
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte] at hok
            have hr := ok_eq_ok_iff.mp hok; subst hr
            exact ⟨fun _ => hbf rfl, (fun _ hc => by cases hc)⟩
          | true =>
            simp only [↓reduceIte, hi1_eq, bind_ok] at hok
            exact stage_off_member_fixes_loop_spec pvInst view inst hvc off_members true forced hoff_inv
              fixes1 (hbt rfl) i1 (by omega) hok
  · have hnot : ¬ (i < Slice.len off_members) := by
      rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    exact ⟨(fun hc => by cases hc), fun out h => by injection h with h; subst h; exact hfixes⟩
termination_by off_members.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

private theorem reify_sos1_row_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    {row_id : id.ConstraintID}
    {claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim}
    {res : sos1_promotion.Sos1RowReify ℚ}
    (hok : sos1_promotion.reify_sos1_row ratScalar pvInst view row_id claims exactTol = ok res) :
    match res with
    | .PendingNative _ local_fixes =>
      ∀ p ∈ local_fixes.entries,
        (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2
    | .LeftRegular local_fixes =>
      ∀ p ∈ local_fixes.entries,
        (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2
    | .Infeasible _ => ∀ x, ¬ FullFeasible inst x
    | .Rejected _ => True := by
  unfold sos1_promotion.reify_sos1_row at hok
  rcases bind_eq_ok hok with ⟨b_any, _, hok⟩
  cases b_any with
  | false =>
    rw [if_neg (by decide)] at hok
    rcases bind_eq_ok hok with ⟨om, _, hok⟩
    unfold collections.OrderedMap.new at hok; simp only [bind_ok] at hok
    have hr := ok_eq_ok_iff.mp hok; subst hr
    intro _ h; cases h
  | true =>
    rw [if_pos rfl] at hok
    rcases bind_eq_ok hok with ⟨rrl, hrrl, hok⟩
    cases rrl with
    | Missing => have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
    | NonLinear _ => have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
    | Linear c =>
      have hc_mem : (row_id, c) ∈ inst.constraints.entries := by
        have hvc_c := hvc.2.2.2.1 row_id
        cases hlu : mapLookup row_id inst.constraints.entries with
        | none =>
          rw [hlu] at hvc_c
          rcases hvc_c with h1 | ⟨_, h2⟩ <;> rw [hrrl] at * <;> cases ok_eq_ok_iff.mp ‹_›
        | some c0 =>
          rw [hlu] at hvc_c; rw [hrrl] at hvc_c
          have hc_eq := ok_eq_ok_iff.mp hvc_c; injection hc_eq with hc_eq; subst c
          exact (mapLookup_eq_some_iff inst.constraints.sorted row_id c0).mp hlu
      unfold constraint.Constraint.impl.equality at hok; simp only [bind_ok] at hok
      rcases equality_ne_le_zero_spec c.equality with ⟨b1, hb1_eq, hb1_iff⟩
      rw [hb1_eq, bind_ok] at hok
      cases b1 with
      | true => rw [if_pos rfl] at hok; have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
      | false =>
        rw [if_neg (by decide)] at hok
        have hc_eq : c.equality = .LessThanOrEqualToZero := by
          by_contra hne; exact Bool.false_ne_true (hb1_iff.mpr hne)
        rcases bind_eq_ok hok with ⟨rs, hrs, hok⟩
        cases rs with
        | Err _ => have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
        | Ok sels =>
          unfold sos1_promotion.collect_distinct_selectors collections.OrderedSet.new
            collections.OrderedMap.iter at hrs
          simp only [bind_ok] at hrs
          have hsels_iff := collect_distinct_selectors_loop_spec claims.entries row_id
            ⟨[], List.Pairwise.nil⟩ sels hrs
          unfold constraint.Constraint.impl.function at hok; simp only [bind_ok] at hok
          rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
          cases r1 with
          | Err _ => have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
          | Ok pair =>
            rcases pair with ⟨live, ones⟩
            unfold sos1_promotion.check_sos1_cardinality tolerance.Tolerance.impl.eps at hr1
            simp only [exactTol, ratScalar_add_ref, ratScalar_one, ratScalar_lt_ref, bind_ok] at hr1
            have h0lt1 : (0 : ℚ) + 0 < 1 := by norm_num
            simp only [h0lt1, decide_true, ↓reduceIte] at hr1
            rcases bind_eq_ok hr1 with ⟨rscan, hrscan, hr1⟩
            cases rscan with
            | Err _ =>
              simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hr1
              cases ok_eq_ok_iff.mp hr1
            | Ok pair' =>
              simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hr1
              unfold linear.Linear.impl.terms at hr1; simp only [bind_ok] at hr1
              rcases bind_eq_ok hr1 with ⟨btk, hbtk, hr1⟩
              cases btk with
              | false => rw [if_neg (by decide)] at hr1; cases ok_eq_ok_iff.mp hr1
              | true =>
                rw [if_pos rfl] at hr1
                have hp_eq := ok_eq_ok_iff.mp hr1; injection hp_eq with hp_eq; subst pair'
                unfold sos1_promotion.terms_keys_eq_set_sos1 collections.OrderedMap.iter
                  collections.OrderedSet.iter at hbtk
                simp only [bind_ok] at hbtk
                have hkeys_eq : c.function.terms.entries.map Prod.fst = live.entries :=
                  terms_keys_eq_set_sos1_loop_spec c.function.terms.entries live.entries hbtk
                unfold sos1_promotion.scan_sos1_cardinality_selectors collections.OrderedSet.new
                  collections.OrderedSet.iter at hrscan
                simp only [ratScalar_one, bind_ok] at hrscan
                rcases scan_sos1_cardinality_selectors_loop_spec pvInst view inst hvc row_id
                  sels.entries ⟨[], List.Pairwise.nil⟩ live 0#usize ones
                  (fun _ h => by cases h) hrscan with ⟨hlive_bin, hlive_iff, hsels_info⟩
                rcases bind_eq_ok hok with ⟨t_ones, ht_ones, hok⟩
                have htones_eq := scalar_from_usize_spec ones ht_ones
                subst t_ones
                unfold linear.Linear.constant_term at hok
                simp only [ratScalar_one, ratScalar_sub_ref, ratScalar_eq_ref, bind_ok] at hok
                by_cases hconst : c.function.constant = (ones.val : ℚ) - 1
                · simp only [hconst, decide_true, ↓reduceIte] at hok
                  unfold linear.Linear.impl.terms at hok; simp only [bind_ok] at hok
                  rcases bind_eq_ok hok with ⟨b3, hb3, hok⟩
                  cases b3 with
                  | false => rw [if_neg (by decide)] at hok; have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
                  | true =>
                    rw [if_pos rfl] at hok
                    unfold sos1_promotion.all_terms_eq_one collections.OrderedMap.iter at hb3
                    simp only [ratScalar_one, bind_ok] at hb3
                    have hall1 := all_terms_eq_one_loop_spec c.function.terms.entries hb3
                    -- Exact cardinality bound for any `FullFeasible inst x`:
                    have hsum_bound : ∀ x, FullFeasible inst x →
                        (live.entries.map x).sum + (ones.val : ℚ) ≤ 1 := by
                      intro x hf
                      have hch := hf.2.2.2.1 (row_id, c) hc_mem
                      simp only [ConstraintHolds, EqualityHolds, hc_eq, evalLinear_eq, hconst] at hch
                      have hunit := evalTerms_unit_eq_sum c.function.terms.entries x hall1
                      have hmap : (c.function.terms.entries.map (fun p => x p.1)).sum =
                          (live.entries.map x).sum := by
                        rw [← hkeys_eq, List.map_map]; rfl
                      linarith
                    have hlive_01 : ∀ x, FullFeasible inst x → ∀ z ∈ live.entries, x z = 0 ∨ x z = 1 := by
                      intro x hf z hz
                      rcases hlive_bin z hz with ⟨dv, hdv, hbk⟩
                      have hd := hf.1 (z, dv) hdv; simp [DomainHolds, hbk] at hd; exact hd.1
                    have hlive_sum_ge0 : ∀ x, FullFeasible inst x → 0 ≤ (live.entries.map x).sum := by
                      intro x hf
                      apply List.sum_nonneg
                      intro q hq
                      rcases List.mem_map.mp hq with ⟨z, hz, rfl⟩
                      rcases hlive_01 x hf z hz with h0 | h1 <;> linarith
                    by_cases hones_gt : ones > 1#usize
                    · rw [if_pos hones_gt] at hok
                      have hr := ok_eq_ok_iff.mp hok; subst hr
                      have hgt1 : 1 < ones.val := by simpa [GT.gt, UScalar.lt_equiv] using hones_gt
                      intro x hf
                      have h1 := hsum_bound x hf
                      have h2 := hlive_sum_ge0 x hf
                      have h3 : (2 : ℚ) ≤ (ones.val : ℚ) := by exact_mod_cast (by omega : 2 ≤ ones.val)
                      linarith
                    · rw [if_neg hones_gt] at hok
                      have hones_le1 : ones.val ≤ 1 := by
                        have : ¬ (1 < ones.val) := by simpa [GT.gt, UScalar.lt_equiv] using hones_gt
                        omega
                      rcases bind_eq_ok hok with ⟨sscr, hsscr, hok⟩
                      unfold sos1_promotion.scan_sos1_reify_claims collections.OrderedMap.new
                        collections.OrderedSet.new collections.OrderedMap.iter at hsscr
                      simp only [ratScalar_zero, ratScalar_one, bind_ok] at hsscr
                      have hclaims_sel : ∀ q ∈ claims.entries, ∀ y, q.2.selector_id q.1 = ok y →
                          (∃ dv, (y, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
                          (y ∈ live.entries ↔ mapLookup y inst.fixed_values.entries = none) ∧
                          (∀ v, mapLookup y inst.fixed_values.entries = some v → v = 0 ∨ v = 1) := by
                        intro q hq y hy
                        have hy_sels : y ∈ sels.entries := (hsels_iff y).mpr (Or.inr ⟨q.1, q.2, hq, hy⟩)
                        rcases hsels_info y hy_sels with ⟨hbin, h01⟩
                        refine ⟨hbin, ?_, h01⟩
                        rw [hlive_iff y]; simp [hy_sels]
                      rcases scan_sos1_reify_claims_loop_spec pvInst view inst hvc hwf row_id live
                        claims.entries hclaims_sel ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩
                        (alloc.vec.Vec.new _) (fun _ h => by cases h)
                        (fun _ h => by simp [alloc.vec.Vec.new] at h) hsscr with ⟨hs_inf, hs_ok⟩
                      cases sscr with
                      | Infeasible cid =>
                        have hr := ok_eq_ok_iff.mp hok; subst hr; exact hs_inf cid rfl
                      | Rejected _ =>
                        have hr := ok_eq_ok_iff.mp hok; subst hr; trivial
                      | Ok red forced off_v =>
                        rcases hs_ok red forced off_v rfl with ⟨hforced_inv, hoff_inv⟩
                        have hlive_nd : live.entries.Nodup :=
                          live.sorted.imp (fun {a b} h heq => by rw [heq] at h; exact Nat.lt_irrefl _ h)
                        have hforced_nd : forced.entries.Nodup :=
                          forced.sorted.imp (fun {a b} h heq => by rw [heq] at h; exact Nat.lt_irrefl _ h)
                        rcases bind_eq_ok hok with ⟨flen, hflen, hok⟩
                        have hflen_val : flen.val = forced.entries.length := by
                          unfold collections.OrderedSet.len at hflen
                          split_ifs at hflen with hle
                          · have h := ok_eq_ok_iff.mp hflen
                            rw [← h]; simp
                          · exact absurd hflen (by simp)
                        rcases bind_eq_ok hok with ⟨tot, htot, hok⟩
                        have htot_val : tot.val = ones.val + forced.entries.length := by
                          have hadd : UScalar.add ones flen = ok tot := htot
                          unfold UScalar.add UScalar.tryMk UScalar.tryMkOpt at hadd
                          split_ifs at hadd with hle
                          · have h := ok_eq_ok_iff.mp hadd
                            rw [← h, ← hflen_val]; simp
                          · exact absurd hadd (by simp)
                        by_cases htot_gt : tot > 1#usize
                        · rw [if_pos htot_gt] at hok
                          have hr := ok_eq_ok_iff.mp hok; subst hr
                          have hgt1 : 1 < ones.val + forced.entries.length := by
                            rw [← htot_val]; simpa [GT.gt, UScalar.lt_equiv] using htot_gt
                          intro x hf
                          have hsb := hsum_bound x hf
                          have hge := (sum_binary_ge_forced_len hlive_nd hforced_nd
                            (fun z hz => (hforced_inv z hz).1) x (hlive_01 x hf)
                            (fun z hz => (hforced_inv z hz).2 x hf)).1
                          have h2 : (2 : ℚ) ≤ (ones.val : ℚ) + (forced.entries.length : ℚ) := by
                            exact_mod_cast (by omega : 2 ≤ ones.val + forced.entries.length)
                          linarith
                        · rw [if_neg htot_gt] at hok
                          have htot_le1 : ones.val + forced.entries.length ≤ 1 := by
                            have : ¬ (1 < tot.val) := by simpa [GT.gt, UScalar.lt_equiv] using htot_gt
                            omega
                          rcases bind_eq_ok hok with ⟨full, hfull_eq, hok⟩
                          have hfull_implies_eq1 : full = true → ones.val + forced.entries.length = 1 := by
                            intro hft
                            by_cases ho1 : ones = 1#usize
                            · have : ones.val = 1 := by rw [ho1]; rfl
                              omega
                            · rw [if_neg ho1] at hfull_eq
                              unfold collections.OrderedSet.is_empty at hfull_eq
                              simp only [bind_ok] at hfull_eq
                              cases hemp : forced.entries.isEmpty with
                              | true => rw [hemp, if_pos rfl] at hfull_eq; rw [← ok_eq_ok_iff.mp hfull_eq] at hft; cases hft
                              | false =>
                                have hne : forced.entries ≠ [] := by intro h; simp [h] at hemp
                                have hpos : 0 < forced.entries.length := List.length_pos_of_ne_nil hne
                                omega
                          have hlive_zero_of_full : full = true →
                              ∀ z ∈ live.entries, z ∉ forced.entries → ∀ x, FullFeasible inst x → x z = 0 := by
                            intro hft z hz hznf x hf
                            have h1 := hfull_implies_eq1 hft
                            have hsb := hsum_bound x hf
                            have hsum_le_flen : (live.entries.map x).sum ≤ (forced.entries.length : ℚ) := by
                              have : (ones.val : ℚ) + (forced.entries.length : ℚ) = 1 := by exact_mod_cast h1
                              linarith
                            exact (sum_binary_ge_forced_len hlive_nd hforced_nd
                              (fun w hw => (hforced_inv w hw).1) x (hlive_01 x hf)
                              (fun w hw => (hforced_inv w hw).2 x hf)).2 hsum_le_flen z hz hznf
                          have hoff_stage_inv : ∀ q ∈ (alloc.vec.Vec.deref off_v).val,
                              (∃ dv, (q.1, dv) ∈ inst.decision_variables.entries) ∧
                              (mapLookup q.2 inst.fixed_values.entries = some 0 →
                                ∀ x, FullFeasible inst x → x q.1 = 0) ∧
                              (full = true → q.2 ∉ forced.entries →
                                ∀ x, FullFeasible inst x → x q.1 = 0) := by
                            intro q hq
                            have hq' : q ∈ off_v.val := by simpa [alloc.vec.Vec.deref] using hq
                            rcases hoff_inv q hq' with ⟨hq_dv, _, hlor0, himp⟩
                            refine ⟨hq_dv, fun hfv0 x hf => ?_, fun hft hnf x hf => ?_⟩
                            · have hmem0 := (mapLookup_eq_some_iff inst.fixed_values.sorted q.2 0).mp hfv0
                              exact himp x hf (hf.2.1 (q.2, 0) hmem0)
                            · rcases hlor0 with hl | hf0
                              · exact himp x hf (hlive_zero_of_full hft q.2 hl hnf x hf)
                              · have hmem0 := (mapLookup_eq_some_iff inst.fixed_values.sorted q.2 0).mp hf0
                                exact himp x hf (hf.2.1 (q.2, 0) hmem0)
                          unfold collections.OrderedMap.new at hok; simp only [bind_ok] at hok
                          cases full with
                          | true =>
                            rw [if_pos rfl] at hok
                            rcases bind_eq_ok hok with ⟨o1, ho1, hok⟩
                            unfold sos1_promotion.stage_live_selector_fixes collections.OrderedSet.iter at ho1
                            simp only [bind_ok] at ho1
                            have hlive_stage_inv : ∀ y ∈ live.entries,
                                (∃ dv, (y, dv) ∈ inst.decision_variables.entries) ∧
                                ∀ x, FullFeasible inst x → x y = if forced.entries.contains y then 1 else 0 := by
                              intro y hy
                              rcases hlive_bin y hy with ⟨dv, hdv, _⟩
                              refine ⟨⟨dv, hdv⟩, fun x hf => ?_⟩
                              cases hcy : forced.entries.contains y with
                              | true => exact (hforced_inv y (List.contains_iff_mem.mp hcy)).2 x hf
                              | false =>
                                exact hlive_zero_of_full rfl y hy
                                  (fun hm => Bool.false_ne_true (hcy ▸ List.contains_iff_mem.mpr hm)) x hf
                            rcases stage_live_selector_fixes_loop_spec pvInst view inst hvc
                              live.entries forced hlive_stage_inv ⟨[], List.Pairwise.nil⟩
                              (fun _ h => by cases h) ho1 with ⟨ho1_none, ho1_some⟩
                            cases o1 with
                            | none =>
                              have hr := ok_eq_ok_iff.mp hok; subst hr; exact ho1_none rfl
                            | some m =>
                              rcases bind_eq_ok hok with ⟨o2, ho2, hok⟩
                              unfold sos1_promotion.stage_off_member_fixes at ho2
                              simp only [ratScalar_zero, bind_ok] at ho2
                              rcases stage_off_member_fixes_loop_spec pvInst view inst hvc
                                (alloc.vec.Vec.deref off_v) true forced hoff_stage_inv m
                                (ho1_some m rfl) 0#usize (Nat.zero_le _) ho2 with ⟨ho2_none, ho2_some⟩
                              cases o2 with
                              | none =>
                                have hr := ok_eq_ok_iff.mp hok; subst hr; exact ho2_none rfl
                              | some m1 =>
                                dsimp only at hok
                                rw [if_pos rfl] at hok
                                have hr := ok_eq_ok_iff.mp hok; subst hr
                                exact ho2_some m1 rfl
                          | false =>
                            rw [if_neg (by decide)] at hok
                            rcases bind_eq_ok hok with ⟨o1, ho1, hok⟩
                            unfold sos1_promotion.stage_off_member_fixes at ho1
                            simp only [ratScalar_zero, bind_ok] at ho1
                            rcases stage_off_member_fixes_loop_spec pvInst view inst hvc
                              (alloc.vec.Vec.deref off_v) false forced hoff_stage_inv
                              ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) 0#usize
                              (Nat.zero_le _) ho1 with ⟨ho1_none, ho1_some⟩
                            cases o1 with
                            | none =>
                              have hr := ok_eq_ok_iff.mp hok; subst hr; exact ho1_none rfl
                            | some m =>
                              dsimp only at hok
                              rw [if_neg (by decide)] at hok
                              rcases bind_eq_ok hok with ⟨b4, _, hok⟩
                              cases b4 with
                              | true =>
                                rw [if_pos rfl] at hok
                                have hr := ok_eq_ok_iff.mp hok; subst hr; exact ho1_some m rfl
                              | false =>
                                rw [if_neg (by decide)] at hok
                                have hr := ok_eq_ok_iff.mp hok; subst hr; exact ho1_some m rfl
                · simp only [hconst, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
                  have hr := ok_eq_ok_iff.mp hok; subst hr; trivial

private theorem reify_sos1_requests_loop_spec {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (l : List (id.ConstraintID × collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (pend pend_out : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (outs outs_out : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
    (der der_out : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ))
    (houts_inf : ∀ p ∈ outs.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x)
    (houts_nd : ∀ p ∈ outs.entries, p.2 ≠ .Determined)
    (hder_spec : ∀ d ∈ der.val, ∀ p ∈ d.2.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2)
    (hok : sos1_promotion.reify_sos1_requests_loop ratScalar pvInst l view exactTol pend outs der =
      ok (pend_out, outs_out, der_out)) :
    (∀ p ∈ outs_out.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ outs_out.entries, p.2 ≠ .Determined) ∧
    (∀ d ∈ der_out.val, ∀ p ∈ d.2.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧ ∀ x, FullFeasible inst x → x p.1 = p.2) := by
  induction l generalizing pend outs der with
  | nil =>
    unfold sos1_promotion.reify_sos1_requests_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok
    rcases Prod.mk.inj hp with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
    exact ⟨houts_inf, houts_nd, hder_spec⟩
  | cons p rest ih =>
    rcases p with ⟨row_id, claims⟩
    unfold sos1_promotion.reify_sos1_requests_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨srr, hsrr, hok⟩
    have hsrr_spec := reify_sos1_row_spec pvInst view inst hvc hwf hsrr
    cases srr with
    | PendingNative red loc =>
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩
      rcases ins with ⟨_, pend1⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨b, _, hok⟩
      cases b with
      | true => rw [if_pos rfl] at hok; exact ih pend1 outs der houts_inf houts_nd hder_spec hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨der1, hder1, hok⟩
        have hder1_val : der1.val = der.val ++ [(row_id, loc)] := vec_push_eq_ok hder1
        apply ih pend1 outs der1 houts_inf houts_nd (fun d hd => ?_) hok
        rw [hder1_val, List.mem_append, List.mem_singleton] at hd
        rcases hd with hd' | rfl
        · exact hder_spec d hd'
        · exact hsrr_spec
    | LeftRegular loc =>
      rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
      rcases ins with ⟨_, outs1⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hins
      simp only [constraintID_raw_id, bind_ok] at hins
      have houts1_eq : outs1.entries = (mapInsertList row_id .LeftRegular outs.entries).2 :=
        congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
      have houts1_inf : ∀ q ∈ outs1.entries, ∀ cid, q.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x := by
        intro q hq cid hcid; rw [houts1_eq] at hq
        rcases (mapInsertList_mem_iff outs.sorted row_id .LeftRegular q).mp hq with rfl | ⟨hq', _⟩
        · cases hcid
        · exact houts_inf q hq' cid hcid
      have houts1_nd : ∀ q ∈ outs1.entries, q.2 ≠ .Determined := by
        intro q hq; rw [houts1_eq] at hq
        rcases (mapInsertList_mem_iff outs.sorted row_id .LeftRegular q).mp hq with rfl | ⟨hq', _⟩
        · intro h; cases h
        · exact houts_nd q hq'
      rcases bind_eq_ok hok with ⟨b, _, hok⟩
      cases b with
      | true => rw [if_pos rfl] at hok; exact ih pend outs1 der houts1_inf houts1_nd hder_spec hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨der1, hder1, hok⟩
        have hder1_val : der1.val = der.val ++ [(row_id, loc)] := vec_push_eq_ok hder1
        apply ih pend outs1 der1 houts1_inf houts1_nd (fun d hd => ?_) hok
        rw [hder1_val, List.mem_append, List.mem_singleton] at hd
        rcases hd with hd' | rfl
        · exact hder_spec d hd'
        · exact hsrr_spec
    | Infeasible cid =>
      rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
      rcases ins with ⟨_, outs1⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hins
      simp only [constraintID_raw_id, bind_ok] at hins
      have houts1_eq : outs1.entries = (mapInsertList row_id (.Infeasible cid) outs.entries).2 :=
        congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
      apply ih pend outs1 der (fun q hq c hc => ?_) (fun q hq => ?_) hder_spec hok
      · rw [houts1_eq] at hq
        rcases (mapInsertList_mem_iff outs.sorted row_id (.Infeasible cid) q).mp hq with rfl | ⟨hq', _⟩
        · exact hsrr_spec
        · exact houts_inf q hq' c hc
      · rw [houts1_eq] at hq
        rcases (mapInsertList_mem_iff outs.sorted row_id (.Infeasible cid) q).mp hq with rfl | ⟨hq', _⟩
        · intro h; cases h
        · exact houts_nd q hq'
    | Rejected err =>
      rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
      rcases ins with ⟨_, outs1⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hins
      simp only [constraintID_raw_id, bind_ok] at hins
      have houts1_eq : outs1.entries = (mapInsertList row_id (.Rejected err) outs.entries).2 :=
        congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
      apply ih pend outs1 der (fun q hq c hc => ?_) (fun q hq => ?_) hder_spec hok
      · rw [houts1_eq] at hq
        rcases (mapInsertList_mem_iff outs.sorted row_id (.Rejected err) q).mp hq with rfl | ⟨hq', _⟩
        · cases hc
        · exact houts_inf q hq' c hc
      · rw [houts1_eq] at hq
        rcases (mapInsertList_mem_iff outs.sorted row_id (.Rejected err) q).mp hq with rfl | ⟨hq', _⟩
        · intro h; cases h
        · exact houts_nd q hq'

/-! ## Section 4: `fold_native_sos1_plan` and `plan_reify_sos1_view_sound` -/

private theorem clone_planned_sos1_rat (pl : sos1_promotion.PlannedSos1BigM ℚ) :
    sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst pl = ok pl := by
  unfold sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone
    sos1.Sos1Constraint.Insts.CoreCloneClone.clone
    id.ConstraintID.Insts.CoreCloneClone.clone
    id.Sos1ConstraintID.Insts.CoreCloneClone.clone
  rw [orderedMap_clone_eq_ok _ _ (fun b => bound_clone_rat_eq b)]
  simp only [orderedMap_clone_varid_eq, orderedSet_clone_eq, bind_ok]

private theorem fold_native_sos1_plan_loop_spec (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (l : List (id.ConstraintID × core.result.Result
      (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hl_sorted : l.Pairwise (fun a b => a.1.val < b.1.val))
    (hl_valid : ∀ p ∈ l, ∀ pl, p.2 = .Ok pl →
      ValidPlannedSos1 inst HostFeasible pl ∧ pl.source_constraint_id = p.1)
    (hl_mono : ∀ p ∈ l, ∀ q ∈ l, ∀ pl ql,
      p.2 = .Ok pl → q.2 = .Ok ql → p.1.val < q.1.val →
      pl.sos1_constraint_id.val < ql.sos1_constraint_id.val)
    (outs outs_out : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
    (promos promos_out : alloc.vec.Vec (sos1_promotion.PlannedSos1BigM ℚ))
    (houts_inf : ∀ p ∈ outs.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x)
    (houts_nd : ∀ p ∈ outs.entries, p.2 ≠ .Determined)
    (hpromos_val : ∀ pl ∈ promos.val, ValidPlannedSos1 inst HostFeasible pl)
    (hsrc_pw : promos.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val))
    (hid_pw : promos.val.Pairwise (fun a b => a.sos1_constraint_id.val < b.sos1_constraint_id.val))
    (hsep_src : ∀ a ∈ promos.val, ∀ q ∈ l, a.source_constraint_id.val < q.1.val)
    (hsep_id : ∀ a ∈ promos.val, ∀ q ∈ l, ∀ ql, q.2 = .Ok ql →
      a.sos1_constraint_id.val < ql.sos1_constraint_id.val)
    (hok : sos1_promotion.fold_native_sos1_plan_loop ratScalar l outs promos =
      ok (outs_out, promos_out)) :
    (∀ p ∈ outs_out.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ outs_out.entries, p.2 ≠ .Determined) ∧
    (∀ pl ∈ promos_out.val, ValidPlannedSos1 inst HostFeasible pl) ∧
    promos_out.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val) ∧
    promos_out.val.Pairwise (fun a b => a.sos1_constraint_id.val < b.sos1_constraint_id.val) ∧
    (∀ pl ∈ promos_out.val, pl ∈ promos.val ∨ ∃ p ∈ l, p.2 = .Ok pl) := by
  induction l generalizing outs promos with
  | nil =>
    unfold sos1_promotion.fold_native_sos1_plan_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, rfl⟩
    exact ⟨houts_inf, houts_nd, hpromos_val, hsrc_pw, hid_pw, fun pl h => Or.inl h⟩
  | cons p rest ih =>
    rcases p with ⟨row_id, res⟩
    rcases List.pairwise_cons.mp hl_sorted with ⟨hhd, htl⟩
    have hrest_valid : ∀ q ∈ rest, ∀ pl, q.2 = .Ok pl →
        ValidPlannedSos1 inst HostFeasible pl ∧ pl.source_constraint_id = q.1 :=
      fun q hq => hl_valid q (List.mem_cons_of_mem _ hq)
    have hrest_mono : ∀ q1 ∈ rest, ∀ q2 ∈ rest, ∀ pl ql,
        q1.2 = .Ok pl → q2.2 = .Ok ql → q1.1.val < q2.1.val →
        pl.sos1_constraint_id.val < ql.sos1_constraint_id.val :=
      fun q1 h1 q2 h2 => hl_mono q1 (List.mem_cons_of_mem _ h1) q2 (List.mem_cons_of_mem _ h2)
    unfold sos1_promotion.fold_native_sos1_plan_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases res with
    | Err err =>
      rcases bind_eq_ok hok with ⟨err', _, hok⟩
      rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
      rcases ins with ⟨_, outs1⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hins
      simp only [constraintID_raw_id, bind_ok] at hins
      have houts1_eq : outs1.entries = (mapInsertList row_id (.Rejected (.Promotion err')) outs.entries).2 :=
        congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
      rcases ih htl hrest_valid hrest_mono outs1 promos
        (fun q hq c hc => by
          rw [houts1_eq] at hq
          rcases (mapInsertList_mem_iff outs.sorted row_id _ q).mp hq with rfl | ⟨hq', _⟩
          · cases hc
          · exact houts_inf q hq' c hc)
        (fun q hq => by
          rw [houts1_eq] at hq
          rcases (mapInsertList_mem_iff outs.sorted row_id _ q).mp hq with rfl | ⟨hq', _⟩
          · intro h; cases h
          · exact houts_nd q hq')
        hpromos_val hsrc_pw hid_pw
        (fun a ha q hq => hsep_src a ha q (List.mem_cons_of_mem _ hq))
        (fun a ha q hq => hsep_id a ha q (List.mem_cons_of_mem _ hq)) hok with
        ⟨h1, h2, h3, h4, h5, h6⟩
      refine ⟨h1, h2, h3, h4, h5, fun pl hpl => ?_⟩
      rcases h6 pl hpl with h | ⟨q, hq, hqeq⟩
      · exact Or.inl h
      · exact Or.inr ⟨q, List.mem_cons_of_mem _ hq, hqeq⟩
    | Ok planned =>
      rcases hl_valid (row_id, .Ok planned) List.mem_cons_self planned rfl with ⟨hpl_val, hpl_src⟩
      rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
      rcases ins with ⟨_, outs1⟩
      simp only [uncurry_apply_pair] at hok
      unfold collections.OrderedMap.insert at hins
      simp only [constraintID_raw_id, bind_ok] at hins
      have houts1_eq : outs1.entries = (mapInsertList row_id (.Promoted planned.sos1_constraint_id) outs.entries).2 :=
        congrArg (·.entries) (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2.symm
      rw [clone_planned_sos1_rat, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨promos1, hpromos1, hok⟩
      have hpush_val : promos1.val = promos.val ++ [planned] := vec_push_eq_ok hpromos1
      have hsrc_pw1 : promos1.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val) := by
        rw [hpush_val, List.pairwise_append]
        refine ⟨hsrc_pw, List.pairwise_singleton _ _, fun a ha b hb => ?_⟩
        rw [List.mem_singleton] at hb; subst b; rw [hpl_src]
        exact hsep_src a ha (row_id, .Ok planned) List.mem_cons_self
      have hid_pw1 : promos1.val.Pairwise (fun a b => a.sos1_constraint_id.val < b.sos1_constraint_id.val) := by
        rw [hpush_val, List.pairwise_append]
        refine ⟨hid_pw, List.pairwise_singleton _ _, fun a ha b hb => ?_⟩
        rw [List.mem_singleton] at hb; subst b
        exact hsep_id a ha (row_id, .Ok planned) List.mem_cons_self planned rfl
      rcases ih htl hrest_valid hrest_mono outs1 promos1
        (fun q hq c hc => by
          rw [houts1_eq] at hq
          rcases (mapInsertList_mem_iff outs.sorted row_id _ q).mp hq with rfl | ⟨hq', _⟩
          · cases hc
          · exact houts_inf q hq' c hc)
        (fun q hq => by
          rw [houts1_eq] at hq
          rcases (mapInsertList_mem_iff outs.sorted row_id _ q).mp hq with rfl | ⟨hq', _⟩
          · intro h; cases h
          · exact houts_nd q hq')
        (fun pl' hpl' => by
          rw [hpush_val, List.mem_append, List.mem_singleton] at hpl'
          rcases hpl' with h | heq
          · exact hpromos_val pl' h
          · subst pl'; exact hpl_val)
        hsrc_pw1 hid_pw1
        (fun a ha q hq => by
          rw [hpush_val, List.mem_append, List.mem_singleton] at ha
          rcases ha with h | heq
          · exact hsep_src a h q (List.mem_cons_of_mem _ hq)
          · subst a; rw [hpl_src]; exact hhd q hq)
        (fun a ha q hq ql hql => by
          rw [hpush_val, List.mem_append, List.mem_singleton] at ha
          rcases ha with h | heq
          · exact hsep_id a h q (List.mem_cons_of_mem _ hq) ql hql
          · subst a
            exact hl_mono (row_id, .Ok planned) List.mem_cons_self q (List.mem_cons_of_mem _ hq)
              planned ql rfl hql (hhd q hq)) hok with ⟨h1, h2, h3, h4, h5, h6⟩
      refine ⟨h1, h2, h3, h4, h5, fun pl' hpl' => ?_⟩
      rcases h6 pl' hpl' with h | ⟨q, hq, hqeq⟩
      · rw [hpush_val, List.mem_append, List.mem_singleton] at h
        rcases h with h0 | heq
        · exact Or.inl h0
        · subst pl'; exact Or.inr ⟨(row_id, .Ok planned), List.mem_cons_self, rfl⟩
      · exact Or.inr ⟨q, List.mem_cons_of_mem _ hq, hqeq⟩

/-- Internal postcondition for `plan_reify_and_promote_sos1_big_m`, exposing all
structural invariants needed by `Proofs.Sos1Reification`. -/
def Sos1PlanInternalSpec (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (res : core.result.Result (sos1_promotion.Sos1ReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)) : Prop :=
  match res with
  | .Err _ => ∀ x, ¬ FullFeasible inst x
  | .Ok plan =>
    (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid → ∀ x, ¬ FullFeasible inst x) ∧
    (∀ p ∈ plan.outcomes.entries, p.2 ≠ .Determined) ∧
    (∀ pl ∈ plan.promotions.val, ValidPlannedSos1 inst HostFeasible pl) ∧
    plan.promotions.val.Pairwise (fun a b => a.source_constraint_id.val < b.source_constraint_id.val) ∧
    plan.promotions.val.Pairwise (fun a b => a.sos1_constraint_id.val < b.sos1_constraint_id.val) ∧
    (∀ pl ∈ plan.promotions.val,
      ∃ lo : Std.U64, inst.next_constraint_id = some lo ∧ lo.val ≤ pl.sos1_constraint_id.val) ∧
    (∀ pl1 ∈ plan.promotions.val, ∀ pl2 ∈ plan.promotions.val,
      pl1.source_constraint_id ≠ pl2.source_constraint_id →
      ∀ r ∈ pl1.relaxed_constraint_ids.entries, r ∉ pl2.relaxed_constraint_ids.entries) ∧
    (∀ p ∈ plan.tightened_bounds.entries,
      ValidBound p.2 ∧
      ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧
        Sos1MemberKind dv.kind ∧
        (Sos1MemberKind dv.kind → ∀ v, BoundHolds p.2 v → BoundHolds dv.bound v) ∧
        (∀ x, HostFeasible x → BoundHolds p.2 (x p.1))) ∧
    (∀ pl ∈ plan.promotions.val, ∀ q ∈ pl.tightened_bounds.entries,
      ∃ b', (q.1, b') ∈ plan.tightened_bounds.entries ∧ ∀ v, BoundHolds b' v → BoundHolds q.2 v) ∧
    (∀ pl ∈ plan.promotions.val, ∀ q ∈ pl.fresh_selectors.entries,
      mapLookup q.2 plan.tightened_bounds.entries = mapLookup q.2 pl.tightened_bounds.entries) ∧
    (∀ p ∈ plan.derived_fixes.entries,
      (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries) ∧
      ∀ x, FullFeasible inst x → x p.1 = p.2)

theorem plan_reify_sos1_view_internal {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {res : core.result.Result (sos1_promotion.Sos1ReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)}
    (hplan : sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar pvInst view request exactTol =
      ok res) :
    Sos1PlanInternalSpec inst HostFeasible res := by
  unfold sos1_promotion.plan_reify_and_promote_sos1_big_m at hplan
  rcases bind_eq_ok hplan with ⟨trip, hreq, hplan⟩
  rcases trip with ⟨pend, init_outs, der⟩
  unfold sos1_promotion.reify_sos1_requests collections.OrderedMap.new
    collections.OrderedMap.iter at hreq
  simp only [bind_ok] at hreq
  rcases reify_sos1_requests_loop_spec pvInst view inst hvc hwf request.entries
    ⟨[], List.Pairwise.nil⟩ pend ⟨[], List.Pairwise.nil⟩ init_outs
    (alloc.vec.Vec.new _) der (fun _ h => by cases h) (fun _ h => by cases h)
    (fun _ h => by simp [alloc.vec.Vec.new] at h) hreq with ⟨hinit_inf, hinit_nd, hder_spec⟩
  rcases bind_eq_ok hplan with ⟨native, hnative, hplan⟩
  rcases plan_promote_sos1_big_m_spec pvInst view inst HostFeasible hrelax hclip hvc hnative with
    ⟨hnat_val, hnat_mono, hnat_ge, hnat_disj, hnat_tb_inv, hnat_tb_sub, hnat_tb_fr⟩
  rcases bind_eq_ok hplan with ⟨fp, hfold, hplan⟩
  rcases fp with ⟨outs, promos⟩
  simp only [uncurry_apply_pair] at hplan
  unfold sos1_promotion.fold_native_sos1_plan collections.OrderedMap.iter at hfold
  simp only [bind_ok] at hfold
  rcases fold_native_sos1_plan_loop_spec inst HostFeasible native.entries.entries native.entries.sorted
    hnat_val hnat_mono init_outs outs (alloc.vec.Vec.new _) promos hinit_inf hinit_nd
    (fun _ h => by simp [alloc.vec.Vec.new] at h) (by simp [alloc.vec.Vec.new])
    (by simp [alloc.vec.Vec.new]) (fun _ h => by simp [alloc.vec.Vec.new] at h)
    (fun _ h => by simp [alloc.vec.Vec.new] at h) hfold with
    ⟨houts_inf, houts_nd, hpromos_val, hsrc_pw, hid_pw, hpromos_from⟩
  have hpl_in_nat : ∀ pl ∈ promos.val, ∃ p ∈ native.entries.entries, p.2 = .Ok pl ∧ pl.source_constraint_id = p.1 := by
    intro pl hpl
    rcases hpromos_from pl hpl with hnil | ⟨p, hp, hpeq⟩
    · simp [alloc.vec.Vec.new] at hnil
    · exact ⟨p, hp, hpeq, (hnat_val p hp pl hpeq).2⟩
  rcases bind_eq_ok hplan with ⟨rmerge, hmerge, hplan⟩
  unfold promotion.merge_derived_fixes collections.OrderedMap.new at hmerge
  rw [bind_ok] at hmerge
  have hmerge_spec := merge_derived_fixes_loop_spec pvInst view inst hvc outs der hder_spec
    ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) 0#usize (Nat.zero_le _) hmerge
  cases rmerge with
  | Err inf =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hplan
    have hr := ok_eq_ok_iff.mp hplan; subst hr; exact hmerge_spec
  | Ok fixes =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hplan
    have hr := ok_eq_ok_iff.mp hplan; subst hr
    refine ⟨houts_inf, houts_nd, hpromos_val, hsrc_pw, hid_pw, ?_, ?_, ?_, ?_, ?_, hmerge_spec⟩
    · intro pl hpl; rcases hpl_in_nat pl hpl with ⟨p, hp, hpeq, _⟩; exact hnat_ge p hp pl hpeq
    · intro pl1 h1 pl2 h2 hne
      rcases hpl_in_nat pl1 h1 with ⟨p1, hp1, h1eq, hs1⟩
      rcases hpl_in_nat pl2 h2 with ⟨p2, hp2, h2eq, hs2⟩
      exact hnat_disj p1 hp1 pl1 h1eq p2 hp2 pl2 h2eq (by rw [← hs1, ← hs2]; exact hne)
    · exact hnat_tb_inv
    · intro pl hpl; rcases hpl_in_nat pl hpl with ⟨p, hp, hpeq, _⟩; exact hnat_tb_sub p hp pl hpeq
    · intro pl hpl; rcases hpl_in_nat pl hpl with ⟨p, hp, hpeq, _⟩; exact hnat_tb_fr p hp pl hpeq

private theorem selector_obstacle_none_nondep {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    {s : id.VariableID} {card : id.ConstraintID} {ul ll : Option id.ConstraintID}
    (hok : sos1_promotion.selector_obstacle ratScalar pvInst view s card ul ll = ok none) :
    pvInst.is_dependent view s = ok false := by
  unfold sos1_promotion.selector_obstacle at hok
  rcases bind_eq_ok hok with ⟨o1, _, hok⟩
  cases o1 with
  | some _ => simp only [core.option.Option.is_some] at hok; cases ok_eq_ok_iff.mp hok
  | none =>
    simp only [core.option.Option.is_some] at hok
    rw [if_neg (by decide)] at hok
    rcases bind_eq_ok hok with ⟨bdep, hbdep, hok⟩
    cases bdep with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false => exact hbdep

private theorem validate_sos1_members_loop_nondep {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (resolved : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (l : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (hsub : ∀ p ∈ l, p ∈ resolved.entries)
    (members members_out : collections.OrderedSet id.VariableID)
    (fresh fresh_out : collections.OrderedMap id.VariableID id.VariableID)
    (relaxed relaxed_out : collections.OrderedSet id.ConstraintID)
    (hfr_nd : ∀ q ∈ fresh.entries, pvInst.is_dependent view q.1 = ok false ∧
      ∃ cl ul ll, (q.1, cl) ∈ resolved.entries ∧
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector cl = ok (some (q.2, ul, ll)))
    (hok : sos1_promotion.validate_sos1_members_loop ratScalar pvInst l view tightened
      members fresh relaxed 0 1 = ok (.Ok (members_out, fresh_out, relaxed_out))) :
    ∀ q ∈ fresh_out.entries, pvInst.is_dependent view q.1 = ok false ∧
      ∃ cl ul ll, (q.1, cl) ∈ resolved.entries ∧
        sos1_promotion.Sos1BigMSelectorClaim.linked_selector cl = ok (some (q.2, ul, ll)) := by
  induction l generalizing members fresh relaxed with
  | nil =>
    unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; injection hp with hp
    rcases Prod.mk.inj hp with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, _⟩
    exact hfr_nd
  | cons p rest ih =>
    rcases p with ⟨member, claim⟩
    have hpmem : (member, claim) ∈ resolved.entries := hsub (member, claim) List.mem_cons_self
    have hrest_sub : ∀ q ∈ rest, q ∈ resolved.entries := fun q hq => hsub q (List.mem_cons_of_mem _ hq)
    unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨odv, _, hok⟩
    cases odv with
    | none => dsimp only at hok; cases ok_eq_ok_iff.mp hok
    | some dv =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨bfin, _, hok⟩
      cases bfin with
      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
      | true =>
        rw [if_pos rfl] at hok
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        rcases bind_eq_ok hok with ⟨buns, _, hok⟩
        cases buns with
        | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
        | false =>
          rw [if_neg (by decide)] at hok
          rcases bind_eq_ok hok with ⟨ofx, _, hok⟩
          cases ofx with
          | some _ => simp only [core.option.Option.is_some] at hok; cases ok_eq_ok_iff.mp hok
          | none =>
            simp only [core.option.Option.is_some] at hok
            rw [if_neg (by decide)] at hok
            rcases bind_eq_ok hok with ⟨bdep, hbdep, hok⟩
            cases bdep with
            | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
            | false =>
              rw [if_neg (by decide)] at hok
              rcases bind_eq_ok hok with ⟨ins_m, _, hok⟩
              rcases ins_m with ⟨_, members1⟩
              simp only [uncurry_apply_pair] at hok
              rcases bind_eq_ok hok with ⟨ols, hols, hok⟩
              cases ols with
              | none =>
                dsimp only at hok
                rcases bind_eq_ok hok with ⟨b5, _, hok⟩
                cases b5 with
                | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [if_neg (by decide)] at hok
                  exact ih hrest_sub members1 fresh relaxed hfr_nd hok
              | some trip =>
                rcases trip with ⟨sel, ul, ll⟩
                dsimp only at hok
                rcases bind_eq_ok hok with ⟨b5, _, hok⟩
                cases b5 with
                | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [if_neg (by decide)] at hok
                  rcases bind_eq_ok hok with ⟨odv1, _, hok⟩
                  cases odv1 with
                  | none => dsimp only at hok; cases ok_eq_ok_iff.mp hok
                  | some dv1 =>
                    dsimp only at hok
                    rcases bind_eq_ok hok with ⟨_, _, hok⟩
                    rcases bind_eq_ok hok with ⟨b6, _, hok⟩
                    cases b6 with
                    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                    | false =>
                      rw [if_neg (by decide)] at hok
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨b8, _, hok⟩
                      cases b8 with
                      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
                      | true =>
                        rw [if_pos rfl] at hok
                        rcases bind_eq_ok hok with ⟨vr1, _, hok⟩
                        rcases vr1 with ⟨r1, rel1⟩
                        simp only [uncurry_apply_pair] at hok
                        cases r1 with
                        | Err _ => simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
                        | Ok _ =>
                          simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
                          rcases bind_eq_ok hok with ⟨vr2, _, hok⟩
                          rcases vr2 with ⟨r2, rel2⟩
                          simp only [uncurry_apply_pair] at hok
                          cases r2 with
                          | Err _ => simp only [bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
                          | Ok _ =>
                            simp only [bind_ok] at hok
                            rcases bind_eq_ok hok with ⟨ins_f, hins_f, hok⟩
                            rcases ins_f with ⟨_, fresh1⟩
                            simp only [uncurry_apply_pair] at hok
                            unfold collections.OrderedMap.insert at hins_f
                            simp only [variableID_raw_id, bind_ok] at hins_f
                            have hf1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins_f)).2
                            have hf1_nd : ∀ q ∈ fresh1.entries, pvInst.is_dependent view q.1 = ok false ∧
                                ∃ cl ul' ll', (q.1, cl) ∈ resolved.entries ∧
                                  sos1_promotion.Sos1BigMSelectorClaim.linked_selector cl = ok (some (q.2, ul', ll')) := by
                              intro q hq
                              rw [← hf1_eq] at hq
                              rcases (mapInsertList_mem_iff fresh.sorted member sel q).mp hq with rfl | ⟨hq0, _⟩
                              · exact ⟨hbdep, claim, ul, ll, hpmem, hols⟩
                              · exact hfr_nd q hq0
                            exact ih hrest_sub members1 fresh1 rel2 hf1_nd hok

private theorem build_sos1_candidate_fresh_nondep {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    {cardinality : id.ConstraintID}
    {claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim}
    {cand : sos1_promotion.Sos1Candidate ℚ}
    (hok : sos1_promotion.build_sos1_candidate ratScalar pvInst view cardinality claims = ok (.Ok cand)) :
    ∀ q ∈ cand.fresh_selectors.entries,
      pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false := by
  unfold sos1_promotion.build_sos1_candidate at hok
  rcases bind_eq_ok hok with ⟨r0, hr0, hok⟩
  cases r0 with
  | Err _ => simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
  | Ok resolved =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
    unfold sos1_promotion.resolve_fresh_if_isolated collections.OrderedMap.new
      collections.OrderedMap.iter at hr0
    simp only [bind_ok] at hr0
    have hfii_iso := resolve_fresh_if_isolated_loop_spec pvInst view cardinality
      claims.entries ⟨[], List.Pairwise.nil⟩ resolved (fun _ _ _ _ h => by cases h) hr0
    rcases bind_eq_ok hok with ⟨be, _, hok⟩
    cases be with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨r1, _, hok⟩
      cases r1 with
      | Err _ => simp only [bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
      | Ok tightened =>
        simp only [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨r2, hr2, hok⟩
        cases r2 with
        | Err _ => simp only [bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
        | Ok trip =>
          rcases trip with ⟨members, fresh_sels, relaxed0⟩
          simp only [bind_ok, uncurry_apply_pair] at hok
          unfold sos1_promotion.validate_sos1_members collections.OrderedSet.new
            collections.OrderedMap.new collections.OrderedMap.iter at hr2
          simp only [ratScalar_zero, ratScalar_one, bind_ok] at hr2
          have hfr_nd := validate_sos1_members_loop_nondep pvInst view resolved tightened
            resolved.entries (fun _ h => h) ⟨[], List.Pairwise.nil⟩ members
            ⟨[], List.Pairwise.nil⟩ fresh_sels ⟨[], List.Pairwise.nil⟩ relaxed0
            (fun _ h => by cases h) hr2
          rcases bind_eq_ok hok with ⟨ins_c, _, hok⟩
          rcases ins_c with ⟨b1, _⟩
          simp only [uncurry_apply_pair] at hok
          cases b1 with
          | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
          | true =>
            rw [if_pos rfl] at hok
            rcases bind_eq_ok hok with ⟨r3, _, hok⟩
            cases r3 with
            | Err _ => simp only [bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
            | Ok _ =>
              simp only [bind_ok] at hok
              rcases bind_eq_ok hok with ⟨r4, hr4, hok⟩
              cases r4 with
              | Err _ => simp only [bind_ok, from_residual_err_eq] at hok; cases ok_eq_ok_iff.mp hok
              | Ok _ =>
                simp only [bind_ok] at hok
                unfold sos1_promotion.check_surviving_fresh_obstacles collections.OrderedMap.iter at hr4
                simp only [bind_ok] at hr4
                have hf_iso := check_surviving_fresh_obstacles_loop_spec pvInst view cardinality
                  resolved.entries hr4
                rcases bind_eq_ok hok with ⟨r5, _, hok⟩
                cases r5 with
                | Err _ => dsimp only at hok; cases ok_eq_ok_iff.mp hok
                | Ok sos1_c =>
                  dsimp only at hok
                  have hc := ok_eq_ok_iff.mp hok; injection hc with hc; subst hc
                  intro ⟨m, s⟩ hms
                  rcases hfr_nd (m, s) hms with ⟨hm_nd, cl, ul, ll, hclm, hls⟩
                  refine ⟨hm_nd, selector_obstacle_none_nondep pvInst view (card := cardinality) (ul := ul) (ll := ll) ?_⟩
                  cases cl with
                  | Reused => unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls; cases ok_eq_ok_iff.mp hls
                  | Fresh s' ul' ll' =>
                    unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls
                    have heq := Option.some.inj (ok_eq_ok_iff.mp hls)
                    rcases Prod.mk.inj heq with ⟨rfl, hp2⟩; rcases Prod.mk.inj hp2 with ⟨rfl, rfl⟩
                    exact hf_iso m s' ul' ll' hclm
                  | FreshIfIsolated s' ul' ll' =>
                    unfold sos1_promotion.Sos1BigMSelectorClaim.linked_selector at hls
                    have heq := Option.some.inj (ok_eq_ok_iff.mp hls)
                    rcases Prod.mk.inj heq with ⟨rfl, hp2⟩; rcases Prod.mk.inj hp2 with ⟨rfl, rfl⟩
                    exact hfii_iso m s' ul' ll' hclm

private theorem check_sos1_candidates_loop_fresh_nondep {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (l : List (id.ConstraintID × collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (acc out : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hacc : ∀ c cand, (c, .Ok cand) ∈ acc.entries →
      ∀ q ∈ cand.fresh_selectors.entries,
        pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false)
    (hok : sos1_promotion.check_sos1_candidates_loop ratScalar pvInst l view acc = ok out) :
    ∀ c cand, (c, .Ok cand) ∈ out.entries →
      ∀ q ∈ cand.fresh_selectors.entries,
        pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false := by
  induction l generalizing acc with
  | nil =>
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hp := ok_eq_ok_iff.mp hok; subst hp; exact hacc
  | cons p rest ih =>
    rcases p with ⟨card, claims⟩
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨res, hres, hok⟩
    rcases bind_eq_ok hok with ⟨ins, hins, hok⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    apply ih acc1 _ hok
    intro c cand hc
    rw [← hacc1_eq] at hc
    rcases (mapInsertList_mem_iff acc.sorted card res (c, .Ok cand)).mp hc with heq | ⟨hc0, _⟩
    · rcases Prod.mk.inj heq with ⟨rfl, rfl⟩
      exact build_sos1_candidate_fresh_nondep pvInst view hres
    · exact hacc c cand hc0

private theorem allocate_sos1_ids_loop_fresh_prop
    (P : collections.OrderedMap id.VariableID id.VariableID → Prop)
    (l : List (id.ConstraintID × core.result.Result (sos1_promotion.Sos1Candidate ℚ)
      (sos1_promotion.Sos1PromotionError ℚ)))
    (hl : ∀ c cand, (c, .Ok cand) ∈ l → P cand.fresh_selectors)
    (nid : Option Std.U64)
    (acc out : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (tb tb_out : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hacc : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl → P pl.fresh_selectors)
    (scnt : Usize)
    (hok : sos1_promotion.allocate_sos1_ids_and_bounds_loop ratScalar l nid scnt acc tb =
      ok (out, tb_out)) :
    ∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl → P pl.fresh_selectors := by
  induction l generalizing nid acc tb with
  | nil =>
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    rcases Prod.mk.inj (ok_eq_ok_iff.mp hok) with ⟨rfl, _⟩
    exact hacc
  | cons p rest ih =>
    rcases p with ⟨card, res⟩
    have hl_rest : ∀ c cand, (c, .Ok cand) ∈ rest → P cand.fresh_selectors :=
      fun c cand hc => hl c cand (List.mem_cons_of_mem _ hc)
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨quad, hquad, hok1⟩
    rcases quad with ⟨nid1, tb1, it2, entry⟩
    have hstep : it2 = rest ∧ (∀ pl, entry = .Ok pl → P pl.fresh_selectors) := by
      cases res with
      | Err e =>
        rcases bind_eq_ok hquad with ⟨e', _, hquad⟩
        have hq := ok_eq_ok_iff.mp hquad
        rcases Prod.mk.inj hq with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨_, h3⟩
        rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
        exact ⟨rfl, fun _ hc => by cases hc⟩
      | Ok cand =>
        dsimp only at hquad
        rcases bind_eq_ok hquad with ⟨rc, _, hquad⟩
        cases rc with
        | Err _ =>
          have hq := ok_eq_ok_iff.mp hquad
          rcases Prod.mk.inj hq with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨_, h3⟩
          rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
          exact ⟨rfl, fun _ hc => by cases hc⟩
        | Ok _ =>
          cases nid with
          | none =>
            simp only [bind_ok] at hquad
            have hq := ok_eq_ok_iff.mp hquad
            rcases Prod.mk.inj hq with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨_, h3⟩
            rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
            exact ⟨rfl, fun _ hc => by cases hc⟩
          | some raw =>
            rcases bind_eq_ok hquad with ⟨tr, htr, hquad⟩
            rcases tr with ⟨o1, om, r⟩
            simp only [uncurry_apply_pair] at hquad
            have hq := ok_eq_ok_iff.mp hquad
            rcases Prod.mk.inj hq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
            rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
            rcases bind_eq_ok htr with ⟨_, _, htr⟩
            rcases bind_eq_ok htr with ⟨_, _, htr⟩
            rcases bind_eq_ok htr with ⟨_, _, htr⟩
            rcases bind_eq_ok htr with ⟨_, _, htr⟩
            rcases bind_eq_ok htr with ⟨_, _, htr⟩
            rcases bind_eq_ok htr with ⟨om1, hom1, htr⟩
            rcases bind_eq_ok htr with ⟨_, _, htr⟩
            have ht := ok_eq_ok_iff.mp htr
            rcases Prod.mk.inj ht with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨_, rfl⟩
            refine ⟨rfl, fun pl hpl => ?_⟩
            injection hpl with hpl; subst hpl
            rw [orderedMap_clone_eq_ok _ _ (fun _ => rfl)] at hom1
            have hfeq := ok_eq_ok_iff.mp hom1; subst hfeq
            exact hl card cand List.mem_cons_self
    rcases hstep with ⟨rfl, hentry⟩
    rcases bind_eq_ok hok1 with ⟨ins, hins, hok2⟩
    rcases ins with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok2
    unfold collections.OrderedMap.insert at hins
    simp only [constraintID_raw_id, bind_ok] at hins
    have hacc1_eq := (Prod.mk.inj (ok_eq_ok_iff.mp hins)).2
    apply ih hl_rest nid1 acc1 tb1 _ hok2
    intro q hq pl hpl
    rw [← hacc1_eq] at hq
    rcases (mapInsertList_mem_iff acc.sorted card entry q).mp hq with rfl | ⟨hq0, _⟩
    · exact hentry pl hpl
    · exact hacc q hq0 pl hpl

private theorem plan_reify_sos1_fresh_nondep {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {plan : sos1_promotion.Sos1ReificationPlan ℚ}
    (hplan : sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar pvInst view request exactTol =
      ok (.Ok plan)) :
    ∀ pl ∈ plan.promotions.val, ∀ q ∈ pl.fresh_selectors.entries,
      pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false := by
  unfold sos1_promotion.plan_reify_and_promote_sos1_big_m at hplan
  rcases bind_eq_ok hplan with ⟨trip, hreq, hplan⟩
  rcases trip with ⟨pend, init_outs, der⟩
  unfold sos1_promotion.reify_sos1_requests collections.OrderedMap.new
    collections.OrderedMap.iter at hreq
  simp only [bind_ok] at hreq
  rcases reify_sos1_requests_loop_spec pvInst view inst hvc hwf request.entries
    ⟨[], List.Pairwise.nil⟩ pend ⟨[], List.Pairwise.nil⟩ init_outs
    (alloc.vec.Vec.new _) der (fun _ h => by cases h) (fun _ h => by cases h)
    (fun _ h => by simp [alloc.vec.Vec.new] at h) hreq with ⟨hinit_inf, hinit_nd, _⟩
  rcases bind_eq_ok hplan with ⟨native, hnative, hplan⟩
  rcases bind_eq_ok hplan with ⟨fp, hfold, hplan⟩
  rcases fp with ⟨outs, promos⟩
  simp only [uncurry_apply_pair] at hplan
  rcases bind_eq_ok hplan with ⟨rmerge, _, hplan⟩
  cases rmerge with
  | Err _ => simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok, from_residual_err_eq] at hplan; cases ok_eq_ok_iff.mp hplan
  | Ok fixes =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hplan
    have hr := ok_eq_ok_iff.mp hplan; injection hr with hr; subst hr
    have hnat_nd : ∀ p ∈ native.entries.entries, ∀ pl, p.2 = .Ok pl →
        ∀ q ∈ pl.fresh_selectors.entries,
          pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false := by
      unfold sos1_promotion.plan_promote_sos1_big_m at hnative
      rcases bind_eq_ok hnative with ⟨initial, hinit, hnative⟩
      unfold sos1_promotion.check_sos1_candidates collections.OrderedMap.new
        collections.OrderedMap.iter at hinit
      simp only [bind_ok] at hinit
      have hinit_nd := check_sos1_candidates_loop_fresh_nondep pvInst view pend.entries
        ⟨[], List.Pairwise.nil⟩ initial (fun _ _ h => by cases h) hinit
      rcases bind_eq_ok hnative with ⟨conflicts, _, hnative⟩
      rcases bind_eq_ok hnative with ⟨rec_pair, hrec, hnative⟩
      rcases rec_pair with ⟨reconciled, scnt⟩
      simp only [uncurry_apply_pair] at hnative
      unfold sos1_promotion.apply_sos1_conflicts collections.OrderedMap.new
        collections.OrderedMap.iter at hrec
      simp only [bind_ok] at hrec
      have hrec_s := apply_sos1_conflicts_loop_spec initial.entries conflicts
        ⟨[], List.Pairwise.nil⟩ reconciled 0#usize scnt
        (fun _ _ h => by cases h)
        (fun c cand => (c, .Ok cand) ∈ initial.entries)
        (fun _ _ h => by cases h) (fun _ _ h => h) hrec
      rw [hvc.2.2.2.2.2.1, bind_ok] at hnative
      rcases bind_eq_ok hnative with ⟨bcap, _, hnative⟩
      cases bcap with
      | false =>
        rw [if_neg (by decide)] at hnative
        rcases bind_eq_ok hnative with ⟨om, hom, hnative⟩
        unfold collections.OrderedMap.new at hnative; simp only [bind_ok] at hnative
        have hp := ok_eq_ok_iff.mp hnative; subst hp
        unfold sos1_promotion.reject_sos1_for_id_exhaustion collections.OrderedMap.new
          collections.OrderedMap.iter at hom
        simp only [bind_ok] at hom
        have hno := reject_sos1_for_id_exhaustion_loop_no_ok reconciled.entries scnt
          ⟨[], List.Pairwise.nil⟩ om (fun _ h => by cases h) hom
        exact fun p hp pl hpl => absurd hpl (hno p hp pl)
      | true =>
        rw [if_pos rfl] at hnative
        unfold sos1_promotion.allocate_sos1_ids_and_bounds collections.OrderedMap.new
          collections.OrderedMap.iter at hnative
        simp only [bind_ok] at hnative
        rcases bind_eq_ok hnative with ⟨pr, hpr, hnative⟩
        rcases pr with ⟨om, tb⟩
        simp only [uncurry_apply_pair] at hnative
        have hp := ok_eq_ok_iff.mp hnative; subst hp
        exact allocate_sos1_ids_loop_fresh_prop
          (fun fr => ∀ q ∈ fr.entries, pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false)
          reconciled.entries (fun c cand hc => hinit_nd c cand (hrec_s c cand hc).1)
          inst.next_constraint_id ⟨[], List.Pairwise.nil⟩ om ⟨[], List.Pairwise.nil⟩ tb
          (fun _ h => by cases h) scnt hpr
    rcases plan_promote_sos1_big_m_spec pvInst view inst (fun _ => False) (fun _ h => h.elim)
      (fun _ _ _ _ _ _ _ _ hx => hx.elim) hvc hnative with ⟨hnat_val, hnat_mono, _⟩
    unfold sos1_promotion.fold_native_sos1_plan collections.OrderedMap.iter at hfold
    simp only [bind_ok] at hfold
    rcases fold_native_sos1_plan_loop_spec inst (fun _ => False) native.entries.entries native.entries.sorted
      hnat_val hnat_mono init_outs outs (alloc.vec.Vec.new _) promos
      hinit_inf hinit_nd (fun _ h => by simp [alloc.vec.Vec.new] at h)
      (by simp [alloc.vec.Vec.new]) (by simp [alloc.vec.Vec.new])
      (fun _ h => by simp [alloc.vec.Vec.new] at h)
      (fun _ h => by simp [alloc.vec.Vec.new] at h) hfold with ⟨_, _, _, _, _, hpl_in⟩
    intro pl hpl
    rcases hpl_in pl hpl with h0 | ⟨p, hp, hpeq⟩
    · simp [alloc.vec.Vec.new] at h0
    · exact hnat_nd p hp pl hpeq

/-- Main public theorem for view-generic SOS1 Big-M reification and promotion planning
(delegated to by `Spec.Theorems.plan_reify_sos1_view_sound`). -/
theorem plan_reify_sos1_view_sound {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hclip : ∀ v dv interval b,
      (v, dv) ∈ inst.decision_variables.entries →
      dv.kind = .FiniteDomain →
      pvInst.clip_variable_bound view v interval = ok (some b) →
      ∀ x, HostFeasible x → BoundHolds interval (x v) → BoundHolds b (x v))
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {res : core.result.Result (sos1_promotion.Sos1ReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)}
    (hplan : sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar pvInst view request exactTol =
      ok res) :
    match res with
    | .Err _ => ∀ x : Assignment, ¬ HostFeasible x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid →
        ∀ x : Assignment, ¬ HostFeasible x) ∧
      (∀ p ∈ plan.derived_fixes.entries,
        ∀ x : Assignment, HostFeasible x → x p.1 = p.2) ∧
      (∀ p ∈ plan.tightened_bounds.entries,
        ∀ x : Assignment, HostFeasible x → BoundHolds p.2 (x p.1)) ∧
      (∀ pl ∈ plan.promotions.val,
        (∀ q ∈ pl.fresh_selectors.entries,
          pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false) ∧
        (∀ x : Assignment, HostFeasible x → Sos1Holds pl.sos1_constraint x) ∧
        (∀ y : Assignment,
          (∀ q ∈ inst.decision_variables.entries,
            DomainHolds q.2 (y q.1)) →
          (∀ q ∈ pl.tightened_bounds.entries, BoundHolds q.2 (y q.1)) →
          (∀ q ∈ pl.fresh_selectors.entries, y q.2 = if y q.1 = 0 then 0 else 1) →
          Sos1Holds pl.sos1_constraint y →
          ∀ cid ∈ pl.relaxed_constraint_ids.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
            ConstraintHolds c y)) := by
  have h := plan_reify_sos1_view_internal pvInst view inst HostFeasible hrelax hclip hvc hwf request hplan
  cases res with
  | Err _ => exact fun x hx => h x (hrelax x hx)
  | Ok plan =>
    have hnd := plan_reify_sos1_fresh_nondep pvInst view inst hvc hwf request hplan
    rcases h with ⟨hinf, _, hval, _, _, _, _, htb, _, _, hfix⟩
    refine ⟨fun p hp cid heq x hx => hinf p hp cid heq x (hrelax x hx),
      fun p hp x hx => (hfix p hp).2 x (hrelax x hx),
      fun p hp => (htb p hp).2.choose_spec.2.2.2,
      fun pl hpl => ⟨hnd pl hpl, (hval pl hpl).2.2.2.2.2.2.1, (hval pl hpl).2.2.2.2.2.2.2⟩⟩

end OmmxCore.Proofs

