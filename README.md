# Tabby Finance

Monorepo for Tabby Finance. The backend API lives in [`api/`](api/) and is
written in Rust (Axum). The frontend has not been chosen yet.

## API

```sh
cd api
cargo run
```

Then:

```sh
curl http://127.0.0.1:3000/
curl http://127.0.0.1:3000/health
# API docs (Scalar): http://127.0.0.1:3000/scalar
```

Configuration is via environment variables; see
[`api/.env.example`](api/.env.example). Defaults are `HOST=127.0.0.1`,
`PORT=3000`, `RUST_LOG=info`, `DATABASE_URL=sqlite://tabby.db?mode=rwc`
(SQLx 0.9 does not create SQLite files by default — `?mode=rwc` or a
pre-created file is required).

Quality gates (also enforced in CI on pull requests to `main`):

```sh
cd api
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
```

New contributors: read [`docs/conventions.md`](docs/conventions.md) before
adding a feature, and [`CONTRIBUTING.md`](CONTRIBUTING.md) for the PR
process.
