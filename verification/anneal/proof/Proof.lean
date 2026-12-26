-- PLACEHOLDER, NOT A PROOF. This is the `cargo anneal init` starter stub
-- (trusted/cargo-anneal/src/init.rs cargo_proof_lean), copied unchanged. It contains
-- `exact ?_` and will fail verification until a real proof of
-- `stock_addition_fits` against `Captured.program` is written and checked.
-- Do not treat a failure here as a pass. Use `cargo anneal verify --artifacts`
-- to inspect the captured MIR when writing the proof.
module
prelude
public import Expected
import Anneal.MirWp

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

-- Replace the placeholder hole below with `bodyVerified_of_safe` / `Anneal.MirWp`
-- proofs for each captured body in `Captured.program.bodies`.
-- Run `cargo anneal skill --example` or `cargo anneal init --standalone`
-- to inspect a complete worked proof.
public theorem verify : Expected.claim := by
  -- The two `?_` goals below are the real proof obligations (BodyVerified for the one
  -- captured body, and the Behavior property). They are intentionally left open here:
  -- the proof has not been written or checked yet.
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, ?_⟩

end Proof
