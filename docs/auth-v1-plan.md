# Auth v1 implementation plan

Status: **approved in principle — decisions recorded in §10 (2026-12-28).**
Basis: [options_and_recommendation.md](../research_notes/API%20authentication%20options/options_and_recommendation.md)
(decision: custom SeaORM-backed session store, owner-confirmed 2026-12-28), backed by
[industry_patterns.md](../research_notes/API%20authentication%20options/industry_patterns.md) and
[rust_axum_ecosystem.md](../research_notes/API%20authentication%20options/rust_axum_ecosystem.md),
and the confirmed requirements in [Axum authentication libraries 2026.md](../reports/Axum%20authentication%20libraries%202026.md).

## Scope

**In v1:** email/password accounts; server-side web sessions (SSR/SPA); opaque
personal access tokens (PATs) for direct API users (curl/scripts) and native mobile;
one `AuthenticatedUser` extractor unifying both; Argon2id password hashing; SeaORM
schema + migrations for SQLite and PostgreSQL.

**Deferred (each has a named future path, none blocks v1):** MFA (TOTP/passkeys),
OIDC/SSO, third-party OAuth clients, login rate limiting/lockout, CSRF custom-header
requirement, PAT scopes, email verification, rotating refresh tokens for mobile.

## Architecture

One identity (`user`), two credential families resolving to it, one extractor:

```
browser (SSR/SPA) ──> __Host- cookie (session id) ─┐
                                                     ├─> AuthenticatedUser extractor ─> user_id
curl/scripts/mobile ─> Authorization: Bearer tbl_… ─┘        (features/auth)
```

- Web sessions: `tower-sessions` 0.15.0 middleware + a custom `SessionStore`
  implemented over the app's SeaORM `DatabaseConnection`. Session rows live in
  sea-orm-migration like every other table.
- PATs: hand-rolled (no maintained crate exists — see ecosystem notes §3): 256-bit
  CSPRNG value, `tbl_` prefix, shown once, stored only as SHA-256, unique-indexed.
- Handlers never see which transport authenticated them.

## 1. Dependencies (`api/Cargo.toml`)

| Crate | Version | Why | MSRV vs repo floor (1.85) |
|---|---|---|---|
| `sea-orm` | 2.0.4 | entities, queries; features: `runtime-tokio-rustls`, `sqlx-sqlite`, `sqlx-postgres`, `macros`, `with-time` | verify at impl time |
| `sea-orm-migration` | 2.0.4 | migrations (separate crate, §2) | verify |
| `tower-sessions` | 0.15.0 | session middleware, cookie handling, expiry, ID generation | **verify ≤ 1.85** (not recorded in research; if higher, bump `rust-version` deliberately) |
| `argon2` | 0.6.0 | Argon2id password hashing (RustCrypto; `password-hash` re-exported) | crates.io says 1.85 (README badge says 1.87+ — resolve at impl time) |
| `rand` | 0.10 | PAT generation; write against the new `Rng` trait / `fill_bytes`, **not** the deprecated `RngCore` name | — |
| `sha2` | 0.10 | SHA-256 of PATs and session IDs (fast hash sufficient for high-entropy secrets — OWASP Session Management sheet) | — |
| `time` | 0.3 | expiry types crossing the tower-sessions boundary (`Expiry`, `Record.expiry_date`) | — |

Not added: `jsonwebtoken` (forces 1.88; no stateless-token need), `axum-login`
(session semantics already come from tower-sessions; revisit only if its JSON-401
contract is ever wanted), `tower-sessions-sqlx-store` (bypasses SeaORM — rejected by
owner decision), `openidconnect`/`oauth2` (out of scope).

## 2. Schema and migrations

**Layout:** `api/Cargo.toml` becomes a cargo workspace root (`[workspace] members =
["migration"]`); new crate `api/migration/` (`tabby-api-migration`) holds migration
files and exposes `Migrator`; `tabby-api` depends on it and runs `Migrator::up` at
startup in `main.rs`. CI is unaffected (all CI steps run cargo from `api/`, which
covers the workspace). Entities live in the app crate under a new top-level
`src/entity/` module (SeaORM's entity registry wants a stable path:
`tabby_api::entity::*`).

**Tables** (written with sea-orm-migration schema statements so the same migration
source targets SQLite and PostgreSQL — per the repo's SeaORM research notes):

| Table | Columns | Indexes / notes |
|---|---|---|
| `user` | `id` PkAuto (i64), `email` String **unique**, `password_hash` String (Argon2id PHC string), `created_at`, `updated_at` | unique email generates `find_by_email` (2.0 unique-key convenience) |
| `api_token` | `id`, `user_id` FK, `token_hash` String (SHA-256 hex of the full presented token), `display_hint` String (e.g. `tbl_…abcd`), `name` String, `expires_at` nullable, `last_used_at` nullable, `revoked_at` nullable, `created_at` | unique index on `token_hash` (lookup path); FK → `user` |
| `session` | `id_hash` String PK (SHA-256 hex of the tower-sessions `Id`), `user_id`, `data` String (JSON of the session map — v1 stores only `user_id`), `expiry_date` | index on `expiry_date` for the cleanup task (pattern from the abandoned seaorm-store's migration) |

Deferred tables: `refresh_token` (mobile, family/generation reuse detection —
Loco/Devise shape) when the mobile app lands.

**SQLite FK caveat to verify at impl time:** SQLx's SQLite driver does not enable
`PRAGMA foreign_keys` by default on every connection; check and, if needed, set it
via connect options so FK constraints are actually enforced in dev/test.

## 3. Code layout (follows `docs/conventions.md`)

```
api/src/
  entity/
    mod.rs            # SeaORM entity registry root
    user.rs
    api_token.rs
    session.rs
  features/
    auth/
      mod.rs          # re-exports
      routes.rs       # routes() -> Router<AppState>  (only place routes are registered)
      handlers.rs     # thin handlers, Result<_, ApiError>, #[utoipa::path]
      dto.rs          # LoginRequest, UserResponse, CreateTokenRequest, TokenResponse, ...
      service.rs      # password hashing, PAT generation/verification, user lookup
      session_store.rs# SeaOrmSessionStore: SessionStore (+ expired deletion)
      extractor.rs    # AuthenticatedUser (FromRequestParts)
  config.rs           # + DATABASE_URL (documented default)
  state.rs            # + db: DatabaseConnection  (+ session_store if kept separate)
  router.rs           # + SessionManagerLayer (layers only here, per conventions)
  errors.rs           # + Unauthorized (401), Forbidden (403) variants
  api_doc.rs          # register new handlers
  main.rs             # connect DB, run migrations, spawn expired-session cleanup
api/tests/
  auth_tests.rs       # tower oneshot against build_router (conventions)
api/migration/
  Cargo.toml, src/lib.rs (Migrator), src/main.rs (CLI), src/m2*.rs
docs/conventions.md   # Stack section updated in the same PR (conventions require it)
```

## 4. Components

### 4.1 Passwords — `argon2` 0.6.0, Argon2id

- `Params { m_cost: 19456, t_cost: 2, p_cost: 1 }` — the OWASP minimum
  (19 MiB memory, 2 iterations, 1 lane). Store the PHC string (algorithm+params
  embedded), so work factors can be upgraded later by re-hashing on next login.
- Hashing is CPU-bound: run via `spawn_blocking` (per the Dec 23 report).
- Verification uses the crate's constant-time compare internally. Login failures
  return one generic message ("Invalid email or password") — OWASP enumeration
  guidance. (Optional later: verify against a dummy hash for unknown emails to
  equalize timing.)

### 4.2 `SeaOrmSessionStore` — custom `SessionStore` over SeaORM

The trait (tower-sessions 0.15.0) has 3 required methods + provided `create`;
`Record { id: Id(pub i128), data: HashMap<String, Value>, expiry_date:
OffsetDateTime }`. Implementation:

- `save`: upsert keyed on `id_hash` (insert-on-conflict-update `data`,
  `expiry_date`). `Id` is 128 bits (satisfies OWASP's ≥128-bit minimum; noted
  below the 160-bit preference).
- `load`: select by `id_hash` where `expiry_date > now`; reconstruct `Record`.
  Expired/missing → `None` (401 downstream).
- `delete`: delete by `id_hash`.
- `create` (provided): default is fine — 128-bit IDs make collisions a non-issue;
  the store may still treat insert-conflict as an error if preferred.
- Session rows are keyed by **SHA-256 of the ID**, never the raw ID (Loco's
  documented pattern: "a leaked table or key dump cannot be replayed as
  cookies"). Cookie carries `Id`'s Display form (base64).
- Expiry cleanup: implement tower-sessions' `ExpiredDeletion` and spawn the
  periodic delete loop in `main.rs` (abort on shutdown). Check whether
  `tower-sessions-core`'s `deletion-task` feature provides `continuously_delete_expired`
  for arbitrary stores before hand-rolling the loop.
- Data column stores the session map as JSON (debuggable, portable across both
  backends). v1 stores only `user_id` — sessions are pointers; the DB user row
  stays the source of truth.
- Style note: Loco's equivalent store uses raw `execute_raw` statements; this repo
  prefers typed entities + query builder (SeaORM 2.0 typed `COLUMN` constants).
  Either works over the same `DatabaseConnection`; entities chosen for consistency.

### 4.3 `SessionManagerLayer` configuration (`router.rs`)

tower-sessions 0.15 defaults are already the OWASP-recommended posture
(`HttpOnly=true`, `SameSite=Strict`, `Secure=true`, `Path=/`, no `Domain`).
Configure explicitly anyway (defaults can change between versions):

```rust
SessionManagerLayer::new(store)
    .with_name("__Host-tabby_session")   // __Host- requires Secure + no Domain + Path=/ — all satisfied
    .with_secure(true)
    .with_http_only(true)
    .with_same_site(SameSite::Strict)    // re-exported by tower_sessions::cookie
    .with_expiry(Expiry::OnInactivity(time::Duration::weeks(2)))  // GitHub's idle window
    .with_always_save(true)               // sliding expiry on every request
```

- `with_always_save(true)` + `OnInactivity` = sliding expiration; note the crate's
  documented concurrent-write data race (harmless here: session holds only `user_id`).
- **Fixation defense:** verify at impl time whether tower-sessions cycles the session
  ID on login; if not, the login handler must force a fresh ID (inspect `Session`'s
  API / how axum-login does it). Do not ship login without this.
- Dev ergonomics: `Secure` cookies on `http://localhost` work in current Chromium/
  Firefox (localhost is a trustworthy context); verify Safari in dev docs. If it
  ever bites, the cookie name is the only thing that changes.

### 4.4 `AuthenticatedUser` extractor (`features/auth/extractor.rs`)

`FromRequestParts` impl, resolution order:

1. Session cookie present → `Session::from_request_parts` → store lookup → user row
   (by `user_id`); expired/missing session → reject 401.
2. Else `Authorization: Bearer <token>` → require `tbl_` prefix → SHA-256 →
   `api_token` lookup by `token_hash` → reject if revoked/expired/no row → user row.
   **Never** read tokens from query strings (OAuth 2.1 §5.1: resource servers MUST
   ignore them).
3. Else → `ApiError::Unauthorized` (401, same JSON envelope).

The extractor returns the authenticated user identity (v1: `user_id` + email;
capability-ceiling rule per GitHub: a PAT can never exceed its owner's permissions —
so v1 PATs carry no scopes). Future features protect routes by simply taking
`AuthenticatedUser` as a handler argument. `last_used_at` update on PAT auth:
fire-and-forget (`spawn`) to avoid adding a write to every request's latency;
revisit if it becomes a hotspot.

### 4.5 PAT service (`features/auth/service.rs`)

- Generation: `rand` 0.10 — `rand::rng().fill_bytes(&mut [u8; 32])` (new `Rng`
  trait name; `RngCore` is a deprecation stub), base64url-encode, prefix `tbl_`.
  Full presented string (prefix included) is what gets hashed and looked up.
- Creation: show the raw token **once** in the response (Stripe/Twilio/GitHub
  one-time-reveal model); store only the hash + `display_hint` (prefix + last 4).
- Revocation: set `revoked_at` (keep the row for audit) or delete — decide at impl
  time; recommend `revoked_at` for auditability.
- Expiry: column exists; v1 issues non-expiring tokens (GitHub fine-grained PATs
  allow none); optional per-token expiry is a small addition later.

### 4.6 Endpoints (`/api/v1/auth`, mounted per conventions)

| Route | Auth | Notes |
|---|---|---|
| `POST /api/v1/auth/register` | none | open signup (decided §10.1); light email validation, min-length password |
| `POST /api/v1/auth/login` | none | `{email, password}` → 200 + `Set-Cookie`; generic 401 on failure |
| `POST /api/v1/auth/logout` | session | delete session row server-side + removal cookie |
| `GET /api/v1/auth/me` | either | demonstrates the extractor; returns user identity |
| `GET /api/v1/auth/tokens` | either | list PAT metadata (name, hint, created, last_used, expiry — never hashes) |
| `POST /api/v1/auth/tokens` | either | create PAT; raw value returned once |
| `DELETE /api/v1/auth/tokens/{id}` | either | revoke (ownership-checked) |

All annotated `#[utoipa::path]` and registered in `api_doc.rs` (conventions).

## 5. Config and state

- `config.rs`: `DATABASE_URL` (default `sqlite://tabby.db` for dev; PostgreSQL
  URL for prod — same entity code, per the repo's SeaORM notes). Nothing else calls
  `std::env`.
- `state.rs`: `pub db: DatabaseConnection` (cloneable, pooled — no extra pool
  type). Session store constructed in `main` from `db` and used to build the layer
  in `router.rs`.
- `main.rs`: `Database::connect` → `Migrator::up` → build state → spawn session
  cleanup task → serve. Graceful shutdown aborts the cleanup task (sqlx-store
  README pattern).
- CORS: still `permissive()` scaffold; must become explicit origins before
  production (conventions already say so). Same-origin frontend deployment keeps
  `SameSite=Strict` cookies working without CORS-credentials complexity — recommend
  serving the future frontend on the same site (or a dev proxy).

## 6. Errors

`errors.rs` gains two variants, same envelope shape:
`Unauthorized` → 401 `{"error":{"code":"unauthorized",...}}`, `Forbidden` → 403
`{"error":{"code":"forbidden",...}}`. Internal errors keep the existing
log-cause/report-generic rule.

## 7. Tests (`api/tests/auth_tests.rs`, tower `oneshot` against `build_router`)

- register/login happy path + wrong password → generic 401 envelope
- session cookie attributes asserted on the response (`Set-Cookie` contains
  `HttpOnly`, `Secure`, `SameSite=Strict`, `Path=/`)
- `AuthenticatedUser` accepts session cookie and bearer PAT; rejects both-missing
  (401), revoked PAT, expired session
- PAT creation returns the raw value once; list never exposes hashes; revoke works;
  ownership check (user A cannot revoke user B's token)
- session fixation: login issues a different session ID than the presented one
  (per §4.3 finding)
- DB for tests: temp-file SQLite per test (note: `sqlite::memory:` is per-connection
  under SQLx pooling — use a temp file or shared-cache URI; verify)

Quality gates unchanged: `cargo fmt --all -- --check`, `cargo clippy
--all-targets --all-features -- -D warnings`, `cargo test --all-targets`.

## 8. PR phasing

1. **PR 1 — data layer:** workspace + `migration` crate, entities, migrations
   (`user`, `api_token`, `session`), `DATABASE_URL` config, `AppState.db`, startup
   connect + `Migrator::up`, cleanup task wiring. Update `docs/conventions.md`
   Stack section (conventions require it in the same PR).
2. **PR 2 — sessions:** `SeaOrmSessionStore`, `SessionManagerLayer` in `router.rs`,
   `AuthenticatedUser` (session path), login/logout/me, `ApiError` 401/403, tests.
3. **PR 3 — PATs:** token service, token endpoints, bearer path in the extractor,
   `last_used_at`, tests.
4. **PR 4 — decide:** login rate limiting, CSRF header requirement (when frontend
   origins are decided). (Register endpoint moved into the sessions PR — §10.1.)

Each PR is independently shippable; PR 1 and 2 together deliver the web login path,
PR 3 delivers direct-API access.

## 9. Verification items (spikes during impl, not blockers)

1. tower-sessions 0.15.0 MSRV vs the repo's 1.85 floor (crates.io `rust_version`).
2. Session-ID cycling on login (fixation defense) — find the API or add it.
3. SQLx SQLite `PRAGMA foreign_keys` enforcement under SeaORM pooling.
4. Whether `tower-sessions-core`'s `deletion-task` feature covers custom stores
   (else hand-roll the cleanup loop).
5. `argon2` 0.6.0 effective MSRV (crates.io 1.85 vs README 1.87+).
6. `__Host-` cookie behavior on `http://localhost` in the team's dev browsers.

## 10. Decisions (owner, 2026-12-28)

1. **Registration: open self-service signup.** `POST /api/v1/auth/register` ships
   with the sessions PR. Light email-shape validation + lowercase normalization;
   password minimum length enforced (see §4.1); no email verification in v1
   (follow-up).
2. **PAT policy:** non-expiring by default, `last_used_at` tracked (GitHub
   fine-grained model); revocation sets `revoked_at` and **keeps the row** for
   auditability.
3. **Migration layout:** workspace-member crate `api/migration/` (§2), confirmed.

Password policy note: OWASP's Authentication Cheat Sheet suggests ≥15 characters
when a password is the only factor (NIST SP 800-63B minimum is 8). v1 enforces a
documented minimum of 12 as a middle ground (`MIN_PASSWORD_LENGTH` constant in
`features/auth/service.rs`); raise it to 15 if/when MFA lands or policy tightens.

## 11. Explicitly not in v1 (with future paths)

MFA (TOTP: `totp-rs` 6.0; passkeys: `webauthn-rs` 0.6.3 — both force MSRV bumps to
1.88/1.89, a deliberate decision when MFA lands); OIDC login (`openidconnect` as
client + `josekit` as resource server, or an external IdP); third-party OAuth
clients (real authorization-server work); login rate limiting (OWASP: throttle
keyed to the account); PAT scopes (add only when a use case appears); mobile
refresh-token rotation (Loco/Devise generation-counter pattern).

## 12. Security properties this plan delivers (source mapping)

| Property | Source |
|---|---|
| Argon2id m=19456/t=2/p=1 for passwords; fast hash OK for high-entropy tokens | OWASP Password Storage / Session Management sheets (industry notes §3) |
| Opaque server-side sessions for the browser path; revocation = delete row | OWASP JWT sheet; Django/Rails session docs (industry notes §4) |
| `HttpOnly` + `SameSite=Strict` + `Secure` + `__Host-` cookie | OWASP Session Management; RFC 10017 §6.1.3.2 (industry notes §3–§5) |
| Tokens in header, never query string | OAuth 2.1 draft §5.1 (industry notes §2) |
| One-time reveal, hashed storage, lifecycle metadata (created/last_used/expiry) | Stripe/Twilio/GitHub models; OWASP Secrets Management (industry notes §1, §6) |
| Credential can never exceed owner's permissions | GitHub PAT docs (industry notes §7) |
| Session IDs stored keyed by SHA-256 digest | Loco session_store docs (ecosystem notes §3) |
| Generic login error (no user enumeration) | OWASP Authentication sheet (industry notes §3) |