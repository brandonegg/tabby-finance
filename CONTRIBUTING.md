# Contributing

## Branches and pull requests

- Branch from `main`; keep pull requests focused on one change.
- Every pull request must pass CI (format, Clippy with `-D warnings`, tests)
  before merge. CI runs on pull requests targeting `main`.
- Follow the API conventions in [`docs/conventions.md`](docs/conventions.md).
  If a change needs to alter a convention, update that document in the same
  pull request.

## Local checks

```sh
cd api
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
```

A pre-commit hook runs the format and Clippy checks. Enable it once per
clone:

```sh
git config core.hooksPath .githooks
```
