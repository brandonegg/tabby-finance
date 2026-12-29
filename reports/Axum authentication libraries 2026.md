# Axum authentication libraries 2026

Authentication library selection for the `tabby-finance` API, judged against
the project's stated constraints: Axum 0.8, feature-first handlers returning
`Result<_, ApiError>`, middleware only in `router.rs`, no database yet, and
the confirmed requirements below.

## Requirements (confirmed by the project owner)

- Direct API users are the **same end users** using curl/scripts — not
  third-party developers or apps.
- **Email/password only for now.** MFA eventually (TOTP, passkeys/WebAuthn,
  etc.). No SSO initially; OpenID Connect possibly at some point.
- Frontend form factors to support: **SSR, SPA, and native mobile**.
- Intended for the project's own frontend and power users only — not a
  public API for other people's apps. Third-party OAuth client onboarding
  is therefore out of scope.

Method note: versions, release dates, download counts, maintainers, and
dependency requirements below were fetched from the crates.io API and
verified against docs.rs, the GitHub repositories, and the Axum/tokio-rs
source on 23 Dec 2026. Download counts are cumulative `downloads` /
`recent_downloads` from crates.io at fetch time. Where a claim could not
be verified from a primary source, it is flagged as unverified rather
than asserted.

## Headline finding: Axum/tokio-rs maintains no auth crate

The tokio-rs GitHub organisation has no authentication crate. The
auth-adjacent first-party code is:

- **`axum-extra`** (`tokio-rs/axum` repo, 0.12.7, 22 Dec 2026) — provides
  the `CookieJar` / `SignedCookieJar` / `PrivateCookieJar` extractors
  (`cookie`, `cookie-signed`, `cookie-private` features). This is the only
  tokio-rs-maintained piece usable for auth-adjacent work, and it is a
  cookie jar, not a session or login system.
- **Axum examples** — `examples/jwt` uses the third-party `jsonwebtoken`
  crate with an HS256 shared secret; `examples/oauth` (Discord) uses the
  third-party `oauth2` crate plus `async-session` with an in-memory
  `MemoryStore`, explicitly marked "Don't use this in production".
  Axum's own middleware documentation frames auth as something supplied
  by the Tower ecosystem, not by Axum itself.

Everything else below is third-party. The dominant third-party maintainer
for sessions is Max Countryman (`maxcountryman/tower-sessions`,
`axum-login`, `tower-sessions-stores`).

## Verified snapshot

| Crate | Latest | Released | Downloads (total / recent) | Repo | Axum 0.8 evidence |
|---|---|---|---|---|---|
| `tower-sessions` | 0.15.0 | 2026-02-01 | 5,531,250 / 1,811,240 | maxcountryman/tower-sessions | Deps: `axum ^0.8.1` |
| `tower-sessions-sqlx-store` | 0.16.0 | 2026-11-11 | 1,180,396 / 272,457 | maxcountryman/tower-sessions-stores | Deps: `axum ^0.8`, `tower-sessions ^0.15.0`, `sqlx ^0.9.0` |
| `tower-sessions-redis-store` | 0.17.0 | 2026-11-17 | 431,079 / 147,828 | maxcountryman/tower-sessions-stores | Not dependency-checked; same store repo |
| `axum-login` | 0.19.0 | 2026-11-21 | 1,868,160 / 832,909 | maxcountryman/axum-login | Deps: `axum ^0.8.1`, `tower-sessions ^0.15.0` |
| `axum-sessions` | 0.6.1 | 2023-10-13 | 438,902 / 11,782 | maxcountryman/axum-sessions | Superseded; see below |
| `axum-login-bearer` | 0.1.0 | 2025-12-19 | 91 / 32 | metatoaster/axum-login-bearer | 0.1.0, 91 downloads — not viable |
| `tower-cookies` | 0.11.0 | 2025-01-01 | 8,043,216 / 2,457,346 | imbolc/tower-cookies | Used internally by `tower-sessions` |
| `cookie` | 0.19.0-rc.0 | 2026-12-11 | 328,868,419 / 91,402,931 | SergioBenitez/cookie-rs | Underlying crate for `axum-extra` cookies |
| `argon2` | 0.6.0 | 2026-08-27 | 99,544,215 / 43,866,038 | RustCrypto/password-hashes | Framework-agnostic; MSRV 1.85 |
| `password-hash` | 0.6.1 | 2026-04-08 | 186,835,356 / 61,834,200 | RustCrypto/traits | Framework-agnostic; MSRV 1.85 |
| `jsonwebtoken` | 12.0.0 | 2026-11-13 | 290,007,178 / 94,069,204 | Keats/jsonwebtoken | Framework-agnostic; MSRV 1.88 |
| `josekit` | 0.11.1 | 2026-11-28 | 4,724,480 / 833,591 | hidekatsu-izuno/josekit-rs | Framework-agnostic |
| `openidconnect` | 4.1.0 | 2026-10-31 | 21,178,030 / 7,337,534 | ramosbugs/openidconnect-rs | Client only; MSRV 1.88 |
| `oauth2` | 5.0.0 | 2025-01-21 | 75,814,886 / 23,061,572 | ramosbugs/oauth2-rs | Client only |
| `axum-auth` | 0.8.1 | 2025-01-15 | 1,218,178 / 248,837 | owez/axum-auth | HTTP auth extractors only |
| `axum-csrf` | 0.12.0 | 2026-10-22 | 398,600 / 175,293 | AscendingCreations/AxumCSRF | Deps: `axum-core ^0.5.6`, `cookie ^0.18.2` |
| `webauthn-rs` | 0.6.3 | 2026-12-10 | 11,993,756 / 4,918,356 | kanidm/webauthn-rs | Framework-agnostic; MSRV 1.89 |
| `totp-rs` | 6.0.0 | 2026-08-06 | 15,181,314 / 4,671,984 | constantoine/totp-rs | Framework-agnostic; MSRV 1.88 |
| `totp-lite` | 2.0.1 | 2023-10-30 | 2,592,189 / 796,147 | fosskers/totp-lite | Stale since Oct 2023 |
| `async-session` | 3.0.0 | 2021-06-01 | 4,232,433 / 264,586 | http-rs/async-session | Stale; example-only |

Note on MSRV: the repo pins `rust-version = "1.85"` in `api/Cargo.toml`.
`argon2` 0.6.0 and `password-hash` 0.6.1 are compatible with that. Several
later-stage candidates are not: `jsonwebtoken` 12, `openidconnect` 4.1,
and `totp-rs` 6 require Rust 1.88, and `webauthn-rs` 0.6.3 requires 1.89.
Adopting those requires bumping `rust-version` — a separate, deliberate
decision, not an accident of adding a dependency.

## Sessions and cookies (web: SSR + SPA)

### Recommended now: `tower-sessions` + a persistent store

`tower-sessions` provides a `SessionManagerLayer` and a `Session`
extractor, pluggable `SessionStore` backends, and expiry handling. Its
0.15.0 dependency list confirms `axum ^0.8.1` and `tower-cookies ^0.11.0`
(so the cookie handling is already included — do not layer
`axum-extra`'s `CookieJar` on top for the session cookie).

- **Store choice is blocked on the database decision.** The project has
  no DB/ORM yet. `tower-sessions-sqlx-store` 0.16.0 provides SQLx
  stores (SQLite/Postgres/MySQL; `migrate()` creates the table, MessagePack
  encoding, custom schema/table names) and is maintained by the same
  author. It is the natural pairing once sqlx is chosen. The in-memory
  store is for development only — sessions would not survive a restart
  or span instances.
- **Do not use `axum-sessions`.** It was last released in Oct 2023, and
  its own successor's documentation states that `tower-sessions`
  addresses numerous bugs and a significant design flaw in
  `axum-sessions`.
- **Do not use `async-session`.** Last released in 2021; it appears in
  Axum's OAuth example with an explicit do-not-use-in-production
  in-memory store.

### `axum-login`: the higher-level option, with an API-fit caveat

`axum-login` (same maintainer, built on `tower-sessions`) adds
`AuthSession` extraction, `AuthUser` / `AuthnBackend` traits, authorization
via `AuthzBackend`, and route protection (`login_required!` /
`require` builder). It is the crate most Axum auth write-ups reach for
second, after `tower-sessions`.

Caveat, unverified from primary sources alone: its protection surface is
browser-oriented (unauthenticated handling is described around redirects
and login URLs). This API's conventions require handlers to return
`Result<_, ApiError>` as a JSON envelope, and the SPA/mobile flows need
JSON `401`s, not redirects. `axum-login` may support that through its
unauthenticated handler, but that must be spiked before adopting it.
**Recommendation: adopt `tower-sessions` directly first and write a
thin `AuthenticatedUser` extractor in `features/auth`; revisit
`axum-login` only if the spike shows it fits the JSON error contract
without fighting it.** Do not adopt both.

### Cookies without a session crate

`axum-extra`'s `CookieJar` is the only first-party option, suitable for
non-session cookies. It is not a substitute for server-side sessions:
it stores values client-side (signed/encrypted variants exist, but the
session state — user id, expiry, revocation — belongs server-side).

## Passwords

**`argon2` 0.6.0 (RustCrypto `password-hashes`) with `password-hash`
traits, Argon2id.** This is the standard Rust recommendation; both crates
are actively maintained and fit the repo's Rust 1.85 floor. `argon2`
0.6.0 is a major release (Aug 2026) — pin it deliberately and test
against its API rather than copying 0.5.3-era examples. Run hashing off
the async worker pool (`spawn_blocking`) since Argon2 is CPU-bound.
There is no Axum-specific password crate; this is framework-agnostic by
design.

## Direct API use and native mobile: hand-roll opaque tokens

No maintained Axum crate was found for personal access tokens or for
mobile refresh-token rotation. The only hit, `axum-login-bearer` 0.1.0
(91 total downloads, single third-party maintainer, empty README),
is not viable. The community pattern — and the correct one here — is
a small, auditable hand-rolled implementation:

- **PATs (curl/scripts, power users):** 256-bit random, `tb_live_`
  prefix, shown once, stored only as a fast hash (SHA-256 is appropriate
  for high-entropy tokens — Argon2 is for passwords), with scope, expiry,
  `last_used_at`, and per-token revoke.
- **Native mobile:** short-lived opaque access tokens plus rotating,
  device-scoped refresh tokens stored hashed in the DB, with reuse
  detection (presenting an already-rotated refresh token revokes the
  family). Opaque tokens give instant revocation — the main reason not
  to reach for JWTs here.
- **Unify at the extractor, not the transport:** one `AuthenticatedUser`
  extractor that accepts a session cookie (web) or a bearer token
  (mobile/PAT) and returns the same type. Handlers never see the
  difference. This is the single most important design decision in the
  whole stack.

### If JWTs become necessary later

- **`jsonwebtoken` 12.0.0** is the community default (290M downloads,
  actively released Nov 2026) and is what Axum's own JWT example uses.
  But that example uses a shared HS256 secret — acceptable only for
  self-issued tokens, **not** for validating tokens from an external
  identity provider.
- **`josekit` 0.11.1** is the better resource-server candidate for that
  future case: `JwkSet` plus `decode_with_verifier_in_jwk_set` and
  `JwtPayloadValidator` (issuer/audience/expiry checks). Trade-offs:
  single maintainer, default OpenSSL backend (pure-Rust feature flags
  exist), and it still requires writing the JWKS fetch/cache/rotation
  logic yourself. No crate does JWKS validation for you end-to-end.

## CSRF

No tokio-rs CSRF crate exists. `axum-csrf` 0.12.0 (Oct 2026) is the
newest Axum candidate, but it depends on `axum-core ^0.5.6` and
`cookie ^0.18.2` — Axum 0.8 compatibility is plausible but **unverified**
by a direct dependency check on the axum 0.8 line, and it is a
single-maintainer crate with 398k downloads. Defer it: for the first
version, `SameSite=Lax` session cookies plus requiring a custom header
on state-changing requests (which forces a CORS preflight) covers the
SPA case, and same-origin SSR deployments reduce the exposure further.
Revisit `axum-csrf` when the frontend origin decision is made.

## MFA (later, not now)

- **TOTP: `totp-rs` 6.0.0** (Aug 2026, active, 15M downloads) — TOTP
  generation/verification, `otpauth` URL parsing, optional QR generation,
  secret generation. `totp-lite` (last release Oct 2023) and `oath`
  (2017) are stale; do not use them.
- **Passkeys: `webauthn-rs` 0.6.3** (kanidm, Dec 2026). It is
  framework-agnostic (`WebauthnBuilder`, `start/finish_passkey_registration`
  and `start/finish_passkey_authentication`) with an Axum tutorial server
  in its workspace, and it deliberately refuses to serialise ceremony
  state client-side by default (the state must live server-side, e.g. in
  the session store) — a security property worth preserving. A newer
  `axum-webauthn` 1.0.0 crate wraps `webauthn-rs-core` for Axum 0.8, but
  its maturity is unverified; prefer `webauthn-rs` directly plus own
  handlers when MFA lands.
- Design implication now: model authentication factors and session
  issuance behind the same `AuthenticatedUser` abstraction, so MFA can
  gate login/token issuance without touching protected handlers.

## OIDC (later, not now)

- **`openidconnect` 4.1.0** is a **client** (relying party): discovery,
  Authorization Code + PKCE, ID-token verification. Its docs state
  explicitly that it does not implement a complete OIDC provider.
  It is not a resource-server JWT validator. It also requires Rust 1.88.
- **`oauth2` 5.0.0** is the generic OAuth2 client used in Axum's
  Discord example — same lineage, client-side only.
- Neither is tokio-rs-maintained. If OIDC arrives, the shape is:
  `openidconnect` as the login client, `josekit` (or `jsonwebtoken`
  plus hand-written JWKS fetching) as the resource server — or an
  external identity provider, which removes both crates from the API.
  None of this is needed for email/password + MFA.

## Rejected

| Crate | Why not |
|---|---|
| `axum-sessions` 0.6.1 | Stale since Oct 2023; superseded by `tower-sessions` |
| `async-session` 3.0.0 | Stale since 2021; example-only, in-memory store |
| `axum-login-bearer` 0.1.0 | 91 downloads, 0.1.0, single maintainer |
| `axum-auth` 0.8.1 | HTTP auth extractors (Basic/Bearer/Digest) only — no sessions, passwords, or MFA |
| `totp-lite` 2.0.1 / `oath` 0.10.2 | Stale (2023 / 2017) |
| JWT-in-`localStorage` / embedded API keys in a browser bundle | No secret can be kept in a public SPA; use cookies or a BFF |

## Recommended stack

**Now (email/password, SSR + SPA + mobile, own frontend + power users):**

1. `tower-sessions` + `tower-sessions-sqlx-store` (once the DB is
   chosen) for web sessions; `SessionManagerLayer` added only in
   `router.rs`, per conventions.
2. `argon2` 0.6.0 (Argon2id) for passwords.
3. Hand-rolled opaque PATs and hand-rolled rotating refresh tokens
   (mobile), all resolving through one `AuthenticatedUser` extractor.
4. CSRF: `SameSite=Lax` + custom-header requirement on mutations for
   v1; evaluate `axum-csrf` later.

**Later, behind the same extractor:** `totp-rs` for TOTP, `webauthn-rs`
for passkeys, and only then `openidconnect` + `josekit` if OIDC is
actually adopted. Each later crate also forces a `rust-version` bump
(1.88/1.89) that should be decided explicitly.

**What would flip this:** a decision to use an external identity
provider (Clerk/Auth0/Keycloak) makes the API a pure resource server
and the session/token issuance above disappears; a decision to become a
public API for third-party developers would require real OAuth
authorization-server work, which none of the above crates provides.

## Load-bearing uncertainties

1. Whether `axum-login`'s unauthenticated handling can produce the
   required JSON `401` envelope cleanly — unspiked. The recommendation
   above avoids depending on the answer.
2. `axum-csrf` Axum 0.8 compatibility — plausible, unverified.
3. The database choice (unmade) gates `tower-sessions-sqlx-store` and
   every hand-rolled token table.
4. `axum-webauthn` 1.0.0 maturity — unverified; not relied on.

## Sources

- crates.io API: `tower-sessions`, `tower-sessions-sqlx-store`,
  `tower-sessions-redis-store`, `axum-sessions`, `axum-login`,
  `axum-login-bearer`, `tower-cookies`, `cookie`, `argon2`,
  `password-hash`, `jsonwebtoken`, `josekit`, `openidconnect`,
  `oauth2`, `axum-auth`, `axum-extra`, `axum-csrf`, `webauthn-rs`,
  `totp-lite`, `totp-rs`, `oath`, `async-session` — versions, dates,
  downloads, repositories, and version-dependency lists.
- https://github.com/tokio-rs/axum — examples (`jwt`, `oauth`),
  `axum-extra/src/extract/cookie/mod.rs`; tokio-rs organisation repo list.
- https://github.com/maxcountryman/tower-sessions — README (session
  stores, extractor).
- https://github.com/maxcountryman/axum-login — README (AuthUser /
  AuthnBackend, tower-sessions based).
- https://github.com/maxcountryman/tower-sessions-stores — sqlx-store README.
- https://docs.rs/axum-extra/latest/axum_extra/extract/cookie/ — CookieJar.
- https://docs.rs/openidconnect/latest — client interface, PKCE example,
  "does not implement a complete OpenID Connect Provider".
- https://docs.rs/josekit/latest — `JwkSet`, `decode_with_verifier_in_jwk_set`,
  `JwtPayloadValidator`.
- https://docs.rs/webauthn-rs/latest — passkey flow, state-serialisation warning.
- https://github.com/constantoine/totp-rs — README (otpauth, QR, gen_secret).
