# AGENTS.md

Behavioral guidelines to reduce common LLM coding mistakes. Merge with project-specific instructions as needed.

**Tradeoff:** These guidelines bias toward caution over speed. For trivial tasks, use judgment.

## 1. Think Before Coding

**Don't assume. Don't hide confusion. Surface tradeoffs.**

Before implementing:

- State your assumptions explicitly. If uncertain, ask.
- If multiple interpretations exist, present them - don't pick silently.
- If a simpler approach exists, say so. Push back when warranted.
- If something is unclear, stop. Name what's confusing. Ask.

## 2. Simplicity First

**Minimum code that solves the problem. Nothing speculative.**

- No features beyond what was asked.
- No abstractions for single-use code.
- No "flexibility" or "configurability" that wasn't requested.
- No error handling for impossible scenarios.
- If you write 200 lines and it could be 50, rewrite it.

Ask yourself: "Would a senior engineer say this is overcomplicated?" If yes, simplify.

## 3. Surgical Changes

**Touch only what you must. Clean up only your own mess.**

When editing existing code:

- Don't "improve" adjacent code, comments, or formatting.
- Don't refactor things that aren't broken.
- Match existing style, even if you'd do it differently.
- If you notice unrelated dead code, mention it - don't delete it.

When your changes create orphans:

- Remove imports/variables/functions that YOUR changes made unused.
- Don't remove pre-existing dead code unless asked.

The test: Every changed line should trace directly to the user's request.

## 4. Goal-Driven Execution

**Define success criteria. Loop until verified.**

Transform tasks into verifiable goals:

- "Add validation" → "Write tests for invalid inputs, then make them pass"
- "Fix the bug" → "Write a test that reproduces it, then make it pass"
- "Refactor X" → "Ensure tests pass before and after"

For multi-step tasks, state a brief plan:

```
1. [Step] → verify: [check]
2. [Step] → verify: [check]
3. [Step] → verify: [check]
```

Strong success criteria let you loop independently. Weak criteria ("make it work") require constant clarification.

---

**These guidelines are working if:** fewer unnecessary changes in diffs, fewer rewrites due to overcomplication, and clarifying questions come before implementation rather than after mistakes.

<!-- The guidelines above are the CLAUDE.md from
     https://github.com/multica-ai/andrej-karpathy-skills , reproduced
     verbatim (only this file's title line differs). Everything below is
     project-specific to fresh-latch. -->

---

# Project: fresh-latch

fresh-latch is a technical-validation portfolio project: a food online-sales API that demonstrates no overselling under concurrent first-come-first-served purchases.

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

## Stack and commands

Target stack: Rust 2024, `laravel-rust` 0.2, PostgreSQL, Cloud Run, Cloud Run Jobs, Cloud Scheduler, k6, and OpenAPI. Use Supabase PostgreSQL (Tokyo region) as a normal PostgreSQL database.

Useful commands:

- `npm run dev` — run the server, queue worker, and Vite dev server in parallel
- `cargo run` — run the application server
- `cargo run --quiet -- queue:work` — run the queue worker
- `cargo test` — run the Rust test suite; tests use `.env.testing` or `.env` and refresh the test database
- `cargo fmt --check` — check Rust formatting
- `cargo clippy --all-targets -- -D warnings` — lint Rust with warnings denied
- `npm run types:check` — TypeScript typecheck for the current starter scaffold
- `npm run check` — Vite Plus lint/format check for the current starter scaffold
- `npm run build` — production frontend build for the current starter scaffold

## Laravel for Rust implementation

Before writing backend code, read `.agents/skills/writing-laravel-rust-apps/SKILL.md`. Consult the installed framework documentation for the exact `laravel-rust` version via `.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh`; never guess framework APIs from Laravel PHP or another Rust framework.

Read the matching skill before these kinds of work:

| Work | Skill |
| --- | --- |
| Authentication, authorization, guards, policies | `.agents/skills/auth-and-authorization/SKILL.md` |
| Models, relationships, migrations, queries, factories | `.agents/skills/database-and-models/SKILL.md` |
| Starter Inertia/React scaffold under `resources/` | `.agents/skills/inertia-frontend/SKILL.md` |
| Jobs, workflows, events, listeners, scheduling | `.agents/skills/queues-and-workflows/SKILL.md` |
| Tests under `tests/` | `.agents/skills/testing-laravel-rust-apps/SKILL.md` |
| Request/input validation | `.agents/skills/validation-and-input/SKILL.md` |
| `laravel-rust` upgrades | `.agents/skills/upgrading-laravel-rust/SKILL.md` |

## Testing

Test approach and strategy rules live in `docs/agents/testing.md`. Read it before writing or editing tests.

## Agent skills

This repo carries agent skills in `.agents/skills/`.

Per-repo configuration for the engineering skills lives in `docs/agents/`. Read the matching document before using one of these workflows:

### Issue tracker

Issues and specs are tracked in the Linear project Freshlatch. See `docs/agents/issue-tracker.md`.

### Domain docs

Domain docs use a single-context layout (`GLOSSARY.md` and `docs/adr/` at the repo root). See `docs/agents/domain.md`.

## Asking the user questions

When you ask the user a question that involves a choice:

- **Always present explicit options** — never an open-ended "what should I do?".
- **Always include exactly one recommended option**, marked clearly as the recommendation.
- Keep the option list short (two to four options). Put the recommended option first.
- If there is genuinely no choice to make, state what you are doing and why.

## Git workflow

- **Ask the user before every state-changing Git operation** — creating a branch, `git commit`, `git push`, PR creation/merge, merge, rebase, and reset all require explicit confirmation first; state the exact command and wait for approval. Read-only inspection needs no confirmation.
- Never create a branch unless the user explicitly asks for one.
- When committing, read `.agents/skills/commit/SKILL.md`.
- When writing a PR body, read `.agents/skills/pr/SKILL.md`.

## Quality gates and CI/CD

The CI/CD target is GitHub Actions running the test suite and deploying automatically to Cloud Run. Cloud Scheduler and Cloud Run Jobs run the periodic expired-hold release batch. When changing CI or deployment, move the workflow toward that target rather than treating the starter workflow as the product design.

Keep the applicable local gates green before handing work back:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
npm run types:check
npm run check
npm run build
```

Never weaken a lint rule, typecheck setting, hook, or CI gate to make a failure go away. Do not bypass hooks with `--no-verify`; fix the cause instead.

## Environment and secrets

`.env` is local-only and may contain secrets. Never print or commit secret values; use `.env.example` when documenting or changing the expected environment shape.
