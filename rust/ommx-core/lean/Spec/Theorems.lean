import Spec.Definitions
import Proofs.Bound
import Proofs.Linear
import Proofs.IndicatorBigM
import Proofs.OneHotPlan
import Proofs.OneHotReification
import Proofs.Sos1Plan
import Proofs.Sos1Reification
import Proofs.Transform
import Proofs.Production
import Proofs.WellFormed

/-!
# Human-Reviewed Specification Theorems for `ommx-core`

Every theorem is stated explicitly in terms of the Aeneas-extracted `OmmxCore`
functions and `Spec.Definitions`, with zero tactics; every proof delegates in
one line to the AI-maintained `Proofs/` library.
-/

namespace OmmxCore.Spec

open Aeneas Aeneas.Std Result

/-! ## Extracted `Bound` and `Linear` operations -/

/-- Extracted `Bound::contains` (at exact zero tolerance) decides `BoundHolds`. -/
theorem bound_contains_correct (b : OmmxCore.bound.Bound ℚ) (v : ℚ) :
    ∃ res, OmmxCore.bound.Bound.contains ratScalar b v exactTol = ok res ∧
      (res = true ↔ BoundHolds b v) :=
  OmmxCore.Proofs.bound_contains_spec b v

/-- Extracted `Bound::add_ref` succeeds on valid rational bounds and soundly bounds sums. -/
theorem bound_add_ref_sound (b₁ b₂ : OmmxCore.bound.Bound ℚ)
    (hb₁ : ValidBound b₁) (hb₂ : ValidBound b₂) :
    ∃ b', OmmxCore.bound.Bound.add_ref ratScalar b₁ b₂ = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v₁ v₂, BoundHolds b₁ v₁ → BoundHolds b₂ v₂ → BoundHolds b' (v₁ + v₂) :=
  OmmxCore.Proofs.bound_add_ref_sound b₁ b₂ hb₁ hb₂

/-- Extracted `Bound::scale_ref` succeeds on any valid rational bound and scalar. -/
theorem bound_scale_ref_sound (b : OmmxCore.bound.Bound ℚ)
    (hb : ValidBound b) (s : ℚ) :
    ∃ b', OmmxCore.bound.Bound.scale_ref ratScalar b s = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v, BoundHolds b v → BoundHolds b' (s * v) :=
  OmmxCore.Proofs.bound_scale_ref_sound b hb s

/-- Extracted `Linear::evaluate` agrees with `evalLinear` on total states. -/
theorem linear_evaluate_correct (f : OmmxCore.linear.Linear ℚ)
    (state : collections.OrderedMap OmmxCore.id.VariableID ℚ)
    (x : Assignment)
    (hdom : ∀ p ∈ f.terms.entries, (p.1, x p.1) ∈ state.entries) :
    OmmxCore.linear.Linear.evaluate ratScalar f state = ok (.Ok (evalLinear f x)) :=
  OmmxCore.Proofs.linear_evaluate_spec f state x hdom

/-- Extracted `Linear::evaluate_bound` succeeds and soundly bounds `evalLinear f x`. -/
theorem linear_evaluate_bound_sound (f : OmmxCore.linear.Linear ℚ)
    (vars : collections.OrderedMap OmmxCore.id.VariableID
      (OmmxCore.decision_variable.DecisionVariable ℚ))
    (hvalid : ∀ p ∈ vars.entries, ValidBound p.2.bound) :
    ∃ fbound, OmmxCore.linear.Linear.evaluate_bound ratScalar f vars = ok (.Ok fbound) ∧
      ValidBound fbound ∧
      ∀ x : Assignment,
        (∀ p ∈ vars.entries, BoundHolds p.2.bound (x p.1)) →
        BoundHolds fbound (evalLinear f x) :=
  OmmxCore.Proofs.linear_evaluate_bound_sound f vars hvalid

/-! ## Extracted Indicator Big-M lowering -/

/-- Error-atomicity of `Instance::convert_indicator_to_constraint`. -/
theorem convert_indicator_error_atomic
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {err : OmmxCore.instance.IndicatorConversionError}
    (h : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Err err, inst_after)) :
    inst_after = inst :=
  OmmxCore.Proofs.convert_indicator_error_atomic hwf h

/-- Explicit rejection of unsupported variable kinds (`Semi*` / `FiniteDomain`). -/
theorem convert_indicator_rejects_semi_kind
    {inst : OmmxCore.instance.Instance ℚ} (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {ic : OmmxCore.indicator.IndicatorConstraint ℚ}
    (hic : (indicator_id, ic) ∈ inst.indicator_constraints.entries)
    {vid : OmmxCore.id.VariableID} {coeff : OmmxCore.coefficient.Coefficient ℚ}
    {dv : OmmxCore.decision_variable.DecisionVariable ℚ}
    (hterm : (vid, coeff) ∈ ic.function.terms.entries)
    (hdv : (vid, dv) ∈ inst.decision_variables.entries)
    (hunsupp : ¬ SupportedKind dv.kind) :
    ∃ vid' k, ¬ SupportedKind k ∧
      OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
        ok (.Err (.UnsupportedVariableKind vid' k), inst) :=
  OmmxCore.Proofs.convert_indicator_rejects_semi_kind hwf hic hterm hdv hunsupp

/-- Soundness of `Instance::convert_indicator_to_constraint` (works even in the
presence of bystander `Semi*`/`FiniteDomain` variables outside the indicator body). -/
theorem convert_indicator_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {removed : OmmxCore.indicator.IndicatorConstraint ℚ}
    {new_ids : alloc.vec.Vec OmmxCore.id.ConstraintID}
    (hconv : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Ok (removed, new_ids), inst_after)) :
    inst_after.sense = inst.sense ∧
      (∀ x : Assignment, ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
      (∀ x : Assignment, Feasible inst_after x ↔ Feasible inst x) :=
  OmmxCore.Proofs.convert_indicator_sound hwf hconv

/-! ## Extracted One-Hot reification and promotion -/

/-- View-generic One-Hot planner soundness for any `ViewConsistent` `PromotionView`. -/
theorem plan_reify_one_hot_view_sound {V : Type}
    (pvInst : OmmxCore.promotion.PromotionView V ℚ) (view : V)
    (inst : OmmxCore.instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedSet OmmxCore.id.VariableID))
    {res : core.result.Result (OmmxCore.promotion.OneHotReificationPlan ℚ)
      (OmmxCore.promotion.BatchInfeasibility ℚ)}
    (hplan : OmmxCore.promotion.plan_reify_and_promote_one_hot
      ratScalar pvInst view request exactTol = ok res) :
    match res with
    | .Err _ => ∀ x : Assignment, ¬ FullFeasible inst x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid →
        ∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ p ∈ plan.derived_fixes.entries,
        ∀ x : Assignment, FullFeasible inst x → x p.1 = p.2) ∧
      (∀ pl ∈ plan.promotions.val,
        ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
          (∀ x : Assignment, FullFeasible inst x → OneHotHolds pl.one_hot_constraint x) ∧
          (∀ x : Assignment,
            (∀ q ∈ inst.decision_variables.entries, DomainHolds q.2 (x q.1)) →
            OneHotHolds pl.one_hot_constraint x → ConstraintHolds c x)) :=
  OmmxCore.Proofs.plan_reify_one_hot_view_sound pvInst view inst hvc hwf request hplan

/-- Theorem (a) for One-Hot: observable feasibility, objective preservation,
`populateState` identity on feasible states, and `Determined` postcondition. -/
theorem reify_promote_one_hot_observable_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedSet OmmxCore.id.VariableID))
    {report : collections.OrderedMap OmmxCore.id.ConstraintID
      (OmmxCore.promotion.ReifiedPromotion OmmxCore.id.OneHotConstraintID
        (OmmxCore.promotion.OneHotReifyError ℚ))}
    (hok : OmmxCore.instance.Instance.reify_and_promote_one_hot
      ratScalar inst request exactTol = ok (.Ok (inst_after, report))) :
    inst_after.sense = inst.sense ∧
    (∀ x : Assignment, FullFeasible inst_after x ↔ FullFeasible inst x) ∧
    (∀ x : Assignment, FullFeasible inst x →
      ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
    (∀ raw : Assignment, ActiveFeasible inst_after raw →
      FullFeasible inst (populateState inst_after raw) ∧
      ObjectiveValue inst (populateState inst_after raw) = EvalObjective inst_after raw) ∧
    (∀ x : Assignment, FullFeasible inst x →
      ActiveFeasible inst_after x ∧
      EvalObjective inst_after x = ObjectiveValue inst x ∧
      populateState inst_after x = x) ∧
    (∀ p ∈ report.entries, p.2 = .Determined →
      ∀ members, (p.1, members) ∈ request.entries →
        ∀ v ∈ members.entries, ∃ val, (v, val) ∈ inst_after.fixed_values.entries) :=
  OmmxCore.Proofs.reify_promote_one_hot_observable_sound hwf request hok

/-- Theorem (b) for One-Hot: `OMMXProof`-style bidirectional `CoreTransform`
(repackaging Theorem (a), `reify_promote_one_hot_observable_sound`, into
`CoreTransform`'s `encode`/`decode` interface). -/
theorem reify_promote_one_hot_transform_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedSet OmmxCore.id.VariableID))
    {report : collections.OrderedMap OmmxCore.id.ConstraintID
      (OmmxCore.promotion.ReifiedPromotion OmmxCore.id.OneHotConstraintID
        (OmmxCore.promotion.OneHotReifyError ℚ))}
    (hok : OmmxCore.instance.Instance.reify_and_promote_one_hot
      ratScalar inst request exactTol = ok (.Ok (inst_after, report))) :
    ∃ tr : CoreTransform inst inst_after,
      tr.IsReduction ∧ tr.IsRelaxation ∧
      tr.SourceObjectivePreserving ∧ tr.TargetObjectivePreserving ∧
      tr.SourceRoundTrip ∧ tr.TargetRoundTrip :=
  OmmxCore.Proofs.reify_promote_one_hot_transform_sound hwf request hok

/-- Theorem (c) for One-Hot: honesty of per-request and outer `Infeasible` on `inst`. -/
theorem reify_promote_one_hot_infeasible_honest
    {inst : OmmxCore.instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedSet OmmxCore.id.VariableID)) :
    (∀ inst_after report row_id cid,
      OmmxCore.instance.Instance.reify_and_promote_one_hot
        ratScalar inst request exactTol = ok (.Ok (inst_after, report)) →
      (row_id, .Infeasible cid) ∈ report.entries →
      (∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ raw : Assignment, ¬ ActiveFeasible inst raw)) ∧
    (∀ inf,
      OmmxCore.instance.Instance.reify_and_promote_one_hot
        ratScalar inst request exactTol = ok (.Err (.Infeasible inf)) →
      (∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ raw : Assignment, ¬ ActiveFeasible inst raw)) :=
  OmmxCore.Proofs.reify_promote_one_hot_infeasible_honest hwf request

/-! ## Extracted SOS1 Big-M reification and promotion -/

/-- View-generic SOS1 Big-M planner soundness for any `ViewConsistent` `PromotionView`. -/
theorem plan_reify_sos1_view_sound {V : Type}
    (pvInst : OmmxCore.promotion.PromotionView V ℚ) (view : V)
    (inst : OmmxCore.instance.Instance ℚ)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedMap OmmxCore.id.VariableID
        OmmxCore.sos1_promotion.Sos1BigMSelectorClaim))
    {res : core.result.Result (OmmxCore.sos1_promotion.Sos1ReificationPlan ℚ)
      (OmmxCore.promotion.BatchInfeasibility ℚ)}
    (hplan : OmmxCore.sos1_promotion.plan_reify_and_promote_sos1_big_m
      ratScalar pvInst view request exactTol = ok res) :
    match res with
    | .Err _ => ∀ x : Assignment, ¬ FullFeasible inst x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid →
        ∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ p ∈ plan.derived_fixes.entries,
        ∀ x : Assignment, FullFeasible inst x → x p.1 = p.2) ∧
      (∀ p ∈ plan.tightened_bounds.entries,
        ∀ x : Assignment, FullFeasible inst x → BoundHolds p.2 (x p.1)) ∧
      (∀ pl ∈ plan.promotions.val,
        (∀ q ∈ pl.fresh_selectors.entries,
          pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false) ∧
        (∀ x : Assignment, FullFeasible inst x → Sos1Holds pl.sos1_constraint x) ∧
        (∀ y : Assignment,
          (∀ q ∈ inst.decision_variables.entries, DomainHolds q.2 (y q.1)) →
          (∀ q ∈ pl.tightened_bounds.entries, BoundHolds q.2 (y q.1)) →
          (∀ q ∈ pl.fresh_selectors.entries, y q.2 = if y q.1 = 0 then 0 else 1) →
          Sos1Holds pl.sos1_constraint y →
          ∀ cid ∈ pl.relaxed_constraint_ids.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
            ConstraintHolds c y)) :=
  OmmxCore.Proofs.plan_reify_sos1_view_sound pvInst view inst hvc hwf request hplan

/-- Theorem (a) for SOS1: observable feasibility, objective preservation,
agreement outside newly-dependent fresh selectors, and `Determined`
postcondition (without assuming `0 ∈ [l_i, u_i]`). -/
theorem reify_promote_sos1_observable_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedMap OmmxCore.id.VariableID
        OmmxCore.sos1_promotion.Sos1BigMSelectorClaim))
    {report : collections.OrderedMap OmmxCore.id.ConstraintID
      (OmmxCore.promotion.ReifiedPromotion OmmxCore.id.Sos1ConstraintID
        (OmmxCore.sos1_promotion.Sos1ReifyError ℚ))}
    (hok : OmmxCore.instance.Instance.reify_and_promote_sos1_big_m
      ratScalar inst request exactTol = ok (.Ok (inst_after, report))) :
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
          (∀ s, q.2.selector_id q.1 = ok s → ∃ val, (s, val) ∈ inst_after.fixed_values.entries)) :=
  OmmxCore.Proofs.reify_promote_sos1_observable_sound hwf request hok

/-- Theorem (b) for SOS1: `OMMXProof`-style bidirectional `CoreTransform`
(repackaging Theorem (a), `reify_promote_sos1_observable_sound`, into
`CoreTransform`'s `encode`/`decode` interface, without assuming `0 ∈ [l_i, u_i]`). -/
theorem reify_promote_sos1_transform_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedMap OmmxCore.id.VariableID
        OmmxCore.sos1_promotion.Sos1BigMSelectorClaim))
    {report : collections.OrderedMap OmmxCore.id.ConstraintID
      (OmmxCore.promotion.ReifiedPromotion OmmxCore.id.Sos1ConstraintID
        (OmmxCore.sos1_promotion.Sos1ReifyError ℚ))}
    (hok : OmmxCore.instance.Instance.reify_and_promote_sos1_big_m
      ratScalar inst request exactTol = ok (.Ok (inst_after, report))) :
    ∃ tr : CoreTransform inst inst_after,
      tr.IsReduction ∧ tr.IsRelaxation ∧
      tr.SourceObjectivePreserving ∧ tr.TargetObjectivePreserving ∧
      tr.TargetRoundTrip :=
  OmmxCore.Proofs.reify_promote_sos1_transform_sound hwf request hok

/-- Theorem (c) for SOS1: honesty of per-request and outer `Infeasible` on `inst`. -/
theorem reify_promote_sos1_infeasible_honest
    {inst : OmmxCore.instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedMap OmmxCore.id.VariableID
        OmmxCore.sos1_promotion.Sos1BigMSelectorClaim)) :
    (∀ inst_after report row_id cid,
      OmmxCore.instance.Instance.reify_and_promote_sos1_big_m
        ratScalar inst request exactTol = ok (.Ok (inst_after, report)) →
      (row_id, .Infeasible cid) ∈ report.entries →
      (∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ raw : Assignment, ¬ ActiveFeasible inst raw)) ∧
    (∀ inf,
      OmmxCore.instance.Instance.reify_and_promote_sos1_big_m
        ratScalar inst request exactTol = ok (.Err (.Infeasible inf)) →
      (∀ x : Assignment, ¬ FullFeasible inst x) ∧
      (∀ raw : Assignment, ¬ ActiveFeasible inst raw)) :=
  OmmxCore.Proofs.reify_promote_sos1_infeasible_honest hwf request

/-! ## Production propagation and planner-plus-host-contract theorems -/

/-- Extracted `OneHotConstraint::propagate` at exact zero tolerance: conflict
errors certify unsatisfiability under `state`, while `Ok` outcomes derive only
forced values and preserve `OneHotHolds`. -/
theorem one_hot_propagate_sound (oh : OmmxCore.one_hot.OneHotConstraint)
    (state : collections.OrderedMap OmmxCore.id.VariableID ℚ)
    {res : core.result.Result
      (OmmxCore.one_hot.OneHotPropagateOutcome ×
        collections.OrderedMap OmmxCore.id.VariableID ℚ)
      (OmmxCore.one_hot.OneHotPropagateError ℚ)}
    (hok : OmmxCore.one_hot.OneHotConstraint.propagate ratScalar oh state exactTol = ok res) :
    match res with
    | .Err err =>
      OmmxCore.one_hot.OneHotPropagateError.is_conflict err = ok true →
        ∀ x : Assignment, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ OneHotHolds oh x
    | .Ok (outcome, additional) =>
      (∀ x : Assignment, (∀ p ∈ state.entries, x p.1 = p.2) → OneHotHolds oh x →
        ∀ p ∈ additional.entries, x p.1 = p.2) ∧
      match outcome with
      | .Consumed _ =>
        ∀ x : Assignment, (∀ p ∈ state.entries, x p.1 = p.2) →
          (∀ p ∈ additional.entries, x p.1 = p.2) → OneHotHolds oh x
      | .Active kept =>
        ∀ x : Assignment, (∀ p ∈ state.entries, x p.1 = p.2) →
          (OneHotHolds kept x ↔ OneHotHolds oh x) :=
  OmmxCore.Proofs.one_hot_propagate_sound oh state hok

/-- Extracted `Sos1Constraint::propagate` at exact zero tolerance: conflict
errors (`MultipleNonzero`) certify unsatisfiability under `state`, while `Ok`
outcomes derive only forced values and preserve `Sos1Holds`. -/
theorem sos1_propagate_sound (sos : OmmxCore.sos1.Sos1Constraint)
    (state : collections.OrderedMap OmmxCore.id.VariableID ℚ)
    {res : core.result.Result
      (OmmxCore.sos1.Sos1PropagateOutcome ×
        collections.OrderedMap OmmxCore.id.VariableID ℚ)
      (OmmxCore.sos1.Sos1PropagateError ℚ)}
    (hok : OmmxCore.sos1.Sos1Constraint.propagate ratScalar sos state exactTol = ok res) :
    match res with
    | .Err err =>
      OmmxCore.sos1.Sos1PropagateError.is_conflict err = ok true →
        ∀ x : Assignment, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ Sos1Holds sos x
    | .Ok (outcome, additional) =>
      (∀ p ∈ additional.entries, ∀ x : Assignment,
        (∀ q ∈ state.entries, x q.1 = q.2) → Sos1Holds sos x → x p.1 = p.2) ∧
      (∀ x : Assignment, (∀ q ∈ state.entries, x q.1 = q.2) →
        (∀ p ∈ additional.entries, x p.1 = p.2) →
        match outcome with
        | .Active rem => Sos1Holds rem x ↔ Sos1Holds sos x
        | .Consumed _ => Sos1Holds sos x) :=
  OmmxCore.Proofs.sos1_propagate_sound sos state hok

/-- Production One-Hot composition theorem: combines extracted
`plan_reify_and_promote_one_hot` and `is_one_hot_determined` over any
`ViewConsistent` host view (whose `HostFeasible` refines `inst`) with the
abstract `HostOneHotExecSpec` contract. Planner-level `.Err` and per-request
`.Infeasible` certify `∀ x, ¬ HostFeasible x` unconditionally. -/
theorem production_reify_one_hot_sound {V : Type}
    (pvInst : OmmxCore.promotion.PromotionView V ℚ) (view : V)
    (inst : OmmxCore.instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedSet OmmxCore.id.VariableID))
    {res : core.result.Result (OmmxCore.promotion.OneHotReificationPlan ℚ)
      (OmmxCore.promotion.BatchInfeasibility ℚ)}
    (hplan : OmmxCore.promotion.plan_reify_and_promote_one_hot
      ratScalar pvInst view request exactTol = ok res) :
    match res with
    | .Err _ => ∀ x : Assignment, ¬ HostFeasible x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid →
        ∀ x : Assignment, ¬ HostFeasible x) ∧
      (∀ p ∈ plan.derived_fixes.entries, ∀ x : Assignment, HostFeasible x → x p.1 = p.2) ∧
      (∀ (view' : V) (members : collections.OrderedSet OmmxCore.id.VariableID),
        OmmxCore.promotion.is_one_hot_determined ratScalar pvInst view' members = ok true →
        ∀ v ∈ members.entries, ∃ val, pvInst.fixed_value view' v = ok (some val)) ∧
      (∀ (HostObjective HostObjective' : Assignment → ℚ)
         (HostFeasible' : Assignment → Prop)
         (HostPopulate : Assignment → Assignment)
         (hostOuterInfeasible : Prop),
        HostOneHotExecSpec inst HostFeasible HostObjective plan
          HostFeasible' HostObjective' HostPopulate hostOuterInfeasible →
        (hostOuterInfeasible → ∀ x : Assignment, ¬ HostFeasible x) ∧
        (∀ x : Assignment, HostFeasible' x ↔ HostFeasible x) ∧
        (∀ x : Assignment, HostFeasible x → HostObjective' x = HostObjective x) ∧
        (∀ raw : Assignment, HostFeasible' (HostPopulate raw) →
          HostFeasible (HostPopulate raw) ∧
          HostObjective (HostPopulate raw) = HostObjective' (HostPopulate raw)) ∧
        (∀ x : Assignment, HostFeasible x →
          HostFeasible' (HostPopulate x) ∧ HostPopulate x = x)) :=
  OmmxCore.Proofs.production_reify_one_hot_sound
    pvInst view inst HostFeasible hrelax hvc hwf request hplan

/-- Production SOS1 Big-M composition theorem: combines extracted
`plan_reify_and_promote_sos1_big_m` and `is_sos1_determined` over any
`ViewConsistent` host view (whose `HostFeasible` refines `inst`) with the
abstract `HostSos1ExecSpec` contract. Planner-level `.Err` and per-request
`.Infeasible` certify `∀ x, ¬ HostFeasible x` unconditionally. -/
theorem production_reify_sos1_sound {V : Type}
    (pvInst : OmmxCore.promotion.PromotionView V ℚ) (view : V)
    (inst : OmmxCore.instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedMap OmmxCore.id.VariableID
        OmmxCore.sos1_promotion.Sos1BigMSelectorClaim))
    {res : core.result.Result (OmmxCore.sos1_promotion.Sos1ReificationPlan ℚ)
      (OmmxCore.promotion.BatchInfeasibility ℚ)}
    (hplan : OmmxCore.sos1_promotion.plan_reify_and_promote_sos1_big_m
      ratScalar pvInst view request exactTol = ok res) :
    match res with
    | .Err _ => ∀ x : Assignment, ¬ HostFeasible x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid →
        ∀ x : Assignment, ¬ HostFeasible x) ∧
      (∀ p ∈ plan.derived_fixes.entries, ∀ x : Assignment, HostFeasible x → x p.1 = p.2) ∧
      (∀ p ∈ plan.tightened_bounds.entries,
        ∀ x : Assignment, HostFeasible x → BoundHolds p.2 (x p.1)) ∧
      (∀ pl ∈ plan.promotions.val, ∀ q ∈ pl.fresh_selectors.entries,
        pvInst.is_dependent view q.1 = ok false ∧ pvInst.is_dependent view q.2 = ok false) ∧
      (∀ (view' : V) (claims : collections.OrderedMap OmmxCore.id.VariableID
          OmmxCore.sos1_promotion.Sos1BigMSelectorClaim),
        OmmxCore.sos1_promotion.is_sos1_determined ratScalar pvInst view' claims = ok true →
        ∀ q ∈ claims.entries,
          (∃ val, pvInst.fixed_value view' q.1 = ok (some val)) ∧
          (∀ s, q.2.selector_id q.1 = ok s → ∃ val, pvInst.fixed_value view' s = ok (some val))) ∧
      (∀ (HostObjective HostObjective' : Assignment → ℚ)
         (HostFeasible' : Assignment → Prop)
         (HostPopulate : Assignment → Assignment)
         (hostOuterInfeasible : Prop),
        HostSos1ExecSpec inst HostFeasible HostObjective plan
          HostFeasible' HostObjective' HostPopulate hostOuterInfeasible →
        (hostOuterInfeasible → ∀ x : Assignment, ¬ HostFeasible x) ∧
        (∀ y : Assignment, HostFeasible' y → HostFeasible y ∧ HostObjective y = HostObjective' y) ∧
        (∀ raw : Assignment, HostFeasible' (HostPopulate raw) →
          HostFeasible (HostPopulate raw) ∧
          HostObjective (HostPopulate raw) = HostObjective' (HostPopulate raw)) ∧
        (∀ x : Assignment, HostFeasible x →
          HostFeasible' (HostPopulate x) ∧ HostObjective' (HostPopulate x) = HostObjective x)) :=
  OmmxCore.Proofs.production_reify_sos1_sound
    pvInst view inst HostFeasible hrelax hvc hwf request hplan

/-! ## `WellFormed` preservation across sequential transformations -/

/-- `Instance::convert_indicator_to_constraint` preserves `WellFormed`. -/
theorem convert_indicator_preserves_wellFormed
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {removed : OmmxCore.indicator.IndicatorConstraint ℚ}
    {new_ids : alloc.vec.Vec OmmxCore.id.ConstraintID}
    (hconv : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Ok (removed, new_ids), inst_after)) :
    WellFormed inst_after :=
  OmmxCore.Proofs.convert_indicator_preserves_wellFormed hwf hconv

/-- `Instance::reify_and_promote_one_hot` preserves `WellFormed`. -/
theorem reify_promote_one_hot_preserves_wellFormed
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedSet OmmxCore.id.VariableID))
    {report : collections.OrderedMap OmmxCore.id.ConstraintID
      (OmmxCore.promotion.ReifiedPromotion OmmxCore.id.OneHotConstraintID
        (OmmxCore.promotion.OneHotReifyError ℚ))}
    (hok : OmmxCore.instance.Instance.reify_and_promote_one_hot
      ratScalar inst request exactTol = ok (.Ok (inst_after, report))) :
    WellFormed inst_after :=
  OmmxCore.Proofs.reify_promote_one_hot_preserves_wellFormed hwf request hok

/-- `Instance::reify_and_promote_sos1_big_m` preserves `WellFormed`. -/
theorem reify_promote_sos1_preserves_wellFormed
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (request : collections.OrderedMap OmmxCore.id.ConstraintID
      (collections.OrderedMap OmmxCore.id.VariableID
        OmmxCore.sos1_promotion.Sos1BigMSelectorClaim))
    {report : collections.OrderedMap OmmxCore.id.ConstraintID
      (OmmxCore.promotion.ReifiedPromotion OmmxCore.id.Sos1ConstraintID
        (OmmxCore.sos1_promotion.Sos1ReifyError ℚ))}
    (hok : OmmxCore.instance.Instance.reify_and_promote_sos1_big_m
      ratScalar inst request exactTol = ok (.Ok (inst_after, report))) :
    WellFormed inst_after :=
  OmmxCore.Proofs.reify_promote_sos1_preserves_wellFormed hwf request hok

end OmmxCore.Spec
