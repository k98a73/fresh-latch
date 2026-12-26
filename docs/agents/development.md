# Development and CI/CD

## Stack and commands

Target stack: Rust 2024, `laravel-rust` 0.2, PostgreSQL, Cloud Run, Cloud Run Jobs (migrations), Cloud Scheduler, k6, and OpenAPI. Use Supabase PostgreSQL (Tokyo region) as a normal PostgreSQL database.

Useful commands:

- `npm run dev` — run the server, queue worker, and Vite dev server in parallel
- `cargo run` — run the application server
- `cargo run --quiet -- queue:work` — run the queue worker
- `cargo test` — run the Rust test suite; tests use `.env.testing` or `.env` and refresh the test database
- `cargo fmt --check` — check Rust formatting
- `cargo clippy --all-targets -- -D warnings` — lint Rust with warnings denied
- `cargo deny check` — check dependency advisories, licenses, bans, and sources (needs `cargo-deny` installed; CI runs it in the `Rust` job)
- `npm run types:check` — TypeScript typecheck for the current starter scaffold
- `npm run check` — Vite Plus lint/format check for the current starter scaffold
- `npm run build` — production frontend build for the current starter scaffold

## Quality gates and CI/CD

The CI/CD target is GitHub Actions running the test suite and deploying automatically to Cloud Run. Cloud Scheduler calls `POST /internal/expired-holds/release` on the service every minute, authenticated by `SCHEDULER_KEY`; a Cloud Run Job is not used because its one-minute billing minimum exceeds the free tier. When changing CI or deployment, move the workflow toward that target rather than treating the starter workflow as the product design.

The `changes` job in `.github/workflows/ci.yml` skips the Rust jobs, the release image build, and Deploy when every changed file is Markdown outside `src/`, `tests/`, `database/`, `supabase/`, `storage/`, `.github/`, and `.cargo/`. Betterleaks still runs on pull requests. Deploy compares against the newest main commit that has a successful `production/deployed` commit status, which the deploy job writes only after a real deploy, so a skipped docs-only push never leaves code undeployed. Unknown bases or API failures run everything.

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
