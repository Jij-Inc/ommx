import Spec.Definitions
import Proofs.OneHotPlan
import Proofs.OneHotReification
import Proofs.Sos1Plan

/-!
# Production Planner + Host-Contract Theorems and Propagate Specs

Proves the public specifications for the exact functions `ommx` executes in
production:
- `OneHotConstraint::propagate` (`one_hot_propagate_sound`)
- `Sos1Constraint::propagate` (`sos1_propagate_sound`)
- `plan_reify_and_promote_one_hot` + `is_one_hot_determined` + `HostOneHotExecSpec`
  (`production_reify_one_hot_sound`)
- `plan_reify_and_promote_sos1_big_m` + `is_sos1_determined` + `HostSos1ExecSpec`
  (`production_reify_sos1_sound`)
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result
open OmmxCore.Spec
open OmmxCore.Spec.BTreeModel

private theorem is_one_hot_determined_loop_view_true {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List Std.U64)
    (htrue : promotion.is_one_hot_determined_loop pvInst it view = ok true) :
    ∀ v ∈ it, ∃ val, pvInst.fixed_value view v = ok (some val) := by
  induction it with
  | nil => intro _ hv; cases hv
  | cons cur tl ih =>
    unfold promotion.is_one_hot_determined_loop collections.SetIter.next at htrue
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at htrue
    rcases bind_eq_ok htrue with ⟨o1, ho1, htrue⟩
    cases o1 with
    | none =>
      simp only [core.option.Option.is_none, Option.isNone_none, ↓reduceIte] at htrue
      exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
    | some val =>
      simp only [core.option.Option.is_none, Option.isNone_some, Bool.false_eq_true,
        ↓reduceIte] at htrue
      have hrest := ih htrue
      intro v hv
      rcases List.mem_cons.mp hv with rfl | htl
      · exact ⟨val, ho1⟩
      · exact hrest v htl

theorem is_one_hot_determined_view_true {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (members : collections.OrderedSet id.VariableID)
    (htrue : promotion.is_one_hot_determined ratScalar pvInst view members = ok true) :
    ∀ v ∈ members.entries, ∃ val, pvInst.fixed_value view v = ok (some val) := by
  unfold promotion.is_one_hot_determined collections.OrderedSet.iter at htrue
  simp only [bind_ok] at htrue
  exact is_one_hot_determined_loop_view_true pvInst view members.entries htrue

private theorem is_sos1_determined_loop_view_true {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (it : List (id.VariableID × sos1_promotion.Sos1BigMSelectorClaim))
    (htrue : sos1_promotion.is_sos1_determined_loop pvInst it view = ok true) :
    ∀ q ∈ it,
      (∃ val, pvInst.fixed_value view q.1 = ok (some val)) ∧
      (∀ s, q.2.selector_id q.1 = ok s → ∃ val, pvInst.fixed_value view s = ok (some val)) := by
  induction it with
  | nil => intro _ h; cases h
  | cons cur tl ih =>
    rcases cur with ⟨member, claim⟩
    unfold sos1_promotion.is_sos1_determined_loop collections.MapIter.next at htrue
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair] at htrue
    rcases bind_eq_ok htrue with ⟨o1, ho1, htrue⟩
    cases o1 with
    | none =>
      simp only [core.option.Option.is_none, Option.isNone_none, ↓reduceIte] at htrue
      exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
    | some v1 =>
      simp only [core.option.Option.is_none, Option.isNone_some, Bool.false_eq_true,
        ↓reduceIte] at htrue
      rcases bind_eq_ok htrue with ⟨sel, hsel, htrue⟩
      rcases bind_eq_ok htrue with ⟨o2, ho2, htrue⟩
      cases o2 with
      | none =>
        simp only [Option.isNone_none, ↓reduceIte] at htrue
        exact absurd (ok_eq_ok_iff.mp htrue) (by decide)
      | some v2 =>
        simp only [Option.isNone_some, Bool.false_eq_true, ↓reduceIte] at htrue
        have hrest := ih htrue
        intro q hq
        rcases List.mem_cons.mp hq with rfl | htl
        · refine ⟨⟨v1, ho1⟩, fun s hs => ?_⟩
          have : s = sel := ok_eq_ok_iff.mp (hs.symm.trans hsel)
          subst s
          exact ⟨v2, ho2⟩
        · exact hrest q htl

theorem is_sos1_determined_view_true {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (claims : collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim)
    (htrue : sos1_promotion.is_sos1_determined ratScalar pvInst view claims = ok true) :
    ∀ q ∈ claims.entries,
      (∃ val, pvInst.fixed_value view q.1 = ok (some val)) ∧
      (∀ s, q.2.selector_id q.1 = ok s → ∃ val, pvInst.fixed_value view s = ok (some val)) := by
  unfold sos1_promotion.is_sos1_determined collections.OrderedMap.iter at htrue
  simp only [bind_ok] at htrue
  exact is_sos1_determined_loop_view_true pvInst view claims.entries htrue

theorem one_hot_propagate_sound (oh : one_hot.OneHotConstraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    {res : core.result.Result (one_hot.OneHotPropagateOutcome × collections.OrderedMap id.VariableID ℚ)
      (one_hot.OneHotPropagateError ℚ)}
    (hok : one_hot.OneHotConstraint.propagate ratScalar oh state exactTol = ok res) :
    match res with
    | .Err err =>
      one_hot.OneHotPropagateError.is_conflict err = ok true →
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
          (OneHotHolds kept x ↔ OneHotHolds oh x) := by
  have h := oneHot_propagate_spec oh state hok
  cases res with
  | Err _ => exact h
  | Ok pair =>
    rcases pair with ⟨outcome, additional⟩
    cases outcome <;> exact h

theorem sos1_propagate_sound (sos : sos1.Sos1Constraint)
    (state : collections.OrderedMap id.VariableID ℚ)
    {res : core.result.Result (sos1.Sos1PropagateOutcome × collections.OrderedMap id.VariableID ℚ)
      (sos1.Sos1PropagateError ℚ)}
    (hok : sos1.Sos1Constraint.propagate ratScalar sos state exactTol = ok res) :
    match res with
    | .Err err =>
      sos1.Sos1PropagateError.is_conflict err = ok true →
        ∀ x : Assignment, (∀ p ∈ state.entries, x p.1 = p.2) → ¬ Sos1Holds sos x
    | .Ok (outcome, additional) =>
      (∀ p ∈ additional.entries, ∀ x : Assignment,
        (∀ q ∈ state.entries, x q.1 = q.2) → Sos1Holds sos x → x p.1 = p.2) ∧
      (∀ x : Assignment, (∀ q ∈ state.entries, x q.1 = q.2) →
        (∀ p ∈ additional.entries, x p.1 = p.2) →
        match outcome with
        | .Active rem => Sos1Holds rem x ↔ Sos1Holds sos x
        | .Consumed _ => Sos1Holds sos x) := by
  have h := sos1_propagate_spec sos state hok
  cases res with
  | Err _ => exact h
  | Ok pair =>
    rcases pair with ⟨outcome, additional⟩
    cases outcome <;> exact h

theorem production_reify_one_hot_sound {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedSet id.VariableID))
    {res : core.result.Result (promotion.OneHotReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)}
    (hplan : promotion.plan_reify_and_promote_one_hot
      ratScalar pvInst view request exactTol = ok res) :
    match res with
    | .Err _ => ∀ x : Assignment, ¬ HostFeasible x
    | .Ok plan =>
      (∀ p ∈ plan.outcomes.entries, ∀ cid, p.2 = .Infeasible cid →
        ∀ x : Assignment, ¬ HostFeasible x) ∧
      (∀ p ∈ plan.derived_fixes.entries, ∀ x : Assignment, HostFeasible x → x p.1 = p.2) ∧
      (∀ (view' : V) (members : collections.OrderedSet id.VariableID),
        promotion.is_one_hot_determined ratScalar pvInst view' members = ok true →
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
          HostFeasible' (HostPopulate x) ∧ HostPopulate x = x)) := by
  have hvs := plan_reify_one_hot_view_sound pvInst view inst hvc hwf request hplan
  cases res with
  | Err err =>
    intro x hx
    exact hvs x (hrelax x hx)
  | Ok plan =>
    rcases hvs with ⟨hinf, hfix, hprom⟩
    have hfix_host : ∀ p ∈ plan.derived_fixes.entries, ∀ x, HostFeasible x → x p.1 = p.2 :=
      fun p hp x hx => hfix p hp x (hrelax x hx)
    have hprom_host : ∀ pl ∈ plan.promotions.val,
        ∃ c, (pl.source_constraint_id, c) ∈ inst.constraints.entries ∧
          (∀ x, HostFeasible x → OneHotHolds pl.one_hot_constraint x) ∧
          (∀ x, (∀ q ∈ inst.decision_variables.entries, DomainHolds q.2 (x q.1)) →
            OneHotHolds pl.one_hot_constraint x → ConstraintHolds c x) := by
      intro pl hpl
      rcases hprom pl hpl with ⟨c, hc, hfwd, hbwd⟩
      exact ⟨c, hc, fun x hx => hfwd x (hrelax x hx), hbwd⟩
    refine ⟨fun p hp cid heq x hx => hinf p hp cid heq x (hrelax x hx),
      hfix_host,
      fun view' members hdet => is_one_hot_determined_view_true pvInst view' members hdet,
      fun _ _ _ _ _ hspec =>
        ⟨hspec.propagate_infeasible_honest hfix_host,
         hspec.commit_propagate_ok hfix_host hprom_host⟩⟩

theorem production_reify_sos1_sound {V : Type}
    (pvInst : promotion.PromotionView V ℚ) (view : V)
    (inst : instance.Instance ℚ)
    (HostFeasible : Assignment → Prop)
    (hrelax : ∀ x, HostFeasible x → FullFeasible inst x)
    (hvc : ViewConsistent pvInst view inst) (hwf : WellFormed inst)
    (request : collections.OrderedMap id.ConstraintID
      (collections.OrderedMap id.VariableID sos1_promotion.Sos1BigMSelectorClaim))
    {res : core.result.Result (sos1_promotion.Sos1ReificationPlan ℚ)
      (promotion.BatchInfeasibility ℚ)}
    (hplan : sos1_promotion.plan_reify_and_promote_sos1_big_m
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
      (∀ (view' : V) (claims : collections.OrderedMap id.VariableID
          sos1_promotion.Sos1BigMSelectorClaim),
        sos1_promotion.is_sos1_determined ratScalar pvInst view' claims = ok true →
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
          HostFeasible' (HostPopulate x) ∧ HostObjective' (HostPopulate x) = HostObjective x)) := by
  have hvs := plan_reify_sos1_view_sound pvInst view inst hvc hwf request hplan
  cases res with
  | Err err =>
    intro x hx
    exact hvs x (hrelax x hx)
  | Ok plan =>
    rcases hvs with ⟨hinf, hfix, htb, hprom⟩
    have hfix_host : ∀ p ∈ plan.derived_fixes.entries, ∀ x, HostFeasible x → x p.1 = p.2 :=
      fun p hp x hx => hfix p hp x (hrelax x hx)
    have htb_host : ∀ p ∈ plan.tightened_bounds.entries, ∀ x, HostFeasible x → BoundHolds p.2 (x p.1) :=
      fun p hp x hx => htb p hp x (hrelax x hx)
    have hprom_host : ∀ pl ∈ plan.promotions.val,
        (∀ x, HostFeasible x → Sos1Holds pl.sos1_constraint x) ∧
        (∀ y, (∀ q ∈ inst.decision_variables.entries, DomainHolds q.2 (y q.1)) →
          (∀ q ∈ pl.tightened_bounds.entries, BoundHolds q.2 (y q.1)) →
          (∀ q ∈ pl.fresh_selectors.entries, y q.2 = if y q.1 = 0 then 0 else 1) →
          Sos1Holds pl.sos1_constraint y →
          ∀ cid ∈ pl.relaxed_constraint_ids.entries, ∀ c,
            (cid, c) ∈ inst.constraints.entries → ConstraintHolds c y) := by
      intro pl hpl
      rcases hprom pl hpl with ⟨_, hfwd, hbwd⟩
      exact ⟨fun x hx => hfwd x (hrelax x hx), hbwd⟩
    refine ⟨fun p hp cid heq x hx => hinf p hp cid heq x (hrelax x hx),
      hfix_host,
      htb_host,
      fun pl hpl => (hprom pl hpl).1,
      fun view' claims hdet => is_sos1_determined_view_true pvInst view' claims hdet,
      fun _ _ _ _ _ hspec =>
        ⟨hspec.propagate_infeasible_honest hfix_host,
         hspec.commit_propagate_ok hfix_host htb_host hprom_host⟩⟩

end OmmxCore.Proofs
