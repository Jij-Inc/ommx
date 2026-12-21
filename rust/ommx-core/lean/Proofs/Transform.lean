import Spec.Definitions
import Proofs.OneHotReification
import Proofs.Sos1Reification
import OMMXProof.Instance.Transform.Basic

/-!
# `CoreTransform` Proofs (Theorem (b)) and `OMMXProof.Instance.Transform` Bridge

Proves Theorem (b) (`reify_promote_one_hot_transform_sound` and
`reify_promote_sos1_transform_sound`) for the extracted Rust functions via
explicit `encode`/`decode` `CoreTransform` witnesses, and provides the
finite-variable packed bridge `coreTransform_to_ommxProof_transform`
connecting `Spec.CoreTransform` directly to `OMMXProof.Instance.Transform`.
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result
open OmmxCore.Spec

/-- Theorem (b) for One-Hot: whenever extracted
`Instance::reify_and_promote_one_hot` succeeds on a `WellFormed` rational
instance at exact zero tolerance, the identity `CoreTransform`
`{ encode := some, decode := some }` satisfies `IsReduction`, `IsRelaxation`,
`SourceObjectivePreserving`, `TargetObjectivePreserving`, `SourceRoundTrip`,
and `TargetRoundTrip`.
Delegated to by `Spec.Theorems.reify_promote_one_hot_transform_sound`. -/
theorem reify_promote_one_hot_transform_sound
    {inst inst_after : instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedSet id.VariableID))
    {report : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    (hok : instance.Instance.reify_and_promote_one_hot ratScalar inst request exactTol =
      ok (.Ok (inst_after, report))) :
    ∃ tr : CoreTransform inst inst_after,
      tr.IsReduction ∧
      tr.IsRelaxation ∧
      tr.SourceObjectivePreserving ∧
      tr.TargetObjectivePreserving ∧
      tr.SourceRoundTrip ∧
      tr.TargetRoundTrip := by
  rcases reify_promote_one_hot_observable_sound hwf request hok with
    ⟨hsense, hiff, hobj, _, _, _⟩
  refine ⟨{ encode := some, decode := some }, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · intro y hfy; exact ⟨y, rfl, (hiff y).mp hfy⟩
  · intro x hfx; exact ⟨x, rfl, (hiff x).mpr hfx⟩
  · refine ⟨hsense.symm, fun {x} hfx => ?_⟩
    simp [hobj x hfx]
  · refine ⟨hsense.symm, fun {y} hfy => ?_⟩
    simp [hobj y ((hiff y).mp hfy)]
  · intro x _; rfl
  · intro y _; rfl

/-- Theorem (b) for SOS1: whenever extracted
`Instance::reify_and_promote_sos1_big_m` succeeds on a `WellFormed` rational
instance at exact zero tolerance, `{ encode := fun x => some (populateState inst_after x),
decode := some }` satisfies `IsReduction`, `IsRelaxation`,
`SourceObjectivePreserving`, `TargetObjectivePreserving`, and `TargetRoundTrip`
(without assuming `0 ∈ [l_i, u_i]`).
Delegated to by `Spec.Theorems.reify_promote_sos1_transform_sound`. -/
theorem reify_promote_sos1_transform_sound
    {inst inst_after : instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {report : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ))}
    (hok : instance.Instance.reify_and_promote_sos1_big_m ratScalar inst request exactTol =
      ok (.Ok (inst_after, report))) :
    ∃ tr : CoreTransform inst inst_after,
      tr.IsReduction ∧
      tr.IsRelaxation ∧
      tr.SourceObjectivePreserving ∧
      tr.TargetObjectivePreserving ∧
      tr.TargetRoundTrip := by
  rcases reify_promote_sos1_observable_sound hwf request hok with
    ⟨hsense, hred, _, hrelax, _⟩
  refine ⟨{ encode := fun x => some (populateState inst_after x), decode := some },
    ?_, ?_, ?_, ?_, ?_⟩
  · intro y hfy; exact ⟨y, rfl, (hred y hfy).1⟩
  · intro x hfx; exact ⟨populateState inst_after x, rfl, (hrelax x hfx).1⟩
  · refine ⟨hsense.symm, fun {x} hfx => ?_⟩
    simp only [Option.map_some]
    exact congrArg some (hrelax x hfx).2.1
  · refine ⟨hsense.symm, fun {y} hfy => ?_⟩
    simp only [Option.map_some]
    exact congrArg some (hred y hfy).2
  · intro y hfy
    change some (populateState inst_after y) = some y
    exact congrArg some (populateState_eq_self_of_fixed inst_after y hfy.2.1 hfy.2.2.1)

/-- Finite-variable packed bridge connecting any `Spec.CoreTransform` between
extracted `ommx-core` instances directly to `OMMXProof.Instance.Transform`
(in `/lean/OMMXProof/Instance/Transform/Basic.lean`). -/
theorem coreTransform_to_ommxProof_transform
    {source target : instance.Instance ℚ}
    (tr : CoreTransform source target)
    {n m : Nat}
    (ommxSrc : OMMXProof.Instance n)
    (ommxTgt : OMMXProof.Instance m)
    (packSrc : Assignment → OMMXProof.State n)
    (unpackSrc : OMMXProof.State n → Assignment)
    (packTgt : Assignment → OMMXProof.State m)
    (unpackTgt : OMMXProof.State m → Assignment)
    (hsense : source.sense = target.sense → ommxSrc.sense = ommxTgt.sense)
    (hsrc_feas_to : ∀ s, ommxSrc.Feasible s → FullFeasible source (unpackSrc s))
    (hsrc_feas_from : ∀ x, FullFeasible source x → ommxSrc.Feasible (packSrc x))
    (htgt_feas_to : ∀ t, ommxTgt.Feasible t → FullFeasible target (unpackTgt t))
    (htgt_feas_from : ∀ y, FullFeasible target y → ommxTgt.Feasible (packTgt y))
    (hsrc_obj_to : ∀ s, ommxSrc.Feasible s →
      ObjectiveValue source (unpackSrc s) = ommxSrc.ObjectiveValue s)
    (hsrc_obj_from : ∀ x, FullFeasible source x →
      ommxSrc.ObjectiveValue (packSrc x) = ObjectiveValue source x)
    (htgt_obj_to : ∀ t, ommxTgt.Feasible t →
      ObjectiveValue target (unpackTgt t) = ommxTgt.ObjectiveValue t)
    (htgt_obj_from : ∀ y, FullFeasible target y →
      ommxTgt.ObjectiveValue (packTgt y) = ObjectiveValue target y)
    (hsrc_rt : ∀ s, ommxSrc.Feasible s → packSrc (unpackSrc s) = s)
    (htgt_rt : ∀ t, ommxTgt.Feasible t → packTgt (unpackTgt t) = t)
    (hsrc_unpack_pack : ∀ x, FullFeasible source x →
      ∀ p ∈ source.decision_variables.entries, unpackSrc (packSrc x) p.1 = x p.1)
    (htgt_unpack_pack : ∀ y, FullFeasible target y →
      ∀ p ∈ target.decision_variables.entries, unpackTgt (packTgt y) p.1 = y p.1)
    (henc_congr : ∀ x₁ x₂, FullFeasible source x₁ →
      (∀ p ∈ source.decision_variables.entries, x₂ p.1 = x₁ p.1) →
      Option.map packTgt (tr.encode x₂) = Option.map packTgt (tr.encode x₁))
    (hdec_congr : ∀ y₁ y₂, FullFeasible target y₁ →
      (∀ p ∈ target.decision_variables.entries, y₂ p.1 = y₁ p.1) →
      Option.map packSrc (tr.decode y₂) = Option.map packSrc (tr.decode y₁)) :
    let ommxTr : OMMXProof.Instance.Transform ommxSrc :=
      { targetDimension := m
        target := ommxTgt
        encode := fun s => (tr.encode (unpackSrc s)).map packTgt
        decode := fun t => (tr.decode (unpackTgt t)).map packSrc }
    (tr.IsReduction → ommxTr.IsReduction) ∧
    (tr.IsRelaxation → ommxTr.IsRelaxation) ∧
    (tr.SourceObjectivePreserving → tr.IsRelaxation → ommxTr.SourceObjectivePreserving) ∧
    (tr.TargetObjectivePreserving → tr.IsReduction → ommxTr.TargetObjectivePreserving) ∧
    (tr.SourceRoundTrip → tr.IsRelaxation → ommxTr.SourceRoundTrip) ∧
    (tr.TargetRoundTrip → tr.IsReduction → ommxTr.TargetRoundTrip) := by
  dsimp only
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩
  · intro hred t ht
    rcases hred (htgt_feas_to t ht) with ⟨x, hx_mem, hfx⟩
    simp only [Option.mem_def] at hx_mem
    exact ⟨packSrc x, by simp [hx_mem], hsrc_feas_from x hfx⟩
  · intro hrel s hs
    rcases hrel (hsrc_feas_to s hs) with ⟨y, hy_mem, hfy⟩
    simp only [Option.mem_def] at hy_mem
    exact ⟨packTgt y, by simp [hy_mem], htgt_feas_from y hfy⟩
  · rintro ⟨hs, hobj⟩ hrel
    refine ⟨hsense hs, fun {s} hfs => ?_⟩
    rcases hrel (hsrc_feas_to s hfs) with ⟨y, hy_mem, hfy⟩
    simp only [Option.mem_def] at hy_mem
    have hval := hobj (hsrc_feas_to s hfs)
    rw [hy_mem, Option.map_some] at hval
    have hy_eq : ObjectiveValue target y = ObjectiveValue source (unpackSrc s) :=
      Option.some.inj hval
    simp only [hy_mem, Option.map_some, htgt_obj_from y hfy, hy_eq, hsrc_obj_to s hfs]
  · rintro ⟨hs, hobj⟩ hred
    refine ⟨hsense hs, fun {t} hft => ?_⟩
    rcases hred (htgt_feas_to t hft) with ⟨x, hx_mem, hfx⟩
    simp only [Option.mem_def] at hx_mem
    have hval := hobj (htgt_feas_to t hft)
    rw [hx_mem, Option.map_some] at hval
    have hx_eq : ObjectiveValue source x = ObjectiveValue target (unpackTgt t) :=
      Option.some.inj hval
    simp only [hx_mem, Option.map_some, hsrc_obj_from x hfx, hx_eq, htgt_obj_to t hft]
  · intro hrt hrel s hfs
    have hfx := hsrc_feas_to s hfs
    rcases hrel hfx with ⟨y, hy_mem, hfy⟩
    simp only [Option.mem_def] at hy_mem
    have hbind : tr.decode y = some (unpackSrc s) := by
      have h := hrt hfx
      rw [hy_mem] at h
      exact h
    change Option.map packTgt (tr.encode (unpackSrc s)) >>=
      (fun t => Option.map packSrc (tr.decode (unpackTgt t))) = some s
    rw [hy_mem]
    change Option.map packSrc (tr.decode (unpackTgt (packTgt y))) = some s
    rw [hdec_congr y (unpackTgt (packTgt y)) hfy (htgt_unpack_pack y hfy), hbind]
    simp only [Option.map_some, hsrc_rt s hfs]
  · intro hrt hred t hft
    have hfy := htgt_feas_to t hft
    rcases hred hfy with ⟨x, hx_mem, hfx⟩
    simp only [Option.mem_def] at hx_mem
    have hbind : tr.encode x = some (unpackTgt t) := by
      have h := hrt hfy
      rw [hx_mem] at h
      exact h
    change Option.map packSrc (tr.decode (unpackTgt t)) >>=
      (fun s => Option.map packTgt (tr.encode (unpackSrc s))) = some t
    rw [hx_mem]
    change Option.map packTgt (tr.encode (unpackSrc (packSrc x))) = some t
    rw [henc_congr x (unpackSrc (packSrc x)) hfx (hsrc_unpack_pack x hfx), hbind]
    simp only [Option.map_some, htgt_rt t hft]

end OmmxCore.Proofs
