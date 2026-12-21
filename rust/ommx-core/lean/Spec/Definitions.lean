import Aeneas
import Extracted.Types

/-!
# Human-Reviewed Definitions (Scaffold)

Minimal placeholder verifying that `Spec` compiles against `Aeneas` and
`Extracted.Types`. Full mathematical definitions and target theorem statements
are populated in the next commit.
-/

namespace OmmxCore.Spec

open Aeneas.Std Result

/-- Placeholder exact-rational `Clone` dictionary over `ℚ`. -/
def ratClone : core.clone.Clone ℚ where
  clone q := ok q

end OmmxCore.Spec
