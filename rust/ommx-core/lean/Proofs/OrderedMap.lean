import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat

/-!
# AI-Maintained Proofs for `OrderedMap` / `MapIter` and `Vec` Helpers
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-! ## Low-level Aeneas `Vec` / `Usize` helpers -/

theorem vec_len_val {α : Type} (v : alloc.vec.Vec α) :
    (alloc.vec.Vec.len v).val = v.val.length := by
  simp [alloc.vec.Vec.len]

theorem vec_push_eq_ok {α : Type} {v v' : alloc.vec.Vec α} {x : α}
    (h : alloc.vec.Vec.push v x = ok v') :
    v'.val = v.val ++ [x] := by
  unfold alloc.vec.Vec.push at h
  dsimp only at h
  split_ifs at h with hle
  · have hv := ok_eq_ok_iff.mp h
    subst hv
    simp [List.concat_eq_append]
  · simp [Result.fail_eq_vis] at h

theorem vec_index_eq_ok {α : Type} (v : alloc.vec.Vec α) (i : Usize)
    (hi : i.val < v.val.length) :
    alloc.vec.Vec.index (core.slice.index.SliceIndexUsizeSlice α) v i =
      ok (v.val[i.val]'hi) := by
  rw [alloc.vec.Vec.index_slice_index]
  simp [alloc.vec.Vec.index_usize, hi]

theorem slice_len_val {α : Type} (s : Slice α) :
    (Slice.len s).val = s.val.length := by
  simp [Slice.len]

theorem slice_index_eq_ok {α : Type} (s : Slice α) (i : Usize)
    (hi : i.val < s.val.length) :
    Slice.index_usize s i = ok (s.val[i.val]'hi) := by
  simp [Slice.index_usize, hi]

theorem setInsertList_mem_iff {l : List Std.U64}
    (hs : l.Pairwise (fun a b => a.val < b.val)) (k x : Std.U64) :
    x ∈ (setInsertList k l).2 ↔ x = k ∨ x ∈ l := by
  induction l with
  | nil => simp [setInsertList]
  | cons k' rest ih =>
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [setInsertList]
    split_ifs with hlt heq
    · simp [List.mem_cons]
    · subst heq
      constructor
      · intro hx; exact Or.inr hx
      · rintro (rfl | hx)
        · exact List.mem_cons_self
        · exact hx
    · rw [List.mem_cons, ih htl, List.mem_cons]
      tauto

theorem usize_add_one_eq_ok {n : Nat} (i : Usize) (hi : i.val < n) (hn : n ≤ Usize.max) :
    ∃ i1 : Usize, i + 1#usize = ok i1 ∧ i1.val = i.val + 1 := by
  have hlt : i.val + (1#usize).val ≤ UScalar.max .Usize := by
    scalar_tac
  rcases eq_ok_of_spec (UScalar.add_spec (x := i) (y := 1#usize) hlt) with ⟨i1, hi1, hval⟩
  exact ⟨i1, hi1, by simpa using hval⟩

/-! ## Pure sorted-list lemmas over `Spec.BTreeModel` -/

theorem sorted_val_eq {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val))
    {k : Std.U64} {v₁ v₂ : V}
    (h₁ : (k, v₁) ∈ l) (h₂ : (k, v₂) ∈ l) : v₁ = v₂ := by
  induction l with
  | nil => cases h₁
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    rcases List.mem_cons.mp h₁ with h1 | h1 <;> rcases List.mem_cons.mp h₂ with h2 | h2
    · exact (Prod.mk.inj (h1.trans h2.symm)).2
    · have hk : k = k' := (Prod.mk.inj h1).1
      have := hhd (k, v₂) h2
      rw [hk] at this
      exact absurd this (Nat.lt_irrefl _)
    · have hk : k = k' := (Prod.mk.inj h2).1
      have := hhd (k, v₁) h1
      rw [hk] at this
      exact absurd this (Nat.lt_irrefl _)
    · exact ih htl h1 h2

theorem orderedMap_val_eq {K V : Type} (m : collections.OrderedMap K V)
    {k : Std.U64} {v₁ v₂ : V}
    (h₁ : (k, v₁) ∈ m.entries) (h₂ : (k, v₂) ∈ m.entries) : v₁ = v₂ :=
  sorted_val_eq m.sorted h₁ h₂

theorem mapLookup_eq_some_iff {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) (v : V) :
    mapLookup k l = some v ↔ (k, v) ∈ l := by
  induction l with
  | nil => simp [mapLookup]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapLookup]
    split_ifs with heq hlt
    · subst heq
      constructor
      · intro h; injection h with h; subst h; exact List.mem_cons_self
      · intro hmem
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact congrArg some (Prod.mk.inj h1).2.symm
        · exact absurd (hhd (k', v) h2) (Nat.lt_irrefl _)
    · constructor
      · intro h; cases h
      · intro hmem
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact absurd (Prod.mk.inj h1).1.symm heq
        · have := hhd (k, v) h2
          dsimp only at this; omega
    · rw [ih htl, List.mem_cons]
      constructor
      · exact Or.inr
      · rintro (h1 | h2)
        · exact absurd (Prod.mk.inj h1).1.symm heq
        · exact h2

theorem mapLookup_eq_none_iff {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) :
    mapLookup k l = none ↔ ∀ v, (k, v) ∉ l := by
  cases h : mapLookup k l with
  | none =>
    simp only [true_iff]
    intro v hmem
    have := (mapLookup_eq_some_iff hs k v).mpr hmem
    rw [h] at this
    cases this
  | some v =>
    simp only [reduceCtorEq, false_iff, not_forall, not_not]
    exact ⟨v, (mapLookup_eq_some_iff hs k v).mp h⟩

theorem mapInsertList_of_lt_all {V : Type} (k : Std.U64) (v : V)
    (l : List (Std.U64 × V)) (hlt : ∀ p ∈ l, k.val < p.1.val) :
    (mapInsertList k v l).2 = (k, v) :: l := by
  cases l with
  | nil => rfl
  | cons hd tl =>
    rcases hd with ⟨k', v'⟩
    have h : k.val < k'.val := hlt (k', v') List.mem_cons_self
    simp [mapInsertList, h]

theorem mapInsertList_mem_iff {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) (v : V) (p : Std.U64 × V) :
    p ∈ (mapInsertList k v l).2 ↔ p = (k, v) ∨ (p ∈ l ∧ p.1 ≠ k) := by
  induction l with
  | nil => simp [mapInsertList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapInsertList]
    split_ifs with hlt heq
    · constructor
      · intro hp
        rcases List.mem_cons.mp hp with rfl | hp'
        · exact Or.inl rfl
        · refine Or.inr ⟨hp', ?_⟩
          intro hpk
          rcases List.mem_cons.mp hp' with rfl | hp''
          · dsimp only at hpk; rw [hpk] at hlt; exact Nat.lt_irrefl _ hlt
          · have := hhd p hp''; rw [hpk] at this; dsimp only at this; omega
      · rintro (rfl | ⟨hp', _⟩)
        · exact List.mem_cons_self
        · exact List.mem_cons_of_mem _ hp'
    · subst heq
      constructor
      · intro hp
        rcases List.mem_cons.mp hp with rfl | hp'
        · exact Or.inl rfl
        · refine Or.inr ⟨List.mem_cons_of_mem _ hp', ?_⟩
          intro hpk
          have := hhd p hp'
          rw [hpk] at this
          exact Nat.lt_irrefl _ this
      · rintro (rfl | ⟨hp', hne⟩)
        · exact List.mem_cons_self
        · rcases List.mem_cons.mp hp' with rfl | hp''
          · exact absurd rfl hne
          · exact List.mem_cons_of_mem _ hp''
    · rw [List.mem_cons, ih htl]
      constructor
      · rintro (rfl | rfl | ⟨hp', hne⟩)
        · exact Or.inr ⟨List.mem_cons_self, heq⟩
        · exact Or.inl rfl
        · exact Or.inr ⟨List.mem_cons_of_mem _ hp', hne⟩
      · rintro (rfl | ⟨hp', hne⟩)
        · exact Or.inr (Or.inl rfl)
        · rcases List.mem_cons.mp hp' with rfl | hp''
          · exact Or.inl rfl
          · exact Or.inr (Or.inr ⟨hp'', hne⟩)

theorem mapRemoveList_fst_iff {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) (v : V) :
    (mapRemoveList k l).1 = some v ↔ (k, v) ∈ l := by
  induction l with
  | nil => simp [mapRemoveList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapRemoveList]
    split_ifs with heq
    · subst heq
      constructor
      · intro h; injection h with h; subst h; exact List.mem_cons_self
      · intro hmem
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact congrArg some (Prod.mk.inj h1).2.symm
        · exact absurd (hhd (k', v) h2) (Nat.lt_irrefl _)
    · rw [ih htl, List.mem_cons]
      constructor
      · exact Or.inr
      · rintro (h1 | h2)
        · exact absurd (Prod.mk.inj h1).1.symm heq
        · exact h2

theorem mapRemoveList_mem_iff {V : Type} {l : List (Std.U64 × V)}
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) (p : Std.U64 × V) :
    p ∈ (mapRemoveList k l).2 ↔ p ∈ l ∧ p.1 ≠ k := by
  induction l with
  | nil => simp [mapRemoveList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapRemoveList]
    split_ifs with heq
    · subst heq
      constructor
      · intro hp
        refine ⟨List.mem_cons_of_mem _ hp, ?_⟩
        intro hpk
        have := hhd p hp
        rw [hpk] at this
        exact Nat.lt_irrefl _ this
      · rintro ⟨hp, hne⟩
        rcases List.mem_cons.mp hp with rfl | hp'
        · exact absurd rfl hne
        · exact hp'
    · rw [List.mem_cons, ih htl, List.mem_cons]
      constructor
      · rintro (rfl | ⟨hp', hne⟩)
        · exact ⟨Or.inl rfl, heq⟩
        · exact ⟨Or.inr hp', hne⟩
      · rintro ⟨rfl | hp', hne⟩
        · exact Or.inl rfl
        · exact Or.inr ⟨hp', hne⟩

/-! ## Clone lemmas for `OrderedMap` and `Constraint` -/

private theorem cloneEntries_eq_ok {K V : Type} (cV : core.clone.Clone V)
    (hcV : ∀ v, cV.clone v = ok v)
    (l : List (Std.U64 × V))
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) :
    collections.cloneEntries (K := K) cV l = ok ⟨l, hs⟩ := by
  induction l with
  | nil => rfl
  | cons hd tl ih =>
    rcases hd with ⟨k, v⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    unfold collections.cloneEntries
    rw [hcV v, bind_ok, ih htl, bind_ok]
    simp [mapInsertList_of_lt_all k v tl hhd]

theorem orderedMap_clone_eq_ok {K V : Type} (cK : core.clone.Clone K)
    (cV : core.clone.Clone V) (hcV : ∀ v, cV.clone v = ok v)
    (m : collections.OrderedMap K V) :
    collections.OrderedMap.Insts.CoreCloneClone.clone cK cV m = ok m := by
  cases m with
  | mk entries sorted =>
    exact cloneEntries_eq_ok cV hcV entries sorted

theorem constraint_clone_eq_ok (c : constraint.Constraint ℚ) :
    constraint.Constraint.Insts.CoreCloneClone.clone ratClone c = ok c := by
  unfold constraint.Constraint.Insts.CoreCloneClone.clone
  unfold constraint.Equality.Insts.CoreCloneClone.clone
  unfold linear.Linear.Insts.CoreCloneClone.clone
  have hm := orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
    (coefficient.Coefficient.Insts.CoreCloneClone ratClone) coeff_clone_rat c.function.terms
  simp [hm]

/-! ## `OrderedMap` / `MapIter` operation lemmas -/

theorem orderedMap_last_key_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hfrom : ∀ k, idInst.from_raw k = ok k)
    (m : collections.OrderedMap Std.U64 V) :
    ∃ o, collections.OrderedMap.last_key idInst m = ok o ∧
      (o = none → m.entries = []) ∧
      (∀ k, o = some k → ∀ p ∈ m.entries, p.1.val ≤ k.val) := by
  unfold collections.OrderedMap.last_key
  cases hlast : m.entries.getLast? with
  | none =>
    refine ⟨none, rfl, fun _ => List.getLast?_eq_none_iff.mp hlast, fun _ h => by cases h⟩
  | some last_p =>
    rcases last_p with ⟨lk, lv⟩
    dsimp only
    rw [hfrom lk, bind_ok]
    refine ⟨some lk, rfl, (fun h => by cases h), fun k hk p hp => ?_⟩
    injection hk with hk
    subst hk
    have hlen : 0 < m.entries.length := by
      cases he : m.entries with
      | nil => simp [he] at hlast
      | cons _ _ => simp
    have hlast_eq : m.entries[m.entries.length - 1]'(by omega) = (lk, lv) := by
      have h1 : m.entries.getLast? = m.entries[m.entries.length - 1]? := List.getLast?_eq_getElem?
      rw [hlast, List.getElem?_eq_getElem (by omega)] at h1
      injection h1 with h2
      exact h2.symm
    rcases List.mem_iff_getElem.mp hp with ⟨i, hi, hgi⟩
    by_cases heqi : i = m.entries.length - 1
    · subst heqi
      rw [← hgi, hlast_eq]
    · have hlt : i < m.entries.length - 1 := by omega
      have hpw := List.pairwise_iff_getElem.mp m.sorted i (m.entries.length - 1) hi (by omega) hlt
      rw [hgi, hlast_eq] at hpw
      exact le_of_lt hpw

end OmmxCore.Proofs
