import Aeneas

/-!
# Human-Reviewed Exact Model of `ommx_core::collections` (`BTreeMap` / `BTreeSet`)

This file is part of the **Human-Reviewed** area (`Spec/`). It defines the
pure, tactic-free, axiom-free sorted-list mathematical model for the opaque
`std::collections::{BTreeMap, BTreeSet}` wrapper in `rust/ommx-core/src/collections.rs`
(see `TRUST.md` item #3).

`Extracted/TypesExternal.lean` and `Extracted/FunsExternal.lean` bind the
Aeneas-extracted external symbols directly to these definitions without
introducing any Lean `axiom`.
-/

namespace OmmxCore.Spec.BTreeModel

open Aeneas Aeneas.Std

/-- Exact model of `OrderedMap<K, V>` (`BTreeMap<u64, V>`): a list of `(u64, V)`
entries in strictly ascending key order. Sortedness and key uniqueness are
intrinsic to the type. -/
structure OrderedMap (K : Type) (V : Type) where
  entries : List (Std.U64 × V)
  sorted : entries.Pairwise (fun a b => a.1.val < b.1.val)

/-- Exact model of `MapIter<'a, K, V>` (`btree_map::Iter<'a, u64, V>`): the
remaining suffix of sorted `(u64, V)` entries to yield. -/
abbrev MapIter (_K : Type) (V : Type) : Type :=
  List (Std.U64 × V)

/-- Exact model of `OrderedSet<K>` (`BTreeSet<u64>`): a list of `u64` keys in
strictly ascending order. -/
structure OrderedSet (K : Type) where
  entries : List Std.U64
  sorted : entries.Pairwise (fun a b => a.val < b.val)

/-- Exact model of `SetIter<'a, K>` (`btree_set::Iter<'a, u64>`): the remaining
suffix of sorted `u64` keys to yield. -/
abbrev SetIter (_K : Type) : Type :=
  List Std.U64

/-- Pure sorted-list lookup corresponding to `BTreeMap::get`. -/
def mapLookup {V : Type} (k : Std.U64) : List (Std.U64 × V) → Option V
  | [] => none
  | (k', v) :: rest =>
    if k' = k then some v
    else if k.val < k'.val then none
    else mapLookup k rest

/-- Pure sorted-list insertion corresponding to `BTreeMap::insert`. -/
def mapInsertList {V : Type} (k : Std.U64) (v : V) :
    List (Std.U64 × V) → Option V × List (Std.U64 × V)
  | [] => (none, [(k, v)])
  | (k', v') :: rest =>
    if k.val < k'.val then (none, (k, v) :: (k', v') :: rest)
    else if k' = k then (some v', (k, v) :: rest)
    else
      let (old, rest') := mapInsertList k v rest
      (old, (k', v') :: rest')

/-- Pure sorted-list removal corresponding to `BTreeMap::remove`. -/
def mapRemoveList {V : Type} (k : Std.U64) :
    List (Std.U64 × V) → Option V × List (Std.U64 × V)
  | [] => (none, [])
  | (k', v') :: rest =>
    if k' = k then (some v', rest)
    else
      let (old, rest') := mapRemoveList k rest
      (old, (k', v') :: rest')

/-- Pure sorted-list insertion corresponding to `BTreeSet::insert`. -/
def setInsertList (k : Std.U64) : List Std.U64 → Bool × List Std.U64
  | [] => (true, [k])
  | k' :: rest =>
    if k.val < k'.val then (true, k :: k' :: rest)
    else if k' = k then (false, k' :: rest)
    else
      let (ins, rest') := setInsertList k rest
      (ins, k' :: rest')

/-- Pure sorted-list removal corresponding to `BTreeSet::remove`. -/
def setRemoveList (k : Std.U64) : List Std.U64 → Bool × List Std.U64
  | [] => (false, [])
  | k' :: rest =>
    if k' = k then (true, rest)
    else
      let (rem, rest') := setRemoveList k rest
      (rem, k' :: rest')

end OmmxCore.Spec.BTreeModel
