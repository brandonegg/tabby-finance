# API conventions

These conventions are the standard for the API in `api/`. They are
deliberately written down here because Axum does not impose them: a new
contributor should be able to copy an existing feature and be correct.

## Layout: feature-first

One folder per feature under `api/src/features/<feature>/`:

- `routes.rs` — the only place routes are registered. Exposes
  `pub fn routes() -> Router<AppState>`.
- `handlers.rs` — thin handlers only (see below).
- `dto.rs` — request and response types. Request and response types are
  separate (`CreateX`, `XResponse`, ...); never expose database types here.
- `service.rs` — add only when a handler would otherwise contain business
  logic or data access. Handlers call the service; services never touch
  `axum` request/response types.
- `mod.rs` — re-exports the submodules.

Top-level modules have fixed jobs: `main.rs` only bootstraps, `config.rs`
is the only place that reads environment variables, `state.rs` defines
`AppState`, `router.rs` is the only place middleware layers are added,
`errors.rs` defines the single error type, `api_doc.rs` registers every
handler in the OpenAPI document, and `entity/` holds the SeaORM entities
(one module per table, mirroring the migrations).

New resource features are mounted under `/api/v1/<plural-noun>` (for
example `/api/v1/accounts`). `/` and `/health` are unversioned operational
endpoints and stay at the root.

## Handlers

- Handlers extract input, delegate to a service when one exists, and map
  the result. No business logic, queries, or logging policy in handlers.
- Every handler returns `Result<_, ApiError>`. No `unwrap()` or `expect()`
  in `src/` (tests are exempt).
- Every handler is annotated with `#[utoipa::path(...)]` and registered in
  `api_doc.rs`. Scalar at `/scalar` is generated from the same code.
- Handlers take `State<AppState>` for shared dependencies. Never use
  globals or `static` state.

## State and configuration

- `AppState` is built once in `main` and injected with
  `Router::with_state`. Add new shared dependencies (HTTP clients) as
  typed fields. The database connection (`sea_orm::DatabaseConnection`,
  itself a pooled connection) lives on `AppState` as `db`.
- The ORM is SeaORM 2.0.4. Queries live in the feature's service layer,
  never in handlers. Migrations live in the `api/migration/` workspace
  crate (`tabby-api-migration`) and are written with
  `sea-orm-migration`'s schema helpers so the same source targets SQLite
  and PostgreSQL; `main.rs` runs them at startup via
  `Migrator::up(&db, None)`. The connection URL comes from the
  `DATABASE_URL` environment variable (default
  `sqlite://tabby.db`).
- All environment variables are read in `config.rs` with documented
  defaults. Nothing else calls `std::env`.

## Errors

- One error type: `ApiError` in `errors.rs`. It renders a single JSON
  envelope: `{"error": {"code": "...", "message": "..."}}`.
- Internal errors are logged with the underlying cause and reported to the
  client only as a generic message.

## Middleware

- Layers are added only in `router.rs`, in a fixed order: `TraceLayer`
  outermost, then `CorsLayer`. Adding a layer anywhere else is a convention
  violation. `CorsLayer::permissive()` is a placeholder for the initial
  scaffold — replace it with explicit origins before production use.

## Naming

- Files: `snake_case`. Handlers: `verb_noun` (`get_account`,
  `create_account`). Routes: plural nouns, no `/getX` verbs.
- DTOs: `CreateX`, `UpdateX`, `XResponse`, `XQuery`.

## Stack (decided once, here)

`axum` 0.8, `tokio`, `serde`/`serde_json`, `tower-http` (CORS, trace),
`tracing` + `tracing-subscriber`, `utoipa` + `utoipa-scalar` for docs,
`sea-orm` 2.0.4 + `sea-orm-migration` 2.0.4 for the database,
`tower-sessions` 0.15 for web sessions, `argon2` 0.6 for password
hashing, `sha2` 0.10 for token/session-ID digests, `async-trait` and
`time` for the session stack. `api/` is a cargo workspace: the server
crate plus the `migration` crate. Adding a new cross-cutting crate
(sessions, rate limiting, auth, ...) requires updating this document in
the same pull request.

## Authentication

One identity (`user`), two credential families, one extractor:

- **Web (SSR/SPA): server-side sessions.** `tower-sessions` with a custom
  `SessionStore` implemented over the SeaORM connection
  (`features/auth/session_store.rs`). Session rows are keyed by the
  SHA-256 of the session ID, never the raw ID. Cookie policy:
  `__Host-`-prefixed name, `Secure`, `HttpOnly`, `SameSite=Strict`,
  `Path=/`; idle expiry of two weeks, sliding (`with_always_save`).
  Login cycles the session ID (fixation defense); logout deletes the row
  server-side and emits a removal cookie.
- **Direct API (curl/scripts) and native mobile: personal access
  tokens.** Opaque, high-entropy (≥128-bit CSPRNG), prefixed, shown once,
  stored only as a fast hash. (Lands in the next PR of the auth stack.)
- **One `AuthenticatedUser` extractor** (`features/auth/extractor.rs`)
  resolves either transport to the same identity; handlers never see the
  difference. Protect a route by taking `AuthenticatedUser` as a handler
  argument.
- **Passwords:** Argon2id at the OWASP minimum parameters (the crate
  defaults), hashed via `spawn_blocking`; minimum length 12
  (`MIN_PASSWORD_LENGTH`). Login failures return one generic 401 (no
  user enumeration).
- Auth endpoints live under `/api/v1/auth` (action-oriented, not a
  plural-noun resource).

## Tests

- Every feature ships `api/tests/<feature>_tests.rs`, using
  `tower::ServiceExt::oneshot` against `build_router` — never a live
  server. Assert status, body, and content type.
