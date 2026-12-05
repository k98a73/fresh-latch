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
