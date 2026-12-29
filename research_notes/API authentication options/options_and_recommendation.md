# API authentication: options and recommendation — synthesis as of December 2026

Synthesis of [industry_patterns.md](industry_patterns.md) and [rust_axum_ecosystem.md](rust_axum_ecosystem.md)
(same directory; both fetched 2026-12-28 against primary sources), judged against the
confirmed requirements in [reports/Axum authentication libraries 2026.md](../../reports/Axum%20authentication%20libraries%202026.md):
direct API users are the **same end users** via curl/scripts; email/password only for
now; SSR + SPA + native mobile; own frontend and power users only (no third-party
OAuth client onboarding); SeaORM 2.x (PostgreSQL + SQLite) as the data layer.

The question this answers: **what is the best solution, typically, for two client types
— users hitting the API directly and users arriving through a future frontend app —
given a SeaORM backend?**

---

## 1. The answer, in one paragraph

Every major platform studied (Stripe, GitHub, Twilio, Plaid, OpenAI, Google Cloud) and
every current standard (OAuth 2.1 draft, RFC 9700, RFC 10017, OWASP) converges on the
same shape for this exact problem: **one identity (the user), two credential families
that resolve to it — a server-side session for browser form factors, and a long-lived
opaque bearer token ("personal access token") for direct/script/mobile access.** No
platform offers a single credential type for both paths, and none unifies them at the
transport level; they unify at the identity level. GitHub states the rule explicitly:
"a token cannot grant additional access capabilities to a user." For a first-party,
same-origin frontend, the standards recognize a plain server-side session — OAuth is
not required at all (RFC 10017 §7.1 treats the no-OAuth same-origin case as out of
its scope). SeaORM fits this design cleanly: the users/tokens/sessions tables are
ordinary entities with unique-indexed hashed columns, managed by sea-orm-migration like
any other table.

## 2. Options considered

### Option A — One credential type for everything: bearer tokens only

Email/password login returns an opaque token; the SPA stores it (localStorage or a
cookie set by JS); curl and mobile send `Authorization: Bearer`.

- **Verdict: rejected for the browser path.** RFC 10017 §8 and OWASP agree that no
  browser storage mechanism (localStorage, sessionStorage, IndexedDB, JS-visible
  cookie) protects a token from malicious JavaScript; a script-held bearer token in a
  browser is readable by any XSS. The OWASP JWT sheet says the same of stateless
  sessions generally: revocation, logout, and privilege-change all end up requiring
  server-side state anyway. Bearer-only still works fine for curl/scripts and native
  mobile (no cookie jar there), which is why it survives as *half* of Option B.

### Option B — Two credential families, one identity (GitHub model) ✅ recommended

- **Web (SSR/SPA): server-side session.** Cookie carries an opaque, high-entropy
  session ID (≥128 bits, prefer ≥160 — OWASP Session Management sheet); state lives
  in the database via SeaORM; cookie is `__Host-`-prefixed, `Secure; HttpOnly;
  SameSite=Strict` (OWASP + RFC 10017 §6.1.3.2 MUST/SHOULD). Session ID regenerated
  on login (fixation defense). Instant revocation = delete the row.
- **Direct API (curl/scripts): personal access tokens.** 256-bit CSPRNG value with a
  type prefix (industry-wide convention: Stripe `sk_`/`rk_`/`pk_`, GitHub
  `ghp_`/`github_pat_`/`ghs_`); shown **once** at creation (Stripe/Twilio/GitHub all
  use one-time reveal); stored only as a fast hash (SHA-256 is sufficient for
  high-entropy tokens — OWASP: "password hashing algorithms are unnecessary" for
  random verifiers; Argon2id is for human-chosen passwords); unique-indexed on the
  hash for lookup; metadata per OWASP Secrets Management sheet (name/note, created,
  last_used_at, expires_at, revoked).
- **Native mobile:** same PAT mechanism in v1 (a token created in app settings works
  from the device). The more formal pattern — short-lived access tokens + rotating,
  device-scoped refresh tokens with family/generation reuse detection (Loco/Devise
  shape) — is a later refinement, not a v1 requirement.
- **Unification: one `AuthenticatedUser` extractor** (a `FromRequestParts` impl in
  `features/auth`) that resolves session cookie *or* bearer header to the same user
  identity. Handlers never see the difference. This is the single most important
  design decision and matches the Dec 23 library report.
- **Verdict: recommended.** It is what the platforms do, what the standards
  recognize for a first-party frontend, and what the ecosystem composition
  (tower-sessions + argon2 + hand-rolled token tables) supports without fighting any
  crate.

### Option C — Stateless JWTs for everything

- **Verdict: rejected for now.** OWASP's JWT sheet explicitly steers traditional web
  apps to server-side opaque sessions; revocation/logout/privilege-change would
  require reintroducing server-side state (denylists keyed on `jti` have documented
  malleability pitfalls). There is no cross-service token validation requirement here
  that would justify statelessness. `jsonwebtoken` 12 also forces a `rust-version`
  bump 1.85 → 1.88. Revisit only if the API is ever split across services or an
  external IdP arrives.

### Option D — External identity provider (Clerk/Auth0/Keycloak/Supabase Auth)

- **Verdict: rejected for now, kept as the named flip condition.** It would make the
  API a pure resource server and delete most of Option B's code, but it moves user
  identity off-platform, adds a vendor dependency and cost, and contradicts the
  confirmed "own frontend, email/password" scope. The ecosystem research found no
  mature Rust-side alternative need: the client-side crates (`openidconnect` 4.1.1,
  `oauth2` 5.1.0) exist and are maintained if OIDC ever arrives, but nothing in the
  current requirements needs them.

### Option E — Self-hosted OAuth 2.1 authorization server

- **Verdict: rejected — wrong tool for the confirmed requirements.** The OAuth 2.1
  draft (§4.2) restricts the client-credentials grant to confidential clients by a
  MUST; a user's curl script is not one. The platform PAT path (Option B) is a
  non-OAuth, platform-issued credential — which is exactly how GitHub/Stripe/Twilio
  implement "the same human authenticating a script." Building an AS only becomes
  necessary if Tabby opens a public API for third-party apps, which is explicitly out
  of scope. If that day comes: authorization-code + PKCE (S256) for any browser
  client, system-browser + PKCE + loopback for native (RFC 8252), and RFC 9700
  §4.15's warning applies — keep client-identity and user-identity namespaces
  distinct so the resource server can tell them apart.

## 3. The SeaORM impact (the question that was asked)

SeaORM changes **nothing about the architecture** of Option B — it changes one
implementation choice inside it: **where the web session rows live.**

- `tower-sessions` 0.15.0's `SessionStore` trait is tiny (3 required methods:
  `save`/`load`/`delete`, plus provided `create`) — small enough that a custom store
  over the app's SeaORM `DatabaseConnection` is a contained, auditable unit (~200–300
  LOC including the expiry index and cleanup task).
- **Precedent:** Loco (loco-rs 1.4.0, ★9,838, pushed 2026-12-29) ships exactly this
  — a `database` session store running hand-written SQL through SeaORM's
  `ConnectionTrait`/`execute_raw` for Postgres + SQLite, keying session rows by the
  **SHA-256 digest** of the session ID ("a leaked table or key dump cannot be replayed
  as cookies"), with Devise-style remember-me (generation counters, reuse detection)
  as a later layer.
- The maintained alternative, `tower-sessions-sqlx-store` 0.16.0, stores
  `(id text PK, data MessagePack blob, expiry_date)` via its own raw-SQL `migrate()`
  — it **bypasses SeaORM and sea-orm-migration entirely**, adding a second table
  family with dialect differences (timestamptz vs integer expiry).
- The only community SeaORM store (`tower-sessions-seaorm-store` 0.1.1) is
  author-declared inactive, Postgres-only in practice, and pinned to sea-orm 1.1 /
  tower-sessions 0.14 — not a viable base to fork.

**Recommendation:** implement the custom `SessionStore` over the SeaORM connection
(option B2 below), because it keeps "one ORM, one migration story, SQLite+Postgres
portability" intact and the session table then lives in sea-orm-migration with typed
columns and indexes. The cost is owning ~200–300 LOC that the sqlx store provides
tested. This is the one genuine trade-off in the whole design; see §5.

Everything else SeaORM touches is routine and already documented in the repo's
existing notes: `user`/`api_token` entities with `#[sea_orm(unique)]` generating
`find_by_*` methods, typed `COLUMN` constants enforcing value types, migrations via
`sea-orm-migration` 2.0.4.

## 4. Recommended v1 design (Option B, SeaORM-backed)

### Schema (sea-orm-migration)

| Table | Columns (essentials) | Notes |
|---|---|---|
| `user` | `id` PkAuto, `email` (unique), `password_hash` (Argon2id PHC string), `created_at`, `updated_at` | Argon2id at OWASP minimum m=19456/t=2/p=1; hash in `spawn_blocking` |
| `api_token` | `id`, `user_id` FK, `token_hash` (unique index), `display_hint` (prefix+last4), `name`, `expires_at` (null), `last_used_at`, `created_at`, `revoked_at` | Store SHA-256 of the full token, never the raw value; show raw once at creation |
| `session` | `id_hash` (PK/unique), `user_id`, `data` (bytes), `expiry_date` (indexed) | Written by the custom `SessionStore`; index on expiry for the cleanup task |
| *(later)* `refresh_token` | family/generation columns | Mobile refinement, Loco/Devise reuse-detection shape |

### Flows

1. **Web login:** `POST /api/v1/auth/login` → Argon2id verify → create session with
   a fresh 256-bit ID (regeneration = fixation defense) → `Set-Cookie:
   __Host-tfy_session=...; Secure; HttpOnly; SameSite=Strict; Path=/`. Logout
   deletes the row server-side.
2. **Direct API:** user creates a PAT (`tbl_` + 256-bit random, shown once) →
   sends `Authorization: Bearer tbl_...` (header, never query string — OAuth 2.1
   §5.1 makes query-string bearer a MUST NOT and resource servers MUST ignore it).
3. **One extractor:** `AuthenticatedUser` resolves cookie→session-store→user or
   header→SHA-256→`api_token` lookup→user. Same type in every handler; MFA can later
   gate issuance without touching protected handlers.
4. **CSRF v1:** `SameSite=Strict` + require a custom header on state-changing
   requests (forces CORS preflight from foreign origins) per the Dec 23 report.
5. **Capability ceiling rule (GitHub):** a PAT can never exceed its owner's
   permissions — since direct users are the same end users, v1 PATs need no scopes;
   add a scopes column only if a use case appears.

### Crate choices (all re-verified 2026-12-28)

- `tower-sessions` 0.15.0 (session semantics: cookie, expiry, ID generation,
  collision-safe `create`) + the custom SeaORM `SessionStore` (§3).
- `argon2` 0.6.0 + `password-hash` 0.6.1 (both MSRV 1.85 — fit the repo floor).
- `rand` 0.10 for token/session-ID generation — write against the new `Rng` trait /
  `fill_bytes`, not the deprecated `RngCore` name (note: tower-sessions-core still
  pins rand ^0.9; both generations coexist harmlessly).
- No `jsonwebtoken`, no `openidconnect`/`oauth2`, no `axum-login` in v1 (the Dec 23
  report's posture: tower-sessions + thin extractor first; spike axum-login only if
  its JSON-401 contract ever becomes desirable).

### What would flip this

- Third-party API consumers → Option E (real OAuth AS work).
- External IdP decision → Option D; the API becomes a pure resource server.
- Multi-service token validation → Option C (JWTs) plus `josekit` for JWKS.

## 5. Open decisions for the project owner

1. **Session store:** custom SeaORM-backed `SessionStore` (~200–300 LOC owned,
   schema stays in sea-orm-migration, one ORM story) **vs** `tower-sessions-sqlx-store`
   0.16.0 (maintained, tested, MessagePack-compact, but a second table family created
   outside SeaORM by raw SQL). Recommendation: custom SeaORM store — it is the option
   consistent with the stated SeaORM preference and the Loco precedent shows it is
   small and production-proven.
   **DECIDED 2026-12-28: custom SeaORM store.** Implementation plan:
   [docs/auth-v1-plan.md](../../../docs/auth-v1-plan.md).
2. **PAT prefix/name** (e.g. `tbl_`) and whether v1 PATs get an expiry policy
   (GitHub fine-grained PATs: up to 1 year or none; auto-revoke after 1 year unused).
   Recommendation: prefix required, expiry optional/none in v1, track `last_used_at`.
3. **Cookie name + dev ergonomics:** `__Host-` prefix requires `Secure` (localhost
   is a secure context in modern browsers, but worth a note in docs/conventions).

## 6. Source basis

Every claim above traces to [industry_patterns.md](industry_patterns.md) (§1 platforms,
§2 standards, §3 OWASP, §4 sessions-vs-JWT, §5 BFF, §6 storage, §7 two-paths-one-
identity) or [rust_axum_ecosystem.md](rust_axum_ecosystem.md) (§1 version snapshot,
§2 tower-sessions, §3 session stores, §4 axum-login, §5 extractor patterns, §6
tower-http correction, §7 crypto crates, §9 SeaORM auth tables, §10 Loco/examples),
which cite primary sources inline (platform docs, RFCs/drafts, OWASP sheets,
docs.rs, crates.io API, GitHub source). The Dec 23 library report
([reports/Axum authentication libraries 2026.md](../../reports/Axum%20authentication%20libraries%202026.md))
supplies the confirmed requirements and the crate-rejection table.