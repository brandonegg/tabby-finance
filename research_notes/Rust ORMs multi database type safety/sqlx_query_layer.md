# SQLx as a Database Layer for a Rust + Axum Backend (SQLite + PostgreSQL)

Research date: December 28, 2026. All GitHub stats below were pulled live from the GitHub API on that date unless flagged.

**Major correction to the task brief up front:** the crate is **not** on 0.8.x anymore. Latest release is **0.9.1 (published to crates.io 2026-11-18)**; 0.9.0 shipped 2026-05-21. In May 2026 the repo was transferred from `github.com/launchbadge/sqlx` to a new org: **`github.com/transact-rs/sqlx`** (the old URL still redirects). This was part of a governance change described below.

---

## Type Safety: Compile-Time Checked Queries vs Runtime Prepared Statements

### Takeaway
SQLx offers two independent type-safety mechanisms: (1) the `query!`/`query_as!` proc-macros, which validate SQL text against a **real database schema at compile time** and generate concrete Rust types for rows — a stronger guarantee than Drizzle's TypeScript types but with real workflow friction (needs a live DB or a checked-in `.sqlx` cache); and (2) plain `query()` functions, which are runtime-checked prepared statements with **no compile-time checking at all**. There is no ORM-style entity layer; "type-safe query syntax" in SQLx means compile-time-verified raw SQL, not a DSL.

### Cited Findings

**The two modes:**
- The plain `sqlx::query("SELECT ...")` form is **not checked at compile time in any way** — it is exactly as safe as a raw query string until it runs; type errors on binds/rows surface at runtime. The comparison site rs4ts.dev states bluntly: "The plain `sqlx::query(...)` form (without `!`) is not checked at all until it runs; it is exactly as unsafe as Knex `raw`. The compile-time guarantee is the macro, not the crate." — [rs4ts.dev ORM comparison](https://rs4ts.dev/17-database/10-orm-comparison/)
- The `query!`/`query_as!` macros work by **talking to the database at compile time**: when a client prepares a statement, the server responds with parameter counts/types and result column names/types. SQLx uses that metadata to generate types at the macro invocation site. Per the official FAQ: for PostgreSQL the driver checks source-table `NOT NULL` constraints and runs `EXPLAIN (VERBOSE, FORMAT JSON)` to detect columns made nullable by LEFT/RIGHT joins; for SQLite it "pulls the bytecode of the prepared statement and steps through it" to find columns that can produce NULL. The inference "errs on the side of producing false-positives (marking a column nullable when it's NOT NULL) to avoid errors at runtime." — [SQLx FAQ.md](https://github.com/transact-rs/sqlx/blob/main/FAQ.md)

**Offline mode / `.sqlx` cache:**
- Offline mode exists: `cargo sqlx prepare` (from `sqlx-cli`) dumps query metadata to a `.sqlx/` directory checked into the repo; with `SQLX_OFFLINE=true` the macros compile without any database (this is how docs.rs builds SQLx-dependent crates work). The FAQ documents a pre-commit-hook pattern to keep `.sqlx` fresh, and notes that stale cache = broken build, which the FAQ frames as acceptable ("the db schema has to stay in sync with the code no matter what"). — [SQLx FAQ.md](https://github.com/transact-rs/sqlx/blob/main/FAQ.md); [HN thread 2023](https://news.ycombinator.com/item?id=35239119)
- 0.9.0 added `SQLX_OFFLINE_DIR` environment-variable precedence for the macros ([CHANGELOG #3962](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)), and 0.9.0 made the `offline` feature optional so projects can build without serde ([#4077](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- 0.9.1 added a doc change: "document that bind parameter nullability is **not** compile-checked" ([#4345](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)) — i.e. passing `Option<T>`/NULL binds was never verified by the macros.

**Versus Drizzle / ORM DSLs (practical meaning):**
- The closest TS analogue per rs4ts.dev: "SQLx is 'Knex, but the compiler checks your SQL'… Diesel is 'TypeORM, but synchronous and statically typed end-to-end'… SeaORM is 'TypeORM/Prisma ergonomics that stay async.'" Coming from Drizzle, SQLx keeps you writing SQL strings but upgrades them from runtime errors to compile errors. There is no entity/relation layer, no lazy loading, no `find_many` — you write every JOIN yourself. — [rs4ts.dev](https://rs4ts.dev/17-database/10-orm-comparison/)
- diesel.rs's own comparison confirms sqlx performs the strongest class of checking ("compile time checks which verify your query at compile time"), while noting "diesel's checking is much more extensive and robust compared to what is currently implemented by sqlx" because diesel models types in Rust itself; sqlx depends on what each database's prepare response reports, and "these results vary widely between database systems and are often incomplete" (famous example: left-join nullability inference). — [diesel.rs compare page](https://diesel.rs/compare/compare_diesel/)
- The official position is explicitly anti-ORM: README tagline "Compile-time checked queries (if you want). See SQLx is not an ORM." A July 2025 HN thread summarized the design intent: sqlx "mainly provides the basic SQL functionality and then let you decide what to use on top of it" — the escape hatch is that you can always drop the `!` from a macro. — [HN 44690914](https://news.ycombinator.com/item?id=44690914)
- Macro-generated row types are unnameable anonymous types created at the invocation site; to return them from functions you must map into your own structs (via `#[derive(FromRow)]` or manual mapping), which is a well-documented boilerplate complaint. — [HN 43830858](https://news.ycombinator.com/item?id=43830858) (comment by 63stack, Apr 29, 2025)

### Inferences
- For a Drizzle refugee, the ergonomic delta is: you lose the fluent `.where()`/`.returning()` chain, gain compiler-verified SQL against the real schema. The `query_as!` macro + `FromRow` derive is the idiomatic middle ground; many teams alias columns and derive `FromRow` on domain structs.
- Compile-time checking is strictly stronger than Drizzle's types for *schema drift* (a renamed column breaks the build), but weaker for *dynamic/composable queries* — macros only check fully-static SQL text, so parameterized WHERE clauses fall back to runtime-checked `query()` or a query-builder crate like sea-query.

### Gaps
- I found no 2025–2026 benchmark quantifying macro-driven compile-time cost for current versions; the compile-time-bloat claims date mostly to 2023–2024 HN threads.

---

## Multi-Database Support: Which Backends, and How Portable Is Handwritten SQL?

### Takeaway
SQLx supports exactly four production backends: **PostgreSQL, MySQL, MariaDB, SQLite**. MSSQL was removed in 0.7 (June 2023) and is *not* coming back in the main crate soon — though third-party MSSQL drivers appeared in mid/late 2026. For the SQLite↔Postgres pair specifically, the overlap is better than commonly assumed (identical `ON CONFLICT` upsert syntax, both support `RETURNING`), but SQLx itself provides **no dialect translation** — handwritten SQL must be written to the intersection, or the app must switch on backend.

### Cited Findings

**Supported backends:**
- Current README: "Database Agnostic. Support for PostgreSQL, MySQL, MariaDB, SQLite. MSSQL was supported prior to version 0.7, but has been removed pending a full rewrite of the driver as part of our SQLx Pro initiative." — [SQLx README via search results](https://github.com/transact-rs/sqlx) (GitHub repo description, fetched 2026-12-28, confirms "Supports PostgreSQL, MySQL, and SQLite")
- The MSSQL removal: 0.7.0 CHANGELOG — "The `mssql` feature and associated database driver has been deleted from the source tree. It will return as part of our planned SQLx Pro offering…" — [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md). The "SQLx Pro" plan was announced in discussion [#1616](https://github.com/launchbadge/sqlx/discussions/1616) (Jan 2022, AGPL re-license idea), put "on indefinite hold" per abonander in Sep 2024, and in Dec 2025 abonander said the Pro plans "have long since been defunct… we got basically zero serious inquiries." — [Discussion #4124](https://github.com/transact-rs/sqlx/discussions/4124)
- Third-party/external drivers became possible in 0.9.0: "Compile-time support for external drivers" ([#3889](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)); the FAQ documents `sqlx-exasol` as an example. Community MSSQL drivers appeared in 2026: `sqlx-sqlserver` (lovasoa, Jul 2026), `sqlx-mssql-odbc` (Sep 2026), `sqlx-odbc` (sqlpage) — all flagged as not battle-tested. — [Discussion #1616 comments](https://github.com/launchbadge/sqlx/discussions/1616)
- The FAQ answers "Can SQLx Add Support for New Databases?" with: implementing support is "a huge lift… no plans to in the short term," and drivers no longer need to live in-tree since 0.7. — [SQLx FAQ.md](https://github.com/transact-rs/sqlx/blob/main/FAQ.md)

**Placeholders and basic portability:**
- The FAQ states SQLite's placeholder syntax "is effectively a superset of many databases' syntaxes, including MySQL and Postgres," and SQLx presents `$1`-style numeric placeholders for Postgres and SQLite through the same API; MySQL uses `?`. — [SQLx FAQ.md](https://github.com/transact-rs/sqlx/blob/main/FAQ.md)
- **SQLx does not translate dialects.** A December 2026 third-party library doc (toxi-db, which wraps sqlx's `Any` driver and adds its own translator) states: "sqlx's `Any` driver passes SQL straight through to the backend without touching it, so `?` placeholders and `DATETIME` columns reach PostgreSQL verbatim and fail there. This module rewrites the statement for the target backend before it is executed." — [toxi-db portability docs](https://rust-toxi.dev/docs/4.0.0/toxi-db/portability) (published 2026-12-20)
- The `Any`/`AnyPool` driver itself only decodes a narrow type set: bool, int, float, str, blob. "Any other type the backend reports fails at read time" (e.g. SQLite `BOOLEAN`/`DATETIME` declared columns fail through `Any` in sqlx 0.8; toxi-db works around with `CAST(col AS CHAR)`). 0.9.1 fixed `AnyQueryResult::last_insert_id()` for SQLite ([#4205](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)). — [toxi-db docs](https://rust-toxi.dev/docs/4.0.0/toxi-db/portability); [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)
- Practical upshot for a SQLite+Postgres product: most teams write one SQL dialect (the intersection) in migrations and queries rather than using `Any`. A December 2026 tested comparison (sqlsql.dev, runs recorded 2026-12-15 on PostgreSQL 19 and SQLite 3.54) found the engines agree on: `INSERT … ON CONFLICT … DO UPDATE` upsert (identical spelling on both), `INSERT … RETURNING` (both), `LIMIT/OFFSET` (both); and disagree on auto-increment id (PG: `GENERATED AS IDENTITY`/SERIAL; SQLite: `INTEGER PRIMARY KEY` rowid alias), booleans, and various type/function behaviors. — [sqlsql.dev postgres-vs-sqlite](https://sqlsql.dev/compare/postgres-vs-sqlite/)

**The specific dialect traps named in the brief:**
- **RETURNING:** supported by both PostgreSQL and SQLite (SQLite since 3.35, 2021). umbral-core's backend-feature enum lists `InsertReturning` as "Postgres + SQLite (3.35+); MySQL doesn't have it natively." — [umbral-core docs](https://docs.rs/umbral-core/latest/umbral_core/backend/enum.BackendFeature.html); [sqlsql.dev](https://sqlsql.dev/compare/postgres-vs-sqlite/). Note sqlx's bundled SQLite (via `libsqlite3-sys`, range-managed since 0.9) ships ≥3.40, so RETURNING is safe. — [CHANGELOG #3928/#4525](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)
- **UPSERT:** `INSERT … ON CONFLICT (cols) DO UPDATE SET col = excluded.col` has "same shape as Postgres" on SQLite (since SQLite 3.24). — [udb sqlite.rs source comments](https://docs.rs/udb/latest/src/udb/ir/compile/sqlite.rs.html); [sqlsql.dev](https://sqlsql.dev/compare/postgres-vs-sqlite/)
- **Booleans:** SQL has no portable boolean storage. umbral's matrix claims a "native BOOLEAN column type: Postgres + SQLite (since 3.23)" — **treat this claim as suspect**: SQLite historically stores booleans as INTEGER 0/1 with type affinity, and toxi-db (Dec 2026) reports SQLite columns declared `BOOLEAN` fail to decode through sqlx's `Any` driver ("Any driver does not support the SQLite type SqliteTypeInfo(Bool)"), recommending INTEGER 0/1 as the portable choice. — [umbral docs](https://docs.rs/umbral-core/latest/umbral_core/backend/enum.BackendFeature.html) vs [toxi-db docs](https://rust-toxi.dev/docs/4.0.0/toxi-db/portability) (conflicting sources flagged, not silently resolved)
- **AUTOINCREMENT vs SERIAL/IDENTITY:** SQLite's `INTEGER PRIMARY KEY` is a rowid alias (effectively auto-increment); Postgres uses `SERIAL`/`GENERATED AS IDENTITY`. No portable spelling exists; portable-schema projects avoid both by generating IDs in the app (e.g. ULID as `TEXT PRIMARY KEY` on both). — [toxi-db](https://rust-toxi.dev/docs/4.0.0/toxi-db/portability); [cratefield_adapter_postgres ADR summary](https://docs.rs/cratefield-adapter-postgres/latest/cratefield_adapter_postgres/)
- **JSON:** SQLite has only `JSON` (stored as TEXT with affinity); PostgreSQL has `JSONB` (binary, indexable). I did not find an authoritative 2025–2026 sqlx-specific source on JSONB type mapping in these searches; sqlx exposes `JsonRawValue`/`Json` types ([CHANGELOG #3859, #4123](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)). Treat detailed JSONB behavior as unverified here.
- **Timestamps:** SQLite's date/time functions (`datetime()`, `strftime`) don't exist in Postgres and vice versa; portable projects store ISO-8601 TEXT or Unix integers and compute times in Rust ("computed in Rust, never `NOW()`/`datetime()`" — the pattern documented in cratefield's ADR). sqlx 0.9.1 also fixed SQLite pre-epoch REAL datetime decoding ([#4340](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)), showing this area is still churny. — [cratefield docs](https://docs.rs/cratefield-adapter-postgres/latest/cratefield_adapter_postgres/); [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)

**Connection pooling per backend:**
- The pooling API is uniform: `PgPool`, `MySqlPool`, `SqlitePool` (and `AnyPool`) are all clones of a cheap `Pool<DB>` handle built from a URL or options; every pool type implements the same `Executor`/`Connection` traits, and queries are written against the `DB` generic. 0.9.1 fixes included a pool maintenance CPU-spin bug ([#4289](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)) and TCP_NODELAY enablement ([#4336](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)). The comparison sites confirm "All three expose a cheap clonable handle… Build it once at startup" as the standard pattern. — [rs4ts.dev](https://rs4ts.dev/17-database/10-orm-comparison/); [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)

### Inferences
- For the SQLite+Postgres target specifically, SQLx gives you one API and one placeholder style; the residual dialect work (boolean storage, ID generation, timestamp storage, JSONB indexing) is inherent to the two engines, not to SQLx — but SQLx won't help you paper over it. If interchangeable backends are a hard product requirement, plan for a "portable SQL subset" discipline (as several 2026 projects above demonstrably do) or accept `cfg`-gated SQL fragments.
- The MSSQL removal matters if the user ever needs it: it's gone from the mainline crate, and the "SQLx Pro" funded-rewrite rationale collapsed ("basically zero serious inquiries"). Third-party MSSQL drivers exist but are months old and unproven as of Dec 2026.

### Gaps
- No authoritative source found for how sqlx maps Postgres `JSONB` vs SQLite `JSON` at the type level in 0.9; needs a docs.rs/source check if it matters.
- The umbral claim of SQLite "native BOOLEAN since 3.23" conflicts with toxi-db's decode failures through `Any`; unresolved.

---

## Migrations

### Takeaway
Migrations are plain numbered `.sql` files managed by `sqlx-cli` (`sqlx database create`, `sqlx migrate run`, `sqlx migrate add`) and embedded into the binary with the `sqlx::migrate!()` macro — simpler and more transparent than ORM-managed migrations, with checksum-verified versioning via the `_sqlx_migrations` table, but no schema-diffing/auto-generation from Rust entities.

### Cited Findings
- Migrations are SQL files applied in order, tracked in a `_sqlx_migrations` table; the tooling ships as `sqlx-cli`. The rusthacks comparison table lists SQLx migrations as "SQL files via sqlx-cli" vs Diesel's autogenerated schema and SeaORM's Rust-or-SQL migrations. — [rusthacks.dev](https://rusthacks.dev/library/sqlx-vs-diesel-vs-seaorm); [rs4ts.dev](https://rs4ts.dev/17-database/10-orm-comparison/)
- 0.9.0's new `sqlx.toml` config format directly targets multi-database/multi-tenant setups: it can rename the `DATABASE_URL` env var per crate ("for multi-database workspaces"), rename or relocate the `_sqlx_migrations` table ("for multiple crates using the same database"), set global type overrides for macros, and configure SQLite extension loading at compile time. Official example projects: `examples/postgres/multi-database` and `examples/postgres/multi-tenant`. — [CHANGELOG #3383](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md); [Discussion #4271](https://github.com/transact-rs/sqlx/discussions/4271)
- Migration ergonomics improvements in 0.9.x: SQLite `no_tx` migration support ([#4015](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)), skip-migrations option ([#3846](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)), `Migrator::with_migrations()` ([#4020](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)), and 0.9.1 made the migrator error on `.sql` files that don't match the expected filename format ([#4367](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)) — i.e., stricter validation of migration files.
- Community sentiment specifically praises the migration story: an Apr 2026 r/rust comment calling other parts of sqlx into question still said "The only part of sqlx that I still really appreciate is how it handles migrations, which feels pretty smooth compared to other things I have tried." — [trustmebro.reviews aggregation](https://www.trustmebro.reviews/p/sqlx-6d9e63c9)
- Roadmap: abonander's Dec 2026 sponsor post lists "Completely overhaul the migration machinery, make it faster and more capable" as a funded-goal item — current machinery is good but acknowledged as needing work. — [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596)
- Test ergonomics: rusthacks notes "SQLx is ahead here. Its test attribute creates a fresh database for each test, applies the migrations and passes in a pool." (referring to the `#[sqlx::test]` attribute). — [rusthacks.dev](https://rusthacks.dev/library/sqlx-vs-diesel-vs-seaorm)

### Inferences
- For a self-hostable product where users run their own SQLite or Postgres instance, embedded migrations via `sqlx::migrate!()` are attractive: one binary, checksum-verified schema, no runtime dependency on external migration tooling. This maps cleanly to Drizzle Kit's `migrate` but with SQL-file truth rather than TS-defined schema.

### Gaps
- I did not verify current `sqlx-cli` version/crate stats separately from the `sqlx` crate, nor whether 0.9 changed the `_sqlx_migrations` table schema beyond the rename capability.

---

## Async Story: Tokio, Pooling, Performance

### Takeaway
SQLx is async-native and Tokio-first (with new smol/async-global-executor runtimes added in 0.9 as async-std successors); SQLite support is implemented by wrapping the blocking libsqlite3 in an async shim, and community benchmarks have historically placed Diesel ahead of SQLx on raw throughput — SQLx's performance pitch is "no abstraction overhead," not "fastest."

### Cited Findings
- README: "Truly Asynchronous. Built from the ground-up using async/await for maximum concurrency." 0.9.0 added `runtime-smol` and `runtime-async-global-executor` features "to replace usages of the deprecated `async-std` crate" ([#3791](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)); the deprecated combined `runtime-tokio-native-tls`-style features were deleted in 0.9.0. Tokio remains the primary runtime (changelog 0.9.0 includes "chore: update example to axum 0.8" [#4253](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)).
- MSRV policy: MSRV is the second-to-latest stable Rust at each 0.x.0 release; 0.9.x requires Rust 1.94.0. — [SQLx FAQ](https://github.com/transact-rs/sqlx/blob/main/FAQ.md); [crates.io](https://crates.io/crates/sqlx)
- Performance claims are contested: a 2023 HN comment asserted "in performance benchmarks Diesel beats SQLx, at least last I checked" ([HN 35239119](https://news.ycombinator.com/item?id=35239119)); a trustmebro.reviews aggregation of 289 Reddit/HN mentions (early 2018–early 2026) says "Recurring complaints focus on the performance overhead, with several users noting that it is significantly slower than Diesel in benchmarks" ([trustmebro.reviews](https://www.trustmebro.reviews/p/sqlx-6d9e63c9)). The Shuttle guide's table lists SQLx performance as "Fast, no abstraction overhead" and Diesel as "Fast, optimized" ([shuttle.dev](https://www.shuttle.dev/blog/2024/01/16/best-orm-rust)) — i.e., guide authors consider SQLx fast enough that the abstraction tax is ~zero, while acknowledging Diesel's optimization work.
- Prepared statements are used pervasively by design ("SQLx will never substitute query parameters for values on the client-side"), amortizing parse/plan cost across pool connections; a known footgun with proxies like PgBouncer/CockroachDB is solved with `.persistent(false)`. — [SQLx FAQ](https://github.com/transact-rs/sqlx/blob/main/FAQ.md)
- Pool internals have had real bugs fixed recently (num_idle underflow CPU-spin [#4289](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md), Postgres statement-cache memory leak [#4337](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md), Postgres rollback of transactions cancelled during BEGIN [#4394](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)) — evidence the pool is actively hardened but also that pooling edge cases exist.
- Known SQLite-specific behavior: SQLite write transactions are serialized (single-writer); a trustmebro summary lists "issues with SQLite write transactions" among technical footguns, and one HN commenter described hand-rolling "a SQLite with single writer/multi reader pool" instead. — [trustmebro.reviews](https://www.trustmebro.reviews/p/sqlx-6d9e63c9); [HN 40994216](https://news.ycombinator.com/item?id=40994216)

### Inferences
- For an Axum backend, SQLx's async-native design means no `spawn_blocking` wrapper (unlike Diesel in an async handler, which rs4ts.dev calls "a decision for the first day, not for the week before launch"). This is a decisive structural advantage for the user's Axum+Tokio stack.

### Gaps
- No 2025–2026 head-to-head throughput benchmark of sqlx vs Diesel vs SeaORM found in these searches; the performance complaints circulating are aggregated from 2018–2024-era anecdotes.

---

## Axum Integration Patterns

### Takeaway
The canonical pattern is: build one pool at startup, put it in Axum's `State` (pools are `Clone` + cheap), and use `pool.begin()` for per-request/per-transaction work; the sqlx repo itself maintains an Axum example (updated to Axum 0.8 in 0.9.0), and the ecosystem includes `tower-sessions-sqlx-store` for session middleware.

### Cited Findings
- The sqlx repo contains official example projects under `examples/` (verified directory listing on 2026-12-28: `examples/mysql`, `examples/postgres`, `examples/sqlite`, each with subdirectories); 0.9.0 changelog includes "#4253: chore: update example to axum 0.8," confirming an Axum example is maintained and current with Axum 0.8. — [GitHub examples/ listing](https://github.com/transact-rs/sqlx/tree/main/examples); [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)
- The `sqlx.toml` multi-database example in 0.9.0 is explicitly "written for Postgres but can be adapted to other databases" and demonstrates per-crate `DATABASE_URL` renaming for multi-database workspaces — relevant if the product needs to ship both a SQLite (self-hosted default) and Postgres (scaled) deployment of the same code. — [CHANGELOG #3383](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)
- Ecosystem: `tower-sessions-sqlx-store` (session-store middleware for tower/axum) is referenced in the official 0.9.0 changelog as a real consumer whose chrono/time feature-unification conflicts the maintainers had to document around — evidence the Axum/tower session integration path is exercised in practice. — [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)
- Production evidence: Windmill (workflow engine) uses sqlx "extensively" per its maintainer's Jan 2023 HN comment with compile-time-checked queries. — [HN 34519441](https://news.ycombinator.com/item?id=34519441). The transact-rs sponsor page claims "SQLx powers a large portion of Rust web applications from many different organizations, and it also forms the core of popular ORM frameworks like SeaORM." — [GitHub Sponsors transact-rs](https://github.com/sponsors/transact-rs/)
- Transaction pattern: `pool.begin()` returns a `Transaction` that "`ROLLBACK`s on Drop or can be explicitly `COMMIT`" (documented since 0.2.0 and unchanged in spirit; 0.9 refactors only removed the `#[doc(hidden)]` re-export of the unstable `TransactionManager` trait, which broke SeaORM until they adapted). — [CHANGELOG 0.2.0/0.9.0](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)

### Inferences
- Standard Axum wiring (pool in `State`, `FromRequestParts` extractors for transactions, middleware injecting a `Transaction` into request extensions) is well-trodden; the risk areas are not Axum-specific but SQLx-specific: SQLite write contention under concurrency, and macro/compile-time checks interacting with CI (offline mode or a CI Postgres service).
- Caveat for the writer: I verified the *existence and currency* of the official Axum example, not its contents line-by-line; code-level patterns above are inferred from trait docs and changelog evidence.

### Gaps
- No catalog of "known-good" Axum middleware libraries beyond tower-sessions-sqlx-store was compiled; a deeper pass on the tower-hyper ecosystem could add some.

---

## Momentum and Health (as of December 2026)

### Takeaway
SQLx is large, widely used, and actively maintained — but governance changed materially in 2026: LaunchBadge LLC no longer owns it, the repo moved to the maintainer-run `transact-rs` org, the commercial "SQLx Pro" idea was abandoned, and monetization now runs through GitHub Sponsors/Open Collective with a $1,000/month first goal. Momentum is real (17.9k stars, ~232M lifetime crate downloads, two releases in 2026) but the project remains predominantly one primary maintainer (abonander) working it around a full-time job at ClickHouse.

### Cited Findings

**Quantitative (fetched live 2026-12-28 unless noted):**
- GitHub: **17,905 stars, 1,867 forks, 810 open issues+PRs**; repo `transact-rs/sqlx` (redirects from `launchbadge/sqlx`), last push 2026-12-29 (UTC-clock artifact; effectively now), default branch `main`, license field Apache-2.0, discussions enabled. — [GitHub API repo metadata](https://api.github.com/repos/transact-rs/sqlx)
- crates.io `sqlx`: **latest version 0.9.1 (2026-11-18); 0.9.0 (2026-05-21); 0.9.0-alpha.1 (2025-10-15); 0.8.6 (2025-05-19, 112,997,195 downloads)**. Total downloads 231,826,089; "recent downloads" figure shown by crates.io at fetch time: 77,201,106 (window semantics per crates.io's current display). Dependents: 4,860. MSRV 1.94.0. Owners: **abonander (Austin Bonander), mehcode (Ryan Leckey)**. — [crates.io/crates/sqlx](https://crates.io/crates/sqlx) (as surfaced via search, published-date fields 2026-11-18)
- Release cadence: roughly one minor per 1.5–2 years historically (0.7: 2023-06-30; 0.8: 2024-07-22; 0.9.0: 2026-05-06/21), with patch releases in between (0.9.1: 2026-11-18). The 0.7.0 cycle had "at least 70 pull requests… 43 new contributors." — [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)
- OpenSSF Scorecard (as of Aug 24, 2026): overall 4.6/10, with **Maintained 10/10** ("19 commits and 5 issue activity found in the last 90 days") and Code-Review 8/10. Note the 90-day commit count is low in absolute terms. — [OpenSSF scorecard via deps.dev](https://deps.dev/project/github/launchbadge%2Fsqlx)
- Code-health analysis (hotspots.dev, Oct 27, 2026): 3,319 functions analyzed; top complexity hotspots are dormant SQLite/Postgres-decode/macro-parse code, while MySQL protocol and TLS code show recent churn — "Active development and structural debt coexist here." — [hotspots.dev post](https://hotspots.dev/blog/2026-10-27-launchbadge-sqlx/)

**Governance/ownership changes 2025–2026:**
- 0.9.0 announcement (May 2026): "the SQLx repository will be transferred to a new GitHub organization: https://github.com/transact-rs/ … because SQLx has not been owned or maintained by LaunchBadge, LLC. for a few years now, and has since been informally transferred to the collective ownership of its principal authors." — [Discussion #4271](https://github.com/transact-rs/sqlx/discussions/4271)
- abonander (primary maintainer, inventor of the `query!()` macros): "I personally have long since moved on from LaunchBadge… My current employer gracefully allows me to work on SQLx as part of my normal duties" — per a Dec 2025 discussion, that employer is **ClickHouse**, and "there isn't really any dedicated time blocked out for it." — [Discussion #4124](https://github.com/transact-rs/sqlx/discussions/4124); [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596)
- **GitHub Sponsors launched 2026-12-12** for the transact-rs org, funds via Open Source Collective. First commitment: **Encore.dev pledged $100/month for 12 months**; first goal $1,000/month → hire a junior triage contributor → then "monthly scheduled releases." Future wishlist: bulk-insert API, migration machinery overhaul, nullability-inference fixes, MSSQL driver return, extracting the runtime-abstraction API, expanding to other databases. — [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596); [GitHub Sponsors page](https://github.com/sponsors/transact-rs/)
- Ryan Leckey (@mehcode), SQLx co-author, is crates.io co-owner and part of the transact-rs team ("Some of my colleagues and I, including SQLx co-author Ryan Leckey, created this org"); he "has been tinkering with a new date-time crate for the past year." Former LaunchBadge colleagues "have even expressed intent of joining the project full-time." — [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596)
- The "SQLx Pro" paid-driver initiative is defunct: "These plans have long since been defunct because we didn't want to put in all that effort if no one was interested and… we got basically zero serious inquiries." — [Discussion #4124](https://github.com/transact-rs/sqlx/discussions/4124)
- 0.9.1 added an `AI_POLICY.md` rejecting AI-generated issues/PRs "authored primarily or entirely by agents like Claude Code" — a signal the project is fielding AI-slop contribution pressure and codifying policy. — [CHANGELOG 0.9.1 #4472](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)

**Production users / adoption:**
- Windmill (uses sqlx extensively, per its maintainer). — [HN 34519441](https://news.ycombinator.com/item?id=34519441)
- Encore.dev (sponsoring; built on Rust web services). — [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596)
- SeaORM (the most prominent Rust async ORM) is built on SQLx's drivers, so SQLx's health directly underpins SeaORM. — [transact-rs sponsors page](https://github.com/sponsors/transact-rs/); [rs4ts.dev](https://rs4ts.dev/17-database/10-orm-comparison/)
- Community sentiment aggregate (289 mentions, 2018–early 2026): 66% positive / 17% mixed / 17% negative. — [trustmebro.reviews](https://www.trustmebro.reviews/p/sqlx-6d9e63c9)

### Inferences
- The 2026 governance change is a net *clarification*, not a red flag per se: ownership moved to the people actually writing the code, and the project finally got a funding channel. But the concentration risk is real — one primary maintainer with day-job constraints is the single biggest long-term risk factor, and the sponsor page exists precisely because "the maintenance burden for SQLx has continued to grow."
- Compared to adjacent options: SQLx remains the default recommendation for "SQL-fluent team building an async web service" in 2024–2025 comparison guides ([rusthacks.dev](https://rusthacks.dev/library/sqlx-vs-diesel-vs-seaorm): "For a small or medium service with a team that's comfortable in SQL, I pick SQLx. It's my default.").

### Gaps
- **"ktonga" as a maintainer could not be verified**: no source found in this research lists ktonga among current SQLx maintainers or crates.io owners (owners are abonander and mehcode). The brief's mention may refer to an early-era contributor or be a misremembering; flagging as unverifiable rather than asserting either way.
- Exact crates.io download *velocity* trend (monthly) was not captured beyond the aggregate figures above; the "Recent downloads: 77,201,106" figure's time window is not documented on the page I saw.
- No independent audit of 2026 commit frequency beyond the OpenSSF 90-day count (19 commits) and the hotspots.dev snapshot.

---

## Known Criticisms

### Takeaway
The recurring criticisms are (1) the compile-time-checking workflow (DB-at-compile-time, `.sqlx` cache staleness, macro/IDE friction), (2) no query composability for dynamic queries — the biggest structural gap vs a DSL like Drizzle/sea-query, (3) macro-generated row types forcing boilerplate mapping, (4) nullability inference false-positives, and (5) historically weaker performance than Diesel. Maintenance concerns center on single-maintainer concentration, which the Dec 2026 sponsorship push directly addresses.

### Cited Findings
- **Compile-time workflow:** "the fact that it calls out to a database in a proc macro is pretty insane. It significantly slows down compilation with a lot of queries, and doesn't work reliably with rust-analyzer" and "inconsistent handling of nullability that would regularly break compilation" — a team that migrated away to cornucopia, Mar 2023. — [HN 35239119](https://news.ycombinator.com/item?id=35239119). Offline mode mitigates the DB requirement but "is finnicky to set up in each environment and introduces the risk that you forget to update it." — same thread (necubi). A Jul 2025 HN commenter: "it was really awkward (nigh impossible) to abstract away the underlying DB backend… Now I don't use SQLx at all." — [HN 44692758](https://news.ycombinator.com/item?id=44692758) (with replies noting offline mode and per-backend pools improved things).
- **Dynamic query composability:** "Sqlx is completely lacking in the query composability department… Gets even worse if you have to parameterize WHERE clauses." — 63stack, Apr 2025. — [HN 43830858](https://news.ycombinator.com/item?id=43830858). The common answer in-thread: use `sea-query` or SeaORM for composable queries, or integration-test dynamic SQL; sqlx maintainer-adjacent commentary agrees "compile time query checking doesn't scale that well to dynamic queries." — [HN 44690914](https://news.ycombinator.com/item?id=44690914) (dathinab, Jul 2025).
- **Boilerplate / entity layer:** "there's just SO much boilerplate… I have to create dedicated record structs for all of my domain models" and testing-drag complaints. — [HN 34519024/34519441](https://news.ycombinator.com/item?id=34519024). Joins with duplicate column names force aliasing discipline; left-joined columns must be manually marked nullable in row structs (long-standing issue #367 referenced in-thread). — [HN 43830858](https://news.ycombinator.com/item?id=43830858)
- **Nullability inference:** diesel.rs's comparison states diesel's checking "is much more extensive and robust compared to what is currently implemented by sqlx," citing sqlx's dependence on each database's prepare metadata; SQLx's own FAQ concedes EXPLAIN-based inference "is not stable or completely documented" and errs toward false-nullable. 0.9.0 changed Postgres behavior here ("force generic plan for better nullability inference," [#3541](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md)), and the Dec 2026 sponsor wishlist still lists "Fix the nullability inference and compiler errors in the macros." — [diesel.rs](https://diesel.rs/compare/compare_diesel/); [FAQ](https://github.com/transact-rs/sqlx/blob/main/FAQ.md); [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596)
- **Performance vs Diesel:** repeated community claims that Diesel outperforms sqlx in benchmarks (2023 HN; trustmebro aggregation "early 2018 and early 2026"). No 2025–2026 numbers verified here. — [HN 35239119](https://news.ycombinator.com/item?id=35239119); [trustmebro.reviews](https://www.trustmebro.reviews/p/sqlx-6d9e63c9)
- **Maintenance concerns:** the project's own maintainer says "the maintenance burden for SQLx has continued to grow, and it really does deserve someone working on it full-time"; MSSQL support is gone with no near-term return; the OpenSSF "19 commits in 90 days" figure suggests a lean bus factor. Counter-evidence: 0.9.x shipped two releases in 2026 with a long tail of community PRs (the 0.9.1 changelog alone lists ~50 merged PRs from dozens of contributors), and the sponsor campaign launched Dec 2026 with a corporate backer (Encore.dev). — [Discussion #4596](https://github.com/transact-rs/sqlx/discussions/4596); [CHANGELOG](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md); [OpenSSF via deps.dev](https://deps.dev/project/github/launchbadge%2Fsqlx)

### Inferences
- The criticism pattern is consistent across 2023–2026 and none of the structural complaints (no DSL, macro ergonomics, nullability) were fixed by 0.9 — they're philosophical tradeoffs the maintainers have consciously kept ("SQLx is not an ORM"). A decision-maker should treat "I will write SQL by hand and own the dialect intersection" as the actual cost of admission, not a temporary rough patch.
- The maintenance-risk question pivots on the sponsorship campaign launched 2026-12-12: watch whether the $1,000/month goal is met in 2027 — that's the maintainer's own stated trigger for hiring and monthly releases.

### Gaps
- No systematic 2026 sentiment survey beyond the trustmebro aggregate (which spans 2018–2026); no verified 2025–2026 performance benchmarks vs Diesel/SeaORM.