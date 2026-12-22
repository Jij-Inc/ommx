import Aeneas
import Extracted.Types
import Extracted.Funs
import Mathlib.Algebra.Order.Ring.Rat
import Mathlib.Data.Rat.Floor

/-!
# Human-Reviewed Specification Definitions for `ommx-core`

Exact-rational `Scalar` instance and native-promotion predicates over the Aeneas-extracted `OmmxCore` types and functions, with zero
tactics and zero imports from `Proofs/` or `OMMXProof`.
-/

namespace OmmxCore.Spec

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec.BTreeModel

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
  pvInst.next_constraint_id view = ok inst.next_constraint_id ∧
  (∀ v interval,
    match OmmxCore.Spec.BTreeModel.mapLookup v inst.decision_variables.entries with
    | none => pvInst.clip_variable_bound view v interval = ok none
    | some dv =>
      match dv.kind with
      | .FiniteDomain =>
        ∃ oc, pvInst.clip_variable_bound view v interval = ok oc ∧
          ∀ b, oc = some b →
            ValidBound b ∧
            ∀ val, BoundHolds b val → BoundHolds dv.bound val ∧ BoundHolds interval val
      | _ =>
        pvInst.clip_variable_bound view v interval =
          OmmxCore.decision_variable.DecisionVariable.clip_bound_exact ratScalar dv interval)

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


/-- Member kinds supported by native SOS1 promotion. -/
def Sos1MemberKind : decision_variable.Kind → Prop
  | .SemiContinuous | .SemiInteger => False
  | .Continuous | .Integer | .Binary | .FiniteDomain => True


/-- Tightened bound when present, otherwise the variable's original bound. -/
def effBound (tightened : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (v : id.VariableID) (fallback : bound.Bound ℚ) : bound.Bound ℚ :=
  match mapLookup v tightened.entries with
  | some b => b
  | none => fallback


/-- Candidate semantics: member validity, selector isolation, implied bounds,
and source-row reconstruction under canonical selector values. -/
def Sos1CandidateSound (inst : instance.Instance ℚ) (HostFeasible : Assignment → Prop)
    (cardinality : id.ConstraintID) (cand : sos1_promotion.Sos1Candidate ℚ) : Prop :=
  cand.sos1_constraint.variables.entries ≠ [] ∧
  cardinality ∈ cand.relaxed_constraint_ids.entries ∧
  (∃ c_card, (cardinality, c_card) ∈ inst.constraints.entries ∧
    (∀ m ∈ cand.sos1_constraint.variables.entries,
      match mapLookup m cand.fresh_selectors.entries with
      | some s => s ∈ c_card.function.terms.entries.map Prod.fst
      | none => m ∈ c_card.function.terms.entries.map Prod.fst)) ∧
  (∀ m ∈ cand.sos1_constraint.variables.entries,
    ∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧
      Sos1MemberKind dv.kind ∧
      mapLookup m inst.fixed_values.entries = none ∧
      mapLookup m inst.dependencies.entries = none ∧
      (mapLookup m cand.fresh_selectors.entries = none → dv.kind = .Binary) ∧
      (∀ s, mapLookup m cand.fresh_selectors.entries = some s → dv.kind ≠ .Binary)) ∧
  (∀ p ∈ cand.fresh_selectors.entries,
    p.1 ∈ cand.sos1_constraint.variables.entries ∧
    p.2 ∉ cand.sos1_constraint.variables.entries ∧
    (∀ q ∈ cand.fresh_selectors.entries, q.2 = p.2 → q.1 = p.1) ∧
    (∃ dv_m, (p.1, dv_m) ∈ inst.decision_variables.entries ∧ dv_m.kind ≠ .Binary ∧ Sos1MemberKind dv_m.kind ∧
      ∃ dv_s, (p.2, dv_s) ∈ inst.decision_variables.entries ∧ dv_s.kind = .Binary ∧
        (∀ v, BoundHolds (effBound cand.tightened_bounds p.1 dv_m.bound) v →
          BoundHolds (effBound cand.tightened_bounds p.2 dv_s.bound) (if v = 0 then 0 else 1))) ∧
    mapLookup p.2 inst.fixed_values.entries = none ∧
    mapLookup p.2 inst.dependencies.entries = none ∧
    (∀ q ∈ inst.objective.terms.entries, q.1 ≠ p.2) ∧
    (∀ q ∈ inst.constraints.entries, q.1 ∉ cand.relaxed_constraint_ids.entries →
      ∀ r ∈ q.2.function.terms.entries, r.1 ≠ p.2) ∧
    (∀ q ∈ inst.indicator_constraints.entries,
      q.2.indicator_variable ≠ p.2 ∧ ∀ r ∈ q.2.function.terms.entries, r.1 ≠ p.2) ∧
    (∀ q ∈ inst.one_hot_constraints.entries, p.2 ∉ q.2.variables.entries) ∧
    (∀ q ∈ inst.sos1_constraints.entries, p.2 ∉ q.2.variables.entries)) ∧
  (∀ p ∈ cand.tightened_bounds.entries,
    ValidBound p.2 ∧
    ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧
      (Sos1MemberKind dv.kind → ∀ v, BoundHolds p.2 v → BoundHolds dv.bound v) ∧
      (∀ x, HostFeasible x → BoundHolds p.2 (x p.1)) ∧
      (Sos1MemberKind dv.kind ∧ (dv.kind = .Binary → ∃ m, (m, p.1) ∈ cand.fresh_selectors.entries))) ∧
  (∀ x, HostFeasible x → Sos1Holds cand.sos1_constraint x) ∧
  (∀ y,
    (∀ p ∈ inst.decision_variables.entries,
      DomainHolds p.2 (y p.1)) →
    (∀ p ∈ cand.tightened_bounds.entries, BoundHolds p.2 (y p.1)) →
    (∀ p ∈ cand.fresh_selectors.entries, y p.2 = if y p.1 = 0 then 0 else 1) →
    Sos1Holds cand.sos1_constraint y →
    ∀ cid ∈ cand.relaxed_constraint_ids.entries, ∀ c, (cid, c) ∈ inst.constraints.entries →
      ConstraintHolds c y)


end OmmxCore.Spec
