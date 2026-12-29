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
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
```

The `.githooks/pre-commit` hook runs the format and Clippy checks, and the
`.githooks/commit-msg` hook validates the commit message (see below). Enable
both once per clone:

```sh
git config core.hooksPath .githooks
```

## Commit messages

Commit messages must follow the
[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
format:

```text
<type>[optional scope]: <description>
```

- `<type>` is one of `feat`, `fix`, `docs`, `style`, `refactor`, `perf`,
  `test`, `build`, `ci`, `chore`, or `revert`.
- The header is 72 characters or fewer.
- Add `!` after the scope for a breaking change (e.g. `feat(api)!: ...`).
- Examples: `feat: add user authentication`, `fix(api): handle expired tokens`.

The `.githooks/commit-msg` hook enforces this format and rejects commits that
don't match.
