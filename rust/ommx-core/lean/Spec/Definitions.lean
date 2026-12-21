import Aeneas
import Extracted.Types
import Extracted.Funs
import Mathlib.Algebra.Order.Ring.Rat
import Mathlib.Data.Rat.Floor

/-!
# Human-Reviewed Specification Definitions for `ommx-core`

This file is part of the **Human-Reviewed** area (`Spec/`). It defines the
exact-rational `Scalar` instance, mathematical problem denotation, and
`CoreTransform` predicates directly over the Aeneas-extracted `OmmxCore` types
and functions, with zero tactics and zero imports from `Proofs/` or `OMMXProof`.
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

/-- Domain membership of a rational value for a `DecisionVariable ℚ`.

- `Continuous`: interval membership `BoundHolds dv.bound v`.
- `Integer`: integer (`v.den = 1`) and interval membership.
- `Binary`: `{0, 1}` intersected with `dv.bound` (capturing narrowed `[0, 0]` / `[1, 1]`).
- `SemiContinuous` / `SemiInteger` / `FiniteDomain`: intentionally `none`. -/
def DomainHolds? (dv : OmmxCore.decision_variable.DecisionVariable ℚ) (v : ℚ) :
    Option Prop :=
  match dv.kind with
  | .Continuous => some (BoundHolds dv.bound v)
  | .Integer => some (v.den = 1 ∧ BoundHolds dv.bound v)
  | .Binary => some ((v = 0 ∨ v = 1) ∧ BoundHolds dv.bound v)
  | .SemiContinuous | .SemiInteger | .FiniteDomain => none

/-- Decision-variable kinds given an exact domain semantics above. -/
def SupportedKind : OmmxCore.decision_variable.Kind → Prop
  | .Continuous | .Integer | .Binary => True
  | .SemiContinuous | .SemiInteger | .FiniteDomain => False

/-- Every decision variable in `inst` has a supported domain kind. -/
def SupportedDomains (inst : OmmxCore.instance.Instance ℚ) : Prop :=
  ∀ p ∈ inst.decision_variables.entries, SupportedKind p.2.kind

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

/-- Whether a trigger value is active at `y`. -/
def TriggerActive (t : OmmxCore.indicator.IndicatorTriggerValue) (y : ℚ) : Prop :=
  match t with
  | .Zero => y = 0
  | .One => y = 1

/-- Exact satisfaction of an indicator constraint (`y = trigger → f(x) <eq> 0`). -/
def IndicatorHolds (ic : OmmxCore.indicator.IndicatorConstraint ℚ)
    (x : Assignment) : Prop :=
  TriggerActive ic.trigger_value (x ic.indicator_variable) →
    EqualityHolds ic.equality (evalLinear ic.function x)

/-- Exact satisfaction of a structural one-hot constraint: some member equals
`1` and every other member equals `0`. -/
def OneHotHolds (oh : OmmxCore.one_hot.OneHotConstraint) (x : Assignment) : Prop :=
  ∃ u ∈ oh.variables.entries, x u = 1 ∧ ∀ v ∈ oh.variables.entries, v ≠ u → x v = 0

/-- Exact satisfaction of a structural SOS1 constraint: at most one member is
non-zero. -/
def Sos1Holds (sos : OmmxCore.sos1.Sos1Constraint) (x : Assignment) : Prop :=
  ∀ u ∈ sos.variables.entries, ∀ v ∈ sos.variables.entries,
    x u ≠ 0 → x v ≠ 0 → u = v

/-- Exact evaluation of a depth-1 dependent-variable reconstruction expression. -/
def evalDep (d : OmmxCore.sos1.DependencyExpr) (x : Assignment) : ℚ :=
  match d with
  | .NonzeroIndicator m => if x m = 0 then 0 else 1

/-- Reconstruct a full variable assignment from a solver assignment `raw` by
overlaying `inst.fixed_values`, then evaluating bipartite depth-1
`inst.dependencies`. -/
def populateState (inst : OmmxCore.instance.Instance ℚ) (raw : Assignment) : Assignment :=
  let fixed := fun v =>
    match OmmxCore.Spec.BTreeModel.mapLookup v inst.fixed_values.entries with
    | some c => c
    | none => raw v
  fun v =>
    match OmmxCore.Spec.BTreeModel.mapLookup v inst.dependencies.entries with
    | some dep => evalDep dep fixed
    | none => fixed v

/-- Exact full-space feasibility of an assignment `x` for an extracted `Instance ℚ`:
declared domains, `fixed_values`, `dependencies`, and all active regular,
indicator, one-hot, and SOS1 constraints. -/
def FullFeasible (inst : OmmxCore.instance.Instance ℚ) (x : Assignment) : Prop :=
  (∀ p ∈ inst.decision_variables.entries,
    match DomainHolds? p.2 (x p.1) with
    | some P => P
    | none => False) ∧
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

/-- Every feasible target state decodes to a feasible source state. -/
def IsReduction {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {y}, FullFeasible t y → ∃ x ∈ tr.decode y, FullFeasible s x

/-- Every feasible source state encodes to a feasible target state. -/
def IsRelaxation {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {x}, FullFeasible s x → ∃ y ∈ tr.encode x, FullFeasible t y

/-- Optimization sense is preserved. -/
def SensePreserving {s t : OmmxCore.instance.Instance ℚ} (_ : CoreTransform s t) : Prop :=
  s.sense = t.sense

/-- Encoding preserves optimization sense and objective value on every feasible source state. -/
def SourceObjectivePreserving {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  tr.SensePreserving ∧
  ∀ {x}, FullFeasible s x →
    Option.map (ObjectiveValue t) (tr.encode x) = some (ObjectiveValue s x)

/-- Decoding preserves optimization sense and objective value on every feasible target state. -/
def TargetObjectivePreserving {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  tr.SensePreserving ∧
  ∀ {y}, FullFeasible t y →
    Option.map (ObjectiveValue s) (tr.decode y) = some (ObjectiveValue t y)

/-- Encode-then-decode recovers every feasible source state. -/
def SourceRoundTrip {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {x}, FullFeasible s x → tr.encode x >>= tr.decode = some x

/-- Decode-then-encode recovers every feasible target state. -/
def TargetRoundTrip {s t : OmmxCore.instance.Instance ℚ} (tr : CoreTransform s t) : Prop :=
  ∀ {y}, FullFeasible t y → tr.decode y >>= tr.encode = some y

end CoreTransform

/-- Consistency of an arbitrary read-only `PromotionView` implementation with
an exact `Instance ℚ` (allowing non-linear rows outside `inst.constraints` so
the `ommx` host adapter is directly covered). -/
def ViewConsistent {V : Type} (pvInst : OmmxCore.promotion.PromotionView V ℚ)
    (view : V) (inst : OmmxCore.instance.Instance ℚ) : Prop :=
  (∀ v, pvInst.decision_variable view v =
    ok (OmmxCore.Spec.BTreeModel.mapLookup v inst.decision_variables.entries)) ∧
  (∀ v, pvInst.fixed_value view v =
    ok (OmmxCore.Spec.BTreeModel.mapLookup v inst.fixed_values.entries)) ∧
  (∀ v, pvInst.is_dependent view v =
    ok (OmmxCore.Spec.BTreeModel.mapLookup v inst.dependencies.entries).isSome) ∧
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

/-- Structural invariant of an extracted `Linear ℚ`: every stored coefficient is
non-zero (key ordering is intrinsic to `OrderedMap`). -/
def WellFormedLinear (f : OmmxCore.linear.Linear ℚ) : Prop :=
  ∀ p ∈ f.terms.entries, p.2 ≠ 0

/-- Host invariants of an extracted `Instance ℚ`: non-zero linear terms, valid
variable bounds, non-empty one-hot/SOS1 constraints, and acceptance by the
extracted Rust constructor `Instance::from_full_parts`. -/
def WellFormed (inst : OmmxCore.instance.Instance ℚ) : Prop :=
  WellFormedLinear inst.objective ∧
  (∀ p ∈ inst.decision_variables.entries, ValidBound p.2.bound) ∧
  (∀ p ∈ inst.constraints.entries, WellFormedLinear p.2.function) ∧
  (∀ p ∈ inst.indicator_constraints.entries, WellFormedLinear p.2.function) ∧
  (∀ p ∈ inst.one_hot_constraints.entries, p.2.variables.entries ≠ []) ∧
  (∀ p ∈ inst.sos1_constraints.entries, p.2.variables.entries ≠ []) ∧
  ∃ reserved,
    OmmxCore.instance.Instance.from_full_parts ratScalar
      inst.sense inst.objective inst.decision_variables inst.fixed_values
      inst.dependencies inst.constraints inst.indicator_constraints
      inst.one_hot_constraints inst.sos1_constraints reserved =
    ok (.Ok inst)

end OmmxCore.Spec
