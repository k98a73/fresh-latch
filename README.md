# fresh-latch
A concurrency-safe food ordering API that prevents overselling.

## Development checks

Install the Rust checks and Betterleaks 1.10.1, then enable the Git hooks once per clone.
The `go install` command requires Go 1.26 or later. Make sure the directory where
Go installs binaries is on `PATH`.

```sh
rustup component add rustfmt clippy
go install github.com/betterleaks/betterleaks@v1.10.1
git config --local core.hooksPath .githooks
```

- Run `cargo fmt` to format the Rust workspace. `pre-commit` checks its formatting,
  checks the staged diff for whitespace errors, and scans staged changes with Betterleaks.
- `pre-push` runs `cargo clippy --all-targets -- -D warnings` on the working tree and
  scans the commit history reachable from the refs being pushed with Betterleaks.
- GitHub Actions runs rustfmt, Clippy, the tests with PostgreSQL, and Betterleaks
  against the checked-out commit's history. Betterleaks redacts any secrets it reports.
