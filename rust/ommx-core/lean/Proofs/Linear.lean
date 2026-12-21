import Aeneas
import Extracted.Funs
import Spec.BTreeModel
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.OrderedMap

/-!
# AI-Maintained Proofs for Extracted `Linear` Evaluation, Bounds, and Algebra
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec OmmxCore.Spec.BTreeModel

/-- Sum of `coeff * x var_id` over a list of sparse linear terms. -/
def evalTerms (terms : List (id.VariableID × ℚ)) (x : Assignment) : ℚ :=
  (terms.map (fun p => p.2 * x p.1)).sum

@[simp] theorem evalTerms_nil (x : Assignment) : evalTerms [] x = 0 := rfl

@[simp] theorem evalTerms_cons (p : id.VariableID × ℚ)
    (rest : List (id.VariableID × ℚ)) (x : Assignment) :
    evalTerms (p :: rest) x = p.2 * x p.1 + evalTerms rest x := rfl

theorem evalLinear_eq (f : linear.Linear ℚ) (x : Assignment) :
    evalLinear f x = evalTerms f.terms.entries x + f.constant := rfl

/-! ## `evalTerms` compatibility with `mapInsertList` and `mapRemoveList` -/

private theorem mapInsertList_evalTerms_fresh (k : Std.U64) (v : ℚ)
    (l : List (Std.U64 × ℚ)) (hfresh : ∀ p ∈ l, p.1 ≠ k) (x : Assignment) :
    evalTerms (mapInsertList k v l).2 x = evalTerms l x + v * x k := by
  induction l with
  | nil => simp [mapInsertList]
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    have hne : k' ≠ k := hfresh (k', v') List.mem_cons_self
    have hfresh' : ∀ p ∈ tl, p.1 ≠ k := fun p hp => hfresh p (List.mem_cons_of_mem _ hp)
    simp only [mapInsertList]
    split_ifs with hlt
    · simp only [evalTerms_cons]; ring
    · simp only [evalTerms_cons, ih hfresh']; ring

private theorem mapInsertList_evalTerms_mem (k : Std.U64) (v v₀ : ℚ)
    (l : List (Std.U64 × ℚ))
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val))
    (hmem : (k, v₀) ∈ l) (x : Assignment) :
    evalTerms (mapInsertList k v l).2 x = evalTerms l x + (v - v₀) * x k := by
  induction l with
  | nil => cases hmem
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapInsertList]
    split_ifs with hlt heq
    · rcases List.mem_cons.mp hmem with h1 | h2
      · have hk : k = k' := (Prod.mk.inj h1).1
        rw [hk] at hlt; exact absurd hlt (Nat.lt_irrefl _)
      · have := hhd (k, v₀) h2; dsimp only at this; omega
    · subst heq
      have hv : v' = v₀ := by
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact (Prod.mk.inj h1).2.symm
        · exact absurd (hhd (k', v₀) h2) (Nat.lt_irrefl _)
      subst hv
      simp only [evalTerms_cons]; ring
    · have hmem' : (k, v₀) ∈ tl := by
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact absurd (Prod.mk.inj h1).1.symm heq
        · exact h2
      simp only [evalTerms_cons, ih htl hmem']; ring

private theorem mapRemoveList_evalTerms_mem (k : Std.U64) (v₀ : ℚ)
    (l : List (Std.U64 × ℚ))
    (hs : l.Pairwise (fun a b => a.1.val < b.1.val))
    (hmem : (k, v₀) ∈ l) (x : Assignment) :
    evalTerms (mapRemoveList k l).2 x = evalTerms l x - v₀ * x k := by
  induction l with
  | nil => cases hmem
  | cons hd tl ih =>
    rcases hd with ⟨k', v'⟩
    rcases List.pairwise_cons.mp hs with ⟨hhd, htl⟩
    simp only [mapRemoveList]
    split_ifs with heq
    · subst heq
      have hv : v' = v₀ := by
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact (Prod.mk.inj h1).2.symm
        · exact absurd (hhd (k', v₀) h2) (Nat.lt_irrefl _)
      subst hv
      simp only [evalTerms_cons]; ring
    · have hmem' : (k, v₀) ∈ tl := by
        rcases List.mem_cons.mp hmem with h1 | h2
        · exact absurd (Prod.mk.inj h1).1.symm heq
        · exact h2
      simp only [evalTerms_cons, ih htl hmem']; ring

/-! ## Extracted `Linear::evaluate` specification -/

private theorem evaluate_loop_spec (constant : ℚ)
    (state : collections.OrderedMap id.VariableID ℚ)
    (it : List (Std.U64 × ℚ)) (acc : ℚ) (x : Assignment)
    (hdom : ∀ p ∈ it, (p.1, x p.1) ∈ state.entries) :
    linear.Linear.evaluate_loop ratScalar it constant state acc =
      ok (.Ok (acc + evalTerms it x + constant)) := by
  induction it generalizing acc with
  | nil =>
    unfold linear.Linear.evaluate_loop collections.MapIter.next
    simp
  | cons hd tl ih =>
    rcases hd with ⟨cur_k, cur_v⟩
    unfold linear.Linear.evaluate_loop collections.MapIter.next
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
    unfold collections.OrderedMap.get
    simp only [variableID_raw_id, bind_ok]
    have hmem : (cur_k, x cur_k) ∈ state.entries := hdom (cur_k, cur_v) List.mem_cons_self
    have hlu : mapLookup cur_k state.entries = some (x cur_k) :=
      (mapLookup_eq_some_iff state.sorted cur_k (x cur_k)).mpr hmem
    rw [hlu]
    simp only [ratScalar_is_finite, ↓reduceIte, coeff_value_rat,
      ratScalar_mul_ref, ratScalar_add_ref, bind_ok]
    have hdom' : ∀ p ∈ tl, (p.1, x p.1) ∈ state.entries :=
      fun p hp => hdom p (List.mem_cons_of_mem _ hp)
    rw [ih (acc + cur_v * x cur_k) hdom']
    simp only [evalTerms_cons]
    congr 2
    ring

/-- Extracted `Linear::evaluate` agrees exactly with `evalLinear` whenever
`state` provides the assignment `x` for every variable in `f.terms`. -/
theorem linear_evaluate_spec (f : linear.Linear ℚ)
    (state : collections.OrderedMap id.VariableID ℚ)
    (x : Assignment)
    (hdom : ∀ p ∈ f.terms.entries, (p.1, x p.1) ∈ state.entries) :
    linear.Linear.evaluate ratScalar f state = ok (.Ok (evalLinear f x)) := by
  unfold linear.Linear.evaluate collections.OrderedMap.iter
  simp only [bind_ok, ratScalar_zero]
  simpa [evalLinear_eq] using evaluate_loop_spec f.constant state f.terms.entries 0 x hdom

/-! ## Extracted `Linear::evaluate_bound` soundness -/

private theorem scale_term_bound_sound
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hvalid : ∀ p ∈ vars.entries, ValidBound p.2.bound)
    (var_id : id.VariableID) (coeff : coefficient.Coefficient ℚ) :
    ∃ b', linear.scale_term_bound ratScalar vars var_id coeff = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ x : Assignment,
        (∀ dv, (var_id, dv) ∈ vars.entries → BoundHolds dv.bound (x var_id)) →
        BoundHolds b' (coeff * x var_id) := by
  unfold linear.scale_term_bound collections.OrderedMap.get
  simp only [variableID_raw_id, bind_ok]
  cases hlu : mapLookup var_id vars.entries with
  | none =>
    simp only [bound_unbounded_rat, coeff_value_rat, bind_ok]
    rcases bound_scale_ref_sound { lower := none, upper := none } trivial coeff with
      ⟨b', hb'_eq, hb'_valid, hb'_sound⟩
    rw [hb'_eq, bind_ok]
    exact ⟨b', rfl, hb'_valid, fun x _ => hb'_sound (x var_id) ⟨trivial, trivial⟩⟩
  | some dv =>
    have hmem : (var_id, dv) ∈ vars.entries :=
      (mapLookup_eq_some_iff vars.sorted var_id dv).mp hlu
    have hdv_valid : ValidBound dv.bound := hvalid (var_id, dv) hmem
    unfold decision_variable.DecisionVariable.impl.bound
    simp only [coeff_value_rat, bind_ok]
    rcases bound_scale_ref_sound dv.bound hdv_valid coeff with
      ⟨b', hb'_eq, hb'_valid, hb'_sound⟩
    rw [hb'_eq, bind_ok]
    exact ⟨b', rfl, hb'_valid, fun x hx => hb'_sound (x var_id) (hx dv hmem)⟩

private theorem evaluate_bound_terms_loop_sound
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hvalid : ∀ p ∈ vars.entries, ValidBound p.2.bound)
    (it : List (Std.U64 × ℚ)) (acc : bound.Bound ℚ) (hacc : ValidBound acc) :
    ∃ b', linear.evaluate_bound_terms_loop ratScalar it vars acc = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ (x : Assignment) (v : ℚ),
        (∀ t ∈ it, ∀ dv, (t.1, dv) ∈ vars.entries → BoundHolds dv.bound (x t.1)) →
        BoundHolds acc v →
        BoundHolds b' (v + evalTerms it x) := by
  induction it generalizing acc with
  | nil =>
    unfold linear.evaluate_bound_terms_loop collections.MapIter.next
    refine ⟨acc, by simp, hacc, fun x v _ hv => by simpa using hv⟩
  | cons hd tl ih =>
    rcases hd with ⟨cur_k, cur_v⟩
    unfold linear.evaluate_bound_terms_loop collections.MapIter.next
    simp only [variableID_from_raw, bind_ok, uncurry_apply_pair]
    rcases scale_term_bound_sound vars hvalid cur_k cur_v with
      ⟨scaled, hscaled_eq, hscaled_valid, hscaled_sound⟩
    rw [hscaled_eq]
    simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch]
    rcases bound_add_ref_sound acc scaled hacc hscaled_valid with
      ⟨next_acc, hadd_eq, hnext_valid, hadd_sound⟩
    rw [hadd_eq]
    simp only [bind_ok]
    rcases ih next_acc hnext_valid with ⟨b', hb'_eq, hb'_valid, hb'_sound⟩
    refine ⟨b', hb'_eq, hb'_valid, fun x v hx hv => ?_⟩
    have hstep : BoundHolds next_acc (v + cur_v * x cur_k) :=
      hadd_sound v (cur_v * x cur_k) hv (hscaled_sound x (hx (cur_k, cur_v) List.mem_cons_self))
    have hres := hb'_sound x (v + cur_v * x cur_k)
      (fun t ht => hx t (List.mem_cons_of_mem _ ht)) hstep
    simpa [evalTerms_cons, add_assoc] using hres

/-- Term-localized version of `linear_evaluate_bound_sound`: only variables
appearing in `f.terms` need to satisfy their declared bounds. -/
theorem linear_evaluate_bound_sound_on_terms (f : linear.Linear ℚ)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hvalid : ∀ p ∈ vars.entries, ValidBound p.2.bound) :
    ∃ fbound, linear.Linear.evaluate_bound ratScalar f vars = ok (.Ok fbound) ∧
      ValidBound fbound ∧
      ∀ x : Assignment,
        (∀ t ∈ f.terms.entries, ∀ dv, (t.1, dv) ∈ vars.entries → BoundHolds dv.bound (x t.1)) →
        BoundHolds fbound (evalLinear f x) := by
  unfold linear.Linear.evaluate_bound linear.evaluate_bound_terms collections.OrderedMap.iter
  simp only [ratScalar_clone, bound_point_rat, bind_ok]
  rcases evaluate_bound_terms_loop_sound vars hvalid f.terms.entries
      { lower := some f.constant, upper := some f.constant } le_rfl with
    ⟨fbound, hfb_eq, hfb_valid, hfb_sound⟩
  refine ⟨fbound, hfb_eq, hfb_valid, fun x hx => ?_⟩
  have hconst : BoundHolds { lower := some f.constant, upper := some f.constant } f.constant :=
    ⟨le_rfl, le_rfl⟩
  have h := hfb_sound x f.constant hx hconst
  rw [evalLinear_eq, add_comm]
  exact h

/-- Extracted `Linear::evaluate_bound` always succeeds on valid rational variable
bounds, returns a `ValidBound`, and soundly bounds `evalLinear f x` for every
assignment `x` within those variable bounds. -/
theorem linear_evaluate_bound_sound (f : linear.Linear ℚ)
    (vars : collections.OrderedMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hvalid : ∀ p ∈ vars.entries, ValidBound p.2.bound) :
    ∃ fbound, linear.Linear.evaluate_bound ratScalar f vars = ok (.Ok fbound) ∧
      ValidBound fbound ∧
      ∀ x : Assignment,
        (∀ p ∈ vars.entries, BoundHolds p.2.bound (x p.1)) →
        BoundHolds fbound (evalLinear f x) := by
  rcases linear_evaluate_bound_sound_on_terms f vars hvalid with ⟨fb, h1, h2, h3⟩
  exact ⟨fb, h1, h2, fun x hx => h3 x (fun t _ dv hdv => hx (t.1, dv) hdv)⟩

/-! ## Extracted `Linear` algebra specifications (for Big-M row evaluation) -/

theorem linear_constant_spec (c : ℚ) :
    ∃ f, linear.Linear.impl.constant ratScalar c = ok (.Ok f) ∧
      ∀ x : Assignment, evalLinear f x = c := by
  unfold linear.Linear.impl.constant collections.OrderedMap.new
  simp only [ratScalar_is_finite, ↓reduceIte, bind_ok]
  refine ⟨{ terms := ⟨[], List.Pairwise.nil⟩, constant := c }, rfl, fun x => ?_⟩
  simp [evalLinear]

theorem linear_single_term_spec (var : id.VariableID) (c : ℚ) {f : linear.Linear ℚ}
    (hok : linear.Linear.single_term ratScalar var c = ok f) :
    ∀ x : Assignment, evalLinear f x = c * x var := by
  unfold linear.Linear.single_term collections.OrderedMap.new collections.OrderedMap.insert at hok
  simp only [variableID_raw_id, bind_ok, uncurry_apply_pair, ratScalar_zero] at hok
  have hf := ok_eq_ok_iff.mp hok
  subst hf
  intro x
  simp [evalLinear, mapInsertList]

private theorem neg_ref_loop_spec
    (it : List (Std.U64 × ℚ))
    (hit : it.Pairwise (fun a b => a.1.val < b.1.val))
    (acc : collections.OrderedMap id.VariableID ℚ)
    (hdisj : ∀ p ∈ acc.entries, ∀ q ∈ it, p.1 ≠ q.1)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : linear.Linear.neg_ref_loop ratScalar it acc = ok out) :
    ∀ x : Assignment,
      evalTerms out.entries x = evalTerms acc.entries x - evalTerms it x := by
  induction it generalizing acc with
  | nil =>
    unfold linear.Linear.neg_ref_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hout := ok_eq_ok_iff.mp hok
    subst hout
    intro x; simp
  | cons hd tl ih =>
    rcases hd with ⟨cur_k, cur_v⟩
    rcases List.pairwise_cons.mp hit with ⟨hhd, htl⟩
    unfold linear.Linear.neg_ref_loop collections.MapIter.next collections.OrderedMap.insert at hok
    simp only [variableID_from_raw, variableID_raw_id, coeff_neg_ref_rat,
      bind_ok, uncurry_apply_pair] at hok
    set acc1 : collections.OrderedMap id.VariableID ℚ :=
      ⟨(mapInsertList cur_k (-cur_v) acc.entries).2, _⟩
    have hfresh : ∀ p ∈ acc.entries, p.1 ≠ cur_k :=
      fun p hp => hdisj p hp (cur_k, cur_v) List.mem_cons_self
    have hdisj1 : ∀ p ∈ acc1.entries, ∀ q ∈ tl, p.1 ≠ q.1 := by
      intro p hp q hq
      rcases (mapInsertList_mem_iff acc.sorted cur_k (-cur_v) p).mp hp with rfl | ⟨hp_old, _⟩
      · intro heq
        have := hhd q hq
        rw [← heq] at this
        exact Nat.lt_irrefl _ this
      · exact hdisj p hp_old q (List.mem_cons_of_mem _ hq)
    have hrec := ih htl acc1 hdisj1 hok
    intro x
    rw [hrec x]
    change evalTerms (mapInsertList cur_k (-cur_v) acc.entries).2 x - evalTerms tl x = _
    rw [mapInsertList_evalTerms_fresh cur_k (-cur_v) acc.entries hfresh x]
    simp only [evalTerms_cons]
    ring

theorem linear_neg_ref_spec (f : linear.Linear ℚ)
    {f' : linear.Linear ℚ} (hok : linear.Linear.neg_ref ratScalar f = ok f') :
    ∀ x : Assignment, evalLinear f' x = -evalLinear f x := by
  unfold linear.Linear.neg_ref collections.OrderedMap.iter collections.OrderedMap.new at hok
  simp only [bind_ok] at hok
  rcases bind_eq_ok hok with ⟨terms1, hloop, hok⟩
  simp only [ratScalar_neg_ref, bind_ok] at hok
  have hf' := ok_eq_ok_iff.mp hok
  subst hf'
  have h := neg_ref_loop_spec f.terms.entries f.terms.sorted ⟨[], List.Pairwise.nil⟩
    (by simp) hloop
  intro x
  have hx := h x
  simp [evalLinear_eq] at hx ⊢
  linarith

private theorem merge_terms_loop_spec
    (it : List (Std.U64 × ℚ)) (acc : collections.OrderedMap id.VariableID ℚ)
    {out : collections.OrderedMap id.VariableID ℚ}
    (hok : linear.merge_terms_loop ratScalar it acc = ok (.Ok out)) :
    ∀ x : Assignment,
      evalTerms out.entries x = evalTerms acc.entries x + evalTerms it x := by
  induction it generalizing acc with
  | nil =>
    unfold linear.merge_terms_loop collections.MapIter.next at hok
    simp only [bind_ok, uncurry_apply_pair] at hok
    have hr := ok_eq_ok_iff.mp hok
    injection hr with hout
    subst hout
    intro x; simp
  | cons hd tl ih =>
    rcases hd with ⟨rk, rv⟩
    unfold linear.merge_terms_loop collections.MapIter.next linear.merge_coeff
      collections.OrderedMap.get at hok
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
    cases hlu : mapLookup rk acc.entries with
    | none =>
      rw [hlu] at hok
      have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone
          ratScalar.corecloneCloneInst rv = ok rv := coeff_clone_rat rv
      rw [hcl, bind_ok] at hok
      simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
      unfold collections.OrderedMap.insert at hok
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
      have hfresh : ∀ p ∈ acc.entries, p.1 ≠ rk := by
        intro p hp hpk
        have hnone := (mapLookup_eq_none_iff acc.sorted rk).mp hlu
        exact hnone p.2 (by rw [← hpk]; exact hp)
      have hrec := ih ⟨(mapInsertList rk rv acc.entries).2, _⟩ hok
      intro x
      rw [hrec x]
      change evalTerms (mapInsertList rk rv acc.entries).2 x + evalTerms tl x = _
      rw [mapInsertList_evalTerms_fresh rk rv acc.entries hfresh x]
      simp only [evalTerms_cons]; ring
    | some existing =>
      rw [hlu] at hok
      have hmem : (rk, existing) ∈ acc.entries :=
        (mapLookup_eq_some_iff acc.sorted rk existing).mp hlu
      simp only [coeff_add_ref_rat] at hok
      by_cases hsum0 : existing + rv = 0
      · rw [if_pos hsum0] at hok
        simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch] at hok
        unfold collections.OrderedMap.remove at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        have hrec := ih ⟨(mapRemoveList rk acc.entries).2, _⟩ hok
        intro x
        rw [hrec x]
        change evalTerms (mapRemoveList rk acc.entries).2 x + evalTerms tl x = _
        rw [mapRemoveList_evalTerms_mem rk existing acc.entries acc.sorted hmem x]
        simp only [evalTerms_cons]
        have hcancel : existing + rv = 0 := hsum0
        have : (existing + rv) * x rk = 0 := by rw [hcancel, zero_mul]
        linarith
      · rw [if_neg hsum0] at hok
        simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch] at hok
        unfold collections.OrderedMap.insert at hok
        simp only [variableID_raw_id, bind_ok, uncurry_apply_pair] at hok
        have hrec := ih ⟨(mapInsertList rk (existing + rv) acc.entries).2, _⟩ hok
        intro x
        rw [hrec x]
        change evalTerms (mapInsertList rk (existing + rv) acc.entries).2 x + evalTerms tl x = _
        rw [mapInsertList_evalTerms_mem rk (existing + rv) existing acc.entries acc.sorted hmem x]
        simp only [evalTerms_cons]; ring

theorem linear_add_ref_spec (lhs rhs : linear.Linear ℚ)
    {out : linear.Linear ℚ}
    (hok : linear.Linear.add_ref ratScalar lhs rhs = ok (.Ok out)) :
    ∀ x : Assignment, evalLinear out x = evalLinear lhs x + evalLinear rhs x := by
  unfold linear.Linear.add_ref linear.merge_terms collections.OrderedMap.iter at hok
  simp only [ratScalar_add_ref, ratScalar_is_finite, ↓reduceIte, bind_ok] at hok
  have hclone := orderedMap_clone_eq_ok id.VariableID.Insts.CoreCloneClone
    (coefficient.Coefficient.Insts.CoreCloneClone ratScalar.corecloneCloneInst)
    coeff_clone_rat lhs.terms
  rw [hclone, bind_ok] at hok
  rcases bind_eq_ok hok with ⟨rmerge, hmerge, hok⟩
  cases rmerge with
  | Err e =>
    unfold core.result.Result.Insts.CoreOpsTry.branch
      core.result.Result.Insts.CoreOpsTry_traitFromResidualResult.from_residual
      core.convert.FromSame at hok
    simp at hok
  | Ok terms' =>
    simp only [core.result.Result.Insts.CoreOpsTry.branch, bind_ok] at hok
    have hr := ok_eq_ok_iff.mp hok
    injection hr with hout
    subst hout
    have h := merge_terms_loop_spec rhs.terms.entries lhs.terms hmerge
    intro x
    rw [evalLinear_eq, h x, evalLinear_eq, evalLinear_eq]
    ring

/-! ## Extracted `Linear::partial_evaluate` specification -/

private theorem partial_evaluate_terms_loop_spec
    (fixed : collections.OrderedMap id.VariableID ℚ)
    (it : List (Std.U64 × ℚ)) (hit : it.Pairwise (fun a b => a.1.val < b.1.val))
    (constant : ℚ) (remaining : collections.OrderedMap id.VariableID ℚ)
    (hdisj : ∀ p ∈ remaining.entries, ∀ q ∈ it, p.1 ≠ q.1)
    (hrem_unfixed : ∀ p ∈ remaining.entries, mapLookup p.1 fixed.entries = none) :
    ∃ out, linear.partial_evaluate_terms_loop ratScalar it fixed constant remaining = ok (.Ok out) ∧
      (∀ p ∈ out.terms.entries, mapLookup p.1 fixed.entries = none) ∧
      ∀ x : Assignment,
        (∀ p ∈ fixed.entries, x p.1 = p.2) →
        evalLinear out x = evalTerms remaining.entries x + evalTerms it x + constant := by
  induction it generalizing constant remaining with
  | nil =>
    unfold linear.partial_evaluate_terms_loop collections.MapIter.next
    simp only [bind_ok, uncurry_apply_pair]
    refine ⟨{ terms := remaining, constant := constant }, rfl, hrem_unfixed, fun x _ => ?_⟩
    simp [evalLinear_eq]
  | cons hd tl ih =>
    rcases hd with ⟨cur_k, cur_v⟩
    rcases List.pairwise_cons.mp hit with ⟨hhd, htl⟩
    unfold linear.partial_evaluate_terms_loop collections.MapIter.next collections.OrderedMap.get
    simp only [variableID_from_raw, variableID_raw_id, bind_ok, uncurry_apply_pair]
    cases hlu : mapLookup cur_k fixed.entries with
    | some fval =>
      simp only [ratScalar_is_finite, ↓reduceIte, coeff_value_rat, ratScalar_mul_ref,
        ratScalar_add_ref, bind_ok]
      have hdisj' : ∀ p ∈ remaining.entries, ∀ q ∈ tl, p.1 ≠ q.1 :=
        fun p hp q hq => hdisj p hp q (List.mem_cons_of_mem _ hq)
      rcases ih htl (constant + cur_v * fval) remaining hdisj' hrem_unfixed with
        ⟨out, hout_eq, hout_unf, hout_eval⟩
      refine ⟨out, hout_eq, hout_unf, fun x hx => ?_⟩
      have hmem : (cur_k, fval) ∈ fixed.entries :=
        (mapLookup_eq_some_iff fixed.sorted cur_k fval).mp hlu
      have hxk : x cur_k = fval := hx (cur_k, fval) hmem
      rw [hout_eval x hx, evalTerms_cons, hxk]
      ring
    | none =>
      have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone
          ratScalar.corecloneCloneInst cur_v = ok cur_v := coeff_clone_rat cur_v
      rw [hcl, bind_ok]
      unfold collections.OrderedMap.insert
      simp only [variableID_raw_id, bind_ok, uncurry_apply_pair]
      set rem1 : collections.OrderedMap id.VariableID ℚ :=
        ⟨(mapInsertList cur_k cur_v remaining.entries).2, _⟩
      have hfresh : ∀ p ∈ remaining.entries, p.1 ≠ cur_k :=
        fun p hp => hdisj p hp (cur_k, cur_v) List.mem_cons_self
      have hdisj1 : ∀ p ∈ rem1.entries, ∀ q ∈ tl, p.1 ≠ q.1 := by
        intro p hp q hq
        rcases (mapInsertList_mem_iff remaining.sorted cur_k cur_v p).mp hp with rfl | ⟨hp_old, _⟩
        · intro heq; have := hhd q hq; rw [← heq] at this; exact Nat.lt_irrefl _ this
        · exact hdisj p hp_old q (List.mem_cons_of_mem _ hq)
      have hrem1_unf : ∀ p ∈ rem1.entries, mapLookup p.1 fixed.entries = none := by
        intro p hp
        rcases (mapInsertList_mem_iff remaining.sorted cur_k cur_v p).mp hp with rfl | ⟨hp_old, _⟩
        · exact hlu
        · exact hrem_unfixed p hp_old
      rcases ih htl constant rem1 hdisj1 hrem1_unf with ⟨out, hout_eq, hout_unf, hout_eval⟩
      refine ⟨out, hout_eq, hout_unf, fun x hx => ?_⟩
      rw [hout_eval x hx]
      change evalTerms (mapInsertList cur_k cur_v remaining.entries).2 x + evalTerms tl x + constant = _
      rw [mapInsertList_evalTerms_fresh cur_k cur_v remaining.entries hfresh x, evalTerms_cons]
      ring

theorem linear_partial_evaluate_spec (f : linear.Linear ℚ)
    (fixed : collections.OrderedMap id.VariableID ℚ) :
    ∃ out, linear.Linear.partial_evaluate ratScalar f fixed = ok (.Ok out) ∧
      (∀ p ∈ out.terms.entries, mapLookup p.1 fixed.entries = none) ∧
      ∀ x : Assignment,
        (∀ p ∈ fixed.entries, x p.1 = p.2) →
        evalLinear out x = evalLinear f x := by
  unfold linear.Linear.partial_evaluate linear.partial_evaluate_terms
    collections.OrderedMap.iter collections.OrderedMap.new
  simp only [ratScalar_clone, bind_ok]
  rcases partial_evaluate_terms_loop_spec fixed f.terms.entries f.terms.sorted f.constant
      ⟨[], List.Pairwise.nil⟩ (by simp) (by simp) with ⟨out, hout_eq, hout_unf, hout_eval⟩
  refine ⟨out, hout_eq, hout_unf, fun x hx => ?_⟩
  rw [hout_eval x hx, evalLinear_eq]
  simp

end OmmxCore.Proofs
