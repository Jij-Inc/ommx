import Spec.Definitions
import Proofs.OneHotPlan
import Proofs.Sos1Plan

/-! Exact rational contracts for the native candidate validators called by `ommx`.
The host's batch planning and application of candidates are outside these contracts. -/

namespace OmmxCore.Spec
open Aeneas Aeneas.Std Result OmmxCore

/-- A validated OneHot candidate replaces its source equality under the variable domains. -/
theorem one_hot_candidate_sound {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V) (inst : instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (source_id : id.ConstraintID) {oh : one_hot.OneHotConstraint}
    (hok : promotion.build_one_hot_promotion_candidate ratScalar pvInst view source_id =
      ok (.Ok oh)) :
    ∃ c, (source_id, c) ∈ inst.constraints.entries ∧
      oh.variables.entries ≠ [] ∧
      (∀ x, FullFeasible inst x → OneHotHolds oh x) ∧
      (∀ x,
        (∀ p ∈ inst.decision_variables.entries,
          DomainHolds p.2 (x p.1)) →
        OneHotHolds oh x → ConstraintHolds c x) :=
  OmmxCore.Proofs.build_one_hot_promotion_candidate_spec pvInst view inst hvc hwf source_id hok

/-- A validated SOS1 candidate preserves its source rows with canonical selector reconstruction.
`hclip` supplies the host's finite-domain clipping contract. -/
theorem sos1_candidate_sound {V : Type}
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
    Sos1CandidateSound inst HostFeasible cardinality cand :=
  OmmxCore.Proofs.build_sos1_candidate_spec pvInst view inst HostFeasible hrelax hclip hvc hok

end OmmxCore.Spec
