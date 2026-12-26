# AGENTS.md

fresh-latch is a food sales API that demonstrates no overselling under concurrent first-come-first-served purchases. Held plus confirmed quantities must never exceed stock.

## Task guides

Read the relevant guides before starting work in the listed areas. Repository skills live in `.agents/skills/`.

| Work | Guide |
| --- | --- |
| Plan, implement, or review code changes | [Engineering guidelines](docs/agents/engineering.md) |
| Change product behavior, API contracts, or scope, or verify the no-overselling invariant | [Product and verification](docs/agents/product.md) |
| Work with domain concepts or ADRs | [Domain documentation](docs/agents/domain.md) |
| Work with Linear issues or specs | [Issue tracker](docs/agents/issue-tracker.md) |
| Write backend code or upgrade Laravel Rust | [Laravel Rust implementation](docs/agents/laravel-rust.md) |
| Write or edit tests | [Testing](docs/agents/testing.md) |
| Run the app, verify changes, or work on CI or deployment | [Development and CI/CD](docs/agents/development.md) |

## Keeping documentation in sync

When a change touches code or configuration, check in the same work whether these documents also need updating, and update them if so. If none is affected, change nothing.

| Change | Documents to check |
| --- | --- |
| Routes, request or response shapes, or error responses | [docs/api.md](docs/api.md), [openapi.yaml](openapi.yaml), and the feature list in [README.md](README.md) |
| Migrations, models, or stock and order logic | [docs/design.md](docs/design.md) |
| Environment variables, setup steps, or Git hooks | [docs/setup.md](docs/setup.md) and [.env.example](.env.example) |
| CI/CD, Cloud Run, Cloud Scheduler, or monitoring | [docs/deployment.md](docs/deployment.md) and the diagrams in [docs/architecture/](docs/architecture/) |
| Tests, k6, TLA+, or Anneal | [docs/verification.md](docs/verification.md), [k6/README.md](k6/README.md), and the skills in [.agents/skills/](.agents/skills/) |

In your completion report, name the documents you updated, or state that none needed updating.

## Asking the user questions

When you ask the user a question that involves a choice:

- **Always present explicit options** — never an open-ended "what should I do?".
- **Always include exactly one recommended option**, marked clearly as the recommendation.
- Keep the option list short (two to four options). Put the recommended option first.
- If there is genuinely no choice to make, state what you are doing and why.

## Git workflow

- **Before the first file edit for an implementation task**, run `git branch --show-current` and confirm the checkout is on the task branch. If it prints `main` or nothing (detached HEAD), keep the work read-only until the user approves switching to a task branch. Verify the active branch again after switching.
- **Ask the user before every state-changing Git operation** — creating a branch, `git commit`, `git push`, PR creation/merge, merge, rebase, and reset all require explicit confirmation first; state the exact command and wait for approval. Read-only inspection needs no confirmation.
- Never create a branch unless the user explicitly asks for one.
- Before a state-changing Git operation or drafting a PR body, read the [Git workflow guide](docs/agents/git-workflow.md).
- When you propose or create a task branch name, derive it from the guide's `<prefix>/<issue-id>-<description>` convention. Do not copy Linear's `gitBranchName` literally — it often contains spaces, uppercase letters, or non-ASCII characters.

## Closing out a Linear ticket

A ticket is not done when the code works — it is done when Linear reflects it. Before telling the user that a ticket is implemented or moving it to a completed workflow state:

- **Check off** every verified acceptance criterion in the issue description (`[x]`). Never leave a box unchecked for work you verified.
- **Post** a Linear comment describing what changed, where (branch/commit or PR URL), and the verification evidence (tests, gates).
- **Ask** the user before moving the issue to a completed workflow state.

## Recording work in docs/articles

When work hits a snag, fails, or requires non-obvious troubleshooting, record it in `docs/articles/` as raw material for future technical articles. Follow the template at [docs/articles/_template.md](docs/articles/_template.md): one file per service/tool named after it (no dates), topics appended as `##` sections. Never include secrets, account emails, project IDs, or tokens.

## Rust build artifact cleanup

Rust build artifacts can consume multiple gigabytes. When disk space is constrained, when switching tasks, or before ending a session after unusually large build or test runs, inspect the sizes of `target/`, `~/.cargo/build/laravel-rust`, and `~/.cargo/registry` and clean up regenerable artifacts as needed.

- You may run `cargo clean` from the repository without asking when the local build outputs are no longer needed. These artifacts can be rebuilt.
- Prefer `cargo clean` over manual deletion. Do not use `rm -rf` for Rust artifacts unless `cargo clean` cannot remove the specific stale artifact; explain the exact target and ask before manual deletion.
- `~/.cargo/build/laravel-rust` is shared state outside the repository. Do not delete it without explicit user approval, even if it is large.
- Do not clean artifacts while another build, test run, or agent session may be using them. After cleanup, tell the user what was removed and how much space was reclaimed.

## Environment and secrets

`.env` is local-only and may contain secrets. Never print or commit secret values; use `.env.example` when documenting or changing the expected environment shape.
