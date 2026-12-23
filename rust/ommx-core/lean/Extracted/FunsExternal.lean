import Aeneas
import Extracted.Types

/-!
# Zero-Axiom External Function Bindings for Opaque `ommx_core::collections`

Implements every Aeneas external stub for `ommx_core::collections` using the
pure sorted-list operations from `Spec.BTreeModel`, proving `Pairwise` key
ordering preservation internally with zero Lean `axiom` declarations.
-/

open Aeneas Aeneas.Std Result
open OmmxCore OmmxCore.Spec.BTreeModel

namespace collections

private theorem mapInsertList_mem {V : Type} (k : Std.U64) (v : V)
    (l : List (Std.U64 × V)) (p : Std.U64 × V) :
    p ∈ (mapInsertList k v l).2 → p = (k, v) ∨ p ∈ l := by
  induction l with
  | nil => simp [mapInsertList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    simp only [mapInsertList]
    split_ifs
    · simp
    · simp; tauto
    · intro hp
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact Or.inr List.mem_cons_self
      · rcases ih hp' with rfl | htl
        · exact Or.inl rfl
        · exact Or.inr (List.mem_cons_of_mem _ htl)

private theorem mapInsertList_sorted {V : Type} (k : Std.U64) (v : V)
    (l : List (Std.U64 × V))
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val)) :
    (mapInsertList k v l).2.Pairwise (fun a b => a.1.val < b.1.val) := by
  induction l with
  | nil => simp [mapInsertList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapInsertList]
    split_ifs with hlt heq
    · exact List.pairwise_cons.mpr ⟨fun p hp => by
        rcases List.mem_cons.mp hp with rfl | hp'
        · exact hlt
        · exact Nat.lt_trans hlt (hhd p hp'), List.pairwise_cons.mpr ⟨hhd, htl⟩⟩
    · subst heq
      exact List.pairwise_cons.mpr ⟨hhd, htl⟩
    · have hk'_lt : k'.val < k.val := by
        have hne : k'.val ≠ k.val := fun h => heq (UScalar.eq_of_val_eq h)
        omega
      refine List.pairwise_cons.mpr ⟨fun p hp => ?_, ih htl⟩
      rcases mapInsertList_mem k v tl p hp with rfl | hp'
      · exact hk'_lt
      · exact hhd p hp'

private theorem mapRemoveList_sublist {V : Type} (k : Std.U64) (l : List (Std.U64 × V)) :
    (mapRemoveList k l).2.Sublist l := by
  induction l with
  | nil => simp [mapRemoveList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    simp only [mapRemoveList]
    split_ifs
    · exact List.Sublist.cons _ (List.Sublist.refl _)
    · exact List.Sublist.cons_cons _ ih

private theorem setInsertList_mem (k : Std.U64) (l : List Std.U64) (x : Std.U64) :
    x ∈ (setInsertList k l).2 → x = k ∨ x ∈ l := by
  induction l with
  | nil => simp [setInsertList]
  | cons k' rest ih =>
    simp only [setInsertList]
    split_ifs
    · simp
    · simp; tauto
    · intro hx
      rcases List.mem_cons.mp hx with rfl | hx'
      · exact Or.inr List.mem_cons_self
      · rcases ih hx' with rfl | hr
        · exact Or.inl rfl
        · exact Or.inr (List.mem_cons_of_mem _ hr)

private theorem setInsertList_sorted (k : Std.U64) (l : List Std.U64)
    (hs : l.Pairwise (fun a b => a.val < b.val)) :
    (setInsertList k l).2.Pairwise (fun a b => a.val < b.val) := by
  induction l with
  | nil => simp [setInsertList]
  | cons k' rest ih =>
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [setInsertList]
    split_ifs with hlt heq
    · exact List.pairwise_cons.mpr ⟨fun x hx => by
        rcases List.mem_cons.mp hx with rfl | hx'
        · exact hlt
        · exact Nat.lt_trans hlt (hhd x hx'), List.pairwise_cons.mpr ⟨hhd, htl⟩⟩
    · exact List.pairwise_cons.mpr ⟨hhd, htl⟩
    · have hk'_lt : k'.val < k.val := by
        have hne : k'.val ≠ k.val := fun h => heq (UScalar.eq_of_val_eq h)
        omega
      refine List.pairwise_cons.mpr ⟨fun x hx => ?_, ih htl⟩
      rcases setInsertList_mem k rest x hx with rfl | hx'
      · exact hk'_lt
      · exact hhd x hx'

private theorem setRemoveList_sublist (k : Std.U64) (l : List Std.U64) :
    (setRemoveList k l).2.Sublist l := by
  induction l with
  | nil => simp [setRemoveList]
  | cons k' rest ih =>
    simp only [setRemoveList]
    split_ifs
    · exact List.Sublist.cons _ (List.Sublist.refl _)
    · exact List.Sublist.cons_cons _ ih

/-- Clone entries while preserving key order via `mapInsertList`. -/
def cloneEntries {K V : Type} (cV : core.clone.Clone V) :
    List (Std.U64 × V) → Result (collections.OrderedMap K V)
  | [] => ok ⟨[], List.Pairwise.nil⟩
  | (k, v) :: rest => do
    let v' ← cV.clone v
    let restMap ← cloneEntries (K := K) cV rest
    let res := mapInsertList k v' restMap.entries
    ok ⟨res.2, mapInsertList_sorted k v' restMap.entries restMap.sorted⟩

def OrderedMap.Insts.CoreCloneClone.clone
    {K V : Type} (_ : core.clone.Clone K) (cV : core.clone.Clone V)
    (m : collections.OrderedMap K V) : Result (collections.OrderedMap K V) :=
  cloneEntries cV m.entries

def OrderedMap.new {K : Type} (V : Type) (_ : id.IdKey K) :
    Result (collections.OrderedMap K V) :=
  ok ⟨[], List.Pairwise.nil⟩

def OrderedMap.len {K V : Type} (_ : id.IdKey K) (m : collections.OrderedMap K V) :
    Result Std.Usize :=
  if h : m.entries.length ≤ UScalar.cMax .Usize then ok (UScalar.ofNat m.entries.length h)
  else fail Error.integerOverflow

def OrderedMap.is_empty {K V : Type} (_ : id.IdKey K) (m : collections.OrderedMap K V) :
    Result Bool :=
  ok m.entries.isEmpty

def OrderedMap.get {K V : Type} (idInst : id.IdKey K) (m : collections.OrderedMap K V)
    (k : K) : Result (Option V) := do
  let raw ← idInst.raw_id k
  ok (mapLookup raw m.entries)

def OrderedMap.get_mut {K V : Type} (idInst : id.IdKey K) (m : collections.OrderedMap K V)
    (k : K) : Result (Option V × (Option V → collections.OrderedMap K V)) := do
  let raw ← idInst.raw_id k
  let cur := mapLookup raw m.entries
  let back : Option V → collections.OrderedMap K V := fun updated =>
    match cur, updated with
    | some _, some v' =>
      let res := mapInsertList raw v' m.entries
      ⟨res.2, mapInsertList_sorted raw v' m.entries m.sorted⟩
    | _, _ => m
  ok (cur, back)

def OrderedMap.contains_key {K V : Type} (idInst : id.IdKey K)
    (m : collections.OrderedMap K V) (k : K) : Result Bool := do
  let raw ← idInst.raw_id k
  ok (mapLookup raw m.entries).isSome

def OrderedMap.insert {K V : Type} (idInst : id.IdKey K) (m : collections.OrderedMap K V)
    (k : K) (v : V) : Result (Option V × collections.OrderedMap K V) := do
  let raw ← idInst.raw_id k
  let res := mapInsertList raw v m.entries
  ok (res.1, ⟨res.2, mapInsertList_sorted raw v m.entries m.sorted⟩)

def OrderedMap.remove {K V : Type} (idInst : id.IdKey K) (m : collections.OrderedMap K V)
    (k : K) : Result (Option V × collections.OrderedMap K V) := do
  let raw ← idInst.raw_id k
  let res := mapRemoveList raw m.entries
  ok (res.1, ⟨res.2, m.sorted.sublist (mapRemoveList_sublist raw m.entries)⟩)

def OrderedMap.last_key {K V : Type} (idInst : id.IdKey K)
    (m : collections.OrderedMap K V) : Result (Option K) :=
  match m.entries.getLast? with
  | none => ok none
  | some (raw, _) => do
    let k ← idInst.from_raw raw
    ok (some k)

private def mapKeysList {K V : Type} (idInst : id.IdKey K) :
    List (Std.U64 × V) → Result (List K)
  | [] => ok []
  | (raw, _) :: rest => do
    let k ← idInst.from_raw raw
    let ks ← mapKeysList idInst rest
    ok (k :: ks)

def OrderedMap.keys {K V : Type} (idInst : id.IdKey K) (m : collections.OrderedMap K V) :
    Result (alloc.vec.Vec K) := do
  let ks ← mapKeysList idInst m.entries
  (if h : ks.length ≤ Usize.max then ok (alloc.vec.Vec.from ks h)
   else fail Error.integerOverflow)

def OrderedMap.iter {K V : Type} (_ : id.IdKey K) (m : collections.OrderedMap K V) :
    Result (collections.MapIter K V) :=
  ok m.entries

def MapIter.next {K V : Type} (idInst : id.IdKey K) (it : collections.MapIter K V) :
    Result (Option (K × V) × collections.MapIter K V) :=
  match it with
  | [] => ok (none, [])
  | (raw, v) :: rest => do
    let k ← idInst.from_raw raw
    ok (some (k, v), rest)

def OrderedSet.Insts.CoreCloneClone.clone
    {K : Type} (_ : core.clone.Clone K) (s : collections.OrderedSet K) :
    Result (collections.OrderedSet K) :=
  ok s

def OrderedSet.new {K : Type} (_ : id.IdKey K) : Result (collections.OrderedSet K) :=
  ok ⟨[], List.Pairwise.nil⟩

def OrderedSet.len {K : Type} (_ : id.IdKey K) (s : collections.OrderedSet K) :
    Result Std.Usize :=
  if h : s.entries.length ≤ UScalar.cMax .Usize then ok (UScalar.ofNat s.entries.length h)
  else fail Error.integerOverflow

def OrderedSet.is_empty {K : Type} (_ : id.IdKey K) (s : collections.OrderedSet K) :
    Result Bool :=
  ok s.entries.isEmpty

def OrderedSet.contains {K : Type} (idInst : id.IdKey K) (s : collections.OrderedSet K)
    (k : K) : Result Bool := do
  let raw ← idInst.raw_id k
  ok (s.entries.contains raw)

def OrderedSet.insert {K : Type} (idInst : id.IdKey K) (s : collections.OrderedSet K)
    (k : K) : Result (Bool × collections.OrderedSet K) := do
  let raw ← idInst.raw_id k
  let res := setInsertList raw s.entries
  ok (res.1, ⟨res.2, setInsertList_sorted raw s.entries s.sorted⟩)

def OrderedSet.remove {K : Type} (idInst : id.IdKey K) (s : collections.OrderedSet K)
    (k : K) : Result (Bool × collections.OrderedSet K) := do
  let raw ← idInst.raw_id k
  let res := setRemoveList raw s.entries
  ok (res.1, ⟨res.2, s.sorted.sublist (setRemoveList_sublist raw s.entries)⟩)

def OrderedSet.last {K : Type} (idInst : id.IdKey K) (s : collections.OrderedSet K) :
    Result (Option K) :=
  match s.entries.getLast? with
  | none => ok none
  | some raw => do
    let k ← idInst.from_raw raw
    ok (some k)

def OrderedSet.iter {K : Type} (_ : id.IdKey K) (s : collections.OrderedSet K) :
    Result (collections.SetIter K) :=
  ok s.entries

def SetIter.next {K : Type} (idInst : id.IdKey K) (it : collections.SetIter K) :
    Result (Option K × collections.SetIter K) :=
  match it with
  | [] => ok (none, [])
  | raw :: rest => do
    let k ← idInst.from_raw raw
    ok (some k, rest)

end collections
