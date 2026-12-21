import Spec.Definitions
import Proofs.Bound
import Proofs.Linear
import Proofs.IndicatorBigM
import Proofs.OneHotPlan
import Proofs.OneHotReification

/-!
# Human-Reviewed Specification Theorems for `ommx-core`

This file is part of the **Human-Reviewed** area (`Spec/`). Every theorem is
stated explicitly in terms of the Aeneas-extracted `OmmxCore` functions and
`Spec.Definitions`, with zero tactics; every proof delegates in one line to
the AI-maintained `Proofs/` library.
-/

namespace OmmxCore.Spec

open Aeneas Aeneas.Std Result

/-! ## Extracted `Bound` operations -/

/-- Extracted `Bound::contains` (at exact zero tolerance) decides `BoundHolds`. -/
theorem bound_contains_correct (b : OmmxCore.bound.Bound ℚ) (v : ℚ) :
    ∃ res, OmmxCore.bound.Bound.contains ratScalar b v exactTol = ok res ∧
      (res = true ↔ BoundHolds b v) :=
  OmmxCore.Proofs.bound_contains_spec b v

/-- Extracted `Bound::add_ref` succeeds on valid rational bounds, preserves
`ValidBound`, and soundly bounds sums. -/
theorem bound_add_ref_sound (b₁ b₂ : OmmxCore.bound.Bound ℚ)
    (hb₁ : ValidBound b₁) (hb₂ : ValidBound b₂) :
    ∃ b', OmmxCore.bound.Bound.add_ref ratScalar b₁ b₂ = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v₁ v₂, BoundHolds b₁ v₁ → BoundHolds b₂ v₂ → BoundHolds b' (v₁ + v₂) :=
  OmmxCore.Proofs.bound_add_ref_sound b₁ b₂ hb₁ hb₂

/-- Extracted `Bound::scale_ref` succeeds on any valid rational bound and scalar,
preserves `ValidBound`, and soundly bounds scaled values. -/
theorem bound_scale_ref_sound (b : OmmxCore.bound.Bound ℚ)
    (hb : ValidBound b) (s : ℚ) :
    ∃ b', OmmxCore.bound.Bound.scale_ref ratScalar b s = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ v, BoundHolds b v → BoundHolds b' (s * v) :=
  OmmxCore.Proofs.bound_scale_ref_sound b hb s

/-! ## Extracted `Linear` evaluation and bound propagation -/

/-- Extracted `Linear::evaluate` agrees exactly with `evalLinear` whenever
`state` provides the assignment `x` for every variable in `f.terms`. -/
theorem linear_evaluate_correct (f : OmmxCore.linear.Linear ℚ)
    (state : collections.OrderedMap OmmxCore.id.VariableID ℚ)
    (x : Assignment)
    (hdom : ∀ p ∈ f.terms.entries, (p.1, x p.1) ∈ state.entries) :
    OmmxCore.linear.Linear.evaluate ratScalar f state = ok (.Ok (evalLinear f x)) :=
  OmmxCore.Proofs.linear_evaluate_spec f state x hdom

/-- Extracted `Linear::evaluate_bound` succeeds on valid rational variable
bounds, produces a `ValidBound`, and soundly bounds `evalLinear f x` for every
assignment within those variable bounds. -/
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

/-- Error-atomicity: whenever extracted `Instance::convert_indicator_to_constraint`
returns an error on a `WellFormed` instance, the returned instance is unchanged. -/
theorem convert_indicator_error_atomic
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {err : OmmxCore.instance.IndicatorConversionError}
    (h : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Err err, inst_after)) :
    inst_after = inst :=
  OmmxCore.Proofs.convert_indicator_error_atomic hwf h

/-- Explicit rejection of unsupported domains: if a `WellFormed` instance has an
active indicator whose body references an unsupported variable kind
(`SemiContinuous`, `SemiInteger`, or `FiniteDomain`),
`convert_indicator_to_constraint` rejects it with `UnsupportedVariableKind` and
leaves the instance unchanged. -/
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

/-- Main soundness theorem: on any `WellFormed` rational instance with
`SupportedDomains`, a successful `Instance::convert_indicator_to_constraint`
preserves optimization sense, every objective value, and the exact feasible set. -/
theorem convert_indicator_sound
    {inst inst_after : OmmxCore.instance.Instance ℚ}
    (hwf : WellFormed inst)
    (hsupp : SupportedDomains inst)
    {indicator_id : OmmxCore.id.IndicatorConstraintID}
    {removed : OmmxCore.indicator.IndicatorConstraint ℚ}
    {new_ids : alloc.vec.Vec OmmxCore.id.ConstraintID}
    (hconv : OmmxCore.instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Ok (removed, new_ids), inst_after)) :
    inst_after.sense = inst.sense ∧
      (∀ x : Assignment, ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
      (∀ x : Assignment, Feasible inst_after x ↔ Feasible inst x) :=
  OmmxCore.Proofs.convert_indicator_sound hwf hsupp hconv

/-! ## Extracted One-Hot reification and promotion -/

/-- View-generic planner soundness: for **any** `PromotionView` implementation
`view` satisfying `ViewConsistent pvInst view inst` (covering both
`ommx_core::Instance` and `ommx`'s `OmmxPromotionView`), extracted
`plan_reify_and_promote_one_hot` at exact zero tolerance produces only honest
`Infeasible` reports, valid derived variable fixes, and feasibility-preserving
one-hot promotion candidates. -/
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
            (∀ q ∈ inst.decision_variables.entries,
              match DomainHolds? q.2 (x q.1) with | some P => P | none => False) →
            OneHotHolds pl.one_hot_constraint x → ConstraintHolds c x)) :=
  OmmxCore.Proofs.plan_reify_one_hot_view_sound pvInst view inst hvc hwf request hplan

/-- Theorem (a) — Observable soundness & completeness: whenever extracted
`Instance::reify_and_promote_one_hot` succeeds on a `WellFormed` rational
instance at exact zero tolerance, it preserves sense, exact `FullFeasible` set,
objective value on feasible assignments, observable `ActiveFeasible` /
`EvalObjective` via `populateState`, and fixes every claimed variable of every
`Determined` request. -/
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

/-- Theorem (c) — Honesty of typed `Infeasible`: on any `WellFormed` rational
instance at exact zero tolerance, both a per-request
`ReifiedPromotion.Infeasible` entry in `report` and an outer
`ReifyBatchError.Infeasible` error imply that the input instance `inst` has no
feasible assignment (`FullFeasible` or `ActiveFeasible`). -/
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

end OmmxCore.Spec
