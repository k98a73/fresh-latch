-- Spec for `stock_addition_fits`, checked by the Anneal CI job (.github/workflows/anneal.yml); the job reported VERIFIED (SCOPED) on the PR head, receipt not yet reviewed.
-- Written from the Profile v1 `Specs` pattern in the Anneal clone (trusted/cargo-anneal/src/init.rs
-- cargo_spec_lean, and tests/corpora/scalar_specs/signed_i32_id/Spec.lean).
module
prelude
public import Trusted.MirSemantics

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

/-- `stock_addition_fits(stock, held, quantity)` returns
`stock + held + quantity <= 2147483647` over the integers.
The arguments are signed 32-bit scalars (`i32`, signed flag `true`). -/
def specs : Specs where
  safety := fun _ _ => True
  property := fun program =>
    ∃ body, program.bodies = [body] ∧
      ∀ stock held quantity : BitVec 128,
        truncateBits .i32 stock = stock →
        truncateBits .i32 held = held →
        truncateBits .i32 quantity = quantity →
        Behavior (entryProgForBody program 0)
          { args := [.scalar ⟨.i32, true, stock⟩,
                     .scalar ⟨.i32, true, held⟩,
                     .scalar ⟨.i32, true, quantity⟩] }
          (.returned ⟨.bool
            (decide (decodeScalar ⟨.i32, true, stock⟩ +
                     decodeScalar ⟨.i32, true, held⟩ +
                     decodeScalar ⟨.i32, true, quantity⟩ ≤ 2147483647)), ⟨[]⟩⟩)

end Spec

end
