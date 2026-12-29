# Diesel as a database layer for a Rust + Axum API (SQLite + PostgreSQL interchangeability), plus long-tail scan

Research date: December 28, 2026. All stats verified live against crates.io / GitHub APIs on Dec 28, 2026 unless noted.

## 1) Diesel: type-safe query builder & schema DSL (vs Drizzle)

### Takeaway
Diesel encodes the entire query as a Rust type (tables via `table!`, joins via `joinable!`, row mapping via `Queryable`/`QueryFragment` traits), so wrong columns, wrong value types, and impossible joins are compile errors — a stronger guarantee than Drizzle's type-inferred TypeScript DSL, at the cost of verbosity, macro-heavy code, and painful error messages.

### Cited Findings
- Diesel's model: `table!` macro generates a module per table with a column struct and a `table` value; the query builder composes expressions that carry SQL types in the type system (`dsl::sql_types`), so a query that selects the wrong column or uses a value of the wrong SQL type fails to compile — [Diesel docs / rustfinity comparison](https://www.rustfinity.com/blog/rust-orms); SeaORM's own docs concede Diesel gives "the strongest compile-time safety" of the big three and that `table!` generates "thousands of distinct types" — [SeaORM: Compare with Diesel](https://www.sea-ql.org/SeaORM/docs/internal-design/diesel)
- `joinable!` declares valid join paths between tables; the joinable graph is what makes `.inner_join()` / `.left_outer_join()` type-check. Row decoding uses `QueryableByName`/`Queryable` derives or tuple types — described in [Diesel Workshop notes (maintainer)](https://blog.weiznich.de/rustweek_2025.html) and the [diesel.rs guides](https://diesel.rs/) (guides not individually fetched; DSL shape confirmed via multiple 2026 comparisons: [rustfinity](https://www.rustfinity.com/blog/rust-orms), [ShipRust](https://shiprust.com/blog/sqlx-vs-diesel-vs-seaorm), [abrarqasim](https://abrarqasim.com/blog/sqlx-vs-diesel-2026-how-i-pick-my-rust-database-library))
- The tradeoff, in the maintainer's own words: "Limited built-in DSL", "Strongly typed, which restricts certain kinds of dynamic queries", "Favours explicit query building over implicit model based approach", and typing queries as types means "the compiler to check these queries → Additional work" (compile-time cost) — [Diesel Workshop 2025 slides](https://blog.weiznich.de/rustweek_2025.html)
- Maintainer Georg Semmler (weiznich), posting weekly status updates through Dec 2026, measured a PR optimizing `#[derive(Insertable)]`/`AsChangeset` codegen cutting a project's compile time 7.6s → 6.3s, and a `MultiConnection` codegen optimization cutting vaultwarden's build 56s → 48s — [weiznich on social.weiznich.de, Dec 2026](https://hackers.pub/@weiznich@social.weiznich.de/01a28920-f64d-7b0e-9f5c-44cc43b03e3d/replies)
- Diesel generates compile-time-checked queries without needing a live database at build time ("Needs a DB to compile: No"), unlike SQLx's `query!` macros which require a live DB or `.sqlx` offline cache — [rustfinity](https://www.rustfinity.com/blog/rust-orms)
- Comparison with Drizzle specifically: Drizzle (TypeScript) infers types from a schema definition at the type level and builds SQL at runtime; its guarantees are real but bounded by what TypeScript can express (e.g. it can't catch every runtime-only mistake). Diesel catches column-name/type/arity errors before the program exists. No 2025-2026 source directly compares Diesel vs Drizzle line-for-line; this comparison is inferred from both libraries' documented behavior (see Inferences).
- Community sentiment on the ergonomics tax: "Diesel definitely has a very noisy syntax"; another user reported SQLx's compile-time checks "miss[ped] the nullability … and caused outages", arguing Diesel's checks were deeper — [r/rust thread, Apr 2025](https://www.reddit.com/r/rust/comments/1js0r22/i_an_loosing_interest_for_dieselrs/)
- Errors from malformed Diesel queries are trait-bound failures, not SQL errors; the crate root itself documents "How to read diesel's compile time error messages" — [PetarKirov research note citing diesel/src/lib.rs](https://github.com/PetarKirov/sparkles/blob/main/docs/research/sql/diesel.md)

### Inferences
- For a Drizzle refugee who values type-safe query syntax, Diesel is the Rust library whose compile-time contract is closest in spirit to Drizzle's `$inferSelect`/builder types but strictly stronger (queries are types, checked before runtime). Expect the same "DSL shapes your app" friction one r/rust user described, plus a steeper error-message learning curve.
- The static `table!`/`schema.rs` codegen workflow is a real operational cost when the schema is owned by another team or changes frequently (multiple 2026 writers report schema drift breaking builds) — this is inherent to Diesel's design, not a bug.

### Gaps
- No first-party Diesel-vs-Drizzle head-to-head benchmark or ergonomics study found; the comparison above is synthesized from each library's documented guarantees.
- Could not verify the "Queryable" library the user may have heard of (see long-tail section).

## 2) Multi-database support: SQLite + PostgreSQL interchangeability

### Takeaway
Yes — one codebase can genuinely target both SQLite and PostgreSQL with Diesel via cargo feature flags (`sqlite`, `postgres`, plus `mysql` and a new `mariadb` backend in 2.4) and the `#[derive(MultiConnection)]` enum (since Diesel 2.1, extended to diesel-async in 2.4). The derived connection supports only the *common subset* of the backends (core SQL types like `SmallInt`/`Integer`/`BigInt` out of the box), so exotic types (e.g. `Uuid`) and backend-specific features force backend-specific code paths — community crates like diesel-dualdb exist precisely to patch this.

### Cited Findings
- Public API feature flags include `sqlite` (requires libsqlite3 or `libsqlite3-sys` bundled), `postgres`, and `returning_clauses_for_sqlite_3_35` (enables `RETURNING` on SQLite ≥3.35); unlisted features are not public API — [docs.rs diesel crate root](https://docs.rs/diesel/latest/diesel)
- `#[derive(MultiConnection)]` (introduced in Diesel 2.1, May 2023) generates a `Connection` impl for an enum like `enum AnyConnection { Postgresql(PgConnection), Sqlite(SqliteConnection) }`, usable "in any location all the inner connections are valid"; Diesel 2.4 (Nov 2026) added diesel-async support to the derive — [Diesel 2.1.0 release notes](https://diesel.rs/news/2_1_0_release.html); [diesel-async MultiConnection in 2.4 release notes](https://diesel.rs/news/2_4_0_release)
- Documented limitation: "The derived connection implementation can only cover the common subset of all inner connection types. So, if one backend doesn't support certain SQL features … the whole connection implementation doesn't support this feature. In addition, only a limited set of SQL types is supported: `SmallInt`, `Integer`, `BigInt`" — [docs.diesel.rs MultiConnection](https://docs.diesel.rs/main/diesel/derive.MultiConnection.html)
- The diesel-dualdb crate (v0.2.1, ~1.7K downloads in last 90 days) exists to "close the gap that diesel#4079 leaves open: the derive's generated `MultiBackend` only knows Diesel's core SQL types, so `get_result`/`RETURNING` fail for anything else (notably `Uuid`)" — [github.com/colliery-io/diesel-dualdb](https://github.com/colliery-io/diesel-dualdb)
- RETURNING: supported on PostgreSQL and SQLite (SQLite gated behind `returning_clauses_for_sqlite_3_35`, needs SQLite ≥3.35); MySQL has no RETURNING (uses REPLACE for upsert) — [diesel.rs "All About Inserts" guide](https://diesel.rs/guides/all-about-inserts.html)
- Upsert: `diesel::upsert` module works for PostgreSQL and SQLite; MySQL uses `replace_into` — [diesel.rs inserts guide](https://diesel.rs/guides/all-about-inserts.html)
- Postgres-only capabilities (arrays, ranges, JSONB operators, COPY, LISTEN/NOTIFY, DISTINCT ON) exist only under the `postgres` feature; SQLite-only capabilities (custom functions/collations, database serialization) only under `sqlite` — [DeepWiki: Backend-Specific Features](https://deepwiki.com/diesel-rs/diesel/8-backend-specific-features)
- Diesel 2.4 added a distinct `mariadb` backend/connection type, Rust-written migrations, database views, improved enums, batch updates, extended SQLite functionality, and no-std support — [diesel.rs 2.4.0 release notes](https://diesel.rs/news/2_4_0_release)
- Migrations: `diesel_cli` manages raw SQL migration files; diesel itself does not generate portable DDL across backends — migration files are hand-written SQL per backend directory. Confirmed indirectly by 2026 comparisons listing Diesel migrations as "SQL files (`diesel_cli`)" with no cross-dialect portability claimed — [rustfinity table](https://www.rustfinity.com/blog/rust-orms). (Gap below: I did not fetch the diesel-cli migration guide itself.)

### Inferences
- For the SQLite+PostgreSQL requirement: Diesel's story is "portable core SQL via features + MultiConnection; drop to backend-specific branches for anything exotic." A finance backend with standard types (integers, text, timestamps, maybe numeric/UUID) can plausibly stay in the portable subset; UUID handling would need the diesel-dualdb workaround or per-backend code. Migrations are the main portability chore: you maintain two migration trees (or write dialect-neutral SQL) because Diesel runs raw SQL files per backend.
- The MultiConnection type-level type restriction (`SmallInt`/`Integer`/`BigInt` only, per docs) is the sharpest constraint and would need empirical checking against the user's real schema.

### Gaps
- Did not fetch the diesel-cli migration guide to state definitively whether one migration file can serve both backends or whether separate `migrations/sqlite` + `migrations/postgres` directories are the documented workflow.
- diesel#4079 (the upstream issue about MultiConnection type support) not opened; scope of planned first-party fix unknown.

## 3) Async story (Diesel is synchronous)

### Takeaway
Diesel core is synchronous; the official `diesel-async` crate provides async connections for PostgreSQL (tokio-postgres-based) and MySQL/MariaDB natively, but SQLite async is a `sync-connection-wrapper` (spawn-blocking rusqlite) — so for an Axum API, Postgres is fully async-native while SQLite runs through a blocking-pool wrapper. Connection pooling is solved via diesel-async's pool integrations (deadpool, bb8, mobc, r2d2).

### Cited Findings
- diesel-async 0.10.1 (released ~Dec 4, 2026 per crates.io, MSRV 1.88) provides async variants of `RunQueryDsl`, `Connection` → `AsyncConnection`, `UpdateAndFetchResults`, with connection types `AsyncPgConnection` (postgres feature), `AsyncMysqlConnection` (mysql), `AsyncMariadbConnection` (2.4) — [docs.rs diesel_async](https://docs.rs/diesel-async/latest/diesel_async); [diesel-async README](https://github.com/diesel-rs/diesel/blob/main/diesel_async/README.md)
- diesel-async's Cargo.toml features: `postgres = ["diesel/postgres_backend", "tokio-postgres", "tokio"]`; `sqlite = ["diesel/sqlite", "sync-connection-wrapper"]` where `sync-connection-wrapper = ["tokio/rt-multi-thread"]` — i.e., the async SQLite path is the sync connection spawned on a blocking thread pool; pool features offered: `deadpool`, `bb8`, `mobc`, `r2d2` — verified directly from diesel-async Cargo.toml on GitHub main branch, Dec 28, 2026
- A Dec 9, 2026 transaction-behavior test (sqlx 0.9.1 vs Diesel 2.4/diesel-async 0.10.1 vs SeaORM 2.0.4 on Postgres 18) found a concrete async correctness gap: "A 200 ms timeout fired on a diesel-async transaction and the future was dropped. Eight seconds later the Postgres backend was still `idle in transaction`, holding a row lock … sqlx and SeaORM freed the lock in about six milliseconds" — [tomcn.uk benchmark](https://tomcn.uk/news/2026-12-09-sqlx-vs-diesel-vs-seaorm-postgres-transactions-tested). (Single independent test; not corroborated elsewhere in my search.)
- Same source measured 90-day downloads: sqlx 68.4M, diesel 14.5M, diesel-async 7.8M, SeaORM 6.9M (my Dec 28 crates.io API reads: sqlx 76.8M recent, diesel 15.2M, diesel-async 8.7M, sea-orm 7.2M — same order of magnitude; small deltas likely due to measurement date) — [tomcn.uk](https://tomcn.uk/news/2026-12-09-sqlx-vs-diesel-vs-seaorm-postgres-transactions-tested); crates.io API Dec 28, 2026
- PgBouncer/Neon pooling friction with Diesel has been reported: "Neon uses PgBouncer but that doesn't seem to work with Diesel due to 'unnamed prepared statements' error" — [r/rust, Feb 2025](https://www.reddit.com/r/rust/comments/1j09uqc/seaorm_versus_diesel_for_pooling)
- A Dec 6, 2026 diesel-async fix (#5486) made async `get_result()` wait for full query completion to avoid FK violations from reading an ID before the implicit commit finished — [PR #5486](https://github.com/diesel-rs/diesel/pull/5486). Diesel-async is still hardening edge cases; issues are being fixed promptly (open issues on diesel-rs/diesel: 209 as of Dec 28, 2026, GitHub API).
- 2026 ecosystem framing consistently describes the pattern as "Diesel + diesel-async on Tokio": e.g. "A common setup is Axum + SQLx, but `crates-io` server uses `Axum + Diesel-async`" — [r/rust](https://www.reddit.com/r/rust/comments/1jedccs/what_are_your_pros_and_cons_of_rust_and_its); rustfinity's 2026 recommendation: "Want queries checked at compile time without writing SQL strings? Use Diesel, plus diesel-async if you're on Tokio" — [rustfinity](https://www.rustfinity.com/blog/rust-orms)

### Inferences
- The community does *not* treat Diesel's sync core as disqualifying in 2026 — the official diesel-async crate and Axum+Diesel-async deployments (crates.io itself) are evidence. But the async SQLite path is second-class (blocking wrapper), and if the user's product must treat SQLite and Postgres as fully interchangeable runtime targets under an async Axum server, that asymmetry will be felt at the connection layer (rusqlite blocking pool vs tokio-postgres).
- The dropped-future/transaction-lock finding is a single-source 2026 test; treat as a caution flag to verify, not settled fact.

### Gaps
- Whether diesel-async gains a native async SQLite connection (e.g. via sqlx or tokio-rusqlite) as of Dec 2026: current main-branch Cargo.toml still shows only the sync wrapper; no roadmap statement found.
- deadpool-r2d2 pattern details (e.g. `r2d2` feature is for sync; async pooling uses deadpool/bb8/mobc) taken from feature list only; not deeply verified.

## 4) Migrations

### Takeaway
`diesel_cli` (v2.4.1, 2.4.1 released Dec 4, 2026; ~201K downloads/90 days) generates and runs raw SQL migration files; portability across SQLite and Postgres is the user's problem — Diesel does not abstract DDL differences, and Diesel 2.4 additionally allows Rust-written migrations.

### Cited Findings
- diesel_cli 2.4.1, 201,408 downloads in last 90 days — crates.io API, Dec 28, 2026
- Diesel 2.4 added "Rust written migrations" as a headline feature — [diesel.rs 2.4.0 release notes](https://diesel.rs/news/2_4_0_release)
- Diesel migrations are SQL files managed by diesel_cli; 2026 comparisons table it as "SQL files (`diesel_cli`)" vs SeaORM's Rust-code migrations and SQLx's SQL files — [rustfinity](https://www.rustfinity.com/blog/rust-orms)
- diesel-async 0.10 has a `migrations` feature (wires `diesel_migrations`) — diesel-async Cargo.toml, GitHub main, Dec 28, 2026

### Inferences
- For dual SQLite/Postgres support, expect to maintain two migration trees or hand-write dialect-neutral DDL; SQLite's `ALTER TABLE` limitations (vs Postgres) make full DDL portability unlikely without duplication. toolu-orm (a 2026 entrant) markets "diff-driven migrations … run the same code against libsql/rusqlite/Postgres" as a differentiator, implying Diesel does not do this — [toolu-orm crates.io](https://crates.io/crates/toolu-orm)

### Gaps
- Exact diesel-cli workflow for multi-backend migration directories not verified from the diesel-cli book (not fetched).

## 5) Momentum & health (late 2026)

### Takeaway
Diesel is healthy and actively developed as of Dec 2026: 14,360 GitHub stars, 209 open issues, pushed Dec 28, 2026; 2.4.0 shipped Nov 13, 2026 and 2.4.1 on Dec 4, 2026 after 14 months and 1,337+ commits with 76 contributors; ~15.2M downloads in the last 90 days. Maintenance is effectively concentrated on Georg Semmler (weiznich), who posts weekly status updates; older concerns about stewardship have not (as of Dec 2026) turned into abandonment, and the project is fuzzing/Miri-testing and shipping real features.

### Cited Findings
- GitHub API, Dec 28, 2026: diesel-rs/diesel — 14,360 stars, 1,319 forks, 209 open issues, last push Dec 28, 2026. (SQLx/transact-rs: 17,905 stars; SeaORM: 10,056 stars.)
- Diesel 2.4.0 published Nov 13, 2026: "contributions from 76 people. Over a span of 14 months, more than 1337 commits" — [diesel.rs news](https://diesel.rs/news/2_4_0_release)
- Diesel 2.4.1 released Dec 4, 2026 by weiznich (signed) — [GitHub release v2.4.1](https://github.com/diesel-rs/diesel/releases/tag/v2.4.1)
- crates.io Dec 28, 2026: diesel 2.4.1, 15.23M downloads/90d; diesel-async 0.10.1, 8.71M/90d; diesel_cli 201K/90d; diesel-derive-enum (third-party enum support) 685K/90d
- weiznich publishes recurring status updates (Dec 18, 2026 sample notes "significant increase in reported security related issues this year, likely mostly driven by LLM/AI tooling" starting ~April/May, with false reports inflating severity) — [social.weiznich.de via hackers.pub](https://hackers.pub/@weiznich@social.weiznich.de/01a28920-f64d-7b0e-9f5c-44cc43b03e3d/replies)
- weiznich/diesel_async (standalone repo) is now archived; diesel-async lives in the diesel-rs org — [GitHub API Dec 28, 2026](https://github.com/weiznich/diesel_async)
- Notable users: the crates.io server itself runs "Axum + Diesel-async" per community discussion — [r/rust](https://www.reddit.com/r/rust/comments/1jedccs/what_are_your_pros_and_cons_of_rust_and_its); vaultwarden cited as a compile-time benchmark victim/project using `MultiConnection` — [weiznich status post](https://hackers.pub/@weiznich@social.weiznich.de/01a28920-f64d-7b0e-9f5c-44cc43b03e3d/replies). (Lemmy's use of Diesel is widely reported but I did not verify a primary source this session.)
- 2.4 added fuzzing + Miri/sanitizer testing, uncovering "various soundness and correctness issues" — [diesel.rs 2.4.0 notes](https://diesel.rs/news/2_4_0_release)

### Inferences
- Bus-factor risk is real (a single dominant maintainer) but 2026 activity contradicts any "Diesel is dead/stalled" narrative: releases within the last month, weekly updates, active PR merging (e.g. #5486 merged Dec 6-12, 2026; #5533 merged Dec 28, 2026).

### Gaps
- No 2026 source quantifies commit frequency trends or contributor turnover beyond the 2.4.0 release note; "David Pederson's current role" not verified from a primary source this session.

## 6) Known criticisms (2025-2026)

### Takeaway
The consistent criticisms are: compile-time growth with schema size, noisy/verbose syntax and trait-bound error messages, friction with dynamic queries and PgBouncer-style pooling, and the sync-core/async-wrapper asymmetry — while defenders argue Diesel is the most compile-time-safe of the big three and that benchmarks show it isn't slow at runtime.

### Cited Findings
- Compile times grow with schema: weiznich: "I do not think that order of magnitude improvements in terms of compile times with 64 or 128 columns-tables enabled are possible without significant language changes like variadic generics" — [GitHub discussion #4895, Dec 5, 2025](https://github.com/diesel-rs/diesel/discussions/4895)
- Macro expansion stats show `impl_sql_type!` generating ~36.7 MB of code with `64-column-tables` — [same discussion](https://github.com/diesel-rs/diesel/discussions/4895)
- "Noisy syntax", application structured around Diesel's needs, feeling "suffocating" — [r/rust "I am losing interest for diesel-rs", Apr 2025](https://www.reddit.com/r/rust/comments/1js0r22/i_an_loosing_interest_for_dieselrs/)
- Schema-drift pain: a 2026 writer described a service switching from Diesel to sqlx after another team's schema changes made generated `schema.rs` "lying" — [abrarqasim, Jun 2026](https://abrarqasim.com/blog/sqlx-vs-diesel-2026-how-i-pick-my-rust-database-library); counterpoint in same post: "Diesel isn't slow … if your build is slow, sqlx with `query!` macros isn't necessarily faster"
- diesel-async transaction/dropped-future lock behavior (single 2026 test) — [tomcn.uk, Dec 2026](https://tomcn.uk/news/2026-12-09-sqlx-vs-diesel-vs-seaorm-postgres-transactions-tested)
- PgBouncer unnamed-prepared-statement issues with Diesel — [r/rust, Feb 2025](https://www.reddit.com/r/rust/comments/1j09uqc/seaorm_versus_diesel_for_pooling)
- HN (Jul 2025, sqlx front page): split opinions — "sqlx is my favorite … full-blown ORMs really aren't a very good experience in Rust" vs "I moved to Diesel, and while that has its own set of problems, I am generally able to get through them without … losing compile time checks" — [HN 44690914](https://news.ycombinator.com/item?id=44690914)
- A 2024 community benchmark found Diesel in "pure ORM mode" faster than sqlx for simple queries/transactions but ~50% slower in RAW/query-builder mode — [users.rust-lang.org](https://users.rust-lang.org/t/diesel-vs-sqlx-my-benchmark/111982) (2024 data, flagged as pre-2026)

### Inferences
- Criticism volume in 2025-2026 centers on ergonomics/compile-time, not on correctness or abandonment. None of the found criticisms are disqualifying for a schema the user controls end-to-end (self-hostable backend, own migrations).

### Gaps
- I did not find a 2025-2026 community thread specifically alleging maintenance decline severe enough to change a build-vs-buy decision; the closest is the Apr 2025 r/rust thread above, which is about ergonomics, not stewardship.

## 7) Long-tail scan: other Rust SQL libraries in 2025-2026

### Takeaway
Nothing in the long tail dethrones the big three (SQLx, Diesel, SeaORM) for a production decision in Dec 2026, but 2025-2026 saw a visible wave of small, brand-new type-safe ORMs explicitly modeled on Drizzle/Prisma/Kysely (ruprizzle, relora, kova, toolu-orm, kiseri, squealy, A3S-Lab/ORM, Toasty, TideORM) — all at 0.x maturity with negligible adoption. SQLx itself reorganized its GitHub org (launchbadge → transact-rs) and ships 0.9.x; SeaORM hit 2.0 in July 2026.

### Cited Findings
- **SQLx** (0.9.1, Nov 18, 2026; 17,905 stars; 76.8M downloads/90d): async pure-Rust toolkit, compile-time checked `query!` macros, supports PostgreSQL, MySQL, MariaDB, SQLite; MSSQL removed pre-0.7 pending a driver rewrite as part of a "SQLx Pro initiative" — [github repo description](https://github.com/transact-rs/sqlx) (launchbadge/sqlx redirects here, verified Dec 28, 2026). Meets SQLite+Postgres interchangeability, but you write SQL strings; checks require a live DB or offline cache.
- **SeaORM** (2.0.4, Sep 27, 2026; 10,056 stars; 7.2M/90d): async full ORM (entities, relations, eager loading, pagination) built on SeaQuery + sqlx; 2.0 released Jul 20-27, 2026 "largest release in the project's history" — [SeaQL blog](https://www.sea-ql.org/blog/2026-07-27-sea-orm-2.0); supports PostgreSQL, MySQL, SQLite — [rustfinity](https://www.rustfinity.com/blog/rust-orms). Meets the interchangeability requirement; entity model is ActiveRecord-like, not a Drizzle-style fluent builder; type checks are weaker than Diesel's (rustfinity table: wrong column name caught only at runtime in SeaORM).
- **SeaQuery** (standalone, 1.0.2; 8.9M/90d): dynamic SQL query builder for MySQL/Postgres/SQLite behind a common interface — [github.com/SeaQL/sea-query](https://github.com/SeaQL/sea-query). Builder-only (no ORM, no compile-time column checking of your queries in the Diesel sense); viable as SQLx-adjacent layer but nothing about it is Diesel-comparable for type safety.
- **rbatis** (4.9.11; 2,492 stars; 20.4K downloads/90d): async dynamic-SQL ORM from the Chinese ecosystem, MyBatis-style macros, claims compile-time SQL-to-Rust translation — [github.com/rbatis/rbatis](https://github.com/rbatis/rbatis); described in a 2026 ecosystem deep-dive as "async ORM born in China … China-market compatibility" — [ttlab.hopto.org](https://ttlab.hopto.org/blog/culture/2026-05-16-rust-ecosystem-tokio-axum-actix-sqlx-bevy-tauri-leptos-dioxus-embassy-cargo-2026-deep-dive). Low Western adoption; documentation/community largely Chinese-language.
- **"Queryable"**: the crates.io crate named `queryable` is at version 0.0.0 with 8 downloads/90 days and the Pimeene/queryable GitHub repo 404s as of Dec 28, 2026 — crates.io/GitHub API. I found no active library by this name; if the user meant Pimeene's work, it appears defunct/renamed. **Gap flagged.**
- **"rustgres"**: crates.io `rustgres` is a 0.1.0 placeholder with 2 downloads/90d ("Currently experimenting with Postgres and Rust") — crates.io API. Not a real contender.
- **New 2025-2026 entrants (all 0.x, all with <100 stars or negligible downloads):**
  - *ruprizzle-orm* (1.8.0, Dec 10, 2026): explicitly "combines the best parts of Prisma and Drizzle" — schema-first generated typed client, migration diffing, `.to_sql()` on every builder; has turso/d1 adapters — [ruprizzle docs](https://vaibhavgupta9877.github.io/ruprizzle-orm). Closest conceptual match to the user's Drizzle background; zero production track record verified.
  - *relora* (0.1.1, created Dec 20, 2026, 24 commits): async-first Postgres+SQLite ORM on sqlx, typed builder + Active Record, plain structs — self-described "new — no production track record" — [github.com/ademrdev/relora](https://github.com/ademrdev/relora)
  - *toolu-orm* (0.12.0; 204 downloads/90d; created Sep 2026): schema-first, diff-driven migrations, drivers for libsql/rusqlite/Postgres — [crates.io/toolu-orm](https://crates.io/crates/toolu-orm)
  - *kova* (0.2.0; 49 downloads/90d; created Jan 2026): "compile-time checked Rust ORM … for PostgreSQL and SQLite" — GitHub search API Dec 28, 2026
  - *kiseri* (0.9.1, Dec 2026): Kysely-style builder for Rust, "nine databases", by a self-described Kysely user — [ripandis.com](https://ripandis.com/articles/introducing-kiseri)
  - *A3S-Lab/ORM* (Jul 2026): "type-safe SQL query builder … inspired by Kysely" — [github.com/A3S-Lab/ORM](https://github.com/A3S-Lab/ORM)
  - *Toasty* (announced on the official Tokio blog, Apr 3, 2026): async ORM where app schema is decoupled from DB schema, SQL+NoSQL (DynamoDB) — [tokio.rs blog](https://tokio.rs/blog/2026-04-03-toasty-released)
  - *TideORM*, *squealy*, *Ryx*, *Bottle-ORM*, *sqlmodel_rust*: micro-adoption new projects surfaced by GitHub search — [GitHub search results, Dec 28, 2026]
- Ecosystem framing in 2026 comparison posts consistently narrows to Diesel/SQLx/SeaORM (+rusqlite for embedded SQLite): [rustfinity (Apr 2026)](https://www.rustfinity.com/blog/rust-orms), [ShipRust (Oct 2026)](https://shiprust.com/blog/sqlx-vs-diesel-vs-seaorm), [ttlab deep-dive (May 2026)], [leapcell (Oct 2025)](http://leapcell.io/blog/diesel-and-sqlx-a-deep-dive-into-rust-orms).

### Inferences
- The user's criteria (type safety, widely used, actively maintained, growing momentum, SQLite+Postgres) filter the long tail to zero alternatives in Dec 2026: every 2025-2026 entrant is 0.x with negligible adoption, failing "widely used" and "maintained" for now. SQLx is the most-downloaded option but sacrifices the schema DSL the user likes; SeaORM 2.0 is the closest "full ORM" but has weaker compile-time guarantees.
- The wave of Drizzle-clone projects (ruprizzle, kova, toolu-orm, relora) validates that the user's preferred ergonomics are being pursued in Rust, but betting a self-hostable product on any of them in Dec 2026 would be early-adopter risk.
- Note: SQLx's org rename to "transact-rs" and its "SQLx Pro" initiative (MSSQL removed pending rewrite) suggest commercialization pressure in that ecosystem; Diesel remains MIT/Apache-2.0 with no such signals found.

### Gaps
- Could not identify what "Queryable" and "rustgres" referred to in the task prompt beyond dead/placeholder crates — likely the prompt was hedging on names that don't correspond to real projects.
- Adoption numbers for the 0.x entrants (ruprizzle especially) beyond crates.io download counts were not gathered; several appear to be solo projects.
- Whether any 2025-2026 entrant has production users was not verifiable; all evidence found suggests none do at scale.