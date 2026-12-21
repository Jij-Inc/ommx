import Aeneas
import Extracted.Funs
import Spec.Definitions
import Proofs.ScalarRat

/-!
# AI-Maintained Proofs for Extracted `SortedVecMap` Operations
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec

/-! ## Low-level Aeneas `Vec` / `Slice` / `Usize` helpers -/

theorem vec_len_val {α : Type} (v : alloc.vec.Vec α) :
    (alloc.vec.Vec.len v).val = v.val.length := by
  simp [alloc.vec.Vec.len]

theorem slice_len_val {α : Type} (s : Slice α) :
    (Slice.len s).val = s.val.length := by
  simp [Slice.len]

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

theorem slice_index_eq_ok {α : Type} (s : Slice α) (i : Usize)
    (hi : i.val < s.val.length) :
    Slice.index_usize s i = ok (s.val[i.val]'hi) := by
  simp [Slice.index_usize, hi]

theorem usize_add_one_eq_ok {n : Nat} (i : Usize) (hi : i.val < n) (hn : n ≤ Usize.max) :
    ∃ i1 : Usize, i + 1#usize = ok i1 ∧ i1.val = i.val + 1 := by
  have hlt : i.val + (1#usize).val ≤ UScalar.max .Usize := by
    scalar_tac
  rcases eq_ok_of_spec (UScalar.add_spec (x := i) (y := 1#usize) hlt) with ⟨i1, hi1, hval⟩
  exact ⟨i1, hi1, by simpa using hval⟩

theorem usize_sub_one_eq_ok (x : Usize) (hx : 0 < x.val) :
    ∃ y : Usize, x - 1#usize = ok y ∧ y.val = x.val - 1 := by
  have hle : (1#usize).val ≤ x.val := by
    have h1 : (1#usize).val = 1 := rfl
    omega
  rcases eq_ok_of_spec (UScalar.sub_spec (x := x) (y := 1#usize) hle) with ⟨y, hy, hval⟩
  exact ⟨y, hy, by simpa using hval.1⟩

theorem clone_vec_eq_ok {T : Type} (c : core.clone.Clone T)
    (hc : ∀ x : T, c.clone x = ok x) (v : alloc.vec.Vec T) :
    alloc.vec.CloneVec.clone c v = ok v := by
  unfold alloc.vec.CloneVec.clone
  rcases eq_ok_of_spec (Slice.clone_spec (s := v.slice) (fun x _ => hc x)) with ⟨s', hs', heq⟩
  rw [hs']
  cases v
  simp [← heq]

theorem constraint_clone_eq_ok (c : constraint.Constraint ℚ) :
    constraint.Constraint.Insts.CoreCloneClone.clone ratClone c = ok c := by
  unfold constraint.Constraint.Insts.CoreCloneClone.clone
  unfold constraint.Equality.Insts.CoreCloneClone.clone
  unfold linear.Linear.Insts.CoreCloneClone.clone
  unfold collections.SortedVecMap.Insts.CoreCloneClone.clone
  have hvec : alloc.vec.CloneVec.clone (BuiltinClone (id.VariableID × ℚ)) c.function.terms.entries =
      ok c.function.terms.entries :=
    clone_vec_eq_ok _ (fun _ => rfl) _
  simp [hvec]

theorem indicator_clone_eq_ok (ic : indicator.IndicatorConstraint ℚ) :
    indicator.IndicatorConstraint.Insts.CoreCloneClone.clone ratClone ic = ok ic := by
  unfold indicator.IndicatorConstraint.Insts.CoreCloneClone.clone
  unfold id.VariableID.Insts.CoreCloneClone.clone
  unfold indicator.IndicatorTriggerValue.Insts.CoreCloneClone.clone
  unfold constraint.Equality.Insts.CoreCloneClone.clone
  unfold linear.Linear.Insts.CoreCloneClone.clone
  unfold collections.SortedVecMap.Insts.CoreCloneClone.clone
  have hvec : alloc.vec.CloneVec.clone (BuiltinClone (id.VariableID × ℚ)) ic.function.terms.entries =
      ok ic.function.terms.entries :=
    clone_vec_eq_ok _ (fun _ => rfl) _
  simp [hvec]

/-! ## `SortedKeys` structural lemmas -/

theorem sortedKeys_lt_of_idx_lt {V : Type}
    {m : collections.SortedVecMap Std.U64 V} (hsorted : SortedKeys m)
    {i j : Nat} (hij : i < j) (hj : j < m.entries.val.length) :
    (m.entries.val[i]'(Nat.lt_trans hij hj)).1.val < (m.entries.val[j]'hj).1.val :=
  List.pairwise_iff_getElem.mp hsorted i j (Nat.lt_trans hij hj) hj hij

theorem sortedKeys_val_eq {V : Type}
    {m : collections.SortedVecMap Std.U64 V} (hsorted : SortedKeys m)
    {k : Std.U64} {v₁ v₂ : V}
    (h₁ : (k, v₁) ∈ m.entries.val) (h₂ : (k, v₂) ∈ m.entries.val) :
    v₁ = v₂ := by
  rw [List.mem_iff_getElem] at h₁ h₂
  rcases h₁ with ⟨i, hi, hgi⟩
  rcases h₂ with ⟨j, hj, hgj⟩
  by_cases hij : i = j
  · subst hij
    rw [hgi] at hgj
    exact (Prod.mk.inj hgj).2
  · cases Nat.lt_or_gt_of_ne hij with
    | inl hlt =>
      have := sortedKeys_lt_of_idx_lt hsorted hlt hj
      rw [hgi, hgj] at this
      exact absurd this (Nat.lt_irrefl _)
    | inr hgt =>
      have := sortedKeys_lt_of_idx_lt hsorted hgt hi
      rw [hgi, hgj] at this
      exact absurd this (Nat.lt_irrefl _)

theorem pairwise_append_singleton {α : Type} {R : α → α → Prop} {l : List α} {x : α}
    (hl : l.Pairwise R) (hgt : ∀ a ∈ l, R a x) :
    (l ++ [x]).Pairwise R := by
  rw [List.pairwise_append]
  exact ⟨hl, List.pairwise_singleton R x, fun a ha b hb => by
    simp only [List.mem_singleton] at hb; subst hb; exact hgt a ha⟩

/-! ## `SortedVecMap.get` specification -/

private theorem get_loop_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (m : collections.SortedVecMap Std.U64 V) (hsorted : SortedKeys m)
    (target : Std.U64) (i : Usize)
    (hprefix : ∀ j (_ : j < i.val) (hjl : j < m.entries.val.length),
      (m.entries.val[j]'hjl).1.val < target.val) :
    ∃ o, collections.SortedVecMap.get_loop idInst m target i = ok o ∧
      (∀ v, o = some v ↔ (target, v) ∈ m.entries.val) ∧
      (o = none ↔ ∀ v, (target, v) ∉ m.entries.val) := by
  unfold collections.SortedVecMap.get_loop
  dsimp only
  by_cases hlt : i.val < m.entries.val.length
  · have hlt_u : i < alloc.vec.Vec.len m.entries := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_pos hlt_u, vec_index_eq_ok m.entries i hlt, bind_ok]
    rcases hcur : m.entries.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    simp only [uncurry_apply_pair, hid, bind_ok]
    by_cases heq : cur_k = target
    · rw [if_pos heq]
      refine ⟨some cur_v, rfl, ?_, ?_⟩
      · intro v
        constructor
        · intro hv
          injection hv with hv
          subst hv
          rw [← heq, ← hcur]
          exact List.getElem_mem hlt
        · intro hmem
          have hmem' : (target, cur_v) ∈ m.entries.val := by
            rw [← heq, ← hcur]; exact List.getElem_mem hlt
          congr 1
          exact sortedKeys_val_eq hsorted hmem' hmem
      · simp only [reduceCtorEq, false_iff, not_forall, Classical.not_not]
        exact ⟨cur_v, by rw [← heq, ← hcur]; exact List.getElem_mem hlt⟩
    · rw [if_neg heq]
      by_cases hgt : target.val < cur_k.val
      · have hgt_u : cur_k > target := by simpa [GT.gt, UScalar.lt_equiv] using hgt
        rw [if_pos hgt_u]
        have hnotmem : ∀ v, (target, v) ∉ m.entries.val := by
          intro v hmem
          rw [List.mem_iff_getElem] at hmem
          rcases hmem with ⟨j, hj, hgj⟩
          by_cases hji : j < i.val
          · have := hprefix j hji hj
            rw [hgj] at this
            exact Nat.lt_irrefl _ this
          · by_cases hjeq : j = i.val
            · subst hjeq
              rw [hcur] at hgj
              exact heq (Prod.mk.inj hgj).1
            · have hij : i.val < j := by omega
              have hcur_lt := sortedKeys_lt_of_idx_lt hsorted hij hj
              rw [hcur, hgj] at hcur_lt
              change cur_k.val < target.val at hcur_lt
              omega
        exact ⟨none, rfl, fun v => by simp [hnotmem v], by simp [hnotmem]⟩
      · have hnotgt_u : ¬ (cur_k > target) := by simpa [GT.gt, UScalar.lt_equiv] using hgt
        rw [if_neg hnotgt_u]
        have hcur_lt : cur_k.val < target.val := by
          have hne_val : cur_k.val ≠ target.val := fun hv => heq (UScalar.eq_of_val_eq hv)
          omega
        rcases usize_add_one_eq_ok i hlt m.entries.property with ⟨i1, hi1_eq, hi1_val⟩
        rw [hi1_eq, bind_ok]
        have hprefix1 : ∀ j (hj : j < i1.val) (hjl : j < m.entries.val.length),
            (m.entries.val[j]'hjl).1.val < target.val := by
          intro j hj hjl
          rw [hi1_val] at hj
          by_cases hji : j < i.val
          · exact hprefix j hji hjl
          · have hjeq : j = i.val := by omega
            subst hjeq
            rw [hcur]; exact hcur_lt
        exact get_loop_spec idInst hid m hsorted target i1 hprefix1
  · have hnotlt_u : ¬ (i < alloc.vec.Vec.len m.entries) := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_neg hnotlt_u]
    have hnotmem : ∀ v, (target, v) ∉ m.entries.val := by
      intro v hmem
      rw [List.mem_iff_getElem] at hmem
      rcases hmem with ⟨j, hj, hgj⟩
      have hji : j < i.val := by omega
      have := hprefix j hji hj
      rw [hgj] at this
      exact Nat.lt_irrefl _ this
    exact ⟨none, rfl, fun v => by simp [hnotmem v], by simp [hnotmem]⟩
termination_by m.entries.val.length - i.val
decreasing_by omega

theorem sortedVecMap_get_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (m : collections.SortedVecMap Std.U64 V) (hsorted : SortedKeys m)
    (key : Std.U64) :
    ∃ o, collections.SortedVecMap.get idInst m key = ok o ∧
      (∀ v, o = some v ↔ (key, v) ∈ m.entries.val) ∧
      (o = none ↔ ∀ v, (key, v) ∉ m.entries.val) := by
  unfold collections.SortedVecMap.get
  rw [hid key, bind_ok]
  exact get_loop_spec idInst hid m hsorted key 0#usize (fun _ hj => by simp at hj)

/-! ## `SortedVecMap.last_key` specification -/

theorem sortedVecMap_last_key_spec {V : Type} (idInst : id.IdKey Std.U64)
    (m : collections.SortedVecMap Std.U64 V) (hsorted : SortedKeys m) :
    ∃ o, collections.SortedVecMap.last_key idInst m = ok o ∧
      (o = none ↔ m.entries.val = []) ∧
      (∀ k, o = some k → ∀ p ∈ m.entries.val, p.1.val ≤ k.val) := by
  unfold collections.SortedVecMap.last_key
  dsimp only
  by_cases hempty : m.entries.val.length = 0
  · have hzero : alloc.vec.Vec.len m.entries = 0#usize := by
      apply UScalar.eq_of_val_eq
      rw [vec_len_val]; simpa using hempty
    rw [if_pos hzero]
    exact ⟨none, rfl, by simp [List.length_eq_zero_iff.mp hempty], fun _ h => by cases h⟩
  · have hpos : 0 < (alloc.vec.Vec.len m.entries).val := by
      rw [vec_len_val]; exact Nat.pos_of_ne_zero hempty
    have hnonzero : alloc.vec.Vec.len m.entries ≠ 0#usize := by
      intro heq
      have := congrArg UScalar.val heq
      rw [vec_len_val] at this
      exact hempty (by simpa using this)
    rw [if_neg hnonzero]
    rcases usize_sub_one_eq_ok (alloc.vec.Vec.len m.entries) hpos with ⟨idx, hsub, hidx_val⟩
    rw [vec_len_val] at hidx_val
    have hidx_lt : idx.val < m.entries.val.length := by omega
    rw [hsub, bind_ok, vec_index_eq_ok m.entries idx hidx_lt, bind_ok]
    rcases hlast : m.entries.val[idx.val]'hidx_lt with ⟨last_k, last_v⟩
    simp only [uncurry_apply_pair]
    refine ⟨some last_k, rfl, ?_, ?_⟩
    · simp only [reduceCtorEq, false_iff]
      intro hnil
      rw [hnil] at hempty
      exact hempty rfl
    · intro k hk p hp
      injection hk with hk
      subst hk
      rw [List.mem_iff_getElem] at hp
      rcases hp with ⟨j, hj, hgj⟩
      subst hgj
      by_cases hjeq : j = idx.val
      · subst hjeq; rw [hlast]
      · have hjlt : j < idx.val := by omega
        have := sortedKeys_lt_of_idx_lt hsorted hjlt hidx_lt
        rw [hlast] at this
        exact Nat.le_of_lt this

/-! ## `SortedVecMap.try_push_ascending` specification -/

theorem sortedVecMap_try_push_ascending_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (m : collections.SortedVecMap Std.U64 V) (hsorted : SortedKeys m)
    (key : Std.U64) (val : V)
    (hgt : ∀ p ∈ m.entries.val, p.1.val < key.val)
    {b : Bool} {m' : collections.SortedVecMap Std.U64 V}
    (hok : collections.SortedVecMap.try_push_ascending idInst m key val = ok (b, m')) :
    b = true ∧ m'.entries.val = m.entries.val ++ [(key, val)] ∧ SortedKeys m' := by
  unfold collections.SortedVecMap.try_push_ascending at hok
  dsimp only at hok
  by_cases hempty : m.entries.val.length = 0
  · have hnotgt : ¬ (alloc.vec.Vec.len m.entries > 0#usize) := by
      simp [GT.gt, UScalar.lt_equiv, hempty]
    rw [if_neg hnotgt] at hok
    rcases bind_eq_ok hok with ⟨v', hp, hok⟩
    have hpairs := ok_eq_ok_iff.mp hok
    have hb : b = true := (Prod.mk.inj hpairs).1.symm
    have hm' : m' = { entries := v' } := (Prod.mk.inj hpairs).2.symm
    subst hm'
    have hv' := vec_push_eq_ok hp
    refine ⟨hb, hv', ?_⟩
    unfold SortedKeys
    rw [hv']
    exact pairwise_append_singleton hsorted (fun a ha => hgt a ha)
  · have hpos : 0 < (alloc.vec.Vec.len m.entries).val := by
      rw [vec_len_val]; exact Nat.pos_of_ne_zero hempty
    have hgt0 : alloc.vec.Vec.len m.entries > 0#usize := by
      simpa [GT.gt, UScalar.lt_equiv] using hpos
    rw [if_pos hgt0] at hok
    rcases usize_sub_one_eq_ok (alloc.vec.Vec.len m.entries) hpos with ⟨idx, hsub, hidx_val⟩
    rw [vec_len_val] at hidx_val
    have hidx_lt : idx.val < m.entries.val.length := by omega
    rw [hsub, bind_ok, vec_index_eq_ok m.entries idx hidx_lt, bind_ok] at hok
    rcases hlast : m.entries.val[idx.val]'hidx_lt with ⟨last_k, last_v⟩
    rw [hlast] at hok
    simp only [uncurry_apply_pair, hid, bind_ok] at hok
    have hlast_lt : last_k.val < key.val := by
      have := hgt _ (List.getElem_mem hidx_lt)
      rw [hlast] at this; exact this
    have hnotge : ¬ (last_k ≥ key) := by
      simp [GE.ge, UScalar.le_equiv]; omega
    rw [if_neg hnotge] at hok
    rcases bind_eq_ok hok with ⟨v', hp, hok⟩
    have hpairs := ok_eq_ok_iff.mp hok
    have hb : b = true := (Prod.mk.inj hpairs).1.symm
    have hm' : m' = { entries := v' } := (Prod.mk.inj hpairs).2.symm
    subst hm'
    have hv' := vec_push_eq_ok hp
    refine ⟨hb, hv', ?_⟩
    unfold SortedKeys
    rw [hv']
    exact pairwise_append_singleton hsorted (fun a ha => hgt a ha)

/-! ## `SortedVecMap.insert` (strictly greater key) specification -/

private theorem insert_loop_gt_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (cloneInst : core.clone.Clone V) (hclone : ∀ v, cloneInst.clone v = ok v)
    (v : alloc.vec.Vec (Std.U64 × V)) (key : Std.U64) (value : V)
    (hgt : ∀ p ∈ v.val, p.1.val < key.val)
    (next : alloc.vec.Vec (Std.U64 × V)) (i : Usize) (hi : i.val ≤ v.val.length)
    (hnext : next.val = v.val.take i.val)
    {next' : alloc.vec.Vec (Std.U64 × V)} {ins : Bool} {rep : Option V}
    (hok : collections.SortedVecMap.insert_loop idInst cloneInst v key value key
      (alloc.vec.Vec.len v) next i false none = ok (next', ins, rep)) :
    next'.val = v.val ∧ ins = false ∧ rep = none := by
  unfold collections.SortedVecMap.insert_loop at hok
  by_cases hlt : i.val < v.val.length
  · have hlt_u : i < alloc.vec.Vec.len v := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_pos hlt_u, vec_index_eq_ok v i hlt, bind_ok] at hok
    rcases hcur : v.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    rw [hcur] at hok
    simp only [uncurry_apply_pair, hid, bind_ok] at hok
    have hcur_lt : cur_k < key := by
      have := hgt _ (List.getElem_mem hlt)
      rw [hcur] at this
      simpa [UScalar.lt_equiv] using this
    rw [if_pos hcur_lt, hclone, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨res, hinner, hok⟩
    rcases bind_eq_ok hinner with ⟨next2, hp, hinner⟩
    have hres := ok_eq_ok_iff.mp hinner
    subst hres
    simp only [uncurry_apply_pair] at hok
    rcases usize_add_one_eq_ok i hlt v.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    have hnext2 : next2.val = v.val.take i1.val := by
      rw [vec_push_eq_ok hp, hnext, hi1_val, List.take_succ_eq_append_getElem hlt, hcur]
    exact insert_loop_gt_spec idInst hid cloneInst hclone v key value hgt
      next2 i1 (by omega) hnext2 hok
  · have hnotlt_u : ¬ (i < alloc.vec.Vec.len v) := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_neg hnotlt_u] at hok
    have hpairs := ok_eq_ok_iff.mp hok
    have h1 : next' = next := (Prod.mk.inj hpairs).1.symm
    have h23 := (Prod.mk.inj hpairs).2
    have h2 : ins = false := (Prod.mk.inj h23).1.symm
    have h3 : rep = none := (Prod.mk.inj h23).2.symm
    subst h1
    have hieq : i.val = v.val.length := by omega
    rw [hnext, hieq, List.take_length]
    exact ⟨rfl, h2, h3⟩
termination_by v.val.length - i.val
decreasing_by all_goals omega

theorem sortedVecMap_insert_gt_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (cloneInst : core.clone.Clone V) (hclone : ∀ v, cloneInst.clone v = ok v)
    (m : collections.SortedVecMap Std.U64 V) (hsorted : SortedKeys m)
    (key : Std.U64) (value : V)
    (hgt : ∀ p ∈ m.entries.val, p.1.val < key.val)
    {old : Option V} {m' : collections.SortedVecMap Std.U64 V}
    (hok : collections.SortedVecMap.insert idInst cloneInst m key value = ok (old, m')) :
    old = none ∧ m'.entries.val = m.entries.val ++ [(key, value)] ∧ SortedKeys m' := by
  unfold collections.SortedVecMap.insert at hok
  rw [hid, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨cap, _, hok⟩
  rcases bind_eq_ok hok with ⟨res, hloop, hok⟩
  rcases res with ⟨next1, ins, rep⟩
  have ⟨hnext1, hins, hrep⟩ := insert_loop_gt_spec idInst hid cloneInst hclone
    m.entries key value hgt _ 0#usize (Nat.zero_le _) (by simp [alloc.vec.Vec.with_capacity]) hloop
  subst hins; subst hrep
  simp only [uncurry_apply_pair, Bool.false_eq_true, ↓reduceIte] at hok
  rcases bind_eq_ok hok with ⟨next2, hp, hok⟩
  have hpairs := ok_eq_ok_iff.mp hok
  have hold : old = none := (Prod.mk.inj hpairs).1.symm
  have hm' : m' = { entries := next2 } := (Prod.mk.inj hpairs).2.symm
  subst hm'
  have hv2 : next2.val = m.entries.val ++ [(key, value)] := by
    rw [vec_push_eq_ok hp, hnext1]
  refine ⟨hold, hv2, ?_⟩
  unfold SortedKeys
  rw [hv2]
  exact pairwise_append_singleton hsorted (fun a ha => hgt a ha)

/-! ## `SortedVecMap.remove` specification -/

private theorem remove_loop_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (cloneInst : core.clone.Clone V) (hclone : ∀ v, cloneInst.clone v = ok v)
    (v : alloc.vec.Vec (Std.U64 × V))
    (hsorted : v.val.Pairwise (fun a b => a.1.val < b.1.val))
    (target : Std.U64)
    (next : alloc.vec.Vec (Std.U64 × V)) (i : Usize) (hi : i.val ≤ v.val.length)
    (rem : Option V)
    (hnext : next.val = (v.val.take i.val).filter (fun p => decide (p.1 ≠ target)))
    (hrem : ∀ val, rem = some val ↔ (target, val) ∈ v.val.take i.val)
    {next' : alloc.vec.Vec (Std.U64 × V)} {rem' : Option V}
    (hok : collections.SortedVecMap.remove_loop idInst cloneInst v target
      (alloc.vec.Vec.len v) next i rem = ok (next', rem')) :
    next'.val = v.val.filter (fun p => decide (p.1 ≠ target)) ∧
      ∀ val, rem' = some val ↔ (target, val) ∈ v.val := by
  unfold collections.SortedVecMap.remove_loop at hok
  by_cases hlt : i.val < v.val.length
  · have hlt_u : i < alloc.vec.Vec.len v := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_pos hlt_u, vec_index_eq_ok v i hlt, bind_ok] at hok
    rcases hcur : v.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    rw [hcur] at hok
    simp only [uncurry_apply_pair, hid, bind_ok] at hok
    rcases usize_add_one_eq_ok i hlt v.property with ⟨i1, hi1_eq, hi1_val⟩
    by_cases heq : cur_k = target
    · rw [if_pos heq, hclone, bind_ok, bind_ok] at hok
      simp only [uncurry_apply_pair] at hok
      rw [hi1_eq, bind_ok] at hok
      have hnext1 : next.val = (v.val.take i1.val).filter (fun p => decide (p.1 ≠ target)) := by
        rw [hnext, hi1_val, List.take_succ_eq_append_getElem hlt, hcur, List.filter_append]
        simp [heq]
      have hrem1 : ∀ val, some cur_v = some val ↔ (target, val) ∈ v.val.take i1.val := by
        intro val
        rw [hi1_val, List.take_succ_eq_append_getElem hlt, hcur, List.mem_append, List.mem_singleton]
        constructor
        · intro hval
          injection hval with hval
          subst hval
          right; exact Prod.ext heq.symm rfl
        · rintro (hprev | hlast)
          · have hlt_prev : ∀ p ∈ v.val.take i.val, p.1.val < cur_k.val := by
              intro p hp
              rw [List.mem_iff_getElem] at hp
              rcases hp with ⟨j, hj, hgj⟩
              have hjlt : j < i.val := by simp at hj; omega
              have hjl : j < v.val.length := Nat.lt_trans hjlt hlt
              have hp_eq : v.val[j]'hjl = p := by simpa [List.getElem_take] using hgj
              rw [← hp_eq]
              have := List.pairwise_iff_getElem.mp hsorted j i.val hjl hlt hjlt
              rw [hcur] at this; exact this
            have := hlt_prev (target, val) hprev
            rw [heq] at this
            exact absurd this (Nat.lt_irrefl _)
          · exact congrArg some (Prod.mk.inj hlast).2.symm
      exact remove_loop_spec idInst hid cloneInst hclone v hsorted target
        next i1 (by omega) (some cur_v) hnext1 hrem1 hok
    · rw [if_neg heq, hclone, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨res, hinner, hok⟩
      rcases bind_eq_ok hinner with ⟨next2, hp, hinner⟩
      have hres := ok_eq_ok_iff.mp hinner
      subst hres
      simp only [uncurry_apply_pair] at hok
      rw [hi1_eq, bind_ok] at hok
      have hnext2 : next2.val = (v.val.take i1.val).filter (fun p => decide (p.1 ≠ target)) := by
        rw [vec_push_eq_ok hp, hnext, hi1_val, List.take_succ_eq_append_getElem hlt, hcur,
          List.filter_append]
        have hne_val : cur_k.val ≠ target.val := fun hv => heq (UScalar.eq_of_val_eq hv)
        simp [hne_val]
      have hrem2 : ∀ val, rem = some val ↔ (target, val) ∈ v.val.take i1.val := by
        intro val
        rw [hrem, hi1_val, List.take_succ_eq_append_getElem hlt, hcur, List.mem_append,
          List.mem_singleton]
        constructor
        · intro h; exact Or.inl h
        · rintro (h | hlast)
          · exact h
          · exact absurd (Prod.mk.inj hlast).1.symm heq
      exact remove_loop_spec idInst hid cloneInst hclone v hsorted target
        next2 i1 (by omega) rem hnext2 hrem2 hok
  · have hnotlt_u : ¬ (i < alloc.vec.Vec.len v) := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_neg hnotlt_u] at hok
    have hpairs := ok_eq_ok_iff.mp hok
    have h1 : next' = next := (Prod.mk.inj hpairs).1.symm
    have h2 : rem' = rem := (Prod.mk.inj hpairs).2.symm
    subst h1; subst h2
    have hieq : i.val = v.val.length := by omega
    rw [hnext, hieq, List.take_length]
    refine ⟨rfl, fun val => ?_⟩
    rw [hrem, hieq, List.take_length]
termination_by v.val.length - i.val
decreasing_by all_goals omega

theorem sortedVecMap_remove_spec {V : Type} (idInst : id.IdKey Std.U64)
    (hid : ∀ k, idInst.raw_id k = ok k)
    (cloneInst : core.clone.Clone V) (hclone : ∀ v, cloneInst.clone v = ok v)
    (m : collections.SortedVecMap Std.U64 V) (hsorted : SortedKeys m)
    (key : Std.U64)
    {removed : Option V} {m' : collections.SortedVecMap Std.U64 V}
    (hok : collections.SortedVecMap.remove idInst cloneInst m key = ok (removed, m')) :
    SortedKeys m' ∧
      (∀ p, p ∈ m'.entries.val ↔ p ∈ m.entries.val ∧ p.1 ≠ key) ∧
      (∀ v, removed = some v ↔ (key, v) ∈ m.entries.val) := by
  unfold collections.SortedVecMap.remove at hok
  rw [hid, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨res, hloop, hok⟩
  rcases res with ⟨next1, rem1⟩
  have hpairs := ok_eq_ok_iff.mp hok
  have hrem : removed = rem1 := (Prod.mk.inj hpairs).1.symm
  have hm' : m' = { entries := next1 } := (Prod.mk.inj hpairs).2.symm
  subst hrem; subst hm'
  have ⟨hfilt, hrem_spec⟩ := remove_loop_spec idInst hid cloneInst hclone
    m.entries hsorted key _ 0#usize (Nat.zero_le _) none
    (by simp [alloc.vec.Vec.with_capacity]) (by simp) hloop
  refine ⟨?_, ?_, hrem_spec⟩
  · unfold SortedKeys
    rw [hfilt]
    exact hsorted.filter _
  · intro p
    rw [hfilt, List.mem_filter]
    simp

end OmmxCore.Proofs
