import Aeneas
import Spec.BTreeModel

/-!
# External Type Bindings for Opaque `ommx_core::collections`

Wires Aeneas's external collection type names directly to the human-reviewed,
axiom-free definitions in `Spec.BTreeModel`.
-/

/-- Model of `ommx_core::collections::OrderedMap<K, V>`. -/
abbrev collections.OrderedMap := OmmxCore.Spec.BTreeModel.OrderedMap

/-- Model of `ommx_core::collections::MapIter<'a, K, V>`. -/
abbrev collections.MapIter := OmmxCore.Spec.BTreeModel.MapIter

/-- Model of `ommx_core::collections::OrderedSet<K>`. -/
abbrev collections.OrderedSet := OmmxCore.Spec.BTreeModel.OrderedSet

/-- Model of `ommx_core::collections::SetIter<'a, K>`. -/
abbrev collections.SetIter := OmmxCore.Spec.BTreeModel.SetIter
