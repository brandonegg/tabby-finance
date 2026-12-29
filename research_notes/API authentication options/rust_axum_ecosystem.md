# Rust/Axum authentication ecosystem — research notes as of December 2026

Scope: the Rust/Axum 0.8 auth ecosystem for Tabby Finance, verified against primary sources (crates.io API, docs.rs, GitHub repos/source, official project docs) on 2026-12-28. Evaluated against the project owner's confirmed requirements (see [reports/Axum authentication libraries 2026.md](../../reports/Axum%20authentication%20libraries%202026.md), "Requirements"): direct API users are the **same end users** via curl/scripts (no third-party OAuth client onboarding), **email/password only for now** (MFA eventually), form factors SSR + SPA + native mobile, persistence on **SeaORM 2.x** (PostgreSQL + SQLite, sea-orm-migration). Cross-referenced against the repo's existing SeaORM notes ([research_notes/Rust ORMs multi database type safety/seaorm_entity_orm.md](../Rust%20ORMs%20multi%20database%20type%20safety/seaorm_entity_orm.md)) rather than re-derived.

Date note: all crates.io API timestamps are UTC. Two crates (oauth2, openidconnect) show `created_at` of **2026-12-29 UTC**, one day after the stated research date of 2026-12-28 — a clock/timezone artifact of some kind; either way both releases are within days of the prior report's snapshot and are called out in §1.

---

## 1. Version snapshot re-verification (question G)

### Takeaway
The load-bearing versions in the prior report's "Verified snapshot" table (tower-sessions 0.15.0, tower-sessions-sqlx-store 0.16.0, axum-login 0.19.0, argon2 0.6.0, password-hash 0.6.1, jsonwebtoken 12.0.0) are all **unchanged** as of 2026-12-28. Two crates did move in the last days: **oauth2 5.0.0 → 5.1.0** and **openidconnect 4.1.0 → 4.1.1**, both stamped 2026-12-29 UTC by the crates.io API. Nothing else auth-adjacent released in the 5-day window; the notable recent releases just before it are rand 0.10.5 (2026-12-09), getrandom 0.4.4 (2026-12-07), chrono 0.4.46 (2026-12-10), axum-extra 0.12.7 (2026-12-22), and constant_time_eq 0.6.2 (2026-11-25).

### Cited Findings

All versions/dates/downloads below fetched from the crates.io API (`https://crates.io/api/v1/crates/<name>` and `/versions`) on 2026-12-28. "Total / recent" = `downloads` / `recent_downloads` fields.

| Crate | Latest | Released | Total / recent downloads | Repo (stars, last push) |
|---|---|---|---|---|
| `tower-sessions` | 0.15.0 | 2026-02-01 | 5,606,913 / 1,763,148 | [maxcountryman/tower-sessions](https://github.com/maxcountryman/tower-sessions) ★429, pushed 2026-10-26 |
| `tower-sessions-core` | 0.15.0 | 2026-02-01 | 5,658,531 / 1,776,340 | same repo |
| `tower-sessions-sqlx-store` | 0.16.0 | 2026-11-11 | 1,202,262 / 277,669 | [maxcountryman/tower-sessions-stores](https://github.com/maxcountryman/tower-sessions-stores) ★61, pushed 2026-11-21 |
| `tower-sessions-seaorm-store` | 0.1.1 | 2025-07-15 | 1,588 / 104 | [Himmelschmidt/tower-sessions-seaorm-store](https://github.com/Himmelschmidt/tower-sessions-seaorm-store) ★2, pushed 2025-07-15 |
| `axum-login` | 0.19.0 | 2026-11-21 | 1,887,860 / 788,265 | [maxcountryman/axum-login](https://github.com/maxcountryman/axum-login) ★1,040, pushed 2026-12-22, 7 open issues |
| `tower-http` | 0.7.1 | 2026-08-31 | 788,244,032 / 300,093,925 | [tower-rs/tower-http](https://github.com/tower-rs/tower-http) ★1,016, pushed 2026-12-29 |
| `axum` | 0.8.9 | 2026-04-14 (MSRV 1.80) | 715,947,104 / 220,849,775 | [tokio-rs/axum](https://github.com/tokio-rs/axum) ★28,370, pushed 2026-12-29 |
| `axum-extra` | 0.12.7 | 2026-12-22 | 70,369,068 / 18,844,189 | tokio-rs/axum (same repo) |
| `argon2` | 0.6.0 | 2026-08-27 (MSRV 1.85) | 103,707,072 / 46,104,880 | [RustCrypto/password-hashes](https://github.com/RustCrypto/password-hashes) ★933, pushed 2026-11-29 |
| `password-hash` | 0.6.1 | 2026-04-08 (MSRV 1.85) | 191,486,757 / 63,345,465 | [RustCrypto/traits](https://github.com/RustCrypto/traits) |
| `jsonwebtoken` | 12.0.0 | 2026-11-13 (MSRV 1.88) | 294,982,927 / 94,556,214 | [Keats/jsonwebtoken](https://github.com/Keats/jsonwebtoken) ★2,117, pushed 2026-12-05 |
| `rand` | 0.10.5 | 2026-12-09 | 2,651,603,659 / 846,741,444 | [rust-random/rand](https://github.com/rust-random/rand) ★2,202, pushed 2026-12-22 |
| `getrandom` | 0.4.4 | 2026-12-07 | 3,241,192,768 / 1,115,288,038 | [rust-random/getrandom](https://github.com/rust-random/getrandom) |
| `subtle` | 2.6.1 | 2024-06-24 | 1,070,817,262 / 338,782,756 | [dalek-cryptography/subtle](https://github.com/dalek-cryptography/subtle) ★317, pushed 2024-08-03 |
| `constant_time_eq` | 0.6.2 | 2026-11-25 | 473,276,461 / 143,643,251 | [cesarb/constant_time_eq](https://codeberg.org/cesarb/constant_time_eq) ★49 (GitHub mirror), pushed 2026-11-25 |
| `time` | 0.3.55 | 2026-08-01 | 1,257,643,418 / 323,123,008 | [time-rs/time](https://github.com/time-rs/time) ★1,445, pushed 2026-10-16 |
| `chrono` | 0.4.46 | 2026-12-10 | 1,153,577,158 / 311,334,755 | [chronotope/chrono](https://github.com/chronotope/chrono) ★4,038, pushed 2026-12-14 |
| `openidconnect` | **4.1.1** (was 4.1.0 in prior report) | **2026-12-29** (API) | 21,635,999 / 7,429,874 | [ramosbugs/openidconnect-rs](https://github.com/ramosbugs/openidconnect-rs) ★648, pushed 2026-12-29 |
| `oauth2` | **5.1.0** (was 5.0.0 in prior report) | **2026-12-29** (API) | 77,075,321 / 22,913,361 | [ramosbugs/oauth2-rs](https://github.com/ramosbugs/oauth2-rs) ★1,214, pushed 2026-12-29 |
| `axum-auth` | 0.8.1 | 2025-01-15 | 1,221,109 / 225,080 | [owez/axum-auth](https://github.com/owez/axum-auth) |
| `axum-sessions` | 0.6.1 | 2023-10-13 | 439,118 / 11,473 | maxcountryman/axum-sessions (stale, superseded) |
| `loco-rs` | 1.4.0 (MSRV 1.94, edition 2024) | 2026-11-30 | 908,860 / 237,962 | [loco-rs/loco](https://github.com/loco-rs/loco) ★9,838, pushed 2026-12-29 |

MSRV fields verified via the crates.io versions API: argon2 0.6.0 `rust_version: 1.85`, password-hash 0.6.1 `rust_version: 1.85`, jsonwebtoken 12.0.0 `rust_version: 1.88.0`, axum 0.8.9 `rust_version: 1.80`, loco-rs 1.4.0 `rust_version: 1.94`. Note: the argon2 README badge claims "rustc 1.87+" while the crates.io metadata says 1.85 — flagged in §7.

### Inferences
- The prior report's snapshot is accurate; the only drift in 5 days is the oauth2/openidconnect pair (both ramosbugs, both client-side, both out of scope for the confirmed requirements but relevant to question C).
- The session-stack versions in the prior recommendation (tower-sessions 0.15.0 + tower-sessions-sqlx-store 0.16.0 + axum-login 0.19.0) are current and mutually consistent (axum-login 0.19.0 depends on `tower-sessions ^0.15.0`; the sqlx store depends on `tower-sessions-core ^0.15.0`).

### Gaps
- The 2026-12-29 API timestamps vs the 2026-12-28 stated date could not be resolved (no independent clock source); treated as "released within days of the prior report" either way.
- Download counts slide with the recent-window; day-over-day deltas here are indicative, not authoritative.

---

## 2. Session middleware: tower-sessions (question A)

### Takeaway
`tower-sessions` 0.15.0 (2026-02-01) is the current, maintained session middleware for tower/axum: a `SessionManagerLayer`, a `Session` extractor (which implements `FromRequestParts`), expiry handling, and a deliberately tiny pluggable `SessionStore` trait (3 required methods: `save`/`load`/`delete`, plus provided `create`). It is actively maintained by Max Countryman (same author as axum-login), has a real security-fix history (0.12.0/0.12.1 session-ID-collision "Important Security Update"), and its own runtime dependency list contains **no axum dependency** — the axum extractor wiring comes through `tower-sessions-core`'s optional `axum-core` feature (default-on). This corrects a minor point in the prior report, which listed "Deps: axum ^0.8.1" for tower-sessions: that is a **dev-dependency**.

### Cited Findings
- **What it provides** ([tower-sessions README](https://github.com/maxcountryman/tower-sessions)): "Pluggable Storage Backends: Bring your own backend simply by implementing the `SessionStore` trait, fully decoupling sessions from their storage"; "Minimal Overhead: Sessions are only loaded from their backing stores when they're actually used"; "An `axum` Extractor for `Session`"; "Simple Key-Value Interface"; semantics transliterated from Django's sessions middleware.
- **`SessionStore` trait surface** ([docs.rs/tower-sessions 0.15.0](https://docs.rs/tower-sessions/0.15.0/tower_sessions/trait.SessionStore.html)): `trait SessionStore: Debug + Send + Sync + 'static` with required methods `save(&self, session_record: &Record)`, `load(&self, session_id: &Id) -> Option<Record>`, `delete(&self, session_id: &Id)`, and provided method `create(&self, session_record: &mut Record)`. The `create` method was added in 0.12.0 specifically "to distinguish between creating a new session and updating an existing one… crucial for mitigating the potential for session ID collisions" ([CHANGELOG](https://github.com/maxcountryman/tower-sessions/blob/main/CHANGELOG.md)).
- **Dependency facts** (crates.io API, tower-sessions 0.15.0): normal deps are `tower-sessions-core =0.15.0`, `tower-cookies ^0.11.0`, `time ^0.3.29` (serde), `http ^1.0`, `async-trait`, `tokio` (sync), `tracing`, optional `tower-sessions-memory-store`; `axum ^0.8.1` and `axum-core ^0.5.0` appear as **dev**-dependencies only. The v0.15.0 tag's Cargo.toml confirms `default = ["axum-core", "memory-store"]` with feature `axum-core = ["tower-sessions-core/axum-core"]`, and tower-sessions-core 0.15.0 lists `axum-core ^0.5.0` as optional (crates.io API). The `Session` extractor's `FromRequestParts<S>` impl is visible on [docs.rs/tower-sessions 0.15.0 struct.Session](https://docs.rs/tower-sessions/0.15.0/tower_sessions/struct.Session.html).
- **Randomness for session IDs**: tower-sessions-core 0.15.0 depends on `rand ^0.9` (crates.io API); tower-sessions 0.15.0's CHANGELOG entry "Update rand to v0.9" — while `rand` 0.10.5 is current (2026-12-09). The ecosystem is mid-migration from rand 0.9 → 0.10 (see §7).
- **Maintenance**: repo ★429, 5 open issues, last push 2026-10-26; 38 published versions since 2023-09-14; release cadence ~annual-to-semiannual in the 0.1x line (0.12.x 2024, 0.13.0 2024-09-03, 0.14.0 2025-01-01, 0.15.0 2026-02-01 — crates.io versions API).
- **Community store ecosystem** (README table): DynamoDB, filesystem, Firestore, libSQL, MongoDB (first-party in tower-sessions-stores), Moka, Redis (first-party), plus third-party stores; **no SeaORM-backed store is listed** — the only one that exists on crates.io (§3).
- **Expiry model**: `SessionManagerLayer::new(store).with_expiry(Expiry::OnInactivity(Duration::…))`; stores expose `continuously_delete_expired` as a background task (sqlx-store README example spawns it and aborts it on shutdown).

### Inferences
- The trait is small enough (3 required methods) that a custom store over any connection type — including a SeaORM `DatabaseConnection` — is a small, auditable unit of work; the existence of a 261-line-Rust community store (§3) confirms this.
- tower-sessions' security history (two consecutive "Important Security Update" releases in 0.12.x) is an argument for staying on the maintained crate for the cookie/expiry/ID-collision logic rather than reimplementing session semantics by hand.

### Gaps
- I did not read tower-sessions source beyond Cargo.toml/README/CHANGELOG; the "Minimal Overhead" lazy-loading claim is the author's.
- tower-sessions 0.15.0 is ~11 months old with no release since; repo pushes continued through Oct 2026, so a 0.16 may be in progress (main-branch Cargo.toml still says 0.15.0 workspace version).

---

## 3. Session stores: what the sqlx store actually stores, the dead SeaORM store, and hand-rolling (questions F1–F3)

### Takeaway
Three facts settle the SeaORM-vs-session-store tension:
1. **`tower-sessions-sqlx-store` 0.16.0 stores one row per session**: `(id text PRIMARY KEY, data <bytea|blob|BLOB> NOT NULL, expiry_date <timestamptz|integer> NOT NULL)` in a configurable schema/table (default `tower_sessions.session`), with the `data` column a **MessagePack-encoded** blob of the whole session `Record` (rmp-serde), created by the store's own `migrate()` using raw `sqlx::query` + `AssertSqlSafe` — it bypasses SeaORM and sea-orm-migration entirely.
2. **The only community SeaORM-backed store, `tower-sessions-seaorm-store` 0.1.1, is author-declared inactive** and version-skewed: its README opens with "This project started due to a misunderstanding of how the tower-sessions sqlx crate works… The tower sessions sqlx crate has any functionality of this crate and some. As such this repo is inactive… **Please use tower sessions sqlx store**." It depends on `sea-orm ^1.1.11` (1.x, not 2.x) and `tower-sessions ^0.14.0` (not 0.15), provides only a `PostgresStore` type (despite a `sqlite` feature flag that merely enables the SeaORM driver — no SQLite store is exported), has ★2 and 1,588 total downloads, and hasn't been pushed since 2025-07-15.
3. **A custom `SessionStore` over a SeaORM connection is small and precedented**: the trait has 3 required methods (§2), the abandoned store was 261 lines of Rust (crates.io linecounts), and **Loco ships exactly this pattern in production** — its `auth.session.store = database` backend stores sessions in Postgres/SQLite through SeaORM's `ConnectionTrait`/`DatabaseConnection` using hand-written SQL statements via `execute_raw` (§9, §10).

So the realistic options are: (a) sqlx store as a second, ORM-external table family; (b) a hand-rolled `SessionStore` impl over the app's SeaORM `DatabaseConnection`, with the session table managed by sea-orm-migration; (c) Loco's framework (rejected by context — Tabby is not adopting Loco). Option (b) keeps "one ORM, one migration story" while delegating session semantics (cookie handling, expiry, ID collision avoidance, deletion task) to the maintained crate.

### Cited Findings
- **sqlx-store schema** (source, [sqlx-store/src/postgres_store.rs](https://github.com/maxcountryman/tower-sessions-stores/blob/main/sqlx-store/src/postgres_store.rs) and [sqlite_store.rs](https://github.com/maxcountryman/tower-sessions-stores/blob/main/sqlx-store/src/sqlite_store.rs)): Postgres `create table if not exists "{schema}"."{table}" (id text primary key not null, data bytea not null, expiry_date timestamptz not null)`; SQLite `(id text primary key not null, data blob not null, expiry_date integer not null)`. README: "Compact encoding: session data is stored in the database using MessagePack"; "Custom schema and table names: use the default of `tower_sessions.session`"; "Migrations: the database table creation is handled by the `migrate` function on the store… use `if not exists`".
- **sqlx-store 0.16.0 dependencies** (crates.io API): `sqlx ^0.9.0` (features time, runtime-tokio), `tower-sessions-core ^0.15.0` (feature deletion-task), `rmp-serde ^1.3.1`, `time ^0.3.55`, `thiserror ^2`, `async-trait`; `axum ^0.8` and `tower-sessions ^0.15.0` are **dev**-dependencies. So the store implements the *core* trait and doesn't even require the tower-sessions facade at runtime — consistent with §2's decoupling.
- **Session record flow** (sqlx-store README example): handler uses `Session` extractor; `session.get/insert`; store rows are keyed by `tower_sessions::Id`; `continuously_delete_expired` is spawned as a tokio task and aborted on shutdown.
- **tower-sessions-seaorm-store 0.1.1** (crates.io API + repo): published 2025-05-14 (0.1.0) and 2025-07-15 (0.1.1) by Himmelschmidt; deps `sea-orm ^1.1.11` (features runtime-tokio-rustls, macros, time, with-time), `tower-sessions ^0.14.0`, `chrono ^0.4.41`, `time ^0.3.41`, `rmp-serde ^1.3.0`, `thiserror ^2`; features `default = ["postgres", "migration"]`, plus `sqlite = ["sea-orm/sqlx-sqlite"]` and `migration = ["sea-orm-migration"]`. Source layout: `src/entity/session.rs` (SeaORM entity: `#[sea_orm(table_name = "session", schema_name = "tower_sessions")]`, fields `id: String` (Text PK), `data: Vec<u8>`, expiry timestamp), `src/migration/m20240101_000001_create_session_table.rs` (creates `tower_sessions` schema on Postgres, table with `if_not_exists`, **and an index on expiry_date for cleanup**), `src/postgres_store.rs` only. lib.rs re-exports only `PostgresStore`. README banner: repo inactive, "Please use tower sessions sqlx store".
- **Version-skew consequence** (inference from semver + the dependency reqs above): `sea-orm ^1.1` and `tower-sessions ^0.14` are incompatible ranges with the project's SeaORM 2.0.4 and tower-sessions 0.15.0 (for 0.x crates, a minor bump is breaking, so cargo would keep both copies and the store's `SessionStore` trait identity would not match the 0.15 middleware). Using it as-is would pin the session stack to a year-old tower-sessions and a superseded SeaORM major.
- **Hand-rolling feasibility**: the `SessionStore` trait is 3 required methods (§2); the community store implemented it in 261 lines of Rust across 6 files (crates.io `linecounts` for 0.1.1); Loco's framework-level database session store does the same over SeaORM connections (§10).
- **No other SeaORM-backed tower-sessions store exists**: GitHub repo search `tower-sessions seaorm` returns exactly one repo (Himmelschmidt's, ★2); crates.io searches for "seaorm session"/"session store seaorm" surface only that crate plus unrelated auth frameworks (§10).
- **Loco's hashed-session-id guidance** ([loco-rs/loco src/auth/session_store/mod.rs](https://github.com/loco-rs/loco/blob/master/src/auth/session_store/mod.rs)): "the session cookie carries only a signed, random session id (256 bits from the OS-seeded CSPRNG); the data, its expiry and the owning user live on the server… The stores **never see the raw id: they are keyed by its SHA-256**, so a leaked table or key dump cannot be replayed as cookies." This is primary-source guidance for the hashed-token storage pattern in §9.

### Inferences
- For Tabby's "one ORM, one migration story, SQLite+Postgres portability" constraint, the sqlx store's trade-off is real but narrow: it adds a second table family (`tower_sessions.session`) created outside sea-orm-migration, with its own `migrate()` call and dialect differences (timestamptz vs integer expiry). Everything else about sessions (cookie, expiry, ID generation, deletion task) still comes from the maintained crate.
- Hand-rolling a `SessionStore` over the SeaORM `DatabaseConnection` (option b) is materially *not harder* than the sqlx store — the trait surface is tiny and both designs end up as `id / blob / expiry` rows — but it moves schema ownership into sea-orm-migration (typed columns, unique indexes, the project's existing migration workflow) at the cost of owning ~200–300 lines of store code (including the expiry index and cleanup task) that the maintained-crate options provide tested.
- The dead seaorm-store is not a viable base to fork-and-bump: it is Postgres-only in practice, targets SeaORM 1.1/tower-sessions 0.14, and its author abandoned it in favor of the sqlx store.

### Gaps
- I did not verify tower-sessions 0.15's ID-generation entropy source in source (only that tower-sessions-core depends on rand ^0.9); Loco's doc comment describes its own 256-bit OS-seeded ID, not tower-sessions'.
- Whether `tower-sessions-sqlx-store`'s SQLite `expiry_date integer` is seconds-since-epoch or milliseconds was not confirmed from source (the sqlx-store README examples pass `time::Duration`-derived values; the column type differs per backend).
- The 261-LOC figure for the abandoned store counts Rust source lines per crates.io metadata; a hand-rolled store would also need the deletion-task wiring and tests.

---

## 4. axum-login (question A)

### Takeaway
`axum-login` 0.19.0 (2026-11-21) is the higher-level, same-author option: `AuthSession` extraction, `AuthUser`/`AuthnBackend`/`AuthzBackend` traits ("Your database? Yep. LDAP? Sure. An auth provider? You bet."), and route protection via a new builder-based `require` API (breaking in 0.19.0) plus `login_required!`/`permission_required!` macros. Its session storage model is **not its own**: it is built on tower-sessions, so the app supplies whatever `SessionStore` it chooses — axum-login ships no store, and its own `sqlite` example uses `tower-sessions-sqlx-store ^0.16.0` (sqlite feature) as a dev-dependency. The prior report's caveat stands: the documented protection surface is browser-oriented (`RedirectHandler::new().login_url("/login")` in the README quick start), and whether the 0.19 `require` builder can cleanly produce the project's JSON `401 ApiError` envelope remains unspiked.

### Cited Findings
- **Version/maintenance**: 0.19.0 published 2026-11-21; repo ★1,040, 7 open issues, pushed 2026-12-22; 32 versions since 2022-08-27 (crates.io API; [repo](https://github.com/maxcountryman/axum-login)). Release history: 0.16.0 (2024-09-04), 0.17.0 (2025-01-05, "Update `tower-sessions` to 0.14.0. This release updates Axum to 0.8 as well"), 0.18.0 (2025-07-20), 0.19.0 (2026-11-21).
- **Dependencies of 0.19.0** (crates.io API): `axum ^0.8.1` (feature original-uri), `tower-sessions ^0.15.0` (default-features off), `tower-cookies ^0.11.0`, `subtle ^2.5.0`, `form_urlencoded`, `serde`, `thiserror ^2`, `tokio` (sync), `tracing`; dev: `tower-sessions-sqlx-store ^0.16.0` (sqlite), `tower-sessions` (memory-store). The `ring → subtle` switch happened in 0.15.1 ("Replace `ring` with `subtle` #216… pure Rust constant time comparator", [CHANGELOG](https://github.com/maxcountryman/axum-login/blob/main/CHANGELOG.md)).
- **What it provides** ([README](https://github.com/maxcountryman/axum-login)): `AuthSession` (also an extractor) for identification/authentication/authorization; `AuthUser` + `AuthnBackend` traits for any user type/backend; `AuthzBackend` for user and group permissions; route protection via `login_required`/`permission_required` macros and the `require` builder (`require-builder` feature; macros now depend on it). `#![forbid(unsafe_code)]`.
- **0.19.0 changelog** (breaking): "Introduce the new `require` API (breaking): builder-based middleware with explicit authn/authz decisions, type-erased predicates/handlers"; "`permission_required` now returns `401 Unauthorized` when unauthenticated and `403 Forbidden` only when authenticated but missing permissions"; sqlite example dropped `axum-messages` due to tower-sessions 0.15 incompatibility.
- **Behavior contract** (README): unauthenticated → unauthenticated handler; authenticated-but-not-authorized → unauthorized handler; redirect fallbacks append a redirect field; redirect construction errors → 500. Examples in repo: `sqlite`, `multi-auth`, `oauth2`, `permissions`.
- **docs.rs**: `AuthSession<Backend: AuthnBackend>` — "A specialized session for identification, authentication, and authorization of users associated with a backend… Generally this session will be used in the context of some authentication workflow, for example via a frontend login form" ([docs.rs/axum-login](https://docs.rs/axum-login/latest/axum_login/struct.AuthSession.html)).
- **Session storage model**: none built-in — it delegates to tower-sessions' pluggable `SessionStore` (§2, §3). The README's "Rock-solid Session Management: Uses tower-sessions… _Look ma, no deadlocks!_" and the dev-dependency on the sqlx store confirm the BYO-store model.

### Inferences
- axum-login adds user/authorization abstraction *on top of* the same session substrate as plain tower-sessions; adopting it does not remove the store decision (§3) — it inherits whatever store the app configures.
- The 401-vs-403 fix in 0.19.0 and the type-erased handler surface suggest the crate is moving toward API-friendly (non-redirect) responses, but the documented default (`RedirectHandler`) is still browser-shaped; the prior report's "spike before adopting" advice remains the right posture.

### Gaps
- I did not read axum-login source to determine whether the `require` builder accepts a custom JSON response handler for the unauthenticated case (the README says handlers are type-erased; the spike would settle it).
- The `oauth2` example in the axum-login repo was not examined (it may predate axum 0.8 conventions).

---

## 5. Extractor/middleware patterns and official Axum docs (question A3)

### Takeaway
The official pattern for credential resolution is unchanged in axum 0.8: a custom `FromRequestParts` extractor (or a tower layer that inserts request extensions) resolves headers/cookies into typed request state, and handlers pull it via extractor arguments. The official docs (docs.rs/axum 0.8.9 crate page) organize exactly this: sections for Routing, Handlers, Extractors, Responses, Error handling, Middleware, and "Sharing state with handlers" (State extractor, request extensions, closure captures, task-local variables), plus "Building integrations for axum". Note: the **lowdown example no longer exists** in the tokio-rs/axum examples tree (fetched 2026-12-28); the auth-adjacent official examples that do exist are `jwt` (HS256 via jsonwebtoken), `oauth` (Discord), `todos`, `sqlx-postgres`, `key-value-store`, `customize-extractor-error`, `consume-body-in-extractor-or-middleware`, `dependency-injection`, `error-handling`.

### Cited Findings
- **docs.rs/axum 0.8.9 index headings** (fetched 2026-12-28, [docs.rs/axum](https://docs.rs/axum/latest/axum/)): "Routing / Handlers / Extractors / Responses / Error handling / Middleware / Sharing state with handlers (Using the State extractor, Using request extensions, Using closure captures, Using task-local variables) / Building integrations for axum / Required dependencies / Examples / Feature flags".
- **Examples inventory** ([tokio-rs/axum examples dir](https://github.com/tokio-rs/axum/tree/main/examples), GitHub contents API, 2026-12-28): 57 entries including `jwt`, `oauth`, `sqlx-postgres`, `diesel-postgres`, `tokio-postgres`, `todos`, `key-value-store`, `customize-extractor-error`, `customize-path-rejection`, `consume-body-in-extractor-or-middleware`, `dependency-injection`, `error-handling`, `global-404-handler`, `request-id`, `tracing-aka-logging`. **No `lowdown`** — the task brief's reference to it does not match the current tree (it was an axum 0.6-era example; I did not verify when it was removed).
- **Working primary-source example of the pattern in the wild**: tower-sessions' `Session` extractor implements `FromRequestParts<S>` ([docs.rs trait impls](https://docs.rs/tower-sessions/0.15.0/tower_sessions/struct.Session.html)); axum-login's `AuthSession` is likewise an extractor (README). Both resolve credentials (cookie → session store → user) into handler arguments without middleware for the happy path.
- **axum 0.8.9** released 2026-04-14, MSRV 1.80 (crates.io versions API); repo pushed 2026-12-29, ★28,370. **axum-core 0.5.6** (crates.io updated 2025-12-27) is the trait crate third-party extractors build against (axum-login depends on `axum ^0.8.1` which re-exports the needed traits; axum-csrf per the prior report depends on `axum-core ^0.5.6`).
- **headers crate** 0.4.2 (2026-09-24, 198M downloads, [hyperium/headers](https://github.com/hyperium/headers)): "typed HTTP headers" — an option for parsing `Authorization`/cookie headers in a custom extractor, though not required (tower-sessions/axum-login parse their own).

### Inferences
- The project's existing conventions (feature-first layout, layers only in router.rs, `Result<_, ApiError>` handlers) map cleanly onto: one custom `AuthenticatedUser` extractor in `features/auth` that reads the session cookie or `Authorization` header via `FromRequestParts`, plus `SessionManagerLayer` in router.rs — no middleware crate is required for the token path.
- The absence of lowdown means "the official lowdown tutorial" is not a citable primary source anymore; docs.rs/axum's own sections plus the `todos`/`jwt`/`oauth` examples are the current official material.

### Gaps
- I did not open the `todos` or `jwt` example sources to confirm their exact 0.8 idioms; the prior report verified `examples/jwt` uses HS256 with a shared secret.
- When lowdown was removed from the examples tree was not verified.

---

## 6. tower-http's BasicAuth — it does not exist (question A4, correction)

### Takeaway
The research brief lists "tower-http's BasicAuth as a building block", but **tower-http does not provide a BasicAuth middleware in any version I checked**. The `tower_http::auth` module (feature `auth`) contains only `AddAuthorization`, `AsyncRequireAuthorization`, and `RequireAuthorization` — verified in the source trees at tags tower-http-0.4.4, 0.6.6, 0.6.11, and 0.7.1 (each contains exactly `add_authorization.rs`, `async_require_authorization.rs`, `require_authorization.rs`, `mod.rs`; no `basic_auth.rs`), and docs.rs module pages for 0.3.5, 0.4.8, 0.5.2, 0.6.0, 0.7.1 show no BasicAuth. HTTP Basic/Bearer/Digest *extractors* for Axum live in the third-party `axum-auth` crate (0.8.1, 2025-01-15, 1.22M downloads — already covered in the prior report's rejected/adjacent table).

### Cited Findings
- **Source trees** (GitHub contents API, 2026-12-28): [tower-http-0.4.4](https://github.com/tower-rs/tower-http/tree/tower-http-0.4.4/tower-http/src/auth), [tower-http-0.6.6](https://github.com/tower-rs/tower-http/tree/tower-http-0.6.6/tower-http/src/auth), [tower-http-0.6.11](https://github.com/tower-rs/tower-http/tree/tower-http-0.6.11/tower-http/src/auth), and master (=0.7.1 line): identical 4-file listing, no basic_auth module. The master `auth/mod.rs` doc comment: "Authorization related middleware. pub mod add_authorization; pub mod async_require_authorization; pub mod require_authorization;" with re-exports `AddAuthorization`, `AddAuthorizationLayer`, `AsyncAuthorizeRequest`, `AsyncRequireAuthorization`, `AsyncRequireAuthorizationLayer`.
- **docs.rs checks**: `tower_http::auth` module pages for 0.3.5, 0.4.8, 0.5.2, 0.6.0, 0.7.1 — no BasicAuth item (note: the whole module is feature-gated ("Available on crate feature auth only"), so the docs.rs checks alone would be weaker evidence; the source-tree checks are decisive for 0.4.4/0.6.x/0.7.1).
- **Changelog**: no BasicAuth/DigestAuth entries found in tower-http's CHANGELOG (searched the full file, 36.5 KB); the only "basic" mention is a clippy-style lint note ("`auth::require_authorization` is too basic for real-world. (#591)").
- **axum-auth 0.8.1** (crates.io API; [owez/axum-auth](https://github.com/owez/axum-auth)): "High-level http auth extractors for axum"; 1,221,109 total / 225,080 recent downloads; last crates.io update 2025-01-15; the prior report characterized it as "HTTP auth extractors (Basic/Bearer/Digest) only — no sessions, passwords, or MFA".
- **tower-http 0.7.1** released 2026-08-31; repo ★1,016, pushed 2026-12-29; 300M recent downloads. The project already uses tower-http for CORS/trace.

### Inferences
- Any plan that assumed `tower_http::auth::BasicAuth` as a building block needs correcting: Basic auth for Axum would come from `axum-auth` (third-party, single maintainer, ~11 months since last release) or a hand-rolled extractor (trivial: parse `Authorization: Basic`, base64-decode, constant-time compare against stored hashes — but for email/password login, Basic auth is generally the wrong transport anyway; the prior report's email/password + session/token plan doesn't need it).
- `AsyncRequireAuthorization`/`RequireAuthorization` are the tower-http primitives that *would* underpin a custom auth layer, if a tower-style (rather than extractor-style) approach were preferred; the project's existing layer-in-router.rs convention is compatible with either.

### Gaps
- Whether tower-http ever shipped BasicAuth in 0.1.x–0.3.x was not checked below 0.3.5; irrelevant to current adoption but noted for completeness.
- axum-auth's internals (whether its BasicAuth extractor does constant-time comparison) were not inspected.

---

## 7. Crypto and support crates (question B)

### Takeaway
The password-hashing pair (`argon2` 0.6.0 + `password-hash` 0.6.1, both RustCrypto, both MSRV 1.85) is current and framework-agnostic; `jsonwebtoken` 12.0.0 (MSRV 1.88) covers HS/RS/PS/ES/EdDSA behind a pluggable crypto backend; `rand` 0.10.5 + `getrandom` 0.4.4 are the high-entropy source for API keys — but note **rand 0.10 renamed `RngCore` to `Rng`** (the old name is a deprecation stub in rand-core 0.10), and tower-sessions-core still pins rand ^0.9, so both rand generations coexist in a real dependency graph. For constant-time token comparison, `subtle` (dormant since mid-2024 but frozen-stable, and already an axum-login dependency) and `constant_time_eq` (active, 0.6.2 on 2026-11-25) are the two options. Expiry handling: the tower-sessions family standardizes on **`time`** (0.3.55); chrono (0.4.46) is equally active and is what the abandoned SeaORM store used alongside time — either works with SeaORM's `DateTimeLikeColumn`.

### Cited Findings
- **argon2 0.6.0** (2026-08-27, MSRV 1.85 per crates.io `rust_version`; README badge says "rustc 1.87+" — discrepancy flagged): "Pure Rust implementation of the Argon2 password hashing function… Argon2d: maximizes resistance to GPU cracking attacks; Argon2i: optimized to resist side-channel attacks; **Argon2id: (default) hybrid**" ([argon2 README](https://github.com/RustCrypto/password-hashes/tree/master/argon2)). Usage API (docs.rs/source): `argon2::Argon2::default()` → "Argon2 with default params (Argon2id v19), generating a random salt" → `hash_password` → PHC string (`$argon2id$v=19$…`); verification via `password_hash::{PasswordHasher, PasswordVerifier}`. Parameters type ([argon2/src/params.rs](https://github.com/RustCrypto/password-hashes/blob/master/argon2/src/params.rs)): `Params { m_cost (kibibytes, ≥ 8*p_cost), t_cost (iterations), p_cost (parallelism), keyid, data (associated data), output_len }` — the OWASP-relevant knobs (memory, iterations, parallelism, variant) are all exposed; `no_std`/`no_alloc` support. 103.7M total downloads.
- **password-hash 0.6.1** (2026-04-08, MSRV 1.85; note 0.6.0 was **yanked** — crates.io versions API): traits `PasswordHasher`/`PasswordVerifier`/`phc::PasswordHash`; "Traits which describe the functionality of password hashing algorithms" ([RustCrypto/traits](https://github.com/RustCrypto/traits)); 191.5M downloads. The argon2 crate re-exports it as `argon2::password_hash`.
- **jsonwebtoken 12.0.0** (2026-11-13, MSRV 1.88): algorithms "HS256, HS384, HS512, RS256, RS384, RS512, PS256, PS384, PS512, ES256, ES384, EdDSA" ([README](https://github.com/Keats/jsonwebtoken)); **two crypto backends via features, `aws_lc_rs` or `rust_crypto`, "at most one of which must be enabled"**; "If you select neither feature, you need to provide your own `CryptoProvider`"; custom header fields via `Extras`; standalone JWS encode/decode (`jsonwebtoken::jws`); claims validation covers aud/exp/iat/iss/nbf/sub. 295.0M downloads; repo ★2,117, pushed 2026-12-05.
- **rand 0.10.5** (2026-12-09): "Built over a standard RNG trait: `rand_core::RngCore`" (README — note the README's own link now 404s onto the deprecated stub); docs.rs rngs module: "**SysRng** is a stateless interface over the operating system's random number source… **ThreadRng**, provided by `crate::rng()`, is a handle to a thread-local generator with periodic seeding from SysRng" ([docs.rs/rand](https://docs.rs/rand/latest/rand/rngs/)). **API change**: rand 0.10.5 depends on `rand_core ^0.10.0` + `getrandom ^0.4.0` (crates.io API); the [rand-core 0.10.1 RngCore page](https://docs.rs/rand-core/0.10.1/rand_core/trait.RngCore.html) is a deprecation stub ("DEPRECATED: stub trait to print a deprecation warning and aid discovering that `Rng` is the replacement"); the live trait is `rand_core::Rng` with required methods `next_u32`, `next_u64`, **`fill_bytes(&mut self, dst: &mut [u8])`** ([docs.rs/rand-core 0.10.1 trait.Rng](https://docs.rs/rand-core/0.10.1/rand_core/trait.Rng.html)). So the high-entropy API-key pattern in rand 0.10 is `rand::rng().fill_bytes(&mut buf)` (or getrandom 0.4.4 directly); code written against rand 0.8/0.9's `RngCore`/`thread_rng()` names will not compile unchanged against 0.10.
- **Ecosystem mid-migration**: tower-sessions-core 0.15.0 depends on `rand ^0.9` (crates.io API) while rand 0.10.5 is current — both semver-incompatible majors coexist in any graph containing tower-sessions 0.15 + rand 0.10. Not a conflict (cargo handles it), but a reason to expect rand-0.10-style code in new projects and rand-0.9-style code in older ones.
- **getrandom 0.4.4** (2026-12-07): "A small cross-platform library for retrieving random data from system source" ([rust-random/getrandom](https://github.com/rust-random/getrandom)); 3.24B downloads. The argon2 crate's random-salt generation is gated on its `getrandom` feature (docs.rs usage note: "example requires `getrandom` feature is enabled").
- **Constant-time comparison**: `subtle` 2.6.1 (2024-06-24; [dalek-cryptography/subtle](https://github.com/dalek-cryptography/subtle) ★317, last push 2024-08-03 — dormant but stable/frozen; "Pure-Rust traits and utilities for constant-time cryptographic implementations"; 1.07B downloads) is what axum-login uses (`subtle ^2.5.0`, having replaced `ring` in 0.15.1 for wasm-friendliness). `constant_time_eq` 0.6.2 (2026-11-25; [cesarb/constant_time_eq](https://codeberg.org/cesarb/constant_time_eq), active, 473M downloads; "Compares two equal-sized byte strings in constant time") is the actively-released alternative. For hashed-token lookup (§9), constant-time comparison matters only if comparing raw secrets; comparing SHA-256 digests via a normal equality check on fixed-size hashes is the more common pattern (Loco keys sessions by SHA-256 — §10).
- **time vs chrono**: both active — time 0.3.55 (2026-08-01, ★1,445, pushed 2026-10-16) and chrono 0.4.46 (2026-12-10, ★4,038, pushed 2026-12-14). The session ecosystem standardizes on **time**: tower-sessions 0.15.0 (`time ^0.3.29` serde), tower-sessions-core 0.15.0 (`time ^0.3.29`), tower-sessions-sqlx-store 0.16.0 (`time ^0.3.55`), and the sqlx-store README examples use `time::Duration`. The abandoned seaorm-store used both (`chrono ^0.4.41` + `time ^0.3.41`). jsonwebtoken uses `usize` UNIX timestamps in claims. SeaORM supports both via column features (the seaorm-store enabled sea-orm features `time` + `with-time`).

### Inferences
- For Tabby: argon2 0.6.0 + password-hash 0.6.1 fit the repo's 1.85 MSRV floor; jsonwebtoken 12 would force a bump to 1.88 (as the prior report noted). If the team adopts rand 0.10 for key generation, they should write against `rand_core::Rng`/`fill_bytes` names, not the deprecated `RngCore`.
- The `time`-vs-chrono question is mostly settled by inertia within the session stack: expiry types crossing the tower-sessions boundary will be `time` types; SeaORM entities can use either for `expires_at`-style columns.

### Gaps
- OWASP's own password-storage guidance (e.g. the OWASP Password Storage Cheat Sheet's Argon2id parameters) was not fetched — this notes file sticks to crate-exposed parameters; the mapping "m_cost/t_cost/p_cost → OWASP-recommended values" is left to synthesis.
- Whether argon2 0.6.0's actual MSRV is 1.85 (crates.io) or 1.87 (README badge) could not be resolved; the crates.io `rust_version` field is treated as authoritative above.
- jsonwebtoken 12's `aws_lc_rs` vs `rust_crypto` backend trade-offs (performance, FIPS, wasm) were not benchmarked.

---

## 8. OAuth/OIDC client-side crates (question C)

### Takeaway
Surface check only, per the brief: `openidconnect` moved 4.1.0 → **4.1.1** and `oauth2` moved 5.0.0 → **5.1.0**, both stamped 2026-12-29 UTC by the crates.io API (within days of the prior report's snapshot). Both are ramosbugs client-side libraries (relying-party/OAuth2 client), both repos were pushed 2026-12-29, and neither implements an authorization *server* — consistent with the prior report's finding that they are client-only and out of scope for the confirmed requirements (no third-party OAuth client onboarding).

### Cited Findings
- **openidconnect 4.1.1**: crates.io API shows max_version 4.1.1, created 2026-12-29 (prior report recorded 4.1.0, 2026-10-31); 21.6M total / 7.4M recent downloads; [ramosbugs/openidconnect-rs](https://github.com/ramosbugs/openidconnect-rs) ★648, 87 open issues, pushed 2026-12-29; description "OpenID Connect library". The prior report verified via docs.rs that it is a client (discovery, Auth Code + PKCE, ID-token verification) and "does not implement a complete OIDC Provider".
- **oauth2 5.1.0**: crates.io API shows max_version 5.1.0, created 2026-12-29 (prior report recorded 5.0.0, 2025-01-21); 77.1M total / 22.9M recent; [ramosbugs/oauth2-rs](https://github.com/ramosbugs/oauth2-rs) ★1,214, 52 open issues, pushed 2026-12-29; "An extensible, strongly-typed implementation of OAuth2"; Apache-2.0. This is the crate Axum's own `oauth` example (Discord) uses per the prior report.
- Neither crate appeared in the prior report at these versions; the bumps are the only snapshot changes in 5 days (§1).

### Inferences
- If OIDC login delegation is ever adopted, the client-side story remains these two crates (actively maintained, same author, client-only); the resource-server/JWKS-validation side would still be josekit/jsonwebtoken-plus-hand-rolled per the prior report. Nothing here changes the confirmed-requirements plan (email/password now).

### Gaps
- The 4.1.1/5.1.0 release notes/changelogs were not fetched (only version metadata); the bumps could be anything from dependency updates to breaking API changes.

---

## 9. SeaORM integration for auth tables (question D)

### Takeaway
The repo's existing SeaORM notes already cover the migration workflow (sea-orm-migration 2.0.4, `sea-orm-cli migrate init`, `seaql_migrations` tracking table, unique-key `find_by_email` generation from `#[sea_orm(unique)]`) — cross-referenced, not re-derived. New primary-source findings specific to auth: (1) the official SeaORM **book has no auth/session chapter** (the book index page contains no "auth" match), so user/credential table design is left to app examples; (2) **Loco's demo app shows the canonical user/credential table shape** via a real sea-orm-migration file: `id PkAuto, pid Uuid, email StringUniq, password String, api_key StringUniq, reset_token, email_verification_token, magic_link_token + expiry timestamps` — note it stores an `api_key` column on the users table itself; (3) **hashed-token lookup guidance from a production framework**: Loco's session stores are "keyed by [SHA-256 of the session id], so a leaked table or key dump cannot be replayed as cookies" — store the digest, look up by digest (PK/unique index), never the raw secret; (4) **sessions in SQL via SeaORM are precedented**: Loco's `database` session store runs hand-written SQL through SeaORM's `ConnectionTrait`/`execute_raw` (Postgres + SQLite only, MySql explicitly rejected), creating `loco_sessions` + `loco_remember_tokens` idempotently on first use — i.e., even a SeaORM-using framework chose raw statements over entities for its session table; (5) the abandoned seaorm-store's migration shows the index-on-expiry pattern for cleanup scans (§3).

### Cited Findings
- **Book has no auth chapter**: the SeaORM book index page ([sea-ql.org/SeaORM/docs/](https://www.sea-ql.org/SeaORM/docs/)) contains no "auth" match (fetched 2026-12-28). The existing notes already document the migration pages (`migrate init`, `MigrationTrait`, seeding-data page) — unchanged here; sea-orm-migration 2.0.4 released 2026-09-27 alongside sea-orm/sea-orm-cli 2.0.4 (crates.io API).
- **Loco users migration** ([examples/demo/migration/src/m20220101_000001_users.rs](https://github.com/loco-rs/loco/blob/master/examples/demo/migration/src/m20220101_000001_users.rs)): `create_table(m, "users", &[("id", ColType::PkAuto), ("pid", ColType::Uuid), ("email", ColType::StringUniq), ("password", ColType::String), ("api_key", ColType::StringUniq), ("name", ColType::String), ("reset_token", ColType::StringNull), ("reset_sent_at", ColType::TimestampWithTimeZoneNull), ("email_verification_token", …), ("email_verified_at", …), ("magic_link_token", …), ("magic_link_expiration", …)], &[])` — using `loco_rs::schema::*` helpers over sea-orm-migration. This is a Rails/Devise-shaped credential schema in a real SeaORM migration.
- **Loco session-store design** ([src/auth/session_store/mod.rs](https://github.com/loco-rs/loco/blob/master/src/auth/session_store/mod.rs) doc comment): signed random session id (256 bits, OS-seeded CSPRNG) in the cookie; server-side data/expiry/user; "The stores never see the raw id: they are keyed by its SHA-256"; server-side sessions live `auth.session.ttl` (default 1 day, sliding); cookie has no Max-Age; remember-me follows "Devise's `rememberable` shape": signed cookie holds `series` + `token`; server keeps series, user, generation counter; token of generation g is `HMAC-SHA256(cookie signing key, series | g)`; rotation with compare-and-swap; "A token that is neither the current nor the just-replaced one means a stolen cookie was replayed" (reuse detection truncates the family — the doc comment continues past the fetch window).
- **Loco database store implementation** ([src/auth/session_store/db.rs](https://github.com/loco-rs/loco/blob/master/src/auth/session_store/db.rs) header): "`loco_sessions` and `loco_remember_tokens`, created idempotently on first use… on Postgres and `SQLite`"; uses `sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, TransactionTrait, Value}` and `conn.execute_raw(...)`; hand-rolls `?` → `$1,$2…` placeholder translation per backend; MySql explicitly errors ("auth.session.store `database` supports Postgres and SQLite"); PURGE_BATCH 500 for expired-row deletion; a Postgres advisory-lock-style DDL serialization trick for concurrent first-boot DDL races.
- **Hashed-token indexing**: the seaorm-store migration creates an index on `expiry_date` "for efficient cleanup" (§3); Loco's SHA-256 keying (§10 of these notes / §3 above) is the primary-source statement that lookup keys should be digests, not raw secrets. The existing SeaORM notes document that `#[sea_orm(unique)]` fields generate `find_by_email`-style methods and that 2.0's typed `COLUMN` constants enforce value types at compile time — the same mechanism applies to a `token_hash` column with a unique index.
- **Cross-reference**: the existing notes' §3 (migrations) and §5 (Axum integration: `Database::connect` once, share via State/Extension) apply verbatim to auth tables; nothing in this research contradicts them.

### Inferences
- A Tabby auth schema in SeaORM 2.x would plausibly be: `user` (id, email unique, password_hash, timestamps), plus separate tables for API keys/PATs (token_hash unique-indexed, user_id FK, expiry, last_used_at, scopes), refresh tokens (hashed, device-scoped, family/generation for reuse detection), and optionally `session` (id-hash PK or unique, user_id, expiry_date indexed) if the tower-sessions path is taken — all expressible with the entity/unique-index patterns the existing notes document.
- Loco's choice to store sessions via raw statements through SeaORM's connection (rather than entities) suggests the session table is often treated as infrastructure rather than domain — either approach works with one `DatabaseConnection`; the entities-vs-raw-SQL choice for the session table is a style decision, not a capability one.

### Gaps
- The Loco remember-me doc comment was truncated mid-sentence at the fetch window; the full reuse-detection behavior (what happens to the family on replay) should be read in full before being relied on as a design template.
- No official SeaORM guidance on auth-table indexing beyond the above was found (the book has no auth chapter); any "index hashed tokens" advice beyond Loco's practice and the seaorm-store's expiry index is inference.

---

## 10. Existing full examples: Loco, torii, better-auth, GitHub search (question E)

### Takeaway
**Loco** (loco-rs/loco) is the one prominent, actively-developed Rust+Axum+SeaORM framework with shipped auth scaffolding: loco-rs 1.4.0 (2026-11-30), ★9,838, repo pushed 2026-12-29, MSRV 1.94/edition 2024. Its framework crate carries auth features (`auth` pulls argon2+hmac+sha2+base64; `auth_session` uses axum-extra/cookie-signed; `auth_session_encrypted` uses cookie-private; `auth_oauth` pulls reqwest), with `src/auth/session.rs` (cookie session + `CurrentUser` extractor — "Rails' `session` plus Devise's `current_user`") and `src/auth/session_store/{db.rs, redis.rs}` (§9). Its `examples/demo` app ships a full email/password + magic-link auth flow (controllers/auth.rs, mailers for welcome/forgot/magic-link, users migration, request tests for register/login/reset/magic-link), and `examples/reference_spa` pairs it with a React SPA (Login/Register/RequireAuth/token.ts). Other candidates are small: **torii** (cmackenzie1/torii-rs) is a "modular authentication ecosystem" with a SeaORM storage plugin (`torii-storage-seaorm` 0.5.2, 27,798 downloads) but crates.io activity stopped 2025-12-23; **better-auth** (better-auth-rs/better-auth-rs) is at 1.0.0-alpha.5 (23,418 downloads, updated 2026-10-21) and self-describes as "The most comprehensive authentication framework for Rust". GitHub search for mature Axum+SeaORM auth *applications* returns only ★1–2 templates — there is no prominent public example of the exact Tabby shape (Axum 0.8 + SeaORM 2.x + sessions + hashed API tokens) beyond Loco's framework-level scaffolding.

### Cited Findings
- **Loco**: loco-rs 1.4.0 released 2026-11-30 (crates.io API), `rust_version: 1.94`, edition 2024; features include `auth = [dep:hmac, dep:sha2, dep:base64, dep:argon2]`, `auth_session = [auth, axum-extra/cookie-signed, dep:cookie]`, `auth_session_encrypted = [auth_session, axum-extra/cookie-private]`, `auth_oauth = [auth_session_encrypted, dep:reqwest]`, `default` includes auth+generators+mailer+db-sqlite+db-postgres (crates.io version features). Repo [loco-rs/loco](https://github.com/loco-rs/loco): ★9,838, 461 forks, 46 open issues, pushed 2026-12-29. Note: the prior SeaORM notes called the SeaQL/loco repo a fork — the canonical framework repo is loco-rs/loco (this is the one with 9.8k stars).
- **Loco auth source files** (repo tree, fetched 2026-12-28): `src/auth/session.rs` ("A cookie session and `CurrentUser` extractors — Rails' `session` plus Devise's `current_user`. The session is a small JSON map stored in one signed cookie (`auth.session.cookie_name`, default `loco_session`). It is tamper-evident but **readable** by the browser, so keep it to identifiers; it carries its own expiry (`auth.session.max_age`, default 30 days) that the server enforces regardless of what the browser does with `Max-Age`."), `src/auth/session_store/{mod.rs, db.rs, redis.rs, tests.rs}`, `src/controller/middleware/auth_session.rs`, plus `forgery_protection.rs` middleware. Examples: `examples/demo` (auth controller, mailers/auth/{forgot,magic_link,welcome}, migration users table, tests/requests/auth.rs with snapshots for register/login/reset/magic-link/invalid-password) and `examples/reference_spa` (frontend/src/auth/{Login,Register,RequireAuth}.tsx, token.ts). An `evals/` directory contains LLM-eval task fixtures (user-search, purge-unverified etc.) — evidence of active 2026 development.
- **Loco's cookie-session default is client-readable**: per the session.rs doc comment, the default store is a signed (not encrypted) cookie carrying identifiers — server-side stores (`database`, `redis`) exist for when session state must live server-side (§9). Relevant contrast for Tabby's revocation requirements (opaque tokens need server-side state).
- **torii**: crates.io API — torii 0.5.3, 34,298 total / 1,104 recent downloads, updated 2025-12-23; torii-storage-seaorm 0.5.2, 27,798 downloads, updated 2025-12-23; repo [cmackenzie1/torii-rs](https://github.com/cmackenzie1/torii-rs); description "A modular authentication ecosystem for Rust applications". No crates.io activity in >12 months as of the research date.
- **better-auth**: crates.io API — 1.0.0-alpha.5, 23,418 total / 13,604 recent, updated 2026-10-21; repo [better-auth-rs/better-auth-rs](https://github.com/better-auth-rs/better-auth-rs); self-description "The most comprehensive authentication framework for Rust". Alpha stage; not examined further (out of scope per the brief's "surface check" framing for C, and not part of the prior report's recommendations).
- **GitHub search results** (search API, 2026-12-28): `seaorm auth axum` → IKHINtech/axum-sqlx-utoipa (★2, JWT auth, SeaORM, Postgres, pushed 2025-12-31), Rip-07/wake-on-lan (★2, API-key auth, pushed 2026-12-27), EpicB/locknut (★2, "Batteries-included Rust backend on axum, SeaORM, Postgres and Redis. JWT auth"), Akshay2642005/rust-starter (★1, "Better Auth, SeaORM + Postgres"), marcosdanielr/rust_ddd_auth_api (★1), davigledson/template-backend-rust (★1, pushed 2026-12-14), 4H1R/bracel (★1). `tower-sessions seaorm` → only Himmelschmidt/tower-sessions-seaorm-store (★2). All ★1–2; none present as mature references.
- **SeaORM's own examples** (GitHub contents API): `examples/` contains `axum_example` (with `entity/`, `migration/`, `api/`, `src/` — no auth-specific example; the entity dir was not itemized beyond Cargo.toml/src at the example root), plus actix/rocket/poem/salvo/tonic/graphql/loco examples (consistent with the existing notes' §5 inventory).

### Inferences
- Loco is the only primary-source "full example" of the target shape (Axum controllers + SeaORM + session/remember-me auth + SPA reference), but adopting it is a framework decision far beyond auth (MSRV 1.94, Rails-style conventions); its value here is as a pattern library — Devise-shaped remember-me with generation counters and reuse detection, SHA-256-keyed session stores, DB-vs-Redis store duality.
- The absence of any prominent third-party Axum+SeaORM auth application in search reinforces the prior report's conclusion: the ecosystem answer is composition (tower-sessions + a store + argon2 + hand-rolled token tables behind one extractor), not a single framework crate.

### Gaps
- Loco's `auth_session.rs` middleware and `forgery_protection.rs` were located but not read; CSRF posture of Loco's default config is unverified.
- better-auth and torii were surface-checked only (versions/dates/descriptions); neither was evaluated for fitness.
- The sea-orm `examples/axum_example` inner structure (entity/, api/) was listed but not opened; whether it contains any user/auth entity was not confirmed (the root listing shows `entity` and `migration` dirs exist).

---

## 11. Consolidated gaps

1. **axum-login JSON-401 spike** (carried over from the prior report): whether the 0.19 `require` builder's type-erased handlers can produce the project's `ApiError` envelope without fighting redirect semantics — still unspiked; §4 documents the surface that would need to be spiked.
2. **rand 0.9/0.10 coexistence**: tower-sessions-core pins rand ^0.9 while rand 0.10.5 (with the `RngCore`→`Rng` rename) is current; any Tabby code using rand should pick 0.10 names deliberately (§7).
3. **argon2 MSRV discrepancy** (1.85 crates.io vs 1.87+ README badge) unresolved (§7).
4. **oauth2 5.1.0 / openidconnect 4.1.1 release contents** not fetched (version metadata only) (§8).
5. **Loco remember-me reuse-detection doc comment** truncated at fetch window; read in full before using as a template (§9).
6. **tower-sessions ID-generation entropy** verified only via dependency metadata (rand ^0.9), not source (§3).
7. **sqlx-store SQLite expiry column semantics** (integer units) unconfirmed (§3).
8. Reddit/community sentiment was out of scope for this pass; all findings above are primary-source (crates.io API, docs.rs, GitHub source/API, official project docs).