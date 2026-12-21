import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.OrderedMap
import Proofs.Linear
import OMMXProof.Instance.Transform.IndicatorBigM.Formulation

/-!
# AI-Maintained Proofs for Extracted Indicator Big-M Lowering

Connects the Aeneas-extracted `Instance::convert_indicator_to_constraint`
(including `plan_indicator_conversion`, `apply_indicator_plan`, and
`with_reserved_constraint_id`) to `Spec.Definitions` and
`OMMXProof.Instance.IndicatorBigM.{upperSide_iff_indicator, equalitySides_iff_indicator}`.
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-! ## Low-level `Result` / `U64` / `Try` helpers -/

private theorem u64_checked_add_one_some {v w : Std.U64}
    (h : U64.checked_add v 1#u64 = some w) : w.val = v.val + 1 := by
  have hspec := U64.checked_add_bv_spec v 1#u64
  rw [h] at hspec
  simpa using hspec.2.1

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

private theorem kind_eq_spec (a b : decision_variable.Kind) :
    ∃ res, decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq a b = ok res ∧
      (res = true ↔ a = b) := by
  unfold decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq
  cases a <;> cases b <;> refine ⟨_, rfl, ?_⟩ <;>
    simp [decision_variable.Kind.read_discriminant]

private theorem kind_ne_binary_spec (a : decision_variable.Kind) :
    ∃ res, core.cmp.PartialEq.ne.trait_default
        decision_variable.Kind.Insts.CoreCmpPartialEqKind a decision_variable.Kind.Binary = ok res ∧
      (res = true ↔ a ≠ decision_variable.Kind.Binary) := by
  unfold core.cmp.PartialEq.ne.trait_default core.cmp.PartialEq.ne.default
  rcases kind_eq_spec a .Binary with ⟨b, hb, hiff⟩
  refine ⟨!b, ?_, by cases b <;> simp_all⟩
  simp [hb]

private theorem bound_upper_eq (b : bound.Bound ℚ) :
    bound.Bound.impl.upper ratScalar b = ok b.upper := by
  unfold bound.Bound.impl.upper; cases b.upper <;> rfl

private theorem bound_lower_eq (b : bound.Bound ℚ) :
    bound.Bound.impl.lower ratScalar b = ok b.lower := by
  unfold bound.Bound.impl.lower; cases b.lower <;> rfl

private theorem max_opt_u64_ge_right (a b : Option Std.U64) :
    ∃ m, instance.max_opt_u64 a b = ok m ∧
      ∀ x, b = some x → ∃ y, m = some y ∧ x.val ≤ y.val := by
  unfold instance.max_opt_u64
  cases a with
  | none =>
    cases b with
    | none => exact ⟨none, rfl, fun _ h => by cases h⟩
    | some y => exact ⟨some y, rfl, fun _ hy => by injection hy with hy; subst hy; exact ⟨y, rfl, le_rfl⟩⟩
  | some x =>
    cases b with
    | none => exact ⟨some x, rfl, fun _ h => by cases h⟩
    | some y =>
      dsimp only
      by_cases hge : x ≥ y
      · rw [if_pos hge]
        have hle : y.val ≤ x.val := by simpa [GE.ge, UScalar.le_equiv] using hge
        exact ⟨some x, rfl, fun _ hy => by injection hy with hy; subst hy; exact ⟨x, rfl, hle⟩⟩
      · rw [if_neg hge]
        exact ⟨some y, rfl, fun _ hy => by injection hy with hy; subst hy; exact ⟨y, rfl, le_rfl⟩⟩

private theorem max_opt_u64_ge_left (a b : Option Std.U64) :
    ∃ m, instance.max_opt_u64 a b = ok m ∧
      ∀ x, a = some x → ∃ y, m = some y ∧ x.val ≤ y.val := by
  unfold instance.max_opt_u64
  cases a with
  | none =>
    cases b with
    | none => exact ⟨none, rfl, fun _ h => by cases h⟩
    | some y => exact ⟨some y, rfl, fun _ h => by cases h⟩
  | some x =>
    cases b with
    | none => exact ⟨some x, rfl, fun _ hx => by injection hx with hx; subst hx; exact ⟨x, rfl, le_rfl⟩⟩
    | some y =>
      dsimp only
      by_cases hge : x ≥ y
      · rw [if_pos hge]
        exact ⟨some x, rfl, fun _ hx => by injection hx with hx; subst hx; exact ⟨x, rfl, le_rfl⟩⟩
      · rw [if_neg hge]
        have hlt : x.val ≤ y.val := by
          have : ¬ (y.val ≤ x.val) := by simpa [GE.ge, UScalar.le_equiv] using hge
          omega
        exact ⟨some y, rfl, fun _ hx => by injection hx with hx; subst hx; exact ⟨y, rfl, hlt⟩⟩

/-! ## Extracting host invariants from `WellFormed inst` -/

private theorem check_linear_variables_loop_mem
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (it : List (Std.U64 × ℚ))
    (hok : instance.check_linear_variables_loop it vars = ok (.Ok ())) :
    ∀ p ∈ it, ∃ dv, (p.1, dv) ∈ vars.entries := by
  induction it with
  | nil => intro p hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨cur_k, cur_v⟩
    unfold instance.check_linear_variables_loop collections.MapIter.next
      collections.OrderedMap.contains_key at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup cur_k vars.entries with
    | none =>
      rw [hlu] at hok
      simp only [Option.isSome_none, Bool.false_eq_true, ↓reduceIte] at hok
      exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | some dv =>
      rw [hlu] at hok
      simp only [Option.isSome_some, ↓reduceIte] at hok
      have hrest := ih hok
      intro p hp
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact ⟨dv, (mapLookup_eq_some_iff vars.sorted cur_k dv).mp hlu⟩
      · exact hrest p hp'

private theorem check_indicators_variables_loop_spec
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (it : List (Std.U64 × indicator.IndicatorConstraint ℚ))
    (hok : instance.check_indicators_variables_loop ratScalar it vars = ok (.Ok ())) :
    ∀ p ∈ it,
      (∃ dv, (p.2.indicator_variable, dv) ∈ vars.entries ∧
        dv.kind = decision_variable.Kind.Binary) ∧
      (∀ t ∈ p.2.function.terms.entries, ∃ dv, (t.1, dv) ∈ vars.entries) := by
  induction it with
  | nil => intro p hp; cases hp
  | cons hd tl ih =>
    rcases hd with ⟨cur_id, cur_ic⟩
    unfold instance.check_indicators_variables_loop collections.MapIter.next
      indicator.IndicatorConstraint.impl.indicator_variable collections.OrderedMap.get at hok
    simp only [indicatorConstraintID_from_raw, variableID_raw_id, bind_ok,
      uncurry_apply_pair] at hok
    cases hlu : mapLookup cur_ic.indicator_variable vars.entries with
    | none =>
      rw [hlu] at hok
      exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | some dv =>
      rw [hlu] at hok
      dsimp only at hok
      unfold decision_variable.DecisionVariable.impl.kind at hok
      rcases kind_ne_binary_spec dv.kind with ⟨b_ne, hb_ne_eq, hb_ne_iff⟩
      rw [bind_ok, hb_ne_eq, bind_ok] at hok
      cases b_ne with
      | true =>
        rw [if_pos rfl] at hok
        exact absurd (ok_eq_ok_iff.mp hok) (by simp)
      | false =>
        have hbin : dv.kind = decision_variable.Kind.Binary :=
          Classical.byContradiction (fun hne => by have := hb_ne_iff.mpr hne; cases this)
        rw [if_neg (by decide)] at hok
        unfold indicator.IndicatorConstraint.impl.function at hok
        rw [bind_ok] at hok
        rcases bind_eq_ok hok with ⟨rlin, hrlin, hok⟩
        cases rlin with
        | Err e =>
          simp only [try_branch_err, bind_ok, from_residual_same] at hok
          exact absurd (ok_eq_ok_iff.mp hok) (by simp)
        | Ok _ =>
          simp only [try_branch_ok, bind_ok] at hok
          have hrest := ih hok
          unfold instance.check_linear_variables linear.Linear.impl.terms
            collections.OrderedMap.iter at hrlin
          simp only [bind_ok] at hrlin
          have hterms := check_linear_variables_loop_mem vars cur_ic.function.terms.entries hrlin
          intro p hp
          rcases List.mem_cons.mp hp with rfl | hp'
          · exact ⟨⟨dv, (mapLookup_eq_some_iff vars.sorted cur_ic.indicator_variable dv).mp hlu,
              hbin⟩, hterms⟩
          · exact hrest p hp'

/-- Host invariants extracted from `WellFormed inst`:
1. Every indicator's trigger variable is a `Binary` decision variable in `inst.decision_variables`,
   and every variable in every indicator body exists in `inst.decision_variables`.
2. Whenever `inst.next_constraint_id = some next`, every existing regular constraint ID is `< next`.
3. Whenever `inst.next_constraint_id = some next`, every existing one-hot constraint ID is `< next`. -/
theorem wellFormed_host_invariants {inst : instance.Instance ℚ} (hwf : WellFormed inst) :
    (∀ p ∈ inst.indicator_constraints.entries,
      (∃ dv, (p.2.indicator_variable, dv) ∈ inst.decision_variables.entries ∧
        dv.kind = decision_variable.Kind.Binary) ∧
      (∀ t ∈ p.2.function.terms.entries,
        ∃ dv, (t.1, dv) ∈ inst.decision_variables.entries)) ∧
    (∀ next, inst.next_constraint_id = some next →
      ∀ p ∈ inst.constraints.entries, p.1.val < next.val) ∧
    (∀ next, inst.next_constraint_id = some next →
      ∀ p ∈ inst.one_hot_constraints.entries, p.1.val < next.val) ∧
    (∀ next, inst.next_constraint_id = some next →
      ∀ p ∈ inst.sos1_constraints.entries, p.1.val < next.val) := by
  rcases hwf with ⟨_, _, _, _, _, _, ⟨reserved, hhost⟩, _⟩
  unfold instance.Instance.from_full_parts at hhost
  rcases bind_eq_ok hhost with ⟨r0, _, hhost⟩
  cases r0 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r1, _, hhost⟩
  cases r1 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r2, _, hhost⟩
  cases r2 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r3, _, hhost⟩
  cases r3 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r4, hr4, hhost⟩
  cases r4 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r5, _, hhost⟩
  cases r5 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r6, _, hhost⟩
  cases r6 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r7, _, hhost⟩
  cases r7 with
  | Err e => exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  rcases bind_eq_ok hhost with ⟨r8, _, hhost⟩
  cases r8 with
  | Err e => exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  rcases bind_eq_ok hhost with ⟨r9, _, hhost⟩
  cases r9 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r10, _, hhost⟩
  cases r10 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  rcases bind_eq_ok hhost with ⟨r11, _, hhost⟩
  cases r11 with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hhost
    exact absurd (ok_eq_ok_iff.mp hhost) (by simp)
  | Ok _ => ?_
  simp only [try_branch_ok, bind_ok] at hhost
  have hind_inv :
      ∀ p ∈ inst.indicator_constraints.entries,
        (∃ dv, (p.2.indicator_variable, dv) ∈ inst.decision_variables.entries ∧
          dv.kind = decision_variable.Kind.Binary) ∧
        (∀ t ∈ p.2.function.terms.entries,
          ∃ dv, (t.1, dv) ∈ inst.decision_variables.entries) := by
    unfold instance.check_indicators_variables collections.OrderedMap.iter at hr4
    rw [bind_ok] at hr4
    exact check_indicators_variables_loop_spec inst.decision_variables
      inst.indicator_constraints.entries hr4
  rcases orderedMap_last_key_spec id.ConstraintID.Insts.Ommx_coreIdIdKey
      constraintID_from_raw inst.constraints with ⟨olast_c, hlast_c_eq, hlast_c_none, hlast_c_some⟩
  rcases bind_eq_ok hhost with ⟨o_c, ho_c, hhost⟩
  have ho_c_eq : o_c = olast_c := ok_eq_ok_iff.mp (ho_c.symm.trans hlast_c_eq)
  subst o_c
  rcases bind_eq_ok hhost with ⟨max_regular, hmr, hhost⟩
  have hmr_eq : max_regular = olast_c := by
    cases olast_c with
    | none => exact (ok_eq_ok_iff.mp hmr).symm
    | some k => simp only [constraintID_raw_id, bind_ok] at hmr; exact (ok_eq_ok_iff.mp hmr).symm
  subst max_regular
  rcases bind_eq_ok hhost with ⟨o1, _, hhost⟩
  rcases bind_eq_ok hhost with ⟨max_ind, _, hhost⟩
  rcases orderedMap_last_key_spec id.OneHotConstraintID.Insts.Ommx_coreIdIdKey
      oneHotConstraintID_from_raw inst.one_hot_constraints with
    ⟨olast_oh, hlast_oh_eq, hlast_oh_none, hlast_oh_some⟩
  rcases bind_eq_ok hhost with ⟨o_oh, ho_oh, hhost⟩
  have ho_oh_eq : o_oh = olast_oh := ok_eq_ok_iff.mp (ho_oh.symm.trans hlast_oh_eq)
  subst o_oh
  rcases bind_eq_ok hhost with ⟨max_oh, hmoh, hhost⟩
  have hmoh_eq : max_oh = olast_oh := by
    cases olast_oh with
    | none => exact (ok_eq_ok_iff.mp hmoh).symm
    | some k => simp only [oneHotConstraintID_raw_id, bind_ok] at hmoh; exact (ok_eq_ok_iff.mp hmoh).symm
  subst max_oh
  rcases orderedMap_last_key_spec id.Sos1ConstraintID.Insts.Ommx_coreIdIdKey
      sos1ConstraintID_from_raw inst.sos1_constraints with
    ⟨olast_sos, hlast_sos_eq, hlast_sos_none, hlast_sos_some⟩
  rcases bind_eq_ok hhost with ⟨o_sos, ho_sos, hhost⟩
  have ho_sos_eq : o_sos = olast_sos := ok_eq_ok_iff.mp (ho_sos.symm.trans hlast_sos_eq)
  subst o_sos
  rcases bind_eq_ok hhost with ⟨max_sos, hmsos, hhost⟩
  have hmsos_eq : max_sos = olast_sos := by
    cases olast_sos with
    | none => exact (ok_eq_ok_iff.mp hmsos).symm
    | some k => simp only [sos1ConstraintID_raw_id, bind_ok] at hmsos; exact (ok_eq_ok_iff.mp hmsos).symm
  subst max_sos
  rcases max_opt_u64_ge_left olast_c max_ind with ⟨o3, ho3_eq, ho3_geL⟩
  rw [ho3_eq, bind_ok] at hhost
  rcases max_opt_u64_ge_left o3 olast_oh with ⟨o4, ho4_eq, ho4_geL⟩
  rcases max_opt_u64_ge_right o3 olast_oh with ⟨o4', ho4'_eq, ho4_geR⟩
  have ho4_same : o4' = o4 := ok_eq_ok_iff.mp (ho4'_eq.symm.trans ho4_eq)
  subst o4'
  rw [ho4_eq, bind_ok] at hhost
  rcases max_opt_u64_ge_left o4 olast_sos with ⟨o5, ho5_eq, ho5_geL⟩
  rcases max_opt_u64_ge_right o4 olast_sos with ⟨o5', ho5'_eq, ho5_geR⟩
  have ho5_same : o5' = o5 := ok_eq_ok_iff.mp (ho5'_eq.symm.trans ho5_eq)
  subst o5'
  rw [ho5_eq, bind_ok] at hhost
  rcases max_opt_u64_ge_left o5 reserved with ⟨max_used, hmu_eq, hmu_geL⟩
  rw [hmu_eq, bind_ok] at hhost
  refine ⟨hind_inv, ?_, ?_, ?_⟩
  · intro next hnext p hp
    cases olast_c with
    | none => rw [hlast_c_none rfl] at hp; cases hp
    | some k =>
      rcases ho3_geL k rfl with ⟨m1, hm1, hkm1⟩
      rcases ho4_geL m1 hm1 with ⟨m2, hm2, hm1m2⟩
      rcases ho5_geL m2 hm2 with ⟨m25, hm25, hm2m25⟩
      rcases hmu_geL m25 hm25 with ⟨m3, rfl, hm25m3⟩
      simp only [lift, bind_ok] at hhost
      have hinst_eq := ok_eq_ok_iff.mp hhost
      injection hinst_eq with hinst_eq
      have hnext_eq : U64.checked_add m3 1#u64 = some next := by
        have := congrArg instance.Instance.next_constraint_id hinst_eq
        dsimp only at this
        rw [this, hnext]
      have hval := u64_checked_add_one_some hnext_eq
      have hp_le := hlast_c_some k rfl p hp
      omega
  · intro next hnext p hp
    cases olast_oh with
    | none => rw [hlast_oh_none rfl] at hp; cases hp
    | some k =>
      rcases ho4_geR k rfl with ⟨m2, hm2, hkm2⟩
      rcases ho5_geL m2 hm2 with ⟨m25, hm25, hm2m25⟩
      rcases hmu_geL m25 hm25 with ⟨m3, rfl, hm25m3⟩
      simp only [lift, bind_ok] at hhost
      have hinst_eq := ok_eq_ok_iff.mp hhost
      injection hinst_eq with hinst_eq
      have hnext_eq : U64.checked_add m3 1#u64 = some next := by
        have := congrArg instance.Instance.next_constraint_id hinst_eq
        dsimp only at this
        rw [this, hnext]
      have hval := u64_checked_add_one_some hnext_eq
      have hp_le := hlast_oh_some k rfl p hp
      omega
  · intro next hnext p hp
    cases olast_sos with
    | none => rw [hlast_sos_none rfl] at hp; cases hp
    | some k =>
      rcases ho5_geR k rfl with ⟨m25, hm25, hkm25⟩
      rcases hmu_geL m25 hm25 with ⟨m3, rfl, hm25m3⟩
      simp only [lift, bind_ok] at hhost
      have hinst_eq := ok_eq_ok_iff.mp hhost
      injection hinst_eq with hinst_eq
      have hnext_eq : U64.checked_add m3 1#u64 = some next := by
        have := congrArg instance.Instance.next_constraint_id hinst_eq
        dsimp only at this
        rw [this, hnext]
      have hval := u64_checked_add_one_some hnext_eq
      have hp_le := hlast_sos_some k rfl p hp
      omega

/-! ## Pointwise Big-M Equivalence (Bridged to `OMMXProof.Instance.IndicatorBigM`) -/

private theorem bigM_upper_one_iff {fx y u : ℚ}
    (hy : y = 0 ∨ y = 1) (hu : fx ≤ u) :
    (if 0 < u then fx + u * y - u ≤ 0 else True) ↔ (y = 1 → fx ≤ 0) := by
  have hbin : (fun _ : Fin 1 => y) ⟨0, by decide⟩ ∈ OMMXProof.Domain.binary := hy
  have h := OMMXProof.Instance.IndicatorBigM.upperSide_iff_indicator
    (n := 1) (body := fun _ => fx) (trigger := ⟨0, by decide⟩)
    (upper := u) (state := fun _ => y) hbin hu
  simpa [OMMXProof.Instance.IndicatorBigM.UpperSide,
    OMMXProof.IndicatorPredicate, OMMXProof.IndicatorPolarity.Active,
    OMMXProof.IndicatorPolarity.activeValue] using h

private theorem bigM_eq_one_iff {fx y l u : ℚ}
    (hy : y = 0 ∨ y = 1) (hl : l ≤ fx) (hu : fx ≤ u) :
    ((if 0 < u then fx + u * y - u ≤ 0 else True) ∧
     (if l < 0 then -fx - l * y + l ≤ 0 else True)) ↔ (y = 1 → fx = 0) := by
  have hbin : (fun _ : Fin 1 => y) ⟨0, by decide⟩ ∈ OMMXProof.Domain.binary := hy
  have h := OMMXProof.Instance.IndicatorBigM.equalitySides_iff_indicator
    (n := 1) (body := fun _ => fx) (trigger := ⟨0, by decide⟩)
    (lower := l) (upper := u) (state := fun _ => y) hbin hl hu
  simpa [OMMXProof.Instance.IndicatorBigM.UpperSide,
    OMMXProof.Instance.IndicatorBigM.LowerSide,
    OMMXProof.IndicatorPredicate, OMMXProof.IndicatorPolarity.Active,
    OMMXProof.IndicatorPolarity.activeValue] using h

private theorem bigM_upper_zero_iff {fx y u : ℚ}
    (hy : y = 0 ∨ y = 1) (hu : fx ≤ u) :
    (if 0 < u then fx - u * y ≤ 0 else True) ↔ (y = 0 → fx ≤ 0) := by
  rcases hy with rfl | rfl <;> by_cases h : 0 < u <;> simp [h] <;> linarith

private theorem bigM_lower_zero_iff {fx y l : ℚ}
    (hy : y = 0 ∨ y = 1) (hl : l ≤ fx) :
    (if l < 0 then -fx + l * y ≤ 0 else True) ↔ (y = 0 → 0 ≤ fx) := by
  rcases hy with rfl | rfl <;> by_cases h : l < 0 <;> simp [h] <;> linarith

private theorem bigM_eq_zero_iff {fx y l u : ℚ}
    (hy : y = 0 ∨ y = 1) (hl : l ≤ fx) (hu : fx ≤ u) :
    ((if 0 < u then fx - u * y ≤ 0 else True) ∧
     (if l < 0 then -fx + l * y ≤ 0 else True)) ↔ (y = 0 → fx = 0) := by
  rw [bigM_upper_zero_iff hy hu, bigM_lower_zero_iff hy hl]
  constructor
  · rintro ⟨h1, h2⟩ h0; exact le_antisymm (h1 h0) (h2 h0)
  · intro heq; exact ⟨fun h0 => le_of_eq (heq h0), fun h0 => le_of_eq (heq h0).symm⟩

/-! ## Big-M row evaluation helpers -/

private theorem upper_zero_row_eval {f yt out : linear.Linear ℚ}
    (ind_var : id.VariableID) (u : ℚ)
    (hyt : linear.Linear.single_term ratScalar ind_var (-u) = ok yt)
    (hadd : linear.Linear.add_ref ratScalar f yt = ok (.Ok out)) (x : Assignment) :
    evalLinear out x = evalLinear f x - u * x ind_var := by
  have hyt_e := linear_single_term_spec ind_var (-u) hyt
  have hadd_e := linear_add_ref_spec f yt hadd
  rw [hadd_e x, hyt_e x]
  ring

private theorem upper_one_row_eval {f yt f1 c5 out : linear.Linear ℚ}
    (ind_var : id.VariableID) (u : ℚ)
    (hyt : linear.Linear.single_term ratScalar ind_var u = ok yt)
    (hadd1 : linear.Linear.add_ref ratScalar f yt = ok (.Ok f1))
    (hc5 : linear.Linear.impl.constant ratScalar (-u) = ok (.Ok c5))
    (hadd2 : linear.Linear.add_ref ratScalar f1 c5 = ok (.Ok out)) (x : Assignment) :
    evalLinear out x = evalLinear f x + u * x ind_var - u := by
  have hyt_e := linear_single_term_spec ind_var u hyt
  have hf1_e := linear_add_ref_spec f yt hadd1
  rcases linear_constant_spec (-u) with ⟨c5', hc5', hc5'_e⟩
  rw [hc5'] at hc5
  have heq : c5' = c5 := by
    have := ok_eq_ok_iff.mp hc5; injection this
  subst heq
  have hadd2_e := linear_add_ref_spec f1 c5' hadd2
  rw [hadd2_e x, hf1_e x, hyt_e x, hc5'_e x]
  ring

private theorem lower_zero_row_eval {f nf yt out : linear.Linear ℚ}
    (ind_var : id.VariableID) (l1 : ℚ)
    (hnf : linear.Linear.neg_ref ratScalar f = ok nf)
    (hyt : linear.Linear.single_term ratScalar ind_var l1 = ok yt)
    (hadd : linear.Linear.add_ref ratScalar nf yt = ok (.Ok out)) (x : Assignment) :
    evalLinear out x = -evalLinear f x + l1 * x ind_var := by
  have hnf_e := linear_neg_ref_spec f hnf
  have hyt_e := linear_single_term_spec ind_var l1 hyt
  have hadd_e := linear_add_ref_spec nf yt hadd
  rw [hadd_e x, hnf_e x, hyt_e x]

private theorem lower_one_row_eval {f nf yt f1 c3 out : linear.Linear ℚ}
    (ind_var : id.VariableID) (l1 : ℚ)
    (hnf : linear.Linear.neg_ref ratScalar f = ok nf)
    (hyt : linear.Linear.single_term ratScalar ind_var (-l1) = ok yt)
    (hadd1 : linear.Linear.add_ref ratScalar nf yt = ok (.Ok f1))
    (hc3 : linear.Linear.impl.constant ratScalar l1 = ok (.Ok c3))
    (hadd2 : linear.Linear.add_ref ratScalar f1 c3 = ok (.Ok out)) (x : Assignment) :
    evalLinear out x = -evalLinear f x - l1 * x ind_var + l1 := by
  have hnf_e := linear_neg_ref_spec f hnf
  have hyt_e := linear_single_term_spec ind_var (-l1) hyt
  have hf1_e := linear_add_ref_spec nf yt hadd1
  rcases linear_constant_spec l1 with ⟨c3', hc3', hc3'_e⟩
  rw [hc3'] at hc3
  have heq : c3' = c3 := by
    have := ok_eq_ok_iff.mp hc3; injection this
  subst heq
  have hadd2_e := linear_add_ref_spec f1 c3' hadd2
  rw [hadd2_e x, hf1_e x, hnf_e x, hyt_e x, hc3'_e x]
  ring

/-! ## `plan_indicator_conversion` specification -/

private theorem plan_indicator_conversion_mem {inst : instance.Instance ℚ}
    {indicator_id : id.IndicatorConstraintID}
    {generated : alloc.vec.Vec (constraint.Constraint ℚ)}
    (hplan : instance.Instance.plan_indicator_conversion ratScalar inst indicator_id =
      ok (.Ok generated)) :
    ∃ ic, (indicator_id, ic) ∈ inst.indicator_constraints.entries := by
  unfold instance.Instance.plan_indicator_conversion collections.OrderedMap.get at hplan
  simp only [indicatorConstraintID_raw_id, bind_ok] at hplan
  cases hlu : mapLookup indicator_id inst.indicator_constraints.entries with
  | none =>
    rw [hlu] at hplan
    exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
  | some ic =>
    exact ⟨ic, (mapLookup_eq_some_iff inst.indicator_constraints.sorted indicator_id ic).mp hlu⟩

private theorem check_indicator_body_kinds_loop_ok_spec
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (it : List (Std.U64 × ℚ))
    (hok : instance.check_indicator_body_kinds_loop ratScalar it vars = ok (.Ok ())) :
    ∀ t ∈ it, ∀ dv, (t.1, dv) ∈ vars.entries → SupportedKind dv.kind := by
  induction it with
  | nil => intro _ h; cases h
  | cons hd tl ih =>
    rcases hd with ⟨vid, coeff⟩
    unfold instance.check_indicator_body_kinds_loop collections.MapIter.next
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup vid vars.entries with
    | none =>
      rw [hlu] at hok
      exact absurd (ok_eq_ok_iff.mp hok) (by simp)
    | some dv0 =>
      rw [hlu] at hok
      unfold decision_variable.DecisionVariable.impl.kind at hok
      simp only [bind_ok] at hok
      have hsupp0 : SupportedKind dv0.kind := by
        cases hk : dv0.kind <;> rw [hk] at hok <;>
          simp [SupportedKind, decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
            decision_variable.Kind.read_discriminant] at hok ⊢
      have hnext : instance.check_indicator_body_kinds_loop ratScalar tl vars = ok (.Ok ()) := by
        cases hk : dv0.kind <;> rw [hk] at hok <;>
          simp [decision_variable.Kind.Insts.CoreCmpPartialEqKind.eq,
            decision_variable.Kind.read_discriminant] at hok ⊢
        all_goals exact hok
      have hrest := ih hnext
      intro t ht dv hdv
      rcases List.mem_cons.mp ht with rfl | ht'
      · have : dv = dv0 := by
          have h1 := (mapLookup_eq_some_iff vars.sorted vid dv).mpr hdv
          rw [hlu] at h1; exact Option.some.inj h1.symm
        subst this; exact hsupp0
      · exact hrest t ht' dv hdv

private theorem plan_indicator_conversion_spec {inst : instance.Instance ℚ}
    (hwf : WellFormed inst) {indicator_id : id.IndicatorConstraintID}
    {generated : alloc.vec.Vec (constraint.Constraint ℚ)}
    (hplan : instance.Instance.plan_indicator_conversion ratScalar inst indicator_id =
      ok (.Ok generated)) :
    ∃ ic, (indicator_id, ic) ∈ inst.indicator_constraints.entries ∧
      (∀ t ∈ ic.function.terms.entries, ∀ dv,
        (t.1, dv) ∈ inst.decision_variables.entries → SupportedKind dv.kind) ∧
      ∀ x : Assignment,
        (∀ t ∈ ic.function.terms.entries, ∀ dv,
          (t.1, dv) ∈ inst.decision_variables.entries → BoundHolds dv.bound (x t.1)) →
        (x ic.indicator_variable = 0 ∨ x ic.indicator_variable = 1) →
        ((∀ c ∈ generated.val, ConstraintHolds c x) ↔ IndicatorHolds ic x) := by
  have hbounds := hwf.2.1
  unfold instance.Instance.plan_indicator_conversion collections.OrderedMap.get at hplan
  simp only [indicatorConstraintID_raw_id, bind_ok] at hplan
  cases hlu : mapLookup indicator_id inst.indicator_constraints.entries with
  | none =>
    rw [hlu] at hplan
    exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
  | some ic =>
    rw [hlu] at hplan
    have hic_mem : (indicator_id, ic) ∈ inst.indicator_constraints.entries :=
      (mapLookup_eq_some_iff inst.indicator_constraints.sorted indicator_id ic).mp hlu
    unfold indicator.IndicatorConstraint.impl.function linear.Linear.impl.terms at hplan
    simp only [bind_ok] at hplan
    rcases bind_eq_ok hplan with ⟨rchk, hrchk, hplan⟩
    cases rchk with
    | Err e =>
      simp only [try_branch_err, bind_ok, from_residual_same] at hplan
      exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
    | Ok _ => ?_
    simp only [try_branch_ok, bind_ok] at hplan
    unfold instance.check_indicator_body_kinds collections.OrderedMap.iter at hrchk
    simp only [bind_ok] at hrchk
    have hbody_supp := check_indicator_body_kinds_loop_ok_spec inst.decision_variables
      ic.function.terms.entries hrchk
    refine ⟨ic, hic_mem, hbody_supp, ?_⟩
    rcases linear_evaluate_bound_sound_on_terms ic.function inst.decision_variables hbounds with
      ⟨fbound, hfb_eq, _, hfb_sound⟩
    rw [hfb_eq, bind_ok] at hplan
    simp only [ratScalar_zero, bind_ok] at hplan
    rw [bound_upper_eq, bind_ok] at hplan
    rcases hfb_u : fbound.upper with _ | u
    · rw [hfb_u] at hplan
      exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
    · rw [hfb_u] at hplan
      simp only [ratScalar_lt_ref, bind_ok] at hplan
      by_cases hu_pos : (0 : ℚ) < u
      · rw [if_pos (by simp [hu_pos])] at hplan
        have hu_ne : u ≠ 0 := ne_of_gt hu_pos
        simp only [ratScalar_clone, coeff_try_new_rat, hu_ne, ↓reduceIte, bind_ok] at hplan
        unfold indicator.IndicatorConstraint.impl.equality at hplan
        rw [bind_ok] at hplan
        cases heq_ic : ic.equality with
        | EqualToZero =>
          rw [heq_ic] at hplan
          rw [bound_lower_eq, bind_ok] at hplan
          rcases hfb_l : fbound.lower with _ | l1
          · rw [hfb_l] at hplan
            exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
          · rw [hfb_l] at hplan
            dsimp only at hplan
            by_cases hl_neg : l1 < (0 : ℚ)
            · rw [if_pos (by simp [hl_neg])] at hplan
              have hl_ne : l1 ≠ 0 := ne_of_lt hl_neg
              simp only [hl_ne, ↓reduceIte, bind_ok] at hplan
              unfold indicator.IndicatorConstraint.impl.indicator_variable
                indicator.IndicatorConstraint.impl.trigger_value at hplan
              simp only [bind_ok] at hplan
              cases htrig : ic.trigger_value with
              | Zero =>
                rw [htrig] at hplan
                simp only [coeff_neg_ref_rat, bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
                rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
                cases r4 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_up =>
                  unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                  simp only [bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                  rcases bind_eq_ok hplan with ⟨nf, hnf, hplan⟩
                  rcases bind_eq_ok hplan with ⟨yt2, hyt2, hplan⟩
                  rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
                  cases r5 with
                  | Err e1 =>
                    rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                    exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                  | Ok f_lo =>
                    dsimp only at hplan
                    rcases bind_eq_ok hplan with ⟨g2, hg2, hplan⟩
                    have hgen := ok_eq_ok_iff.mp hplan
                    injection hgen with hgen
                    subst hgen
                    have hg_val : g2.val =
                        [{ equality := .LessThanOrEqualToZero, function := f_up },
                         { equality := .LessThanOrEqualToZero, function := f_lo }] := by
                      rw [vec_push_eq_ok hg2, vec_push_eq_ok hg1]
                      simp [alloc.vec.Vec.with_capacity]
                    intro x hx hy
                    have hfx_b := hfb_sound x hx
                    have hfx_l : l1 ≤ evalLinear ic.function x := by
                      simpa [BoundHolds, hfb_l] using hfx_b.1
                    have hfx_u : evalLinear ic.function x ≤ u := by
                      simpa [BoundHolds, hfb_u] using hfx_b.2
                    have hup_e := upper_zero_row_eval ic.indicator_variable u hyt1 hr4 x
                    have hlo_e := lower_zero_row_eval ic.indicator_variable l1 hnf hyt2 hr5 x
                    have hbm := bigM_eq_zero_iff hy hfx_l hfx_u
                    simp only [hu_pos, hl_neg, ↓reduceIte] at hbm
                    rw [hg_val]
                    simp only [List.mem_cons, List.not_mem_nil, or_false, forall_eq_or_imp,
                      forall_eq, ConstraintHolds, EqualityHolds, hup_e, hlo_e,
                      IndicatorHolds, TriggerActive, htrig, heq_ic]
                    exact hbm
              | One =>
                rw [htrig] at hplan
                have hcl1 : coefficient.Coefficient.Insts.CoreCloneClone.clone
                    ratScalar.corecloneCloneInst u = ok u := coeff_clone_rat u
                rw [hcl1, bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
                rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
                cases r4 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_mid1 =>
                  simp only [coeff_neg_ref_rat, coeff_into_inner_rat, bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
                  cases r5 with
                  | Err e1 =>
                    rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                    exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                  | Ok c5 =>
                    rcases bind_eq_ok hplan with ⟨r6, hr6, hplan⟩
                    cases r6 with
                    | Err e1 =>
                      rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                      exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                    | Ok f_up =>
                      unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                      simp only [bind_ok] at hplan
                      rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                      rcases bind_eq_ok hplan with ⟨nf, hnf, hplan⟩
                      rcases bind_eq_ok hplan with ⟨yt2, hyt2, hplan⟩
                      rcases bind_eq_ok hplan with ⟨r7, hr7, hplan⟩
                      cases r7 with
                      | Err e1 =>
                        rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                        exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                      | Ok f_mid2 =>
                        dsimp only at hplan
                        rcases bind_eq_ok hplan with ⟨r8, hr8, hplan⟩
                        cases r8 with
                        | Err e1 =>
                          rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                          exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                        | Ok c8 =>
                          rcases bind_eq_ok hplan with ⟨r9, hr9, hplan⟩
                          cases r9 with
                          | Err e1 =>
                            rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                            exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                          | Ok f_lo =>
                            dsimp only at hplan
                            rcases bind_eq_ok hplan with ⟨g2, hg2, hplan⟩
                            have hgen := ok_eq_ok_iff.mp hplan
                            injection hgen with hgen
                            subst hgen
                            have hg_val : g2.val =
                                [{ equality := .LessThanOrEqualToZero, function := f_up },
                                 { equality := .LessThanOrEqualToZero, function := f_lo }] := by
                              rw [vec_push_eq_ok hg2, vec_push_eq_ok hg1]
                              simp [alloc.vec.Vec.with_capacity]
                            intro x hx hy
                            have hfx_b := hfb_sound x hx
                            have hfx_l : l1 ≤ evalLinear ic.function x := by
                              simpa [BoundHolds, hfb_l] using hfx_b.1
                            have hfx_u : evalLinear ic.function x ≤ u := by
                              simpa [BoundHolds, hfb_u] using hfx_b.2
                            have hup_e := upper_one_row_eval ic.indicator_variable u
                              hyt1 hr4 hr5 hr6 x
                            have hlo_e := lower_one_row_eval ic.indicator_variable l1
                              hnf hyt2 hr7 hr8 hr9 x
                            have hbm := bigM_eq_one_iff hy hfx_l hfx_u
                            simp only [hu_pos, hl_neg, ↓reduceIte] at hbm
                            rw [hg_val]
                            simp only [List.mem_cons, List.not_mem_nil, or_false, forall_eq_or_imp,
                              forall_eq, ConstraintHolds, EqualityHolds, hup_e, hlo_e,
                              IndicatorHolds, TriggerActive, htrig, heq_ic]
                            exact hbm
            · rw [if_neg (by simp [hl_neg])] at hplan
              unfold indicator.IndicatorConstraint.impl.indicator_variable
                indicator.IndicatorConstraint.impl.trigger_value at hplan
              simp only [bind_ok] at hplan
              cases htrig : ic.trigger_value with
              | Zero =>
                rw [htrig] at hplan
                simp only [coeff_neg_ref_rat, bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
                rcases bind_eq_ok hplan with ⟨r3, hr3, hplan⟩
                cases r3 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_up =>
                  unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                  simp only [bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                  have hgen := ok_eq_ok_iff.mp hplan
                  injection hgen with hgen
                  subst hgen
                  have hg_val : g1.val =
                      [{ equality := .LessThanOrEqualToZero, function := f_up }] := by
                    rw [vec_push_eq_ok hg1]; simp [alloc.vec.Vec.with_capacity]
                  intro x hx hy
                  have hfx_b := hfb_sound x hx
                  have hfx_l : l1 ≤ evalLinear ic.function x := by
                    simpa [BoundHolds, hfb_l] using hfx_b.1
                  have hfx_u : evalLinear ic.function x ≤ u := by
                    simpa [BoundHolds, hfb_u] using hfx_b.2
                  have hup_e := upper_zero_row_eval ic.indicator_variable u hyt1 hr3 x
                  have hbm := bigM_eq_zero_iff hy hfx_l hfx_u
                  simp only [hu_pos, hl_neg, ↓reduceIte, and_true] at hbm
                  rw [hg_val]
                  simp only [List.mem_singleton, forall_eq, ConstraintHolds, EqualityHolds, hup_e,
                    IndicatorHolds, TriggerActive, htrig, heq_ic]
                  exact hbm
              | One =>
                rw [htrig] at hplan
                have hcl1 : coefficient.Coefficient.Insts.CoreCloneClone.clone
                    ratScalar.corecloneCloneInst u = ok u := coeff_clone_rat u
                rw [hcl1, bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
                rcases bind_eq_ok hplan with ⟨r3, hr3, hplan⟩
                cases r3 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_mid =>
                  simp only [coeff_neg_ref_rat, coeff_into_inner_rat, bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
                  cases r4 with
                  | Err e1 =>
                    rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                    exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                  | Ok c4 =>
                    rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
                    cases r5 with
                    | Err e1 =>
                      rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                      exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                    | Ok f_up =>
                      unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                      simp only [bind_ok] at hplan
                      rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                      have hgen := ok_eq_ok_iff.mp hplan
                      injection hgen with hgen
                      subst hgen
                      have hg_val : g1.val =
                          [{ equality := .LessThanOrEqualToZero, function := f_up }] := by
                        rw [vec_push_eq_ok hg1]; simp [alloc.vec.Vec.with_capacity]
                      intro x hx hy
                      have hfx_b := hfb_sound x hx
                      have hfx_l : l1 ≤ evalLinear ic.function x := by
                        simpa [BoundHolds, hfb_l] using hfx_b.1
                      have hfx_u : evalLinear ic.function x ≤ u := by
                        simpa [BoundHolds, hfb_u] using hfx_b.2
                      have hup_e := upper_one_row_eval ic.indicator_variable u
                        hyt1 hr3 hr4 hr5 x
                      have hbm := bigM_eq_one_iff hy hfx_l hfx_u
                      simp only [hu_pos, hl_neg, ↓reduceIte, and_true] at hbm
                      rw [hg_val]
                      simp only [List.mem_singleton, forall_eq, ConstraintHolds, EqualityHolds, hup_e,
                        IndicatorHolds, TriggerActive, htrig, heq_ic]
                      exact hbm
        | LessThanOrEqualToZero =>
          rw [heq_ic] at hplan
          unfold indicator.IndicatorConstraint.impl.indicator_variable
            indicator.IndicatorConstraint.impl.trigger_value at hplan
          simp only [bind_ok] at hplan
          cases htrig : ic.trigger_value with
          | Zero =>
            rw [htrig] at hplan
            simp only [coeff_neg_ref_rat, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
            rcases bind_eq_ok hplan with ⟨r3, hr3, hplan⟩
            cases r3 with
            | Err e1 =>
              rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
              exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
            | Ok f_up =>
              unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
              have hgen := ok_eq_ok_iff.mp hplan
              injection hgen with hgen
              subst hgen
              have hg_val : g1.val =
                  [{ equality := .LessThanOrEqualToZero, function := f_up }] := by
                rw [vec_push_eq_ok hg1]; simp [alloc.vec.Vec.with_capacity]
              intro x hx hy
              have hfx_u : evalLinear ic.function x ≤ u := by
                simpa [BoundHolds, hfb_u] using (hfb_sound x hx).2
              have hup_e := upper_zero_row_eval ic.indicator_variable u hyt1 hr3 x
              have hbm := bigM_upper_zero_iff hy hfx_u
              simp only [hu_pos, ↓reduceIte] at hbm
              rw [hg_val]
              simp only [List.mem_singleton, forall_eq, ConstraintHolds, EqualityHolds, hup_e,
                IndicatorHolds, TriggerActive, htrig, heq_ic]
              exact hbm
          | One =>
            rw [htrig] at hplan
            have hcl1 : coefficient.Coefficient.Insts.CoreCloneClone.clone
                ratScalar.corecloneCloneInst u = ok u := coeff_clone_rat u
            rw [hcl1, bind_ok] at hplan
            rcases bind_eq_ok hplan with ⟨yt1, hyt1, hplan⟩
            rcases bind_eq_ok hplan with ⟨r3, hr3, hplan⟩
            cases r3 with
            | Err e1 =>
              rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
              exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
            | Ok f_mid =>
              simp only [coeff_neg_ref_rat, coeff_into_inner_rat, bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
              cases r4 with
              | Err e1 =>
                rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
              | Ok c4 =>
                rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
                cases r5 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_up =>
                  unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                  simp only [bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                  have hgen := ok_eq_ok_iff.mp hplan
                  injection hgen with hgen
                  subst hgen
                  have hg_val : g1.val =
                      [{ equality := .LessThanOrEqualToZero, function := f_up }] := by
                    rw [vec_push_eq_ok hg1]; simp [alloc.vec.Vec.with_capacity]
                  intro x hx hy
                  have hfx_u : evalLinear ic.function x ≤ u := by
                    simpa [BoundHolds, hfb_u] using (hfb_sound x hx).2
                  have hup_e := upper_one_row_eval ic.indicator_variable u
                    hyt1 hr3 hr4 hr5 x
                  have hbm := bigM_upper_one_iff hy hfx_u
                  simp only [hu_pos, ↓reduceIte] at hbm
                  rw [hg_val]
                  simp only [List.mem_singleton, forall_eq, ConstraintHolds, EqualityHolds, hup_e,
                    IndicatorHolds, TriggerActive, htrig, heq_ic]
                  exact hbm
      · rw [if_neg (by simp [hu_pos])] at hplan
        unfold indicator.IndicatorConstraint.impl.equality at hplan
        rw [bind_ok] at hplan
        cases heq_ic : ic.equality with
        | EqualToZero =>
          rw [heq_ic] at hplan
          rw [bound_lower_eq, bind_ok] at hplan
          rcases hfb_l : fbound.lower with _ | l1
          · rw [hfb_l] at hplan
            exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
          · rw [hfb_l] at hplan
            dsimp only at hplan
            by_cases hl_neg : l1 < (0 : ℚ)
            · rw [if_pos (by simp [hl_neg])] at hplan
              have hl_ne : l1 ≠ 0 := ne_of_lt hl_neg
              simp only [ratScalar_clone, coeff_try_new_rat, hl_ne, ↓reduceIte, bind_ok] at hplan
              unfold indicator.IndicatorConstraint.impl.indicator_variable
                indicator.IndicatorConstraint.impl.trigger_value at hplan
              simp only [bind_ok] at hplan
              rcases bind_eq_ok hplan with ⟨nf, hnf, hplan⟩
              cases htrig : ic.trigger_value with
              | Zero =>
                rw [htrig] at hplan
                rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
                rcases bind_eq_ok hplan with ⟨r3, hr3, hplan⟩
                cases r3 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_lo =>
                  unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                  simp only [bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                  have hgen := ok_eq_ok_iff.mp hplan
                  injection hgen with hgen
                  subst hgen
                  have hg_val : g1.val =
                      [{ equality := .LessThanOrEqualToZero, function := f_lo }] := by
                    rw [vec_push_eq_ok hg1]; simp [alloc.vec.Vec.with_capacity]
                  intro x hx hy
                  have hfx_b := hfb_sound x hx
                  have hfx_l : l1 ≤ evalLinear ic.function x := by
                    simpa [BoundHolds, hfb_l] using hfx_b.1
                  have hfx_u : evalLinear ic.function x ≤ u := by
                    simpa [BoundHolds, hfb_u] using hfx_b.2
                  have hlo_e := lower_zero_row_eval ic.indicator_variable l1 hnf hyt hr3 x
                  have hbm := bigM_eq_zero_iff hy hfx_l hfx_u
                  simp only [hu_pos, hl_neg, ↓reduceIte, true_and] at hbm
                  rw [hg_val]
                  simp only [List.mem_singleton, forall_eq, ConstraintHolds, EqualityHolds, hlo_e,
                    IndicatorHolds, TriggerActive, htrig, heq_ic]
                  exact hbm
              | One =>
                rw [htrig] at hplan
                simp only [coeff_neg_ref_rat, bind_ok] at hplan
                rcases bind_eq_ok hplan with ⟨yt, hyt, hplan⟩
                rcases bind_eq_ok hplan with ⟨r3, hr3, hplan⟩
                cases r3 with
                | Err e1 =>
                  rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                  exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                | Ok f_mid =>
                  simp only [coeff_into_inner_rat, bind_ok] at hplan
                  rcases bind_eq_ok hplan with ⟨r4, hr4, hplan⟩
                  cases r4 with
                  | Err e1 =>
                    rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                    exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                  | Ok c3 =>
                    rcases bind_eq_ok hplan with ⟨r5, hr5, hplan⟩
                    cases r5 with
                    | Err e1 =>
                      rcases bind_eq_ok hplan with ⟨ice, _, hplan⟩
                      exact absurd (ok_eq_ok_iff.mp hplan) (by simp)
                    | Ok f_lo =>
                      unfold constraint.Constraint.less_than_or_equal_to_zero at hplan
                      simp only [bind_ok] at hplan
                      rcases bind_eq_ok hplan with ⟨g1, hg1, hplan⟩
                      have hgen := ok_eq_ok_iff.mp hplan
                      injection hgen with hgen
                      subst hgen
                      have hg_val : g1.val =
                          [{ equality := .LessThanOrEqualToZero, function := f_lo }] := by
                        rw [vec_push_eq_ok hg1]; simp [alloc.vec.Vec.with_capacity]
                      intro x hx hy
                      have hfx_b := hfb_sound x hx
                      have hfx_l : l1 ≤ evalLinear ic.function x := by
                        simpa [BoundHolds, hfb_l] using hfx_b.1
                      have hfx_u : evalLinear ic.function x ≤ u := by
                        simpa [BoundHolds, hfb_u] using hfx_b.2
                      have hlo_e := lower_one_row_eval ic.indicator_variable l1
                        hnf hyt hr3 hr4 hr5 x
                      have hbm := bigM_eq_one_iff hy hfx_l hfx_u
                      simp only [hu_pos, hl_neg, ↓reduceIte, true_and] at hbm
                      rw [hg_val]
                      simp only [List.mem_singleton, forall_eq, ConstraintHolds, EqualityHolds, hlo_e,
                        IndicatorHolds, TriggerActive, htrig, heq_ic]
                      exact hbm
            · rw [if_neg (by simp [hl_neg])] at hplan
              unfold indicator.IndicatorConstraint.impl.indicator_variable
                indicator.IndicatorConstraint.impl.trigger_value at hplan
              simp only [bind_ok] at hplan
              have hgen := ok_eq_ok_iff.mp hplan
              injection hgen with hgen
              subst hgen
              intro x hx hy
              have hfx_b := hfb_sound x hx
              have hfx_l : l1 ≤ evalLinear ic.function x := by
                simpa [BoundHolds, hfb_l] using hfx_b.1
              have hfx_u : evalLinear ic.function x ≤ u := by
                simpa [BoundHolds, hfb_u] using hfx_b.2
              cases htrig : ic.trigger_value with
              | Zero =>
                have hbm := bigM_eq_zero_iff hy hfx_l hfx_u
                simp only [hu_pos, hl_neg, ↓reduceIte, and_self] at hbm
                simpa [alloc.vec.Vec.with_capacity, IndicatorHolds, TriggerActive,
                  EqualityHolds, htrig, heq_ic] using hbm
              | One =>
                have hbm := bigM_eq_one_iff hy hfx_l hfx_u
                simp only [hu_pos, hl_neg, ↓reduceIte, and_self] at hbm
                simpa [alloc.vec.Vec.with_capacity, IndicatorHolds, TriggerActive,
                  EqualityHolds, htrig, heq_ic] using hbm
        | LessThanOrEqualToZero =>
          rw [heq_ic] at hplan
          unfold indicator.IndicatorConstraint.impl.indicator_variable
            indicator.IndicatorConstraint.impl.trigger_value at hplan
          simp only [bind_ok] at hplan
          have hgen := ok_eq_ok_iff.mp hplan
          injection hgen with hgen
          subst hgen
          intro x hx hy
          have hfx_u : evalLinear ic.function x ≤ u := by
            simpa [BoundHolds, hfb_u] using (hfb_sound x hx).2
          cases htrig : ic.trigger_value with
          | Zero =>
            have hbm := bigM_upper_zero_iff hy hfx_u
            simp only [hu_pos, ↓reduceIte] at hbm
            simpa [alloc.vec.Vec.with_capacity, IndicatorHolds, TriggerActive,
              EqualityHolds, htrig, heq_ic] using hbm
          | One =>
            have hbm := bigM_upper_one_iff hy hfx_u
            simp only [hu_pos, ↓reduceIte] at hbm
            simpa [alloc.vec.Vec.with_capacity, IndicatorHolds, TriggerActive,
              EqualityHolds, htrig, heq_ic] using hbm

/-! ## `apply_indicator_plan` specification -/

private theorem apply_indicator_plan_loop_spec
    (self : instance.Instance ℚ)
    (hnext_gt : ∀ next, self.next_constraint_id = some next →
      ∀ p ∈ self.constraints.entries, p.1.val < next.val)
    (indicator_id : id.IndicatorConstraintID)
    (ic : indicator.IndicatorConstraint ℚ)
    (hic_mem : (indicator_id, ic) ∈ self.indicator_constraints.entries)
    (generated : alloc.vec.Vec (constraint.Constraint ℚ))
    (new_ids : alloc.vec.Vec id.ConstraintID)
    (i : Usize) (_ : i.val ≤ generated.val.length)
    {next_out : Option Std.U64}
    (hadv : instance.advance_next_id_loop self.next_constraint_id (alloc.vec.Vec.len generated) i =
      ok (.Ok next_out))
    {res : core.result.Result (indicator.IndicatorConstraint ℚ × alloc.vec.Vec id.ConstraintID)
      instance.IndicatorConversionError}
    {s : constraint.Sense} {obj : linear.Linear ℚ}
    {dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)}
    {fvs : collections.OrderedMap id.VariableID ℚ}
    {deps' : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    {cons' : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {inds' : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ)}
    {ohs' : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {sos1' : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint}
    {nxt' : Option Std.U64}
    (hok : instance.Instance.apply_indicator_plan_loop ratScalar self indicator_id generated
      new_ids i = ok (res, s, obj, dvs, fvs, deps', cons', inds', ohs', sos1', nxt')) :
    (∃ final_ids, res = .Ok (ic, final_ids)) ∧
      s = self.sense ∧
      obj = self.objective ∧
      dvs = self.decision_variables ∧
      fvs = self.fixed_values ∧
      deps' = self.dependencies ∧
      ohs' = self.one_hot_constraints ∧
      sos1' = self.sos1_constraints ∧
      (∀ x : Assignment,
        (∀ p ∈ cons'.entries, ConstraintHolds p.2 x) ↔
          (∀ p ∈ self.constraints.entries, ConstraintHolds p.2 x) ∧
          (∀ c ∈ generated.val.drop i.val, ConstraintHolds c x)) ∧
      (∀ p, p ∈ inds'.entries ↔
        p ∈ self.indicator_constraints.entries ∧ p.1 ≠ indicator_id) := by
  unfold instance.Instance.apply_indicator_plan_loop at hok
  unfold instance.advance_next_id_loop at hadv
  by_cases hlt : i.val < generated.val.length
  · have hlt_u : i < alloc.vec.Vec.len generated := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_pos hlt_u] at hok hadv
    cases hnxt : self.next_constraint_id with
    | none =>
      rw [hnxt] at hadv
      exact absurd (ok_eq_ok_iff.mp hadv) (by simp)
    | some v =>
      rw [hnxt] at hok hadv
      simp only [lift, bind_ok] at hok hadv
      rcases usize_add_one_eq_ok i hlt generated.property with ⟨i1, hi1_eq, hi1_val⟩
      rw [hi1_eq, bind_ok] at hadv
      unfold id.ConstraintID.new at hok
      rw [bind_ok, vec_index_eq_ok generated i hlt, bind_ok] at hok
      have hcl : constraint.Constraint.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst
          (generated.val[i.val]'hlt) = ok (generated.val[i.val]'hlt) :=
        constraint_clone_eq_ok _
      rw [hcl, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      set om : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ) :=
        ⟨(mapInsertList v (generated.val[i.val]'hlt) self.constraints.entries).2, _⟩
      rcases bind_eq_ok hok with ⟨new_ids1, _, hok⟩
      rw [hi1_eq, bind_ok] at hok
      have hom_mem : ∀ p, p ∈ om.entries ↔
          p = (v, generated.val[i.val]'hlt) ∨ p ∈ self.constraints.entries := by
        intro p
        rw [mapInsertList_mem_iff self.constraints.sorted v (generated.val[i.val]'hlt) p]
        constructor
        · rintro (rfl | ⟨hp, _⟩)
          · exact Or.inl rfl
          · exact Or.inr hp
        · rintro (rfl | hp)
          · exact Or.inl rfl
          · refine Or.inr ⟨hp, ?_⟩
            intro hpeq
            have := hnext_gt v hnxt p hp
            rw [hpeq] at this
            exact Nat.lt_irrefl _ this
      have hnext_gt1 : ∀ next, U64.checked_add v 1#u64 = some next →
          ∀ p ∈ om.entries, p.1.val < next.val := by
        intro next hchk p hp
        have hval := u64_checked_add_one_some hchk
        rcases (hom_mem p).mp hp with rfl | hp_old
        · dsimp only; omega
        · have := hnext_gt v hnxt p hp_old; omega
      have hrec := apply_indicator_plan_loop_spec
        { self with constraints := om, next_constraint_id := U64.checked_add v 1#u64 }
        hnext_gt1 indicator_id ic hic_mem generated new_ids1 i1 (by omega) hadv hok
      rcases hrec with ⟨hres, hs, hobj, hdvs, hfvs, hdeps, hohs, hsos1, hcons_iff, hinds_iff⟩
      refine ⟨hres, hs, hobj, hdvs, hfvs, hdeps, hohs, hsos1, fun x => ?_, hinds_iff⟩
      rw [hcons_iff x, hi1_val, List.drop_eq_getElem_cons hlt]
      constructor
      · rintro ⟨h1, h2⟩
        refine ⟨fun p hp => h1 p ((hom_mem p).mpr (Or.inr hp)), fun c hc => ?_⟩
        rw [List.mem_cons] at hc
        rcases hc with rfl | hc'
        · exact h1 (v, generated.val[i.val]'hlt) ((hom_mem _).mpr (Or.inl rfl))
        · exact h2 c hc'
      · rintro ⟨h1, h2⟩
        refine ⟨fun p hp => ?_, fun c hc => h2 c (List.mem_cons_of_mem _ hc)⟩
        rcases (hom_mem p).mp hp with rfl | hp_old
        · exact h2 (generated.val[i.val]'hlt) List.mem_cons_self
        · exact h1 p hp_old
  · have hnotlt_u : ¬ (i < alloc.vec.Vec.len generated) := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    have hieq : i.val = generated.val.length := by omega
    rw [if_neg hnotlt_u] at hok
    unfold collections.OrderedMap.remove at hok
    simp only [indicatorConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have hrem_fst : (mapRemoveList indicator_id self.indicator_constraints.entries).1 = some ic :=
      (mapRemoveList_fst_iff self.indicator_constraints.sorted indicator_id ic).mpr hic_mem
    rw [hrem_fst] at hok
    have hpairs := ok_eq_ok_iff.mp hok
    have h1 : res = .Ok (ic, new_ids) := (Prod.mk.inj hpairs).1.symm
    have h2 := (Prod.mk.inj hpairs).2
    have hs : s = self.sense := (Prod.mk.inj h2).1.symm
    have h3 := (Prod.mk.inj h2).2
    have hobj : obj = self.objective := (Prod.mk.inj h3).1.symm
    have h4 := (Prod.mk.inj h3).2
    have hdvs : dvs = self.decision_variables := (Prod.mk.inj h4).1.symm
    have h5 := (Prod.mk.inj h4).2
    have hfvs : fvs = self.fixed_values := (Prod.mk.inj h5).1.symm
    have h6 := (Prod.mk.inj h5).2
    have hdeps : deps' = self.dependencies := (Prod.mk.inj h6).1.symm
    have h7 := (Prod.mk.inj h6).2
    have hcons_eq : cons' = self.constraints := (Prod.mk.inj h7).1.symm
    have h8 := (Prod.mk.inj h7).2
    have hinds_eq : inds' = ⟨(mapRemoveList indicator_id self.indicator_constraints.entries).2, _⟩ :=
      (Prod.mk.inj h8).1.symm
    have h9 := (Prod.mk.inj h8).2
    have hohs : ohs' = self.one_hot_constraints := (Prod.mk.inj h9).1.symm
    have h10 := (Prod.mk.inj h9).2
    have hsos1 : sos1' = self.sos1_constraints := (Prod.mk.inj h10).1.symm
    subst hcons_eq; subst hinds_eq
    refine ⟨⟨new_ids, h1⟩, hs, hobj, hdvs, hfvs, hdeps, hohs, hsos1, fun x => ?_, fun p =>
      mapRemoveList_mem_iff self.indicator_constraints.sorted indicator_id p⟩
    simp [hieq]
termination_by generated.val.length - i.val
decreasing_by omega

/-- Even without `next_constraint_id` ordering, `apply_indicator_plan_loop` never
returns `.Err` once `advance_next_id_loop` succeeded and `indicator_id` is present.
Used for error-atomicity. -/
private theorem apply_indicator_plan_loop_not_err
    (self : instance.Instance ℚ)
    (indicator_id : id.IndicatorConstraintID)
    (ic : indicator.IndicatorConstraint ℚ)
    (hic_mem : (indicator_id, ic) ∈ self.indicator_constraints.entries)
    (generated : alloc.vec.Vec (constraint.Constraint ℚ))
    (new_ids : alloc.vec.Vec id.ConstraintID)
    (i : Usize) (_ : i.val ≤ generated.val.length)
    {next_out : Option Std.U64}
    (hadv : instance.advance_next_id_loop self.next_constraint_id (alloc.vec.Vec.len generated) i =
      ok (.Ok next_out))
    {err : instance.IndicatorConversionError}
    {s : constraint.Sense} {obj : linear.Linear ℚ}
    {dvs : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ)}
    {fvs : collections.OrderedMap id.VariableID ℚ}
    {deps' : collections.OrderedMap id.VariableID sos1.DependencyExpr}
    {cons' : collections.OrderedMap id.ConstraintID (constraint.Constraint ℚ)}
    {inds' : collections.OrderedMap id.IndicatorConstraintID (indicator.IndicatorConstraint ℚ)}
    {ohs' : collections.OrderedMap id.OneHotConstraintID one_hot.OneHotConstraint}
    {sos1' : collections.OrderedMap id.Sos1ConstraintID sos1.Sos1Constraint}
    {nxt' : Option Std.U64}
    (hok : instance.Instance.apply_indicator_plan_loop ratScalar self indicator_id generated
      new_ids i = ok (.Err err, s, obj, dvs, fvs, deps', cons', inds', ohs', sos1', nxt')) :
    False := by
  unfold instance.Instance.apply_indicator_plan_loop at hok
  unfold instance.advance_next_id_loop at hadv
  by_cases hlt : i.val < generated.val.length
  · have hlt_u : i < alloc.vec.Vec.len generated := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_pos hlt_u] at hok hadv
    cases hnxt : self.next_constraint_id with
    | none =>
      rw [hnxt] at hadv
      exact absurd (ok_eq_ok_iff.mp hadv) (by simp)
    | some v =>
      rw [hnxt] at hok hadv
      simp only [lift, bind_ok] at hok hadv
      rcases usize_add_one_eq_ok i hlt generated.property with ⟨i1, hi1_eq, hi1_val⟩
      rw [hi1_eq, bind_ok] at hadv
      unfold id.ConstraintID.new at hok
      rw [bind_ok, vec_index_eq_ok generated i hlt, bind_ok] at hok
      have hcl : constraint.Constraint.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst
          (generated.val[i.val]'hlt) = ok (generated.val[i.val]'hlt) :=
        constraint_clone_eq_ok _
      rw [hcl, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [constraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
      rcases bind_eq_ok hok with ⟨new_ids1, _, hok⟩
      rw [hi1_eq, bind_ok] at hok
      exact apply_indicator_plan_loop_not_err
        { self with constraints := ⟨_, _⟩, next_constraint_id := U64.checked_add v 1#u64 }
        indicator_id ic hic_mem generated new_ids1 i1 (by omega) hadv hok
  · have hnotlt_u : ¬ (i < alloc.vec.Vec.len generated) := by
      rw [UScalar.lt_equiv, vec_len_val]; exact hlt
    rw [if_neg hnotlt_u] at hok
    unfold collections.OrderedMap.remove at hok
    simp only [indicatorConstraintID_raw_id, bind_ok, uncurry_apply_pair] at hok
    have hrem_fst : (mapRemoveList indicator_id self.indicator_constraints.entries).1 = some ic :=
      (mapRemoveList_fst_iff self.indicator_constraints.sorted indicator_id ic).mpr hic_mem
    rw [hrem_fst] at hok
    have hpairs := ok_eq_ok_iff.mp hok
    have herr := (Prod.mk.inj hpairs).1
    cases herr
termination_by generated.val.length - i.val
decreasing_by omega

/-! ## `check_indicator_body_kinds` rejection of `SemiContinuous` / `SemiInteger` -/

private theorem check_indicator_body_kinds_loop_rejects_unsupported
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (it : List (Std.U64 × ℚ))
    (hmem_all : ∀ t ∈ it, ∃ dv, (t.1, dv) ∈ vars.entries)
    (hunsupp : ∃ t ∈ it, ∃ dv, (t.1, dv) ∈ vars.entries ∧ ¬ SupportedKind dv.kind) :
    ∃ vid k, ¬ SupportedKind k ∧
      instance.check_indicator_body_kinds_loop ratScalar it vars =
        ok (.Err (.UnsupportedVariableKind vid k)) := by
  induction it with
  | nil =>
    rcases hunsupp with ⟨t, ht, _⟩
    cases ht
  | cons hd tl ih =>
    rcases hd with ⟨cur_k, cur_v⟩
    unfold instance.check_indicator_body_kinds_loop collections.MapIter.next
      collections.OrderedMap.get
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    rcases hmem_all (cur_k, cur_v) List.mem_cons_self with ⟨dv, hdv_mem⟩
    have hlu : mapLookup cur_k vars.entries = some dv :=
      (mapLookup_eq_some_iff vars.sorted cur_k dv).mpr hdv_mem
    rw [hlu]
    dsimp only
    unfold decision_variable.DecisionVariable.impl.kind
    rcases kind_eq_spec dv.kind .SemiContinuous with ⟨b_sc, hb_sc_eq, hb_sc_iff⟩
    rw [bind_ok, hb_sc_eq, bind_ok]
    cases b_sc with
    | true =>
      have hsc : dv.kind = .SemiContinuous := hb_sc_iff.mp rfl
      rw [if_pos rfl]
      exact ⟨cur_k, dv.kind, by simp [hsc, SupportedKind], rfl⟩
    | false =>
      have hsc : dv.kind ≠ .SemiContinuous := fun h => by have := hb_sc_iff.mpr h; cases this
      rw [if_neg (by decide)]
      rcases kind_eq_spec dv.kind .SemiInteger with ⟨b_si, hb_si_eq, hb_si_iff⟩
      rw [hb_si_eq, bind_ok]
      cases b_si with
      | true =>
        have hsi : dv.kind = .SemiInteger := hb_si_iff.mp rfl
        rw [if_pos rfl]
        exact ⟨cur_k, dv.kind, by simp [hsi, SupportedKind], rfl⟩
      | false =>
        have hsi : dv.kind ≠ .SemiInteger := fun h => by have := hb_si_iff.mpr h; cases this
        rw [if_neg (by decide)]
        rcases kind_eq_spec dv.kind .FiniteDomain with ⟨b_fd, hb_fd_eq, hb_fd_iff⟩
        rw [hb_fd_eq, bind_ok]
        cases b_fd with
        | true =>
          have hfd : dv.kind = .FiniteDomain := hb_fd_iff.mp rfl
          rw [if_pos rfl]
          exact ⟨cur_k, dv.kind, by simp [hfd, SupportedKind], rfl⟩
        | false =>
          have hfd : dv.kind ≠ .FiniteDomain := fun h => by have := hb_fd_iff.mpr h; cases this
          rw [if_neg (by decide)]
          have hmem_all1 : ∀ t ∈ tl, ∃ dv, (t.1, dv) ∈ vars.entries :=
            fun t ht => hmem_all t (List.mem_cons_of_mem _ ht)
          have hunsupp1 : ∃ t ∈ tl, ∃ dv', (t.1, dv') ∈ vars.entries ∧ ¬ SupportedKind dv'.kind := by
            rcases hunsupp with ⟨t, ht, dv', hdv'_mem, hdv'_u⟩
            rcases List.mem_cons.mp ht with rfl | ht'
            · have heq := orderedMap_val_eq vars hdv_mem hdv'_mem
              subst heq
              cases hk : dv.kind with
              | Continuous | Integer | Binary => simp [hk, SupportedKind] at hdv'_u
              | SemiContinuous => exact absurd hk hsc
              | SemiInteger => exact absurd hk hsi
              | FiniteDomain => exact absurd hk hfd
            · exact ⟨t, ht', dv', hdv'_mem, hdv'_u⟩
          exact ih hmem_all1 hunsupp1

/-! ## Exported Theorems (delegated to by `Spec/Theorems.lean`) -/

/-- Whenever `convert_indicator_to_constraint` returns an error on a `WellFormed`
instance, the returned instance is unchanged (`inst_after = inst`). -/
theorem convert_indicator_error_atomic
    {inst inst_after : instance.Instance ℚ}
    (_hwf : WellFormed inst)
    {indicator_id : id.IndicatorConstraintID}
    {err : instance.IndicatorConversionError}
    (h : instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Err err, inst_after)) :
    inst_after = inst := by
  unfold instance.Instance.convert_indicator_to_constraint at h
  rcases bind_eq_ok h with ⟨rplan, hrplan, h⟩
  cases rplan with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at h
    exact (Prod.mk.inj (ok_eq_ok_iff.mp h)).2.symm
  | Ok generated =>
    simp only [try_branch_ok, bind_ok] at h
    rcases bind_eq_ok h with ⟨radv, hradv, h⟩
    cases radv with
    | Err e =>
      simp only [try_branch_err, bind_ok, from_residual_same] at h
      exact (Prod.mk.inj (ok_eq_ok_iff.mp h)).2.symm
    | Ok next_out =>
      simp only [try_branch_ok, bind_ok] at h
      unfold instance.Instance.apply_indicator_plan at h
      rcases bind_eq_ok h with ⟨loop_res, hloop, h⟩
      rcases loop_res with ⟨r_out, s, obj, dvs, fvs, deps', cons', inds', ohs', sos1', nxt'⟩
      simp only [uncurry_apply_pair] at h
      have hpairs := ok_eq_ok_iff.mp h
      have hr_eq : r_out = .Err err := (Prod.mk.inj hpairs).1
      subst hr_eq
      rcases plan_indicator_conversion_mem hrplan with ⟨ic, hic_mem⟩
      exact False.elim (apply_indicator_plan_loop_not_err inst indicator_id ic hic_mem
        generated _ 0#usize (Nat.zero_le _) hradv hloop)

/-- If a `WellFormed` instance has an active indicator whose body references an
unsupported variable kind (`SemiContinuous`, `SemiInteger`, or `FiniteDomain`),
`convert_indicator_to_constraint` rejects it with `UnsupportedVariableKind` and
leaves the instance unchanged. -/
theorem convert_indicator_rejects_semi_kind
    {inst : instance.Instance ℚ} (hwf : WellFormed inst)
    {indicator_id : id.IndicatorConstraintID}
    {ic : indicator.IndicatorConstraint ℚ}
    (hic : (indicator_id, ic) ∈ inst.indicator_constraints.entries)
    {vid : id.VariableID} {coeff : coefficient.Coefficient ℚ}
    {dv : decision_variable.DecisionVariable ℚ}
    (hterm : (vid, coeff) ∈ ic.function.terms.entries)
    (hdv : (vid, dv) ∈ inst.decision_variables.entries)
    (hunsupp : ¬ SupportedKind dv.kind) :
    ∃ vid' k, ¬ SupportedKind k ∧
      instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
        ok (.Err (.UnsupportedVariableKind vid' k), inst) := by
  have hhost_inv := (wellFormed_host_invariants hwf).1 (indicator_id, ic) hic
  have hunsupp_ex : ∃ t ∈ ic.function.terms.entries,
      ∃ dv', (t.1, dv') ∈ inst.decision_variables.entries ∧ ¬ SupportedKind dv'.kind :=
    ⟨(vid, coeff), hterm, dv, hdv, hunsupp⟩
  rcases check_indicator_body_kinds_loop_rejects_unsupported inst.decision_variables
      ic.function.terms.entries hhost_inv.2 hunsupp_ex with
    ⟨vid', k, hk_u, hchk_eq⟩
  refine ⟨vid', k, hk_u, ?_⟩
  unfold instance.Instance.convert_indicator_to_constraint
    instance.Instance.plan_indicator_conversion collections.OrderedMap.get
  simp only [indicatorConstraintID_raw_id, bind_ok]
  have hlu : mapLookup indicator_id inst.indicator_constraints.entries = some ic :=
    (mapLookup_eq_some_iff inst.indicator_constraints.sorted indicator_id ic).mpr hic
  rw [hlu]
  unfold indicator.IndicatorConstraint.impl.function linear.Linear.impl.terms
    instance.check_indicator_body_kinds collections.OrderedMap.iter
  simp only [bind_ok, hchk_eq, try_branch_err, from_residual_same]

/-- Main soundness theorem for extracted `Instance::convert_indicator_to_constraint`:
on any `WellFormed` rational instance, a successful indicator Big-M conversion
preserves the optimization sense, the objective value of every assignment, and
the exact feasible set (even when bystander `Semi*`/`FiniteDomain` variables exist). -/
theorem convert_indicator_sound
    {inst inst_after : instance.Instance ℚ}
    (hwf : WellFormed inst)
    {indicator_id : id.IndicatorConstraintID}
    {removed : indicator.IndicatorConstraint ℚ}
    {new_ids : alloc.vec.Vec id.ConstraintID}
    (hconv : instance.Instance.convert_indicator_to_constraint ratScalar inst indicator_id =
      ok (.Ok (removed, new_ids), inst_after)) :
    inst_after.sense = inst.sense ∧
      (∀ x : Assignment, ObjectiveValue inst_after x = ObjectiveValue inst x) ∧
      (∀ x : Assignment, Feasible inst_after x ↔ Feasible inst x) := by
  have ⟨hhost_ind, hnext_gt, _⟩ := wellFormed_host_invariants hwf
  unfold instance.Instance.convert_indicator_to_constraint at hconv
  rcases bind_eq_ok hconv with ⟨rplan, hrplan, hconv⟩
  cases rplan with
  | Err e =>
    simp only [try_branch_err, bind_ok, from_residual_same] at hconv
    have h1 := (Prod.mk.inj (ok_eq_ok_iff.mp hconv)).1
    cases h1
  | Ok generated =>
    simp only [try_branch_ok, bind_ok] at hconv
    rcases bind_eq_ok hconv with ⟨radv, hradv, hconv⟩
    cases radv with
    | Err e =>
      simp only [try_branch_err, bind_ok, from_residual_same] at hconv
      have h1 := (Prod.mk.inj (ok_eq_ok_iff.mp hconv)).1
      cases h1
    | Ok next_out =>
      simp only [try_branch_ok, bind_ok] at hconv
      unfold instance.Instance.apply_indicator_plan at hconv
      rcases bind_eq_ok hconv with ⟨loop_res, hloop, hconv⟩
      rcases loop_res with ⟨r_out, s, obj, dvs, fvs, deps', cons', inds', ohs', sos1', nxt'⟩
      simp only [uncurry_apply_pair] at hconv
      have hpairs := ok_eq_ok_iff.mp hconv
      have hinst_after : inst_after =
          { sense := s, objective := obj, decision_variables := dvs,
            fixed_values := fvs, dependencies := deps', constraints := cons',
            indicator_constraints := inds', one_hot_constraints := ohs',
            sos1_constraints := sos1', next_constraint_id := nxt' } := (Prod.mk.inj hpairs).2.symm
      subst hinst_after
      rcases plan_indicator_conversion_spec hwf hrplan with ⟨ic, hic_mem, hbody_supp, hplan_iff⟩
      have ⟨_, hs, hobj, hdvs, hfvs, hdeps, hohs, hsos1, hcons_iff, hinds_iff⟩ :=
        apply_indicator_plan_loop_spec inst hnext_gt indicator_id ic hic_mem
          generated _ 0#usize (Nat.zero_le _) hradv hloop
      subst hs; subst hobj; subst hdvs; subst hfvs; subst hdeps; subst hohs; subst hsos1
      refine ⟨rfl, fun _ => rfl, fun x => ?_⟩
      unfold Feasible FullFeasible
      have hdom_bounds :
          (∀ p ∈ inst.decision_variables.entries, DomainHolds p.2 (x p.1)) →
          (∀ t ∈ ic.function.terms.entries, ∀ dv,
            (t.1, dv) ∈ inst.decision_variables.entries → BoundHolds dv.bound (x t.1)) ∧
          (x ic.indicator_variable = 0 ∨ x ic.indicator_variable = 1) := by
        intro hdom
        constructor
        · intro t ht dv hdv
          have hp_dom := hdom (t.1, dv) hdv
          have hsp := hbody_supp t ht dv hdv
          cases hk : dv.kind <;> simp [DomainHolds, SupportedKind, hk] at hp_dom hsp
          · exact hp_dom
          · exact hp_dom.2
          · exact hp_dom.2
        · rcases (hhost_ind (indicator_id, ic) hic_mem).1 with ⟨dv, hdv_mem, hdv_bin⟩
          have hdv_dom := hdom (ic.indicator_variable, dv) hdv_mem
          simp [DomainHolds, hdv_bin] at hdv_dom
          exact hdv_dom.1
      constructor
      · rintro ⟨hdom, hfixed, hdeps_holds, hcons_after, hinds_after, hohs_after, hsos1_after⟩
        have ⟨hx_bounds, hx_bin⟩ := hdom_bounds hdom
        have ⟨hcons_orig, hgen_holds⟩ := (hcons_iff x).mp hcons_after
        have hgen_holds' : ∀ c ∈ generated.val, ConstraintHolds c x := by
          simpa using hgen_holds
        have hic_holds : IndicatorHolds ic x := (hplan_iff x hx_bounds hx_bin).mp hgen_holds'
        refine ⟨hdom, hfixed, hdeps_holds, hcons_orig, fun p hp => ?_, hohs_after, hsos1_after⟩
        by_cases hpid : p.1 = indicator_id
        · have heq : p.2 = ic := by
            have hp' : (indicator_id, p.2) ∈ inst.indicator_constraints.entries := by
              rw [← hpid]; exact hp
            exact orderedMap_val_eq inst.indicator_constraints hp' hic_mem
          rw [heq]
          exact hic_holds
        · exact hinds_after p ((hinds_iff p).mpr ⟨hp, hpid⟩)
      · rintro ⟨hdom, hfixed, hdeps_holds, hcons_orig, hinds_orig, hohs_orig, hsos1_orig⟩
        have ⟨hx_bounds, hx_bin⟩ := hdom_bounds hdom
        have hic_holds : IndicatorHolds ic x := hinds_orig (indicator_id, ic) hic_mem
        have hgen_holds : ∀ c ∈ generated.val.drop (0#usize).val, ConstraintHolds c x := by
          simpa using (hplan_iff x hx_bounds hx_bin).mpr hic_holds
        refine ⟨hdom, hfixed, hdeps_holds, (hcons_iff x).mpr ⟨hcons_orig, hgen_holds⟩, fun p hp => ?_, hohs_orig, hsos1_orig⟩
        exact hinds_orig p ((hinds_iff p).mp hp).1

end OmmxCore.Proofs
