# Product and verification

## Product contract

fresh-latch sells food products first-come-first-served. Its correctness invariant: held plus confirmed quantities never exceed stock. The canonical domain model and settled decisions live in `GLOSSARY.md`, `docs/adr/`, and the Linear spec (K98-45) with implementation tickets K98-46–56; treat those as the source of truth for specifics.

Scope boundaries — don't expand without explicit instruction:

- API-only. The starter's Inertia/React files are scaffold residue; verify behavior with curl and k6.
- Guest checkout by email only; no buyer authentication.
- Mock payment and mock order email (log only); no real payment or mail delivery.
- Multi-product orders allocate all-or-nothing; each product has a per-order quantity cap.
- Checkout holds stock, mock payment confirms it, unpaid expiry releases it; admin APIs are API-key protected.
- Maintain an OpenAPI specification for the public and admin APIs.

## Verification

The public deliverable is the GitHub repository, README, OpenAPI specification, and a verification report proving the no-overselling invariant under k6 load. Scenario and staging details live in the tickets.

### Anneal model of the Stock Addition limit

[`verification/anneal/`](../../verification/anneal/) holds a standalone Anneal model. It states, over mathematical integers, that `stock_addition_fits(stock, held, quantity)` returns `stock + held + quantity <= i32::MAX`, which is the predicate `src/http/handlers/product_stock.rs` checks in SQL.

What this does and does not show:

- It is a model, not a proof about production. Anneal checks only the pure Rust function in `verification/anneal/src/lib.rs` against the Lean spec in `proof/Spec.lean`. It is not linked to the handler, the SQL predicate, PostgreSQL, the `products.stock` type, or concurrency. The concurrency model is the TLA+ check in `.agents/skills/verify-stock-addition-formally`.
- Anneal's toolchain is x86-64 Linux glibc only. It runs in the `Anneal` GitHub Actions workflow (`.github/workflows/anneal.yml`), not on macOS. Run `cargo anneal verify` only on that runner or a comparable Linux host.
- `proof/Proof.lean` holds a proof of `stock_addition_fits`. On the PR head, the Anneal job passed, and the verification card in its log reported `VERIFIED (SCOPED)` with `0 sorry`. Anneal is Stage 0 ALPHA (experimental, pointer-free MIR semantics). Its trusted base has four assumptions: faithful compiler capture, the experimental MIR semantics, the Lean kernel and admitted foundation, and an intact compiler and verification environment. The card's Deferred items are complete review-surface reporting and source-to-deployed-binary correspondence. Do not describe the model as proven. The accurate claim is that the alpha Anneal checker mechanically verified in CI that `stock_addition_fits` meets `proof/Spec.lean`.
- The crate has no dependencies and is not a member of the application workspace. Root `cargo build`, `cargo test`, and `cargo clippy` do not compile it.
- Run the crate's own unit tests with `cd verification/anneal && cargo test`.
