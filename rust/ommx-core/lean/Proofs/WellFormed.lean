import Spec.Definitions
import Proofs.ScalarRat
import Proofs.OrderedMap
import Proofs.Bound
import Proofs.Linear
import Proofs.IndicatorBigM
import Proofs.OneHotPlan
import Proofs.OneHotReification
import Proofs.Sos1Plan
import Proofs.Sos1Reification

/-!
# `WellFormed` Preservation Across Conversions and Reifications

Proves that `WellFormed` is preserved by:
- `Instance::convert_indicator_to_constraint` (`convert_indicator_preserves_wellFormed`)
- `Instance::reify_and_promote_one_hot` (`reify_promote_one_hot_preserves_wellFormed`)
- `Instance::reify_and_promote_sos1_big_m` (`reify_promote_sos1_preserves_wellFormed`)

This resolves audit finding (L6) so sequential transformations chain directly.
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result
open OmmxCore.Spec
open OmmxCore.Spec.BTreeModel

/-! ## Section 1: Characterization of `Instance::from_full_parts` via `HostInvariants` -/

/-- Structural invariants verified by `Instance::from_full_parts`, unpacked into
a clean record for preservation proofs. -/
structure HostInvariants (inst : instance.Instance ℚ) : Prop where
  obj_vars : ∀ p ∈ inst.objective.terms.entries,
    ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries
  fv_vars : ∀ p ∈ inst.fixed_values.entries,
    ∃ dv, (p.1, dv) ∈ inst.decision_variables.entries
  deps_wf : ∀ p ∈ inst.dependencies.entries,
    (∃ dv, (p.1, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
    (∀ v, (p.1, v) ∉ inst.fixed_values.entries) ∧
    (match p.2 with
      | .NonzeroIndicator m =>
        ∃ dv, (m, dv) ∈ inst.decision_variables.entries ∧ dv.kind ≠ .Binary)
  cons_vars : ∀ p ∈ inst.constraints.entries, ∀ t ∈ p.2.function.terms.entries,
    ∃ dv, (t.1, dv) ∈ inst.decision_variables.entries
  ind_vars : ∀ p ∈ inst.indicator_constraints.entries,
    (∃ dv, (p.2.indicator_variable, dv) ∈ inst.decision_variables.entries ∧
      dv.kind = .Binary) ∧
    (∀ t ∈ p.2.function.terms.entries,
      ∃ dv, (t.1, dv) ∈ inst.decision_variables.entries)
  oh_vars : ∀ p ∈ inst.one_hot_constraints.entries, ∀ v ∈ p.2.variables.entries,
    ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary
  sos1_vars : ∀ p ∈ inst.sos1_constraints.entries, ∀ v ∈ p.2.variables.entries,
    ∃ dv, (v, dv) ∈ inst.decision_variables.entries
  obj_unfixed : ∀ p ∈ inst.objective.terms.entries, ∀ v, (p.1, v) ∉ inst.fixed_values.entries
  cons_unfixed : ∀ p ∈ inst.constraints.entries, ∀ t ∈ p.2.function.terms.entries,
    ∀ v, (t.1, v) ∉ inst.fixed_values.entries
  ind_unfixed : ∀ p ∈ inst.indicator_constraints.entries,
    (∀ v, (p.2.indicator_variable, v) ∉ inst.fixed_values.entries) ∧
    (∀ t ∈ p.2.function.terms.entries, ∀ v, (t.1, v) ∉ inst.fixed_values.entries)
  oh_unfixed : ∀ p ∈ inst.one_hot_constraints.entries, ∀ u ∈ p.2.variables.entries,
    ∀ v, (u, v) ∉ inst.fixed_values.entries
  sos1_unfixed : ∀ p ∈ inst.sos1_constraints.entries, ∀ u ∈ p.2.variables.entries,
    ∀ v, (u, v) ∉ inst.fixed_values.entries
  obj_nodep : ∀ p ∈ inst.objective.terms.entries, ∀ d, (p.1, d) ∉ inst.dependencies.entries
  cons_nodep : ∀ p ∈ inst.constraints.entries, ∀ t ∈ p.2.function.terms.entries,
    ∀ d, (t.1, d) ∉ inst.dependencies.entries
  ind_nodep : ∀ p ∈ inst.indicator_constraints.entries,
    (∀ d, (p.2.indicator_variable, d) ∉ inst.dependencies.entries) ∧
    (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ inst.dependencies.entries)
  oh_nodep : ∀ p ∈ inst.one_hot_constraints.entries, ∀ u ∈ p.2.variables.entries,
    ∀ d, (u, d) ∉ inst.dependencies.entries
  sos1_nodep : ∀ p ∈ inst.sos1_constraints.entries, ∀ u ∈ p.2.variables.entries,
    ∀ d, (u, d) ∉ inst.dependencies.entries
  disj_ind_cons : ∀ p ∈ inst.indicator_constraints.entries,
    ∀ c, (p.1, c) ∉ inst.constraints.entries
  disj_oh_cons : ∀ p ∈ inst.one_hot_constraints.entries,
    ∀ c, (p.1, c) ∉ inst.constraints.entries
  disj_oh_ind : ∀ p ∈ inst.one_hot_constraints.entries,
    ∀ ic, (p.1, ic) ∉ inst.indicator_constraints.entries
  disj_sos1_cons : ∀ p ∈ inst.sos1_constraints.entries,
    ∀ c, (p.1, c) ∉ inst.constraints.entries
  disj_sos1_ind : ∀ p ∈ inst.sos1_constraints.entries,
    ∀ ic, (p.1, ic) ∉ inst.indicator_constraints.entries
  disj_sos1_oh : ∀ p ∈ inst.sos1_constraints.entries,
    ∀ oh, (p.1, oh) ∉ inst.one_hot_constraints.entries
  next_id_bound : ∀ next, inst.next_constraint_id = some next →
    (∀ p ∈ inst.constraints.entries, p.1.val < next.val) ∧
    (∀ p ∈ inst.indicator_constraints.entries, p.1.val < next.val) ∧
    (∀ p ∈ inst.one_hot_constraints.entries, p.1.val < next.val) ∧
    (∀ p ∈ inst.sos1_constraints.entries, p.1.val < next.val)

private theorem try_branch_ok {T E : Type} (v : T) :
    core.result.Result.Insts.CoreOpsTry.branch (E := E) (core.result.Result.Ok v) =
      ok (core.ops.control_flow.ControlFlow.Continue v) := rfl

private theorem try_branch_err {T E : Type} (e : E) :
    core.result.Result.Insts.CoreOpsTry.branch (T := T) (core.result.Result.Err e) =
      ok (core.ops.control_flow.ControlFlow.Break (core.result.Result.Err e)) := rfl

private theorem from_residual_same {T E : Type} (e : E) :
    core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual T
      (core.convert.FromSame E) (core.result.Result.Err e) =
      ok (core.result.Result.Err e) := by
  unfold core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual
    core.convert.FromSame
  simp

private theorem kind_eq_binary_bool (k : decision_variable.Kind) :
    decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq k .Binary =
      ok (match k with | .Binary => true | _ => false) := by
  cases k <;> simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
    decision_variable.Kind.read_discriminant]

private theorem kind_ne_binary_bool (k : decision_variable.Kind) :
    core.cmp.PartialEq.ne.trait_default decision_variable.Kind.Insts.CoreCmpPartialEqKind k .Binary =
      ok (match k with | .Binary => false | _ => true) := by
  cases k <;> simp [core.cmp.PartialEq.ne.trait_default, core.cmp.PartialEq.ne.default,
    decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
    decision_variable.Kind.read_discriminant]

private theorem mapLookup_isSome_iff_exists {V : Type} {l : List (Std.U64 × V)}
    (hl : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) :
    (mapLookup k l).isSome = true ↔ ∃ v, (k, v) ∈ l := by
  cases h : mapLookup k l with
  | none =>
    simp only [Option.isSome_none, Bool.false_eq_true, false_iff, not_exists]
    exact (mapLookup_eq_none_iff hl k).mp h
  | some v =>
    simp only [Option.isSome_some, true_iff]
    exact ⟨v, (mapLookup_eq_some_iff hl k v).mp h⟩

private theorem mapLookup_isSome_false_iff {V : Type} {l : List (Std.U64 × V)}
    (hl : l.Pairwise (fun a b => a.1.val < b.1.val)) (k : Std.U64) :
    (mapLookup k l).isSome = false ↔ ∀ v, (k, v) ∉ l := by
  cases h : mapLookup k l with
  | none =>
    simp only [Option.isSome_none, true_iff]
    exact (mapLookup_eq_none_iff hl k).mp h
  | some v =>
    simp only [Option.isSome_some, Bool.true_eq_false, false_iff, not_forall, not_not]
    exact ⟨v, (mapLookup_eq_some_iff hl k v).mp h⟩

/-! ### Forward & backward loop iff lemmas for every `check_*` helper -/

private theorem check_linear_variables_loop_iff
    (it : List (Std.U64 × ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_linear_variables_loop it vars = ok (.Ok ()) ↔
      ∀ p ∈ it, ∃ dv, (p.1, dv) ∈ vars.entries := by
  induction it with
  | nil =>
    unfold instance.check_linear_variables_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨vid, _⟩
    unfold instance.check_linear_variables_loop collections.MapIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup vid vars.entries).isSome with
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      refine ⟨(vid, _), List.mem_cons_self, ?_⟩
      rw [not_exists]; exact (mapLookup_isSome_false_iff vars.sorted vid).mp h
    | true =>
      simp only [↓reduceIte, ih]
      have hex := (mapLookup_isSome_iff_exists vars.sorted vid).mp h
      constructor
      · intro htl q hq
        rcases List.mem_cons.mp hq with rfl | hq'
        · exact hex
        · exact htl q hq'
      · intro hall q hq; exact hall q (List.mem_cons_of_mem _ hq)

private theorem check_linear_variables_iff
    (f : linear.Linear ℚ)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_linear_variables ratScalar f vars = ok (.Ok ()) ↔
      ∀ p ∈ f.terms.entries, ∃ dv, (p.1, dv) ∈ vars.entries := by
  unfold instance.check_linear_variables linear.Linear.impl.terms collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_linear_variables_loop_iff f.terms.entries vars

private theorem check_fixed_values_loop_iff
    (it : List (Std.U64 × ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_fixed_values_loop ratScalar it vars = ok (.Ok ()) ↔
      ∀ p ∈ it, ∃ dv, (p.1, dv) ∈ vars.entries := by
  induction it with
  | nil =>
    unfold instance.check_fixed_values_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨vid, val⟩
    unfold instance.check_fixed_values_loop collections.MapIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup vid vars.entries).isSome with
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      refine ⟨(vid, val), List.mem_cons_self, ?_⟩
      rw [not_exists]; exact (mapLookup_isSome_false_iff vars.sorted vid).mp h
    | true =>
      simp only [↓reduceIte, ratScalar_is_finite, bind_ok, ih]
      have hex := (mapLookup_isSome_iff_exists vars.sorted vid).mp h
      constructor
      · intro htl q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hex; exact htl q hq'
      · intro hall q hq; exact hall q (List.mem_cons_of_mem _ hq)

private theorem check_fixed_values_iff
    (fv : collections.OrderedMap id.VariableID ℚ)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_fixed_values ratScalar fv vars = ok (.Ok ()) ↔
      ∀ p ∈ fv.entries, ∃ dv, (p.1, dv) ∈ vars.entries := by
  unfold instance.check_fixed_values collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_fixed_values_loop_iff fv.entries vars

private theorem check_dependencies_loop_iff
    (it : List (Std.U64 × sos1.DependencyExpr))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_dependencies_loop ratScalar it vars fv = ok (.Ok ()) ↔
      ∀ p ∈ it,
        (∃ dv, (p.1, dv) ∈ vars.entries ∧ dv.kind = .Binary) ∧
        (∀ v, (p.1, v) ∉ fv.entries) ∧
        (match p.2 with
          | .NonzeroIndicator m => ∃ dv, (m, dv) ∈ vars.entries ∧ dv.kind ≠ .Binary) := by
  induction it with
  | nil =>
    unfold instance.check_dependencies_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨sel, dep⟩
    cases dep with
    | NonzeroIndicator m =>
      unfold instance.check_dependencies_loop collections.MapIter.next
        collections.OrderedMap.get collections.OrderedMap.contains_key
        decision_variable.DecisionVariable.impl.kind sos1.DependencyExpr.source_variable
      simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
      cases hs : mapLookup sel vars.entries with
      | none =>
        simp only [ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
        refine ⟨(sel, sos1.DependencyExpr.NonzeroIndicator m), List.mem_cons_self, fun h => ?_⟩
        rcases h.1 with ⟨dv, hdv, _⟩
        exact (mapLookup_eq_none_iff vars.sorted sel).mp hs dv hdv
      | some dv =>
        have hdv_mem := (mapLookup_eq_some_iff vars.sorted sel dv).mp hs
        simp only [kind_ne_binary_bool, bind_ok]
        cases hkd : dv.kind with
        | Binary =>
          simp only [Bool.false_eq_true, ↓reduceIte]
          cases hfv : (mapLookup sel fv.entries).isSome with
          | true =>
            simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
            refine ⟨(sel, sos1.DependencyExpr.NonzeroIndicator m), List.mem_cons_self, fun h => ?_⟩
            rcases (mapLookup_isSome_iff_exists fv.sorted sel).mp hfv with ⟨v, hv⟩
            exact h.2.1 v hv
          | false =>
            have hnotfv := (mapLookup_isSome_false_iff fv.sorted sel).mp hfv
            simp only [Bool.false_eq_true, ↓reduceIte]
            cases hm : mapLookup m vars.entries with
            | none =>
              simp only [ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
              refine ⟨(sel, sos1.DependencyExpr.NonzeroIndicator m), List.mem_cons_self, fun h => ?_⟩
              rcases h.2.2 with ⟨dvm, hdvm, _⟩
              exact (mapLookup_eq_none_iff vars.sorted m).mp hm dvm hdvm
            | some dvm =>
              have hdvm_mem := (mapLookup_eq_some_iff vars.sorted m dvm).mp hm
              simp only [kind_eq_binary_bool, bind_ok]
              cases hkdm : dvm.kind with
              | Binary =>
                simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
                refine ⟨(sel, sos1.DependencyExpr.NonzeroIndicator m), List.mem_cons_self, fun h => ?_⟩
                rcases h.2.2 with ⟨dvm', hdvm', hne⟩
                have heq := orderedMap_val_eq vars hdvm' hdvm_mem
                subst heq; exact hne hkdm
              | Continuous | Integer | SemiContinuous | SemiInteger | FiniteDomain =>
                simp only [Bool.false_eq_true, ↓reduceIte, ih]
                constructor
                · intro htl q hq
                  rcases List.mem_cons.mp hq with rfl | hq'
                  · exact ⟨⟨dv, hdv_mem, hkd⟩, hnotfv, ⟨dvm, hdvm_mem, by rw [hkdm]; intro h; cases h⟩⟩
                  · exact htl q hq'
                · intro hall q hq; exact hall q (List.mem_cons_of_mem _ hq)
        | Continuous | Integer | SemiContinuous | SemiInteger | FiniteDomain =>
          simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
          refine ⟨(sel, sos1.DependencyExpr.NonzeroIndicator m), List.mem_cons_self, fun h => ?_⟩
          rcases h.1 with ⟨dv', hdv', hbin'⟩
          have heq := orderedMap_val_eq vars hdv' hdv_mem
          subst heq; rw [hkd] at hbin'; cases hbin'

private theorem check_dependencies_iff
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_dependencies ratScalar deps vars fv = ok (.Ok ()) ↔
      ∀ p ∈ deps.entries,
        (∃ dv, (p.1, dv) ∈ vars.entries ∧ dv.kind = .Binary) ∧
        (∀ v, (p.1, v) ∉ fv.entries) ∧
        (match p.2 with
          | .NonzeroIndicator m => ∃ dv, (m, dv) ∈ vars.entries ∧ dv.kind ≠ .Binary) := by
  unfold instance.check_dependencies collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_dependencies_loop_iff deps.entries vars fv

private theorem check_constraints_variables_loop_iff
    (it : List (Std.U64 × constraint.Constraint ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_constraints_variables_loop ratScalar it vars = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ vars.entries := by
  induction it with
  | nil =>
    unfold instance.check_constraints_variables_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨cid, c⟩
    unfold instance.check_constraints_variables_loop collections.MapIter.next
      constraint.Constraint.impl.function
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err e =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_linear_variables_iff c.function vars).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_linear_variables_iff c.function vars).mpr (hall (cid, c) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_constraints_variables_iff
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_constraints_variables ratScalar cons vars = ok (.Ok ()) ↔
      ∀ p ∈ cons.entries, ∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ vars.entries := by
  unfold instance.check_constraints_variables collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_constraints_variables_loop_iff cons.entries vars

private theorem check_indicators_variables_loop_iff
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_indicators_variables_loop ratScalar it vars = ok (.Ok ()) ↔
      ∀ p ∈ it,
        (∃ dv, (p.2.indicator_variable, dv) ∈ vars.entries ∧ dv.kind = .Binary) ∧
        (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ vars.entries) := by
  induction it with
  | nil =>
    unfold instance.check_indicators_variables_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨icid, ic⟩
    unfold instance.check_indicators_variables_loop collections.MapIter.next
      indicator.IndicatorConstraint.impl.indicator_variable indicator.IndicatorConstraint.impl.function
      collections.OrderedMap.get decision_variable.DecisionVariable.impl.kind
    simp only [indicatorConstraintID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases hlu : mapLookup ic.indicator_variable vars.entries with
    | none =>
      simp only [ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      refine ⟨(icid, ic), List.mem_cons_self, fun h => ?_⟩
      rcases h.1 with ⟨dv, hdv, _⟩
      exact (mapLookup_eq_none_iff vars.sorted ic.indicator_variable).mp hlu dv hdv
    | some dv =>
      have hdv_mem := (mapLookup_eq_some_iff vars.sorted ic.indicator_variable dv).mp hlu
      simp only [kind_ne_binary_bool, bind_ok]
      cases hkd : dv.kind with
      | Binary =>
        simp only [Bool.false_eq_true, ↓reduceIte]
        constructor
        · intro hok
          rcases bind_eq_ok hok with ⟨r, hr, hok⟩
          cases r with
          | Err _ =>
            simp only [try_branch_err, bind_ok, from_residual_same] at hok
            exact absurd (ok_eq_ok_iff.mp hok) (by simp)
          | Ok _ =>
            simp only [try_branch_ok, bind_ok] at hok
            have hcur := (check_linear_variables_iff ic.function vars).mp hr
            have htl := ih.mp hok
            intro q hq
            rcases List.mem_cons.mp hq with rfl | hq'
            · exact ⟨⟨dv, hdv_mem, hkd⟩, hcur⟩
            · exact htl q hq'
        · intro hall
          have hr := (check_linear_variables_iff ic.function vars).mpr
            (hall (icid, ic) List.mem_cons_self).2
          rw [hr]
          simp only [try_branch_ok, bind_ok]
          exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))
      | Continuous | Integer | SemiContinuous | SemiInteger | FiniteDomain =>
        simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
        refine ⟨(icid, ic), List.mem_cons_self, fun h => ?_⟩
        rcases h.1 with ⟨dv', hdv', hbin'⟩
        have heq := orderedMap_val_eq vars hdv' hdv_mem
        subst heq; rw [hkd] at hbin'; cases hbin'

private theorem check_indicators_variables_iff
    (inds : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_indicators_variables ratScalar inds vars = ok (.Ok ()) ↔
      ∀ p ∈ inds.entries,
        (∃ dv, (p.2.indicator_variable, dv) ∈ vars.entries ∧ dv.kind = .Binary) ∧
        (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ vars.entries) := by
  unfold instance.check_indicators_variables collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_indicators_variables_loop_iff inds.entries vars

private theorem check_one_hot_members_loop_iff
    (oh_id : id.OneHotConstraintID) (it : List Std.U64)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_one_hot_members_loop ratScalar it oh_id vars = ok (.Ok ()) ↔
      ∀ v ∈ it, ∃ dv, (v, dv) ∈ vars.entries ∧ dv.kind = .Binary := by
  induction it with
  | nil =>
    unfold instance.check_one_hot_members_loop collections.SetIter.next
    simp [bind_ok]
  | cons v tl ih =>
    unfold instance.check_one_hot_members_loop collections.SetIter.next
      collections.OrderedMap.get decision_variable.DecisionVariable.impl.kind
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases hlu : mapLookup v vars.entries with
    | none =>
      simp only [ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      refine ⟨v, List.mem_cons_self, fun h => ?_⟩
      rcases h with ⟨dv, hdv, _⟩
      exact (mapLookup_eq_none_iff vars.sorted v).mp hlu dv hdv
    | some dv =>
      have hdv_mem := (mapLookup_eq_some_iff vars.sorted v dv).mp hlu
      simp only [kind_ne_binary_bool, bind_ok]
      cases hkd : dv.kind with
      | Binary =>
        simp only [Bool.false_eq_true, ↓reduceIte, ih]
        constructor
        · intro htl u hu
          rcases List.mem_cons.mp hu with rfl | hu'
          · exact ⟨dv, hdv_mem, hkd⟩
          · exact htl u hu'
        · intro hall u hu; exact hall u (List.mem_cons_of_mem _ hu)
      | Continuous | Integer | SemiContinuous | SemiInteger | FiniteDomain =>
        simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
        refine ⟨v, List.mem_cons_self, fun h => ?_⟩
        rcases h with ⟨dv', hdv', hbin'⟩
        have heq := orderedMap_val_eq vars hdv' hdv_mem
        subst heq; rw [hkd] at hbin'; cases hbin'

private theorem check_one_hots_variables_loop_iff
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_one_hots_variables_loop ratScalar it vars = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ v ∈ p.2.variables.entries, ∃ dv, (v, dv) ∈ vars.entries ∧ dv.kind = .Binary := by
  induction it with
  | nil =>
    unfold instance.check_one_hots_variables_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨oh_id, oh⟩
    unfold instance.check_one_hots_variables_loop collections.MapIter.next
      one_hot.OneHotConstraint.impl.variables instance.check_one_hot_members collections.OrderedSet.iter
    simp only [oneHotConstraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_one_hot_members_loop_iff oh_id oh.variables.entries vars).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_one_hot_members_loop_iff oh_id oh.variables.entries vars).mpr
        (hall (oh_id, oh) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_one_hots_variables_iff
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_one_hots_variables ratScalar ohs vars = ok (.Ok ()) ↔
      ∀ p ∈ ohs.entries, ∀ v ∈ p.2.variables.entries,
        ∃ dv, (v, dv) ∈ vars.entries ∧ dv.kind = .Binary := by
  unfold instance.check_one_hots_variables collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_one_hots_variables_loop_iff ohs.entries vars

private theorem check_sos1_members_loop_iff
    (it : List Std.U64)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_sos1_members_loop it vars = ok (.Ok ()) ↔
      ∀ v ∈ it, ∃ dv, (v, dv) ∈ vars.entries := by
  induction it with
  | nil =>
    unfold instance.check_sos1_members_loop collections.SetIter.next
    simp [bind_ok]
  | cons v tl ih =>
    unfold instance.check_sos1_members_loop collections.SetIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup v vars.entries).isSome with
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      refine ⟨v, List.mem_cons_self, ?_⟩
      rw [not_exists]; exact (mapLookup_isSome_false_iff vars.sorted v).mp h
    | true =>
      simp only [↓reduceIte, ih]
      have hex := (mapLookup_isSome_iff_exists vars.sorted v).mp h
      constructor
      · intro htl u hu
        rcases List.mem_cons.mp hu with rfl | hu'; exact hex; exact htl u hu'
      · intro hall u hu; exact hall u (List.mem_cons_of_mem _ hu)

private theorem check_sos1s_variables_loop_iff
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_sos1s_variables_loop ratScalar it vars = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ v ∈ p.2.variables.entries, ∃ dv, (v, dv) ∈ vars.entries := by
  induction it with
  | nil =>
    unfold instance.check_sos1s_variables_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨sid, s⟩
    unfold instance.check_sos1s_variables_loop collections.MapIter.next
      sos1.Sos1Constraint.impl.variables instance.check_sos1_members collections.OrderedSet.iter
    simp only [sos1ConstraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_sos1_members_loop_iff s.variables.entries vars).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_sos1_members_loop_iff s.variables.entries vars).mpr
        (hall (sid, s) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_sos1s_variables_iff
    (sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)) :
    instance.check_sos1s_variables ratScalar sos1s vars = ok (.Ok ()) ↔
      ∀ p ∈ sos1s.entries, ∀ v ∈ p.2.variables.entries, ∃ dv, (v, dv) ∈ vars.entries := by
  unfold instance.check_sos1s_variables collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_sos1s_variables_loop_iff sos1s.entries vars

/-! ### Unfixed & no-deps iff lemmas -/

private theorem check_linear_unfixed_loop_iff
    (it : List (Std.U64 × ℚ)) (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_linear_unfixed_loop it fv = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ v, (p.1, v) ∉ fv.entries := by
  induction it with
  | nil =>
    unfold instance.check_linear_unfixed_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨vid, _⟩
    unfold instance.check_linear_unfixed_loop collections.MapIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup vid fv.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall, not_not]
      rcases (mapLookup_isSome_iff_exists fv.sorted vid).mp h with ⟨v, hv⟩
      exact ⟨(vid, _), List.mem_cons_self, v, hv⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff fv.sorted vid).mp h
      simp only [Bool.false_eq_true, ↓reduceIte, ih]
      constructor
      · intro htl q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hnot; exact htl q hq'
      · intro hall q hq; exact hall q (List.mem_cons_of_mem _ hq)

private theorem check_linear_unfixed_iff
    (f : linear.Linear ℚ) (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_linear_unfixed ratScalar f fv = ok (.Ok ()) ↔
      ∀ p ∈ f.terms.entries, ∀ v, (p.1, v) ∉ fv.entries := by
  unfold instance.check_linear_unfixed linear.Linear.impl.terms collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_linear_unfixed_loop_iff f.terms.entries fv

private theorem check_set_unfixed_loop_iff
    (it : List Std.U64) (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_set_unfixed_loop it fv = ok (.Ok ()) ↔
      ∀ u ∈ it, ∀ v, (u, v) ∉ fv.entries := by
  induction it with
  | nil =>
    unfold instance.check_set_unfixed_loop collections.SetIter.next
    simp [bind_ok]
  | cons u tl ih =>
    unfold instance.check_set_unfixed_loop collections.SetIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup u fv.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall, not_not]
      rcases (mapLookup_isSome_iff_exists fv.sorted u).mp h with ⟨v, hv⟩
      exact ⟨u, List.mem_cons_self, v, hv⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff fv.sorted u).mp h
      simp only [Bool.false_eq_true, ↓reduceIte, ih]
      constructor
      · intro htl w hw
        rcases List.mem_cons.mp hw with rfl | hw'; exact hnot; exact htl w hw'
      · intro hall w hw; exact hall w (List.mem_cons_of_mem _ hw)

private theorem check_constraints_unfixed_loop_iff
    (it : List (Std.U64 × constraint.Constraint ℚ))
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_constraints_unfixed_loop ratScalar it fv = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ t ∈ p.2.function.terms.entries, ∀ v, (t.1, v) ∉ fv.entries := by
  induction it with
  | nil =>
    unfold instance.check_constraints_unfixed_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨cid, c⟩
    unfold instance.check_constraints_unfixed_loop collections.MapIter.next
      constraint.Constraint.impl.function
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_linear_unfixed_iff c.function fv).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_linear_unfixed_iff c.function fv).mpr (hall (cid, c) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_indicators_unfixed_loop_iff
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_indicators_unfixed_loop ratScalar it fv = ok (.Ok ()) ↔
      ∀ p ∈ it,
        (∀ v, (p.2.indicator_variable, v) ∉ fv.entries) ∧
        (∀ t ∈ p.2.function.terms.entries, ∀ v, (t.1, v) ∉ fv.entries) := by
  induction it with
  | nil =>
    unfold instance.check_indicators_unfixed_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨icid, ic⟩
    unfold instance.check_indicators_unfixed_loop collections.MapIter.next
      indicator.IndicatorConstraint.impl.indicator_variable indicator.IndicatorConstraint.impl.function
      collections.OrderedMap.contains_key
    simp only [indicatorConstraintID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup ic.indicator_variable fv.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      rcases (mapLookup_isSome_iff_exists fv.sorted ic.indicator_variable).mp h with ⟨v, hv⟩
      exact ⟨(icid, ic), List.mem_cons_self, fun h => h.1 v hv⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff fv.sorted ic.indicator_variable).mp h
      simp only [Bool.false_eq_true, ↓reduceIte]
      constructor
      · intro hok
        rcases bind_eq_ok hok with ⟨r, hr, hok⟩
        cases r with
        | Err _ =>
          simp only [try_branch_err, bind_ok, from_residual_same] at hok
          exact absurd (ok_eq_ok_iff.mp hok) (by simp)
        | Ok _ =>
          simp only [try_branch_ok, bind_ok] at hok
          have hcur := (check_linear_unfixed_iff ic.function fv).mp hr
          have htl := ih.mp hok
          intro q hq
          rcases List.mem_cons.mp hq with rfl | hq'
          · exact ⟨hnot, hcur⟩
          · exact htl q hq'
      · intro hall
        have hr := (check_linear_unfixed_iff ic.function fv).mpr
          (hall (icid, ic) List.mem_cons_self).2
        rw [hr]
        simp only [try_branch_ok, bind_ok]
        exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_one_hots_unfixed_loop_iff
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_one_hots_unfixed_loop ratScalar it fv = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ u ∈ p.2.variables.entries, ∀ v, (u, v) ∉ fv.entries := by
  induction it with
  | nil =>
    unfold instance.check_one_hots_unfixed_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨oh_id, oh⟩
    unfold instance.check_one_hots_unfixed_loop collections.MapIter.next
      one_hot.OneHotConstraint.impl.variables instance.check_set_unfixed collections.OrderedSet.iter
    simp only [oneHotConstraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_set_unfixed_loop_iff oh.variables.entries fv).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_set_unfixed_loop_iff oh.variables.entries fv).mpr
        (hall (oh_id, oh) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_sos1s_unfixed_loop_iff
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_sos1s_unfixed_loop ratScalar it fv = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ u ∈ p.2.variables.entries, ∀ v, (u, v) ∉ fv.entries := by
  induction it with
  | nil =>
    unfold instance.check_sos1s_unfixed_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨sid, s⟩
    unfold instance.check_sos1s_unfixed_loop collections.MapIter.next
      sos1.Sos1Constraint.impl.variables instance.check_set_unfixed collections.OrderedSet.iter
    simp only [sos1ConstraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_set_unfixed_loop_iff s.variables.entries fv).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_set_unfixed_loop_iff s.variables.entries fv).mpr
        (hall (sid, s) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

theorem check_no_fixed_active_iff
    (obj : linear.Linear ℚ)
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (inds : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (fv : collections.OrderedMap id.VariableID ℚ) :
    instance.check_no_fixed_active ratScalar obj cons inds ohs sos1s fv = ok (.Ok ()) ↔
      (∀ p ∈ obj.terms.entries, ∀ v, (p.1, v) ∉ fv.entries) ∧
      (∀ p ∈ cons.entries, ∀ t ∈ p.2.function.terms.entries, ∀ v, (t.1, v) ∉ fv.entries) ∧
      (∀ p ∈ inds.entries,
        (∀ v, (p.2.indicator_variable, v) ∉ fv.entries) ∧
        (∀ t ∈ p.2.function.terms.entries, ∀ v, (t.1, v) ∉ fv.entries)) ∧
      (∀ p ∈ ohs.entries, ∀ u ∈ p.2.variables.entries, ∀ v, (u, v) ∉ fv.entries) ∧
      (∀ p ∈ sos1s.entries, ∀ u ∈ p.2.variables.entries, ∀ v, (u, v) ∉ fv.entries) := by
  unfold instance.check_no_fixed_active instance.check_constraints_unfixed
    instance.check_indicators_unfixed instance.check_one_hots_unfixed
    instance.check_sos1s_unfixed collections.OrderedMap.iter
  simp only [bind_ok]
  constructor
  · intro hok
    rcases bind_eq_ok hok with ⟨r0, hr0, hok⟩
    cases r0 with
    | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | Ok _ =>
      simp only [try_branch_ok, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
      cases r1 with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨r2, hr2, hok⟩
        cases r2 with
        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
        | Ok _ =>
          simp only [try_branch_ok, bind_ok] at hok
          rcases bind_eq_ok hok with ⟨r3, hr3, hok⟩
          cases r3 with
          | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
          | Ok _ =>
            simp only [try_branch_ok, bind_ok] at hok
            rcases bind_eq_ok hok with ⟨r4, hr4, hok⟩
            cases r4 with
            | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
            | Ok _ =>
              exact ⟨(check_linear_unfixed_iff obj fv).mp hr0,
                (check_constraints_unfixed_loop_iff cons.entries fv).mp hr1,
                (check_indicators_unfixed_loop_iff inds.entries fv).mp hr2,
                (check_one_hots_unfixed_loop_iff ohs.entries fv).mp hr3,
                (check_sos1s_unfixed_loop_iff sos1s.entries fv).mp hr4⟩
  · rintro ⟨h0, h1, h2, h3, h4⟩
    rw [(check_linear_unfixed_iff obj fv).mpr h0]
    simp only [try_branch_ok, bind_ok]
    rw [(check_constraints_unfixed_loop_iff cons.entries fv).mpr h1]
    simp only [try_branch_ok, bind_ok]
    rw [(check_indicators_unfixed_loop_iff inds.entries fv).mpr h2]
    simp only [try_branch_ok, bind_ok]
    rw [(check_one_hots_unfixed_loop_iff ohs.entries fv).mpr h3]
    simp only [try_branch_ok, bind_ok]
    rw [(check_sos1s_unfixed_loop_iff sos1s.entries fv).mpr h4]
    simp only [try_branch_ok, bind_ok]

private theorem check_linear_no_deps_loop_iff
    (it : List (Std.U64 × ℚ)) (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_linear_no_deps_loop it deps = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ d, (p.1, d) ∉ deps.entries := by
  induction it with
  | nil =>
    unfold instance.check_linear_no_deps_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨vid, _⟩
    unfold instance.check_linear_no_deps_loop collections.MapIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup vid deps.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall, not_not]
      rcases (mapLookup_isSome_iff_exists deps.sorted vid).mp h with ⟨d, hd⟩
      exact ⟨(vid, _), List.mem_cons_self, d, hd⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff deps.sorted vid).mp h
      simp only [Bool.false_eq_true, ↓reduceIte, ih]
      constructor
      · intro htl q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hnot; exact htl q hq'
      · intro hall q hq; exact hall q (List.mem_cons_of_mem _ hq)

private theorem check_linear_no_deps_iff
    (f : linear.Linear ℚ) (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_linear_no_deps ratScalar f deps = ok (.Ok ()) ↔
      ∀ p ∈ f.terms.entries, ∀ d, (p.1, d) ∉ deps.entries := by
  unfold instance.check_linear_no_deps linear.Linear.impl.terms collections.OrderedMap.iter
  simp only [bind_ok]
  exact check_linear_no_deps_loop_iff f.terms.entries deps

private theorem check_set_no_deps_loop_iff
    (it : List Std.U64) (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_set_no_deps_loop it deps = ok (.Ok ()) ↔
      ∀ u ∈ it, ∀ d, (u, d) ∉ deps.entries := by
  induction it with
  | nil =>
    unfold instance.check_set_no_deps_loop collections.SetIter.next
    simp [bind_ok]
  | cons u tl ih =>
    unfold instance.check_set_no_deps_loop collections.SetIter.next
      collections.OrderedMap.contains_key
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup u deps.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall, not_not]
      rcases (mapLookup_isSome_iff_exists deps.sorted u).mp h with ⟨d, hd⟩
      exact ⟨u, List.mem_cons_self, d, hd⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff deps.sorted u).mp h
      simp only [Bool.false_eq_true, ↓reduceIte, ih]
      constructor
      · intro htl w hw
        rcases List.mem_cons.mp hw with rfl | hw'; exact hnot; exact htl w hw'
      · intro hall w hw; exact hall w (List.mem_cons_of_mem _ hw)

private theorem check_constraints_no_deps_loop_iff
    (it : List (Std.U64 × constraint.Constraint ℚ))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_constraints_no_deps_loop ratScalar it deps = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries := by
  induction it with
  | nil =>
    unfold instance.check_constraints_no_deps_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨cid, c⟩
    unfold instance.check_constraints_no_deps_loop collections.MapIter.next
      constraint.Constraint.impl.function
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_linear_no_deps_iff c.function deps).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_linear_no_deps_iff c.function deps).mpr (hall (cid, c) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_indicators_no_deps_loop_iff
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_indicators_no_deps_loop ratScalar it deps = ok (.Ok ()) ↔
      ∀ p ∈ it,
        (∀ d, (p.2.indicator_variable, d) ∉ deps.entries) ∧
        (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries) := by
  induction it with
  | nil =>
    unfold instance.check_indicators_no_deps_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨icid, ic⟩
    unfold instance.check_indicators_no_deps_loop collections.MapIter.next
      indicator.IndicatorConstraint.impl.indicator_variable indicator.IndicatorConstraint.impl.function
      collections.OrderedMap.contains_key
    simp only [indicatorConstraintID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup ic.indicator_variable deps.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall]
      rcases (mapLookup_isSome_iff_exists deps.sorted ic.indicator_variable).mp h with ⟨d, hd⟩
      exact ⟨(icid, ic), List.mem_cons_self, fun h => h.1 d hd⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff deps.sorted ic.indicator_variable).mp h
      simp only [Bool.false_eq_true, ↓reduceIte]
      constructor
      · intro hok
        rcases bind_eq_ok hok with ⟨r, hr, hok⟩
        cases r with
        | Err _ =>
          simp only [try_branch_err, bind_ok, from_residual_same] at hok
          exact absurd (ok_eq_ok_iff.mp hok) (by simp)
        | Ok _ =>
          simp only [try_branch_ok, bind_ok] at hok
          have hcur := (check_linear_no_deps_iff ic.function deps).mp hr
          have htl := ih.mp hok
          intro q hq
          rcases List.mem_cons.mp hq with rfl | hq'
          · exact ⟨hnot, hcur⟩
          · exact htl q hq'
      · intro hall
        have hr := (check_linear_no_deps_iff ic.function deps).mpr
          (hall (icid, ic) List.mem_cons_self).2
        rw [hr]
        simp only [try_branch_ok, bind_ok]
        exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_one_hots_no_deps_loop_iff
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_one_hots_no_deps_loop it deps = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ u ∈ p.2.variables.entries, ∀ d, (u, d) ∉ deps.entries := by
  induction it with
  | nil =>
    unfold instance.check_one_hots_no_deps_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨oh_id, oh⟩
    unfold instance.check_one_hots_no_deps_loop collections.MapIter.next
      one_hot.OneHotConstraint.impl.variables instance.check_set_no_deps collections.OrderedSet.iter
    simp only [oneHotConstraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_set_no_deps_loop_iff oh.variables.entries deps).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_set_no_deps_loop_iff oh.variables.entries deps).mpr
        (hall (oh_id, oh) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_sos1s_no_deps_loop_iff
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_sos1s_no_deps_loop it deps = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ u ∈ p.2.variables.entries, ∀ d, (u, d) ∉ deps.entries := by
  induction it with
  | nil =>
    unfold instance.check_sos1s_no_deps_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨sid, s⟩
    unfold instance.check_sos1s_no_deps_loop collections.MapIter.next
      sos1.Sos1Constraint.impl.variables instance.check_set_no_deps collections.OrderedSet.iter
    simp only [sos1ConstraintID_from_raw, bind_ok, uncurry_apply_pair]
    constructor
    · intro hok
      rcases bind_eq_ok hok with ⟨r, hr, hok⟩
      cases r with
      | Err _ =>
        simp only [try_branch_err, bind_ok, from_residual_same] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        have hcur := (check_set_no_deps_loop_iff s.variables.entries deps).mp hr
        have htl := ih.mp hok
        intro q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hcur; exact htl q hq'
    · intro hall
      have hr := (check_set_no_deps_loop_iff s.variables.entries deps).mpr
        (hall (sid, s) List.mem_cons_self)
      rw [hr]
      simp only [try_branch_ok, bind_ok]
      exact ih.mpr (fun q hq => hall q (List.mem_cons_of_mem _ hq))

private theorem check_no_deps_active_iff
    (obj : linear.Linear ℚ)
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (inds : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr) :
    instance.check_no_deps_active ratScalar obj cons inds ohs sos1s deps = ok (.Ok ()) ↔
      (∀ p ∈ obj.terms.entries, ∀ d, (p.1, d) ∉ deps.entries) ∧
      (∀ p ∈ cons.entries, ∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries) ∧
      (∀ p ∈ inds.entries,
        (∀ d, (p.2.indicator_variable, d) ∉ deps.entries) ∧
        (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries)) ∧
      (∀ p ∈ ohs.entries, ∀ u ∈ p.2.variables.entries, ∀ d, (u, d) ∉ deps.entries) ∧
      (∀ p ∈ sos1s.entries, ∀ u ∈ p.2.variables.entries, ∀ d, (u, d) ∉ deps.entries) := by
  unfold instance.check_no_deps_active instance.check_constraints_no_deps
    instance.check_indicators_no_deps instance.check_one_hots_no_deps
    instance.check_sos1s_no_deps collections.OrderedMap.iter
  simp only [bind_ok]
  constructor
  · intro hok
    rcases bind_eq_ok hok with ⟨r0, hr0, hok⟩
    cases r0 with
    | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | Ok _ =>
      simp only [try_branch_ok, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
      cases r1 with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | Ok _ =>
        simp only [try_branch_ok, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨r2, hr2, hok⟩
        cases r2 with
        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
        | Ok _ =>
          simp only [try_branch_ok, bind_ok] at hok
          rcases bind_eq_ok hok with ⟨r3, hr3, hok⟩
          cases r3 with
          | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
          | Ok _ =>
            simp only [try_branch_ok, bind_ok] at hok
            rcases bind_eq_ok hok with ⟨r4, hr4, hok⟩
            cases r4 with
            | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; exact absurd (ok_eq_ok_iff.mp hok) (by simp)
            | Ok _ =>
              exact ⟨(check_linear_no_deps_iff obj deps).mp hr0,
                (check_constraints_no_deps_loop_iff cons.entries deps).mp hr1,
                (check_indicators_no_deps_loop_iff inds.entries deps).mp hr2,
                (check_one_hots_no_deps_loop_iff ohs.entries deps).mp hr3,
                (check_sos1s_no_deps_loop_iff sos1s.entries deps).mp hr4⟩
  · rintro ⟨h0, h1, h2, h3, h4⟩
    rw [(check_linear_no_deps_iff obj deps).mpr h0]
    simp only [try_branch_ok, bind_ok]
    rw [(check_constraints_no_deps_loop_iff cons.entries deps).mpr h1]
    simp only [try_branch_ok, bind_ok]
    rw [(check_indicators_no_deps_loop_iff inds.entries deps).mpr h2]
    simp only [try_branch_ok, bind_ok]
    rw [(check_one_hots_no_deps_loop_iff ohs.entries deps).mpr h3]
    simp only [try_branch_ok, bind_ok]
    rw [(check_sos1s_no_deps_loop_iff sos1s.entries deps).mpr h4]
    simp only [try_branch_ok, bind_ok]

/-! ### Disjoint constraint-ID iff lemmas -/

private theorem check_disjoint_constraint_ids_loop_iff
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)) :
    instance.check_disjoint_constraint_ids_loop it cons = ok (.Ok ()) ↔
      ∀ p ∈ it, ∀ c, (p.1, c) ∉ cons.entries := by
  induction it with
  | nil =>
    unfold instance.check_disjoint_constraint_ids_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨icid, ic⟩
    unfold instance.check_disjoint_constraint_ids_loop collections.MapIter.next
      id.ConstraintID.new collections.OrderedMap.contains_key
    simp only [indicatorConstraintID_from_raw, indicatorConstraintID_raw_id,
      constraintID_raw_id, bind_ok, uncurry_apply_pair]
    cases h : (mapLookup icid cons.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff, not_forall, not_not]
      rcases (mapLookup_isSome_iff_exists cons.sorted icid).mp h with ⟨c, hc⟩
      exact ⟨(icid, ic), List.mem_cons_self, c, hc⟩
    | false =>
      have hnot := (mapLookup_isSome_false_iff cons.sorted icid).mp h
      simp only [Bool.false_eq_true, ↓reduceIte, ih]
      constructor
      · intro htl q hq
        rcases List.mem_cons.mp hq with rfl | hq'; exact hnot; exact htl q hq'
      · intro hall q hq; exact hall q (List.mem_cons_of_mem _ hq)

private theorem check_disjoint_one_hot_ids_loop_iff
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (inds : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ)) :
    instance.check_disjoint_one_hot_ids_loop it cons inds = ok (.Ok ()) ↔
      (∀ p ∈ it, ∀ c, (p.1, c) ∉ cons.entries) ∧
      (∀ p ∈ it, ∀ ic, (p.1, ic) ∉ inds.entries) := by
  induction it with
  | nil =>
    unfold instance.check_disjoint_one_hot_ids_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨oh_id, oh⟩
    unfold instance.check_disjoint_one_hot_ids_loop collections.MapIter.next
      id.ConstraintID.new id.IndicatorConstraintID.new collections.OrderedMap.contains_key
    simp only [oneHotConstraintID_from_raw, oneHotConstraintID_raw_id,
      constraintID_raw_id, indicatorConstraintID_raw_id, bind_ok, uncurry_apply_pair]
    cases hc : (mapLookup oh_id cons.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff]
      intro ⟨h1, _⟩
      rcases (mapLookup_isSome_iff_exists cons.sorted oh_id).mp hc with ⟨c, hcm⟩
      exact h1 (oh_id, oh) List.mem_cons_self c hcm
    | false =>
      have hnotc := (mapLookup_isSome_false_iff cons.sorted oh_id).mp hc
      simp only [Bool.false_eq_true, ↓reduceIte]
      cases hi : (mapLookup oh_id inds.entries).isSome with
      | true =>
        simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff]
        intro ⟨_, h2⟩
        rcases (mapLookup_isSome_iff_exists inds.sorted oh_id).mp hi with ⟨ic, hicm⟩
        exact h2 (oh_id, oh) List.mem_cons_self ic hicm
      | false =>
        have hnoti := (mapLookup_isSome_false_iff inds.sorted oh_id).mp hi
        simp only [Bool.false_eq_true, ↓reduceIte, ih]
        constructor
        · rintro ⟨ht1, ht2⟩
          refine ⟨fun q hq => ?_, fun q hq => ?_⟩
          · rcases List.mem_cons.mp hq with rfl | hq'; exact hnotc; exact ht1 q hq'
          · rcases List.mem_cons.mp hq with rfl | hq'; exact hnoti; exact ht2 q hq'
        · rintro ⟨h1, h2⟩
          exact ⟨fun q hq => h1 q (List.mem_cons_of_mem _ hq),
            fun q hq => h2 q (List.mem_cons_of_mem _ hq)⟩

private theorem check_disjoint_sos1_ids_loop_iff
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (inds : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint) :
    instance.check_disjoint_sos1_ids_loop it cons inds ohs = ok (.Ok ()) ↔
      (∀ p ∈ it, ∀ c, (p.1, c) ∉ cons.entries) ∧
      (∀ p ∈ it, ∀ ic, (p.1, ic) ∉ inds.entries) ∧
      (∀ p ∈ it, ∀ oh, (p.1, oh) ∉ ohs.entries) := by
  induction it with
  | nil =>
    unfold instance.check_disjoint_sos1_ids_loop collections.MapIter.next
    simp [bind_ok]
  | cons p tl ih =>
    rcases p with ⟨sid, s⟩
    unfold instance.check_disjoint_sos1_ids_loop collections.MapIter.next
      id.ConstraintID.new id.IndicatorConstraintID.new id.OneHotConstraintID.new
      collections.OrderedMap.contains_key
    simp only [sos1ConstraintID_from_raw, sos1ConstraintID_raw_id,
      constraintID_raw_id, indicatorConstraintID_raw_id, oneHotConstraintID_raw_id,
      bind_ok, uncurry_apply_pair]
    cases hc : (mapLookup sid cons.entries).isSome with
    | true =>
      simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff]
      intro ⟨h1, _, _⟩
      rcases (mapLookup_isSome_iff_exists cons.sorted sid).mp hc with ⟨c, hcm⟩
      exact h1 (sid, s) List.mem_cons_self c hcm
    | false =>
      have hnotc := (mapLookup_isSome_false_iff cons.sorted sid).mp hc
      simp only [Bool.false_eq_true, ↓reduceIte]
      cases hi : (mapLookup sid inds.entries).isSome with
      | true =>
        simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff]
        intro ⟨_, h2, _⟩
        rcases (mapLookup_isSome_iff_exists inds.sorted sid).mp hi with ⟨ic, hicm⟩
        exact h2 (sid, s) List.mem_cons_self ic hicm
      | false =>
        have hnoti := (mapLookup_isSome_false_iff inds.sorted sid).mp hi
        simp only [Bool.false_eq_true, ↓reduceIte]
        cases ho : (mapLookup sid ohs.entries).isSome with
        | true =>
          simp only [↓reduceIte, ok_eq_ok_iff, reduceCtorEq, false_iff]
          intro ⟨_, _, h3⟩
          rcases (mapLookup_isSome_iff_exists ohs.sorted sid).mp ho with ⟨oh, hohm⟩
          exact h3 (sid, s) List.mem_cons_self oh hohm
        | false =>
          have hnoto := (mapLookup_isSome_false_iff ohs.sorted sid).mp ho
          simp only [Bool.false_eq_true, ↓reduceIte, ih]
          constructor
          · rintro ⟨ht1, ht2, ht3⟩
            refine ⟨fun q hq => ?_, fun q hq => ?_, fun q hq => ?_⟩
            · rcases List.mem_cons.mp hq with rfl | hq'; exact hnotc; exact ht1 q hq'
            · rcases List.mem_cons.mp hq with rfl | hq'; exact hnoti; exact ht2 q hq'
            · rcases List.mem_cons.mp hq with rfl | hq'; exact hnoto; exact ht3 q hq'
          · rintro ⟨h1, h2, h3⟩
            exact ⟨fun q hq => h1 q (List.mem_cons_of_mem _ hq),
              fun q hq => h2 q (List.mem_cons_of_mem _ hq),
              fun q hq => h3 q (List.mem_cons_of_mem _ hq)⟩

/-! ### `max_opt_u64` & `next_constraint_id` watermark lemmas -/

private theorem max_opt_u64_spec (a b : Option Std.U64) :
    ∃ r, instance.max_opt_u64 a b = ok r ∧
      (∀ x, a = some x → ∃ m, r = some m ∧ x.val ≤ m.val) ∧
      (∀ y, b = some y → ∃ m, r = some m ∧ y.val ≤ m.val) ∧
      (∀ m, r = some m → a = some m ∨ b = some m) := by
  unfold instance.max_opt_u64
  cases a with
  | none =>
    cases b with
    | none => exact ⟨none, rfl, by simp, by simp, by simp⟩
    | some y => exact ⟨some y, rfl, by simp, fun _ h => ⟨y, rfl, by cases h; exact le_refl _⟩, fun m h => Or.inr h⟩
  | some x =>
    cases b with
    | none => exact ⟨some x, rfl, fun _ h => ⟨x, rfl, by cases h; exact le_refl _⟩, by simp, fun m h => Or.inl h⟩
    | some y =>
      dsimp only
      by_cases hge : x ≥ y
      · rw [if_pos hge]
        have hle : y.val ≤ x.val := by simpa [GE.ge, UScalar.le_equiv] using hge
        exact ⟨some x, rfl,
          fun _ h => ⟨x, rfl, by cases h; exact le_refl _⟩,
          fun _ h => ⟨x, rfl, by cases h; exact hle⟩,
          fun m h => Or.inl h⟩
      · rw [if_neg hge]
        have hle : x.val ≤ y.val := by
          have hnot : ¬ (y.val ≤ x.val) := by simpa [GE.ge, UScalar.le_equiv] using hge
          omega
        exact ⟨some y, rfl,
          fun _ h => ⟨y, rfl, by cases h; exact hle⟩,
          fun _ h => ⟨y, rfl, by cases h; exact le_refl _⟩,
          fun m h => Or.inr h⟩

private theorem max_opt_u64_le_right (a : Option Std.U64) (r : Std.U64)
    (hle : ∀ x, a = some x → x.val ≤ r.val) :
    instance.max_opt_u64 a (some r) = ok (some r) := by
  unfold instance.max_opt_u64
  cases a with
  | none => rfl
  | some x =>
    dsimp only
    have hx := hle x rfl
    by_cases hge : x ≥ r
    · rw [if_pos hge]
      have hge' : r.val ≤ x.val := by simpa [GE.ge, UScalar.le_equiv] using hge
      have heq : x = r := UScalar.eq_of_val_eq (by omega)
      rw [heq]
    · rw [if_neg hge]

private theorem u64_checked_add_one_eq_some {m n : Std.U64}
    (h : U64.checked_add m 1#u64 = some n) :
    m.val + 1 = n.val := by
  have hspec := U64.checked_add_bv_spec m 1#u64
  rw [h] at hspec
  simpa using hspec.2.1.symm

private theorem u64_checked_add_one_of_lt (m : Std.U64) (h : m.val + 1 < 2 ^ 64) :
    ∃ n : Std.U64, U64.checked_add m 1#u64 = some n ∧ n.val = m.val + 1 := by
  have hspec := U64.checked_add_bv_spec m 1#u64
  cases hca : U64.checked_add m 1#u64 with
  | none =>
    rw [hca] at hspec
    have h1 : (1#u64 : Std.U64).val = 1 := rfl
    have hmax : U64.max = 2 ^ 64 - 1 := by simp [U64.max, U64.numBits]
    rw [h1, hmax] at hspec
    omega
  | some n =>
    rw [hca] at hspec
    exact ⟨n, rfl, by simpa using hspec.2.1⟩

private def u64MaxVal : Std.U64 := ⟨BitVec.ofNat 64 (2 ^ 64 - 1)⟩

private theorem u64MaxVal_val : u64MaxVal.val = 2 ^ 64 - 1 := by decide

private theorem u64_checked_add_one_max :
    U64.checked_add u64MaxVal 1#u64 = none := by
  have hspec := U64.checked_add_bv_spec u64MaxVal 1#u64
  cases hca : U64.checked_add u64MaxVal 1#u64 with
  | none => rfl
  | some n =>
    rw [hca] at hspec
    have hnb : n.val < 2 ^ 64 := n.hBounds
    have hm : u64MaxVal.val = 2 ^ 64 - 1 := u64MaxVal_val
    have h1 : (1#u64 : Std.U64).val = 1 := rfl
    have hval := hspec.2.1
    rw [hm, h1] at hval
    omega

/-- Extract all `HostInvariants` from `WellFormed inst`. -/
theorem wellFormed_to_hostInvariants {inst : instance.Instance ℚ} (hwf : WellFormed inst) :
    HostInvariants inst := by
  rcases hwf with ⟨_, _, _, _, _, _, ⟨reserved, hhost⟩, _⟩
  unfold instance.Instance.from_full_parts at hhost
  rcases bind_eq_ok hhost with ⟨r0, hr0, hhost⟩
  cases r0 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r1, hr1, hhost⟩
  cases r1 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r2, hr2, hhost⟩
  cases r2 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r3, hr3, hhost⟩
  cases r3 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r4, hr4, hhost⟩
  cases r4 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r5, hr5, hhost⟩
  cases r5 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r6, hr6, hhost⟩
  cases r6 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r7, hr7, hhost⟩
  cases r7 with
  | Err _ => exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  rcases bind_eq_ok hhost with ⟨r8, hr8, hhost⟩
  cases r8 with
  | Err _ => exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  rcases bind_eq_ok hhost with ⟨r9, hr9, hhost⟩
  cases r9 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r10, hr10, hhost⟩
  cases r10 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r11, hr11, hhost⟩
  cases r11 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hhost; exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ =>
  simp only [try_branch_ok, bind_ok] at hhost
  have ⟨huf0, huf1, huf2, huf3, huf4⟩ := (check_no_fixed_active_iff ..).mp hr7
  have ⟨hnd0, hnd1, hnd2, hnd3, hnd4⟩ := (check_no_deps_active_iff ..).mp hr8
  unfold instance.check_disjoint_constraint_ids collections.OrderedMap.iter at hr9
  rw [bind_ok] at hr9
  unfold instance.check_disjoint_one_hot_ids collections.OrderedMap.iter at hr10
  rw [bind_ok] at hr10
  unfold instance.check_disjoint_sos1_ids collections.OrderedMap.iter at hr11
  rw [bind_ok] at hr11
  have hdj_ic := (check_disjoint_constraint_ids_loop_iff ..).mp hr9
  have ⟨hdj_oc, hdj_oi⟩ := (check_disjoint_one_hot_ids_loop_iff ..).mp hr10
  have ⟨hdj_sc, hdj_si, hdj_so⟩ := (check_disjoint_sos1_ids_loop_iff ..).mp hr11
  -- Extract `next_id_bound` from the `last_key` / `max_opt_u64` tail:
  rcases orderedMap_last_key_spec id.ConstraintID.Insts.Ommx_coreIdIdKey
    constraintID_from_raw inst.constraints with ⟨oc, hoc_eq, hoc_none, hoc_some⟩
  rcases orderedMap_last_key_spec id.IndicatorConstraintID.Insts.Ommx_coreIdIdKey
    indicatorConstraintID_from_raw inst.indicator_constraints with ⟨oi, hoi_eq, hoi_none, hoi_some⟩
  rcases orderedMap_last_key_spec id.OneHotConstraintID.Insts.Ommx_coreIdIdKey
    oneHotConstraintID_from_raw inst.one_hot_constraints with ⟨oo, hoo_eq, hoo_none, hoo_some⟩
  rcases orderedMap_last_key_spec id.Sos1ConstraintID.Insts.Ommx_coreIdIdKey
    sos1ConstraintID_from_raw inst.sos1_constraints with ⟨os, hos_eq, hos_none, hos_some⟩
  rw [hoc_eq, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨mr, hmr, hhost⟩
  have hmr_eq : mr = oc := by
    cases oc with
    | none => exact (ok_eq_ok_iff.mp hmr).symm
    | some k => simp only [constraintID_raw_id, bind_ok] at hmr; exact (ok_eq_ok_iff.mp hmr).symm
  subst mr
  rw [hoi_eq, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨mi, hmi, hhost⟩
  have hmi_eq : mi = oi := by
    cases oi with
    | none => exact (ok_eq_ok_iff.mp hmi).symm
    | some k => simp only [indicatorConstraintID_raw_id, bind_ok] at hmi; exact (ok_eq_ok_iff.mp hmi).symm
  subst mi
  rw [hoo_eq, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨mo, hmo, hhost⟩
  have hmo_eq : mo = oo := by
    cases oo with
    | none => exact (ok_eq_ok_iff.mp hmo).symm
    | some k => simp only [oneHotConstraintID_raw_id, bind_ok] at hmo; exact (ok_eq_ok_iff.mp hmo).symm
  subst mo
  rw [hos_eq, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨ms, hms, hhost⟩
  have hms_eq : ms = os := by
    cases os with
    | none => exact (ok_eq_ok_iff.mp hms).symm
    | some k => simp only [sos1ConstraintID_raw_id, bind_ok] at hms; exact (ok_eq_ok_iff.mp hms).symm
  subst ms
  rcases max_opt_u64_spec oc oi with ⟨m1, hm1, hm1_l, hm1_r, _⟩
  rw [hm1, bind_ok] at hhost
  rcases max_opt_u64_spec m1 oo with ⟨m2, hm2, hm2_l, hm2_r, _⟩
  rw [hm2, bind_ok] at hhost
  rcases max_opt_u64_spec m2 os with ⟨m3, hm3, hm3_l, hm3_r, _⟩
  rw [hm3, bind_ok] at hhost
  rcases max_opt_u64_spec m3 reserved with ⟨m4, hm4, hm4_l, _, _⟩
  rw [hm4, bind_ok] at hhost
  have hlt_of_le : ∀ (next : Std.U64), inst.next_constraint_id = some next →
      ∀ (x : Std.U64), (∃ m, m4 = some m ∧ x.val ≤ m.val) → x.val < next.val := by
    rintro next hnext x ⟨m, rfl, hxm⟩
    simp only [lift, bind_ok] at hhost
    have hinst := ok_eq_ok_iff.mp hhost; injection hinst with hinst
    have hca : U64.checked_add m 1#u64 = some next :=
      (congrArg instance.Instance.next_constraint_id hinst).trans hnext
    have hadd := u64_checked_add_one_eq_some hca
    omega
  refine
    { obj_vars := (check_linear_variables_iff ..).mp hr0
      fv_vars := (check_fixed_values_iff ..).mp hr1
      deps_wf := (check_dependencies_iff ..).mp hr2
      cons_vars := (check_constraints_variables_iff ..).mp hr3
      ind_vars := (check_indicators_variables_iff ..).mp hr4
      oh_vars := (check_one_hots_variables_iff ..).mp hr5
      sos1_vars := (check_sos1s_variables_iff ..).mp hr6
      obj_unfixed := huf0, cons_unfixed := huf1, ind_unfixed := huf2
      oh_unfixed := huf3, sos1_unfixed := huf4
      obj_nodep := hnd0, cons_nodep := hnd1, ind_nodep := hnd2
      oh_nodep := hnd3, sos1_nodep := hnd4
      disj_ind_cons := hdj_ic, disj_oh_cons := hdj_oc, disj_oh_ind := hdj_oi
      disj_sos1_cons := hdj_sc, disj_sos1_ind := hdj_si, disj_sos1_oh := hdj_so
      next_id_bound := fun next hnext => ?_ }
  refine ⟨fun p hp => ?_, fun p hp => ?_, fun p hp => ?_, fun p hp => ?_⟩
  · cases hoc : oc with
    | none => rw [hoc_none hoc] at hp; cases hp
    | some kc =>
      have hp_le := hoc_some kc hoc p hp
      rcases hm1_l kc hoc with ⟨u1, hu1, h1⟩
      rcases hm2_l u1 hu1 with ⟨u2, hu2, h2⟩
      rcases hm3_l u2 hu2 with ⟨u3, hu3, h3⟩
      rcases hm4_l u3 hu3 with ⟨u4, hu4, h4⟩
      exact hlt_of_le next hnext p.1 ⟨u4, hu4, by omega⟩
  · cases hoi : oi with
    | none => rw [hoi_none hoi] at hp; cases hp
    | some ki =>
      have hp_le := hoi_some ki hoi p hp
      rcases hm1_r ki hoi with ⟨u1, hu1, h1⟩
      rcases hm2_l u1 hu1 with ⟨u2, hu2, h2⟩
      rcases hm3_l u2 hu2 with ⟨u3, hu3, h3⟩
      rcases hm4_l u3 hu3 with ⟨u4, hu4, h4⟩
      exact hlt_of_le next hnext p.1 ⟨u4, hu4, by omega⟩
  · cases hoo : oo with
    | none => rw [hoo_none hoo] at hp; cases hp
    | some ko =>
      have hp_le := hoo_some ko hoo p hp
      rcases hm2_r ko hoo with ⟨u2, hu2, h2⟩
      rcases hm3_l u2 hu2 with ⟨u3, hu3, h3⟩
      rcases hm4_l u3 hu3 with ⟨u4, hu4, h4⟩
      exact hlt_of_le next hnext p.1 ⟨u4, hu4, by omega⟩
  · cases hos : os with
    | none => rw [hos_none hos] at hp; cases hp
    | some ks =>
      have hp_le := hos_some ks hos p hp
      rcases hm3_r ks hos with ⟨u3, hu3, h3⟩
      rcases hm4_l u3 hu3 with ⟨u4, hu4, h4⟩
      exact hlt_of_le next hnext p.1 ⟨u4, hu4, by omega⟩

/-- Construct `∃ reserved, Instance::from_full_parts ... reserved = ok (.Ok inst)`
from `HostInvariants inst` using a closed-form `reserved` witness. -/
theorem hostInvariants_to_from_full_parts {inst : instance.Instance ℚ}
    (hi : HostInvariants inst) :
    ∃ reserved,
      instance.Instance.from_full_parts ratScalar
        inst.sense inst.objective inst.decision_variables inst.fixed_values
        inst.dependencies inst.constraints inst.indicator_constraints
        inst.one_hot_constraints inst.sos1_constraints reserved =
      ok (.Ok inst) := by
  -- Pick closed-form `reserved` matching `inst.next_constraint_id`:
  have hex_res : ∃ reserved : Option Std.U64,
      ∀ (m3 : Option Std.U64),
        (∀ x, m3 = some x → ∀ next, inst.next_constraint_id = some next → x.val < next.val) →
        ∃ m4, instance.max_opt_u64 m3 reserved = ok m4 ∧
          (match m4 with | none => some 0#u64 | some m => U64.checked_add m 1#u64) =
            inst.next_constraint_id := by
    cases hnid : inst.next_constraint_id with
    | none =>
      refine ⟨some u64MaxVal, fun m3 _ => ?_⟩
      refine ⟨some u64MaxVal, ?_, u64_checked_add_one_max⟩
      exact max_opt_u64_le_right m3 u64MaxVal (fun x _ => by
        have hx : x.val < 2 ^ 64 := x.hBounds
        have hm : u64MaxVal.val = 2 ^ 64 - 1 := u64MaxVal_val
        omega)
    | some next =>
      by_cases h0 : next.val = 0
      · refine ⟨none, fun m3 hm3 => ?_⟩
        cases hm3' : m3 with
        | some x =>
          have hlt := hm3 x hm3' next rfl
          omega
        | none =>
          refine ⟨none, rfl, ?_⟩
          have hne : next = 0#u64 := UScalar.eq_of_val_eq (by simpa using h0)
          rw [hne]
      · set r : Std.U64 := ⟨BitVec.ofNat 64 (next.val - 1)⟩
        have hr_val : r.val = next.val - 1 := by
          change (BitVec.ofNat 64 (next.val - 1)).toNat = next.val - 1
          rw [BitVec.toNat_ofNat]
          have hnb : next.val < 2 ^ 64 := next.hBounds
          exact Nat.mod_eq_of_lt (by omega)
        refine ⟨some r, fun m3 hm3 => ?_⟩
        refine ⟨some r, max_opt_u64_le_right m3 r (fun x hx => by
          have := hm3 x hx next rfl; omega), ?_⟩
        have hnb : next.val < 2 ^ 64 := next.hBounds
        rcases u64_checked_add_one_of_lt r (by omega) with ⟨n', hn'_eq, hn'_val⟩
        dsimp only
        rw [hn'_eq]
        congr 1
        exact UScalar.eq_of_val_eq (by omega)
  rcases hex_res with ⟨reserved, hres⟩
  refine ⟨reserved, ?_⟩
  unfold instance.Instance.from_full_parts
  rw [(check_linear_variables_iff ..).mpr hi.obj_vars]; simp only [try_branch_ok, bind_ok]
  rw [(check_fixed_values_iff ..).mpr hi.fv_vars]; simp only [try_branch_ok, bind_ok]
  rw [(check_dependencies_iff ..).mpr hi.deps_wf]; simp only [try_branch_ok, bind_ok]
  rw [(check_constraints_variables_iff ..).mpr hi.cons_vars]; simp only [try_branch_ok, bind_ok]
  rw [(check_indicators_variables_iff ..).mpr hi.ind_vars]; simp only [try_branch_ok, bind_ok]
  rw [(check_one_hots_variables_iff ..).mpr hi.oh_vars]; simp only [try_branch_ok, bind_ok]
  rw [(check_sos1s_variables_iff ..).mpr hi.sos1_vars]; simp only [try_branch_ok, bind_ok]
  rw [(check_no_fixed_active_iff ..).mpr
    ⟨hi.obj_unfixed, hi.cons_unfixed, hi.ind_unfixed, hi.oh_unfixed, hi.sos1_unfixed⟩]
  simp only [bind_ok]
  rw [(check_no_deps_active_iff ..).mpr
    ⟨hi.obj_nodep, hi.cons_nodep, hi.ind_nodep, hi.oh_nodep, hi.sos1_nodep⟩]
  simp only [bind_ok]
  have hr9 : instance.check_disjoint_constraint_ids inst.constraints inst.indicator_constraints =
      ok (.Ok ()) := by
    unfold instance.check_disjoint_constraint_ids collections.OrderedMap.iter
    rw [bind_ok]
    exact (check_disjoint_constraint_ids_loop_iff ..).mpr hi.disj_ind_cons
  have hr10 : instance.check_disjoint_one_hot_ids inst.constraints inst.indicator_constraints
      inst.one_hot_constraints = ok (.Ok ()) := by
    unfold instance.check_disjoint_one_hot_ids collections.OrderedMap.iter
    rw [bind_ok]
    exact (check_disjoint_one_hot_ids_loop_iff ..).mpr ⟨hi.disj_oh_cons, hi.disj_oh_ind⟩
  have hr11 : instance.check_disjoint_sos1_ids inst.constraints inst.indicator_constraints
      inst.one_hot_constraints inst.sos1_constraints = ok (.Ok ()) := by
    unfold instance.check_disjoint_sos1_ids collections.OrderedMap.iter
    rw [bind_ok]
    exact (check_disjoint_sos1_ids_loop_iff ..).mpr ⟨hi.disj_sos1_cons, hi.disj_sos1_ind, hi.disj_sos1_oh⟩
  rw [hr9]; simp only [try_branch_ok, bind_ok]
  rw [hr10]; simp only [try_branch_ok, bind_ok]
  rw [hr11]; simp only [try_branch_ok, bind_ok]
  rcases orderedMap_last_key_spec id.ConstraintID.Insts.Ommx_coreIdIdKey
    constraintID_from_raw inst.constraints with ⟨oc, hoc_eq, _, _⟩
  rcases orderedMap_last_key_spec id.IndicatorConstraintID.Insts.Ommx_coreIdIdKey
    indicatorConstraintID_from_raw inst.indicator_constraints with ⟨oi, hoi_eq, _, _⟩
  rcases orderedMap_last_key_spec id.OneHotConstraintID.Insts.Ommx_coreIdIdKey
    oneHotConstraintID_from_raw inst.one_hot_constraints with ⟨oo, hoo_eq, _, _⟩
  rcases orderedMap_last_key_spec id.Sos1ConstraintID.Insts.Ommx_coreIdIdKey
    sos1ConstraintID_from_raw inst.sos1_constraints with ⟨os, hos_eq, _, _⟩
  have hoc_mem : ∀ x, oc = some x → ∃ c, (x, c) ∈ inst.constraints.entries := by
    intro x hx
    unfold collections.OrderedMap.last_key at hoc_eq
    rw [hx] at hoc_eq
    have hlast : (inst.constraints.entries.getLast?.map Prod.fst) = some x := by
      cases hgl : inst.constraints.entries.getLast? with
      | none => simp [hgl] at hoc_eq
      | some p =>
        simp only [hgl, constraintID_from_raw, bind_ok] at hoc_eq
        have := ok_eq_ok_iff.mp hoc_eq
        cases this; simp
    cases hgl : inst.constraints.entries.getLast? with
    | none => simp [hgl] at hlast
    | some p =>
      rw [hgl] at hlast; simp only [Option.map_some, Option.some.injEq] at hlast
      subst hlast
      exact ⟨p.2, List.mem_of_getLast? hgl⟩
  have hoi_mem : ∀ x, oi = some x → ∃ ic, (x, ic) ∈ inst.indicator_constraints.entries := by
    intro x hx
    unfold collections.OrderedMap.last_key at hoi_eq
    rw [hx] at hoi_eq
    cases hgl : inst.indicator_constraints.entries.getLast? with
    | none => simp [hgl] at hoi_eq
    | some p =>
      simp only [hgl, indicatorConstraintID_from_raw, bind_ok] at hoi_eq
      have := ok_eq_ok_iff.mp hoi_eq; cases this
      exact ⟨p.2, List.mem_of_getLast? hgl⟩
  have hoo_mem : ∀ x, oo = some x → ∃ oh, (x, oh) ∈ inst.one_hot_constraints.entries := by
    intro x hx
    unfold collections.OrderedMap.last_key at hoo_eq
    rw [hx] at hoo_eq
    cases hgl : inst.one_hot_constraints.entries.getLast? with
    | none => simp [hgl] at hoo_eq
    | some p =>
      simp only [hgl, oneHotConstraintID_from_raw, bind_ok] at hoo_eq
      have := ok_eq_ok_iff.mp hoo_eq; cases this
      exact ⟨p.2, List.mem_of_getLast? hgl⟩
  have hos_mem : ∀ x, os = some x → ∃ s, (x, s) ∈ inst.sos1_constraints.entries := by
    intro x hx
    unfold collections.OrderedMap.last_key at hos_eq
    rw [hx] at hos_eq
    cases hgl : inst.sos1_constraints.entries.getLast? with
    | none => simp [hgl] at hos_eq
    | some p =>
      simp only [hgl, sos1ConstraintID_from_raw, bind_ok] at hos_eq
      have := ok_eq_ok_iff.mp hos_eq; cases this
      exact ⟨p.2, List.mem_of_getLast? hgl⟩
  have hstep_bind : ∀ {α β : Type} (m : Result α) (v : α) (f : α → Result β),
      m = ok v → (do let x ← m; f x) = f v := by
    intro _ _ m v f hm; rw [hm, bind_ok]
  rw [hoc_eq, bind_ok]
  rw [hstep_bind _ oc _ (by cases oc <;> simp [constraintID_raw_id])]
  rw [hoi_eq, bind_ok]
  rw [hstep_bind _ oi _ (by cases oi <;> simp [indicatorConstraintID_raw_id])]
  rw [hoo_eq, bind_ok]
  rw [hstep_bind _ oo _ (by cases oo <;> simp [oneHotConstraintID_raw_id])]
  rw [hos_eq, bind_ok]
  rw [hstep_bind _ os _ (by cases os <;> simp [sos1ConstraintID_raw_id])]
  rcases max_opt_u64_spec oc oi with ⟨m1, hm1, _, _, hm1_or⟩
  rcases max_opt_u64_spec m1 oo with ⟨m2, hm2, _, _, hm2_or⟩
  rcases max_opt_u64_spec m2 os with ⟨m3, hm3, _, _, hm3_or⟩
  rw [hm1, bind_ok, hm2, bind_ok, hm3, bind_ok]
  have hm3_lt : ∀ x, m3 = some x → ∀ next, inst.next_constraint_id = some next → x.val < next.val := by
    intro x hx next hnext
    rcases hi.next_id_bound next hnext with ⟨hc, hind, hoh, hsos⟩
    rcases hm3_or x hx with hm2x | hosx
    · rcases hm2_or x hm2x with hm1x | hoox
      · rcases hm1_or x hm1x with hocx | hoix
        · rcases hoc_mem x hocx with ⟨c, hcm⟩; exact hc (x, c) hcm
        · rcases hoi_mem x hoix with ⟨ic, hicm⟩; exact hind (x, ic) hicm
      · rcases hoo_mem x hoox with ⟨oh, hohm⟩; exact hoh (x, oh) hohm
    · rcases hos_mem x hosx with ⟨s, hsm⟩; exact hsos (x, s) hsm
  rcases hres m3 hm3_lt with ⟨m4, hm4, hm4_eq⟩
  rw [hm4, bind_ok]
  cases m4 with
  | none =>
    cases inst; simp only at hm4_eq; rw [hm4_eq]
  | some m =>
    simp only [lift, bind_ok]
    cases inst; simp only at hm4_eq; rw [hm4_eq]

/-! ## Section 2: `convert_indicator_to_constraint` preserves `WellFormed` -/

private theorem neg_ref_loop_wf_vars
    (it : List (Std.U64 × ℚ)) (acc : collections.OrderedMap id.VariableID ℚ)
    (P : Std.U64 → Prop)
    (hit_wf : ∀ p ∈ it, p.2 ≠ 0 ∧ P p.1)
    (hacc_wf : ∀ p ∈ acc.entries, p.2 ≠ 0 ∧ P p.1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : linear.Linear.neg_ref_loop ratScalar it acc = ok out) :
    ∀ p ∈ out.entries, p.2 ≠ 0 ∧ P p.1 := by
  induction it generalizing acc with
  | nil =>
    unfold linear.Linear.neg_ref_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; subst this; exact hacc_wf
  | cons p tl ih =>
    rcases p with ⟨k, v⟩
    unfold linear.Linear.neg_ref_loop collections.MapIter.next
      collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, coeff_neg_ref_rat, bind_ok,
      uncurry_apply_pair] at hok
    have ⟨hv_ne, hPk⟩ := hit_wf (k, v) List.mem_cons_self
    apply ih ⟨(mapInsertList k (-v) acc.entries).2, _⟩
      (fun q hq => hit_wf q (List.mem_cons_of_mem _ hq)) ?_ hok
    intro q hq
    rcases (mapInsertList_mem_iff acc.sorted k (-v) q).mp hq with rfl | ⟨hq', _⟩
    · exact ⟨neg_ne_zero.mpr hv_ne, hPk⟩
    · exact hacc_wf q hq'

private theorem linear_neg_ref_wf_vars (f : linear.Linear ℚ) (P : Std.U64 → Prop)
    (hwf : WellFormedLinear f) (hP : ∀ p ∈ f.terms.entries, P p.1)
    {out : linear.Linear ℚ}
    (hok : linear.Linear.neg_ref ratScalar f = ok out) :
    WellFormedLinear out ∧ ∀ p ∈ out.terms.entries, P p.1 := by
  unfold linear.Linear.neg_ref collections.OrderedMap.new
    collections.OrderedMap.iter at hok
  simp only [bind_ok] at hok
  rcases bind_eq_ok hok with ⟨terms', ht, hok⟩
  simp only [ratScalar_neg_ref, bind_ok] at hok
  have := ok_eq_ok_iff.mp hok; subst this
  have h := neg_ref_loop_wf_vars f.terms.entries ⟨[], List.Pairwise.nil⟩ P
    (fun p hp => ⟨hwf p hp, hP p hp⟩) (fun _ h => by cases h) ht
  exact ⟨fun p hp => (h p hp).1, fun p hp => (h p hp).2⟩

private theorem merge_terms_loop_wf_vars
    (it : List (Std.U64 × ℚ)) (acc : collections.OrderedMap id.VariableID ℚ)
    (P : Std.U64 → Prop)
    (hit_wf : ∀ p ∈ it, p.2 ≠ 0 ∧ P p.1)
    (hacc_wf : ∀ p ∈ acc.entries, p.2 ≠ 0 ∧ P p.1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : linear.merge_terms_loop ratScalar it acc = ok (.Ok out)) :
    ∀ p ∈ out.entries, p.2 ≠ 0 ∧ P p.1 := by
  induction it generalizing acc with
  | nil =>
    unfold linear.merge_terms_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc_wf
  | cons p tl ih =>
    rcases p with ⟨k, v⟩
    unfold linear.merge_terms_loop collections.MapIter.next linear.merge_coeff
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have ⟨hv_ne, hPk⟩ := hit_wf (k, v) List.mem_cons_self
    cases hlu : mapLookup k acc.entries with
    | none =>
      rw [hlu] at hok
      have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone
          ratScalar.corecloneCloneInst v = ok v := coeff_clone_rat v
      rw [hcl] at hok
      simp only [try_branch_ok, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      apply ih ⟨(mapInsertList k v acc.entries).2, _⟩
        (fun q hq => hit_wf q (List.mem_cons_of_mem _ hq)) ?_ hok
      intro q hq
      rcases (mapInsertList_mem_iff acc.sorted k v q).mp hq with rfl | ⟨hq', _⟩
      · exact ⟨hv_ne, hPk⟩
      · exact hacc_wf q hq'
    | some old =>
      rw [hlu] at hok
      unfold coefficient.Coefficient.add_ref coefficient.Coefficient.classify at hok
      simp only [ratScalar_add_ref, ratScalar_is_finite, ↓reduceIte, ratScalar_is_zero,
        bind_ok] at hok
      by_cases hsum : old + v = 0
      · simp only [hsum, decide_true, ↓reduceIte, try_branch_ok, bind_ok] at hok
        unfold collections.OrderedMap.remove at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(mapRemoveList k acc.entries).2, _⟩
          (fun q hq => hit_wf q (List.mem_cons_of_mem _ hq)) ?_ hok
        intro q hq
        exact hacc_wf q ((mapRemoveList_mem_iff acc.sorted k q).mp hq).1
      · simp only [hsum, decide_false, Bool.false_eq_true, ↓reduceIte, try_branch_ok,
          bind_ok] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(mapInsertList k (old + v) acc.entries).2, _⟩
          (fun q hq => hit_wf q (List.mem_cons_of_mem _ hq)) ?_ hok
        intro q hq
        rcases (mapInsertList_mem_iff acc.sorted k (old + v) q).mp hq with rfl | ⟨hq', _⟩
        · exact ⟨hsum, hPk⟩
        · exact hacc_wf q hq'

private theorem linear_add_ref_wf_vars (lhs rhs : linear.Linear ℚ) (P : Std.U64 → Prop)
    (hl : WellFormedLinear lhs) (hr : WellFormedLinear rhs)
    (hPl : ∀ p ∈ lhs.terms.entries, P p.1) (hPr : ∀ p ∈ rhs.terms.entries, P p.1)
    {out : linear.Linear ℚ}
    (hok : linear.Linear.add_ref ratScalar lhs rhs = ok (.Ok out)) :
    WellFormedLinear out ∧ ∀ p ∈ out.terms.entries, P p.1 := by
  unfold linear.Linear.add_ref linear.merge_terms collections.OrderedMap.iter at hok
  simp only [ratScalar_add_ref, ratScalar_is_finite, ↓reduceIte, bind_ok] at hok
  have hcl : collections.OrderedMap.Insts.CoreCloneClone.clone
      id.VariableID.Insts.CoreCloneClone
      (coefficient.Coefficient.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
      lhs.terms = ok lhs.terms :=
    orderedMap_clone_eq_ok _ _ coeff_clone_rat lhs.terms
  rw [hcl, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨rm, hrm, hok⟩
  cases rm with
  | Err _ =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hok
    exact absurd (ok_eq_ok_iff.mp hok) (by simp)
  | Ok terms' =>
    simp only [try_branch_ok, bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h
    have hm := merge_terms_loop_wf_vars rhs.terms.entries lhs.terms P
      (fun p hp => ⟨hr p hp, hPr p hp⟩) (fun p hp => ⟨hl p hp, hPl p hp⟩) hrm
    exact ⟨fun p hp => (hm p hp).1, fun p hp => (hm p hp).2⟩

private theorem coeff_try_new_ne_zero {x c : ℚ}
    (h : coefficient.Coefficient.try_new ratScalar x = ok (.Ok c)) : c ≠ 0 := by
  unfold coefficient.Coefficient.try_new at h
  simp only [ratScalar_is_finite, ↓reduceIte, ratScalar_is_zero, bind_ok] at h
  by_cases hx : x = 0
  · simp [hx] at h
  · simp only [hx, decide_false, Bool.false_eq_true, ↓reduceIte] at h
    have := ok_eq_ok_iff.mp h; injection this with heq; subst heq; exact hx

private theorem big_m_shift_add_wf_vars (base : linear.Linear ℚ) (ind_var : id.VariableID)
    (c : ℚ) (hc : c ≠ 0) (shift_val : ℚ) (P : Std.U64 → Prop)
    (hbase_wf : WellFormedLinear base) (hbase_P : ∀ p ∈ base.terms.entries, P p.1)
    (hind_P : P ind_var)
    {yt wy sh out : linear.Linear ℚ}
    (hyt : linear.Linear.single_term ratScalar ind_var c = ok yt)
    (hwy : linear.Linear.add_ref ratScalar base yt = ok (.Ok wy))
    (hsh : linear.Linear.impl.constant ratScalar shift_val = ok (.Ok sh))
    (hout : linear.Linear.add_ref ratScalar wy sh = ok (.Ok out)) :
    WellFormedLinear out ∧ ∀ t ∈ out.terms.entries, P t.1 := by
  have hyt_eq : yt.terms.entries = [(ind_var, c)] := by
    unfold linear.Linear.single_term collections.OrderedMap.new collections.OrderedMap.insert at hyt
    simp only [variableID_raw_id, ratScalar_zero, bind_ok, uncurry_apply_pair] at hyt
    have := ok_eq_ok_iff.mp hyt; rw [← this]; rfl
  have ⟨hwy_wf, hwy_P⟩ := linear_add_ref_wf_vars base yt P hbase_wf
    (fun p hp => by rw [hyt_eq] at hp; simp at hp; rw [hp]; exact hc)
    hbase_P (fun p hp => by rw [hyt_eq] at hp; simp at hp; rw [hp]; exact hind_P) hwy
  have hsh_empty : sh.terms.entries = [] := by
    unfold linear.Linear.impl.constant collections.OrderedMap.new at hsh
    simp only [ratScalar_is_finite, ↓reduceIte, bind_ok] at hsh
    have := ok_eq_ok_iff.mp hsh; injection this with heq; rw [← heq]
  exact linear_add_ref_wf_vars wy sh P hwy_wf
    (fun p hp => by rw [hsh_empty] at hp; cases hp) hwy_P
    (fun p hp => by rw [hsh_empty] at hp; cases hp) hout

private theorem big_m_single_add_wf_vars (base : linear.Linear ℚ) (ind_var : id.VariableID)
    (c : ℚ) (hc : c ≠ 0) (P : Std.U64 → Prop)
    (hbase_wf : WellFormedLinear base) (hbase_P : ∀ p ∈ base.terms.entries, P p.1)
    (hind_P : P ind_var)
    {yt out : linear.Linear ℚ}
    (hyt : linear.Linear.single_term ratScalar ind_var c = ok yt)
    (hout : linear.Linear.add_ref ratScalar base yt = ok (.Ok out)) :
    WellFormedLinear out ∧ ∀ t ∈ out.terms.entries, P t.1 := by
  have hyt_eq : yt.terms.entries = [(ind_var, c)] := by
    unfold linear.Linear.single_term collections.OrderedMap.new collections.OrderedMap.insert at hyt
    simp only [variableID_raw_id, ratScalar_zero, bind_ok, uncurry_apply_pair] at hyt
    have := ok_eq_ok_iff.mp hyt; rw [← this]; rfl
  exact linear_add_ref_wf_vars base yt P hbase_wf
    (fun p hp => by rw [hyt_eq] at hp; simp at hp; rw [hp]; exact hc)
    hbase_P (fun p hp => by rw [hyt_eq] at hp; simp at hp; rw [hp]; exact hind_P) hout

private theorem plan_indicator_conversion_wf
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    {indicator_id : id.IndicatorConstraintID}
    {gen : alloc.vec.Vec (constraint.Constraint ℚ)}
    (hplan : instance.Instance.plan_indicator_conversion ratScalar inst indicator_id = ok (.Ok gen)) :
    ∃ ic, (indicator_id, ic) ∈ inst.indicator_constraints.entries ∧
      ∀ c ∈ gen.val,
        WellFormedLinear c.function ∧
        ∀ t ∈ c.function.terms.entries,
          t.1 = ic.indicator_variable ∨ ∃ v, (t.1, v) ∈ ic.function.terms.entries := by
  unfold instance.Instance.plan_indicator_conversion collections.OrderedMap.get at hplan
  simp only [indicatorConstraintID_raw_id, bind_ok] at hplan
  cases hic : mapLookup indicator_id inst.indicator_constraints.entries with
  | none => rw [hic] at hplan; cases ok_eq_ok_iff.mp hplan
  | some ic =>
    rw [hic] at hplan
    have hic_mem := (mapLookup_eq_some_iff inst.indicator_constraints.sorted indicator_id ic).mp hic
    have hic_wf : WellFormedLinear ic.function := hwf.2.2.2.1 (indicator_id, ic) hic_mem
    let P : Std.U64 → Prop :=
      fun v => v = ic.indicator_variable ∨ ∃ c, (v, c) ∈ ic.function.terms.entries
    have hP_ic : ∀ p ∈ ic.function.terms.entries, P p.1 := fun p hp => Or.inr ⟨p.2, hp⟩
    have hP_ind : P ic.indicator_variable := Or.inl rfl
    refine ⟨ic, hic_mem, ?_⟩
    unfold indicator.IndicatorConstraint.impl.function indicator.IndicatorConstraint.impl.equality
      indicator.IndicatorConstraint.impl.indicator_variable
      indicator.IndicatorConstraint.impl.trigger_value
      linear.Linear.impl.terms at hplan
    simp only [bind_ok] at hplan
    rcases bind_eq_ok hplan with ⟨rkind, _, hplan⟩
    cases rkind with
    | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hplan; cases ok_eq_ok_iff.mp hplan
    | Ok _ =>
    simp only [try_branch_ok, bind_ok] at hplan
    rcases bind_eq_ok hplan with ⟨rfb, _, hplan⟩
    cases rfb with
    | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
    | Ok fb =>
    unfold bound.Bound.impl.upper at hplan
    simp only [ratScalar_zero, bind_ok] at hplan
    cases hu : fb.upper with
    | none => rw [hu] at hplan; simp only [bind_ok] at hplan; cases ok_eq_ok_iff.mp hplan
    | some u =>
    rw [hu] at hplan
    simp only [bind_ok, ratScalar_lt_ref] at hplan
    by_cases hu_pos : (0 : ℚ) < u
    · simp only [hu_pos, decide_true, ↓reduceIte, ratScalar_clone, bind_ok] at hplan
      rcases bind_eq_ok hplan with ⟨ru, hru, hplan⟩
      cases ru with
      | Err _ => cases ok_eq_ok_iff.mp hplan
      | Ok c1 =>
      have hc1 : c1 ≠ 0 := coeff_try_new_ne_zero hru
      cases heq : ic.equality with
      | LessThanOrEqualToZero =>
        rw [heq] at hplan
        cases htr : ic.trigger_value with
        | Zero =>
          rw [htr] at hplan
          simp only [coeff_neg_ref_rat, bind_ok] at hplan
          rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
          rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
          cases r4 with
          | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
          | Ok f =>
            unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
            simp only [bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨g1, hpush, hplan⟩
            have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
            intro c hc
            rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hc
            rcases hc with h0 | rfl
            · simp [alloc.vec.Vec.with_capacity] at h0
            · exact big_m_single_add_wf_vars ic.function ic.indicator_variable (-c1)
                (neg_ne_zero.mpr hc1) P hic_wf hP_ic hP_ind hyt hr4
        | One =>
          rw [htr] at hplan
          have hcl1 : coefficient.Coefficient.Insts.CoreCloneClone.clone
              ratScalar.corecloneCloneInst c1 = ok c1 := coeff_clone_rat c1
          simp only [hcl1, bind_ok] at hplan
          rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
          rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
          cases r4 with
          | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
          | Ok f =>
            simp only [coeff_neg_ref_rat, bind_ok] at hplan
            unfold coefficient.Coefficient.into_inner at hplan
            simp only [bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
            cases r5 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok c5 =>
            rcases bind_eq_ok hplan with ⟨r6, hr6, hplan⟩
            cases r6 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f1 =>
              unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨g1, hpush, hplan⟩
              have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
              intro c hc
              rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hc
              rcases hc with h0 | rfl
              · simp [alloc.vec.Vec.with_capacity] at h0
              · exact big_m_shift_add_wf_vars ic.function ic.indicator_variable c1 hc1 (-c1)
                  P hic_wf hP_ic hP_ind hyt hr4 hr5 hr6
      | EqualToZero =>
        rw [heq] at hplan
        simp only [bound.Bound.impl.lower] at hplan
        cases hl : fb.lower with
        | none => rw [hl] at hplan; simp only [bind_ok] at hplan; cases ok_eq_ok_iff.mp hplan
        | some l1 =>
        rw [hl] at hplan
        simp only [bind_ok] at hplan
        by_cases hl_neg : l1 < (0 : ℚ)
        · simp only [hl_neg, decide_true, ↓reduceIte] at hplan
          rcases bind_eq_ok hplan with ⟨rl, hrl, hplan⟩
          cases rl with
          | Err _ => cases ok_eq_ok_iff.mp hplan
          | Ok c2 =>
          have hc2 : c2 ≠ 0 := coeff_try_new_ne_zero hrl
          cases htr : ic.trigger_value with
          | Zero =>
            rw [htr] at hplan
            simp only [coeff_neg_ref_rat, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
            rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
            cases r4 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f =>
              unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨g1, hpush1, hplan⟩
              rcases bind_eq_ok hplan with ⟨neg_f, hneg_f, hplan⟩
              rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
              rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
              cases r5 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok f1 =>
                rcases bind_eq_ok hplan with ⟨g2, hpush2, hplan⟩
                have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
                have ⟨hneg_wf, hneg_P⟩ := linear_neg_ref_wf_vars ic.function P hic_wf hP_ic hneg_f
                intro c hc
                rw [vec_push_eq_ok hpush2, List.mem_append, List.mem_singleton] at hc
                rcases hc with h1 | rfl
                · rw [vec_push_eq_ok hpush1, List.mem_append, List.mem_singleton] at h1
                  rcases h1 with h0 | rfl
                  · simp [alloc.vec.Vec.with_capacity] at h0
                  · exact big_m_single_add_wf_vars ic.function ic.indicator_variable (-c1)
                      (neg_ne_zero.mpr hc1) P hic_wf hP_ic hP_ind hyt hr4
                · exact big_m_single_add_wf_vars neg_f ic.indicator_variable c2 hc2 P
                    hneg_wf hneg_P hP_ind hyt1 hr5
          | One =>
            rw [htr] at hplan
            have hcl1 : coefficient.Coefficient.Insts.CoreCloneClone.clone
                ratScalar.corecloneCloneInst c1 = ok c1 := coeff_clone_rat c1
            simp only [hcl1, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
            rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
            cases r4 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f =>
              simp only [coeff_neg_ref_rat, bind_ok] at hplan
              unfold coefficient.Coefficient.into_inner at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
              cases r5 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok c5 =>
              rcases bind_eq_ok hplan with ⟨r6, hr6, hplan⟩
              cases r6 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok f1 =>
                unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                simp only [bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨g1, hpush1, hplan⟩
                rcases bind_eq_ok hplan with ⟨neg_f, hneg_f, hplan⟩
                rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
                rcases bind_eq_ok hplan with ⟨r7, hr7, hplan⟩
                cases r7 with
                | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
                | Ok f2 =>
                  rcases bind_eq_ok hplan with ⟨r8, hr8, hplan⟩
                  cases r8 with
                  | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
                  | Ok c8 =>
                  rcases bind_eq_ok hplan with ⟨r9, hr9, hplan⟩
                  cases r9 with
                  | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
                  | Ok f3 =>
                    rcases bind_eq_ok hplan with ⟨g2, hpush2, hplan⟩
                    have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
                    have ⟨hneg_wf, hneg_P⟩ := linear_neg_ref_wf_vars ic.function P hic_wf hP_ic hneg_f
                    intro c hc
                    rw [vec_push_eq_ok hpush2, List.mem_append, List.mem_singleton] at hc
                    rcases hc with h1 | rfl
                    · rw [vec_push_eq_ok hpush1, List.mem_append, List.mem_singleton] at h1
                      rcases h1 with h0 | rfl
                      · simp [alloc.vec.Vec.with_capacity] at h0
                      · exact big_m_shift_add_wf_vars ic.function ic.indicator_variable c1 hc1 (-c1)
                          P hic_wf hP_ic hP_ind hyt hr4 hr5 hr6
                    · exact big_m_shift_add_wf_vars neg_f ic.indicator_variable (-c2)
                        (neg_ne_zero.mpr hc2) c2 P hneg_wf hneg_P hP_ind hyt1 hr7 hr8 hr9
        · simp only [hl_neg, decide_false, Bool.false_eq_true, ↓reduceIte] at hplan
          cases htr : ic.trigger_value with
          | Zero =>
            rw [htr] at hplan
            simp only [coeff_neg_ref_rat, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
            rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
            cases r4 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f =>
              unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨g1, hpush, hplan⟩
              have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
              intro c hc
              rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hc
              rcases hc with h0 | rfl
              · simp [alloc.vec.Vec.with_capacity] at h0
              · exact big_m_single_add_wf_vars ic.function ic.indicator_variable (-c1)
                  (neg_ne_zero.mpr hc1) P hic_wf hP_ic hP_ind hyt hr4
          | One =>
            rw [htr] at hplan
            have hcl1 : coefficient.Coefficient.Insts.CoreCloneClone.clone
                ratScalar.corecloneCloneInst c1 = ok c1 := coeff_clone_rat c1
            simp only [hcl1, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
            rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
            cases r4 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f =>
              simp only [coeff_neg_ref_rat, bind_ok] at hplan
              unfold coefficient.Coefficient.into_inner at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
              cases r5 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok c5 =>
              rcases bind_eq_ok hplan with ⟨r6, hr6, hplan⟩
              cases r6 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok f1 =>
                unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                simp only [bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨g1, hpush, hplan⟩
                have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
                intro c hc
                rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hc
                rcases hc with h0 | rfl
                · simp [alloc.vec.Vec.with_capacity] at h0
                · exact big_m_shift_add_wf_vars ic.function ic.indicator_variable c1 hc1 (-c1)
                    P hic_wf hP_ic hP_ind hyt hr4 hr5 hr6
    · simp only [hu_pos, decide_false, Bool.false_eq_true, ↓reduceIte] at hplan
      cases heq : ic.equality with
      | LessThanOrEqualToZero =>
        rw [heq] at hplan
        have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
        intro c hc; simp [alloc.vec.Vec.with_capacity] at hc
      | EqualToZero =>
        rw [heq] at hplan
        simp only [bound.Bound.impl.lower] at hplan
        cases hl : fb.lower with
        | none => rw [hl] at hplan; simp only [bind_ok] at hplan; cases ok_eq_ok_iff.mp hplan
        | some l1 =>
        rw [hl] at hplan
        simp only [bind_ok] at hplan
        by_cases hl_neg : l1 < (0 : ℚ)
        · simp only [hl_neg, decide_true, ↓reduceIte, ratScalar_clone, bind_ok] at hplan
          rcases bind_eq_ok hplan with ⟨rl, hrl, hplan⟩
          cases rl with
          | Err _ => cases ok_eq_ok_iff.mp hplan
          | Ok c2 =>
          have hc2 : c2 ≠ 0 := coeff_try_new_ne_zero hrl
          rcases bind_eq_ok hplan with ⟨neg_f, hneg_f, hplan⟩
          have ⟨hneg_wf, hneg_P⟩ := linear_neg_ref_wf_vars ic.function P hic_wf hP_ic hneg_f
          cases htr : ic.trigger_value with
          | Zero =>
            rw [htr] at hplan
            rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
            rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
            cases r4 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f =>
              unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨g1, hpush, hplan⟩
              have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
              intro c hc
              rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hc
              rcases hc with h0 | rfl
              · simp [alloc.vec.Vec.with_capacity] at h0
              · exact big_m_single_add_wf_vars neg_f ic.indicator_variable c2 hc2 P
                  hneg_wf hneg_P hP_ind hyt hr4
          | One =>
            rw [htr] at hplan
            simp only [coeff_neg_ref_rat, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
            rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
            cases r4 with
            | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
            | Ok f =>
              unfold coefficient.Coefficient.into_inner at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
              cases r5 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok c5 =>
              rcases bind_eq_ok hplan with ⟨r6, hr6, hplan⟩
              cases r6 with
              | Err _ => rcases bind_eq_ok hplan with ⟨_, _, hplan⟩; cases ok_eq_ok_iff.mp hplan
              | Ok f1 =>
                unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                simp only [bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨g1, hpush, hplan⟩
                have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
                intro c hc
                rw [vec_push_eq_ok hpush, List.mem_append, List.mem_singleton] at hc
                rcases hc with h0 | rfl
                · simp [alloc.vec.Vec.with_capacity] at h0
                · exact big_m_shift_add_wf_vars neg_f ic.indicator_variable (-c2)
                    (neg_ne_zero.mpr hc2) c2 P hneg_wf hneg_P hP_ind hyt hr4 hr5 hr6
        · simp only [hl_neg, decide_false, Bool.false_eq_true, ↓reduceIte] at hplan
          have hgen := ok_eq_ok_iff.mp hplan; injection hgen with h; subst h
          intro c hc; simp [alloc.vec.Vec.with_capacity] at hc

private theorem apply_indicator_plan_loop_wf
    (indicator_id : id.IndicatorConstraintID)
    (gen : alloc.vec.Vec (constraint.Constraint ℚ))
    (hgen_wf : ∀ c ∈ gen.val, WellFormedLinear c.function)
    (P : Std.U64 → Prop)
    (hgen_P : ∀ c ∈ gen.val, ∀ t ∈ c.function.terms.entries, P t.1)
    (inst : instance.Instance ℚ) (hwf : WellFormed inst) (hi : HostInvariants inst)
    (hP_vars : ∀ v, P v → ∃ dv, (v, dv) ∈ inst.decision_variables.entries)
    (hP_unfixed : ∀ v, P v → ∀ fv, (v, fv) ∉ inst.fixed_values.entries)
    (hP_nodep : ∀ v, P v → ∀ d, (v, d) ∉ inst.dependencies.entries)
    (new_ids : alloc.vec.Vec id.ConstraintID) (i : Usize) (_ : i.val ≤ gen.val.length)
    {out_res : core.result.Result (indicator.IndicatorConstraint ℚ × alloc.vec.Vec id.ConstraintID)
      instance.IndicatorConversionError}
    {s : constraint.Sense} {obj : linear.Linear ℚ}
    {dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)}
    {fvs : collections.OrderedMap id.VariableID ℚ}
    {deps : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    {cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {inds : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ)}
    {ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint}
    {nid : Option Std.U64}
    (hok : instance.Instance.apply_indicator_plan_loop ratScalar inst indicator_id gen new_ids i =
      ok (out_res, s, obj, dvs, fvs, deps, cons, inds, ohs, sos1s, nid)) :
    ∀ removed ids, out_res = .Ok (removed, ids) →
      WellFormed
        { sense := s, objective := obj, decision_variables := dvs, fixed_values := fvs,
          dependencies := deps, constraints := cons, indicator_constraints := inds,
          one_hot_constraints := ohs, sos1_constraints := sos1s, next_constraint_id := nid } := by
  intro removed ids hids
  unfold instance.Instance.apply_indicator_plan_loop at hok
  by_cases hlt : i.val < gen.val.length
  · have hlt' : i < alloc.vec.Vec.len gen := by
      rw [UScalar.lt_equiv]; simpa [alloc.vec.Vec.len] using hlt
    rw [if_pos hlt'] at hok
    cases hnid : inst.next_constraint_id with
    | none =>
      rw [hnid] at hok; simp only at hok
      have := Prod.mk.inj (ok_eq_ok_iff.mp hok); rw [hids] at this; cases this.1
    | some raw_id =>
      rw [hnid] at hok; simp only [lift, bind_ok] at hok
      have hidx := vec_index_eq_ok gen i hlt
      unfold id.ConstraintID.new at hok
      rw [bind_ok, hidx, bind_ok] at hok
      set c_cur := gen.val[i.val]
      have hc_mem : c_cur ∈ gen.val := List.getElem_mem hlt
      have hcl : constraint.Constraint.Insts.CoreCloneClone.clone
          ratScalar.corecloneCloneInst c_cur = ok c_cur := constraint_clone_eq_ok c_cur
      rw [show gen.val[i.val] = c_cur from rfl, hcl, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨new_ids1, _, hok⟩
      rcases usize_add_one_eq_ok i hlt gen.property with ⟨i1, hi1_eq, hi1_val⟩
      rw [hi1_eq, bind_ok] at hok
      set next1 := U64.checked_add raw_id 1#u64
      set cons1 : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
        ⟨(mapInsertList raw_id c_cur inst.constraints.entries).2, _⟩
      set inst1 : instance.Instance ℚ :=
        { inst with constraints := cons1, next_constraint_id := next1 }
      have hcons1_mem : ∀ p, p ∈ cons1.entries ↔
          p = (raw_id, c_cur) ∨ p ∈ inst.constraints.entries ∧ p.1 ≠ raw_id :=
        fun p => mapInsertList_mem_iff inst.constraints.sorted raw_id c_cur p
      have ⟨hc_lt, hind_lt, hoh_lt, hsos_lt⟩ := hi.next_id_bound raw_id hnid
      have hhi1 : HostInvariants inst1 :=
        { obj_vars := hi.obj_vars, fv_vars := hi.fv_vars, deps_wf := hi.deps_wf
          cons_vars := fun p hp t ht => by
            rcases (hcons1_mem p).mp hp with rfl | ⟨hp', _⟩
            · exact hP_vars t.1 (hgen_P c_cur hc_mem t ht)
            · exact hi.cons_vars p hp' t ht
          ind_vars := hi.ind_vars, oh_vars := hi.oh_vars, sos1_vars := hi.sos1_vars
          obj_unfixed := hi.obj_unfixed
          cons_unfixed := fun p hp t ht v => by
            rcases (hcons1_mem p).mp hp with rfl | ⟨hp', _⟩
            · exact hP_unfixed t.1 (hgen_P c_cur hc_mem t ht) v
            · exact hi.cons_unfixed p hp' t ht v
          ind_unfixed := hi.ind_unfixed, oh_unfixed := hi.oh_unfixed, sos1_unfixed := hi.sos1_unfixed
          obj_nodep := hi.obj_nodep
          cons_nodep := fun p hp t ht d => by
            rcases (hcons1_mem p).mp hp with rfl | ⟨hp', _⟩
            · exact hP_nodep t.1 (hgen_P c_cur hc_mem t ht) d
            · exact hi.cons_nodep p hp' t ht d
          ind_nodep := hi.ind_nodep, oh_nodep := hi.oh_nodep, sos1_nodep := hi.sos1_nodep
          disj_ind_cons := fun p hp c hc => by
            rcases (hcons1_mem (p.1, c)).mp hc with heq | ⟨hc', _⟩
            · have heq' : p.1 = raw_id := congrArg Prod.fst heq
              have hlt' := hind_lt p hp; rw [heq'] at hlt'; exact Nat.lt_irrefl _ hlt'
            · exact hi.disj_ind_cons p hp c hc'
          disj_oh_cons := fun p hp c hc => by
            rcases (hcons1_mem (p.1, c)).mp hc with heq | ⟨hc', _⟩
            · have heq' : p.1 = raw_id := congrArg Prod.fst heq
              have hlt' := hoh_lt p hp; rw [heq'] at hlt'; exact Nat.lt_irrefl _ hlt'
            · exact hi.disj_oh_cons p hp c hc'
          disj_oh_ind := hi.disj_oh_ind
          disj_sos1_cons := fun p hp c hc => by
            rcases (hcons1_mem (p.1, c)).mp hc with heq | ⟨hc', _⟩
            · have heq' : p.1 = raw_id := congrArg Prod.fst heq
              have hlt' := hsos_lt p hp; rw [heq'] at hlt'; exact Nat.lt_irrefl _ hlt'
            · exact hi.disj_sos1_cons p hp c hc'
          disj_sos1_ind := hi.disj_sos1_ind, disj_sos1_oh := hi.disj_sos1_oh
          next_id_bound := fun nxt hnxt => by
            have hadd := u64_checked_add_one_eq_some hnxt
            refine ⟨fun p hp => ?_, fun p hp => by have := hind_lt p hp; omega,
              fun p hp => by have := hoh_lt p hp; omega,
              fun p hp => by have := hsos_lt p hp; omega⟩
            rcases (hcons1_mem p).mp hp with rfl | ⟨hp', _⟩
            · dsimp only; omega
            · have := hc_lt p hp'; omega }
      have hwf1 : WellFormed inst1 :=
        ⟨hwf.1, hwf.2.1,
         fun p hp => by
           rcases (hcons1_mem p).mp hp with rfl | ⟨hp', _⟩
           · exact hgen_wf c_cur hc_mem
           · exact hwf.2.2.1 p hp',
         hwf.2.2.2.1, hwf.2.2.2.2.1, hwf.2.2.2.2.2.1,
         hostInvariants_to_from_full_parts hhi1, hwf.2.2.2.2.2.2.2⟩
      exact apply_indicator_plan_loop_wf indicator_id gen hgen_wf P hgen_P inst1 hwf1 hhi1
        hP_vars hP_unfixed hP_nodep new_ids1 i1 (by omega) hok removed ids hids
  · have hnot : ¬ (i < alloc.vec.Vec.len gen) := by
      rw [UScalar.lt_equiv]; simpa [alloc.vec.Vec.len] using hlt
    rw [if_neg hnot] at hok
    unfold collections.OrderedMap.remove at hok
    simp only [indicatorConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hrem : (mapRemoveList indicator_id inst.indicator_constraints.entries).1 with
    | none =>
      rw [hrem] at hok
      have := Prod.mk.inj (ok_eq_ok_iff.mp hok); rw [hids] at this; cases this.1
    | some rem_ic =>
      rw [hrem] at hok
      have htuple := ok_eq_ok_iff.mp hok
      rcases Prod.mk.inj htuple with ⟨_, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hs_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨ho_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hdv_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hfv_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hdep_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hcons_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hind_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hoh_eq, hrest⟩
      rcases Prod.mk.inj hrest with ⟨hsos_eq, hnid_eq⟩
      subst hs_eq ho_eq hdv_eq hfv_eq hdep_eq hcons_eq hoh_eq hsos_eq hnid_eq
      have hsub : ∀ p, p ∈ inds.entries → p ∈ inst.indicator_constraints.entries := by
        intro p hp
        rw [← hind_eq] at hp
        exact ((mapRemoveList_mem_iff inst.indicator_constraints.sorted indicator_id p).mp hp).1
      have hi_after : HostInvariants { inst with indicator_constraints := inds } :=
        { obj_vars := hi.obj_vars, fv_vars := hi.fv_vars, deps_wf := hi.deps_wf
          cons_vars := hi.cons_vars
          ind_vars := fun p hp => hi.ind_vars p (hsub p hp)
          oh_vars := hi.oh_vars, sos1_vars := hi.sos1_vars
          obj_unfixed := hi.obj_unfixed, cons_unfixed := hi.cons_unfixed
          ind_unfixed := fun p hp => hi.ind_unfixed p (hsub p hp)
          oh_unfixed := hi.oh_unfixed, sos1_unfixed := hi.sos1_unfixed
          obj_nodep := hi.obj_nodep, cons_nodep := hi.cons_nodep
          ind_nodep := fun p hp => hi.ind_nodep p (hsub p hp)
          oh_nodep := hi.oh_nodep, sos1_nodep := hi.sos1_nodep
          disj_ind_cons := fun p hp => hi.disj_ind_cons p (hsub p hp)
          disj_oh_cons := hi.disj_oh_cons
          disj_oh_ind := fun p hp ic' hic' => hi.disj_oh_ind p hp ic' (hsub _ hic')
          disj_sos1_cons := hi.disj_sos1_cons
          disj_sos1_ind := fun p hp ic' hic' => hi.disj_sos1_ind p hp ic' (hsub _ hic')
          disj_sos1_oh := hi.disj_sos1_oh
          next_id_bound := fun nxt hnxt =>
            let ⟨h1, h2, h3, h4⟩ := hi.next_id_bound nxt hnxt
            ⟨h1, fun p hp => h2 p (hsub p hp), h3, h4⟩ }
      exact ⟨hwf.1, hwf.2.1, hwf.2.2.1,
        fun p hp => hwf.2.2.2.1 p (hsub p hp),
        hwf.2.2.2.2.1, hwf.2.2.2.2.2.1,
        hostInvariants_to_from_full_parts hi_after, hwf.2.2.2.2.2.2.2⟩
termination_by gen.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

/-- Extracted `Instance::convert_indicator_to_constraint` preserves `WellFormed`. -/
theorem convert_indicator_preserves_wellFormed
    {inst inst_after : instance.Instance ℚ} (hwf : WellFormed inst)
    {indicator_id : id.IndicatorConstraintID}
    {removed : indicator.IndicatorConstraint ℚ}
    {new_ids : alloc.vec.Vec id.ConstraintID}
    (hconv : instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Ok (removed, new_ids), inst_after)) :
    WellFormed inst_after := by
  have hi := wellFormed_to_hostInvariants hwf
  unfold instance.Instance.convert_indicator_to_constraint at hconv
  rcases bind_eq_ok hconv with ⟨rplan, hrplan, hconv⟩
  cases rplan with
  | Err _ =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hconv
    cases (Prod.mk.inj (ok_eq_ok_iff.mp hconv)).1
  | Ok gen =>
    simp only [try_branch_ok, bind_ok] at hconv
    rcases plan_indicator_conversion_wf hwf hrplan with ⟨ic, hic_mem, hgen_spec⟩
    rcases bind_eq_ok hconv with ⟨radv, _, hconv⟩
    cases radv with
    | Err _ =>
      simp only [try_branch_err, bind_ok, from_residual_same] at hconv
      cases (Prod.mk.inj (ok_eq_ok_iff.mp hconv)).1
    | Ok _ =>
      simp only [try_branch_ok, bind_ok] at hconv
      unfold instance.Instance.apply_indicator_plan at hconv
      rcases bind_eq_ok hconv with ⟨tup, hloop, hconv⟩
      rcases tup with ⟨lres, s, obj, dvs, fvs, deps, cons, inds, ohs, sos1s, nid⟩
      simp only [uncurry_apply_pair] at hconv
      have hpair := Prod.mk.inj (ok_eq_ok_iff.mp hconv)
      have hlres_eq : lres = .Ok (removed, new_ids) := hpair.1
      have hinst_eq := hpair.2
      subst hinst_eq
      let P : Std.U64 → Prop :=
        fun v => v = ic.indicator_variable ∨ ∃ c, (v, c) ∈ ic.function.terms.entries
      have hP_vars : ∀ v, P v → ∃ dv, (v, dv) ∈ inst.decision_variables.entries := by
        intro v hv
        rcases hv with rfl | ⟨c, hc⟩
        · rcases (hi.ind_vars (indicator_id, ic) hic_mem).1 with ⟨dv, hdv, _⟩; exact ⟨dv, hdv⟩
        · exact (hi.ind_vars (indicator_id, ic) hic_mem).2 (v, c) hc
      have hP_unfixed : ∀ v, P v → ∀ fv, (v, fv) ∉ inst.fixed_values.entries := by
        intro v hv fv
        rcases hv with rfl | ⟨c, hc⟩
        · exact (hi.ind_unfixed (indicator_id, ic) hic_mem).1 fv
        · exact (hi.ind_unfixed (indicator_id, ic) hic_mem).2 (v, c) hc fv
      have hP_nodep : ∀ v, P v → ∀ d, (v, d) ∉ inst.dependencies.entries := by
        intro v hv d
        rcases hv with rfl | ⟨c, hc⟩
        · exact (hi.ind_nodep (indicator_id, ic) hic_mem).1 d
        · exact (hi.ind_nodep (indicator_id, ic) hic_mem).2 (v, c) hc d
      exact apply_indicator_plan_loop_wf indicator_id gen (fun c hc => (hgen_spec c hc).1) P
        (fun c hc => (hgen_spec c hc).2) inst hwf hi hP_vars hP_unfixed hP_nodep
        _ 0#usize (Nat.zero_le _) hloop removed new_ids hlres_eq

/-! ## Section 3: `apply_derived_fixes` preserves `WellFormed` -/

private theorem check_value_consistency_bin_domainHolds
    (dv : decision_variable.DecisionVariable ℚ) (val : ℚ)
    (hbin : val = 0 ∨ val = 1)
    (hok : decision_variable.DecisionVariable.check_value_consistency ratScalar dv val exactTol = ok true) :
    DomainHolds dv val := by
  have hden : val.den = 1 := by rcases hbin with rfl | rfl <;> rfl
  unfold decision_variable.DecisionVariable.check_value_consistency at hok
  simp only [ratScalar_is_finite, ↓reduceIte, bind_ok] at hok
  cases hkd : dv.kind with
  | Continuous =>
    rw [hkd] at hok; dsimp only at hok
    rcases bound_contains_spec dv.bound val with ⟨b, hb, hiff⟩
    rw [hb] at hok
    simp only [DomainHolds, hkd]; exact hiff.mp (ok_eq_ok_iff.mp hok)
  | FiniteDomain =>
    rw [hkd] at hok; dsimp only at hok
    rcases bound_contains_spec dv.bound val with ⟨b, hb, hiff⟩
    rw [hb] at hok
    simp only [DomainHolds, hkd]; exact hiff.mp (ok_eq_ok_iff.mp hok)
  | Integer =>
    rw [hkd] at hok; dsimp only at hok
    rcases bound_contains_spec dv.bound val with ⟨b, hb, hiff⟩
    rw [hb] at hok
    simp only [DomainHolds, hkd]; exact ⟨hden, hiff.mp (ok_eq_ok_iff.mp hok)⟩
  | Binary =>
    rw [hkd] at hok; dsimp only at hok
    rcases bound_contains_spec dv.bound val with ⟨b, hb, hiff⟩
    rw [hb] at hok
    simp only [bind_ok] at hok
    cases b with
    | false =>
      rw [if_neg (by decide)] at hok
      exact absurd (ok_eq_ok_iff.mp hok) (by decide)
    | true =>
      simp only [DomainHolds, hkd]; exact ⟨hbin, hiff.mp rfl⟩
  | SemiContinuous =>
    rw [hkd] at hok; dsimp only at hok
    unfold tolerance.Tolerance.approx_is_zero at hok
    simp only [ratScalar_zero, approx_eq_exact, bind_ok] at hok
    simp only [DomainHolds, hkd]
    by_cases hv0 : val = 0
    · exact Or.inl hv0
    · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
      rcases bound_contains_spec dv.bound val with ⟨b, hb, hiff⟩
      rw [hb] at hok
      exact Or.inr (hiff.mp (ok_eq_ok_iff.mp hok))
  | SemiInteger =>
    rw [hkd] at hok; dsimp only at hok
    unfold tolerance.Tolerance.approx_is_zero at hok
    simp only [ratScalar_zero, approx_eq_exact, bind_ok] at hok
    simp only [DomainHolds, hkd]
    by_cases hv0 : val = 0
    · exact Or.inl hv0
    · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
      rcases bound_contains_spec dv.bound val with ⟨b, hb, hiff⟩
      rw [hb] at hok
      exact Or.inr ⟨hden, hiff.mp (ok_eq_ok_iff.mp hok)⟩

private theorem partial_evaluate_terms_loop_wf_sub
    (fixed : collections.OrderedMap id.VariableID ℚ)
    (it : List (Std.U64 × ℚ)) (constant : ℚ)
    (rem : collections.OrderedMap id.VariableID ℚ)
    (P : Std.U64 → Prop)
    (hit : ∀ p ∈ it, p.2 ≠ 0 ∧ P p.1)
    (hrem : ∀ p ∈ rem.entries, p.2 ≠ 0 ∧ P p.1)
    {out : linear.Linear ℚ}
    (hok : linear.partial_evaluate_terms_loop ratScalar it fixed constant rem = ok (.Ok out)) :
    WellFormedLinear out ∧ ∀ p ∈ out.terms.entries, P p.1 := by
  induction it generalizing constant rem with
  | nil =>
    unfold linear.partial_evaluate_terms_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h
    exact ⟨fun p hp => (hrem p hp).1, fun p hp => (hrem p hp).2⟩
  | cons p tl ih =>
    rcases p with ⟨k, v⟩
    unfold linear.partial_evaluate_terms_loop collections.MapIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    cases hlu : mapLookup k fixed.entries with
    | some fval =>
      rw [hlu] at hok
      simp only [ratScalar_is_finite, ↓reduceIte, coeff_value_rat, ratScalar_mul_ref,
        ratScalar_add_ref, bind_ok] at hok
      exact ih (constant + v * fval) rem htl hrem hok
    | none =>
      rw [hlu] at hok
      have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone
          ratScalar.corecloneCloneInst v = ok v := coeff_clone_rat v
      rw [hcl] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      apply ih constant ⟨(mapInsertList k v rem.entries).2, _⟩ htl ?_ hok
      intro q hq
      rcases (mapInsertList_mem_iff rem.sorted k v q).mp hq with rfl | ⟨hq', _⟩
      · exact hit (k, v) List.mem_cons_self
      · exact hrem q hq'

private theorem linear_partial_evaluate_wf_sub
    (f : linear.Linear ℚ) (fixed : collections.OrderedMap id.VariableID ℚ)
    (P : Std.U64 → Prop) (hwf : WellFormedLinear f) (hP : ∀ p ∈ f.terms.entries, P p.1)
    {out : linear.Linear ℚ}
    (hok : linear.Linear.partial_evaluate ratScalar f fixed = ok (.Ok out)) :
    WellFormedLinear out ∧ ∀ p ∈ out.terms.entries, P p.1 := by
  unfold linear.Linear.partial_evaluate linear.partial_evaluate_terms
    collections.OrderedMap.iter collections.OrderedMap.new at hok
  simp only [ratScalar_clone, bind_ok] at hok
  exact partial_evaluate_terms_loop_wf_sub fixed f.terms.entries f.constant
    ⟨[], List.Pairwise.nil⟩ P (fun p hp => ⟨hwf p hp, hP p hp⟩) (fun _ h => by cases h) hok

private theorem set_all_zero_loop_bin
    (it : List Std.U64) (acc : collections.OrderedMap id.VariableID ℚ)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : one_hot.set_all_zero_loop ratScalar it acc = ok out) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing acc with
  | nil =>
    unfold one_hot.set_all_zero_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; subst this; exact hacc
  | cons v tl ih =>
    unfold one_hot.set_all_zero_loop collections.SetIter.next collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, ratScalar_zero, bind_ok,
      uncurry_apply_pair] at hok
    apply ih ⟨(mapInsertList v 0 acc.entries).2, _⟩ ?_ hok
    intro p hp
    rcases (mapInsertList_mem_iff acc.sorted v 0 p).mp hp with rfl | ⟨hp', _⟩
    · exact Or.inl rfl
    · exact hacc p hp'

private theorem set_all_zero_sos1_loop_bin
    (it : List Std.U64) (acc : collections.OrderedMap id.VariableID ℚ)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : sos1.set_all_zero_sos1_loop ratScalar it acc = ok out) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing acc with
  | nil =>
    unfold sos1.set_all_zero_sos1_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; subst this; exact hacc
  | cons v tl ih =>
    unfold sos1.set_all_zero_sos1_loop collections.SetIter.next collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, ratScalar_zero, bind_ok,
      uncurry_apply_pair] at hok
    apply ih ⟨(mapInsertList v 0 acc.entries).2, _⟩ ?_ hok
    intro p hp
    rcases (mapInsertList_mem_iff acc.sorted v 0 p).mp hp with rfl | ⟨hp', _⟩
    · exact Or.inl rfl
    · exact hacc p hp'

private theorem scan_one_hot_members_loop_sub
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List Std.U64) (f1 : Option id.VariableID) (unf : collections.OrderedSet id.VariableID)
    (P : Std.U64 → Prop)
    (hit : ∀ v ∈ it, P v)
    (hunf : ∀ v ∈ unf.entries, P v ∧ mapLookup v state.entries = none)
    {f1' : Option id.VariableID} {unf' : collections.OrderedSet id.VariableID}
    (hok : one_hot.scan_one_hot_members_loop ratScalar it state exactTol 1 f1 unf =
      ok (.Ok (f1', unf'))) :
    ∀ v ∈ unf'.entries, P v ∧ mapLookup v state.entries = none := by
  induction it generalizing f1 unf with
  | nil =>
    unfold one_hot.scan_one_hot_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨_, rfl⟩
    exact hunf
  | cons cur tl ih =>
    unfold one_hot.scan_one_hot_members_loop collections.SetIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have htl := fun v hv => hit v (List.mem_cons_of_mem _ hv)
    cases hlu : mapLookup cur state.entries with
    | none =>
      rw [hlu] at hok
      unfold collections.OrderedSet.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      apply ih f1 ⟨(setInsertList cur unf.entries).2, _⟩ htl ?_ hok
      intro v hv
      rcases (setInsertList_mem_iff unf.sorted cur v).mp hv with rfl | hv'
      · exact ⟨hit v List.mem_cons_self, hlu⟩
      · exact hunf v hv'
    | some val =>
      rw [hlu] at hok
      simp only [ratScalar_add_ref, ratScalar_le_ref, bind_ok] at hok
      by_cases h2v : (1 : ℚ) ≤ val + val
      · simp only [h2v, decide_true, ↓reduceIte, approx_eq_exact, bind_ok] at hok
        by_cases hv1 : val = 1
        · simp only [hv1, decide_true, ↓reduceIte] at hok
          cases f1 with
          | some _ => cases ok_eq_ok_iff.mp hok
          | none => exact ih (some cur) unf htl hunf hok
        · simp only [hv1, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_lt_ref,
            show ¬ (val + val < 1) by linarith, ratScalar_clone, bind_ok] at hok
          cases ok_eq_ok_iff.mp hok
      · simp only [h2v, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_lt_ref,
          bind_ok] at hok
        by_cases hlt : val + val < (1 : ℚ)
        · simp only [hlt, decide_true, ↓reduceIte] at hok
          unfold tolerance.Tolerance.approx_is_zero at hok
          simp only [ratScalar_zero, approx_eq_exact, bind_ok] at hok
          by_cases hv0 : val = 0
          · simp only [hv0, decide_true, ↓reduceIte] at hok
            exact ih f1 unf htl hunf hok
          · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
              bind_ok] at hok
            cases ok_eq_ok_iff.mp hok
        · simp only [hlt, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
            bind_ok] at hok
          cases ok_eq_ok_iff.mp hok

private theorem retain_nonzero_members_loop_wf
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List Std.U64) (acc : collections.OrderedSet id.VariableID)
    (P : Std.U64 → Prop)
    (hit : ∀ v ∈ it, P v) (hacc : ∀ v ∈ acc.entries, P v)
    {out : collections.OrderedSet id.VariableID}
    (hok : one_hot.retain_nonzero_members_loop ratScalar it state acc = ok out) :
    (∀ v ∈ out.entries, P v) ∧
    (∀ v ∈ acc.entries, v ∈ out.entries) ∧
    (∀ v ∈ it, mapLookup v state.entries = none → v ∈ out.entries) := by
  induction it generalizing acc with
  | nil =>
    unfold one_hot.retain_nonzero_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; subst this
    exact ⟨hacc, fun _ h => h, fun _ h => by cases h⟩
  | cons cur tl ih =>
    unfold one_hot.retain_nonzero_members_loop collections.SetIter.next
      one_hot.is_fixed_exact_zero collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have htl := fun v hv => hit v (List.mem_cons_of_mem _ hv)
    cases hlu : mapLookup cur state.entries with
    | none =>
      rw [hlu] at hok
      simp only [Bool.false_eq_true, ↓reduceIte, collections.OrderedSet.insert,
        variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur acc.entries).2, _⟩
      have ⟨hp, ha, hit'⟩ := ih acc1 htl (fun v hv => by
        rcases (setInsertList_mem_iff acc.sorted cur v).mp hv with rfl | hv'
        · exact hit v List.mem_cons_self
        · exact hacc v hv') hok
      refine ⟨hp, fun v hv => ha v ((setInsertList_mem_iff acc.sorted cur v).mpr (Or.inr hv)),
        fun v hv hnone => ?_⟩
      rcases List.mem_cons.mp hv with rfl | hv'
      · exact ha v ((setInsertList_mem_iff acc.sorted v v).mpr (Or.inl rfl))
      · exact hit' v hv' hnone
    | some val =>
      rw [hlu] at hok
      simp only [ratScalar_is_zero, bind_ok] at hok
      by_cases hv0 : val = 0
      · simp only [hv0, decide_true, ↓reduceIte] at hok
        have ⟨hp, ha, hit'⟩ := ih acc htl hacc hok
        refine ⟨hp, ha, fun v hv hnone => ?_⟩
        rcases List.mem_cons.mp hv with rfl | hv'
        · rw [hlu] at hnone; cases hnone
        · exact hit' v hv' hnone
      · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte, collections.OrderedSet.insert,
          variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set acc1 : collections.OrderedSet id.VariableID := ⟨(setInsertList cur acc.entries).2, _⟩
        have ⟨hp, ha, hit'⟩ := ih acc1 htl (fun v hv => by
          rcases (setInsertList_mem_iff acc.sorted cur v).mp hv with rfl | hv'
          · exact hit v List.mem_cons_self
          · exact hacc v hv') hok
        refine ⟨hp, fun v hv => ha v ((setInsertList_mem_iff acc.sorted cur v).mpr (Or.inr hv)),
          fun v hv hnone => ?_⟩
        rcases List.mem_cons.mp hv with rfl | hv'
        · rw [hlu] at hnone; cases hnone
        · exact hit' v hv' hnone

private theorem oneHot_propagate_wf (oh : one_hot.OneHotConstraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    {outcome : one_hot.OneHotPropagateOutcome}
    {additional : collections.OrderedMap id.VariableID ℚ}
    (hok : one_hot.OneHotConstraint.propagate ratScalar oh state exactTol = ok (.Ok (outcome, additional))) :
    (∀ p ∈ additional.entries, p.2 = 0 ∨ p.2 = 1) ∧
    (∀ kept, outcome = .Active kept →
      kept.variables.entries ≠ [] ∧
      ∀ v ∈ kept.variables.entries, v ∈ oh.variables.entries) := by
  unfold one_hot.OneHotConstraint.propagate tolerance.Tolerance.impl.eps at hok
  have heps0 : exactTol.eps = 0 := rfl
  simp only [heps0, ratScalar_add_ref, add_zero, ratScalar_one, ratScalar_lt_ref,
    show (0 : ℚ) < 1 by norm_num, decide_true, ↓reduceIte, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨rscan, hrscan, hok⟩
  cases rscan with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
  | Ok pair =>
    rcases pair with ⟨f1, unf⟩
    simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
    unfold one_hot.scan_one_hot_members collections.OrderedSet.new collections.OrderedSet.iter at hrscan
    simp only [ratScalar_one, bind_ok] at hrscan
    have hunf_sub := scan_one_hot_members_loop_sub state oh.variables.entries none
      ⟨[], List.Pairwise.nil⟩ (fun v => v ∈ oh.variables.entries) (fun _ h => h)
      (fun _ h => by cases h) hrscan
    cases f1 with
    | some _ =>
      dsimp only [core.option.Option.is_some, Option.isSome] at hok
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨add, hadd, hok⟩
      have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
      unfold one_hot.set_all_zero collections.OrderedMap.new collections.OrderedSet.iter at hadd
      simp only [bind_ok] at hadd
      exact ⟨set_all_zero_loop_bin unf.entries ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hadd,
        fun _ hc => by cases hc⟩
    | none =>
      dsimp only [core.option.Option.is_some, Option.isSome] at hok
      rw [if_neg (by decide)] at hok
      unfold collections.OrderedSet.is_empty at hok
      simp only [bind_ok] at hok
      cases hemp : unf.entries.isEmpty with
      | true => rw [hemp] at hok; rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        rw [hemp] at hok; rw [if_neg (by decide)] at hok
        have hunf_ne : unf.entries ≠ [] := by intro h; simp [h] at hemp
        rcases List.exists_mem_of_ne_nil unf.entries hunf_ne with ⟨u0, hu0⟩
        rcases hunf_sub u0 hu0 with ⟨hu0_oh, hu0_none⟩
        rcases bind_eq_ok hok with ⟨ilen, _, hok⟩
        by_cases h1 : ilen = 1#usize
        · rw [if_pos h1] at hok
          unfold collections.OrderedSet.iter collections.SetIter.next at hok
          simp only [bind_ok] at hok
          cases hu : unf.entries with
          | nil => exact absurd hu hunf_ne
          | cons sole _ =>
            rw [hu] at hok
            simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
            unfold collections.OrderedMap.new collections.OrderedMap.insert at hok
            simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
            have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
            refine ⟨fun p hp => ?_, fun _ hc => by cases hc⟩
            simp [mapInsertList] at hp; rw [hp]; exact Or.inr rfl
        · rw [if_neg h1] at hok
          rcases bind_eq_ok hok with ⟨rem, hrem, hok⟩
          unfold collections.OrderedMap.new at hok
          simp only [bind_ok] at hok
          have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
          unfold one_hot.retain_nonzero_members collections.OrderedSet.new
            collections.OrderedSet.iter at hrem
          simp only [bind_ok] at hrem
          have ⟨hrem_sub, _, hrem_keep⟩ := retain_nonzero_members_loop_wf state oh.variables.entries
            ⟨[], List.Pairwise.nil⟩ (fun v => v ∈ oh.variables.entries) (fun _ h => h)
            (fun _ h => by cases h) hrem
          refine ⟨(fun _ h => by cases h), fun kept hk => ?_⟩
          injection hk with hk; subst hk
          refine ⟨fun hnil => ?_, hrem_sub⟩
          have hu0_rem := hrem_keep u0 hu0_oh hu0_none
          rw [hnil] at hu0_rem; cases hu0_rem

private theorem scan_sos1_members_loop_sub
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List Std.U64) (fnz : Option id.VariableID)
    (unf : collections.OrderedSet id.VariableID) (dev : ℚ)
    (P : Std.U64 → Prop)
    (hit : ∀ v ∈ it, P v) (hunf : ∀ v ∈ unf.entries, P v)
    {fnz' : Option id.VariableID} {unf' : collections.OrderedSet id.VariableID} {dev' : ℚ}
    (hok : sos1.scan_sos1_members_loop ratScalar it state exactTol fnz unf dev =
      ok (.Ok (fnz', unf', dev'))) :
    ∀ v ∈ unf'.entries, P v := by
  induction it generalizing fnz unf dev with
  | nil =>
    unfold sos1.scan_sos1_members_loop collections.SetIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h
    rcases Prod.mk.inj h with ⟨_, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, _⟩
    exact hunf
  | cons cur tl ih =>
    unfold sos1.scan_sos1_members_loop collections.SetIter.next collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have htl := fun v hv => hit v (List.mem_cons_of_mem _ hv)
    cases hlu : mapLookup cur state.entries with
    | none =>
      rw [hlu] at hok
      unfold collections.OrderedSet.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      apply ih fnz ⟨(setInsertList cur unf.entries).2, _⟩ dev htl ?_ hok
      intro v hv
      rcases (setInsertList_mem_iff unf.sorted cur v).mp hv with rfl | hv'
      · exact hit v List.mem_cons_self
      · exact hunf v hv'
    | some val =>
      rw [hlu] at hok
      simp only [ratScalar_is_finite, ↓reduceIte, bind_ok] at hok
      unfold tolerance.Tolerance.approx_is_zero at hok
      simp only [ratScalar_zero, approx_eq_exact, bind_ok] at hok
      by_cases hv0 : val = 0
      · simp only [hv0, decide_true, ↓reduceIte, ratScalar_abs_ref, abs_zero,
          ratScalar_lt_ref, bind_ok] at hok
        by_cases hdev : dev < (0 : ℚ)
        · simp only [hdev, decide_true, ↓reduceIte] at hok
          exact ih fnz unf 0 htl hunf hok
        · simp only [hdev, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
          exact ih fnz unf dev htl hunf hok
      · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        cases fnz with
        | some _ => cases ok_eq_ok_iff.mp hok
        | none => exact ih (some cur) unf dev htl hunf hok

private theorem sos1_propagate_wf (sos : sos1.Sos1Constraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    {outcome : sos1.Sos1PropagateOutcome}
    {additional : collections.OrderedMap id.VariableID ℚ}
    (hok : sos1.Sos1Constraint.propagate ratScalar sos state exactTol = ok (.Ok (outcome, additional))) :
    (∀ p ∈ additional.entries, p.2 = 0 ∨ p.2 = 1) ∧
    (∀ rem, outcome = .Active rem →
      rem.variables.entries ≠ [] ∧
      ∀ v ∈ rem.variables.entries, v ∈ sos.variables.entries) := by
  unfold sos1.Sos1Constraint.propagate sos1.scan_sos1_members
    collections.OrderedSet.new collections.OrderedSet.iter at hok
  simp only [ratScalar_zero, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨rscan, hrscan, hok⟩
  cases rscan with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
  | Ok triple =>
    rcases triple with ⟨fnz, unf, dev⟩
    simp only [try_branch_ok, bind_ok, uncurry_apply_pair, core.option.Option.is_some] at hok
    have hunf_sub := scan_sos1_members_loop_sub state sos.variables.entries none
      ⟨[], List.Pairwise.nil⟩ 0 (fun v => v ∈ sos.variables.entries) (fun _ h => h)
      (fun _ h => by cases h) hrscan
    cases fnz with
    | some _ =>
      simp only [Option.isSome_some, ↓reduceIte, tolerance.Tolerance.impl.eps, exactTol,
        ratScalar_le_ref, bind_ok] at hok
      by_cases hdev : dev ≤ 0
      · simp only [hdev, decide_true, ↓reduceIte] at hok
        rcases bind_eq_ok hok with ⟨add, hadd, hok⟩
        have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
        unfold sos1.set_all_zero_sos1 collections.OrderedMap.new collections.OrderedSet.iter at hadd
        simp only [bind_ok] at hadd
        exact ⟨set_all_zero_sos1_loop_bin unf.entries ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hadd,
          fun _ hc => by cases hc⟩
      · simp only [hdev, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
        cases ok_eq_ok_iff.mp hok
    | none =>
      simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at hok
      unfold collections.OrderedSet.is_empty at hok
      simp only [bind_ok] at hok
      cases hemp : unf.entries.isEmpty with
      | true =>
        rw [hemp] at hok
        simp only [↓reduceIte, tolerance.Tolerance.impl.eps, exactTol, ratScalar_le_ref,
          bind_ok] at hok
        by_cases hdev : dev ≤ 0
        · simp only [hdev, decide_true, ↓reduceIte] at hok
          unfold collections.OrderedMap.new at hok
          simp only [bind_ok] at hok
          have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
          exact ⟨(fun _ h => by cases h), (fun _ hc => by cases hc)⟩
        · simp only [hdev, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
          cases ok_eq_ok_iff.mp hok
      | false =>
        rw [hemp] at hok
        simp only [Bool.false_eq_true, ↓reduceIte] at hok
        unfold collections.OrderedMap.new at hok
        simp only [bind_ok] at hok
        have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
        refine ⟨(fun _ h => by cases h), fun rem hrem => ?_⟩
        injection hrem with hrem; subst hrem
        exact ⟨fun h => by dsimp only at h; simp [h] at hemp, hunf_sub⟩

private theorem indicator_propagate_wf (ic : indicator.IndicatorConstraint ℚ)
    (fixed : collections.OrderedMap id.VariableID ℚ)
    (P : Std.U64 → Prop) (hwf : WellFormedLinear ic.function)
    (hP : ∀ t ∈ ic.function.terms.entries, P t.1)
    {out : indicator.IndicatorPropagateOutcome ℚ}
    (hok : indicator.IndicatorConstraint.propagate ratScalar ic fixed exactTol = ok (.Ok out)) :
    (∀ ic', out = .Active ic' →
      ic'.indicator_variable = ic.indicator_variable ∧
      WellFormedLinear ic'.function ∧ ∀ t ∈ ic'.function.terms.entries, P t.1) ∧
    (∀ c, out = .PromotedToRegular c →
      WellFormedLinear c.function ∧ ∀ t ∈ c.function.terms.entries, P t.1) := by
  unfold indicator.IndicatorConstraint.propagate collections.OrderedMap.get at hok
  simp only [variableID_raw_id, bind_ok] at hok
  cases hlu : mapLookup ic.indicator_variable fixed.entries with
  | none =>
    rw [hlu] at hok
    rcases bind_eq_ok hok with ⟨rpe, hrpe, hok⟩
    cases rpe with
    | Err _ => cases ok_eq_ok_iff.mp hok
    | Ok f =>
      unfold indicator.IndicatorConstraint.new at hok
      simp only [bind_ok] at hok
      have := ok_eq_ok_iff.mp hok; injection this with h; subst h
      have ⟨hwf', hP'⟩ := linear_partial_evaluate_wf_sub ic.function fixed P hwf hP hrpe
      exact ⟨(fun ic' hic => by injection hic with h; subst h; exact ⟨rfl, hwf', hP'⟩),
        (fun _ hc => by cases hc)⟩
  | some val =>
    rw [hlu] at hok
    simp only [ratScalar_zero, ratScalar_one, approx_eq_exact, ratScalar_is_finite,
      ↓reduceIte, bind_ok] at hok
    by_cases hv0 : val = 0
    · simp only [hv0, decide_true, ↓reduceIte] at hok
      rcases bind_eq_ok hok with ⟨act, _, hok⟩
      cases act with
      | false =>
        rw [if_neg (by decide)] at hok
        have := ok_eq_ok_iff.mp hok; injection this with h; subst h
        exact ⟨(fun _ hc => by cases hc), (fun _ hc => by cases hc)⟩
      | true =>
        rw [if_pos rfl] at hok
        rcases bind_eq_ok hok with ⟨rpe, hrpe, hok⟩
        cases rpe with
        | Err _ => cases ok_eq_ok_iff.mp hok
        | Ok f =>
          unfold constraint.Constraint.new at hok
          simp only [bind_ok] at hok
          have := ok_eq_ok_iff.mp hok; injection this with h; subst h
          have ⟨hwf', hP'⟩ := linear_partial_evaluate_wf_sub ic.function fixed P hwf hP hrpe
          exact ⟨(fun _ hc => by cases hc),
            (fun c hc => by injection hc with h; subst h; exact ⟨hwf', hP'⟩)⟩
    · simp only [hv0, decide_false, Bool.false_eq_true, ↓reduceIte] at hok
      by_cases hv1 : val = 1
      · simp only [hv1, decide_true, ↓reduceIte] at hok
        rcases bind_eq_ok hok with ⟨act, _, hok⟩
        cases act with
        | false =>
          rw [if_neg (by decide)] at hok
          have := ok_eq_ok_iff.mp hok; injection this with h; subst h
          exact ⟨(fun _ hc => by cases hc), (fun _ hc => by cases hc)⟩
        | true =>
          rw [if_pos rfl] at hok
          rcases bind_eq_ok hok with ⟨rpe, hrpe, hok⟩
          cases rpe with
          | Err _ => cases ok_eq_ok_iff.mp hok
          | Ok f =>
            unfold constraint.Constraint.new at hok
            simp only [bind_ok] at hok
            have := ok_eq_ok_iff.mp hok; injection this with h; subst h
            have ⟨hwf', hP'⟩ := linear_partial_evaluate_wf_sub ic.function fixed P hwf hP hrpe
            exact ⟨(fun _ hc => by cases hc),
              (fun c hc => by injection hc with h; subst h; exact ⟨hwf', hP'⟩)⟩
      · simp only [hv1, decide_false, Bool.false_eq_true, ↓reduceIte, ratScalar_clone,
          bind_ok] at hok
        cases ok_eq_ok_iff.mp hok

private theorem merge_propagated_fixes_loop_bin
    (it : List (Std.U64 × ℚ)) (exp : collections.OrderedMap id.VariableID ℚ)
    (ch guarded : Bool)
    (hit : ∀ p ∈ it, p.2 = 0 ∨ p.2 = 1)
    (hexp : ∀ p ∈ exp.entries, p.2 = 0 ∨ p.2 = 1)
    {exp' : collections.OrderedMap id.VariableID ℚ} {ch' : Bool}
    (hok : instance.merge_propagated_fixes_loop ratScalar it exp exactTol ch guarded =
      ok (.Ok (exp', ch'))) :
    ∀ p ∈ exp'.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing exp ch with
  | nil =>
    unfold instance.merge_propagated_fixes_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, _⟩
    exact hexp
  | cons p tl ih =>
    rcases p with ⟨k, v⟩
    unfold instance.merge_propagated_fixes_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    rcases bind_eq_ok hok with ⟨rck, _, hok⟩
    cases rck with
    | Err _ =>
      cases guarded <;> simp at hok
    | Ok is_new =>
      dsimp only at hok
      have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
      cases is_new with
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte] at hok
        exact ih exp ch htl hexp hok
      | true =>
        simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(mapInsertList k v exp.entries).2, _⟩ true htl ?_ hok
        intro q hq
        rcases (mapInsertList_mem_iff exp.sorted k v q).mp hq with rfl | ⟨hq', _⟩
        · exact hit (k, v) List.mem_cons_self
        · exact hexp q hq'

/-- Structural invariant preserved through every pass of `propagate_fixed_point_loop`. -/
private structure PropStateWF
    (dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (st : instance.PropagationState ℚ) : Prop where
  cons_wf : ∀ p ∈ st.constraints.entries, WellFormedLinear p.2.function
  cons_vars : ∀ p ∈ st.constraints.entries, ∀ t ∈ p.2.function.terms.entries,
    ∃ dv, (t.1, dv) ∈ dvs.entries
  cons_nodep : ∀ p ∈ st.constraints.entries, ∀ t ∈ p.2.function.terms.entries,
    ∀ d, (t.1, d) ∉ deps.entries
  ind_wf : ∀ p ∈ st.indicators.entries, WellFormedLinear p.2.function
  ind_vars : ∀ p ∈ st.indicators.entries,
    (∃ dv, (p.2.indicator_variable, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
    (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ dvs.entries)
  ind_nodep : ∀ p ∈ st.indicators.entries,
    (∀ d, (p.2.indicator_variable, d) ∉ deps.entries) ∧
    (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries)
  oh_ne : ∀ p ∈ st.one_hots.entries, p.2.variables.entries ≠ []
  oh_vars : ∀ p ∈ st.one_hots.entries, ∀ v ∈ p.2.variables.entries,
    ∃ dv, (v, dv) ∈ dvs.entries ∧ dv.kind = .Binary
  oh_nodep : ∀ p ∈ st.one_hots.entries, ∀ v ∈ p.2.variables.entries,
    ∀ d, (v, d) ∉ deps.entries
  sos1_ne : ∀ p ∈ st.sos1s.entries, p.2.variables.entries ≠ []
  sos1_vars : ∀ p ∈ st.sos1s.entries, ∀ v ∈ p.2.variables.entries,
    ∃ dv, (v, dv) ∈ dvs.entries
  sos1_nodep : ∀ p ∈ st.sos1s.entries, ∀ v ∈ p.2.variables.entries,
    ∀ d, (v, d) ∉ deps.entries
  disj_ind_cons : ∀ p ∈ st.indicators.entries, ∀ c, (p.1, c) ∉ st.constraints.entries
  disj_oh_cons : ∀ p ∈ st.one_hots.entries, ∀ c, (p.1, c) ∉ st.constraints.entries
  disj_oh_ind : ∀ p ∈ st.one_hots.entries, ∀ ic, (p.1, ic) ∉ st.indicators.entries
  disj_sos1_cons : ∀ p ∈ st.sos1s.entries, ∀ c, (p.1, c) ∉ st.constraints.entries
  disj_sos1_ind : ∀ p ∈ st.sos1s.entries, ∀ ic, (p.1, ic) ∉ st.indicators.entries
  disj_sos1_oh : ∀ p ∈ st.sos1s.entries, ∀ oh, (p.1, oh) ∉ st.one_hots.entries
  next_id_bound : ∀ next, st.next_id = some next →
    (∀ p ∈ st.constraints.entries, p.1.val < next.val) ∧
    (∀ p ∈ st.indicators.entries, p.1.val < next.val) ∧
    (∀ p ∈ st.one_hots.entries, p.1.val < next.val) ∧
    (∀ p ∈ st.sos1s.entries, p.1.val < next.val)
  exp_bin : ∀ p ∈ st.expanded.entries, p.2 = 0 ∨ p.2 = 1

private theorem propagate_one_hot_pass_loop_wf
    (it : List (Std.U64 × one_hot.OneHotConstraint))
    (exp : collections.OrderedMap id.VariableID ℚ) (ch guarded : Bool)
    (acc : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (Pkey : Std.U64 → Prop) (Pvar : Std.U64 → Prop)
    (hit : ∀ p ∈ it, Pkey p.1 ∧ ∀ v ∈ p.2.variables.entries, Pvar v)
    (hacc : ∀ p ∈ acc.entries, Pkey p.1 ∧ p.2.variables.entries ≠ [] ∧ ∀ v ∈ p.2.variables.entries, Pvar v)
    (hexp : ∀ p ∈ exp.entries, p.2 = 0 ∨ p.2 = 1)
    {out_oh : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {out_exp : collections.OrderedMap id.VariableID ℚ} {out_ch : Bool}
    (hok : instance.propagate_one_hot_pass_loop ratScalar it exp exactTol ch guarded acc =
      ok (.Ok (out_oh, out_exp, out_ch))) :
    (∀ p ∈ out_oh.entries, Pkey p.1 ∧ p.2.variables.entries ≠ [] ∧ ∀ v ∈ p.2.variables.entries, Pvar v) ∧
    (∀ p ∈ out_exp.entries, p.2 = 0 ∨ p.2 = 1) := by
  induction it generalizing exp ch acc with
  | nil =>
    unfold instance.propagate_one_hot_pass_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h
    rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, _⟩
    exact ⟨hacc, hexp⟩
  | cons p tl ih =>
    rcases p with ⟨oh_id, oh⟩
    unfold instance.propagate_one_hot_pass_loop collections.MapIter.next at hok
    simp only [oneHotConstraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have ⟨hPk, hPv⟩ := hit (oh_id, oh) List.mem_cons_self
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    have hoh_cl : one_hot.OneHotConstraint.Insts.CoreCloneClone.clone oh = ok oh := by
      unfold one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
        collections.OrderedSet.Insts.CoreCloneClone.clone
      cases oh; simp [bind_ok]
    rw [hoh_cl, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨rp, hrp, hok⟩
    cases rp with
    | Err _ =>
      rcases bind_eq_ok hok with ⟨bconf, _, hok⟩
      cases bconf with
      | true =>
        rw [if_pos rfl] at hok
        cases guarded <;> simp at hok
      | false =>
        rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
    | Ok pair =>
      rcases pair with ⟨outcome, additional⟩
      have ⟨hadd_bin, hkept_wf⟩ := oneHot_propagate_wf oh exp hrp
      rcases bind_eq_ok hok with ⟨rm, hrm, hok⟩
      cases rm with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok mpair =>
        rcases mpair with ⟨exp1, ch1⟩
        simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
        unfold instance.merge_propagated_fixes collections.OrderedMap.iter at hrm
        rw [bind_ok] at hrm
        have hexp1 := merge_propagated_fixes_loop_bin additional.entries exp ch guarded hadd_bin hexp hrm
        cases outcome with
        | Consumed _ => exact ih exp1 ch1 acc htl hacc hexp1 hok
        | Active kept =>
          have ⟨hne, hsub⟩ := hkept_wf kept rfl
          unfold collections.OrderedMap.insert at hok
          simp only [oneHotConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          apply ih exp1 ch1 ⟨(mapInsertList oh_id kept acc.entries).2, _⟩ htl ?_ hexp1 hok
          intro q hq
          rcases (mapInsertList_mem_iff acc.sorted oh_id kept q).mp hq with rfl | ⟨hq', _⟩
          · exact ⟨hPk, hne, fun v hv => hPv v (hsub v hv)⟩
          · exact hacc q hq'

private theorem propagate_sos1_pass_loop_wf
    (it : List (Std.U64 × sos1.Sos1Constraint))
    (exp : collections.OrderedMap id.VariableID ℚ) (ch guarded : Bool)
    (acc : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (Pkey : Std.U64 → Prop) (Pvar : Std.U64 → Prop)
    (hit : ∀ p ∈ it, Pkey p.1 ∧ ∀ v ∈ p.2.variables.entries, Pvar v)
    (hacc : ∀ p ∈ acc.entries, Pkey p.1 ∧ p.2.variables.entries ≠ [] ∧ ∀ v ∈ p.2.variables.entries, Pvar v)
    (hexp : ∀ p ∈ exp.entries, p.2 = 0 ∨ p.2 = 1)
    {out_s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint}
    {out_exp : collections.OrderedMap id.VariableID ℚ} {out_ch : Bool}
    (hok : instance.propagate_sos1_pass_loop ratScalar it exp exactTol ch guarded acc =
      ok (.Ok (out_s, out_exp, out_ch))) :
    (∀ p ∈ out_s.entries, Pkey p.1 ∧ p.2.variables.entries ≠ [] ∧ ∀ v ∈ p.2.variables.entries, Pvar v) ∧
    (∀ p ∈ out_exp.entries, p.2 = 0 ∨ p.2 = 1) := by
  induction it generalizing exp ch acc with
  | nil =>
    unfold instance.propagate_sos1_pass_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h
    rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, _⟩
    exact ⟨hacc, hexp⟩
  | cons p tl ih =>
    rcases p with ⟨s_id, s⟩
    unfold instance.propagate_sos1_pass_loop collections.MapIter.next at hok
    simp only [sos1ConstraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have ⟨hPk, hPv⟩ := hit (s_id, s) List.mem_cons_self
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    have hs_cl : sos1.Sos1Constraint.Insts.CoreCloneClone.clone s = ok s := by
      unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
        collections.OrderedSet.Insts.CoreCloneClone.clone
      cases s; simp [bind_ok]
    rw [hs_cl, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨rp, hrp, hok⟩
    cases rp with
    | Err _ =>
      rcases bind_eq_ok hok with ⟨bconf, _, hok⟩
      cases bconf with
      | true =>
        rw [if_pos rfl] at hok
        cases guarded <;> simp at hok
      | false =>
        rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
    | Ok pair =>
      rcases pair with ⟨outcome, additional⟩
      have ⟨hadd_bin, hrem_wf⟩ := sos1_propagate_wf s exp hrp
      rcases bind_eq_ok hok with ⟨rm, hrm, hok⟩
      cases rm with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok mpair =>
        rcases mpair with ⟨exp1, ch1⟩
        simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
        unfold instance.merge_propagated_fixes collections.OrderedMap.iter at hrm
        rw [bind_ok] at hrm
        have hexp1 := merge_propagated_fixes_loop_bin additional.entries exp ch guarded hadd_bin hexp hrm
        cases outcome with
        | Consumed _ => exact ih exp1 ch1 acc htl hacc hexp1 hok
        | Active rem =>
          have ⟨hne, hsub⟩ := hrem_wf rem rfl
          unfold collections.OrderedMap.insert at hok
          simp only [sos1ConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          apply ih exp1 ch1 ⟨(mapInsertList s_id rem acc.entries).2, _⟩ htl ?_ hexp1 hok
          intro q hq
          rcases (mapInsertList_mem_iff acc.sorted s_id rem q).mp hq with rfl | ⟨hq', _⟩
          · exact ⟨hPk, hne, fun v hv => hPv v (hsub v hv)⟩
          · exact hacc q hq'

private theorem propagate_indicators_pass_loop_wf
    (dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (nid : Option Std.U64)
    (exp : collections.OrderedMap id.VariableID ℚ)
    (acc : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ))
    (hit_wf : ∀ p ∈ it, WellFormedLinear p.2.function)
    (hit_vars : ∀ p ∈ it,
      (∃ dv, (p.2.indicator_variable, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
      (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ dvs.entries))
    (hit_nodep : ∀ p ∈ it,
      (∀ d, (p.2.indicator_variable, d) ∉ deps.entries) ∧
      (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries))
    (hit_disj_c : ∀ p ∈ it, ∀ c, (p.1, c) ∉ cons.entries)
    (hit_disj_o : ∀ p ∈ it, ∀ oh, (p.1, oh) ∉ ohs.entries)
    (hit_disj_s : ∀ p ∈ it, ∀ s, (p.1, s) ∉ sos1s.entries)
    (hcons_wf : ∀ p ∈ cons.entries, WellFormedLinear p.2.function)
    (hcons_vars : ∀ p ∈ cons.entries, ∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ dvs.entries)
    (hcons_nodep : ∀ p ∈ cons.entries, ∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries)
    (hacc_wf : ∀ p ∈ acc.entries, WellFormedLinear p.2.function)
    (hacc_vars : ∀ p ∈ acc.entries,
      (∃ dv, (p.2.indicator_variable, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
      (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ dvs.entries))
    (hacc_nodep : ∀ p ∈ acc.entries,
      (∀ d, (p.2.indicator_variable, d) ∉ deps.entries) ∧
      (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries))
    (hacc_disj_c : ∀ p ∈ acc.entries, ∀ c, (p.1, c) ∉ cons.entries)
    (hacc_disj_o : ∀ p ∈ acc.entries, ∀ oh, (p.1, oh) ∉ ohs.entries)
    (hacc_disj_s : ∀ p ∈ acc.entries, ∀ s, (p.1, s) ∉ sos1s.entries)
    (hoh_disj_c : ∀ p ∈ ohs.entries, ∀ c, (p.1, c) ∉ cons.entries)
    (hsos_disj_c : ∀ p ∈ sos1s.entries, ∀ c, (p.1, c) ∉ cons.entries)
    (hnid_bound : ∀ nxt, nid = some nxt →
      (∀ p ∈ cons.entries, p.1.val < nxt.val) ∧
      (∀ p ∈ it, p.1.val < nxt.val) ∧
      (∀ p ∈ acc.entries, p.1.val < nxt.val) ∧
      (∀ p ∈ ohs.entries, p.1.val < nxt.val) ∧
      (∀ p ∈ sos1s.entries, p.1.val < nxt.val))
    {out_ind : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ)}
    {out_cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {out_nid : Option Std.U64}
    (hok : instance.propagate_indicators_pass_loop ratScalar it cons nid exp exactTol acc =
      ok (.Ok (out_ind, out_cons, out_nid))) :
    (∀ p ∈ out_cons.entries, WellFormedLinear p.2.function) ∧
    (∀ p ∈ out_cons.entries, ∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ dvs.entries) ∧
    (∀ p ∈ out_cons.entries, ∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries) ∧
    (∀ p ∈ out_ind.entries, WellFormedLinear p.2.function) ∧
    (∀ p ∈ out_ind.entries,
      (∃ dv, (p.2.indicator_variable, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
      (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ dvs.entries)) ∧
    (∀ p ∈ out_ind.entries,
      (∀ d, (p.2.indicator_variable, d) ∉ deps.entries) ∧
      (∀ t ∈ p.2.function.terms.entries, ∀ d, (t.1, d) ∉ deps.entries)) ∧
    (∀ p ∈ out_ind.entries, ∀ c, (p.1, c) ∉ out_cons.entries) ∧
    (∀ p ∈ ohs.entries, ∀ c, (p.1, c) ∉ out_cons.entries) ∧
    (∀ p ∈ ohs.entries, ∀ ic, (p.1, ic) ∉ out_ind.entries) ∧
    (∀ p ∈ sos1s.entries, ∀ c, (p.1, c) ∉ out_cons.entries) ∧
    (∀ p ∈ sos1s.entries, ∀ ic, (p.1, ic) ∉ out_ind.entries) ∧
    (∀ nxt, out_nid = some nxt →
      (∀ p ∈ out_cons.entries, p.1.val < nxt.val) ∧
      (∀ p ∈ out_ind.entries, p.1.val < nxt.val) ∧
      (∀ p ∈ ohs.entries, p.1.val < nxt.val) ∧
      (∀ p ∈ sos1s.entries, p.1.val < nxt.val)) := by
  induction it generalizing cons nid acc with
  | nil =>
    unfold instance.propagate_indicators_pass_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h
    rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
    refine ⟨hcons_wf, hcons_vars, hcons_nodep, hacc_wf, hacc_vars, hacc_nodep,
      hacc_disj_c, hoh_disj_c, fun p hp ic hic => hacc_disj_o (p.1, ic) hic p.2 hp,
      hsos_disj_c, fun p hp ic hic => hacc_disj_s (p.1, ic) hic p.2 hp,
      fun nxt hnxt => let ⟨h1, _, h3, h4, h5⟩ := hnid_bound nxt hnxt; ⟨h1, h3, h4, h5⟩⟩
  | cons p tl ih =>
    rcases p with ⟨ic_id, ic⟩
    unfold instance.propagate_indicators_pass_loop collections.MapIter.next at hok
    simp only [indicatorConstraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hcur_wf := hit_wf (ic_id, ic) List.mem_cons_self
    have hcur_vars := hit_vars (ic_id, ic) List.mem_cons_self
    have hcur_nodep := hit_nodep (ic_id, ic) List.mem_cons_self
    have htl_wf := fun q hq => hit_wf q (List.mem_cons_of_mem _ hq)
    have htl_vars := fun q hq => hit_vars q (List.mem_cons_of_mem _ hq)
    have htl_nodep := fun q hq => hit_nodep q (List.mem_cons_of_mem _ hq)
    have htl_dc := fun q hq => hit_disj_c q (List.mem_cons_of_mem _ hq)
    have htl_do := fun q hq => hit_disj_o q (List.mem_cons_of_mem _ hq)
    have htl_ds := fun q hq => hit_disj_s q (List.mem_cons_of_mem _ hq)
    rcases bind_eq_ok hok with ⟨rp, hrp, hok⟩
    cases rp with
    | Err _ => cases ok_eq_ok_iff.mp hok
    | Ok outcome =>
      let P : Std.U64 → Prop := fun v =>
        (∃ dv, (v, dv) ∈ dvs.entries) ∧ (∀ d, (v, d) ∉ deps.entries)
      have hP_ic : ∀ t ∈ ic.function.terms.entries, P t.1 :=
        fun t ht => ⟨hcur_vars.2 t ht, hcur_nodep.2 t ht⟩
      have ⟨hact_wf, hprom_wf⟩ := indicator_propagate_wf ic exp P hcur_wf hP_ic hrp
      cases outcome with
      | Deactivated =>
        exact ih cons nid acc htl_wf htl_vars htl_nodep htl_dc htl_do htl_ds
          hcons_wf hcons_vars hcons_nodep hacc_wf hacc_vars hacc_nodep
          hacc_disj_c hacc_disj_o hacc_disj_s hoh_disj_c hsos_disj_c
          (fun nxt hnxt => let ⟨h1, h2, h3, h4, h5⟩ := hnid_bound nxt hnxt
            ⟨h1, fun q hq => h2 q (List.mem_cons_of_mem _ hq), h3, h4, h5⟩) hok
      | Active ic' =>
        have ⟨hvar_eq, hwf', hP'⟩ := hact_wf ic' rfl
        unfold collections.OrderedMap.insert at hok
        simp only [indicatorConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set acc1 : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ) :=
          ⟨(mapInsertList ic_id ic' acc.entries).2, _⟩
        have hm := fun q => (mapInsertList_mem_iff acc.sorted ic_id ic' q).mp
        exact ih cons nid acc1 htl_wf htl_vars htl_nodep htl_dc htl_do htl_ds
          hcons_wf hcons_vars hcons_nodep
          (fun q hq => by rcases hm q hq with rfl | ⟨h, _⟩; exact hwf'; exact hacc_wf q h)
          (fun q hq => by
            rcases hm q hq with rfl | ⟨h, _⟩
            · exact ⟨by rw [hvar_eq]; exact hcur_vars.1, fun t ht => (hP' t ht).1⟩
            · exact hacc_vars q h)
          (fun q hq => by
            rcases hm q hq with rfl | ⟨h, _⟩
            · exact ⟨by rw [hvar_eq]; exact hcur_nodep.1, fun t ht => (hP' t ht).2⟩
            · exact hacc_nodep q h)
          (fun q hq => by rcases hm q hq with rfl | ⟨h, _⟩; exact hit_disj_c (ic_id, ic) List.mem_cons_self; exact hacc_disj_c q h)
          (fun q hq => by rcases hm q hq with rfl | ⟨h, _⟩; exact hit_disj_o (ic_id, ic) List.mem_cons_self; exact hacc_disj_o q h)
          (fun q hq => by rcases hm q hq with rfl | ⟨h, _⟩; exact hit_disj_s (ic_id, ic) List.mem_cons_self; exact hacc_disj_s q h)
          hoh_disj_c hsos_disj_c
          (fun nxt hnxt => let ⟨h1, h2, h3, h4, h5⟩ := hnid_bound nxt hnxt
            ⟨h1, fun q hq => h2 q (List.mem_cons_of_mem _ hq),
             fun q hq => by rcases hm q hq with rfl | ⟨h, _⟩; exact h2 (ic_id, ic) List.mem_cons_self; exact h3 q h,
             h4, h5⟩) hok
      | PromotedToRegular c =>
        have ⟨hwf_c, hP_c⟩ := hprom_wf c rfl
        cases hnid : nid with
        | none => rw [hnid] at hok; cases ok_eq_ok_iff.mp hok
        | some raw_id =>
          rw [hnid] at hok
          have ⟨hc_lt, hit_lt, hacc_lt, hoh_lt, hsos_lt⟩ := hnid_bound raw_id hnid
          unfold id.ConstraintID.new collections.OrderedMap.insert at hok
          simp only [lift, constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set cons1 : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
            ⟨(mapInsertList raw_id c cons.entries).2, _⟩
          have hm := fun q => (mapInsertList_mem_iff cons.sorted raw_id c q).mp
          exact ih cons1 (U64.checked_add raw_id 1#u64) acc htl_wf htl_vars htl_nodep
            (fun q hq c' hc' => by
              rcases hm (q.1, c') hc' with heq | ⟨hc'', _⟩
              · have heq' : q.1 = raw_id := congrArg Prod.fst heq
                have hlt := hit_lt q (List.mem_cons_of_mem _ hq); rw [heq'] at hlt; exact Nat.lt_irrefl _ hlt
              · exact htl_dc q hq c' hc'')
            htl_do htl_ds
            (fun q hq => by rcases hm q hq with rfl | ⟨h, _⟩; exact hwf_c; exact hcons_wf q h)
            (fun q hq t ht => by rcases hm q hq with rfl | ⟨h, _⟩; exact (hP_c t ht).1; exact hcons_vars q h t ht)
            (fun q hq t ht => by rcases hm q hq with rfl | ⟨h, _⟩; exact (hP_c t ht).2; exact hcons_nodep q h t ht)
            hacc_wf hacc_vars hacc_nodep
            (fun q hq c' hc' => by
              rcases hm (q.1, c') hc' with heq | ⟨hc'', _⟩
              · have heq' : q.1 = raw_id := congrArg Prod.fst heq
                have hlt := hacc_lt q hq; rw [heq'] at hlt; exact Nat.lt_irrefl _ hlt
              · exact hacc_disj_c q hq c' hc'')
            hacc_disj_o hacc_disj_s
            (fun q hq c' hc' => by
              rcases hm (q.1, c') hc' with heq | ⟨hc'', _⟩
              · have heq' : q.1 = raw_id := congrArg Prod.fst heq
                have hlt := hoh_lt q hq; rw [heq'] at hlt; exact Nat.lt_irrefl _ hlt
              · exact hoh_disj_c q hq c' hc'')
            (fun q hq c' hc' => by
              rcases hm (q.1, c') hc' with heq | ⟨hc'', _⟩
              · have heq' : q.1 = raw_id := congrArg Prod.fst heq
                have hlt := hsos_lt q hq; rw [heq'] at hlt; exact Nat.lt_irrefl _ hlt
              · exact hsos_disj_c q hq c' hc'')
            (fun nxt hnxt => by
              have hadd := u64_checked_add_one_eq_some hnxt
              refine ⟨fun q hq => ?_, fun q hq => by have := hit_lt q (List.mem_cons_of_mem _ hq); omega,
                fun q hq => by have := hacc_lt q hq; omega,
                fun q hq => by have := hoh_lt q hq; omega,
                fun q hq => by have := hsos_lt q hq; omega⟩
              rcases hm q hq with rfl | ⟨h, _⟩
              · dsimp only; omega
              · have := hc_lt q h; omega) hok

private theorem propagate_fixed_point_loop_wf
    (dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (st : instance.PropagationState ℚ) (guarded : Bool) (fuel : Usize)
    (hst : PropStateWF dvs deps st)
    {out : instance.PropagationState ℚ}
    (hok : instance.propagate_fixed_point_loop ratScalar st exactTol guarded fuel = ok (.Ok out)) :
    PropStateWF dvs deps out := by
  unfold instance.propagate_fixed_point_loop at hok
  by_cases hf : fuel > 0#usize
  · rw [if_pos hf] at hok
    rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
    cases r1 with
    | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
    | Ok p1 =>
      rcases p1 with ⟨oh1, exp1, ch1⟩
      simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
      unfold instance.propagate_one_hot_pass collections.OrderedMap.new
        collections.OrderedMap.iter at hr1
      simp only [bind_ok] at hr1
      let Pkey_oh : Std.U64 → Prop := fun k =>
        (∀ c, (k, c) ∉ st.constraints.entries) ∧
        (∀ ic, (k, ic) ∉ st.indicators.entries) ∧
        (∀ s, (k, s) ∉ st.sos1s.entries) ∧
        (∀ nxt, st.next_id = some nxt → k.val < nxt.val)
      let Pvar_oh : Std.U64 → Prop := fun v =>
        (∃ dv, (v, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧ (∀ d, (v, d) ∉ deps.entries)
      have ⟨hoh1_spec, hexp1_bin⟩ := propagate_one_hot_pass_loop_wf st.one_hots.entries
        st.expanded false guarded ⟨[], List.Pairwise.nil⟩ Pkey_oh Pvar_oh
        (fun p hp => ⟨⟨hst.disj_oh_cons p hp, hst.disj_oh_ind p hp,
          fun s hs => hst.disj_sos1_oh (p.1, s) hs p.2 hp,
          fun nxt hnxt => (hst.next_id_bound nxt hnxt).2.2.1 p hp⟩,
          fun v hv => ⟨hst.oh_vars p hp v hv, hst.oh_nodep p hp v hv⟩⟩)
        (fun _ h => by cases h) hst.exp_bin hr1
      rcases bind_eq_ok hok with ⟨r2, hr2, hok⟩
      cases r2 with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok p2 =>
        rcases p2 with ⟨sos1_1, exp2, ch2⟩
        simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
        unfold instance.propagate_sos1_pass collections.OrderedMap.new
          collections.OrderedMap.iter at hr2
        simp only [bind_ok] at hr2
        let Pkey_s : Std.U64 → Prop := fun k =>
          (∀ c, (k, c) ∉ st.constraints.entries) ∧
          (∀ ic, (k, ic) ∉ st.indicators.entries) ∧
          (∀ oh, (k, oh) ∉ oh1.entries) ∧
          (∀ nxt, st.next_id = some nxt → k.val < nxt.val)
        let Pvar_s : Std.U64 → Prop := fun v =>
          (∃ dv, (v, dv) ∈ dvs.entries) ∧ (∀ d, (v, d) ∉ deps.entries)
        have ⟨hsos1_spec, hexp2_bin⟩ := propagate_sos1_pass_loop_wf st.sos1s.entries
          exp1 ch1 guarded ⟨[], List.Pairwise.nil⟩ Pkey_s Pvar_s
          (fun p hp => ⟨⟨hst.disj_sos1_cons p hp, hst.disj_sos1_ind p hp,
            fun oh hoh => (hoh1_spec (p.1, oh) hoh).1.2.2.1 p.2 hp,
            fun nxt hnxt => (hst.next_id_bound nxt hnxt).2.2.2 p hp⟩,
            fun v hv => ⟨hst.sos1_vars p hp v hv, hst.sos1_nodep p hp v hv⟩⟩)
          (fun _ h => by cases h) hexp1_bin hr2
        rcases bind_eq_ok hok with ⟨r3, hr3, hok⟩
        cases r3 with
        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
        | Ok p3 =>
          rcases p3 with ⟨ind1, cons1, nid1⟩
          simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
          unfold instance.propagate_indicators_pass collections.OrderedMap.new
            collections.OrderedMap.iter at hr3
          simp only [bind_ok] at hr3
          rcases propagate_indicators_pass_loop_wf dvs deps oh1 sos1_1 st.indicators.entries
              st.constraints st.next_id exp2 ⟨[], List.Pairwise.nil⟩
              hst.ind_wf hst.ind_vars hst.ind_nodep hst.disj_ind_cons
              (fun p hp oh hoh => (hoh1_spec (p.1, oh) hoh).1.2.1 p.2 hp)
              (fun p hp s hs => (hsos1_spec (p.1, s) hs).1.2.1 p.2 hp)
              hst.cons_wf hst.cons_vars hst.cons_nodep
              (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
              (fun _ h => by cases h) (fun _ h => by cases h) (fun _ h => by cases h)
              (fun p hp => (hoh1_spec p hp).1.1)
              (fun p hp => (hsos1_spec p hp).1.1)
              (fun nxt hnxt => let ⟨h1, h2, _, _⟩ := hst.next_id_bound nxt hnxt
                ⟨h1, h2, (fun _ h => by cases h),
                 fun p hp => (hoh1_spec p hp).1.2.2.2 nxt hnxt,
                 fun p hp => (hsos1_spec p hp).1.2.2.2 nxt hnxt⟩) hr3 with
            ⟨hc1_wf, hc1_v, hc1_nd, hi1_wf, hi1_v, hi1_nd, hd_ic, hd_oc, hd_oi, hd_sc, hd_si, hnid1⟩
          set st1 : instance.PropagationState ℚ :=
            { one_hots := oh1, sos1s := sos1_1, indicators := ind1,
              constraints := cons1, next_id := nid1, expanded := exp2 }
          have hst1 : PropStateWF dvs deps st1 :=
            { cons_wf := hc1_wf, cons_vars := hc1_v, cons_nodep := hc1_nd
              ind_wf := hi1_wf, ind_vars := hi1_v, ind_nodep := hi1_nd
              oh_ne := fun p hp => (hoh1_spec p hp).2.1
              oh_vars := fun p hp v hv => ((hoh1_spec p hp).2.2 v hv).1
              oh_nodep := fun p hp v hv => ((hoh1_spec p hp).2.2 v hv).2
              sos1_ne := fun p hp => (hsos1_spec p hp).2.1
              sos1_vars := fun p hp v hv => ((hsos1_spec p hp).2.2 v hv).1
              sos1_nodep := fun p hp v hv => ((hsos1_spec p hp).2.2 v hv).2
              disj_ind_cons := hd_ic, disj_oh_cons := hd_oc, disj_oh_ind := hd_oi
              disj_sos1_cons := hd_sc, disj_sos1_ind := hd_si
              disj_sos1_oh := fun p hp => (hsos1_spec p hp).1.2.2.1
              next_id_bound := hnid1, exp_bin := hexp2_bin }
          cases ch2 with
          | false =>
            rw [if_neg (by decide)] at hok
            have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hst1
          | true =>
            rw [if_pos rfl] at hok
            have hsub_ge : (1#usize).val ≤ fuel.val := by scalar_tac
            rcases eq_ok_of_spec (UScalar.sub_spec (x := fuel) (y := 1#usize) hsub_ge) with
              ⟨fuel1, hfuel1_eq, hfuel1_val⟩
            rw [hfuel1_eq, bind_ok] at hok
            have hf1_lt : fuel1.val < fuel.val := by
              have hf_pos : 0 < fuel.val := by simpa [GT.gt, UScalar.lt_equiv] using hf
              have : fuel1.val = fuel.val - 1 := by simpa using hfuel1_val.1
              omega
            exact propagate_fixed_point_loop_wf dvs deps st1 guarded fuel1 hst1 hok
  · rw [if_neg hf] at hok
    cases ok_eq_ok_iff.mp hok
termination_by fuel.val
decreasing_by omega

private theorem commit_expanded_fixed_values_loop_wf
    (dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (it : List (Std.U64 × ℚ)) (fv : collections.OrderedMap id.VariableID ℚ)
    (guarded : Bool)
    (hit : ∀ p ∈ it, p.2 = 0 ∨ p.2 = 1)
    (hfv_vars : ∀ p ∈ fv.entries, ∃ dv, (p.1, dv) ∈ dvs.entries)
    (hfv_dom : ∀ p ∈ fv.entries, ∀ dv, (p.1, dv) ∈ dvs.entries → DomainHolds dv p.2)
    {fv' : collections.OrderedMap id.VariableID ℚ}
    (hok : instance.commit_expanded_fixed_values_loop ratScalar it dvs fv exactTol guarded =
      ok (.Ok fv')) :
    (∀ p ∈ fv'.entries, ∃ dv, (p.1, dv) ∈ dvs.entries) ∧
    (∀ p ∈ fv'.entries, ∀ dv, (p.1, dv) ∈ dvs.entries → DomainHolds dv p.2) := by
  induction it generalizing fv with
  | nil =>
    unfold instance.commit_expanded_fixed_values_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h
    exact ⟨hfv_vars, hfv_dom⟩
  | cons p tl ih =>
    rcases p with ⟨vid, val⟩
    unfold instance.commit_expanded_fixed_values_loop collections.MapIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup vid dvs.entries with
    | none => rw [hlu] at hok; cases ok_eq_ok_iff.mp hok
    | some dv =>
      rw [hlu] at hok
      have hdv_mem := (mapLookup_eq_some_iff dvs.sorted vid dv).mp hlu
      rcases bind_eq_ok hok with ⟨bcons, hbcons, hok⟩
      cases bcons with
      | false =>
        rw [if_neg (by decide)] at hok
        cases guarded with
        | true =>
          simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte] at hok
          rcases bind_eq_ok hok with ⟨_, _, hok⟩
          rcases bind_eq_ok hok with ⟨b1, _, hok⟩
          cases b1 with
          | true => simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte] at hok
            rcases bind_eq_ok hok with ⟨b2, _, hok⟩
            cases b2 <;> simp only [↓reduceIte, Bool.false_eq_true, ratScalar_clone, bind_ok] at hok <;> cases ok_eq_ok_iff.mp hok
      | true =>
        rw [if_pos rfl] at hok
        have hdom_cur : DomainHolds dv val :=
          check_value_consistency_bin_domainHolds dv val (hit (vid, val) List.mem_cons_self) hbcons
        rcases bind_eq_ok hok with ⟨rck, _, hok⟩
        cases rck with
        | Err _ =>
          cases guarded with
          | true =>
            simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte] at hok
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨b1, _, hok⟩
            cases b1 with
            | true => simp only [↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte] at hok
              rcases bind_eq_ok hok with ⟨b2, _, hok⟩
              cases b2 <;> simp only [↓reduceIte, Bool.false_eq_true, ratScalar_clone, bind_ok] at hok <;> cases ok_eq_ok_iff.mp hok
        | Ok is_new =>
          dsimp only at hok
          have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
          cases is_new with
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte] at hok
            exact ih fv htl hfv_vars hfv_dom hok
          | true =>
            simp only [↓reduceIte, ratScalar_clone, bind_ok] at hok
            unfold collections.OrderedMap.insert at hok
            simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
            apply ih ⟨(mapInsertList vid val fv.entries).2, _⟩ htl ?_ ?_ hok
            · intro q hq
              rcases (mapInsertList_mem_iff fv.sorted vid val q).mp hq with rfl | ⟨hq', _⟩
              · exact ⟨dv, hdv_mem⟩
              · exact hfv_vars q hq'
            · intro q hq dv' hdv'
              rcases (mapInsertList_mem_iff fv.sorted vid val q).mp hq with rfl | ⟨hq', _⟩
              · have := orderedMap_val_eq dvs hdv' hdv_mem; subst this; exact hdom_cur
              · exact hfv_dom q hq' dv' hdv'

private theorem normalize_constant_dependencies_loop_wf
    (dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (it : List (Std.U64 × sos1.DependencyExpr))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (fv : collections.OrderedMap id.VariableID ℚ)
    (rem : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (hit_wf : ∀ p ∈ it,
      (∃ dv, (p.1, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
      (match p.2 with | .NonzeroIndicator m => ∃ dv, (m, dv) ∈ dvs.entries ∧ dv.kind ≠ .Binary))
    (hrem_wf : ∀ p ∈ rem.entries,
      (∃ dv, (p.1, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
      (∀ v, (p.1, v) ∉ fv.entries) ∧
      (match p.2 with | .NonzeroIndicator m => ∃ dv, (m, dv) ∈ dvs.entries ∧ dv.kind ≠ .Binary))
    (hrem_disj : ∀ p ∈ rem.entries, ∀ q ∈ it, p.1 ≠ q.1)
    (hfv_vars : ∀ p ∈ fv.entries, ∃ dv, (p.1, dv) ∈ dvs.entries)
    (hfv_dom : ∀ p ∈ fv.entries, ∀ dv, (p.1, dv) ∈ dvs.entries → DomainHolds dv p.2)
    {rem' : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    {fv' : collections.OrderedMap id.VariableID ℚ}
    (hok : instance.normalize_constant_dependencies_loop ratScalar it dvs fv exactTol rem =
      ok (.Ok (rem', fv'))) :
    (∀ p ∈ rem'.entries, p ∈ rem.entries ∨ p ∈ it) ∧
    (∀ p ∈ rem'.entries,
      (∃ dv, (p.1, dv) ∈ dvs.entries ∧ dv.kind = .Binary) ∧
      (∀ v, (p.1, v) ∉ fv'.entries) ∧
      (match p.2 with | .NonzeroIndicator m => ∃ dv, (m, dv) ∈ dvs.entries ∧ dv.kind ≠ .Binary)) ∧
    (∀ p ∈ fv'.entries, ∃ dv, (p.1, dv) ∈ dvs.entries) ∧
    (∀ p ∈ fv'.entries, ∀ dv, (p.1, dv) ∈ dvs.entries → DomainHolds dv p.2) := by
  induction it generalizing fv rem with
  | nil =>
    unfold instance.normalize_constant_dependencies_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨rfl, rfl⟩
    exact ⟨fun _ h => Or.inl h, hrem_wf, hfv_vars, hfv_dom⟩
  | cons hd tl ih =>
    rcases hd with ⟨sel_id, dep⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have hcur_wf := hit_wf (sel_id, dep) List.mem_cons_self
    have htl_wf := fun q hq => hit_wf q (List.mem_cons_of_mem _ hq)
    unfold instance.normalize_constant_dependencies_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    cases dep with
    | NonzeroIndicator m =>
      have heval : instance.eval_fixed_dependency ratScalar fv (.NonzeroIndicator m) exactTol =
          ok (match mapLookup m fv.entries with
              | none => none
              | some mval => some (if mval = 0 then (0 : ℚ) else 1)) := by
        unfold instance.eval_fixed_dependency sos1.DependencyExpr.source_variable
          collections.OrderedMap.get
        simp only [variableID_raw_id, bind_ok]
        cases mapLookup m fv.entries with
        | none => rfl
        | some mval =>
          unfold sos1.DependencyExpr.evaluate_value tolerance.Tolerance.approx_is_zero
          simp only [ratScalar_zero, ratScalar_one, approx_eq_exact, bind_ok]
          by_cases hm0 : mval = 0 <;> simp [hm0]
      rw [heval, bind_ok] at hok
      cases hlu : mapLookup m fv.entries with
      | none =>
        rw [hlu] at hok
        unfold collections.OrderedMap.contains_key at hok
        simp only [variableID_raw_id, bind_ok] at hok
        cases hck : (mapLookup sel_id fv.entries).isSome with
        | true => rw [hck] at hok; rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
        | false =>
          rw [hck] at hok; rw [if_neg (by decide)] at hok
          have hnotfv := (mapLookup_isSome_false_iff fv.sorted sel_id).mp hck
          unfold collections.OrderedMap.insert at hok
          simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set rem1 : collections.OrderedMap id.VariableID sos1.DependencyExpr :=
            ⟨(mapInsertList sel_id (.NonzeroIndicator m) rem.entries).2, _⟩
          have hm := fun q => (mapInsertList_mem_iff rem.sorted sel_id (.NonzeroIndicator m) q).mp
          have ⟨hsub, hrwf, hfvv, hfvd⟩ := ih htl fv rem1 htl_wf
            (fun q hq => by
              rcases hm q hq with rfl | ⟨hq', _⟩
              · exact ⟨hcur_wf.1, hnotfv, hcur_wf.2⟩
              · exact hrem_wf q hq')
            (fun q hq r hr => by
              rcases hm q hq with rfl | ⟨hq', _⟩
              · intro heq; have := hhd r hr; rw [heq] at this; exact Nat.lt_irrefl _ this
              · exact hrem_disj q hq' r (List.mem_cons_of_mem _ hr))
            hfv_vars hfv_dom hok
          refine ⟨fun q hq => ?_, hrwf, hfvv, hfvd⟩
          rcases hsub q hq with h1 | h2
          · rcases hm q h1 with rfl | ⟨hq', _⟩
            · exact Or.inr List.mem_cons_self
            · exact Or.inl hq'
          · exact Or.inr (List.mem_cons_of_mem _ h2)
      | some mval =>
        rw [hlu] at hok
        set sel_val : ℚ := if mval = 0 then 0 else 1
        have hbin : sel_val = 0 ∨ sel_val = 1 := by by_cases h : mval = 0 <;> simp [sel_val, h]
        rcases bind_eq_ok hok with ⟨bcons, hbcons, hok⟩
        cases bcons with
        | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
        | true =>
          rw [if_pos rfl] at hok
          rcases bind_eq_ok hok with ⟨bconf, _, hok⟩
          cases bconf with
          | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
          | false =>
            rw [if_neg (by decide)] at hok
            unfold instance.is_variable_value_consistent collections.OrderedMap.get at hbcons
            simp only [variableID_raw_id, bind_ok] at hbcons
            rcases hcur_wf.1 with ⟨dv_s, hdvs_mem, _⟩
            rw [(mapLookup_eq_some_iff dvs.sorted sel_id dv_s).mpr hdvs_mem] at hbcons
            have hdom_s : DomainHolds dv_s sel_val :=
              check_value_consistency_bin_domainHolds dv_s sel_val hbin hbcons
            unfold collections.OrderedMap.insert at hok
            simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
            set fv1 : collections.OrderedMap id.VariableID ℚ :=
              ⟨(mapInsertList sel_id sel_val fv.entries).2, _⟩
            have hmf := fun q => (mapInsertList_mem_iff fv.sorted sel_id sel_val q).mp
            have ⟨hsub, hrwf, hfvv, hfvd⟩ := ih htl fv1 rem htl_wf
              (fun q hq => by
                have ⟨h1, h2, h3⟩ := hrem_wf q hq
                refine ⟨h1, fun v hv => ?_, h3⟩
                rcases hmf (q.1, v) hv with heq | ⟨hv', _⟩
                · have hq1 : q.1 = sel_id := congrArg Prod.fst heq
                  exact hrem_disj q hq (sel_id, .NonzeroIndicator m) List.mem_cons_self hq1
                · exact h2 v hv')
              (fun q hq r hr => hrem_disj q hq r (List.mem_cons_of_mem _ hr))
              (fun q hq => by
                rcases hmf q hq with rfl | ⟨hq', _⟩
                · exact ⟨dv_s, hdvs_mem⟩
                · exact hfv_vars q hq')
              (fun q hq dv' hdv' => by
                rcases hmf q hq with rfl | ⟨hq', _⟩
                · have := orderedMap_val_eq dvs hdv' hdvs_mem; subst this; exact hdom_s
                · exact hfv_dom q hq' dv' hdv') hok
            refine ⟨fun q hq => ?_, hrwf, hfvv, hfvd⟩
            rcases hsub q hq with h1 | h2
            · exact Or.inl h1
            · exact Or.inr (List.mem_cons_of_mem _ h2)

private theorem partial_evaluate_constraints_loop_wf
    (it : List (Std.U64 × constraint.Constraint ℚ))
    (fv : collections.OrderedMap id.VariableID ℚ)
    (acc : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (Pkey : Std.U64 → Prop) (Pvar : Std.U64 → Prop)
    (hit : ∀ p ∈ it, Pkey p.1 ∧ WellFormedLinear p.2.function ∧ ∀ t ∈ p.2.function.terms.entries, Pvar t.1)
    (hacc : ∀ p ∈ acc.entries, Pkey p.1 ∧ WellFormedLinear p.2.function ∧ ∀ t ∈ p.2.function.terms.entries, Pvar t.1)
    {out : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    (hok : instance.partial_evaluate_constraints_loop ratScalar it fv acc = ok (.Ok out)) :
    ∀ p ∈ out.entries, Pkey p.1 ∧ WellFormedLinear p.2.function ∧ ∀ t ∈ p.2.function.terms.entries, Pvar t.1 := by
  induction it generalizing acc with
  | nil =>
    unfold instance.partial_evaluate_constraints_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
  | cons p tl ih =>
    rcases p with ⟨cid, c⟩
    unfold instance.partial_evaluate_constraints_loop collections.MapIter.next
      constraint.Constraint.impl.function at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have ⟨hPk, hwf_c, hPv⟩ := hit (cid, c) List.mem_cons_self
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    rcases bind_eq_ok hok with ⟨rpe, hrpe, hok⟩
    cases rpe with
    | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
    | Ok f' =>
      simp only [try_branch_ok, bind_ok] at hok
      have ⟨hwf', hP'⟩ := linear_partial_evaluate_wf_sub c.function fv Pvar hwf_c hPv hrpe
      unfold constraint.Constraint.impl.equality constraint.Constraint.new
        collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      apply ih ⟨(mapInsertList cid { equality := c.equality, function := f' } acc.entries).2, _⟩ htl ?_ hok
      intro q hq
      rcases (mapInsertList_mem_iff acc.sorted cid _ q).mp hq with rfl | ⟨hq', _⟩
      · exact ⟨hPk, hwf', hP'⟩
      · exact hacc q hq'

/-- Shared `WellFormed` preservation lemma for `Instance::apply_derived_fixes`
whenever incoming `fixes` are `{0, 1}`-valued. -/
theorem apply_derived_fixes_preserves_wellFormed
    {inst inst_after : instance.Instance ℚ} (hwf : WellFormed inst)
    (fixes : collections.OrderedMap id.VariableID ℚ) (guarded : Bool)
    (hfixes_bin : ∀ p ∈ fixes.entries, p.2 = 0 ∨ p.2 = 1)
    (hok : instance.Instance.apply_derived_fixes ratScalar inst fixes exactTol guarded =
      ok (.Ok inst_after)) :
    WellFormed inst_after := by
  have hi := wellFormed_to_hostInvariants hwf
  unfold instance.Instance.apply_derived_fixes at hok
  rcases bind_eq_ok hok with ⟨rval, _, hok⟩
  cases rval with
  | Err _ => cases ok_eq_ok_iff.mp hok
  | Ok _ =>
    rcases bind_eq_ok hok with ⟨fuel, _, hok⟩
    simp only [lift, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨fcl, hfcl, hok⟩
    have hfcl_eq : fcl = fixes := by
      have h := orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone ratClone (fun _ => rfl) fixes
      exact ok_eq_ok_iff.mp (hfcl.symm.trans h)
    rw [hfcl_eq] at hok
    rcases bind_eq_ok hok with ⟨rfp, hrfp, hok⟩
    cases rfp with
    | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
    | Ok prop =>
      simp only [try_branch_ok, bind_ok] at hok
      have hst0 : PropStateWF inst.decision_variables inst.dependencies
          { one_hots := inst.one_hot_constraints, sos1s := inst.sos1_constraints,
            indicators := inst.indicator_constraints, constraints := inst.constraints,
            next_id := inst.next_constraint_id, expanded := fixes } :=
        { cons_wf := hwf.2.2.1, cons_vars := hi.cons_vars, cons_nodep := hi.cons_nodep
          ind_wf := hwf.2.2.2.1, ind_vars := hi.ind_vars, ind_nodep := hi.ind_nodep
          oh_ne := hwf.2.2.2.2.1, oh_vars := hi.oh_vars, oh_nodep := hi.oh_nodep
          sos1_ne := hwf.2.2.2.2.2.1, sos1_vars := hi.sos1_vars, sos1_nodep := hi.sos1_nodep
          disj_ind_cons := hi.disj_ind_cons, disj_oh_cons := hi.disj_oh_cons, disj_oh_ind := hi.disj_oh_ind
          disj_sos1_cons := hi.disj_sos1_cons, disj_sos1_ind := hi.disj_sos1_ind, disj_sos1_oh := hi.disj_sos1_oh
          next_id_bound := hi.next_id_bound, exp_bin := hfixes_bin }
      unfold instance.propagate_fixed_point at hrfp
      have hprop := propagate_fixed_point_loop_wf inst.decision_variables inst.dependencies
        _ guarded _ hst0 hrfp
      rcases bind_eq_ok hok with ⟨rcom, hrcom, hok⟩
      cases rcom with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok com_fv =>
        simp only [try_branch_ok, bind_ok] at hok
        unfold instance.commit_expanded_fixed_values collections.OrderedMap.iter at hrcom
        rw [bind_ok] at hrcom
        have ⟨hcom_vars, hcom_dom⟩ := commit_expanded_fixed_values_loop_wf inst.decision_variables
          prop.expanded.entries inst.fixed_values guarded hprop.exp_bin hi.fv_vars
          hwf.2.2.2.2.2.2.2 hrcom
        rcases bind_eq_ok hok with ⟨rnorm, hrnorm, hok⟩
        cases rnorm with
        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
        | Ok npair =>
          rcases npair with ⟨deps', fv'⟩
          simp only [try_branch_ok, bind_ok, uncurry_apply_pair] at hok
          unfold instance.normalize_constant_dependencies collections.OrderedMap.new
            collections.OrderedMap.iter at hrnorm
          simp only [bind_ok] at hrnorm
          have ⟨hdeps'_sub, hdeps'_wf, hfv'_vars, hfv'_dom⟩ :=
            normalize_constant_dependencies_loop_wf inst.decision_variables
              inst.dependencies.entries inst.dependencies.sorted com_fv ⟨[], List.Pairwise.nil⟩
              (fun p hp => ⟨(hi.deps_wf p hp).1, (hi.deps_wf p hp).2.2⟩)
              (fun _ h => by cases h) (fun _ h => by cases h) hcom_vars hcom_dom hrnorm
          have hdep_in : ∀ p, p ∈ deps'.entries → p ∈ inst.dependencies.entries := by
            intro p hp; rcases hdeps'_sub p hp with hnil | h; cases hnil; exact h
          rcases bind_eq_ok hok with ⟨robj, hrobj, hok⟩
          cases robj with
          | Err _ => cases ok_eq_ok_iff.mp hok
          | Ok obj' =>
            let Pobj : Std.U64 → Prop := fun v =>
              (∃ dv, (v, dv) ∈ inst.decision_variables.entries) ∧ (∀ d, (v, d) ∉ inst.dependencies.entries)
            have ⟨hobj'_wf, hobj'_P⟩ := linear_partial_evaluate_wf_sub inst.objective fv' Pobj
              hwf.1 (fun p hp => ⟨hi.obj_vars p hp, hi.obj_nodep p hp⟩) hrobj
            rcases bind_eq_ok hok with ⟨rcons, hrcons, hok⟩
            cases rcons with
            | Err _ => cases ok_eq_ok_iff.mp hok
            | Ok cons' =>
              unfold instance.partial_evaluate_constraints collections.OrderedMap.new
                collections.OrderedMap.iter at hrcons
              simp only [bind_ok] at hrcons
              let Pkey_c : Std.U64 → Prop := fun k =>
                (∀ ic, (k, ic) ∉ prop.indicators.entries) ∧
                (∀ oh, (k, oh) ∉ prop.one_hots.entries) ∧
                (∀ s, (k, s) ∉ prop.sos1s.entries) ∧
                (∀ nxt, prop.next_id = some nxt → k.val < nxt.val)
              have hcons'_spec := partial_evaluate_constraints_loop_wf prop.constraints.entries
                fv' ⟨[], List.Pairwise.nil⟩ Pkey_c Pobj
                (fun p hp => ⟨⟨fun ic hic => hprop.disj_ind_cons (p.1, ic) hic p.2 hp,
                  fun oh hoh => hprop.disj_oh_cons (p.1, oh) hoh p.2 hp,
                  fun s hs => hprop.disj_sos1_cons (p.1, s) hs p.2 hp,
                  fun nxt hnxt => (hprop.next_id_bound nxt hnxt).1 p hp⟩,
                  hprop.cons_wf p hp, fun t ht => ⟨hprop.cons_vars p hp t ht, hprop.cons_nodep p hp t ht⟩⟩)
                (fun _ h => by cases h) hrcons
              rcases bind_eq_ok hok with ⟨rnfa, hrnfa, hok⟩
              cases rnfa with
              | Err _ => cases ok_eq_ok_iff.mp hok
              | Ok _ =>
                have hinst_eq := ok_eq_ok_iff.mp hok; injection hinst_eq with hinst_eq; subst hinst_eq
                have ⟨huf0, huf1, huf2, huf3, huf4⟩ := (check_no_fixed_active_iff ..).mp hrnfa
                have hi_after : HostInvariants
                    { sense := inst.sense, objective := obj', decision_variables := inst.decision_variables,
                      fixed_values := fv', dependencies := deps', constraints := cons',
                      indicator_constraints := prop.indicators, one_hot_constraints := prop.one_hots,
                      sos1_constraints := prop.sos1s, next_constraint_id := prop.next_id } :=
                  { obj_vars := fun p hp => (hobj'_P p hp).1
                    fv_vars := hfv'_vars
                    deps_wf := hdeps'_wf
                    cons_vars := fun p hp t ht => ((hcons'_spec p hp).2.2 t ht).1
                    ind_vars := hprop.ind_vars
                    oh_vars := hprop.oh_vars
                    sos1_vars := hprop.sos1_vars
                    obj_unfixed := huf0, cons_unfixed := huf1, ind_unfixed := huf2
                    oh_unfixed := huf3, sos1_unfixed := huf4
                    obj_nodep := fun p hp d hd => (hobj'_P p hp).2 d (hdep_in _ hd)
                    cons_nodep := fun p hp t ht d hd => ((hcons'_spec p hp).2.2 t ht).2 d (hdep_in _ hd)
                    ind_nodep := fun p hp =>
                      ⟨fun d hd => (hprop.ind_nodep p hp).1 d (hdep_in _ hd),
                       fun t ht d hd => (hprop.ind_nodep p hp).2 t ht d (hdep_in _ hd)⟩
                    oh_nodep := fun p hp u hu d hd => hprop.oh_nodep p hp u hu d (hdep_in _ hd)
                    sos1_nodep := fun p hp u hu d hd => hprop.sos1_nodep p hp u hu d (hdep_in _ hd)
                    disj_ind_cons := fun p hp c hc => (hcons'_spec (p.1, c) hc).1.1 p.2 hp
                    disj_oh_cons := fun p hp c hc => (hcons'_spec (p.1, c) hc).1.2.1 p.2 hp
                    disj_oh_ind := hprop.disj_oh_ind
                    disj_sos1_cons := fun p hp c hc => (hcons'_spec (p.1, c) hc).1.2.2.1 p.2 hp
                    disj_sos1_ind := hprop.disj_sos1_ind
                    disj_sos1_oh := hprop.disj_sos1_oh
                    next_id_bound := fun nxt hnxt =>
                      ⟨fun p hp => (hcons'_spec p hp).1.2.2.2 nxt hnxt,
                       (hprop.next_id_bound nxt hnxt).2.1,
                       (hprop.next_id_bound nxt hnxt).2.2.1,
                       (hprop.next_id_bound nxt hnxt).2.2.2⟩ }
                exact ⟨hobj'_wf, hwf.2.1, fun p hp => (hcons'_spec p hp).2.1,
                  hprop.ind_wf, hprop.oh_ne, hprop.sos1_ne,
                  hostInvariants_to_from_full_parts hi_after, hfv'_dom⟩

/-! ## Shared sequential ID & `{0, 1}` derived-fix helpers -/

private def stepN (o : Option Std.U64) : Nat → Option Std.U64
  | 0 => o
  | k + 1 =>
    match stepN o k with
    | none => none
    | some v => U64.checked_add v 1#u64

private theorem stepN_some_val (lo : Std.U64) (k : Nat) (nxt : Std.U64)
    (h : stepN (some lo) k = some nxt) : nxt.val = lo.val + k := by
  induction k generalizing nxt with
  | zero =>
    simp only [stepN, Option.some.injEq] at h; rw [← h]; omega
  | succ k ih =>
    simp only [stepN] at h
    cases hk : stepN (some lo) k with
    | none => rw [hk] at h; cases h
    | some v =>
      rw [hk] at h
      have hv := ih v hk
      have hadd := u64_checked_add_one_eq_some h
      omega

private theorem step_next_id_eq (o : Option Std.U64) :
    instance.step_next_id o = ok (stepN o 1) := by
  unfold instance.step_next_id
  cases o <;> simp [stepN]

private theorem stepN_add (o : Option Std.U64) (a b : Nat) :
    stepN (stepN o a) b = stepN o (a + b) := by
  induction b with
  | zero => rfl
  | succ b ih => simp only [stepN, ih]; rfl

private def okCount {K A E : Type} (l : List (K × core.result.Result A E)) : Nat :=
  (l.filter (fun p => match p.2 with | .Ok _ => true | .Err _ => false)).length

private theorem mapInsertList_gt_all {V : Type} (k : Std.U64) (v : V) (l : List (Std.U64 × V))
    (hgt : ∀ p ∈ l, p.1.val < k.val) :
    (mapInsertList k v l).2 = l ++ [(k, v)] := by
  induction l with
  | nil => rfl
  | cons p tl ih =>
    rcases p with ⟨k', v'⟩
    have hlt : k'.val < k.val := hgt (k', v') List.mem_cons_self
    have hnot1 : ¬ (k.val < k'.val) := by omega
    have hnot2 : ¬ (k' = k) := fun h => by rw [h] at hlt; exact Nat.lt_irrefl _ hlt
    simp only [mapInsertList, hnot1, hnot2, ↓reduceIte]
    exact congrArg ((k', v') :: ·) (ih (fun q hq => hgt q (List.mem_cons_of_mem _ hq)))

private theorem okCount_append_ok {A E : Type} (k : Std.U64) (a : A)
    (l : List (Std.U64 × core.result.Result A E)) :
    okCount (l ++ [(k, .Ok a)]) = okCount l + 1 := by
  simp [okCount, List.filter_append]

private theorem okCount_append_err {A E : Type} (k : Std.U64) (e : E)
    (l : List (Std.U64 × core.result.Result A E)) :
    okCount (l ++ [(k, .Err e)]) = okCount l := by
  simp [okCount, List.filter_append]

private theorem merge_one_local_map_loop_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × ℚ)) (acc : collections.OrderedMap id.VariableID ℚ)
    (hit : ∀ p ∈ it, p.2 = 0 ∨ p.2 = 1)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : promotion.merge_one_local_map_loop ratScalar pvInst it view exactTol acc = ok (.Ok out)) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.merge_one_local_map_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
  | cons p tl ih =>
    rcases p with ⟨vid, val⟩
    unfold promotion.merge_one_local_map_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok] at hok
    have hcur := hit (vid, val) List.mem_cons_self
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    rcases bind_eq_ok hok with ⟨odv, _, hok⟩
    rcases bind_eq_ok hok with ⟨bdom, _, hok⟩
    cases bdom with
    | false => rw [if_neg (by decide)] at hok; simp only [ratScalar_clone, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
    | true =>
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨rck, _, hok⟩
      cases rck with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok _ =>
        simp only [try_branch_ok, ratScalar_clone, bind_ok] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(mapInsertList vid val acc.entries).2, _⟩ htl ?_ hok
        intro q hq
        rcases (mapInsertList_mem_iff acc.sorted vid val q).mp hq with rfl | ⟨hq', _⟩
        · exact hcur
        · exact hacc q hq'

private theorem merge_derived_fixes_loop_bin {V ID E : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (outs : collections.OrderedMap id.ConstraintID (promotion.ReifiedPromotion ID E))
    (derived : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ))
    (hder : ∀ d ∈ derived.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1)
    (fixes : collections.OrderedMap id.VariableID ℚ)
    (hfixes : ∀ p ∈ fixes.entries, p.2 = 0 ∨ p.2 = 1)
    (i : Usize) (_ : i.val ≤ derived.val.length)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : promotion.merge_derived_fixes_loop ratScalar pvInst view outs derived exactTol
      fixes i = ok (.Ok out)) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  unfold promotion.merge_derived_fixes_loop at hok
  by_cases hlt : i.val < derived.val.length
  · have hlt_u : i < alloc.vec.Vec.len derived := by
      rw [UScalar.lt_equiv]; simpa [alloc.vec.Vec.len] using hlt
    rw [if_pos hlt_u] at hok
    rcases bind_eq_ok hok with ⟨pair, hidx, hok⟩
    rcases pair with ⟨row_id, om⟩
    simp only [uncurry_apply_pair] at hok
    have hmem : (row_id, om) ∈ derived.val := by
      rw [vec_index_eq_ok derived i hlt] at hidx
      rw [← ok_eq_ok_iff.mp hidx]; exact List.getElem_mem hlt
    rcases bind_eq_ok hok with ⟨b_rej, _, hok⟩
    rcases usize_add_one_eq_ok i hlt derived.property with ⟨i1, hi1_eq, hi1_val⟩
    cases b_rej with
    | true =>
      rw [if_pos rfl, hi1_eq, bind_ok] at hok
      exact merge_derived_fixes_loop_bin pvInst view outs derived hder fixes hfixes i1 (by omega) hok
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨rm, hrm, hok⟩
      cases rm with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok fixes1 =>
        simp only [try_branch_ok, bind_ok, hi1_eq] at hok
        unfold promotion.merge_one_local_map collections.OrderedMap.iter at hrm
        rw [bind_ok] at hrm
        have hf1 := merge_one_local_map_loop_bin pvInst view om.entries fixes (hder _ hmem) hfixes hrm
        exact merge_derived_fixes_loop_bin pvInst view outs derived hder fixes1 hf1 i1 (by omega) hok
  · have hnot : ¬ (i < alloc.vec.Vec.len derived) := by
      rw [UScalar.lt_equiv]; simpa [alloc.vec.Vec.len] using hlt
    rw [if_neg hnot] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hfixes
termination_by derived.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

/-! ## Section 4: `reify_and_promote_one_hot` preserves `WellFormed` -/

private theorem stage_zeros_for_live_loop_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List Std.U64) (acc : collections.OrderedMap id.VariableID ℚ)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : promotion.stage_zeros_for_live_loop ratScalar pvInst it view exactTol 0 acc = ok (some out)) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.stage_zeros_for_live_loop collections.SetIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
  | cons cur tl ih =>
    unfold promotion.stage_zeros_for_live_loop collections.SetIter.next at hok
    simp only [variableID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨odv, _, hok⟩
    rcases bind_eq_ok hok with ⟨bdom, _, hok⟩
    cases bdom with
    | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
    | true =>
      rw [if_pos rfl] at hok
      simp only [ratScalar_clone, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      apply ih ⟨(mapInsertList cur 0 acc.entries).2, _⟩ ?_ hok
      intro q hq
      rcases (mapInsertList_mem_iff acc.sorted cur 0 q).mp hq with rfl | ⟨hq', _⟩
      · exact Or.inl rfl
      · exact hacc q hq'

private theorem reify_one_hot_row_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (row_id : id.ConstraintID) (members : collections.OrderedSet id.VariableID)
    {loc : collections.OrderedMap id.VariableID ℚ}
    (hok : promotion.reify_one_hot_row ratScalar pvInst view row_id members exactTol =
      ok (.LeftRegular loc)) :
    ∀ p ∈ loc.entries, p.2 = 0 ∨ p.2 = 1 := by
  unfold promotion.reify_one_hot_row at hok
  rcases bind_eq_ok hok with ⟨bany, _, hok⟩
  cases bany with
  | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
  | true =>
    rw [if_pos rfl] at hok
    rcases bind_eq_ok hok with ⟨rrl, _, hok⟩
    cases rrl with
    | Missing => cases ok_eq_ok_iff.mp hok
    | NonLinear _ => cases ok_eq_ok_iff.mp hok
    | Linear c =>
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨b1, _, hok⟩
      cases b1 with
      | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        rcases bind_eq_ok hok with ⟨rcard, _, hok⟩
        cases rcard with
        | Err _ => cases ok_eq_ok_iff.mp hok
        | Ok pair =>
          rcases pair with ⟨live, ones⟩
          rcases bind_eq_ok hok with ⟨_, _, hok⟩
          rcases bind_eq_ok hok with ⟨_, _, hok⟩
          rcases bind_eq_ok hok with ⟨_, _, hok⟩
          rcases bind_eq_ok hok with ⟨op, _, hok⟩
          rcases op with ⟨o, _⟩
          simp only [uncurry_apply_pair] at hok
          cases o with
          | none =>
            rcases bind_eq_ok hok with ⟨b2, _, hok⟩
            cases b2 with
            | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
            | true =>
              rw [if_pos rfl] at hok
              unfold collections.OrderedMap.new at hok; simp only [bind_ok] at hok
              have := ok_eq_ok_iff.mp hok; injection this with h; subst h
              intro _ hp; cases hp
          | some p =>
            rcases p with ⟨v, coeff⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨b2, _, hok⟩
            cases b2 with
            | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
            | true =>
              rw [if_pos rfl] at hok
              rcases bind_eq_ok hok with ⟨_, _, hok⟩
              rcases bind_eq_ok hok with ⟨b3, _, hok⟩
              cases b3 with
              | true =>
                rw [if_pos rfl] at hok
                rcases bind_eq_ok hok with ⟨ilen, _, hok⟩
                by_cases hi : ilen > 1#usize
                · rw [if_pos hi] at hok; cases ok_eq_ok_iff.mp hok
                · rw [if_neg hi] at hok
                  rcases bind_eq_ok hok with ⟨b4, _, hok⟩
                  cases b4 with
                  | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                  | false =>
                    rw [if_neg (by decide)] at hok
                    simp only [ratScalar_one, bind_ok] at hok
                    rcases bind_eq_ok hok with ⟨_, _, hok⟩
                    rcases bind_eq_ok hok with ⟨bok1, _, hok⟩
                    cases bok1 with
                    | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
                    | true =>
                      rw [if_pos rfl] at hok
                      unfold collections.OrderedMap.new collections.OrderedMap.insert at hok
                      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
                      have := ok_eq_ok_iff.mp hok; injection this with h; subst h
                      intro q hq; simp [mapInsertList] at hq; rw [hq]; exact Or.inr rfl
              | false =>
                rw [if_neg (by decide)] at hok
                by_cases ho1 : ones = 1#usize
                · rw [if_pos ho1] at hok
                  rcases bind_eq_ok hok with ⟨b4, _, hok⟩
                  cases b4 with
                  | false =>
                    rw [if_neg (by decide)] at hok
                    rcases bind_eq_ok hok with ⟨_, _, hok⟩
                    rcases bind_eq_ok hok with ⟨b5, _, hok⟩
                    cases b5 <;> simp at hok
                  | true =>
                    rw [if_pos rfl] at hok
                    rcases bind_eq_ok hok with ⟨b5, _, hok⟩
                    cases b5 with
                    | true =>
                      rw [if_pos rfl] at hok
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨b6, _, hok⟩
                      cases b6 <;> simp at hok
                    | false =>
                      rw [if_neg (by decide)] at hok
                      rcases bind_eq_ok hok with ⟨osz, hosz, hok⟩
                      cases osz with
                      | none => cases ok_eq_ok_iff.mp hok
                      | some m =>
                        have := ok_eq_ok_iff.mp hok; injection this with h; subst h
                        unfold promotion.stage_zeros_for_live collections.OrderedMap.new
                          collections.OrderedSet.iter at hosz
                        simp only [ratScalar_zero, bind_ok] at hosz
                        exact stage_zeros_for_live_loop_bin pvInst view live.entries
                          ⟨[], List.Pairwise.nil⟩ (fun _ hp => by cases hp) hosz
                · rw [if_neg ho1] at hok
                  rcases bind_eq_ok hok with ⟨_, _, hok⟩
                  rcases bind_eq_ok hok with ⟨b4, _, hok⟩
                  cases b4 <;> simp at hok

private theorem reify_one_hot_requests_loop_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × collections.OrderedSet id.VariableID))
    (pend : collections.OrderedSet id.ConstraintID)
    (outs : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
    (der : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ))
    (hder : ∀ d ∈ der.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1)
    {pend' : collections.OrderedSet id.ConstraintID}
    {outs' : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    {der' : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ)}
    (hok : promotion.reify_one_hot_requests_loop ratScalar pvInst it view exactTol
      pend outs der = ok (pend', outs', der')) :
    ∀ d ∈ der'.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing pend outs der with
  | nil =>
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; rcases Prod.mk.inj this with ⟨_, h2⟩
    rcases Prod.mk.inj h2 with ⟨_, rfl⟩; exact hder
  | cons hd tl ih =>
    rcases hd with ⟨rid, members⟩
    unfold promotion.reify_one_hot_requests_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨rr, hrr, hok⟩
    cases rr with
    | PendingNative =>
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, p1⟩
      simp only [uncurry_apply_pair] at hok
      exact ih p1 outs der hder hok
    | LeftRegular loc =>
      have hloc := reify_one_hot_row_bin pvInst view rid members hrr
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
      cases bemp with
      | true => rw [if_pos rfl] at hok; exact ih pend o1 der hder hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨der1, hder1, hok⟩
        have hv := vec_push_eq_ok hder1
        have hder1_bin : ∀ d ∈ der1.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1 := by
          intro d hd; rw [hv, List.mem_append, List.mem_singleton] at hd
          rcases hd with h1 | rfl; exact hder d h1; exact hloc
        exact ih pend o1 der1 hder1_bin hok
    | Infeasible _ | Rejected _ =>
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      exact ih pend o1 der hder hok

private theorem collect_binary_support_loop_wf
    (inst : instance.Instance ℚ) (it : List (Std.U64 × ℚ))
    (acc : collections.OrderedSet id.VariableID)
    (P : Std.U64 → Prop)
    (hit : ∀ p ∈ it, P p.1)
    (hacc : ∀ v ∈ acc.entries, P v ∧ ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    {out : collections.OrderedSet id.VariableID}
    (hok : promotion.collect_binary_support_loop ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      it inst acc = ok (.Ok out)) :
    ∀ v ∈ out.entries, P v ∧ ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.collect_binary_support_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
  | cons p tl ih =>
    rcases p with ⟨vid, _⟩
    unfold promotion.collect_binary_support_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have hdv_lu := (instance_view_consistent inst).1 vid
    dsimp only [instance.Instance.Insts.Ommx_corePromotionPromotionView] at hdv_lu
    rw [hdv_lu, bind_ok] at hok
    cases hlu : mapLookup vid inst.decision_variables.entries with
    | none => rw [hlu] at hok; cases ok_eq_ok_iff.mp hok
    | some dv =>
      rw [hlu] at hok
      have hdv_mem := (mapLookup_eq_some_iff inst.decision_variables.sorted vid dv).mp hlu
      unfold decision_variable.DecisionVariable.impl.kind at hok
      simp only [kind_ne_binary_bool, bind_ok] at hok
      cases hkd : dv.kind with
      | Binary =>
        simp only [hkd, Bool.false_eq_true, ↓reduceIte] at hok
        unfold collections.OrderedSet.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(setInsertList vid acc.entries).2, _⟩
          (fun q hq => hit q (List.mem_cons_of_mem _ hq)) ?_ hok
        intro u hu
        rcases (setInsertList_mem_iff acc.sorted vid u).mp hu with rfl | hu'
        · exact ⟨hit (u, _) List.mem_cons_self, dv, hdv_mem, hkd⟩
        · exact hacc u hu'
      | Continuous | Integer | SemiContinuous | SemiInteger | FiniteDomain =>
        simp only [hkd, ↓reduceIte] at hok; cases ok_eq_ok_iff.mp hok

private theorem build_one_hot_candidate_vars (inst : instance.Instance ℚ)
    (source_id : id.ConstraintID) {oh : one_hot.OneHotConstraint}
    (hok : promotion.build_one_hot_promotion_candidate ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      inst source_id = ok (.Ok oh)) :
    ∃ c, (source_id, c) ∈ inst.constraints.entries ∧
      ∀ v ∈ oh.variables.entries,
        (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
        ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary := by
  unfold promotion.build_one_hot_promotion_candidate at hok
  rcases bind_eq_ok hok with ⟨rrl, hrrl, hok⟩
  dsimp only [instance.Instance.Insts.Ommx_corePromotionPromotionView] at hrrl
  have hrr_lu := (instance_view_consistent inst).2.2.2.1 source_id
  cases hlu : mapLookup source_id inst.constraints.entries with
  | none =>
    rw [hlu] at hrr_lu; dsimp only at hrr_lu
    rcases hrr_lu with h1 | ⟨eq, h1⟩
    · rw [h1] at hrrl; have := ok_eq_ok_iff.mp hrrl; subst this; cases ok_eq_ok_iff.mp hok
    · rw [h1] at hrrl; have := ok_eq_ok_iff.mp hrrl; subst this
      rcases bind_eq_ok hok with ⟨b, _, hok⟩; cases b <;> simp at hok
  | some c =>
    rw [hlu] at hrr_lu; dsimp only at hrr_lu
    rw [hrr_lu] at hrrl; have := ok_eq_ok_iff.mp hrrl; subst this
    have hc_mem := (mapLookup_eq_some_iff inst.constraints.sorted source_id c).mp hlu
    rcases bind_eq_ok hok with ⟨_, _, hok⟩
    rcases bind_eq_ok hok with ⟨b1, _, hok⟩
    cases b1 with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      rw [if_neg (by decide)] at hok
      unfold constraint.Constraint.impl.function linear.Linear.impl.terms at hok
      simp only [bind_ok] at hok
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨op, _, hok⟩
      rcases op with ⟨o, _⟩
      simp only [uncurry_apply_pair] at hok
      cases o with
      | none => cases ok_eq_ok_iff.mp hok
      | some _ =>
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        rcases bind_eq_ok hok with ⟨rsup, hrsup, hok⟩
        cases rsup with
        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
        | Ok sup =>
          simp only [try_branch_ok, bind_ok] at hok
          unfold promotion.collect_binary_support collections.OrderedSet.new
            collections.OrderedMap.iter at hrsup
          simp only [bind_ok] at hrsup
          have hsup := collect_binary_support_loop_wf inst c.function.terms.entries
            ⟨[], List.Pairwise.nil⟩ (fun v => ∃ coeff, (v, coeff) ∈ c.function.terms.entries)
            (fun p hp => ⟨p.2, hp⟩) (fun _ h => by cases h) hrsup
          rcases bind_eq_ok hok with ⟨bcc, _, hok⟩
          cases bcc with
          | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
          | true =>
            rw [if_pos rfl] at hok
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨bc, _, hok⟩
            cases bc with
            | false => rw [if_neg (by decide)] at hok; simp only [ratScalar_clone, bind_ok] at hok; cases ok_eq_ok_iff.mp hok
            | true =>
              rw [if_pos rfl] at hok
              unfold one_hot.OneHotConstraint.new collections.OrderedSet.is_empty at hok
              simp only [bind_ok] at hok
              cases hemp : sup.entries.isEmpty with
              | true => rw [hemp, if_pos rfl] at hok; simp only [bind_ok] at hok; cases ok_eq_ok_iff.mp hok
              | false =>
                rw [hemp, if_neg (by decide)] at hok; simp only [bind_ok] at hok
                have := ok_eq_ok_iff.mp hok; injection this with h; subst h
                exact ⟨c, hc_mem, hsup⟩

private theorem check_one_hot_candidates_loop_vars (inst : instance.Instance ℚ)
    (it : List Std.U64)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result one_hot.OneHotConstraint (promotion.OneHotPromotionError ℚ)))
    (cnt : Usize)
    (hacc : ∀ p ∈ acc.entries, ∀ oh, p.2 = .Ok oh →
      ∃ c, (p.1, c) ∈ inst.constraints.entries ∧
        ∀ v ∈ oh.variables.entries,
          (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
          ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result one_hot.OneHotConstraint (promotion.OneHotPromotionError ℚ))}
    {cnt' : Usize}
    (hok : promotion.check_one_hot_candidates_loop ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      it inst acc cnt = ok (out, cnt')) :
    ∀ p ∈ out.entries, ∀ oh, p.2 = .Ok oh →
      ∃ c, (p.1, c) ∈ inst.constraints.entries ∧
        ∀ v ∈ oh.variables.entries,
          (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
          ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary := by
  induction it generalizing acc cnt with
  | nil =>
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next at hok
    simp only [bind_ok] at hok
    have h1 := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).1; subst h1; exact hacc
  | cons sid tl ih =>
    unfold promotion.check_one_hot_candidates_loop collections.SetIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨rb, hrb, hok⟩
    rcases bind_eq_ok hok with ⟨_, _, hok⟩
    rcases bind_eq_ok hok with ⟨cnt1, _, hok⟩
    unfold collections.OrderedMap.insert at hok
    simp only [constraintID_raw_id, bind_ok] at hok
    apply ih ⟨(mapInsertList sid rb acc.entries).2, _⟩ cnt1 ?_ hok
    intro q hq oh hoh
    rcases (mapInsertList_mem_iff acc.sorted sid rb q).mp hq with rfl | ⟨hq', _⟩
    · dsimp only at hoh; subst hoh; exact build_one_hot_candidate_vars inst sid hrb
    · exact hacc q hq' oh hoh

private theorem allocate_one_hot_ids_loop_seq (inst : instance.Instance ℚ) (lo : Std.U64)
    (it : List (Std.U64 × core.result.Result one_hot.OneHotConstraint (promotion.OneHotPromotionError ℚ)))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (cnt : Usize)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ)))
    (hsep : ∀ p ∈ acc.entries, ∀ q ∈ it, p.1.val < q.1.val)
    (hit_vars : ∀ p ∈ it, ∀ oh, p.2 = .Ok oh →
      ∃ c, (p.1, c) ∈ inst.constraints.entries ∧
        ∀ v ∈ oh.variables.entries,
          (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
          ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    (hacc_vars : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
        ∀ v ∈ pl.one_hot_constraint.variables.entries,
          (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
          ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary)
    (hacc_bound : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      lo.val ≤ pl.one_hot_constraint_id.val ∧ pl.one_hot_constraint_id.val < lo.val + okCount acc.entries)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ))}
    (hok : promotion.allocate_one_hot_ids_loop ratScalar it (stepN (some lo) (okCount acc.entries))
      cnt acc = ok out) :
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
        ∀ v ∈ pl.one_hot_constraint.variables.entries,
          (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
          ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      lo.val ≤ pl.one_hot_constraint_id.val ∧ pl.one_hot_constraint_id.val < lo.val + okCount out.entries) := by
  induction it generalizing acc with
  | nil =>
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have := ok_eq_ok_iff.mp hok; subst this; exact ⟨hacc_vars, hacc_bound⟩
  | cons hd tl ih =>
    rcases hd with ⟨k, r⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have hgt : ∀ p ∈ acc.entries, p.1.val < k.val := fun p hp => hsep p hp (k, r) List.mem_cons_self
    unfold promotion.allocate_one_hot_ids_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have htl_vars := fun p hp => hit_vars p (List.mem_cons_of_mem _ hp)
    cases r with
    | Err e =>
      dsimp only at hok
      rcases bind_eq_ok hok with ⟨trip, htrip, hok⟩
      rcases trip with ⟨n1, it2, ent⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok htrip with ⟨e', _, htrip⟩
      rcases Prod.mk.inj (ok_eq_ok_iff.mp htrip) with ⟨hn1, hp2⟩
      rcases Prod.mk.inj hp2 with ⟨hit2, hent⟩
      rw [← hn1, ← hit2, ← hent] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k (.Err e') acc.entries).2, _⟩
      have hcnt : okCount acc1.entries = okCount acc.entries := by
        change okCount (mapInsertList k (.Err e') acc.entries).2 = _
        rw [mapInsertList_gt_all k (.Err e') acc.entries hgt, okCount_append_err]
      rw [← hcnt] at hok
      have hm := fun q => (mapInsertList_mem_iff acc.sorted k (.Err e') q).mp
      exact ih htl acc1
        (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
        htl_vars
        (fun p hp pl hpl => by rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_vars p h pl hpl)
        (fun p hp pl hpl => by rw [hcnt]; rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_bound p h pl hpl)
        hok
    | Ok oh =>
      dsimp only at hok
      cases hst : stepN (some lo) (okCount acc.entries) with
      | none =>
        rw [hst] at hok
        simp only [bind_ok, uncurry_apply_pair] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set ent := core.result.Result.Err (promotion.OneHotPromotionError.ConstraintIDExhausted k cnt)
        set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k ent acc.entries).2, _⟩
        have hcnt : okCount acc1.entries = okCount acc.entries := by
          change okCount (mapInsertList k ent acc.entries).2 = _
          rw [mapInsertList_gt_all k ent acc.entries hgt, okCount_append_err]
        have hst1 : none = stepN (some lo) (okCount acc1.entries) := by rw [hcnt, hst]
        rw [hst1] at hok
        have hm := fun q => (mapInsertList_mem_iff acc.sorted k ent q).mp
        exact ih htl acc1
          (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
          htl_vars
          (fun p hp pl hpl => by rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_vars p h pl hpl)
          (fun p hp pl hpl => by rw [hcnt]; rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_bound p h pl hpl)
          hok
      | some v =>
        rw [hst] at hok
        have hv_val := stepN_some_val lo (okCount acc.entries) v hst
        have hcl_oh : one_hot.OneHotConstraint.Insts.CoreCloneClone.clone oh = ok oh := by
          unfold one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
            collections.OrderedSet.Insts.CoreCloneClone.clone
          cases oh; simp [bind_ok]
        unfold id.OneHotConstraintID.new at hok
        simp only [lift, hcl_oh, bind_ok, uncurry_apply_pair] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        set pl_new : promotion.PlannedOneHot :=
          { source_constraint_id := k, one_hot_constraint_id := v, one_hot_constraint := oh }
        set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k (.Ok pl_new) acc.entries).2, _⟩
        have hcnt : okCount acc1.entries = okCount acc.entries + 1 := by
          change okCount (mapInsertList k (.Ok pl_new) acc.entries).2 = _
          rw [mapInsertList_gt_all k (.Ok pl_new) acc.entries hgt, okCount_append_ok]
        have hst1 : U64.checked_add v 1#u64 = stepN (some lo) (okCount acc1.entries) := by
          rw [hcnt]; simp only [stepN, hst]
        rw [hst1] at hok
        have hm := fun q => (mapInsertList_mem_iff acc.sorted k (.Ok pl_new) q).mp
        exact ih htl acc1
          (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
          htl_vars
          (fun p hp pl hpl => by
            rcases hm p hp with rfl | ⟨h, _⟩
            · dsimp only at hpl; injection hpl with hpl; subst hpl
              exact hit_vars (k, .Ok oh) List.mem_cons_self oh rfl
            · exact hacc_vars p h pl hpl)
          (fun p hp pl hpl => by
            rw [hcnt]
            rcases hm p hp with rfl | ⟨h, _⟩
            · dsimp only at hpl; injection hpl with hpl; subst hpl
              dsimp only [pl_new]; omega
            · have := hacc_bound p h pl hpl; omega) hok

private theorem fold_native_one_hot_plan_loop_len
    (it : List (Std.U64 × core.result.Result promotion.PlannedOneHot (promotion.OneHotPromotionError ℚ)))
    (outs : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ)))
    (promos : alloc.vec.Vec promotion.PlannedOneHot)
    {outs' : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    {promos' : alloc.vec.Vec promotion.PlannedOneHot}
    (hok : promotion.fold_native_one_hot_plan_loop ratScalar it outs promos = ok (outs', promos')) :
    promos'.val.length = promos.val.length + okCount it ∧
    ∀ pl ∈ promos'.val, pl ∈ promos.val ∨ ∃ p ∈ it, p.2 = .Ok pl := by
  induction it generalizing outs promos with
  | nil =>
    unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have h2 := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).2; subst h2
    exact ⟨by simp [okCount], fun _ h => Or.inl h⟩
  | cons hd tl ih =>
    rcases hd with ⟨rid, r⟩
    unfold promotion.fold_native_one_hot_plan_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    cases r with
    | Err e =>
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      have ⟨hlen, hmem⟩ := ih o1 promos hok
      refine ⟨by simpa [okCount] using hlen, fun pl hpl => ?_⟩
      rcases hmem pl hpl with h1 | ⟨p, hp, hpeq⟩
      · exact Or.inl h1
      · exact Or.inr ⟨p, List.mem_cons_of_mem _ hp, hpeq⟩
    | Ok pl =>
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      have hcl : promotion.PlannedOneHot.Insts.CoreCloneClone.clone pl = ok pl := by
        unfold promotion.PlannedOneHot.Insts.CoreCloneClone.clone
          id.ConstraintID.Insts.CoreCloneClone.clone
          id.OneHotConstraintID.Insts.CoreCloneClone.clone
          one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
          collections.OrderedSet.Insts.CoreCloneClone.clone
        cases pl with | mk a b oh => cases oh; simp [bind_ok]
      rw [hcl, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨promos1, hpush, hok⟩
      have ⟨hlen, hmem⟩ := ih o1 promos1 hok
      have hpval := vec_push_eq_ok hpush
      refine ⟨by rw [hlen, hpval, List.length_append, List.length_singleton]; simp [okCount]; omega,
        fun pl' hpl' => ?_⟩
      rcases hmem pl' hpl' with h1 | ⟨p, hp, hpeq⟩
      · rw [hpval, List.mem_append, List.mem_singleton] at h1
        rcases h1 with h0 | heq
        · exact Or.inl h0
        · exact Or.inr ⟨(rid, .Ok pl), List.mem_cons_self, by rw [heq]⟩
      · exact Or.inr ⟨p, List.mem_cons_of_mem _ hp, hpeq⟩

private theorem commit_one_hot_promotions_loop_wf
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (ohs : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint)
    (nid : Option Std.U64) (promos : Slice promotion.PlannedOneHot)
    (i : Usize) (_ : i.val ≤ promos.val.length)
    {cons' : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {ohs' : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {nid' : Option Std.U64}
    (hok : instance.commit_one_hot_promotions_loop cons ohs nid promos i =
      ok (cons', ohs', nid')) :
    nid' = stepN nid (promos.val.length - i.val) ∧
    (∀ p ∈ cons'.entries, p ∈ cons.entries) ∧
    (∀ p ∈ ohs'.entries, p ∈ ohs.entries ∨
      ∃ pl ∈ promos.val, p = (pl.one_hot_constraint_id, pl.one_hot_constraint)) := by
  unfold instance.commit_one_hot_promotions_loop at hok
  by_cases hlt : i.val < promos.val.length
  · have hlt_u : i < Slice.len promos := by rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u] at hok
    rw [slice_index_eq_ok promos i hlt, bind_ok] at hok
    set pl := promos.val[i.val]
    have hpl_mem : pl ∈ promos.val := List.getElem_mem hlt
    have hcl : one_hot.OneHotConstraint.Insts.CoreCloneClone.clone pl.one_hot_constraint =
        ok pl.one_hot_constraint := by
      unfold one_hot.OneHotConstraint.Insts.CoreCloneClone.clone
        collections.OrderedSet.Insts.CoreCloneClone.clone
      cases pl.one_hot_constraint; simp [bind_ok]
    unfold collections.OrderedMap.remove at hok
    simp only [constraintID_raw_id, bind_ok] at hok
    change (do
      let ohc ← one_hot.OneHotConstraint.Insts.CoreCloneClone.clone pl.one_hot_constraint
      let (_, one_hots1) ← collections.OrderedMap.insert id.OneHotConstraintID.Insts.Ommx_coreIdIdKey
        ohs pl.one_hot_constraint_id ohc
      let next_id1 ← instance.step_next_id nid
      let i2 ← i + 1#usize
      instance.commit_one_hot_promotions_loop
        ⟨(mapRemoveList pl.source_constraint_id cons.entries).2, _⟩ one_hots1 next_id1 promos i2) =
      ok (cons', ohs', nid') at hok
    rw [hcl, bind_ok] at hok
    unfold collections.OrderedMap.insert at hok
    simp only [oneHotConstraintID_raw_id, step_next_id_eq, bind_ok, uncurry_apply_pair] at hok
    rcases usize_add_one_eq_ok i hlt promos.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    set cons1 : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
      ⟨(mapRemoveList pl.source_constraint_id cons.entries).2, _⟩
    set ohs1 : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint :=
      ⟨(mapInsertList pl.one_hot_constraint_id pl.one_hot_constraint ohs.entries).2, _⟩
    have ⟨hnid, hcs, hos⟩ := commit_one_hot_promotions_loop_wf cons1 ohs1 (stepN nid 1) promos
      i1 (by omega) hok
    refine ⟨?_, fun p hp => ((mapRemoveList_mem_iff cons.sorted pl.source_constraint_id p).mp (hcs p hp)).1,
      fun p hp => ?_⟩
    · rw [hnid, stepN_add]; congr 1; omega
    · rcases hos p hp with h1 | h2
      · rcases (mapInsertList_mem_iff ohs.sorted pl.one_hot_constraint_id pl.one_hot_constraint p).mp h1 with rfl | ⟨h0, _⟩
        · exact Or.inr ⟨pl, hpl_mem, rfl⟩
        · exact Or.inl h0
      · exact Or.inr h2
  · have hnot : ¬ (i < Slice.len promos) := by rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have := ok_eq_ok_iff.mp hok
    rcases Prod.mk.inj this with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
    have h0 : promos.val.length - i.val = 0 := by omega
    rw [h0]; exact ⟨rfl, fun _ h => h, fun _ h => Or.inl h⟩
termination_by promos.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

/-- Extracted `Instance::reify_and_promote_one_hot` preserves `WellFormed`. -/
theorem reify_promote_one_hot_preserves_wellFormed
    {inst inst_after : instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.VariableID))
    {report : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.OneHotConstraintID (promotion.OneHotReifyError ℚ))}
    (hok : instance.Instance.reify_and_promote_one_hot ratScalar inst request exactTol =
      ok (.Ok (inst_after, report))) :
    WellFormed inst_after := by
  have hi := wellFormed_to_hostInvariants hwf
  unfold instance.Instance.reify_and_promote_one_hot at hok
  rcases bind_eq_ok hok with ⟨rplan, hrplan, hok⟩
  cases rplan with
  | Err _ => cases ok_eq_ok_iff.mp hok
  | Ok plan =>
    have hpi := plan_reify_one_hot_view_internal
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      inst inst (instance_view_consistent inst) hwf request hrplan
    rcases hpi with ⟨_, _, hprom_val, _, _, hprom_ge, _⟩
    -- Extract `{0, 1}` derived fixes + promotion variable/ID bounds from `hrplan`:
    have ⟨hder_bin, hprom_vars, hprom_lt⟩ :
        (∀ p ∈ plan.derived_fixes.entries, p.2 = 0 ∨ p.2 = 1) ∧
        (∀ pl ∈ plan.promotions.val,
          ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
            ∀ v ∈ pl.one_hot_constraint.variables.entries,
              (∃ coeff, (v, coeff) ∈ c.function.terms.entries) ∧
              ∃ dv, (v, dv) ∈ inst.decision_variables.entries ∧ dv.kind = .Binary) ∧
        (∀ lo, inst.next_constraint_id = some lo →
          ∀ pl ∈ plan.promotions.val,
            lo.val ≤ pl.one_hot_constraint_id.val ∧
            pl.one_hot_constraint_id.val < lo.val + plan.promotions.val.length) := by
      unfold promotion.plan_reify_and_promote_one_hot at hrplan
      rcases bind_eq_ok hrplan with ⟨trip, hreq, hrplan⟩
      rcases trip with ⟨pend, init_outs, der⟩
      simp only [uncurry_apply_pair] at hrplan
      unfold promotion.reify_one_hot_requests collections.OrderedSet.new
        collections.OrderedMap.new collections.OrderedMap.iter at hreq
      simp only [bind_ok] at hreq
      have hder_b := reify_one_hot_requests_loop_bin _ inst request.entries
        ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩ (alloc.vec.Vec.new _)
        (fun d hd => by simp [alloc.vec.Vec.new] at hd) hreq
      rcases bind_eq_ok hrplan with ⟨native, hnative, hrplan⟩
      rcases bind_eq_ok hrplan with ⟨fpair, hfold, hrplan⟩
      rcases fpair with ⟨outs, promos⟩
      simp only [uncurry_apply_pair] at hrplan
      rcases bind_eq_ok hrplan with ⟨rmerge, hmerge, hrplan⟩
      cases rmerge with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hrplan; cases ok_eq_ok_iff.mp hrplan
      | Ok fixes =>
        simp only [try_branch_ok, bind_ok] at hrplan
        have hp_eq := ok_eq_ok_iff.mp hrplan; injection hp_eq with hp_eq; subst hp_eq
        unfold promotion.merge_derived_fixes collections.OrderedMap.new at hmerge
        rw [bind_ok] at hmerge
        have hfx_bin := merge_derived_fixes_loop_bin _ inst outs der hder_b
          ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) 0#usize (Nat.zero_le _) hmerge
        unfold promotion.fold_native_one_hot_plan collections.OrderedMap.iter at hfold
        rw [bind_ok] at hfold
        have ⟨hflen, hfmem⟩ := fold_native_one_hot_plan_loop_len native.entries init_outs
          (alloc.vec.Vec.new _) hfold
        change promos.val.length = 0 + okCount native.entries at hflen
        rw [Nat.zero_add] at hflen
        -- Analyze `plan_promote_one_hot`:
        unfold promotion.plan_promote_one_hot at hnative
        rcases bind_eq_ok hnative with ⟨cp, hchk, hnative⟩
        rcases cp with ⟨checked, pcnt⟩
        simp only [uncurry_apply_pair] at hnative
        unfold promotion.check_one_hot_candidates collections.OrderedMap.new
          collections.OrderedSet.iter at hchk
        simp only [bind_ok] at hchk
        have hchk_v := check_one_hot_candidates_loop_vars inst pend.entries
          ⟨[], List.Pairwise.nil⟩ 0#usize (fun _ h => by cases h) hchk
        unfold instance.Instance.Insts.Ommx_corePromotionPromotionView.next_constraint_id at hnative
        rw [bind_ok] at hnative
        rcases bind_eq_ok hnative with ⟨bcap, _, hnative⟩
        cases bcap with
        | false =>
          rw [if_neg (by decide)] at hnative
          unfold promotion.reject_for_id_exhaustion collections.OrderedMap.new
            collections.OrderedMap.iter at hnative
          simp only [bind_ok] at hnative
          have hno : ∀ p ∈ native.entries, ∀ pl, p.2 ≠ .Ok pl := by
            -- `promos` must be empty if `bcap = false`; prove directly by induction on `checked`:
            suffices ∀ (l : List (Std.U64 × core.result.Result one_hot.OneHotConstraint (promotion.OneHotPromotionError ℚ)))
                (acc out : collections.OrderedMap id.ConstraintID _),
                (∀ p ∈ acc.entries, ∀ pl, p.2 ≠ .Ok pl) →
                promotion.reject_for_id_exhaustion_loop ratScalar l pcnt acc = ok out →
                ∀ p ∈ out.entries, ∀ pl, p.2 ≠ .Ok pl from
              this checked.entries ⟨[], List.Pairwise.nil⟩ native (fun _ h => by cases h) hnative
            intro l; induction l with
            | nil =>
              intro acc out hacc h
              unfold promotion.reject_for_id_exhaustion_loop collections.MapIter.next at h
              simp only [bind_ok, uncurry_apply_pair] at h
              rw [← ok_eq_ok_iff.mp h]; exact hacc
            | cons p tl ih =>
              intro acc out hacc h
              unfold promotion.reject_for_id_exhaustion_loop collections.MapIter.next at h
              simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at h
              rcases bind_eq_ok h with ⟨_, _, h⟩
              unfold collections.OrderedMap.insert at h
              simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at h
              apply ih ⟨(mapInsertList p.1 _ acc.entries).2, _⟩ out ?_ h
              intro q hq pl
              rcases (mapInsertList_mem_iff acc.sorted p.1 _ q).mp hq with rfl | ⟨hq', _⟩
              · intro heq; cases heq
              · exact hacc q hq' pl
          refine ⟨hfx_bin, fun pl hpl => ?_, fun _ _ pl hpl => ?_⟩
          · rcases hfmem pl hpl with h0 | ⟨p, hp, hpeq⟩
            · simp [alloc.vec.Vec.new] at h0
            · exact absurd hpeq (hno p hp pl)
          · rcases hfmem pl hpl with h0 | ⟨p, hp, hpeq⟩
            · simp [alloc.vec.Vec.new] at h0
            · exact absurd hpeq (hno p hp pl)
        | true =>
          rw [if_pos rfl] at hnative
          unfold promotion.allocate_one_hot_ids collections.OrderedMap.new
            collections.OrderedMap.iter at hnative
          simp only [bind_ok] at hnative
          cases hnid : inst.next_constraint_id with
          | none =>
            refine ⟨hfx_bin, fun pl hpl => ?_, fun _ hlo => by cases hlo⟩
            rcases hprom_ge pl hpl with ⟨lo, hlo, _⟩; rw [hnid] at hlo; cases hlo
          | some lo =>
            rw [hnid] at hnative
            have ⟨hnat_v, hnat_b⟩ := allocate_one_hot_ids_loop_seq inst lo checked.entries
              checked.sorted pcnt ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hchk_v
              (fun _ h => by cases h) (fun _ h => by cases h) hnative
            refine ⟨hfx_bin, fun pl hpl => ?_, fun lo' hlo' pl hpl => ?_⟩
            · rcases hfmem pl hpl with h0 | ⟨p, hp, hpeq⟩
              · simp [alloc.vec.Vec.new] at h0
              · exact hnat_v p hp pl hpeq
            · injection hlo' with hlo'; subst hlo'
              rcases hfmem pl hpl with h0 | ⟨p, hp, hpeq⟩
              · simp [alloc.vec.Vec.new] at h0
              · rw [hflen]; exact hnat_b p hp pl hpeq
    -- Step through `commit_one_hot_promotions` and optional `apply_derived_fixes`:
    rcases bind_eq_ok hok with ⟨guarded, _, hok⟩
    rcases bind_eq_ok hok with ⟨ctrip, hcom, hok⟩
    rcases ctrip with ⟨cons_m, ohs_m, nid_m⟩
    simp only [uncurry_apply_pair] at hok
    unfold instance.commit_one_hot_promotions at hcom
    have ⟨hnid_m, hcons_sub, hohs_sub⟩ := commit_one_hot_promotions_loop_wf inst.constraints
      inst.one_hot_constraints inst.next_constraint_id (alloc.vec.Vec.deref plan.promotions)
      0#usize (Nat.zero_le _) hcom
    have hdv_eq : (alloc.vec.Vec.deref plan.promotions).val = plan.promotions.val := by
      simp [alloc.vec.Vec.deref]
    rw [hdv_eq] at hnid_m hohs_sub
    have hsub0 : plan.promotions.val.length - (0#usize).val = plan.promotions.val.length := by
      simp
    rw [hsub0] at hnid_m
    let inst_mid : instance.Instance ℚ :=
      { inst with constraints := cons_m, one_hot_constraints := ohs_m, next_constraint_id := nid_m }
    have hi_mid : HostInvariants inst_mid :=
      { obj_vars := hi.obj_vars, fv_vars := hi.fv_vars, deps_wf := hi.deps_wf
        cons_vars := fun p hp => hi.cons_vars p (hcons_sub p hp)
        ind_vars := hi.ind_vars
        oh_vars := fun p hp v hv => by
          rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.oh_vars p h0 v hv
          · rcases hprom_vars pl hpl with ⟨_, _, hvs⟩; exact (hvs v hv).2
        sos1_vars := hi.sos1_vars
        obj_unfixed := hi.obj_unfixed
        cons_unfixed := fun p hp => hi.cons_unfixed p (hcons_sub p hp)
        ind_unfixed := hi.ind_unfixed
        oh_unfixed := fun p hp u hu v => by
          rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.oh_unfixed p h0 u hu v
          · rcases hprom_vars pl hpl with ⟨c, hc, hvs⟩
            rcases (hvs u hu).1 with ⟨coeff, hterm⟩
            exact hi.cons_unfixed (pl.source_constraint_id, c) hc (u, coeff) hterm v
        sos1_unfixed := hi.sos1_unfixed
        obj_nodep := hi.obj_nodep
        cons_nodep := fun p hp => hi.cons_nodep p (hcons_sub p hp)
        ind_nodep := hi.ind_nodep
        oh_nodep := fun p hp u hu d => by
          rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.oh_nodep p h0 u hu d
          · rcases hprom_vars pl hpl with ⟨c, hc, hvs⟩
            rcases (hvs u hu).1 with ⟨coeff, hterm⟩
            exact hi.cons_nodep (pl.source_constraint_id, c) hc (u, coeff) hterm d
        sos1_nodep := hi.sos1_nodep
        disj_ind_cons := fun p hp c hc => hi.disj_ind_cons p hp c (hcons_sub _ hc)
        disj_oh_cons := fun p hp c hc => by
          rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.disj_oh_cons p h0 c (hcons_sub _ hc)
          · rcases hprom_ge pl hpl with ⟨lo, hlo, hge⟩
            have hlt := (hi.next_id_bound lo hlo).1 (pl.one_hot_constraint_id, c) (hcons_sub _ hc)
            dsimp only at hlt; omega
        disj_oh_ind := fun p hp ic hic => by
          rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.disj_oh_ind p h0 ic hic
          · rcases hprom_ge pl hpl with ⟨lo, hlo, hge⟩
            have hlt := (hi.next_id_bound lo hlo).2.1 (pl.one_hot_constraint_id, ic) hic
            dsimp only at hlt; omega
        disj_sos1_cons := fun p hp c hc => hi.disj_sos1_cons p hp c (hcons_sub _ hc)
        disj_sos1_ind := hi.disj_sos1_ind
        disj_sos1_oh := fun p hp oh hoh => by
          rcases hohs_sub (p.1, oh) hoh with h0 | ⟨pl, hpl, heq⟩
          · exact hi.disj_sos1_oh p hp oh h0
          · rcases hprom_ge pl hpl with ⟨lo, hlo, hge⟩
            have hp1 : p.1 = pl.one_hot_constraint_id := congrArg Prod.fst heq
            have hlt := (hi.next_id_bound lo hlo).2.2.2 p hp
            rw [hp1] at hlt; omega
        next_id_bound := fun nxt hnxt => by
          dsimp only [inst_mid] at hnxt
          rw [hnid_m] at hnxt
          have hstep_none : ∀ n, stepN none n = none := fun n => by
            induction n with | zero => rfl | succ n ih => simp [stepN, ih]
          cases hnid0 : inst.next_constraint_id with
          | none =>
            rw [hnid0, hstep_none] at hnxt; cases hnxt
          | some lo =>
            rw [hnid0] at hnxt
            have hnxt_val := stepN_some_val lo plan.promotions.val.length nxt hnxt
            have ⟨h1, h2, h3, h4⟩ := hi.next_id_bound lo hnid0
            refine ⟨fun p hp => by have := h1 p (hcons_sub p hp); omega,
              fun p hp => by have := h2 p hp; omega,
              fun p hp => ?_,
              fun p hp => by have := h4 p hp; omega⟩
            rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
            · have := h3 p h0; omega
            · have := (hprom_lt lo hnid0 pl hpl).2; dsimp only; omega }
    have hwf_mid : WellFormed inst_mid :=
      ⟨hwf.1, hwf.2.1, fun p hp => hwf.2.2.1 p (hcons_sub p hp), hwf.2.2.2.1,
       fun p hp => by
         rcases hohs_sub p hp with h0 | ⟨pl, hpl, rfl⟩
         · exact hwf.2.2.2.2.1 p h0
         · rcases hprom_val pl hpl with ⟨_, _, hne, _, _⟩; exact hne,
       hwf.2.2.2.2.2.1, hostInvariants_to_from_full_parts hi_mid, hwf.2.2.2.2.2.2.2⟩
    rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
    cases bemp with
    | true =>
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨hinst, _⟩
      rw [← hinst]; exact hwf_mid
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨radf, hradf, hok⟩
      cases radf with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok inst_adf =>
        simp only [try_branch_ok, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨hinst, _⟩
        rw [← hinst]
        exact apply_derived_fixes_preserves_wellFormed hwf_mid plan.derived_fixes guarded hder_bin hradf

/-! ## Section 5: `reify_and_promote_sos1_big_m` preserves `WellFormed` -/

private theorem stage_local_fix_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (vid : id.VariableID) (val : ℚ) (hval : val = 0 ∨ val = 1)
    (acc : collections.OrderedMap id.VariableID ℚ)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    {b : Bool} {out : collections.OrderedMap id.VariableID ℚ}
    (hok : sos1_promotion.stage_local_fix ratScalar pvInst view vid val exactTol acc = ok (b, out)) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  unfold sos1_promotion.stage_local_fix at hok
  rcases bind_eq_ok hok with ⟨_, _, hok⟩
  rcases bind_eq_ok hok with ⟨bdom, _, hok⟩
  cases bdom with
  | false => rw [if_neg (by decide)] at hok; rw [← (Prod.mk.inj (ok_eq_ok_iff.mp hok)).2]; exact hacc
  | true =>
    rw [if_pos rfl] at hok
    rcases bind_eq_ok hok with ⟨bconf, _, hok⟩
    cases bconf with
    | true => rw [if_pos rfl] at hok; rw [← (Prod.mk.inj (ok_eq_ok_iff.mp hok)).2]; exact hacc
    | false =>
      rw [if_neg (by decide)] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      rw [← (Prod.mk.inj (ok_eq_ok_iff.mp hok)).2]
      intro q hq
      rcases (mapInsertList_mem_iff acc.sorted vid val q).mp hq with rfl | ⟨hq', _⟩
      · exact hval
      · exact hacc q hq'

private theorem stage_live_selector_fixes_loop_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List Std.U64) (forced : collections.OrderedSet id.VariableID)
    (acc : collections.OrderedMap id.VariableID ℚ)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : sos1_promotion.stage_live_selector_fixes_loop ratScalar pvInst it view forced exactTol acc =
      ok (some out)) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing acc with
  | nil =>
    unfold sos1_promotion.stage_live_selector_fixes_loop collections.SetIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
  | cons y tl ih =>
    unfold sos1_promotion.stage_live_selector_fixes_loop collections.SetIter.next at hok
    simp only [variableID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨bf, _, hok⟩
    rcases bind_eq_ok hok with ⟨val, hval_eq, hok⟩
    have hval : val = 0 ∨ val = 1 := by
      cases bf with
      | true => rw [if_pos rfl] at hval_eq; simp only [ratScalar_one] at hval_eq; exact Or.inr (ok_eq_ok_iff.mp hval_eq).symm
      | false => rw [if_neg (by decide)] at hval_eq; simp only [ratScalar_zero] at hval_eq; exact Or.inl (ok_eq_ok_iff.mp hval_eq).symm
    rcases bind_eq_ok hok with ⟨sp, hsp, hok⟩
    rcases sp with ⟨ok1, acc1⟩
    simp only [uncurry_apply_pair] at hok
    cases ok1 with
    | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
    | true =>
      rw [if_pos rfl] at hok
      exact ih acc1 (stage_local_fix_bin pvInst view y val hval acc hacc hsp) hok

private theorem stage_off_member_fixes_loop_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (off : Slice (id.VariableID × id.VariableID)) (full : Bool)
    (forced : collections.OrderedSet id.VariableID)
    (acc : collections.OrderedMap id.VariableID ℚ)
    (hacc : ∀ p ∈ acc.entries, p.2 = 0 ∨ p.2 = 1)
    (i : Usize) (_ : i.val ≤ off.val.length)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : sos1_promotion.stage_off_member_fixes_loop ratScalar pvInst 0 view off full forced exactTol
      acc 0 i = ok (some out)) :
    ∀ p ∈ out.entries, p.2 = 0 ∨ p.2 = 1 := by
  unfold sos1_promotion.stage_off_member_fixes_loop at hok
  by_cases hlt : i.val < off.val.length
  · have hlt_u : i < Slice.len off := by rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u] at hok
    rcases bind_eq_ok hok with ⟨pair, _, hok⟩
    rcases pair with ⟨x, y⟩
    rcases bind_eq_ok hok with ⟨bsel, _, hok⟩
    rcases usize_add_one_eq_ok i hlt off.property with ⟨i1, hi1_eq, hi1_val⟩
    cases bsel with
    | true =>
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨sp, hsp, hok⟩
      rcases sp with ⟨ok1, acc1⟩
      simp only [uncurry_apply_pair] at hok
      cases ok1 with
      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
      | true =>
        rw [if_pos rfl, hi1_eq, bind_ok] at hok
        exact stage_off_member_fixes_loop_bin pvInst view off full forced acc1
          (stage_local_fix_bin pvInst view x 0 (Or.inl rfl) acc hacc hsp) i1 (by omega) hok
    | false =>
      rw [if_neg (by decide)] at hok
      cases full with
      | false =>
        rw [if_neg (by decide), hi1_eq, bind_ok] at hok
        exact stage_off_member_fixes_loop_bin pvInst view off false forced acc hacc i1 (by omega) hok
      | true =>
        rw [if_pos rfl] at hok
        rcases bind_eq_ok hok with ⟨bf, _, hok⟩
        cases bf with
        | true =>
          rw [if_pos rfl, hi1_eq, bind_ok] at hok
          exact stage_off_member_fixes_loop_bin pvInst view off true forced acc hacc i1 (by omega) hok
        | false =>
          rw [if_neg (by decide)] at hok
          rcases bind_eq_ok hok with ⟨sp, hsp, hok⟩
          rcases sp with ⟨ok1, acc1⟩
          simp only [uncurry_apply_pair] at hok
          cases ok1 with
          | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
          | true =>
            rw [if_pos rfl, hi1_eq, bind_ok] at hok
            exact stage_off_member_fixes_loop_bin pvInst view off true forced acc1
              (stage_local_fix_bin pvInst view x 0 (Or.inl rfl) acc hacc hsp) i1 (by omega) hok
  · have hnot : ¬ (i < Slice.len off) := by rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
termination_by off.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

private theorem reify_sos1_row_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (row_id : id.ConstraintID)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    {rr : sos1_promotion.Sos1RowReify ℚ}
    (hok : sos1_promotion.reify_sos1_row ratScalar pvInst view row_id claims exactTol = ok rr) :
    (∀ loc, rr = .LeftRegular loc → ∀ p ∈ loc.entries, p.2 = 0 ∨ p.2 = 1) ∧
    (∀ r2 loc, rr = .PendingNative r2 loc → ∀ p ∈ loc.entries, p.2 = 0 ∨ p.2 = 1) := by
  unfold sos1_promotion.reify_sos1_row at hok
  rcases bind_eq_ok hok with ⟨bany, _, hok⟩
  cases bany with
  | false =>
    rw [if_neg (by decide)] at hok
    rcases bind_eq_ok hok with ⟨_, _, hok⟩
    unfold collections.OrderedMap.new at hok; simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; subst this
    exact ⟨(fun _ h => by cases h), (fun _ loc h => by injection h with _ h; subst h; intro _ hp; cases hp)⟩
  | true =>
    rw [if_pos rfl] at hok
    rcases bind_eq_ok hok with ⟨rrl, _, hok⟩
    cases rrl with
    | Missing => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
    | NonLinear _ => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
    | Linear c =>
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨b1, _, hok⟩
      cases b1 with
      | true => rw [if_pos rfl] at hok; have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨rsel, _, hok⟩
        cases rsel with
        | Err _ => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
        | Ok _ =>
          rcases bind_eq_ok hok with ⟨_, _, hok⟩
          rcases bind_eq_ok hok with ⟨rcard, _, hok⟩
          cases rcard with
          | Err _ => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
          | Ok pair =>
            rcases pair with ⟨live, ones⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨_, _, hok⟩
            rcases bind_eq_ok hok with ⟨b2, _, hok⟩
            cases b2 with
            | false => rw [if_neg (by decide)] at hok; have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
            | true =>
              rw [if_pos rfl] at hok
              rcases bind_eq_ok hok with ⟨_, _, hok⟩
              rcases bind_eq_ok hok with ⟨b3, _, hok⟩
              cases b3 with
              | false => rw [if_neg (by decide)] at hok; have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
              | true =>
                rw [if_pos rfl] at hok
                by_cases ho1 : ones > 1#usize
                · rw [if_pos ho1] at hok; have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
                · rw [if_neg ho1] at hok
                  rcases bind_eq_ok hok with ⟨sscr, _, hok⟩
                  cases sscr with
                  | Infeasible _ | Rejected _ =>
                    have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
                  | Ok r2 f o =>
                    rcases bind_eq_ok hok with ⟨_, _, hok⟩
                    rcases bind_eq_ok hok with ⟨i1, _, hok⟩
                    by_cases hi1 : i1 > 1#usize
                    · rw [if_pos hi1] at hok; have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
                    · rw [if_neg hi1] at hok
                      rcases bind_eq_ok hok with ⟨full, _, hok⟩
                      unfold collections.OrderedMap.new at hok; simp only [bind_ok] at hok
                      cases full with
                      | true =>
                        rw [if_pos rfl] at hok
                        rcases bind_eq_ok hok with ⟨o1, ho1_eq, hok⟩
                        cases o1 with
                        | none => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
                        | some m =>
                          unfold sos1_promotion.stage_live_selector_fixes collections.OrderedSet.iter at ho1_eq
                          rw [bind_ok] at ho1_eq
                          have hm_bin := stage_live_selector_fixes_loop_bin pvInst view live.entries f
                            ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) ho1_eq
                          rcases bind_eq_ok hok with ⟨o2, ho2_eq, hok⟩
                          cases o2 with
                          | none => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
                          | some m1 =>
                            unfold sos1_promotion.stage_off_member_fixes at ho2_eq
                            simp only [ratScalar_zero, bind_ok] at ho2_eq
                            have hm1_bin := stage_off_member_fixes_loop_bin pvInst view _ true f m hm_bin
                              0#usize (Nat.zero_le _) ho2_eq
                            dsimp only at hok
                            rw [if_pos rfl] at hok
                            have := ok_eq_ok_iff.mp hok; subst this
                            exact ⟨(fun loc h => by injection h with h; subst h; exact hm1_bin),
                              (fun _ _ h => by cases h)⟩
                      | false =>
                        rw [if_neg (by decide)] at hok
                        rcases bind_eq_ok hok with ⟨o1, ho1_eq, hok⟩
                        cases o1 with
                        | none => have := ok_eq_ok_iff.mp hok; subst this; exact ⟨(fun _ h => by cases h), (fun _ _ h => by cases h)⟩
                        | some m =>
                          unfold sos1_promotion.stage_off_member_fixes at ho1_eq
                          simp only [ratScalar_zero, bind_ok] at ho1_eq
                          have hm_bin := stage_off_member_fixes_loop_bin pvInst view _ false f
                            ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) 0#usize (Nat.zero_le _) ho1_eq
                          dsimp only at hok
                          rw [if_neg (by decide)] at hok
                          rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
                          cases bemp with
                          | true =>
                            rw [if_pos rfl] at hok; have := ok_eq_ok_iff.mp hok; subst this
                            exact ⟨(fun loc h => by injection h with h; subst h; exact hm_bin),
                              (fun _ _ h => by cases h)⟩
                          | false =>
                            rw [if_neg (by decide)] at hok; have := ok_eq_ok_iff.mp hok; subst this
                            exact ⟨(fun _ h => by cases h),
                              (fun _ loc h => by injection h with _ h; subst h; exact hm_bin)⟩

private theorem reify_sos1_requests_loop_bin {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (pend : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (outs : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
    (der : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ))
    (hder : ∀ d ∈ der.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1)
    {pend' : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)}
    {outs' : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ))}
    {der' : alloc.vec.Vec (id.ConstraintID × collections.OrderedMap id.VariableID ℚ)}
    (hok : sos1_promotion.reify_sos1_requests_loop ratScalar pvInst it view exactTol
      pend outs der = ok (pend', outs', der')) :
    ∀ d ∈ der'.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1 := by
  induction it generalizing pend outs der with
  | nil =>
    unfold sos1_promotion.reify_sos1_requests_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; rcases Prod.mk.inj this with ⟨_, h2⟩
    rcases Prod.mk.inj h2 with ⟨_, rfl⟩; exact hder
  | cons hd tl ih =>
    rcases hd with ⟨rid, claims⟩
    unfold sos1_promotion.reify_sos1_requests_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨rr, hrr, hok⟩
    have ⟨hlr_bin, hpn_bin⟩ := reify_sos1_row_bin pvInst view rid claims hrr
    cases rr with
    | PendingNative r2 loc =>
      have hloc := hpn_bin r2 loc rfl
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, p1⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
      cases bemp with
      | true => rw [if_pos rfl] at hok; exact ih p1 outs der hder hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨der1, hder1, hok⟩
        have hv := vec_push_eq_ok hder1
        have hder1_bin : ∀ d ∈ der1.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1 := by
          intro d hd; rw [hv, List.mem_append, List.mem_singleton] at hd
          rcases hd with h1 | rfl; exact hder d h1; exact hloc
        exact ih p1 outs der1 hder1_bin hok
    | LeftRegular loc =>
      have hloc := hlr_bin loc rfl
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
      cases bemp with
      | true => rw [if_pos rfl] at hok; exact ih pend o1 der hder hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨der1, hder1, hok⟩
        have hv := vec_push_eq_ok hder1
        have hder1_bin : ∀ d ∈ der1.val, ∀ p ∈ d.2.entries, p.2 = 0 ∨ p.2 = 1 := by
          intro d hd; rw [hv, List.mem_append, List.mem_singleton] at hd
          rcases hd with h1 | rfl; exact hder d h1; exact hloc
        exact ih pend o1 der1 hder1_bin hok
    | Infeasible _ | Rejected _ =>
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      exact ih pend o1 der hder hok

private theorem collect_sos1_link_bounds_loop_keys {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × sos1_promotion.Sos1BigMSelectorClaim))
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (lb : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (sels : collections.OrderedSet id.VariableID)
    (P : Std.U64 → Prop)
    (hit : ∀ p ∈ it,
      ∀ s ul ll, sos1_promotion.Sos1BigMSelectorClaim.linked_selector p.2 = ok (some (s, ul, ll)) →
        P p.1 ∧ P s)
    (hlb : ∀ p ∈ lb.entries, P p.1)
    {out : collections.OrderedMap id.VariableID (bound.Bound ℚ)}
    (hok : sos1_promotion.collect_sos1_link_bounds_loop ratScalar pvInst it view claims lb sels 0 1 =
      ok (.Ok out)) :
    ∀ p ∈ out.entries, P p.1 := by
  induction it generalizing lb sels with
  | nil =>
    unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hlb
  | cons hd tl ih =>
    rcases hd with ⟨member, claim⟩
    unfold sos1_promotion.collect_sos1_link_bounds_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok] at hok
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    rcases bind_eq_ok hok with ⟨ols, hols, hok⟩
    cases ols with
    | none => exact ih lb sels htl hlb hok
    | some parts =>
      rcases parts with ⟨sel, ul, ll⟩
      have ⟨hPm, hPs⟩ := hit (member, claim) List.mem_cons_self sel ul ll hols
      rcases bind_eq_ok hok with ⟨bcol, _, hok⟩
      cases bcol with
      | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
      | false =>
        rw [if_neg (by decide)] at hok
        rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨bnew, sels1⟩
        simp only [uncurry_apply_pair] at hok
        cases bnew with
        | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
        | true =>
          rw [if_pos rfl] at hok
          rcases bind_eq_ok hok with ⟨odv, _, hok⟩
          cases odv with
          | none => cases ok_eq_ok_iff.mp hok
          | some _ =>
            rcases bind_eq_ok hok with ⟨odv1, _, hok⟩
            cases odv1 with
            | none => cases ok_eq_ok_iff.mp hok
            | some _ =>
              rcases bind_eq_ok hok with ⟨_, _, hok⟩
              rcases bind_eq_ok hok with ⟨b2, _, hok⟩
              cases b2 with
              | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
              | false =>
                rw [if_neg (by decide)] at hok
                rcases bind_eq_ok hok with ⟨_, _, hok⟩
                rcases bind_eq_ok hok with ⟨_, _, hok⟩
                rcases bind_eq_ok hok with ⟨_, _, hok⟩
                rcases bind_eq_ok hok with ⟨_, _, hok⟩
                rcases bind_eq_ok hok with ⟨_, _, hok⟩
                rcases bind_eq_ok hok with ⟨_, _, hok⟩
                rcases bind_eq_ok hok with ⟨r1, _, hok⟩
                cases r1 with
                | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
                | Ok _ =>
                  simp only [try_branch_ok, bind_ok] at hok
                  rcases bind_eq_ok hok with ⟨r2, _, hok⟩
                  cases r2 with
                  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
                  | Ok _ =>
                    simp only [try_branch_ok, bind_ok] at hok
                    rcases bind_eq_ok hok with ⟨r3, _, hok⟩
                    cases r3 with
                    | Err _ => cases ok_eq_ok_iff.mp hok
                    | Ok b5 =>
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨r4, _, hok⟩
                      cases r4 with
                      | Err _ => cases ok_eq_ok_iff.mp hok
                      | Ok b7 =>
                        unfold collections.OrderedMap.insert at hok
                        simp only [variableID_raw_id, bind_ok] at hok
                        set lb1 : collections.OrderedMap id.VariableID (bound.Bound ℚ) :=
                          ⟨(mapInsertList member b5 lb.entries).2, _⟩
                        set lb2 : collections.OrderedMap id.VariableID (bound.Bound ℚ) :=
                          ⟨(mapInsertList sel b7 lb1.entries).2, _⟩
                        apply ih lb2 sels1 htl ?_ hok
                        intro q hq
                        rcases (mapInsertList_mem_iff lb1.sorted sel b7 q).mp hq with rfl | ⟨hq1, _⟩
                        · exact hPs
                        · rcases (mapInsertList_mem_iff lb.sorted member b5 q).mp hq1 with rfl | ⟨hq0, _⟩
                          · exact hPm
                          · exact hlb q hq0

private theorem clip_link_bounds_loop_keys {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × bound.Bound ℚ))
    (acc : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (P : Std.U64 → Prop) (hit : ∀ p ∈ it, P p.1) (hacc : ∀ p ∈ acc.entries, P p.1)
    {out : collections.OrderedMap id.VariableID (bound.Bound ℚ)}
    (hok : sos1_promotion.clip_link_bounds_loop ratScalar pvInst it view acc = ok (.Ok out)) :
    ∀ p ∈ out.entries, P p.1 := by
  induction it generalizing acc with
  | nil =>
    unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h; subst h; exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨vid, interval⟩
    unfold sos1_promotion.clip_link_bounds_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok] at hok
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    rcases bind_eq_ok hok with ⟨odv, _, hok⟩
    cases odv with
    | none => cases ok_eq_ok_iff.mp hok
    | some _ =>
      rcases bind_eq_ok hok with ⟨ob, _, hok⟩
      cases ob with
      | none => cases ok_eq_ok_iff.mp hok
      | some b =>
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        rcases bind_eq_ok hok with ⟨beq, _, hok⟩
        cases beq with
        | true => rw [if_pos rfl] at hok; exact ih acc htl hacc hok
        | false =>
          rw [if_neg (by decide)] at hok
          unfold collections.OrderedMap.insert at hok
          simp only [variableID_raw_id, bind_ok] at hok
          apply ih ⟨(mapInsertList vid b acc.entries).2, _⟩ htl ?_ hok
          intro q hq
          rcases (mapInsertList_mem_iff acc.sorted vid b q).mp hq with rfl | ⟨hq0, _⟩
          · exact hit (vid, interval) List.mem_cons_self
          · exact hacc q hq0

private theorem validate_sos1_members_loop_members_fresh {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × sos1_promotion.Sos1BigMSelectorClaim))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (tb : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (mems : collections.OrderedSet id.VariableID)
    (fres : collections.OrderedMap id.VariableID id.VariableID)
    (rel : collections.OrderedSet id.ConstraintID)
    {mems' : collections.OrderedSet id.VariableID}
    {fres' : collections.OrderedMap id.VariableID id.VariableID}
    {rel' : collections.OrderedSet id.ConstraintID}
    (hok : sos1_promotion.validate_sos1_members_loop ratScalar pvInst it view tb
      mems fres rel 0 1 = ok (.Ok (mems', fres', rel'))) :
    (∀ p ∈ it, p.1 ∈ mems'.entries ∧
      ∀ s ul ll, sos1_promotion.Sos1BigMSelectorClaim.linked_selector p.2 = ok (some (s, ul, ll)) →
        (p.1, s) ∈ fres'.entries) ∧
    (∀ v ∈ mems.entries, v ∈ mems'.entries) ∧
    (∀ p ∈ fres.entries, (∀ q ∈ it, q.1 ≠ p.1) → p ∈ fres'.entries) := by
  induction it generalizing mems fres rel with
  | nil =>
    unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := ok_eq_ok_iff.mp hok; injection this with h
    rcases Prod.mk.inj h with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
    exact ⟨(fun _ hp => by cases hp), (fun _ h => h), (fun _ h _ => h)⟩
  | cons hd tl ih =>
    rcases hd with ⟨member, claim⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl_pw⟩
    unfold sos1_promotion.validate_sos1_members_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨odv, _, hok⟩
    cases odv with
    | none => cases ok_eq_ok_iff.mp hok
    | some _ =>
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨b1, _, hok⟩
      cases b1 with
      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
      | true =>
        rw [if_pos rfl] at hok
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        rcases bind_eq_ok hok with ⟨b2, _, hok⟩
        cases b2 with
        | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
        | false =>
          rw [if_neg (by decide)] at hok
          rcases bind_eq_ok hok with ⟨o2, _, hok⟩
          cases h3 : core.option.Option.is_some o2 with
          | true => rw [h3, if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
          | false =>
            rw [h3, if_neg (by decide)] at hok
            rcases bind_eq_ok hok with ⟨b4, _, hok⟩
            cases b4 with
            | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
            | false =>
              rw [if_neg (by decide)] at hok
              unfold collections.OrderedSet.insert at hok
              simp only [variableID_raw_id, bind_ok] at hok
              set mems1 : collections.OrderedSet id.VariableID :=
                ⟨(setInsertList member mems.entries).2, _⟩
              rcases bind_eq_ok hok with ⟨ols, hols, hok⟩
              cases ols with
              | none =>
                rcases bind_eq_ok hok with ⟨b5, _, hok⟩
                cases b5 with
                | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [if_neg (by decide)] at hok
                  have ⟨htl, hm_sub, hf_sub⟩ := ih htl_pw mems1 fres rel hok
                  refine ⟨fun p hp => ?_,
                    fun v hv => hm_sub v ((setInsertList_mem_iff mems.sorted member v).mpr (Or.inr hv)),
                    fun p hp hne => hf_sub p hp (fun q hq => hne q (List.mem_cons_of_mem _ hq))⟩
                  rcases List.mem_cons.mp hp with rfl | hp'
                  · exact ⟨hm_sub member ((setInsertList_mem_iff mems.sorted member member).mpr (Or.inl rfl)),
                      fun s ul ll h => by rw [hols] at h; cases ok_eq_ok_iff.mp h⟩
                  · exact htl p hp'
              | some t =>
                rcases t with ⟨sel, ul, ll⟩
                rcases bind_eq_ok hok with ⟨b5, _, hok⟩
                cases b5 with
                | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [if_neg (by decide)] at hok
                  rcases bind_eq_ok hok with ⟨odv1, _, hok⟩
                  cases odv1 with
                  | none => cases ok_eq_ok_iff.mp hok
                  | some _ =>
                    rcases bind_eq_ok hok with ⟨_, _, hok⟩
                    rcases bind_eq_ok hok with ⟨b6, _, hok⟩
                    cases b6 with
                    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
                    | false =>
                      rw [if_neg (by decide)] at hok
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨_, _, hok⟩
                      rcases bind_eq_ok hok with ⟨b8, _, hok⟩
                      cases b8 with
                      | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
                      | true =>
                        rw [if_pos rfl] at hok
                        rcases bind_eq_ok hok with ⟨p1, _, hok⟩; rcases p1 with ⟨r1, rel1⟩
                        simp only [uncurry_apply_pair] at hok
                        cases r1 with
                        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
                        | Ok _ =>
                          simp only [try_branch_ok, bind_ok] at hok
                          rcases bind_eq_ok hok with ⟨p2, _, hok⟩; rcases p2 with ⟨r2, rel2⟩
                          simp only [uncurry_apply_pair] at hok
                          cases r2 with
                          | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
                          | Ok _ =>
                            simp only [try_branch_ok, bind_ok] at hok
                            unfold collections.OrderedMap.insert at hok
                            simp only [variableID_raw_id, bind_ok] at hok
                            set fres1 : collections.OrderedMap id.VariableID id.VariableID :=
                              ⟨(mapInsertList member sel fres.entries).2, _⟩
                            have ⟨htl, hm_sub, hf_sub⟩ := ih htl_pw mems1 fres1 rel2 hok
                            refine ⟨fun p hp => ?_,
                              fun v hv => hm_sub v ((setInsertList_mem_iff mems.sorted member v).mpr (Or.inr hv)),
                              fun p hp hne => hf_sub p ((mapInsertList_mem_iff fres.sorted member sel p).mpr
                                (Or.inr ⟨hp, (hne _ List.mem_cons_self).symm⟩))
                                (fun q hq => hne q (List.mem_cons_of_mem _ hq))⟩
                            rcases List.mem_cons.mp hp with rfl | hp'
                            · refine ⟨hm_sub member ((setInsertList_mem_iff mems.sorted member member).mpr (Or.inl rfl)),
                                fun s ul' ll' h => ?_⟩
                              rw [hols] at h
                              have heq := ok_eq_ok_iff.mp h
                              injection heq with heq
                              have hse : sel = s := (Prod.mk.inj heq).1
                              subst hse
                              exact hf_sub (member, sel)
                                ((mapInsertList_mem_iff fres.sorted member sel (member, sel)).mpr (Or.inl rfl))
                                (fun q hq hqm => by have hlt := hhd q hq; rw [hqm] at hlt; exact Nat.lt_irrefl _ hlt)
                            · exact htl p hp'

private theorem build_sos1_candidate_tb_keys {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (cardinality : id.ConstraintID)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    {cand : sos1_promotion.Sos1Candidate ℚ}
    (hok : sos1_promotion.build_sos1_candidate ratScalar pvInst view cardinality claims = ok (.Ok cand)) :
    ∀ p ∈ cand.tightened_bounds.entries,
      p.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, p.1) ∈ cand.fresh_selectors.entries := by
  unfold sos1_promotion.build_sos1_candidate at hok
  rcases bind_eq_ok hok with ⟨r0, _, hok⟩
  cases r0 with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
  | Ok resolved =>
    simp only [try_branch_ok, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
    cases bemp with
    | true => rw [if_pos rfl] at hok; cases ok_eq_ok_iff.mp hok
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨r1, hr1, hok⟩
      cases r1 with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok tb =>
        simp only [try_branch_ok, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨r2, hr2, hok⟩
        cases r2 with
        | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
        | Ok trip =>
          rcases trip with ⟨mems, fres, rel⟩
          simp only [try_branch_ok, bind_ok] at hok
          rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨b1, rel1⟩
          simp only [uncurry_apply_pair] at hok
          cases b1 with
          | false => rw [if_neg (by decide)] at hok; cases ok_eq_ok_iff.mp hok
          | true =>
            rw [if_pos rfl] at hok
            rcases bind_eq_ok hok with ⟨r3, _, hok⟩
            cases r3 with
            | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
            | Ok _ =>
              simp only [try_branch_ok, bind_ok] at hok
              rcases bind_eq_ok hok with ⟨r4, _, hok⟩
              cases r4 with
              | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
              | Ok _ =>
                simp only [try_branch_ok, bind_ok] at hok
                unfold sos1.Sos1Constraint.new collections.OrderedSet.is_empty at hok
                simp only [bind_ok] at hok
                cases hm : mems.entries.isEmpty with
                | true => rw [hm, if_pos rfl] at hok; simp only [bind_ok] at hok; cases ok_eq_ok_iff.mp hok
                | false =>
                  rw [hm, if_neg (by decide)] at hok; simp only [bind_ok] at hok
                  have := ok_eq_ok_iff.mp hok; injection this with h; subst h
                  unfold sos1_promotion.validate_sos1_members collections.OrderedSet.new
                    collections.OrderedMap.new collections.OrderedMap.iter at hr2
                  simp only [ratScalar_zero, ratScalar_one, bind_ok] at hr2
                  have hvm := (validate_sos1_members_loop_members_fresh pvInst view resolved.entries
                    resolved.sorted tb ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩
                    ⟨[], List.Pairwise.nil⟩ hr2).1
                  unfold sos1_promotion.prepare_sos1_link_bounds at hr1
                  rcases bind_eq_ok hr1 with ⟨rc, hrc, hr1⟩
                  cases rc with
                  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hr1; cases ok_eq_ok_iff.mp hr1
                  | Ok lb =>
                    simp only [try_branch_ok, bind_ok] at hr1
                    unfold sos1_promotion.collect_sos1_link_bounds collections.OrderedMap.new
                      collections.OrderedSet.new collections.OrderedMap.iter at hrc
                    simp only [ratScalar_zero, ratScalar_one, bind_ok] at hrc
                    have hlb := collect_sos1_link_bounds_loop_keys pvInst view resolved.entries
                      resolved ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩
                      (fun v => v ∈ mems.entries ∨ ∃ m, (m, v) ∈ fres.entries)
                      (fun p hp s ul ll hls =>
                        ⟨Or.inl (hvm p hp).1, Or.inr ⟨p.1, (hvm p hp).2 s ul ll hls⟩⟩)
                      (fun _ h => by cases h) hrc
                    unfold sos1_promotion.clip_link_bounds collections.OrderedMap.new
                      collections.OrderedMap.iter at hr1
                    simp only [bind_ok] at hr1
                    exact clip_link_bounds_loop_keys pvInst view lb.entries ⟨[], List.Pairwise.nil⟩
                      (fun v => v ∈ mems.entries ∨ ∃ m, (m, v) ∈ fres.entries) hlb
                      (fun _ h => by cases h) hr1

private theorem check_sos1_candidates_loop_tb_keys {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (Std.U64 × collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hacc : ∀ p ∈ acc.entries, ∀ cand, p.2 = .Ok cand →
      ∀ q ∈ cand.tightened_bounds.entries,
        q.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ cand.fresh_selectors.entries)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ))}
    (hok : sos1_promotion.check_sos1_candidates_loop ratScalar pvInst it view acc = ok out) :
    ∀ p ∈ out.entries, ∀ cand, p.2 = .Ok cand →
      ∀ q ∈ cand.tightened_bounds.entries,
        q.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ cand.fresh_selectors.entries := by
  induction it generalizing acc with
  | nil =>
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok; rw [← ok_eq_ok_iff.mp hok]; exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨card, claims⟩
    unfold sos1_promotion.check_sos1_candidates_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    rcases bind_eq_ok hok with ⟨rb, hrb, hok⟩
    unfold collections.OrderedMap.insert at hok
    simp only [constraintID_raw_id, bind_ok] at hok
    apply ih ⟨(mapInsertList card rb acc.entries).2, _⟩ ?_ hok
    intro p hp cand hcand
    rcases (mapInsertList_mem_iff acc.sorted card rb p).mp hp with rfl | ⟨hp0, _⟩
    · dsimp only at hcand; subst hcand; exact build_sos1_candidate_tb_keys pvInst view card claims hrb
    · exact hacc p hp0 cand hcand

private theorem bound_clone_eq_ok (b : bound.Bound ℚ) :
    bound.Bound.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst b = ok b := by
  unfold bound.Bound.Insts.CoreCloneClone.clone
  cases b with | mk lo hi => cases lo <;> cases hi <;> simp [ratScalar, ratClone, bind_ok]

private theorem sos1Candidate_clone_eq_ok (cand : sos1_promotion.Sos1Candidate ℚ) :
    sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone ratClone cand = ok cand := by
  unfold sos1_promotion.Sos1Candidate.Insts.CoreCloneClone.clone
  change (do
    let om ← collections.OrderedMap.Insts.CoreCloneClone.clone id.VariableID.Insts.CoreCloneClone
      (bound.Bound.Insts.CoreCloneClone ratScalar.corecloneCloneInst) cand.tightened_bounds
    let om1 ← collections.OrderedMap.Insts.CoreCloneClone.clone id.VariableID.Insts.CoreCloneClone
      id.VariableID.Insts.CoreCloneClone cand.fresh_selectors
    let os ← collections.OrderedSet.Insts.CoreCloneClone.clone id.ConstraintID.Insts.CoreCloneClone
      cand.relaxed_constraint_ids
    let sc ← sos1.Sos1Constraint.Insts.CoreCloneClone.clone cand.sos1_constraint
    ok { tightened_bounds := om, fresh_selectors := om1, relaxed_constraint_ids := os, sos1_constraint := sc }) = ok cand
  rw [orderedMap_clone_eq_ok _ _ bound_clone_eq_ok, bind_ok]
  rw [orderedMap_clone_eq_ok _ _ (fun _ => rfl), bind_ok]
  have hos : collections.OrderedSet.Insts.CoreCloneClone.clone id.ConstraintID.Insts.CoreCloneClone
      cand.relaxed_constraint_ids = ok cand.relaxed_constraint_ids := rfl
  have hsc : sos1.Sos1Constraint.Insts.CoreCloneClone.clone cand.sos1_constraint =
      ok cand.sos1_constraint := by
    unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
      collections.OrderedSet.Insts.CoreCloneClone.clone
    cases cand.sos1_constraint; simp [bind_ok]
  rw [hos, bind_ok, hsc, bind_ok]

private theorem apply_sos1_conflicts_loop_tb_keys
    (it : List (Std.U64 × core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (conflicts : collections.OrderedMap id.ConstraintID (collections.OrderedSet id.ConstraintID))
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (surv : Usize)
    (hit : ∀ p ∈ it, ∀ cand, p.2 = .Ok cand →
      ∀ q ∈ cand.tightened_bounds.entries,
        q.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ cand.fresh_selectors.entries)
    (hacc : ∀ p ∈ acc.entries, ∀ cand, p.2 = .Ok cand →
      ∀ q ∈ cand.tightened_bounds.entries,
        q.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ cand.fresh_selectors.entries)
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ))}
    {surv' : Usize}
    (hok : sos1_promotion.apply_sos1_conflicts_loop ratClone it conflicts acc surv = ok (out, surv')) :
    ∀ p ∈ out.entries, ∀ cand, p.2 = .Ok cand →
      ∀ q ∈ cand.tightened_bounds.entries,
        q.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ cand.fresh_selectors.entries := by
  induction it generalizing acc surv with
  | nil =>
    unfold sos1_promotion.apply_sos1_conflicts_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have h1 := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).1; subst h1; exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨card, r⟩
    unfold sos1_promotion.apply_sos1_conflicts_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    have htl := fun p hp => hit p (List.mem_cons_of_mem _ hp)
    rcases bind_eq_ok hok with ⟨oc, _, hok⟩
    cases oc with
    | some _ =>
      dsimp only at hok; simp only [bind_ok] at hok
      unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok] at hok
      apply ih ⟨(mapInsertList card _ acc.entries).2, _⟩ surv htl ?_ hok
      intro p hp cand hcand
      rcases (mapInsertList_mem_iff acc.sorted card _ p).mp hp with rfl | ⟨hp0, _⟩
      · cases hcand
      · exact hacc p hp0 cand hcand
    | none =>
      dsimp only at hok
      cases r with
      | Err e =>
        dsimp only at hok
        rcases bind_eq_ok hok with ⟨trip, htrip, hok⟩
        rcases trip with ⟨s1, it2, nr⟩
        rcases bind_eq_ok htrip with ⟨p2, hp2, htrip⟩
        rcases p2 with ⟨s0, _⟩
        rcases bind_eq_ok hp2 with ⟨e', _, hp2⟩
        have heq1 := ok_eq_ok_iff.mp hp2; rcases Prod.mk.inj heq1 with ⟨hs0, rfl⟩
        have heq2 := ok_eq_ok_iff.mp htrip; rcases Prod.mk.inj heq2 with ⟨rfl, h2⟩
        rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        subst hs0
        unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(mapInsertList card (.Err e') acc.entries).2, _⟩ surv htl ?_ hok
        intro p hp cand hcand
        rcases (mapInsertList_mem_iff acc.sorted card (.Err e') p).mp hp with rfl | ⟨hp0, _⟩
        · cases hcand
        · exact hacc p hp0 cand hcand
      | Ok cand =>
        dsimp only at hok
        rcases bind_eq_ok hok with ⟨trip, htrip, hok⟩
        rcases trip with ⟨s1, it2, nr⟩
        rcases bind_eq_ok htrip with ⟨p2, hp2, htrip⟩
        rcases p2 with ⟨_, _⟩
        rcases bind_eq_ok hp2 with ⟨s2, _, hp2⟩
        rw [sos1Candidate_clone_eq_ok cand, bind_ok] at hp2
        have heq1 := ok_eq_ok_iff.mp hp2; rcases Prod.mk.inj heq1 with ⟨rfl, rfl⟩
        have heq2 := ok_eq_ok_iff.mp htrip; rcases Prod.mk.inj heq2 with ⟨rfl, h2⟩
        rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
        unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
        apply ih ⟨(mapInsertList card (.Ok cand) acc.entries).2, _⟩ s2 htl ?_ hok
        intro p hp cand' hcand'
        rcases (mapInsertList_mem_iff acc.sorted card (.Ok cand) p).mp hp with rfl | ⟨hp0, _⟩
        · dsimp only at hcand'; injection hcand' with hcand'; subst hcand'
          exact hit (card, .Ok cand) List.mem_cons_self cand rfl
        · exact hacc p hp0 cand' hcand'

private theorem merge_tightened_bounds_one_loop_keys
    (it : List (Std.U64 × bound.Bound ℚ))
    (acc : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (P : Std.U64 → Prop) (hit : ∀ p ∈ it, P p.1) (hacc : ∀ p ∈ acc.entries, P p.1)
    {out : collections.OrderedMap id.VariableID (bound.Bound ℚ)}
    (hok : sos1_promotion.merge_tightened_bounds_one_loop ratScalar it acc = ok out) :
    ∀ p ∈ out.entries, P p.1 := by
  induction it generalizing acc with
  | nil =>
    unfold sos1_promotion.merge_tightened_bounds_one_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok; rw [← ok_eq_ok_iff.mp hok]; exact hacc
  | cons hd tl ih =>
    rcases hd with ⟨vid, interval⟩
    unfold sos1_promotion.merge_tightened_bounds_one_loop collections.MapIter.next at hok
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at hok
    unfold collections.OrderedMap.remove at hok; simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    set acc1 : collections.OrderedMap id.VariableID (bound.Bound ℚ) :=
      ⟨(mapRemoveList vid acc.entries).2, _⟩
    have hacc1 : ∀ p ∈ acc1.entries, P p.1 := fun p hp =>
      hacc p ((mapRemoveList_mem_iff acc.sorted vid p).mp hp).1
    rcases bind_eq_ok hok with ⟨trip, htrip, hok1⟩
    rcases trip with ⟨acc2, it2, merged⟩
    simp only [uncurry_apply_pair] at hok1
    have ⟨ha2, hi2⟩ : acc2 = acc1 ∧ it2 = tl := by
      cases hrem : (mapRemoveList vid acc.entries).1 with
      | none =>
        rw [hrem] at htrip; dsimp only at htrip
        rw [bound_clone_eq_ok interval, bind_ok] at htrip
        have := ok_eq_ok_iff.mp htrip; rcases Prod.mk.inj this with ⟨rfl, h2⟩
        exact ⟨rfl, (Prod.mk.inj h2).1.symm⟩
      | some prev =>
        rw [hrem] at htrip; dsimp only at htrip
        rcases bind_eq_ok htrip with ⟨_, _, htrip⟩
        rcases bind_eq_ok htrip with ⟨_, _, htrip⟩
        have := ok_eq_ok_iff.mp htrip; rcases Prod.mk.inj this with ⟨rfl, h2⟩
        exact ⟨rfl, (Prod.mk.inj h2).1.symm⟩
    subst ha2; subst hi2
    unfold collections.OrderedMap.insert at hok1; simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok1
    apply ih ⟨(mapInsertList vid merged acc1.entries).2, _⟩
      (fun q hq => hit q (List.mem_cons_of_mem _ hq)) ?_ hok1
    intro q hq
    rcases (mapInsertList_mem_iff acc1.sorted vid merged q).mp hq with rfl | ⟨hq0, _⟩
    · exact hit (vid, interval) List.mem_cons_self
    · exact hacc1 q hq0

private theorem allocate_sos1_ids_and_bounds_loop_seq (lo : Std.U64)
    (it : List (Std.U64 × core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (hit_pw : it.Pairwise (fun a b => a.1.val < b.1.val))
    (scnt : Usize)
    (acc : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (tb : collections.OrderedMap id.VariableID (bound.Bound ℚ))
    (hsep : ∀ p ∈ acc.entries, ∀ q ∈ it, p.1.val < q.1.val)
    (hit_tb : ∀ p ∈ it, ∀ cand, p.2 = .Ok cand →
      ∀ q ∈ cand.tightened_bounds.entries,
        q.1 ∈ cand.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ cand.fresh_selectors.entries)
    (hacc_bound : ∀ p ∈ acc.entries, ∀ pl, p.2 = .Ok pl →
      lo.val ≤ pl.sos1_constraint_id.val ∧ pl.sos1_constraint_id.val < lo.val + okCount acc.entries)
    (htb : ∀ q ∈ tb.entries, ∃ p ∈ acc.entries, ∃ pl, p.2 = .Ok pl ∧
      (q.1 ∈ pl.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ pl.fresh_selectors.entries))
    {out : collections.OrderedMap id.ConstraintID
      (core.result.Result (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ))}
    {tb' : collections.OrderedMap id.VariableID (bound.Bound ℚ)}
    (hok : sos1_promotion.allocate_sos1_ids_and_bounds_loop ratScalar it
      (stepN (some lo) (okCount acc.entries)) scnt acc tb = ok (out, tb')) :
    (∀ p ∈ out.entries, ∀ pl, p.2 = .Ok pl →
      lo.val ≤ pl.sos1_constraint_id.val ∧ pl.sos1_constraint_id.val < lo.val + okCount out.entries) ∧
    (∀ q ∈ tb'.entries, ∃ p ∈ out.entries, ∃ pl, p.2 = .Ok pl ∧
      (q.1 ∈ pl.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ pl.fresh_selectors.entries)) := by
  induction it generalizing acc tb with
  | nil =>
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have := Prod.mk.inj (ok_eq_ok_iff.mp hok); rcases this with ⟨rfl, rfl⟩
    exact ⟨hacc_bound, htb⟩
  | cons hd tl ih =>
    rcases hd with ⟨k, r⟩
    rcases List.pairwise_cons.mp hit_pw with ⟨hhd, htl⟩
    have hgt : ∀ p ∈ acc.entries, p.1.val < k.val := fun p hp => hsep p hp (k, r) List.mem_cons_self
    unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at hok
    have htl_tb := fun p hp => hit_tb p (List.mem_cons_of_mem _ hp)
    rcases bind_eq_ok hok with ⟨quad, hq, hok⟩
    rcases quad with ⟨n1, tb1, it2, ent⟩
    simp only [uncurry_apply_pair] at hok
    cases r with
    | Err e =>
      rcases bind_eq_ok hq with ⟨e', _, hq⟩
      have heq := ok_eq_ok_iff.mp hq
      rcases Prod.mk.inj heq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
      rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
      unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k (.Err e') acc.entries).2, _⟩
      have hcnt : okCount acc1.entries = okCount acc.entries := by
        change okCount (mapInsertList k (.Err e') acc.entries).2 = _
        rw [mapInsertList_gt_all k (.Err e') acc.entries hgt, okCount_append_err]
      rw [← hcnt] at hok
      have hm := fun q => (mapInsertList_mem_iff acc.sorted k (.Err e') q).mp
      exact ih htl acc1 tb
        (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
        htl_tb
        (fun p hp pl hpl => by rw [hcnt]; rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_bound p h pl hpl)
        (fun q hq => by
          rcases htb q hq with ⟨p, hp, pl, hpl, hmem⟩
          have hpne : p.1 ≠ k := fun h => by have := hgt p hp; rw [h] at this; exact Nat.lt_irrefl _ this
          exact ⟨p, (mapInsertList_mem_iff acc.sorted k (.Err e') p).mpr (Or.inr ⟨hp, hpne⟩), pl, hpl, hmem⟩)
        hok
      | Ok cand =>
        rcases bind_eq_ok hq with ⟨rc, _, hq⟩
        cases rc with
        | Err m =>
          have heq := ok_eq_ok_iff.mp hq
          rcases Prod.mk.inj heq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
          rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
          unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
          set ent0 := core.result.Result.Err (sos1_promotion.Sos1PromotionError.InfeasibleLinkBounds m)
          set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k ent0 acc.entries).2, _⟩
          have hcnt : okCount acc1.entries = okCount acc.entries := by
            change okCount (mapInsertList k ent0 acc.entries).2 = _
            rw [mapInsertList_gt_all k ent0 acc.entries hgt, okCount_append_err]
          rw [← hcnt] at hok
          have hm := fun q => (mapInsertList_mem_iff acc.sorted k ent0 q).mp
          exact ih htl acc1 tb
            (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
            htl_tb
            (fun p hp pl hpl => by rw [hcnt]; rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_bound p h pl hpl)
            (fun q hq => by
              rcases htb q hq with ⟨p, hp, pl, hpl, hmem⟩
              have hpne : p.1 ≠ k := fun h => by have := hgt p hp; rw [h] at this; exact Nat.lt_irrefl _ this
              exact ⟨p, (mapInsertList_mem_iff acc.sorted k ent0 p).mpr (Or.inr ⟨hp, hpne⟩), pl, hpl, hmem⟩)
            hok
        | Ok _ =>
          cases hst : stepN (some lo) (okCount acc.entries) with
          | none =>
            rw [hst] at hq; simp only [bind_ok] at hq
            have heq := ok_eq_ok_iff.mp hq
            rcases Prod.mk.inj heq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
            rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
            unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
            set ent0 := core.result.Result.Err (sos1_promotion.Sos1PromotionError.ConstraintIDExhausted k scnt)
            set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k ent0 acc.entries).2, _⟩
            have hcnt : okCount acc1.entries = okCount acc.entries := by
              change okCount (mapInsertList k ent0 acc.entries).2 = _
              rw [mapInsertList_gt_all k ent0 acc.entries hgt, okCount_append_err]
            have hst1 : none = stepN (some lo) (okCount acc1.entries) := by rw [hcnt, hst]
            rw [hst1] at hok
            have hm := fun q => (mapInsertList_mem_iff acc.sorted k ent0 q).mp
            exact ih htl acc1 tb
              (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
              htl_tb
              (fun p hp pl hpl => by rw [hcnt]; rcases hm p hp with rfl | ⟨h, _⟩; cases hpl; exact hacc_bound p h pl hpl)
              (fun q hq => by
                rcases htb q hq with ⟨p, hp, pl, hpl, hmem⟩
                have hpne : p.1 ≠ k := fun h => by have := hgt p hp; rw [h] at this; exact Nat.lt_irrefl _ this
                exact ⟨p, (mapInsertList_mem_iff acc.sorted k ent0 p).mpr (Or.inr ⟨hp, hpne⟩), pl, hpl, hmem⟩)
              hok
          | some v =>
            rw [hst] at hq
            have hv_val := stepN_some_val lo (okCount acc.entries) v hst
            simp only [lift, bind_ok] at hq
            rcases bind_eq_ok hq with ⟨t3, ht3, hq⟩
            rcases t3 with ⟨n1', tb1', ent'⟩
            have hqe := ok_eq_ok_iff.mp hq
            rcases Prod.mk.inj hqe with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
            rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
            rcases bind_eq_ok ht3 with ⟨tb2, hmtb, ht3⟩
            unfold id.Sos1ConstraintID.new at ht3
            have hsc : sos1.Sos1Constraint.Insts.CoreCloneClone.clone cand.sos1_constraint =
                ok cand.sos1_constraint := by
              unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
                collections.OrderedSet.Insts.CoreCloneClone.clone
              cases cand.sos1_constraint; simp [bind_ok]
            have hos : collections.OrderedSet.Insts.CoreCloneClone.clone id.ConstraintID.Insts.CoreCloneClone
                cand.relaxed_constraint_ids = ok cand.relaxed_constraint_ids := rfl
            rw [bind_ok, hsc, bind_ok, hos, bind_ok,
                orderedMap_clone_eq_ok _ _ (fun _ => rfl), bind_ok,
                orderedMap_clone_eq_ok _ _ bound_clone_eq_ok, bind_ok] at ht3
            have hte := ok_eq_ok_iff.mp ht3
            rcases Prod.mk.inj hte with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, rfl⟩
            unfold collections.OrderedMap.insert at hok; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
            set pl_new : sos1_promotion.PlannedSos1BigM ℚ :=
              { source_constraint_id := k, sos1_constraint_id := v,
                sos1_constraint := cand.sos1_constraint,
                relaxed_constraint_ids := cand.relaxed_constraint_ids,
                fresh_selectors := cand.fresh_selectors,
                tightened_bounds := cand.tightened_bounds }
            set acc1 : collections.OrderedMap id.ConstraintID _ := ⟨(mapInsertList k (.Ok pl_new) acc.entries).2, _⟩
            have hcnt : okCount acc1.entries = okCount acc.entries + 1 := by
              change okCount (mapInsertList k (.Ok pl_new) acc.entries).2 = _
              rw [mapInsertList_gt_all k (.Ok pl_new) acc.entries hgt, okCount_append_ok]
            have hst1 : U64.checked_add v 1#u64 = stepN (some lo) (okCount acc1.entries) := by
              rw [hcnt]; simp only [stepN, hst]
            rw [hst1] at hok
            have hm := fun q => (mapInsertList_mem_iff acc.sorted k (.Ok pl_new) q).mp
            unfold sos1_promotion.merge_tightened_bounds_one collections.OrderedMap.iter at hmtb
            rw [bind_ok] at hmtb
            have htb2 := merge_tightened_bounds_one_loop_keys cand.tightened_bounds.entries tb
              (fun u => ∃ p ∈ acc1.entries, ∃ pl, p.2 = .Ok pl ∧
                (u ∈ pl.sos1_constraint.variables.entries ∨ ∃ m, (m, u) ∈ pl.fresh_selectors.entries))
              (fun q hq => ⟨(k, .Ok pl_new),
                (mapInsertList_mem_iff acc.sorted k (.Ok pl_new) (k, .Ok pl_new)).mpr (Or.inl rfl),
                pl_new, rfl, hit_tb (k, .Ok cand) List.mem_cons_self cand rfl q hq⟩)
              (fun q hq => by
                rcases htb q hq with ⟨p, hp, pl, hpl, hmem⟩
                have hpne : p.1 ≠ k := fun h => by have := hgt p hp; rw [h] at this; exact Nat.lt_irrefl _ this
                exact ⟨p, (mapInsertList_mem_iff acc.sorted k (.Ok pl_new) p).mpr (Or.inr ⟨hp, hpne⟩), pl, hpl, hmem⟩)
              hmtb
            exact ih htl acc1 tb2
              (fun p hp q hq => by rcases hm p hp with rfl | ⟨h, _⟩; exact hhd q hq; exact hsep p h q (List.mem_cons_of_mem _ hq))
              htl_tb
              (fun p hp pl hpl => by
                rw [hcnt]
                rcases hm p hp with rfl | ⟨h, _⟩
                · dsimp only at hpl; injection hpl with hpl; subst hpl; dsimp only [pl_new]; omega
                · have := hacc_bound p h pl hpl; omega)
              htb2 hok

private theorem plannedSos1BigM_clone_eq_ok (pl : sos1_promotion.PlannedSos1BigM ℚ) :
    sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst pl = ok pl := by
  unfold sos1_promotion.PlannedSos1BigM.Insts.CoreCloneClone.clone
    id.ConstraintID.Insts.CoreCloneClone.clone
    id.Sos1ConstraintID.Insts.CoreCloneClone.clone
  have hsc : sos1.Sos1Constraint.Insts.CoreCloneClone.clone pl.sos1_constraint = ok pl.sos1_constraint := by
    unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
      collections.OrderedSet.Insts.CoreCloneClone.clone
    cases pl.sos1_constraint; simp [bind_ok]
  have hos : collections.OrderedSet.Insts.CoreCloneClone.clone id.ConstraintID.Insts.CoreCloneClone
      pl.relaxed_constraint_ids = ok pl.relaxed_constraint_ids := rfl
  have hfr : collections.OrderedMap.Insts.CoreCloneClone.clone id.VariableID.Insts.CoreCloneClone
      id.VariableID.Insts.CoreCloneClone pl.fresh_selectors = ok pl.fresh_selectors :=
    orderedMap_clone_eq_ok _ _ (fun _ => rfl) _
  have htb : collections.OrderedMap.Insts.CoreCloneClone.clone id.VariableID.Insts.CoreCloneClone
      (bound.Bound.Insts.CoreCloneClone ratScalar.corecloneCloneInst) pl.tightened_bounds = ok pl.tightened_bounds :=
    orderedMap_clone_eq_ok _ _ bound_clone_eq_ok _
  rw [bind_ok, bind_ok, hsc, bind_ok, hos, bind_ok, hfr, bind_ok, htb, bind_ok]

private theorem fold_native_sos1_plan_loop_len
    (it : List (Std.U64 × core.result.Result (sos1_promotion.PlannedSos1BigM ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
    (outs : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ)))
    (promos : alloc.vec.Vec (sos1_promotion.PlannedSos1BigM ℚ))
    {outs' : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ))}
    {promos' : alloc.vec.Vec (sos1_promotion.PlannedSos1BigM ℚ)}
    (hok : sos1_promotion.fold_native_sos1_plan_loop ratScalar it outs promos = ok (outs', promos')) :
    promos'.val.length = promos.val.length + okCount it ∧
    (∀ pl ∈ promos'.val, pl ∈ promos.val ∨ ∃ p ∈ it, p.2 = .Ok pl) ∧
    (∀ pl ∈ promos.val, pl ∈ promos'.val) ∧
    (∀ p ∈ it, ∀ pl, p.2 = .Ok pl → pl ∈ promos'.val) := by
  induction it generalizing outs promos with
  | nil =>
    unfold sos1_promotion.fold_native_sos1_plan_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok
    have h2 := (Prod.mk.inj (ok_eq_ok_iff.mp hok)).2; subst h2
    exact ⟨by simp [okCount], (fun _ h => Or.inl h), (fun _ h => h), (fun _ h => by cases h)⟩
  | cons hd tl ih =>
    rcases hd with ⟨rid, r⟩
    unfold sos1_promotion.fold_native_sos1_plan_loop collections.MapIter.next at hok
    simp only [constraintID_from_raw, bind_ok] at hok
    cases r with
    | Err e =>
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      have ⟨hlen, hmem, hsub, hall⟩ := ih o1 promos hok
      refine ⟨by simpa [okCount] using hlen,
        fun pl hpl => by
          rcases hmem pl hpl with h1 | ⟨p, hp, hpeq⟩
          · exact Or.inl h1
          · exact Or.inr ⟨p, List.mem_cons_of_mem _ hp, hpeq⟩,
        hsub,
        fun p hp pl hpl => by
          rcases List.mem_cons.mp hp with rfl | hp'
          · cases hpl
          · exact hall p hp' pl hpl⟩
    | Ok pl =>
      rcases bind_eq_ok hok with ⟨ins, _, hok⟩; rcases ins with ⟨_, o1⟩
      simp only [uncurry_apply_pair] at hok
      rw [plannedSos1BigM_clone_eq_ok pl, bind_ok] at hok
      rcases bind_eq_ok hok with ⟨promos1, hpush, hok⟩
      have ⟨hlen, hmem, hsub, hall⟩ := ih o1 promos1 hok
      have hpval := vec_push_eq_ok hpush
      refine ⟨by rw [hlen, hpval, List.length_append, List.length_singleton]; simp [okCount]; omega,
        fun pl' hpl' => by
          rcases hmem pl' hpl' with h1 | ⟨p, hp, hpeq⟩
          · rw [hpval, List.mem_append, List.mem_singleton] at h1
            rcases h1 with h0 | heq
            · exact Or.inl h0
            · exact Or.inr ⟨(rid, .Ok pl), List.mem_cons_self, by rw [heq]⟩
          · exact Or.inr ⟨p, List.mem_cons_of_mem _ hp, hpeq⟩,
        fun pl' hpl' => hsub pl' (by rw [hpval, List.mem_append]; exact Or.inl hpl'),
        fun p hp pl' hpl' => by
          rcases List.mem_cons.mp hp with rfl | hp'
          · dsimp only at hpl'; injection hpl' with hpl'; subst hpl'
            exact hsub pl (by rw [hpval, List.mem_append, List.mem_singleton]; exact Or.inr rfl)
          · exact hall p hp' pl' hpl'⟩

private theorem apply_tightened_bounds_loop_wf
    (it : List (Std.U64 × bound.Bound ℚ))
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hit : ∀ p ∈ it, ValidBound p.2)
    (hvars : ∀ p ∈ vars.entries, ValidBound p.2.bound)
    {out : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)}
    (hok : instance.apply_tightened_bounds_loop ratScalar it vars = ok out) :
    (∀ p ∈ out.entries, ValidBound p.2.bound) ∧
    (∀ v, (∃ dv, (v, dv) ∈ out.entries) ↔ (∃ dv, (v, dv) ∈ vars.entries)) ∧
    (∀ v dv dv', (v, dv) ∈ vars.entries → (v, dv') ∈ out.entries → dv'.kind = dv.kind) ∧
    (∀ p ∈ vars.entries, (∀ q ∈ it, q.1 ≠ p.1) → p ∈ out.entries) := by
  induction it generalizing vars with
  | nil =>
    unfold instance.apply_tightened_bounds_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok; rw [← ok_eq_ok_iff.mp hok]
    exact ⟨hvars, fun _ => Iff.rfl, fun v dv dv' h1 h2 => by
      have := mapLookup_eq_some_iff vars.sorted v dv |>.mpr h1
      have := mapLookup_eq_some_iff vars.sorted v dv' |>.mpr h2
      rw [‹mapLookup v vars.entries = some dv›] at this; injection this with h; rw [h],
      fun _ h _ => h⟩
  | cons hd tl ih =>
    rcases hd with ⟨vid, interval⟩
    unfold instance.apply_tightened_bounds_loop collections.MapIter.next
      collections.OrderedMap.remove at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have htl := fun q hq => hit q (List.mem_cons_of_mem _ hq)
    set vars1 : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ) :=
      ⟨(mapRemoveList vid vars.entries).2, _⟩
    cases hrem : (mapRemoveList vid vars.entries).1 with
    | none =>
      rw [hrem] at hok; dsimp only at hok
      have hvars1_eq : ∀ p, p ∈ vars1.entries ↔ p ∈ vars.entries := fun p => by
        rcases p with ⟨k, d⟩
        constructor
        · intro hp; exact ((mapRemoveList_mem_iff vars.sorted vid (k, d)).mp hp).1
        · intro hp
          have hne : k ≠ vid := fun h => by
            subst h
            have hrem_some := (mapRemoveList_fst_iff vars.sorted k d).mpr hp
            rw [hrem] at hrem_some; cases hrem_some
          exact (mapRemoveList_mem_iff vars.sorted vid (k, d)).mpr ⟨hp, hne⟩
      have ⟨hv1, hk1, hkd1, hpres1⟩ := ih vars1 htl (fun p hp => hvars p ((hvars1_eq p).mp hp)) hok
      exact ⟨hv1, fun v => by rw [hk1 v]; exact ⟨fun ⟨dv, h⟩ => ⟨dv, (hvars1_eq _).mp h⟩, fun ⟨dv, h⟩ => ⟨dv, (hvars1_eq _).mpr h⟩⟩,
        fun v dv dv' h1 h2 => hkd1 v dv dv' ((hvars1_eq _).mpr h1) h2,
        fun p hp hne => hpres1 p ((hvars1_eq p).mpr hp) (fun q hq => hne q (List.mem_cons_of_mem _ hq))⟩
    | some dv =>
      rw [hrem] at hok; dsimp only at hok
      have hdv_mem : (vid, dv) ∈ vars.entries := (mapRemoveList_fst_iff vars.sorted vid dv).mp hrem
      rw [bound_clone_eq_ok interval, bind_ok] at hok
      unfold decision_variable.DecisionVariable.with_bound collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok] at hok
      set dv1 : decision_variable.DecisionVariable ℚ := { dv with bound := interval }
      set vars2 : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ) :=
        ⟨(mapInsertList vid dv1 vars1.entries).2, _⟩
      have hvars2_mem : ∀ p, p ∈ vars2.entries ↔ p = (vid, dv1) ∨ (p ∈ vars.entries ∧ p.1 ≠ vid) := fun p => by
        change p ∈ (mapInsertList vid dv1 vars1.entries).2 ↔ _
        rw [mapInsertList_mem_iff vars1.sorted vid dv1 p]
        constructor
        · rintro (rfl | ⟨h1, hne⟩)
          · exact Or.inl rfl
          · exact Or.inr ⟨((mapRemoveList_mem_iff vars.sorted vid p).mp h1).1, hne⟩
        · rintro (rfl | ⟨h1, hne⟩)
          · exact Or.inl rfl
          · exact Or.inr ⟨(mapRemoveList_mem_iff vars.sorted vid p).mpr ⟨h1, hne⟩, hne⟩
      have hvars2_vb : ∀ p ∈ vars2.entries, ValidBound p.2.bound := fun p hp => by
        rcases (hvars2_mem p).mp hp with rfl | ⟨h0, _⟩
        · exact hit (vid, interval) List.mem_cons_self
        · exact hvars p h0
      have ⟨hv2, hk2, hkd2, hpres2⟩ := ih vars2 htl hvars2_vb hok
      refine ⟨hv2, fun v => ?_, fun v dv0 dv' h1 h2 => ?_, fun p hp hne => ?_⟩
      · rw [hk2 v]; constructor
        · rintro ⟨d, hd⟩
          rcases (hvars2_mem (v, d)).mp hd with heq | ⟨h0, _⟩
          · rcases Prod.mk.inj heq with ⟨rfl, _⟩; exact ⟨dv, hdv_mem⟩
          · exact ⟨d, h0⟩
        · rintro ⟨d, hd⟩
          by_cases he : v = vid
          · subst he; exact ⟨dv1, (hvars2_mem (v, dv1)).mpr (Or.inl rfl)⟩
          · exact ⟨d, (hvars2_mem (v, d)).mpr (Or.inr ⟨hd, he⟩)⟩
      · by_cases he : v = vid
        · subst he
          have hdv0_eq : dv0 = dv := by
            have e1 := (mapLookup_eq_some_iff vars.sorted v dv0).mpr h1
            have e2 := (mapLookup_eq_some_iff vars.sorted v dv).mpr hdv_mem
            rw [e1] at e2; injection e2
          subst hdv0_eq
          exact hkd2 v dv1 dv' ((hvars2_mem (v, dv1)).mpr (Or.inl rfl)) h2
        · exact hkd2 v dv0 dv' ((hvars2_mem (v, dv0)).mpr (Or.inr ⟨h1, he⟩)) h2
      · exact hpres2 p ((hvars2_mem p).mpr (Or.inr ⟨hp, (hne (vid, interval) List.mem_cons_self).symm⟩))
          (fun q hq => hne q (List.mem_cons_of_mem _ hq))

private theorem remove_constraint_set_loop_sub
    (it : List Std.U64)
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    {out : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    (hok : instance.remove_constraint_set_loop it cons = ok out) :
    ∀ p ∈ out.entries, p ∈ cons.entries ∧ p.1 ∉ it := by
  induction it generalizing cons with
  | nil =>
    unfold instance.remove_constraint_set_loop collections.SetIter.next at hok
    simp only [bind_ok] at hok; rw [← ok_eq_ok_iff.mp hok]; exact fun _ h => ⟨h, by simp⟩
  | cons cid tl ih =>
    unfold instance.remove_constraint_set_loop collections.SetIter.next
      collections.OrderedMap.remove at hok
    simp only [constraintID_from_raw, constraintID_raw_id, bind_ok] at hok
    have h1 := ih ⟨(mapRemoveList cid cons.entries).2, _⟩ hok
    intro p hp
    rcases h1 p hp with ⟨hmem, hnot⟩
    rcases (mapRemoveList_mem_iff cons.sorted cid p).mp hmem with ⟨h0, hne⟩
    exact ⟨h0, fun hm => by rcases List.mem_cons.mp hm with rfl | hm'; exact hne rfl; exact hnot hm'⟩

private theorem insert_fresh_selector_deps_loop_mem
    (it : List (Std.U64 × Std.U64))
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    {out : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    (hok : instance.insert_fresh_selector_deps_loop it deps = ok out) :
    ∀ p ∈ out.entries, p ∈ deps.entries ∨ ∃ m, (m, p.1) ∈ it ∧ p.2 = .NonzeroIndicator m := by
  induction it generalizing deps with
  | nil =>
    unfold instance.insert_fresh_selector_deps_loop collections.MapIter.next at hok
    simp only [bind_ok] at hok; rw [← ok_eq_ok_iff.mp hok]; exact fun _ h => Or.inl h
  | cons hd tl ih =>
    rcases hd with ⟨m, s⟩
    unfold instance.insert_fresh_selector_deps_loop collections.MapIter.next
      collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have h1 := ih ⟨(mapInsertList s (.NonzeroIndicator m) deps.entries).2, _⟩ hok
    intro p hp
    rcases h1 p hp with h0 | ⟨m', hm', heq⟩
    · rcases (mapInsertList_mem_iff deps.sorted s (.NonzeroIndicator m) p).mp h0 with rfl | ⟨hd0, _⟩
      · exact Or.inr ⟨m, List.mem_cons_self, rfl⟩
      · exact Or.inl hd0
    · exact Or.inr ⟨m', List.mem_cons_of_mem _ hm', heq⟩

private theorem commit_sos1_promotions_loop_wf
    (cons : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ))
    (sos1s : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint)
    (deps : collections.OrderedMap id.VariableID sos1.DependencyExpr)
    (nid : Option Std.U64) (promos : Slice (sos1_promotion.PlannedSos1BigM ℚ))
    (i : Usize) (_ : i.val ≤ promos.val.length)
    {cons' : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {sos1s' : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint}
    {deps' : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    {nid' : Option Std.U64}
    (hok : instance.commit_sos1_promotions_loop cons sos1s deps nid promos i =
      ok (cons', sos1s', deps', nid')) :
    nid' = stepN nid (promos.val.length - i.val) ∧
    (∀ p ∈ cons'.entries, p ∈ cons.entries ∧
      ∀ k (hk : k < promos.val.length), i.val ≤ k →
        p.1 ∉ promos.val[k].relaxed_constraint_ids.entries) ∧
    (∀ p ∈ sos1s'.entries, p ∈ sos1s.entries ∨
      ∃ pl ∈ promos.val, p = (pl.sos1_constraint_id, pl.sos1_constraint)) ∧
    (∀ p ∈ deps'.entries, p ∈ deps.entries ∨
      ∃ pl ∈ promos.val, ∃ m, (m, p.1) ∈ pl.fresh_selectors.entries ∧ p.2 = .NonzeroIndicator m) := by
  unfold instance.commit_sos1_promotions_loop at hok
  by_cases hlt : i.val < promos.val.length
  · have hlt_u : i < Slice.len promos := by rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_pos hlt_u] at hok
    rw [slice_index_eq_ok promos i hlt, bind_ok] at hok
    set pl := promos.val[i.val]
    have hpl_mem : pl ∈ promos.val := List.getElem_mem hlt
    rcases bind_eq_ok hok with ⟨cons1, hrc, hok⟩
    unfold instance.remove_constraint_set collections.OrderedSet.iter at hrc
    rw [bind_ok] at hrc
    have hrc_sub := remove_constraint_set_loop_sub pl.relaxed_constraint_ids.entries cons hrc
    have hsc : sos1.Sos1Constraint.Insts.CoreCloneClone.clone pl.sos1_constraint =
        ok pl.sos1_constraint := by
      unfold sos1.Sos1Constraint.Insts.CoreCloneClone.clone
        collections.OrderedSet.Insts.CoreCloneClone.clone
      cases pl.sos1_constraint; simp [bind_ok]
    rw [show promos.val[i.val] = pl from rfl] at hok
    rw [hsc, bind_ok] at hok
    unfold collections.OrderedMap.insert at hok
    simp only [sos1ConstraintID_raw_id, bind_ok] at hok
    set sos1s1 : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint :=
      ⟨(mapInsertList pl.sos1_constraint_id pl.sos1_constraint sos1s.entries).2, _⟩
    rcases bind_eq_ok hok with ⟨deps1, hdeps1, hok⟩
    unfold instance.insert_fresh_selector_deps collections.OrderedMap.iter at hdeps1
    rw [bind_ok] at hdeps1
    have hdeps1_m := insert_fresh_selector_deps_loop_mem pl.fresh_selectors.entries deps hdeps1
    rw [step_next_id_eq, bind_ok] at hok
    rcases usize_add_one_eq_ok i hlt promos.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq, bind_ok] at hok
    have ⟨hnid, hcs, hss, hds⟩ := commit_sos1_promotions_loop_wf cons1 sos1s1 deps1 (stepN nid 1)
      promos i1 (by omega) hok
    refine ⟨?_, fun p hp => ?_, fun p hp => ?_, fun p hp => ?_⟩
    · rw [hnid, stepN_add]; congr 1; omega
    · rcases hcs p hp with ⟨hp1, hnot_gt⟩
      rcases hrc_sub p hp1 with ⟨hp0, hnot_i⟩
      refine ⟨hp0, fun k hk hle => ?_⟩
      by_cases he : k = i.val
      · subst he; exact hnot_i
      · exact hnot_gt k hk (by omega)
    · rcases hss p hp with h1 | h2
      · rcases (mapInsertList_mem_iff sos1s.sorted pl.sos1_constraint_id pl.sos1_constraint p).mp h1 with rfl | ⟨h0, _⟩
        · exact Or.inr ⟨pl, hpl_mem, rfl⟩
        · exact Or.inl h0
      · exact Or.inr h2
    · rcases hds p hp with h1 | h2
      · rcases hdeps1_m p h1 with h0 | ⟨m, hm, heq⟩
        · exact Or.inl h0
        · exact Or.inr ⟨pl, hpl_mem, m, hm, heq⟩
      · exact Or.inr h2
  · have hnot : ¬ (i < Slice.len promos) := by rw [UScalar.lt_equiv]; simpa [Slice.len] using hlt
    rw [if_neg hnot] at hok
    have := ok_eq_ok_iff.mp hok
    rcases Prod.mk.inj this with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
    rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
    have h0 : promos.val.length - i.val = 0 := by omega
    rw [h0]
    exact ⟨rfl, fun _ h => ⟨h, fun k hk hle => by omega⟩, fun _ h => Or.inl h, fun _ h => Or.inl h⟩
termination_by promos.val.length - i.val
decreasing_by all_goals (dsimp only at *; omega)

private theorem plan_reify_sos1_wf_aux
    (inst : instance.Instance ℚ)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {plan : sos1_promotion.Sos1ReificationPlan ℚ}
    (hrplan : sos1_promotion.plan_reify_and_promote_sos1_big_m ratScalar
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      inst request exactTol = ok (.Ok plan)) :
    (∀ p ∈ plan.derived_fixes.entries, p.2 = 0 ∨ p.2 = 1) ∧
    (∀ lo, inst.next_constraint_id = some lo →
      ∀ pl ∈ plan.promotions.val,
        lo.val ≤ pl.sos1_constraint_id.val ∧
        pl.sos1_constraint_id.val < lo.val + plan.promotions.val.length) ∧
    (∀ q ∈ plan.tightened_bounds.entries, ∃ pl ∈ plan.promotions.val,
      q.1 ∈ pl.sos1_constraint.variables.entries ∨ ∃ m, (m, q.1) ∈ pl.fresh_selectors.entries) := by
  unfold sos1_promotion.plan_reify_and_promote_sos1_big_m at hrplan
  rcases bind_eq_ok hrplan with ⟨trip, hreq, hrplan⟩
  rcases trip with ⟨pend, init_outs, der⟩
  simp only [uncurry_apply_pair] at hrplan
  unfold sos1_promotion.reify_sos1_requests collections.OrderedMap.new
    collections.OrderedMap.iter at hreq
  simp only [bind_ok] at hreq
  have hder_b := reify_sos1_requests_loop_bin _ inst request.entries
    ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩ (alloc.vec.Vec.new _)
    (fun d hd => by simp [alloc.vec.Vec.new] at hd) hreq
  rcases bind_eq_ok hrplan with ⟨native, hnative, hrplan⟩
  rcases bind_eq_ok hrplan with ⟨fpair, hfold, hrplan⟩
  rcases fpair with ⟨outs, promos⟩
  simp only [uncurry_apply_pair] at hrplan
  rcases bind_eq_ok hrplan with ⟨rmerge, hmerge, hrplan⟩
  cases rmerge with
  | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hrplan; cases ok_eq_ok_iff.mp hrplan
  | Ok fixes =>
    simp only [try_branch_ok, bind_ok] at hrplan
    have hp_eq := ok_eq_ok_iff.mp hrplan; injection hp_eq with hp_eq; subst hp_eq
    unfold promotion.merge_derived_fixes collections.OrderedMap.new at hmerge
    rw [bind_ok] at hmerge
    have hfx_bin := merge_derived_fixes_loop_bin _ inst outs der hder_b
      ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) 0#usize (Nat.zero_le _) hmerge
    unfold sos1_promotion.fold_native_sos1_plan collections.OrderedMap.iter at hfold
    rw [bind_ok] at hfold
    have ⟨hflen, hfmem, _, hfall⟩ := fold_native_sos1_plan_loop_len native.entries.entries init_outs
      (alloc.vec.Vec.new _) hfold
    change promos.val.length = 0 + okCount native.entries.entries at hflen
    rw [Nat.zero_add] at hflen
    unfold sos1_promotion.plan_promote_sos1_big_m at hnative
    rcases bind_eq_ok hnative with ⟨initial, hinit, hnative⟩
    unfold sos1_promotion.check_sos1_candidates collections.OrderedMap.new
      collections.OrderedMap.iter at hinit
    simp only [bind_ok] at hinit
    have hinit_tb := check_sos1_candidates_loop_tb_keys _ inst pend.entries
      ⟨[], List.Pairwise.nil⟩ (fun _ h => by cases h) hinit
    rcases bind_eq_ok hnative with ⟨conflicts, _, hnative⟩
    rcases bind_eq_ok hnative with ⟨rpair, hrec, hnative⟩
    rcases rpair with ⟨reconciled, scnt⟩
    simp only [uncurry_apply_pair] at hnative
    unfold sos1_promotion.apply_sos1_conflicts collections.OrderedMap.new
      collections.OrderedMap.iter at hrec
    simp only [bind_ok] at hrec
    have hrec_tb := apply_sos1_conflicts_loop_tb_keys initial.entries conflicts
      ⟨[], List.Pairwise.nil⟩ 0#usize hinit_tb (fun _ h => by cases h) hrec
    unfold instance.Instance.Insts.Ommx_corePromotionPromotionView.next_constraint_id at hnative
    rw [bind_ok] at hnative
    rcases bind_eq_ok hnative with ⟨bcap, _, hnative⟩
    cases bcap with
    | false =>
      rw [if_neg (by decide)] at hnative
      rcases bind_eq_ok hnative with ⟨om, hom, hnative⟩
      unfold collections.OrderedMap.new at hnative; simp only [bind_ok] at hnative
      have hne := ok_eq_ok_iff.mp hnative; subst hne
      unfold sos1_promotion.reject_sos1_for_id_exhaustion collections.OrderedMap.new
        collections.OrderedMap.iter at hom
      simp only [bind_ok] at hom
      have hno : ∀ p ∈ om.entries, ∀ pl, p.2 ≠ .Ok pl := by
        suffices ∀ (l : List (Std.U64 × core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
            (acc out : collections.OrderedMap id.ConstraintID _),
            (∀ p ∈ acc.entries, ∀ pl, p.2 ≠ .Ok pl) →
            sos1_promotion.reject_sos1_for_id_exhaustion_loop ratClone l scnt acc = ok out →
            ∀ p ∈ out.entries, ∀ pl, p.2 ≠ .Ok pl from
          this reconciled.entries ⟨[], List.Pairwise.nil⟩ om (fun _ h => by cases h) hom
        intro l; induction l with
        | nil =>
          intro acc out hacc h
          unfold sos1_promotion.reject_sos1_for_id_exhaustion_loop collections.MapIter.next at h
          simp only [bind_ok] at h; rw [← ok_eq_ok_iff.mp h]; exact hacc
        | cons p tl ih =>
          intro acc out hacc h
          unfold sos1_promotion.reject_sos1_for_id_exhaustion_loop collections.MapIter.next at h
          simp only [constraintID_from_raw, bind_ok] at h
          rcases bind_eq_ok h with ⟨_, _, h⟩
          unfold collections.OrderedMap.insert at h; simp only [constraintID_raw_id, bind_ok] at h
          apply ih ⟨(mapInsertList p.1 _ acc.entries).2, _⟩ out ?_ h
          intro q hq pl
          rcases (mapInsertList_mem_iff acc.sorted p.1 _ q).mp hq with rfl | ⟨hq', _⟩
          · intro heq; cases heq
          · exact hacc q hq' pl
      refine ⟨hfx_bin, fun _ _ pl hpl => ?_, fun _ hq => by cases hq⟩
      rcases hfmem pl hpl with h0 | ⟨p, hp, hpeq⟩
      · simp [alloc.vec.Vec.new] at h0
      · exact absurd hpeq (hno p hp pl)
    | true =>
      rw [if_pos rfl] at hnative
      unfold sos1_promotion.allocate_sos1_ids_and_bounds collections.OrderedMap.new
        collections.OrderedMap.iter at hnative
      simp only [bind_ok] at hnative
      rcases bind_eq_ok hnative with ⟨ap, hap, hnative⟩
      rcases ap with ⟨ents, tbs⟩
      simp only [uncurry_apply_pair] at hnative
      have hne := ok_eq_ok_iff.mp hnative; subst hne
      cases hnid : inst.next_constraint_id with
      | none =>
        rw [hnid] at hap
        have hno_none : ∀ (l : List (Std.U64 × core.result.Result (sos1_promotion.Sos1Candidate ℚ) (sos1_promotion.Sos1PromotionError ℚ)))
            (acc : collections.OrderedMap id.ConstraintID _) (tb0 : collections.OrderedMap id.VariableID (bound.Bound ℚ))
            (o1 : collections.OrderedMap id.ConstraintID _) (tb1 : collections.OrderedMap id.VariableID (bound.Bound ℚ)),
            tb0.entries = [] →
            sos1_promotion.allocate_sos1_ids_and_bounds_loop ratScalar l none scnt acc tb0 = ok (o1, tb1) →
            tb1.entries = [] := by
          intro l; induction l with
          | nil =>
            intro acc tb0 o1 tb1 h0 h
            unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at h
            simp only [bind_ok] at h; rw [← (Prod.mk.inj (ok_eq_ok_iff.mp h)).2]; exact h0
          | cons p tl ih =>
            rcases p with ⟨k, r⟩
            intro acc tb0 o1 tb1 h0 h
            unfold sos1_promotion.allocate_sos1_ids_and_bounds_loop collections.MapIter.next at h
            simp only [constraintID_from_raw, bind_ok, uncurry_apply_pair] at h
            rcases bind_eq_ok h with ⟨q4, hq4, h⟩; rcases q4 with ⟨n1, tb1', it2, ent⟩
            simp only [uncurry_apply_pair] at h
            cases r with
            | Ok _ =>
              rcases bind_eq_ok hq4 with ⟨rc, _, hq4⟩
              cases rc with
              | Err _ =>
                have heq := ok_eq_ok_iff.mp hq4
                rcases Prod.mk.inj heq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
                rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
                unfold collections.OrderedMap.insert at h; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at h
                exact ih _ tb0 o1 tb1 h0 h
              | Ok _ =>
                have heq := ok_eq_ok_iff.mp hq4
                rcases Prod.mk.inj heq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
                rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
                unfold collections.OrderedMap.insert at h; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at h
                exact ih _ tb0 o1 tb1 h0 h
            | Err _ =>
              rcases bind_eq_ok hq4 with ⟨_, _, hq4⟩
              have heq := ok_eq_ok_iff.mp hq4
              rcases Prod.mk.inj heq with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
              rcases Prod.mk.inj h3 with ⟨rfl, rfl⟩
              unfold collections.OrderedMap.insert at h; simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at h
              exact ih _ tb0 o1 tb1 h0 h
        have htbe := hno_none reconciled.entries ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩ ents tbs rfl hap
        refine ⟨hfx_bin, (fun _ hlo => by cases hlo), (fun q hq => by rw [htbe] at hq; cases hq)⟩
      | some lo =>
        rw [hnid] at hap
        have ⟨hnat_b, hnat_tb⟩ := allocate_sos1_ids_and_bounds_loop_seq lo reconciled.entries
          reconciled.sorted scnt ⟨[], List.Pairwise.nil⟩ ⟨[], List.Pairwise.nil⟩
          (fun _ h => by cases h) hrec_tb (fun _ h => by cases h) (fun _ h => by cases h) hap
        refine ⟨hfx_bin, fun lo' hlo' pl hpl => ?_, fun q hq => ?_⟩
        · injection hlo' with hlo'; subst hlo'
          rcases hfmem pl hpl with h0 | ⟨p, hp, hpeq⟩
          · simp [alloc.vec.Vec.new] at h0
          · rw [hflen]; exact hnat_b p hp pl hpeq
        · rcases hnat_tb q hq with ⟨p, hp, pl, hpl, hmem⟩
          exact ⟨pl, hfall p hp pl hpl, hmem⟩

/-- Extracted `Instance::reify_and_promote_sos1_big_m` preserves `WellFormed`. -/
theorem reify_promote_sos1_preserves_wellFormed
    {inst inst_after : instance.Instance ℚ} (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {report : collections.OrderedMap id.ConstraintID
      (promotion.ReifiedPromotion id.Sos1ConstraintID (sos1_promotion.Sos1ReifyError ℚ))}
    (hok : instance.Instance.reify_and_promote_sos1_big_m ratScalar inst request exactTol =
      ok (.Ok (inst_after, report))) :
    WellFormed inst_after := by
  have hi := wellFormed_to_hostInvariants hwf
  unfold instance.Instance.reify_and_promote_sos1_big_m at hok
  rcases bind_eq_ok hok with ⟨rplan, hrplan, hok⟩
  cases rplan with
  | Err _ => cases ok_eq_ok_iff.mp hok
  | Ok plan =>
    have hpi := plan_reify_sos1_view_internal
      (instance.Instance.Insts.Ommx_corePromotionPromotionView ratScalar)
      inst inst (FullFeasible inst) (fun _ h => h) (instance_clip_variable_bound_sound inst)
      (instance_view_consistent inst) hwf request hrplan
    dsimp only [Sos1PlanInternalSpec] at hpi
    rcases hpi with ⟨_, _, hprom_val, hpw, _, hprom_ge, hprom_disj, htb_spec, _, _, _⟩
    dsimp only [ValidPlannedSos1, Sos1CandidateSound] at hprom_val
    have ⟨hder_bin, hprom_lt, htb_keys⟩ := plan_reify_sos1_wf_aux inst request hrplan
    -- Every tightened-bound variable is unfixed in `inst.fixed_values`:
    have htb_unfixed : ∀ q ∈ plan.tightened_bounds.entries,
        mapLookup q.1 inst.fixed_values.entries = none := fun q hq => by
      rcases htb_keys q hq with ⟨pl, hpl, hmem | ⟨m, hfr⟩⟩
      · rcases (hprom_val pl hpl).2.2.2.1 q.1 hmem with ⟨_, _, _, hunf, _⟩; exact hunf
      · exact ((hprom_val pl hpl).2.2.2.2.1 (m, q.1) hfr).2.2.2.2.1
    -- Step through `commit_sos1_promotions`:
    rcases bind_eq_ok hok with ⟨guarded, _, hok⟩
    rcases bind_eq_ok hok with ⟨c5, hcom, hok⟩
    rcases c5 with ⟨vars_m, cons_m, sos1s_m, deps_m, nid_m⟩
    simp only [uncurry_apply_pair] at hok
    unfold instance.commit_sos1_promotions at hcom
    rcases bind_eq_ok hcom with ⟨vars_m', hatb, hcom⟩
    rcases bind_eq_ok hcom with ⟨c4, hc4, hcom⟩
    rcases c4 with ⟨cons_m', sos1s_m', deps_m', nid_m'⟩
    simp only [uncurry_apply_pair] at hcom
    have hce := (ok_eq_ok_iff.mp hcom).symm
    rcases Prod.mk.inj hce with ⟨rfl, h2⟩; rcases Prod.mk.inj h2 with ⟨rfl, h3⟩
    rcases Prod.mk.inj h3 with ⟨rfl, h4⟩; rcases Prod.mk.inj h4 with ⟨rfl, rfl⟩
    unfold instance.apply_tightened_bounds collections.OrderedMap.iter at hatb
    rw [bind_ok] at hatb
    have ⟨hvars_vb, hvars_keys, hvars_kind, hvars_pres⟩ :=
      apply_tightened_bounds_loop_wf plan.tightened_bounds.entries inst.decision_variables
        (fun p hp => (htb_spec p hp).1) hwf.2.1 hatb
    have ⟨hnid_m, hcons_sub, hsos1_sub, hdeps_sub⟩ := commit_sos1_promotions_loop_wf
      inst.constraints inst.sos1_constraints inst.dependencies inst.next_constraint_id
      (alloc.vec.Vec.deref plan.promotions) 0#usize (Nat.zero_le _) hc4
    have hdv_eq : (alloc.vec.Vec.deref plan.promotions).val = plan.promotions.val := by
      simp [alloc.vec.Vec.deref]
    rw [hdv_eq] at hnid_m hcons_sub hsos1_sub hdeps_sub
    have hsub0 : plan.promotions.val.length - (0#usize).val = plan.promotions.val.length := by
      simp
    rw [hsub0] at hnid_m
    -- Helper: lift any `(v, dv) ∈ inst.decision_variables` to `vars_m` preserving `kind`:
    have hdv_lift : ∀ v dv, (v, dv) ∈ inst.decision_variables.entries →
        ∃ dv', (v, dv') ∈ vars_m.entries ∧ dv'.kind = dv.kind := fun v dv hdv => by
      rcases (hvars_keys v).mpr ⟨dv, hdv⟩ with ⟨dv', hdv'⟩
      exact ⟨dv', hdv', hvars_kind v dv dv' hdv hdv'⟩
    -- Key cross-promotion lemma: a fresh selector `s` of `pl1` never appears in `pl2.sos1_constraint.variables`!
    have hfresh_not_in_other_sos1 : ∀ pl1 ∈ plan.promotions.val, ∀ m s, (m, s) ∈ pl1.fresh_selectors.entries →
        ∀ pl2 ∈ plan.promotions.val, s ∉ pl2.sos1_constraint.variables.entries := by
      intro pl1 hpl1 m s hms pl2 hpl2 hs2
      have hfs1 := (hprom_val pl1 hpl1).2.2.2.2.1 (m, s) hms
      by_cases hsame : pl1.source_constraint_id = pl2.source_constraint_id
      · -- `pl1 = pl2` by strict sorting of `source_constraint_id`, contradicting `s ∉ pl1.variables`!
        have hpl_eq : pl1 = pl2 := by
          clear hprom_val hprom_ge hprom_disj htb_spec hder_bin hprom_lt htb_keys htb_unfixed
          generalize hls : plan.promotions.val = ls at hpw hpl1 hpl2
          clear hls
          induction ls with
          | nil => cases hpl1
          | cons hd tl ih =>
            rcases List.pairwise_cons.mp hpw with ⟨hhd, htl⟩
            rcases List.mem_cons.mp hpl1 with rfl | h1 <;> rcases List.mem_cons.mp hpl2 with rfl | h2
            · rfl
            · have := hhd pl2 h2; rw [hsame] at this; exact absurd this (Nat.lt_irrefl _)
            · have := hhd pl1 h1; rw [hsame] at this; exact absurd this (Nat.lt_irrefl _)
            · exact ih htl h1 h2
        subst hpl_eq; exact hfs1.2.1 hs2
      · -- `pl2.source_constraint_id ∉ pl1.relaxed_constraint_ids` by `hprom_disj`, contradicting `s` absent outside `pl1.relaxed`!
        have hv2 := hprom_val pl2 hpl2
        rcases hfs1.2.2.2.1 with ⟨_, _, _, _, dv_s, hdv_s, hks, _⟩
        rcases hv2.2.2.1 with ⟨c2, hc2, hterms2⟩
        rcases hv2.2.2.2.1 s hs2 with ⟨dv_s2, hdv_s2, _, _, _, _, hfr_ne_bin⟩
        have hdv_eq : dv_s2 = dv_s := by
          have e1 := (mapLookup_eq_some_iff inst.decision_variables.sorted s dv_s2).mpr hdv_s2
          have e2 := (mapLookup_eq_some_iff inst.decision_variables.sorted s dv_s).mpr hdv_s
          rw [e1] at e2; injection e2
        subst hdv_eq
        have hlu_none : mapLookup s pl2.fresh_selectors.entries = none := by
          cases hlu : mapLookup s pl2.fresh_selectors.entries with
          | none => rfl
          | some s' => exact absurd hks (hfr_ne_bin s' hlu)
        have htm := hterms2 s hs2; rw [hlu_none] at htm
        rcases List.mem_map.mp htm with ⟨r, hr, hrs⟩
        have hnot_rel : pl2.source_constraint_id ∉ pl1.relaxed_constraint_ids.entries := fun hrel =>
          hprom_disj pl1 hpl1 pl2 hpl2 hsame pl2.source_constraint_id hrel hv2.2.1
        exact hfs1.2.2.2.2.2.2.2.1 (pl2.source_constraint_id, c2) hc2 hnot_rel r hr hrs
    let inst_mid : instance.Instance ℚ :=
      { inst with
        decision_variables := vars_m, dependencies := deps_m,
        constraints := cons_m, sos1_constraints := sos1s_m, next_constraint_id := nid_m }
    have hi_mid : HostInvariants inst_mid :=
      { obj_vars := fun p hp => (hvars_keys p.1).mpr (hi.obj_vars p hp)
        fv_vars := fun p hp => (hvars_keys p.1).mpr (hi.fv_vars p hp)
        deps_wf := fun p hp => by
          rcases hdeps_sub p hp with h0 | ⟨pl, hpl, m, hm, hpeq⟩
          · rcases hi.deps_wf p h0 with ⟨⟨dv_s, hdv_s, hks⟩, hunf, hm_spec⟩
            rcases hdv_lift p.1 dv_s hdv_s with ⟨dv_s', hdv_s', hks'⟩
            refine ⟨⟨dv_s', hdv_s', hks'.trans hks⟩, hunf, ?_⟩
            cases hd2 : p.2 with
            | NonzeroIndicator m =>
              rw [hd2] at hm_spec
              rcases hm_spec with ⟨dv_m, hdv_m, hkm⟩
              rcases hdv_lift m dv_m hdv_m with ⟨dv_m', hdv_m', hkm'⟩
              exact ⟨dv_m', hdv_m', by rw [hkm']; exact hkm⟩
          · have hfs := (hprom_val pl hpl).2.2.2.2.1 (m, p.1) hm
            rcases hfs.2.2.2.1 with ⟨dv_m, hdv_m, hkm, _, dv_s, hdv_s, hks, _⟩
            rcases hdv_lift p.1 dv_s hdv_s with ⟨dv_s', hdv_s', hks'⟩
            rcases hdv_lift m dv_m hdv_m with ⟨dv_m', hdv_m', hkm'⟩
            refine ⟨⟨dv_s', hdv_s', hks'.trans hks⟩,
              (fun v hv => by
                have e := (mapLookup_eq_some_iff inst.fixed_values.sorted p.1 v).mpr hv
                rw [hfs.2.2.2.2.1] at e; cases e),
              by rw [hpeq]; exact ⟨dv_m', hdv_m', by rw [hkm']; exact hkm⟩⟩
        cons_vars := fun p hp q hq => (hvars_keys q.1).mpr (hi.cons_vars p (hcons_sub p hp).1 q hq)
        ind_vars := fun p hp =>
          ⟨by rcases (hi.ind_vars p hp).1 with ⟨dv, hdv, hk⟩
              rcases hdv_lift p.2.indicator_variable dv hdv with ⟨dv', hdv', hk'⟩
              exact ⟨dv', hdv', hk'.trans hk⟩,
           fun q hq => (hvars_keys q.1).mpr ((hi.ind_vars p hp).2 q hq)⟩
        oh_vars := fun p hp v hv => by
          rcases hi.oh_vars p hp v hv with ⟨dv, hdv, hk⟩
          rcases hdv_lift v dv hdv with ⟨dv', hdv', hk'⟩
          exact ⟨dv', hdv', hk'.trans hk⟩
        sos1_vars := fun p hp v hv => by
          rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact (hvars_keys v).mpr (hi.sos1_vars p h0 v hv)
          · rcases (hprom_val pl hpl).2.2.2.1 v hv with ⟨dv, hdv, _⟩
            exact (hvars_keys v).mpr ⟨dv, hdv⟩
        obj_unfixed := hi.obj_unfixed
        cons_unfixed := fun p hp => hi.cons_unfixed p (hcons_sub p hp).1
        ind_unfixed := hi.ind_unfixed
        oh_unfixed := hi.oh_unfixed
        sos1_unfixed := fun p hp u hu v hv => by
          rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.sos1_unfixed p h0 u hu v hv
          · rcases (hprom_val pl hpl).2.2.2.1 u hu with ⟨_, _, _, hunf, _⟩
            have e := (mapLookup_eq_some_iff inst.fixed_values.sorted u v).mpr hv
            rw [hunf] at e; cases e
        obj_nodep := fun p hp d hd => by
          rcases hdeps_sub (p.1, d) hd with hd0 | ⟨pl, hpl, m, hm, _⟩
          · exact hi.obj_nodep p hp d hd0
          · exact ((hprom_val pl hpl).2.2.2.2.1 (m, p.1) hm).2.2.2.2.2.2.1 p hp rfl
        cons_nodep := fun p hp q hq d hd => by
          rcases hdeps_sub (q.1, d) hd with hd0 | ⟨pl, hpl, m, hm, _⟩
          · exact hi.cons_nodep p (hcons_sub p hp).1 q hq d hd0
          · rcases List.mem_iff_getElem.mp hpl with ⟨k, hk, rfl⟩
            have hnot_rel := (hcons_sub p hp).2 k hk (Nat.zero_le _)
            exact ((hprom_val _ hpl).2.2.2.2.1 (m, q.1) hm).2.2.2.2.2.2.2.1 p (hcons_sub p hp).1 hnot_rel q hq rfl
        ind_nodep := fun p hp =>
          ⟨fun d hd => by
            rcases hdeps_sub (p.2.indicator_variable, d) hd with hd0 | ⟨pl, hpl, m, hm, _⟩
            · exact (hi.ind_nodep p hp).1 d hd0
            · exact ((hprom_val pl hpl).2.2.2.2.1 (m, p.2.indicator_variable) hm).2.2.2.2.2.2.2.2.1 p hp |>.1 rfl,
           fun q hq d hd => by
            rcases hdeps_sub (q.1, d) hd with hd0 | ⟨pl, hpl, m, hm, _⟩
            · exact (hi.ind_nodep p hp).2 q hq d hd0
            · exact ((hprom_val pl hpl).2.2.2.2.1 (m, q.1) hm).2.2.2.2.2.2.2.2.1 p hp |>.2 q hq rfl⟩
        oh_nodep := fun p hp u hu d hd => by
          rcases hdeps_sub (u, d) hd with hd0 | ⟨pl, hpl, m, hm, _⟩
          · exact hi.oh_nodep p hp u hu d hd0
          · exact ((hprom_val pl hpl).2.2.2.2.1 (m, u) hm).2.2.2.2.2.2.2.2.2.1 p hp hu
        sos1_nodep := fun p hp u hu d hd => by
          rcases hsos1_sub p hp with h0 | ⟨pl2, hpl2, rfl⟩
          · rcases hdeps_sub (u, d) hd with hd0 | ⟨pl1, hpl1, m1, hm1, _⟩
            · exact hi.sos1_nodep p h0 u hu d hd0
            · exact ((hprom_val pl1 hpl1).2.2.2.2.1 (m1, u) hm1).2.2.2.2.2.2.2.2.2.2 p h0 hu
          · rcases hdeps_sub (u, d) hd with hd0 | ⟨pl1, hpl1, m1, hm1, _⟩
            · rcases (hprom_val pl2 hpl2).2.2.2.1 u hu with ⟨_, _, _, _, hnd, _⟩
              have e := (mapLookup_eq_some_iff inst.dependencies.sorted u d).mpr hd0
              rw [hnd] at e; cases e
            · exact hfresh_not_in_other_sos1 pl1 hpl1 m1 u hm1 pl2 hpl2 hu
        disj_ind_cons := fun p hp c hc => hi.disj_ind_cons p hp c (hcons_sub _ hc).1
        disj_oh_cons := fun p hp c hc => hi.disj_oh_cons p hp c (hcons_sub _ hc).1
        disj_oh_ind := hi.disj_oh_ind
        disj_sos1_cons := fun p hp c hc => by
          rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.disj_sos1_cons p h0 c (hcons_sub _ hc).1
          · rcases hprom_ge pl hpl with ⟨lo, hlo, hge⟩
            have hlt := (hi.next_id_bound lo hlo).1 (pl.sos1_constraint_id, c) (hcons_sub _ hc).1
            dsimp only at hlt; omega
        disj_sos1_ind := fun p hp ic hic => by
          rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.disj_sos1_ind p h0 ic hic
          · rcases hprom_ge pl hpl with ⟨lo, hlo, hge⟩
            have hlt := (hi.next_id_bound lo hlo).2.1 (pl.sos1_constraint_id, ic) hic
            dsimp only at hlt; omega
        disj_sos1_oh := fun p hp oh hoh => by
          rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
          · exact hi.disj_sos1_oh p h0 oh hoh
          · rcases hprom_ge pl hpl with ⟨lo, hlo, hge⟩
            have hlt := (hi.next_id_bound lo hlo).2.2.1 (pl.sos1_constraint_id, oh) hoh
            dsimp only at hlt; omega
        next_id_bound := fun nxt hnxt => by
          dsimp only [inst_mid] at hnxt
          rw [hnid_m] at hnxt
          have hstep_none : ∀ n, stepN none n = none := fun n => by
            induction n with | zero => rfl | succ n ih => simp [stepN, ih]
          cases hnid0 : inst.next_constraint_id with
          | none => rw [hnid0, hstep_none] at hnxt; cases hnxt
          | some lo =>
            rw [hnid0] at hnxt
            have hnxt_val := stepN_some_val lo plan.promotions.val.length nxt hnxt
            have ⟨h1, h2, h3, h4⟩ := hi.next_id_bound lo hnid0
            refine ⟨fun p hp => by have := h1 p (hcons_sub p hp).1; omega,
              fun p hp => by have := h2 p hp; omega,
              fun p hp => by have := h3 p hp; omega,
              fun p hp => ?_⟩
            rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
            · have := h4 p h0; omega
            · have := (hprom_lt lo hnid0 pl hpl).2; dsimp only; omega }
    -- L7 fixed-value domain preservation across `apply_tightened_bounds` (tightened vars are unfixed!):
    have hfv_dom_mid : ∀ p ∈ inst.fixed_values.entries, ∀ dv,
        (p.1, dv) ∈ vars_m.entries → DomainHolds dv p.2 := fun p hp dv hdv => by
      rcases hi.fv_vars p hp with ⟨dv0, hdv0⟩
      have hnot_tb : ∀ q ∈ plan.tightened_bounds.entries, q.1 ≠ p.1 := fun q hq heq => by
        have hunf := htb_unfixed q hq
        rw [heq] at hunf
        have e := (mapLookup_eq_some_iff inst.fixed_values.sorted p.1 p.2).mpr hp
        rw [hunf] at e; cases e
      have hdv0_m : (p.1, dv0) ∈ vars_m.entries := hvars_pres (p.1, dv0) hdv0 hnot_tb
      have heq : dv = dv0 := by
        have e1 := (mapLookup_eq_some_iff vars_m.sorted p.1 dv).mpr hdv
        have e2 := (mapLookup_eq_some_iff vars_m.sorted p.1 dv0).mpr hdv0_m
        rw [e1] at e2; injection e2
      rw [heq]; exact hwf.2.2.2.2.2.2.2 p hp dv0 hdv0
    have hwf_mid : WellFormed inst_mid :=
      ⟨hwf.1, hvars_vb, fun p hp => hwf.2.2.1 p (hcons_sub p hp).1, hwf.2.2.2.1,
       hwf.2.2.2.2.1,
       fun p hp => by
         rcases hsos1_sub p hp with h0 | ⟨pl, hpl, rfl⟩
         · exact hwf.2.2.2.2.2.1 p h0
         · exact (hprom_val pl hpl).1,
       hostInvariants_to_from_full_parts hi_mid, hfv_dom_mid⟩
    rcases bind_eq_ok hok with ⟨bemp, _, hok⟩
    cases bemp with
    | true =>
      rw [if_pos rfl] at hok
      rcases bind_eq_ok hok with ⟨_, _, hok⟩
      have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨hinst, _⟩
      rw [← hinst]; exact hwf_mid
    | false =>
      rw [if_neg (by decide)] at hok
      rcases bind_eq_ok hok with ⟨radf, hradf, hok⟩
      cases radf with
      | Err _ => simp only [try_branch_err, bind_ok, from_residual_same] at hok; cases ok_eq_ok_iff.mp hok
      | Ok inst_adf =>
        simp only [try_branch_ok, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨_, _, hok⟩
        have := ok_eq_ok_iff.mp hok; injection this with h; rcases Prod.mk.inj h with ⟨hinst, _⟩
        rw [← hinst]
        exact apply_derived_fixes_preserves_wellFormed hwf_mid plan.derived_fixes guarded hder_bin hradf

end OmmxCore.Proofs
