import Aeneas
import Extracted.Funs
import Spec.Definitions
import Proofs.ScalarRat
import Proofs.Bound
import Proofs.SortedVecMap

/-!
# AI-Maintained Proofs for Extracted `Linear` Evaluation, Bounds, and Algebra
-/

namespace OmmxCore.Proofs

open Aeneas Aeneas.Std Result OmmxCore OmmxCore.Spec

/-- Sum of `coeff * x var_id` over a list of sparse linear terms. -/
def evalTerms (terms : List (id.VariableID × ℚ)) (x : Assignment) : ℚ :=
  (terms.map (fun p => p.2 * x p.1)).sum

@[simp] theorem evalTerms_nil (x : Assignment) : evalTerms [] x = 0 := rfl

@[simp] theorem evalTerms_cons (p : id.VariableID × ℚ)
    (rest : List (id.VariableID × ℚ)) (x : Assignment) :
    evalTerms (p :: rest) x = p.2 * x p.1 + evalTerms rest x := rfl

@[simp] theorem evalTerms_append (l₁ l₂ : List (id.VariableID × ℚ)) (x : Assignment) :
    evalTerms (l₁ ++ l₂) x = evalTerms l₁ x + evalTerms l₂ x := by
  simp [evalTerms]

theorem evalTerms_drop_succ (l : List (id.VariableID × ℚ)) (i : Nat) (hi : i < l.length)
    (x : Assignment) :
    evalTerms (l.drop i) x = (l[i]'hi).2 * x (l[i]'hi).1 + evalTerms (l.drop (i + 1)) x := by
  rw [List.drop_eq_getElem_cons hi]
  rfl

theorem evalLinear_eq (f : linear.Linear ℚ) (x : Assignment) :
    evalLinear f x = evalTerms f.terms.entries.val x + f.constant := rfl

/-! ## Extracted `Linear::evaluate` specification -/

private theorem evaluate_loop_spec (constant : ℚ)
    (state : collections.SortedVecMap id.VariableID ℚ) (hstate : SortedKeys state)
    (slice : Slice (id.VariableID × ℚ)) (acc : ℚ) (i : Usize) (hi : i.val ≤ slice.val.length)
    (x : Assignment)
    (hdom : ∀ p ∈ slice.val.drop i.val, (p.1, x p.1) ∈ state.entries.val) :
    linear.Linear.evaluate_loop ratScalar constant state slice acc i =
      ok (.Ok (acc + evalTerms (slice.val.drop i.val) x + constant)) := by
  unfold linear.Linear.evaluate_loop
  dsimp only
  by_cases hlt : i.val < slice.val.length
  · have hlt_u : i < Slice.len slice := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    rw [if_pos hlt_u, slice_index_eq_ok slice i hlt, bind_ok]
    rcases hcur : slice.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    simp only [uncurry_apply_pair]
    have hcur_mem : (cur_k, cur_v) ∈ slice.val.drop i.val := by
      rw [List.drop_eq_getElem_cons hlt, hcur]; exact List.mem_cons_self
    have hstate_mem : (cur_k, x cur_k) ∈ state.entries.val := hdom _ hcur_mem
    rcases sortedVecMap_get_spec id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
        state hstate cur_k with ⟨o, ho_eq, ho_some, _⟩
    have ho_val : o = some (x cur_k) := (ho_some (x cur_k)).mpr hstate_mem
    subst ho_val
    rw [ho_eq]
    simp only [bind_ok, ratScalar_is_finite, ↓reduceIte, coeff_value_rat,
      ratScalar_mul_ref, ratScalar_add_ref]
    rcases usize_add_one_eq_ok i hlt slice.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq]
    simp only [bind_ok]
    have hdom1 : ∀ p ∈ slice.val.drop i1.val, (p.1, x p.1) ∈ state.entries.val := by
      intro p hp
      apply hdom p
      rw [List.drop_eq_getElem_cons hlt]
      exact List.mem_cons_of_mem _ (by simpa [hi1_val] using hp)
    rw [evaluate_loop_spec constant state hstate slice (acc + cur_v * x cur_k) i1 (by omega) x hdom1]
    rw [hi1_val, evalTerms_drop_succ slice.val i.val hlt x, hcur]
    congr 2
    ring
  · have hnotlt_u : ¬ (i < Slice.len slice) := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    have hieq : i.val = slice.val.length := by omega
    rw [if_neg hnotlt_u]
    simp [hieq]
termination_by slice.val.length - i.val
decreasing_by omega

/-- Extracted `Linear::evaluate` agrees exactly with `evalLinear` whenever
`state` provides the assignment `x` for every variable in `f.terms`. -/
theorem linear_evaluate_spec (f : linear.Linear ℚ)
    (state : collections.SortedVecMap id.VariableID ℚ) (hstate : SortedKeys state)
    (x : Assignment)
    (hdom : ∀ p ∈ f.terms.entries.val, (p.1, x p.1) ∈ state.entries.val) :
    linear.Linear.evaluate ratScalar f state = ok (.Ok (evalLinear f x)) := by
  unfold linear.Linear.evaluate
  unfold collections.SortedVecMap.as_slice
  simp only [bind_ok, ratScalar_zero]
  have hloop := evaluate_loop_spec f.constant state hstate f.terms.entries.deref 0 0#usize
    (Nat.zero_le _) x (by simpa [alloc.vec.Vec.deref] using hdom)
  simpa [evalLinear_eq, alloc.vec.Vec.deref] using hloop

/-! ## Extracted `Linear::evaluate_bound` soundness -/

private theorem scale_term_bound_sound
    (vars : collections.SortedVecMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hsorted : SortedKeys vars)
    (hvalid : ∀ p ∈ vars.entries.val, ValidBound p.2.bound)
    (var_id : id.VariableID) (coeff : coefficient.Coefficient ℚ) :
    ∃ b', linear.scale_term_bound ratScalar vars var_id coeff = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ x : Assignment,
        (∀ p ∈ vars.entries.val, BoundHolds p.2.bound (x p.1)) →
        BoundHolds b' (coeff * x var_id) := by
  unfold linear.scale_term_bound
  rcases sortedVecMap_get_spec id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
      vars hsorted var_id with ⟨o, ho_eq, ho_some, _⟩
  rw [ho_eq]
  simp only [bind_ok]
  cases o with
  | none =>
    simp only [bound_unbounded_rat, coeff_value_rat, bind_ok]
    rcases bound_scale_ref_sound { lower := none, upper := none } trivial coeff with
      ⟨b', hb'_eq, hb'_valid, hb'_sound⟩
    rw [hb'_eq, bind_ok]
    exact ⟨b', rfl, hb'_valid, fun x _ => hb'_sound (x var_id) ⟨trivial, trivial⟩⟩
  | some dv =>
    have hmem : (var_id, dv) ∈ vars.entries.val := (ho_some dv).mp rfl
    have hdv_valid : ValidBound dv.bound := hvalid (var_id, dv) hmem
    unfold decision_variable.DecisionVariable.impl.bound
    simp only [coeff_value_rat, bind_ok]
    rcases bound_scale_ref_sound dv.bound hdv_valid coeff with
      ⟨b', hb'_eq, hb'_valid, hb'_sound⟩
    rw [hb'_eq, bind_ok]
    exact ⟨b', rfl, hb'_valid, fun x hx => hb'_sound (x var_id) (hx (var_id, dv) hmem)⟩

private theorem evaluate_bound_terms_loop_sound
    (terms : Slice (id.VariableID × ℚ))
    (vars : collections.SortedVecMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hsorted : SortedKeys vars)
    (hvalid : ∀ p ∈ vars.entries.val, ValidBound p.2.bound)
    (acc : bound.Bound ℚ) (hacc : ValidBound acc)
    (i : Usize) (hi : i.val ≤ terms.val.length) :
    ∃ b', linear.evaluate_bound_terms_loop ratScalar terms vars acc i = ok (.Ok b') ∧
      ValidBound b' ∧
      ∀ (x : Assignment) (v : ℚ),
        (∀ p ∈ vars.entries.val, BoundHolds p.2.bound (x p.1)) →
        BoundHolds acc v →
        BoundHolds b' (v + evalTerms (terms.val.drop i.val) x) := by
  unfold linear.evaluate_bound_terms_loop
  dsimp only
  by_cases hlt : i.val < terms.val.length
  · have hlt_u : i < Slice.len terms := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    rw [if_pos hlt_u, slice_index_eq_ok terms i hlt, bind_ok]
    rcases hcur : terms.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    simp only [uncurry_apply_pair]
    rcases scale_term_bound_sound vars hsorted hvalid cur_k cur_v with
      ⟨scaled, hscaled_eq, hscaled_valid, hscaled_sound⟩
    rw [hscaled_eq]
    simp only [bind_ok, core.result.Result.Insts.CoreOpsTry.branch]
    rcases bound_add_ref_sound acc scaled hacc hscaled_valid with
      ⟨next_acc, hadd_eq, hnext_valid, hadd_sound⟩
    rw [hadd_eq]
    simp only [bind_ok]
    rcases usize_add_one_eq_ok i hlt terms.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq]
    simp only [bind_ok]
    rcases evaluate_bound_terms_loop_sound terms vars hsorted hvalid
        next_acc hnext_valid i1 (by omega) with
      ⟨b', hb'_eq, hb'_valid, hb'_sound⟩
    refine ⟨b', hb'_eq, hb'_valid, fun x v hx hv => ?_⟩
    have hstep : BoundHolds next_acc (v + cur_v * x cur_k) :=
      hadd_sound v (cur_v * x cur_k) hv (hscaled_sound x hx)
    have hres := hb'_sound x (v + cur_v * x cur_k) hx hstep
    rw [hi1_val] at hres
    rw [evalTerms_drop_succ terms.val i.val hlt x, hcur]
    simpa [add_assoc] using hres
  · have hnotlt_u : ¬ (i < Slice.len terms) := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    have hieq : i.val = terms.val.length := by omega
    rw [if_neg hnotlt_u]
    refine ⟨acc, rfl, hacc, fun x v _ hv => ?_⟩
    simpa [hieq] using hv
termination_by terms.val.length - i.val
decreasing_by omega

/-- Extracted `Linear::evaluate_bound` always succeeds on valid rational variable
bounds, returns a `ValidBound`, and soundly bounds `evalLinear f x` for every
assignment `x` within those variable bounds. -/
theorem linear_evaluate_bound_sound (f : linear.Linear ℚ)
    (vars : collections.SortedVecMap id.VariableID (decision_variable.DecisionVariable ℚ))
    (hsorted : SortedKeys vars)
    (hvalid : ∀ p ∈ vars.entries.val, ValidBound p.2.bound) :
    ∃ fbound, linear.Linear.evaluate_bound ratScalar f vars = ok (.Ok fbound) ∧
      ValidBound fbound ∧
      ∀ x : Assignment,
        (∀ p ∈ vars.entries.val, BoundHolds p.2.bound (x p.1)) →
        BoundHolds fbound (evalLinear f x) := by
  unfold linear.Linear.evaluate_bound linear.evaluate_bound_terms
  unfold collections.SortedVecMap.as_slice
  simp only [ratScalar_clone, bound_point_rat, bind_ok]
  rcases evaluate_bound_terms_loop_sound f.terms.entries.deref vars hsorted hvalid
      { lower := some f.constant, upper := some f.constant } le_rfl 0#usize (Nat.zero_le _) with
    ⟨fbound, hfb_eq, hfb_valid, hfb_sound⟩
  refine ⟨fbound, hfb_eq, hfb_valid, fun x hx => ?_⟩
  have hconst : BoundHolds { lower := some f.constant, upper := some f.constant } f.constant :=
    ⟨le_rfl, le_rfl⟩
  have h := hfb_sound x f.constant hx hconst
  rw [evalLinear_eq, add_comm]
  simpa [alloc.vec.Vec.deref] using h

/-! ## Extracted `Linear` algebra specifications (for Big-M row evaluation) -/

theorem linear_constant_spec (c : ℚ) :
    ∃ f, linear.Linear.impl.constant ratScalar c = ok (.Ok f) ∧
      SortedKeys f.terms ∧ ∀ x : Assignment, evalLinear f x = c := by
  unfold linear.Linear.impl.constant collections.SortedVecMap.new
  simp only [ratScalar_is_finite, ↓reduceIte, bind_ok]
  refine ⟨{ terms := { entries := alloc.vec.Vec.new _ }, constant := c }, rfl, ?_, ?_⟩
  · simp [SortedKeys, alloc.vec.Vec.new]
  · intro x; simp [evalLinear, alloc.vec.Vec.new]

theorem linear_single_term_spec (var : id.VariableID) (c : ℚ) {f : linear.Linear ℚ}
    (hok : linear.Linear.single_term ratScalar var c = ok f) :
    SortedKeys f.terms ∧ ∀ x : Assignment, evalLinear f x = c * x var := by
  unfold linear.Linear.single_term collections.SortedVecMap.new at hok
  simp only [bind_ok] at hok
  rcases bind_eq_ok hok with ⟨res, hins, hok⟩
  rcases res with ⟨old, terms1⟩
  simp only [uncurry_apply_pair, ratScalar_zero, bind_ok] at hok
  have hf := ok_eq_ok_iff.mp hok
  subst hf
  have hsorted0 : SortedKeys ({ entries := alloc.vec.Vec.new (id.VariableID × ℚ) } :
      collections.SortedVecMap Std.U64 ℚ) := by simp [SortedKeys, alloc.vec.Vec.new]
  have ⟨_, hval, hsorted1⟩ := sortedVecMap_insert_gt_spec
    id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
    (coefficient.Coefficient.Insts.CoreCloneClone ratClone) coeff_clone_rat
    _ hsorted0 var c (by simp [alloc.vec.Vec.new]) hins
  refine ⟨hsorted1, fun x => ?_⟩
  simp [evalLinear, hval, alloc.vec.Vec.new]

private theorem neg_ref_loop_spec
    (slice : Slice (id.VariableID × ℚ))
    (hslice : slice.val.Pairwise (fun a b => a.1.val < b.1.val))
    (acc : collections.SortedVecMap id.VariableID ℚ) (hacc : SortedKeys acc)
    (i : Usize) (hi : i.val ≤ slice.val.length)
    (hsep : ∀ p ∈ acc.entries.val, ∀ q ∈ slice.val.drop i.val, p.1.val < q.1.val)
    {out : collections.SortedVecMap id.VariableID ℚ}
    (hok : linear.Linear.neg_ref_loop ratScalar slice acc i = ok out) :
    SortedKeys out ∧
      ∀ x : Assignment,
        evalTerms out.entries.val x =
          evalTerms acc.entries.val x - evalTerms (slice.val.drop i.val) x := by
  unfold linear.Linear.neg_ref_loop at hok
  dsimp only at hok
  by_cases hlt : i.val < slice.val.length
  · have hlt_u : i < Slice.len slice := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    rw [if_pos hlt_u, slice_index_eq_ok slice i hlt, bind_ok] at hok
    rcases hcur : slice.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    rw [hcur] at hok
    simp only [uncurry_apply_pair, bind_ok, coeff_neg_ref_rat] at hok
    have hcur_drop : (cur_k, cur_v) ∈ slice.val.drop i.val := by
      rw [List.drop_eq_getElem_cons hlt, hcur]; exact List.mem_cons_self
    rcases bind_eq_ok hok with ⟨res, hp, hok⟩
    rcases res with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    have ⟨_, hacc1_val, hacc1_sorted⟩ := sortedVecMap_try_push_ascending_spec
      id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
      acc hacc cur_k (-cur_v) (fun p hp => hsep p hp (cur_k, cur_v) hcur_drop) hp
    rcases usize_add_one_eq_ok i hlt slice.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq] at hok
    simp only [bind_ok] at hok
    have hsep1 : ∀ p ∈ acc1.entries.val, ∀ q ∈ slice.val.drop i1.val, p.1.val < q.1.val := by
      intro p hp' q hq
      rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
      rw [hi1_val] at hq
      rcases hp' with hp_old | hp_new
      · apply hsep p hp_old q
        rw [List.drop_eq_getElem_cons hlt]
        exact List.mem_cons_of_mem _ hq
      · subst hp_new
        rw [List.mem_iff_getElem] at hq
        rcases hq with ⟨k, hk, hgk⟩
        have hk_lt : i.val + 1 + k < slice.val.length := by simp at hk; omega
        have hq_eq : slice.val[i.val + 1 + k]'hk_lt = q := by
          simpa [List.getElem_drop] using hgk
        rw [← hq_eq]
        have := List.pairwise_iff_getElem.mp hslice i.val (i.val + 1 + k) hlt hk_lt (by omega)
        rw [hcur] at this; exact this
    have ⟨hout_sorted, hout_eval⟩ := neg_ref_loop_spec slice hslice acc1 hacc1_sorted
      i1 (by omega) hsep1 hok
    refine ⟨hout_sorted, fun x => ?_⟩
    rw [hout_eval x, hacc1_val, evalTerms_append, hi1_val, evalTerms_drop_succ slice.val i.val hlt x, hcur]
    simp [evalTerms]
    ring
  · have hnotlt_u : ¬ (i < Slice.len slice) := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    have hieq : i.val = slice.val.length := by omega
    rw [if_neg hnotlt_u] at hok
    have hout := ok_eq_ok_iff.mp hok
    subst hout
    refine ⟨hacc, fun x => ?_⟩
    simp [hieq]
termination_by slice.val.length - i.val
decreasing_by omega

theorem linear_neg_ref_spec (f : linear.Linear ℚ) (hf : SortedKeys f.terms)
    {f' : linear.Linear ℚ} (hok : linear.Linear.neg_ref ratScalar f = ok f') :
    SortedKeys f'.terms ∧ ∀ x : Assignment, evalLinear f' x = -evalLinear f x := by
  unfold linear.Linear.neg_ref collections.SortedVecMap.as_slice collections.SortedVecMap.new at hok
  simp only [bind_ok] at hok
  rcases bind_eq_ok hok with ⟨terms1, hloop, hok⟩
  simp only [ratScalar_neg_ref, bind_ok] at hok
  have hf' := ok_eq_ok_iff.mp hok
  subst hf'
  have hsorted0 : SortedKeys ({ entries := alloc.vec.Vec.new (id.VariableID × ℚ) } :
      collections.SortedVecMap Std.U64 ℚ) := by simp [SortedKeys, alloc.vec.Vec.new]
  have ⟨hsorted1, heval1⟩ := neg_ref_loop_spec f.terms.entries.deref
    (by simpa [SortedKeys, alloc.vec.Vec.deref] using hf) _ hsorted0
    0#usize (Nat.zero_le _) (by simp [alloc.vec.Vec.new]) hloop
  refine ⟨hsorted1, fun x => ?_⟩
  have h := heval1 x
  simp [evalLinear_eq, alloc.vec.Vec.new, alloc.vec.Vec.deref] at h ⊢
  linarith

private theorem add_ref_tail_spec
    (tailFn : Slice (id.VariableID × ℚ) → collections.SortedVecMap id.VariableID ℚ → Usize →
      Result (collections.SortedVecMap id.VariableID ℚ))
    (htail_eq : ∀ s m k, tailFn s m k = do
      let i1 := Slice.len s
      if k < i1 then
        let (lk, lv) ← Slice.index_usize s k
        let c ← coefficient.Coefficient.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst lv
        let (_, m1) ← collections.SortedVecMap.try_push_ascending
          id.VariableID.Insts.Ommx_coreIdIdKey m lk c
        let k2 ← k + 1#usize
        tailFn s m1 k2
      else ok m)
    (slice : Slice (id.VariableID × ℚ))
    (hslice : slice.val.Pairwise (fun a b => a.1.val < b.1.val))
    (acc : collections.SortedVecMap id.VariableID ℚ) (hacc : SortedKeys acc)
    (i : Usize) (hi : i.val ≤ slice.val.length)
    (hsep : ∀ p ∈ acc.entries.val, ∀ q ∈ slice.val.drop i.val, p.1.val < q.1.val)
    {out : collections.SortedVecMap id.VariableID ℚ}
    (hok : tailFn slice acc i = ok out) :
    SortedKeys out ∧
      (∀ p ∈ out.entries.val, p ∈ acc.entries.val ∨ p ∈ slice.val.drop i.val) ∧
      ∀ x : Assignment,
        evalTerms out.entries.val x =
          evalTerms acc.entries.val x + evalTerms (slice.val.drop i.val) x := by
  rw [htail_eq] at hok
  dsimp only at hok
  by_cases hlt : i.val < slice.val.length
  · have hlt_u : i < Slice.len slice := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    rw [if_pos hlt_u, slice_index_eq_ok slice i hlt, bind_ok] at hok
    rcases hcur : slice.val[i.val]'hlt with ⟨cur_k, cur_v⟩
    rw [hcur] at hok
    change (let (lk, lv) := (cur_k, cur_v); _) = ok out at hok
    simp only [uncurry_apply_pair] at hok
    have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst cur_v =
        ok cur_v := coeff_clone_rat cur_v
    rw [hcl, bind_ok] at hok
    have hcur_drop : (cur_k, cur_v) ∈ slice.val.drop i.val := by
      rw [List.drop_eq_getElem_cons hlt, hcur]; exact List.mem_cons_self
    rcases bind_eq_ok hok with ⟨res, hp, hok⟩
    rcases res with ⟨_, acc1⟩
    simp only [uncurry_apply_pair] at hok
    have ⟨_, hacc1_val, hacc1_sorted⟩ := sortedVecMap_try_push_ascending_spec
      id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
      acc hacc cur_k cur_v (fun p hp => hsep p hp (cur_k, cur_v) hcur_drop) hp
    rcases usize_add_one_eq_ok i hlt slice.property with ⟨i1, hi1_eq, hi1_val⟩
    rw [hi1_eq] at hok
    simp only [bind_ok] at hok
    have hsep1 : ∀ p ∈ acc1.entries.val, ∀ q ∈ slice.val.drop i1.val, p.1.val < q.1.val := by
      intro p hp' q hq
      rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
      rw [hi1_val] at hq
      rcases hp' with hp_old | hp_new
      · apply hsep p hp_old q
        rw [List.drop_eq_getElem_cons hlt]
        exact List.mem_cons_of_mem _ hq
      · subst hp_new
        rw [List.mem_iff_getElem] at hq
        rcases hq with ⟨k, hk, hgk⟩
        have hk_lt : i.val + 1 + k < slice.val.length := by simp at hk; omega
        have hq_eq : slice.val[i.val + 1 + k]'hk_lt = q := by
          simpa [List.getElem_drop] using hgk
        rw [← hq_eq]
        have := List.pairwise_iff_getElem.mp hslice i.val (i.val + 1 + k) hlt hk_lt (by omega)
        rw [hcur] at this; exact this
    have ⟨hout_sorted, hout_mem, hout_eval⟩ := add_ref_tail_spec tailFn htail_eq slice hslice
      acc1 hacc1_sorted i1 (by omega) hsep1 hok
    refine ⟨hout_sorted, fun p hp' => ?_, fun x => ?_⟩
    · rcases hout_mem p hp' with hp1 | hp2
      · rw [hacc1_val, List.mem_append, List.mem_singleton] at hp1
        rcases hp1 with hp_old | hp_new
        · exact Or.inl hp_old
        · subst hp_new; exact Or.inr hcur_drop
      · right
        rw [List.drop_eq_getElem_cons hlt]
        exact List.mem_cons_of_mem _ (by simpa [hi1_val] using hp2)
    · rw [hout_eval x, hacc1_val, evalTerms_append, hi1_val, evalTerms_drop_succ slice.val i.val hlt x, hcur]
      simp [evalTerms]
      ring
  · have hnotlt_u : ¬ (i < Slice.len slice) := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hlt
    have hieq : i.val = slice.val.length := by omega
    rw [if_neg hnotlt_u] at hok
    have hout := ok_eq_ok_iff.mp hok
    subst hout
    refine ⟨hacc, fun p hp => Or.inl hp, fun x => ?_⟩
    simp [hieq]
termination_by slice.val.length - i.val
decreasing_by omega

private theorem add_ref_loop0_spec (constant : ℚ)
    (lhs rhs : Slice (id.VariableID × ℚ))
    (hlhs : lhs.val.Pairwise (fun a b => a.1.val < b.1.val))
    (hrhs : rhs.val.Pairwise (fun a b => a.1.val < b.1.val))
    (acc : collections.SortedVecMap id.VariableID ℚ) (hacc : SortedKeys acc)
    (i j : Usize) (hi : i.val ≤ lhs.val.length) (hj : j.val ≤ rhs.val.length)
    (hsepL : ∀ p ∈ acc.entries.val, ∀ q ∈ lhs.val.drop i.val, p.1.val < q.1.val)
    (hsepR : ∀ p ∈ acc.entries.val, ∀ q ∈ rhs.val.drop j.val, p.1.val < q.1.val)
    {out : linear.Linear ℚ}
    (hok : linear.Linear.add_ref_loop0 ratScalar constant lhs rhs acc i j = ok (.Ok out)) :
    SortedKeys out.terms ∧
      ∀ x : Assignment,
        evalLinear out x =
          evalTerms acc.entries.val x + evalTerms (lhs.val.drop i.val) x +
            evalTerms (rhs.val.drop j.val) x + constant := by
  unfold linear.Linear.add_ref_loop0 at hok
  dsimp only at hok
  by_cases hltL : i.val < lhs.val.length
  · have hltL_u : i < Slice.len lhs := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hltL
    rw [if_pos hltL_u] at hok
    by_cases hltR : j.val < rhs.val.length
    · have hltR_u : j < Slice.len rhs := by
        rw [UScalar.lt_equiv, slice_len_val]; exact hltR
      rw [if_pos hltR_u, slice_index_eq_ok lhs i hltL, bind_ok] at hok
      rcases hcurL : lhs.val[i.val]'hltL with ⟨curL_k, curL_v⟩
      rw [hcurL] at hok
      simp only [uncurry_apply_pair] at hok
      rw [slice_index_eq_ok rhs j hltR, bind_ok] at hok
      rcases hcurR : rhs.val[j.val]'hltR with ⟨curR_k, curR_v⟩
      rw [hcurR] at hok
      simp only [uncurry_apply_pair, bind_ok, variableID_raw_id] at hok
      have hcurL_drop : (curL_k, curL_v) ∈ lhs.val.drop i.val := by
        rw [List.drop_eq_getElem_cons hltL, hcurL]; exact List.mem_cons_self
      have hcurR_drop : (curR_k, curR_v) ∈ rhs.val.drop j.val := by
        rw [List.drop_eq_getElem_cons hltR, hcurR]; exact List.mem_cons_self
      by_cases hLR : curL_k.val < curR_k.val
      · have hLR_u : curL_k < curR_k := by simpa [UScalar.lt_equiv] using hLR
        rw [if_pos hLR_u] at hok
        have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst curL_v =
            ok curL_v := coeff_clone_rat curL_v
        rw [hcl, bind_ok] at hok
        rcases bind_eq_ok hok with ⟨res, hp, hok⟩
        rcases res with ⟨_, acc1⟩
        simp only [uncurry_apply_pair] at hok
        have ⟨_, hacc1_val, hacc1_sorted⟩ := sortedVecMap_try_push_ascending_spec
          id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
          acc hacc curL_k curL_v (fun p hp => hsepL p hp (curL_k, curL_v) hcurL_drop) hp
        rcases usize_add_one_eq_ok i hltL lhs.property with ⟨i1, hi1_eq, hi1_val⟩
        rw [hi1_eq] at hok
        simp only [bind_ok] at hok
        have hsepL1 : ∀ p ∈ acc1.entries.val, ∀ q ∈ lhs.val.drop i1.val, p.1.val < q.1.val := by
          intro p hp' q hq
          rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
          rw [hi1_val] at hq
          rcases hp' with hp_old | hp_new
          · exact hsepL p hp_old q (by rw [List.drop_eq_getElem_cons hltL]; exact List.mem_cons_of_mem _ hq)
          · subst hp_new
            rw [List.mem_iff_getElem] at hq
            rcases hq with ⟨k, hk, hgk⟩
            have hk_lt : i.val + 1 + k < lhs.val.length := by simp at hk; omega
            have hq_eq : lhs.val[i.val + 1 + k]'hk_lt = q := by simpa [List.getElem_drop] using hgk
            rw [← hq_eq]
            have := List.pairwise_iff_getElem.mp hlhs i.val (i.val + 1 + k) hltL hk_lt (by omega)
            rw [hcurL] at this; exact this
        have hsepR1 : ∀ p ∈ acc1.entries.val, ∀ q ∈ rhs.val.drop j.val, p.1.val < q.1.val := by
          intro p hp' q hq
          rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
          rcases hp' with hp_old | hp_new
          · exact hsepR p hp_old q hq
          · subst hp_new
            rw [List.mem_iff_getElem] at hq
            rcases hq with ⟨k, hk, hgk⟩
            have hk_lt : j.val + k < rhs.val.length := by simp at hk; omega
            have hq_eq : rhs.val[j.val + k]'hk_lt = q := by simpa [List.getElem_drop] using hgk
            rw [← hq_eq]
            by_cases hk0 : k = 0
            · subst hk0; simp only [Nat.add_zero]; rw [hcurR]; exact hLR
            · have hlt_k := List.pairwise_iff_getElem.mp hrhs j.val (j.val + k) hltR hk_lt (by omega)
              rw [hcurR] at hlt_k
              exact Nat.lt_trans hLR hlt_k
        have ⟨hout_sorted, hout_eval⟩ := add_ref_loop0_spec constant lhs rhs hlhs hrhs
          acc1 hacc1_sorted i1 j (by omega) hj hsepL1 hsepR1 hok
        refine ⟨hout_sorted, fun x => ?_⟩
        rw [hout_eval x, hacc1_val, evalTerms_append, hi1_val, evalTerms_drop_succ lhs.val i.val hltL x, hcurL]
        simp [evalTerms]
        ring
      · have hnotLR_u : ¬ (curL_k < curR_k) := by simpa [UScalar.lt_equiv] using hLR
        rw [if_neg hnotLR_u] at hok
        by_cases hRL : curR_k.val < curL_k.val
        · have hRL_u : curR_k < curL_k := by simpa [UScalar.lt_equiv] using hRL
          rw [if_pos hRL_u] at hok
          have hcl : coefficient.Coefficient.Insts.CoreCloneClone.clone ratScalar.corecloneCloneInst curR_v =
              ok curR_v := coeff_clone_rat curR_v
          rw [hcl, bind_ok] at hok
          rcases bind_eq_ok hok with ⟨res, hp, hok⟩
          rcases res with ⟨_, acc1⟩
          simp only [uncurry_apply_pair] at hok
          have ⟨_, hacc1_val, hacc1_sorted⟩ := sortedVecMap_try_push_ascending_spec
            id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
            acc hacc curR_k curR_v (fun p hp => hsepR p hp (curR_k, curR_v) hcurR_drop) hp
          rcases usize_add_one_eq_ok j hltR rhs.property with ⟨j1, hj1_eq, hj1_val⟩
          rw [hj1_eq] at hok
          simp only [bind_ok] at hok
          have hsepL1 : ∀ p ∈ acc1.entries.val, ∀ q ∈ lhs.val.drop i.val, p.1.val < q.1.val := by
            intro p hp' q hq
            rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
            rcases hp' with hp_old | hp_new
            · exact hsepL p hp_old q hq
            · subst hp_new
              rw [List.mem_iff_getElem] at hq
              rcases hq with ⟨k, hk, hgk⟩
              have hk_lt : i.val + k < lhs.val.length := by simp at hk; omega
              have hq_eq : lhs.val[i.val + k]'hk_lt = q := by simpa [List.getElem_drop] using hgk
              rw [← hq_eq]
              by_cases hk0 : k = 0
              · subst hk0; simp only [Nat.add_zero]; rw [hcurL]; exact hRL
              · have hlt_k := List.pairwise_iff_getElem.mp hlhs i.val (i.val + k) hltL hk_lt (by omega)
                rw [hcurL] at hlt_k
                exact Nat.lt_trans hRL hlt_k
          have hsepR1 : ∀ p ∈ acc1.entries.val, ∀ q ∈ rhs.val.drop j1.val, p.1.val < q.1.val := by
            intro p hp' q hq
            rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
            rw [hj1_val] at hq
            rcases hp' with hp_old | hp_new
            · exact hsepR p hp_old q (by rw [List.drop_eq_getElem_cons hltR]; exact List.mem_cons_of_mem _ hq)
            · subst hp_new
              rw [List.mem_iff_getElem] at hq
              rcases hq with ⟨k, hk, hgk⟩
              have hk_lt : j.val + 1 + k < rhs.val.length := by simp at hk; omega
              have hq_eq : rhs.val[j.val + 1 + k]'hk_lt = q := by simpa [List.getElem_drop] using hgk
              rw [← hq_eq]
              have := List.pairwise_iff_getElem.mp hrhs j.val (j.val + 1 + k) hltR hk_lt (by omega)
              rw [hcurR] at this; exact this
          have ⟨hout_sorted, hout_eval⟩ := add_ref_loop0_spec constant lhs rhs hlhs hrhs
            acc1 hacc1_sorted i j1 hi (by omega) hsepL1 hsepR1 hok
          refine ⟨hout_sorted, fun x => ?_⟩
          rw [hout_eval x, hacc1_val, evalTerms_append, hj1_val, evalTerms_drop_succ rhs.val j.val hltR x, hcurR]
          simp [evalTerms]
          ring
        · have hnotRL_u : ¬ (curR_k < curL_k) := by simpa [UScalar.lt_equiv] using hRL
          have heq_key : curL_k = curR_k := UScalar.eq_of_val_eq (by omega)
          rw [if_neg hnotRL_u] at hok
          simp only [coeff_add_ref_rat] at hok
          rcases usize_add_one_eq_ok i hltL lhs.property with ⟨i1, hi1_eq, hi1_val⟩
          rcases usize_add_one_eq_ok j hltR rhs.property with ⟨j1, hj1_eq, hj1_val⟩
          by_cases hsum0 : curL_v + curR_v = 0
          · rw [if_pos hsum0] at hok
            simp only [bind_ok, hi1_eq, hj1_eq] at hok
            have hsepL1 : ∀ p ∈ acc.entries.val, ∀ q ∈ lhs.val.drop i1.val, p.1.val < q.1.val := by
              intro p hp' q hq
              exact hsepL p hp' q (by rw [List.drop_eq_getElem_cons hltL]; exact List.mem_cons_of_mem _ (by simpa [hi1_val] using hq))
            have hsepR1 : ∀ p ∈ acc.entries.val, ∀ q ∈ rhs.val.drop j1.val, p.1.val < q.1.val := by
              intro p hp' q hq
              exact hsepR p hp' q (by rw [List.drop_eq_getElem_cons hltR]; exact List.mem_cons_of_mem _ (by simpa [hj1_val] using hq))
            have ⟨hout_sorted, hout_eval⟩ := add_ref_loop0_spec constant lhs rhs hlhs hrhs
              acc hacc i1 j1 (by omega) (by omega) hsepL1 hsepR1 hok
            refine ⟨hout_sorted, fun x => ?_⟩
            rw [hout_eval x, hi1_val, hj1_val, evalTerms_drop_succ lhs.val i.val hltL x,
              evalTerms_drop_succ rhs.val j.val hltR x, hcurL, hcurR, heq_key]
            have hcancel : curL_v * x curR_k + curR_v * x curR_k = 0 := by
              rw [← add_mul, hsum0, zero_mul]
            linarith
          · rw [if_neg hsum0] at hok
            simp only [bind_ok] at hok
            rcases bind_eq_ok hok with ⟨acc1, hinner, hok⟩
            rcases bind_eq_ok hinner with ⟨res, hp, hinner⟩
            rcases res with ⟨_, acc2⟩
            simp only [uncurry_apply_pair] at hinner
            have hacc_eq := ok_eq_ok_iff.mp hinner
            subst hacc_eq
            simp only [hi1_eq, hj1_eq, bind_ok] at hok
            have ⟨_, hacc1_val, hacc1_sorted⟩ := sortedVecMap_try_push_ascending_spec
              id.VariableID.Insts.Ommx_coreIdIdKey variableID_raw_id
              acc hacc curL_k (curL_v + curR_v) (fun p hp => hsepL p hp (curL_k, curL_v) hcurL_drop) hp
            have hsepL1 : ∀ p ∈ acc2.entries.val, ∀ q ∈ lhs.val.drop i1.val, p.1.val < q.1.val := by
              intro p hp' q hq
              rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
              rw [hi1_val] at hq
              rcases hp' with hp_old | hp_new
              · exact hsepL p hp_old q (by rw [List.drop_eq_getElem_cons hltL]; exact List.mem_cons_of_mem _ hq)
              · subst hp_new
                rw [List.mem_iff_getElem] at hq
                rcases hq with ⟨k, hk, hgk⟩
                have hk_lt : i.val + 1 + k < lhs.val.length := by simp at hk; omega
                have hq_eq : lhs.val[i.val + 1 + k]'hk_lt = q := by simpa [List.getElem_drop] using hgk
                rw [← hq_eq]
                have := List.pairwise_iff_getElem.mp hlhs i.val (i.val + 1 + k) hltL hk_lt (by omega)
                rw [hcurL] at this; exact this
            have hsepR1 : ∀ p ∈ acc2.entries.val, ∀ q ∈ rhs.val.drop j1.val, p.1.val < q.1.val := by
              intro p hp' q hq
              rw [hacc1_val, List.mem_append, List.mem_singleton] at hp'
              rw [hj1_val] at hq
              rcases hp' with hp_old | hp_new
              · exact hsepR p hp_old q (by rw [List.drop_eq_getElem_cons hltR]; exact List.mem_cons_of_mem _ hq)
              · subst hp_new
                rw [List.mem_iff_getElem] at hq
                rcases hq with ⟨k, hk, hgk⟩
                have hk_lt : j.val + 1 + k < rhs.val.length := by simp at hk; omega
                have hq_eq : rhs.val[j.val + 1 + k]'hk_lt = q := by simpa [List.getElem_drop] using hgk
                rw [← hq_eq]
                change curL_k.val < _
                rw [heq_key]
                have := List.pairwise_iff_getElem.mp hrhs j.val (j.val + 1 + k) hltR hk_lt (by omega)
                rw [hcurR] at this; exact this
            have ⟨hout_sorted, hout_eval⟩ := add_ref_loop0_spec constant lhs rhs hlhs hrhs
              acc2 hacc1_sorted i1 j1 (by omega) (by omega) hsepL1 hsepR1 hok
            refine ⟨hout_sorted, fun x => ?_⟩
            rw [hout_eval x, hacc1_val, evalTerms_append, hi1_val, hj1_val,
              evalTerms_drop_succ lhs.val i.val hltL x,
              evalTerms_drop_succ rhs.val j.val hltR x, hcurL, hcurR, heq_key]
            simp [evalTerms]
            ring
    · have hnotltR_u : ¬ (j < Slice.len rhs) := by
        rw [UScalar.lt_equiv, slice_len_val]; exact hltR
      have hjeq : j.val = rhs.val.length := by omega
      rw [if_neg hnotltR_u] at hok
      rcases bind_eq_ok hok with ⟨m1, hl0, hok⟩
      rcases bind_eq_ok hok with ⟨m2, hl1, hok⟩
      have hr := ok_eq_ok_iff.mp hok
      injection hr with hout
      subst hout
      have ⟨hm1_sorted, _, hm1_eval⟩ := add_ref_tail_spec
        (linear.Linear.add_ref_loop0_loop0 ratScalar)
        (fun s m k => by conv_lhs => unfold linear.Linear.add_ref_loop0_loop0)
        lhs hlhs acc hacc i hi hsepL hl0
      have ⟨hm2_sorted, _, hm2_eval⟩ := add_ref_tail_spec
        (linear.Linear.add_ref_loop0_loop1 ratScalar)
        (fun s m k => by conv_lhs => unfold linear.Linear.add_ref_loop0_loop1)
        rhs hrhs m1 hm1_sorted j hj (by simp [hjeq]) hl1
      refine ⟨hm2_sorted, fun x => ?_⟩
      rw [evalLinear_eq, hm2_eval x, hm1_eval x]
  · have hnotltL_u : ¬ (i < Slice.len lhs) := by
      rw [UScalar.lt_equiv, slice_len_val]; exact hltL
    have hieq : i.val = lhs.val.length := by omega
    rw [if_neg hnotltL_u] at hok
    rcases bind_eq_ok hok with ⟨m1, hl2, hok⟩
    rcases bind_eq_ok hok with ⟨m2, hl3, hok⟩
    have hr := ok_eq_ok_iff.mp hok
    injection hr with hout
    subst hout
    have ⟨hm1_sorted, hm1_mem, hm1_eval⟩ := add_ref_tail_spec
      (linear.Linear.add_ref_loop0_loop2 ratScalar)
      (fun s m k => by conv_lhs => unfold linear.Linear.add_ref_loop0_loop2)
      lhs hlhs acc hacc i hi (by simp [hieq]) hl2
    have hsepR_m1 : ∀ p ∈ m1.entries.val, ∀ q ∈ rhs.val.drop j.val, p.1.val < q.1.val := by
      intro p hp q hq
      rcases hm1_mem p hp with hp_acc | hp_l
      · exact hsepR p hp_acc q hq
      · simp [hieq] at hp_l
    have ⟨hm2_sorted, _, hm2_eval⟩ := add_ref_tail_spec
      (linear.Linear.add_ref_loop0_loop3 ratScalar)
      (fun s m k => by conv_lhs => unfold linear.Linear.add_ref_loop0_loop3)
      rhs hrhs m1 hm1_sorted j hj hsepR_m1 hl3
    refine ⟨hm2_sorted, fun x => ?_⟩
    rw [evalLinear_eq, hm2_eval x, hm1_eval x]
termination_by (lhs.val.length - i.val) + (rhs.val.length - j.val)
decreasing_by all_goals omega

theorem linear_add_ref_spec (lhs rhs : linear.Linear ℚ)
    (hl : SortedKeys lhs.terms) (hr : SortedKeys rhs.terms)
    {out : linear.Linear ℚ}
    (hok : linear.Linear.add_ref ratScalar lhs rhs = ok (.Ok out)) :
    SortedKeys out.terms ∧
      ∀ x : Assignment, evalLinear out x = evalLinear lhs x + evalLinear rhs x := by
  unfold linear.Linear.add_ref collections.SortedVecMap.as_slice collections.SortedVecMap.new at hok
  simp only [ratScalar_add_ref, ratScalar_is_finite, ↓reduceIte, bind_ok] at hok
  have hsorted0 : SortedKeys ({ entries := alloc.vec.Vec.new (id.VariableID × ℚ) } :
      collections.SortedVecMap Std.U64 ℚ) := by simp [SortedKeys, alloc.vec.Vec.new]
  have ⟨hout_sorted, hout_eval⟩ := add_ref_loop0_spec (lhs.constant + rhs.constant)
    lhs.terms.entries.deref rhs.terms.entries.deref
    (by simpa [SortedKeys, alloc.vec.Vec.deref] using hl)
    (by simpa [SortedKeys, alloc.vec.Vec.deref] using hr)
    _ hsorted0 0#usize 0#usize (Nat.zero_le _) (Nat.zero_le _)
    (by simp [alloc.vec.Vec.new]) (by simp [alloc.vec.Vec.new]) hok
  refine ⟨hout_sorted, fun x => ?_⟩
  have h := hout_eval x
  simp [evalLinear_eq, alloc.vec.Vec.new, alloc.vec.Vec.deref] at h ⊢
  linarith

end OmmxCore.Proofs
