import Aeneas
import Extracted.Types
import Extracted.Funs
import Mathlib.Algebra.Order.Ring.Rat
import Mathlib.Data.Rat.Floor

/-!
# Human-Reviewed Specification Definitions for `ommx-core`

Exact-rational `Scalar` instance, problem denotation, and `CoreTransform`
predicates over the Aeneas-extracted `OmmxCore` types and functions, with zero
tactics and zero imports from `Proofs/` or `OMMXProof`.
-/

namespace OmmxCore.Spec

open Aeneas Aeneas.Std Result

/-- Exact-rational `Clone` dictionary over `ℚ`. -/
def ratClone : core.clone.Clone ℚ where
  clone q := ok q

/-- Exact-rational `Scalar` dictionary over `ℚ` (all rationals are finite). -/
def ratScalar : OmmxCore.scalar.Scalar ℚ where
  corecloneCloneInst := ratClone
  zero := ok 0
  one := ok 1
  is_zero a := ok (decide (a = 0))
  is_finite _ := ok true
  neg_ref a := ok (-a)
  abs_ref a := ok |a|
  add_ref a b := ok (a + b)
  sub_ref a b := ok (a - b)
  mul_ref a b := ok (a * b)
  eq_ref a b := ok (decide (a = b))
  le_ref a b := ok (decide (a ≤ b))
  lt_ref a b := ok (decide (a < b))
  div_outward_upper a b floor_to_int :=
    ok (if 0 < b then
          some (if floor_to_int then ((⌊a / b⌋ : ℤ) : ℚ) else a / b)
        else none)
  floor_ref a := ok (some ((⌊a⌋ : ℤ) : ℚ))
  product_le a b rhs := ok (decide (a * b ≤ rhs))

/-- Exact zero tolerance (`eps = 0`) for exact-rational semantics. -/
def exactTol : OmmxCore.tolerance.Tolerance ℚ :=
  { eps := 0 }

/-- Total exact-rational variable assignment indexed by `VariableID`. -/
abbrev Assignment := OmmxCore.id.VariableID → ℚ

/-- Exact membership of a rational value in an extracted `Bound ℚ`. -/
def BoundHolds (b : OmmxCore.bound.Bound ℚ) (v : ℚ) : Prop :=
  (match b.lower with | none => True | some l => l ≤ v) ∧
  (match b.upper with | none => True | some u => v ≤ u)

/-- Nonemptiness invariant of an extracted `Bound ℚ` (`lower ≤ upper` when both finite). -/
def ValidBound (b : OmmxCore.bound.Bound ℚ) : Prop :=
  match b.lower, b.upper with
  | some l, some u => l ≤ u
  | _, _ => True

/-- Domain membership for a `DecisionVariable ℚ`.
- `Continuous`: interval membership `BoundHolds dv.bound v`.
- `Integer`: `v.den = 1 ∧ BoundHolds dv.bound v`.
- `Binary`: `{0, 1}` intersected with `dv.bound` (capturing narrowed `[0, 0]` / `[1, 1]`).
- `SemiContinuous`: `{0} ∪ dv.bound`.
- `SemiInteger`: `{0} ∪ (ℤ ∩ dv.bound)`.
- `FiniteDomain`: convex-hull over-approximation `BoundHolds dv.bound v` (sound for
  feasibility relaxation and infeasibility honesty since `ommx-core` does not store
  the host finite value set). -/
def DomainHolds (dv : OmmxCore.decision_variable.DecisionVariable ℚ) (v : ℚ) : Prop :=
  match dv.kind with
  | .Continuous | .FiniteDomain => BoundHolds dv.bound v
  | .Integer => v.den = 1 ∧ BoundHolds dv.bound v
  | .Binary => (v = 0 ∨ v = 1) ∧ BoundHolds dv.bound v
  | .SemiContinuous => v = 0 ∨ BoundHolds dv.bound v
  | .SemiInteger => v = 0 ∨ (v.den = 1 ∧ BoundHolds dv.bound v)

/-- Decision-variable kinds supported by indicator Big-M lowering and SOS1 members. -/
def SupportedKind : OmmxCore.decision_variable.Kind → Prop
  | .Continuous | .Integer | .Binary => True
  | .SemiContinuous | .SemiInteger | .FiniteDomain => False

/-- Exact rational evaluation of an extracted `Linear ℚ` under `x`. -/
def evalLinear (f : OmmxCore.linear.Linear ℚ) (x : Assignment) : ℚ :=
  (f.terms.entries.map (fun p => p.2 * x p.1)).sum + f.constant

/-- Exact satisfaction of a normalized comparison relation. -/
def EqualityHolds (eq : OmmxCore.constraint.Equality) (v : ℚ) : Prop :=
  match eq with
  | .EqualToZero => v = 0
  | .LessThanOrEqualToZero => v ≤ 0

/-- Exact satisfaction of a regular affine constraint under `x`. -/
def ConstraintHolds (c : OmmxCore.constraint.Constraint ℚ) (x : Assignment) : Prop :=
  EqualityHolds c.equality (evalLinear c.function x)

/-- Whether an indicator trigger value is active at `y`. -/
def TriggerActive (t : OmmxCore.indicator.IndicatorTriggerValue) (y : ℚ) : Prop :=
  match t with
  | .Zero => y = 0
  | .One => y = 1

/-- Exact satisfaction of an indicator constraint (`y = trigger → f(x) <eq> 0`). -/
def IndicatorHolds (ic : OmmxCore.indicator.IndicatorConstraint ℚ)
    (x : Assignment) : Prop :=
  TriggerActive ic.trigger_value (x ic.indicator_variable) →
    EqualityHolds ic.equality (evalLinear ic.function x)

/-- Exact satisfaction of a structural one-hot constraint (one member `1`, all others `0`). -/
def OneHotHolds (oh : OmmxCore.one_hot.OneHotConstraint) (x : Assignment) : Prop :=
  ∃ u ∈ oh.variables.entries, x u = 1 ∧ ∀ v ∈ oh.variables.entries, v ≠ u → x v = 0

/-- Exact satisfaction of a structural SOS1 constraint (at most one member non-zero). -/
def Sos1Holds (sos : OmmxCore.sos1.Sos1Constraint) (x : Assignment) : Prop :=
  ∀ u ∈ sos.variables.entries, ∀ v ∈ sos.variables.entries,
    x u ≠ 0 → x v ≠ 0 → u = v

/-- Exact evaluation of a depth-1 dependent-variable reconstruction expression. -/
def evalDep (d : OmmxCore.sos1.DependencyExpr) (x : Assignment) : ℚ :=
  match d with
  | .NonzeroIndicator m => if x m = 0 then 0 else 1

/-- Reconstruct a full variable assignment from a solver assignment `raw` by
overlaying `inst.fixed_values`, then evaluating bipartite depth-1 `inst.dependencies`. -/
def populateState (inst : OmmxCore.instance.Instance ℚ) (raw : Assignment) : Assignment :=
  let fixed := fun v =>
    match OmmxCore.Spec.BTreeModel.mapLookup v inst.fixed_values.entries with
    | some c => c
    | none => raw v
  fun v =>
    match OmmxCore.Spec.BTreeModel.mapLookup v inst.dependencies.entries with
    | some dep => evalDep dep fixed
    | none => fixed v

/-- Exact full-space feasibility of `x` for an extracted `Instance ℚ`: domains,
`fixed_values`, `dependencies`, and all active regular/indicator/one-hot/SOS1 rows. -/
def FullFeasible (inst : OmmxCore.instance.Instance ℚ) (x : Assignment) : Prop :=
  (∀ p ∈ inst.decision_variables.entries, DomainHolds p.2 (x p.1)) ∧
  (∀ p ∈ inst.fixed_values.entries, x p.1 = p.2) ∧
  (∀ p ∈ inst.dependencies.entries, x p.1 = evalDep p.2 x) ∧
  (∀ p ∈ inst.constraints.entries, ConstraintHolds p.2 x) ∧
  (∀ p ∈ inst.indicator_constraints.entries, IndicatorHolds p.2 x) ∧
  (∀ p ∈ inst.one_hot_constraints.entries, OneHotHolds p.2 x) ∧
  (∀ p ∈ inst.sos1_constraints.entries, Sos1Holds p.2 x)

/-- Alias for `FullFeasible` retained for Milestone 1 theorem readability. -/
abbrev Feasible := FullFeasible

/-- Exact objective value of an extracted `Instance ℚ` under `x`. -/
def ObjectiveValue (inst : OmmxCore.instance.Instance ℚ) (x : Assignment) : ℚ :=
  evalLinear inst.objective x

/-- Observable feasibility of a solver assignment `raw` after `populateState`. -/
def ActiveFeasible (inst : OmmxCore.instance.Instance ℚ) (raw : Assignment) : Prop :=
  FullFeasible inst (populateState inst raw)

/-- Observable objective value of a solver assignment `raw` after `populateState`. -/
def EvalObjective (inst : OmmxCore.instance.Instance ℚ) (raw : Assignment) : ℚ :=
  ObjectiveValue inst (populateState inst raw)

/-- Partial bidirectional state-map transformation between two extracted
`Instance ℚ` values, mirroring `OMMXProof.Instance.Transform`. -/
structure CoreTransform (source target : OmmxCore.instance.Instance ℚ) where
  encode : Assignment → Option Assignment
  decode : Assignment → Option Assignment

namespace CoreTransform

def IsReduction {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {y}, FullFeasible t y → ∃ x ∈ tr.decode y, FullFeasible s x

def IsRelaxation {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {x}, FullFeasible s x → ∃ y ∈ tr.encode x, FullFeasible t y

def SensePreserving {s t : OmmxCore.instance.Instance ℚ} (_ : CoreTransform s t) : Prop :=
  s.sense = t.sense

def SourceObjectivePreserving {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  tr.SensePreserving ∧
  ∀ {x}, FullFeasible s x →
    Option.map (ObjectiveValue t) (tr.encode x) = some (ObjectiveValue s x)

def TargetObjectivePreserving {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  tr.SensePreserving ∧
  ∀ {y}, FullFeasible t y →
    Option.map (ObjectiveValue s) (tr.decode y) = some (ObjectiveValue t y)

def SourceRoundTrip {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {x}, FullFeasible s x → tr.encode x >>= tr.decode = some x

def TargetRoundTrip {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {y}, FullFeasible t y → tr.decode y >>= tr.encode = some y

end CoreTransform

/-- Consistency of an arbitrary read-only `PromotionView` with an exact
`Instance ℚ` (allowing non-linear rows outside `inst.constraints`). -/
def ViewConsistent {V : Type} (pvInst : OmmxCore.promotion.PromotionView V ℚ)
    (view : V) (inst : OmmxCore.instance.Instance ℚ) : Prop :=
  (∀ v, pvInst.decision_variable view v =
    ok (OmmxCore.Spec.BTreeModel.mapLookup v inst.decision_variables.entries)) ∧
  (∀ v, pvInst.fixed_value view v =
    ok (OmmxCore.Spec.BTreeModel.mapLookup v inst.fixed_values.entries)) ∧
  ((∀ v, ∃ b, pvInst.is_dependent view v = ok b) ∧
   (∀ v, (OmmxCore.Spec.BTreeModel.mapLookup v inst.dependencies.entries).isSome = true →
     pvInst.is_dependent view v = ok true)) ∧
  (∀ cid, match OmmxCore.Spec.BTreeModel.mapLookup cid inst.constraints.entries with
    | some c => pvInst.regular_row view cid = ok (.Linear c)
    | none =>
      pvInst.regular_row view cid = ok .Missing ∨
        ∃ eq, pvInst.regular_row view cid = ok (.NonLinear eq)) ∧
  (∀ s card u l,
    pvInst.selector_used_outside view s card u l = ok false →
    (∀ p ∈ inst.objective.terms.entries, p.1 ≠ s) ∧
    (∀ p ∈ inst.constraints.entries,
      p.1 ≠ card → u ≠ some p.1 → l ≠ some p.1 →
      ∀ q ∈ p.2.function.terms.entries, q.1 ≠ s) ∧
    (∀ p ∈ inst.indicator_constraints.entries,
      p.2.indicator_variable ≠ s ∧ ∀ q ∈ p.2.function.terms.entries, q.1 ≠ s) ∧
    (∀ p ∈ inst.one_hot_constraints.entries, s ∉ p.2.variables.entries) ∧
    (∀ p ∈ inst.sos1_constraints.entries, s ∉ p.2.variables.entries)) ∧
  pvInst.next_constraint_id view = ok inst.next_constraint_id

/-- Structural invariant of an extracted `Linear ℚ`: every stored coefficient is non-zero. -/
def WellFormedLinear (f : OmmxCore.linear.Linear ℚ) : Prop :=
  ∀ p ∈ f.terms.entries, p.2 ≠ 0

/-- Host invariants of an extracted `Instance ℚ`: non-zero linear terms, valid
variable bounds, non-empty one-hot/SOS1 rows, acceptance by `Instance::from_full_parts`,
and domain-consistent pre-existing fixed values. -/
def WellFormed (inst : OmmxCore.instance.Instance ℚ) : Prop :=
  WellFormedLinear inst.objective ∧
  (∀ p ∈ inst.decision_variables.entries, ValidBound p.2.bound) ∧
  (∀ p ∈ inst.constraints.entries, WellFormedLinear p.2.function) ∧
  (∀ p ∈ inst.indicator_constraints.entries, WellFormedLinear p.2.function) ∧
  (∀ p ∈ inst.one_hot_constraints.entries, p.2.variables.entries ≠ []) ∧
  (∀ p ∈ inst.sos1_constraints.entries, p.2.variables.entries ≠ []) ∧
  (∃ reserved,
    OmmxCore.instance.Instance.from_full_parts ratScalar
      inst.sense inst.objective inst.decision_variables inst.fixed_values
      inst.dependencies inst.constraints inst.indicator_constraints
      inst.one_hot_constraints inst.sos1_constraints reserved =
    ok (.Ok inst)) ∧
  (∀ p ∈ inst.fixed_values.entries, ∀ dv,
    (p.1, dv) ∈ inst.decision_variables.entries → DomainHolds dv p.2)

/-- Abstract host commit-and-propagation contract for production One-Hot
reification (`ommx::Instance::{commit_core_one_hot_promotions, apply_derived_fixes}`):
when the planner's `derived_fixes` hold on every `HostFeasible` point and every
planned promotion matches its source row on `inst`, successful host execution
preserves observable feasibility/objective, and an outer host propagation
infeasibility certifies `∀ x, ¬ HostFeasible x`. -/
structure HostOneHotExecSpec
    (inst : OmmxCore.instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (HostObjective : Assignment → ℚ)
    (plan : OmmxCore.promotion.OneHotReificationPlan ℚ)
    (HostFeasible' : Assignment → Prop)
    (HostObjective' : Assignment → ℚ)
    (HostPopulate : Assignment → Assignment)
    (hostOuterInfeasible : Prop) : Prop where
  commit_propagate_ok :
    (∀ p ∈ plan.derived_fixes.entries, ∀ x, HostFeasible x → x p.1 = p.2) →
    (∀ pl ∈ plan.promotions.val,
      ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
        (∀ x, HostFeasible x → OneHotHolds pl.one_hot_constraint x) ∧
        (∀ x, (∀ q ∈ inst.decision_variables.entries, DomainHolds q.2 (x q.1)) →
          OneHotHolds pl.one_hot_constraint x → ConstraintHolds c x)) →
    (∀ x, HostFeasible' x ↔ HostFeasible x) ∧
    (∀ x, HostFeasible x → HostObjective' x = HostObjective x) ∧
    (∀ raw, HostFeasible' (HostPopulate raw) →
      HostFeasible (HostPopulate raw) ∧
      HostObjective (HostPopulate raw) = HostObjective' (HostPopulate raw)) ∧
    (∀ x, HostFeasible x → HostFeasible' (HostPopulate x) ∧ HostPopulate x = x)
  propagate_infeasible_honest :
    (∀ p ∈ plan.derived_fixes.entries, ∀ x, HostFeasible x → x p.1 = p.2) →
    hostOuterInfeasible → ∀ x, ¬ HostFeasible x

/-- Abstract host commit-and-propagation contract for production SOS1 Big-M
reification (`ommx::Instance::{commit_core_sos1_promotions, apply_derived_fixes}`). -/
structure HostSos1ExecSpec
    (inst : OmmxCore.instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (HostObjective : Assignment → ℚ)
    (plan : OmmxCore.sos1_promotion.Sos1ReificationPlan ℚ)
    (HostFeasible' : Assignment → Prop)
    (HostObjective' : Assignment → ℚ)
    (HostPopulate : Assignment → Assignment)
    (hostOuterInfeasible : Prop) : Prop where
  commit_propagate_ok :
    (∀ p ∈ plan.derived_fixes.entries, ∀ x, HostFeasible x → x p.1 = p.2) →
    (∀ p ∈ plan.tightened_bounds.entries, ∀ x, HostFeasible x → BoundHolds p.2 (x p.1)) →
    (∀ pl ∈ plan.promotions.val,
      (∀ x, HostFeasible x → Sos1Holds pl.sos1_constraint x) ∧
      (∀ y, (∀ q ∈ inst.decision_variables.entries, DomainHolds q.2 (y q.1)) →
        (∀ q ∈ pl.tightened_bounds.entries, BoundHolds q.2 (y q.1)) →
        (∀ q ∈ pl.fresh_selectors.entries, y q.2 = if y q.1 = 0 then 0 else 1) →
        Sos1Holds pl.sos1_constraint y →
        ∀ cid ∈ pl.relaxed_constraint_ids.entries, ∀ c,
          (cid, c) ∈ inst.constraints.entries → ConstraintHolds c y)) →
    (∀ y, HostFeasible' y → HostFeasible y ∧ HostObjective y = HostObjective' y) ∧
    (∀ raw, HostFeasible' (HostPopulate raw) →
      HostFeasible (HostPopulate raw) ∧
      HostObjective (HostPopulate raw) = HostObjective' (HostPopulate raw)) ∧
    (∀ x, HostFeasible x →
      HostFeasible' (HostPopulate x) ∧ HostObjective' (HostPopulate x) = HostObjective x)
  propagate_infeasible_honest :
    (∀ p ∈ plan.derived_fixes.entries, ∀ x, HostFeasible x → x p.1 = p.2) →
    hostOuterInfeasible → ∀ x, ¬ HostFeasible x

end OmmxCore.Spec
