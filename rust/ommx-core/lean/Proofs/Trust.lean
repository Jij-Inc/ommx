import Lean
import Spec.Theorems
import Proofs.Transform
import Proofs.Examples

/-!
# Elaboration-Time Trust Audit for `OmmxCoreProof`

Machine-checks three trust invariants whenever `Proofs.Trust` is built:
1. `Spec.Definitions` does NOT transitively import any `Proofs.*` or `OMMXProof.*` module.
2. No custom `axiom` is declared anywhere in `Extracted.*`, `Spec.*`, or `Proofs.*`.
3. Every theorem in `Spec.Theorems` depends ONLY on Lean's three standard logical
   axioms (`propext`, `Classical.choice`, `Quot.sound`) — zero `sorryAx`,
   zero `Lean.ofReduceBool`, zero custom axioms.
-/

open Lean Elab Command

namespace OmmxCore.TrustAudit

private def allowedAxioms : List Name :=
  [`propext, `Classical.choice, `Quot.sound]

private def isProjectModule (modName : String) : Bool :=
  modName == "Extracted" || modName.startsWith "Extracted." ||
  modName == "Spec" || modName.startsWith "Spec." ||
  modName == "Proofs" || modName.startsWith "Proofs."

private def isForbiddenSpecDefDep (modName : String) : Bool :=
  modName == "Proofs" || modName.startsWith "Proofs." ||
  modName == "OMMXProof" || modName.startsWith "OMMXProof."

private partial def collectTransitiveImports (env : Environment)
    (queue : List Name) (visited : Std.HashSet Name) : Std.HashSet Name :=
  match queue with
  | [] => visited
  | m :: rest =>
    if visited.contains m then
      collectTransitiveImports env rest visited
    else
      let visited' := visited.insert m
      match env.getModuleIdx? m with
      | none => collectTransitiveImports env rest visited'
      | some idx =>
        let modData := env.header.moduleData[idx.toNat]!
        let next := modData.imports.toList.map (·.module)
        collectTransitiveImports env (next ++ rest) visited'

private def auditSpecDefinitionsIsolation (env : Environment) : CommandElabM Unit := do
  let some _ := env.getModuleIdx? `Spec.Definitions
    | throwError "Trust audit failed: module `Spec.Definitions` not found in environment"
  let deps := collectTransitiveImports env [`Spec.Definitions] {}
  let forbidden := deps.toList.filter (fun m => isForbiddenSpecDefDep m.toString)
  unless forbidden.isEmpty do
    throwError "Trust audit failed: `Spec.Definitions` transitively imports forbidden modules: {forbidden}"

private def auditNoProjectAxioms (env : Environment) : CommandElabM Unit := do
  let bad ← env.constants.foldM (init := (#[] : Array Name)) (fun acc declName info => do
    match (env.getModuleIdxFor? declName).bind (env.header.modules[·]?) with
    | some hdr =>
      if isProjectModule hdr.module.toString then
        match info with
        | .axiomInfo _ => return acc.push declName
        | _ => return acc
      else
        return acc
    | none => return acc)
  unless bad.isEmpty do
    throwError "Trust audit failed: project-defined axioms found: {bad.toList}"

private def expectedSpecTheorems : List Name :=
  [ `OmmxCore.Spec.bound_contains_correct,
    `OmmxCore.Spec.bound_add_ref_sound,
    `OmmxCore.Spec.bound_scale_ref_sound,
    `OmmxCore.Spec.linear_evaluate_correct,
    `OmmxCore.Spec.linear_evaluate_bound_sound,
    `OmmxCore.Spec.convert_indicator_error_atomic,
    `OmmxCore.Spec.convert_indicator_rejects_semi_kind,
    `OmmxCore.Spec.convert_indicator_sound,
    `OmmxCore.Spec.plan_reify_one_hot_view_sound,
    `OmmxCore.Spec.reify_promote_one_hot_observable_sound,
    `OmmxCore.Spec.reify_promote_one_hot_transform_sound,
    `OmmxCore.Spec.reify_promote_one_hot_infeasible_honest,
    `OmmxCore.Spec.plan_reify_sos1_view_sound,
    `OmmxCore.Spec.reify_promote_sos1_observable_sound,
    `OmmxCore.Spec.reify_promote_sos1_transform_sound,
    `OmmxCore.Spec.reify_promote_sos1_infeasible_honest,
    `OmmxCore.Spec.one_hot_propagate_sound,
    `OmmxCore.Spec.sos1_propagate_sound,
    `OmmxCore.Spec.is_one_hot_determined_sound,
    `OmmxCore.Spec.is_sos1_determined_sound,
    `OmmxCore.Spec.convert_indicator_preserves_wellFormed,
    `OmmxCore.Spec.reify_promote_one_hot_preserves_wellFormed,
    `OmmxCore.Spec.reify_promote_sos1_preserves_wellFormed ]

private def auditSpecTheoremAxioms (env : Environment) : CommandElabM Unit := do
  let some thmsIdx := env.getModuleIdx? `Spec.Theorems
    | throwError "Trust audit failed: module `Spec.Theorems` not found in environment"
  -- Verify every expected theorem exists in `Spec.Theorems`.
  for decl in expectedSpecTheorems do
    unless env.contains decl do
      throwError "Trust audit failed: expected theorem `{decl}` missing from `Spec.Theorems`"
  -- Audit every theorem declared in `Spec.Theorems`.
  let auditedCount ← env.constants.foldM (init := (0 : Nat)) (fun count declName info => do
    if env.getModuleIdxFor? declName == some thmsIdx then
      match info with
      | .thmInfo _ =>
        let axioms ← Lean.collectAxioms declName
        let disallowed := axioms.toList.filter (fun ax => !allowedAxioms.contains ax)
        unless disallowed.isEmpty do
          throwError "Trust audit failed: theorem `{declName}` depends on disallowed axioms: {disallowed}"
        return count + 1
      | _ => return count
    else
      return count)
  if auditedCount < expectedSpecTheorems.length then
    throwError "Trust audit failed: audited only {auditedCount} theorems in `Spec.Theorems` (expected ≥ {expectedSpecTheorems.length})"
  -- Also audit the `OMMXProof.Instance.Transform` bridge theorem in `Proofs.Transform`.
  let bridgeDecl := `OmmxCore.Proofs.coreTransform_to_ommxProof_transform
  unless env.contains bridgeDecl do
    throwError "Trust audit failed: bridge theorem `{bridgeDecl}` missing"
  let bridgeAxioms ← Lean.collectAxioms bridgeDecl
  let badBridge := bridgeAxioms.toList.filter (fun ax => !allowedAxioms.contains ax)
  unless badBridge.isEmpty do
    throwError "Trust audit failed: bridge theorem `{bridgeDecl}` depends on disallowed axioms: {badBridge}"

private def expectedExampleTheorems : List Name :=
  [ `OmmxCore.Proofs.Examples.ex1_wellFormed,
    `OmmxCore.Proofs.Examples.ex1_feasible,
    `OmmxCore.Proofs.Examples.ex1_reify_promoted,
    `OmmxCore.Proofs.Examples.ex1_chained_wellFormed_and_sound,
    `OmmxCore.Proofs.Examples.ex2_wellFormed,
    `OmmxCore.Proofs.Examples.ex2_feasible_with_semi_bystander,
    `OmmxCore.Proofs.Examples.ex2_reify_promoted_and_sound,
    `OmmxCore.Proofs.Examples.ex3_viewConsistent,
    `OmmxCore.Proofs.Examples.ex3_host_reports_nonbinary_dependent,
    `OmmxCore.Proofs.Examples.ex3_wellFormed,
    `OmmxCore.Proofs.Examples.ex3_plan_and_view_sound,
    `OmmxCore.Proofs.Examples.ex4_ommxProof_transform_bridge,
    `OmmxCore.Proofs.Examples.ex5_wellFormed,
    `OmmxCore.Proofs.Examples.ex5_feasible_and_fixed_nonempty,
    `OmmxCore.Proofs.Examples.ex5_reify_derived_fix_determined_and_host_sound,
    `OmmxCore.Proofs.Examples.ex6_wellFormed,
    `OmmxCore.Proofs.Examples.ex6_reify_infeasible_and_honest ]

private def auditExamplesAxioms (env : Environment) : CommandElabM Unit := do
  let some exIdx := env.getModuleIdx? `Proofs.Examples
    | throwError "Trust audit failed: module `Proofs.Examples` not found in environment"
  for decl in expectedExampleTheorems do
    unless env.contains decl do
      throwError "Trust audit failed: expected example witness `{decl}` missing from `Proofs.Examples`"
  let auditedCount ← env.constants.foldM (init := (0 : Nat)) (fun count declName info => do
    if env.getModuleIdxFor? declName == some exIdx then
      match info with
      | .thmInfo _ =>
        let axioms ← Lean.collectAxioms declName
        let disallowed := axioms.toList.filter (fun ax => !allowedAxioms.contains ax)
        unless disallowed.isEmpty do
          throwError "Trust audit failed: example theorem `{declName}` depends on disallowed axioms: {disallowed}"
        return count + 1
      | _ => return count
    else
      return count)
  if auditedCount < expectedExampleTheorems.length then
    throwError "Trust audit failed: audited only {auditedCount} theorems in `Proofs.Examples` (expected ≥ {expectedExampleTheorems.length})"

elab "#audit_ommx_core_trust" : command => do
  let env ← getEnv
  auditSpecDefinitionsIsolation env
  auditNoProjectAxioms env
  auditSpecTheoremAxioms env
  auditExamplesAxioms env

#audit_ommx_core_trust

end OmmxCore.TrustAudit
