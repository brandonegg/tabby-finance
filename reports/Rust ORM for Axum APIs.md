# Rust ORM for Axum APIs

SeaORM vs. Diesel vs. sqlx (and the rest) for the `tabby-finance` API, judged against
the stated priorities: SQL-like database, self-hostable, interchangeable SQLite and
PostgreSQL, Drizzle-like type-safe query syntax, widely used, actively maintained,
with momentum.

Method note: the research subagents timed out repeatedly (10/10 attempts), so this
report was built directly from primary sources — GitHub API and crates.io release /
download / MSRV data fetched 23 Dec 2026, official docs and release notes
(SeaQL, Diesel, sqlx.dev), and reputable 2025–2026 comparisons where noted.
Download counts are inflated by transitive dependencies and are used only as a
rough momentum signal, alongside stars and release cadence. No code was written.

## Recommendation

**SeaORM 2.0.4 — as the primary data layer, with sqlx available as its escape
hatch (SeaORM is built on sqlx + SeaQuery).**

It is the only candidate that is simultaneously async-native for Axum, an actual
ORM with a schema/entity-first, fluent, type-safe builder and relations, and
designed around one `Database::connect(DATABASE_URL)` that works for both SQLite
and PostgreSQL. That combination maps most closely to what you liked about
Drizzle: declare the model once, write queries in Rust, switch databases by
configuration rather than by rewriting the query layer.

What would flip the recommendation:

- **Flip to sqlx 0.9** if compile-time checking of the SQL itself (against a live
  database or a committed offline cache) matters more than ORM ergonomics, and
  you are comfortable writing and owning all SQL, `FromRow` structs, joins, and
  relations by hand. sqlx has by far the most momentum and is the safest
  "boring default" for a Tokio/Axum backend — but it is explicitly *not* an ORM,
  so the Drizzle-like builder and relations you want do not exist there.
- **Flip to Diesel + diesel-async** only if maximum compile-time safety (queries
  checked against a generated `schema.rs`, no database needed at build time) is
  worth the sync-first core, a second async crate, libpq, and SQLite handled
  through a sync-connection wrapper. For a native-async Axum API that wants
  SQLite ↔ PostgreSQL interchangeability, it is the weakest of the three on
  ergonomics, despite the strongest type system.
- **Reopen the set** only if you discover a hard requirement none of these meet
  well (e.g. Postgres-only features that must also run on SQLite unchanged) —
  the honest answer then is a restricted "portable subset" of SQL/types, not a
  different library. See "Interchangeability, in practice" below.

## Verified snapshot (23 Dec 2026)

| | SeaORM | Diesel | sqlx | diesel-async |
|---|---|---|---|---|
| Latest stable | 2.0.4 — 27 Sep 2026 | 2.4.1 — 4 Dec 2026 | 0.9.1 — 18 Nov 2026 | 0.10.1 — 4 Dec 2026 |
| Type | Async ORM, entity + fluent builder | Sync ORM + query-builder DSL | Async SQL toolkit, **not an ORM** | Async connection layer over Diesel's DSL |
| GitHub stars | 10,049 (SeaQL/sea-orm) | 14,352 (diesel-rs/diesel) | 17,887 (transact-rs/sqlx) | 830 (diesel-rs/diesel_async) |
| Last push | 15 Dec 2026 | 23 Dec 2026 | 20 Dec 2026 | 24 Nov 2026 |
| crates.io downloads (total / recent) | 32.7M / 7.2M | 52.8M / 15.4M | 227.2M / 75.5M | 22.2M / 8.8M |
| Min. Rust | 1.94 | 1.88 | 1.94 | — |
| Databases | PostgreSQL, MySQL/MariaDB, SQLite | PostgreSQL, MySQL, MariaDB, SQLite | PostgreSQL, MySQL/MariaDB, SQLite (MSSQL removed in 0.9 line) | PostgreSQL, MySQL, SQLite (via sync wrapper) |
| Async | Native | No — separate `diesel-async` | Native | Yes (the point of the crate) |
| Query checking | Rust types/columns at compile time; SQL/schema validity at runtime | Full compile-time, against generated `schema.rs` | Compile-time via `query!` against a live DB or `.sqlx` offline cache | Same as Diesel |

All three are actively maintained right now — every repo was pushed to within
days of this report, and each shipped a major or minor release in the last
quarter. The differences are about *what* they check and *how* async and
multi-database work, not about whether they are alive. (One caveat: the GitHub
API flagged `diesel-rs/diesel_async` as `archived` while also reporting a push
on 24 Nov 2026 and a crate release on 4 Dec 2026, so treat "archived" as
unresolved and re-check at adoption time. Its 830 stars vs. Diesel's 14k also
shows async is a side crate, not the main line.)

## What "Drizzle-like" actually maps to in Rust

Drizzle is schema-as-code in TypeScript: tables/columns/relations defined once,
two typed APIs (SQL-like builder and relational `findMany` with `with:`),
migrations generated from the schema by Drizzle Kit, one API across PostgreSQL,
MySQL and SQLite. No Rust crate reproduces that exactly — Rust needs generated
code or macros where TypeScript infers types. The mapping:

| Drizzle idea | SeaORM | Diesel | sqlx |
|---|---|---|---|
| Schema as code, single source | Entities (`DeriveEntityModel`, 2.0 `#[sea_orm::model]`) + `sea-orm-cli generate entity` from a live DB; migrations as Rust in `sea-orm-migration` | `diesel print-schema` generates `schema.rs`; models derive `Queryable`/`Insertable`; migrations are hand-written SQL | None — you write SQL and `FromRow` structs; the schema lives in the database / migration files |
| SQL-like type-safe builder | Fluent builder: `User::find().filter(User::Column::Email.eq(...)).all(db).await` | DSL: `users::table.filter(users::id.eq(id)).first::<User>(conn)?` | Raw SQL strings; `query_as!(User, "SELECT ... WHERE id = $1", id)` |
| Relational queries / `with:` | `find_related`, eager loading, Entity Loader (2.0), nested `ActiveModel` saves | Explicit joins / `left_join`; no `with:`-style nesting | Hand-written joins; you assemble the nested shape yourself |
| Migrations from schema | Rust `MigrationTrait` with `up`/`down`, `Migrator::up(db, None)`, CLI + programmatic | `diesel migration generate` → `up.sql`/`down.sql`, `embed_migrations!` + `run_pending_migrations` | SQL files via `sqlx-cli`, embedded with `migrate!`, run at startup |
| Switch DB by URL | `Database::connect("sqlite://...")` or `"postgres://..."` → same `DatabaseConnection` | Feature flags + backend types (`PgConnection` vs `SqliteConnection`); queries are generic, connections are not | `PgPool` vs `SqlitePool`; `query!` SQL is mostly portable, but you re-prepare the offline cache per dialect |

The honest gap: **no Rust option checks your queries against the live schema at
compile time *and* gives you an ORM builder.** Diesel and sqlx check more;
SeaORM gives you more ORM. That trade-off is the whole decision.

## SeaORM — the Drizzle-adjacent pick

SeaORM (SeaQL, first released 2021, 1.0 in Aug 2024, 2.0 stable 20 Jul 2026 after
43 release candidates) is an async ORM built on SeaQuery for query generation and
sqlx for execution. In Axum it is a one-liner of state:

```rust
let db = sea_orm::Database::connect(&database_url).await?;
// Router::new().with_state(db)  // DatabaseConnection is Clone
async fn handler(State(db): State<DatabaseConnection>) { /* ... */ }
```

Queries read like the Drizzle builder, not like SQL strings:

```rust
let user = User::find_by_id(id).one(&db).await?;
let users = User::find()
    .filter(user::Column::Email.eq(email))
    .order_by_asc(user::Column::Id)
    .paginate(&db, 20).fetch_page(0).await?;
let posts = user.find_related(Post).all(&db).await?; // relations
```

Type safety is real but bounded: column names, value types, and result shapes are
checked by the compiler; whether a generated statement is valid for the *actual*
schema (missing column, bad type after a migration) is only found at runtime.
Complex or dynamic queries (conditional filters, ad-hoc reports) are where SeaORM
is strongest — the builder is runtime-composable, which is exactly where
Diesel's compile-time DSL gets awkward. 2.0 adds a new entity format with
relations declared on the struct, an Entity Loader to avoid N+1, and
`sea-orm-sync` for CLI tools.

Migrations are Rust, not SQL files: `MigrationTrait::up/down` built on
`sea-orm-migration`'s schema DSL, registered in a `Migrator`, runnable from the
CLI (`sea-orm-cli migrate up`) or programmatically at startup
(`Migrator::up(&db, None).await?`) — which suits a single-binary self-hosted
deploy. The DSL emits dialect-correct DDL, but some migrations must branch on
`manager.get_database_backend()` (e.g. Postgres triggers vs. SQLite triggers,
JSON handling).

Risks: it is the youngest and smallest of the three (10k stars, 226 open
issues), 2.0 is still settling (2.0.4 is the fourth patch), and there is less
third-party material than for Diesel/sqlx. Its larger dependency tree and
runtime query building cost a little performance — negligible for a finance
API's CRUD, worth remembering for hot reporting queries, where dropping to
SeaQuery/sqlx raw SQL is the intended escape hatch.

## Diesel — maximum compile-time safety, async bolted on

Diesel (2015, 2.4.0 on 13 Nov 2026, 2.4.1 on 4 Dec 2026) takes the opposite
bet: the query DSL is checked entirely in the type system against a generated
`schema.rs`, so a renamed column or wrong bind type is a compile error with no
database in the loop. That is the strongest safety guarantee of any Rust option.

For this project it has three structural costs:

1. **The core is synchronous.** Axum handlers need `diesel-async` (a separate
   crate, 830 stars) or `spawn_blocking` around a sync pool (r2d2/deadpool).
   `diesel-async` covers Postgres (tokio-postgres) and MySQL natively, but
   SQLite only through `SyncConnectionWrapper` — a sync connection wrapped to
   look async, which blocks a thread while it waits.
2. **Postgres needs libpq** for the sync backend (native system dependency);
   `diesel-async` avoids it via tokio-postgres, but then you are on the side
   crate for the main database too.
3. **Schema and migrations are per-database workflows**: `diesel print-schema`
   and `diesel.toml` are driven by `DATABASE_URL`, and `up.sql`/`down.sql` files
   are written per migration. Embedded migrations (`embed_migrations!` +
   `run_pending_migrations`) do work at startup, but a codebase that must serve
   both databases needs both schemas kept in step.

Diesel is the right answer if you are building a large, long-lived system where
compile-time guarantees dominate and you accept sync-first thinking. For a new
Axum API whose first requirement is "SQLite locally, PostgreSQL in production,
same code", the async and dual-backend friction is real.

## sqlx — the momentum leader, and not an ORM

sqlx (2019, now under `transact-rs`, 0.9.0 May 2026, 0.9.1 Nov 2026) is an
async SQL toolkit: you write SQL, and optionally `query!`/`query_as!` check it
against a live database at compile time, or against a committed `.sqlx` offline
cache (`cargo sqlx prepare`, `SQLX_OFFLINE=true`) so CI and Docker builds need
no database. It is the most-downloaded option by a wide margin and the default
many Tokio teams converge on.

```rust
#[derive(FromRow, Serialize)]
struct User { id: i64, name: String }

async fn get_user(State(pool): State<PgPool>, Path(id): Path<i64>) {
    sqlx::query_as::<_, User>("SELECT id, name FROM users WHERE id = $1")
        .bind(id).fetch_optional(&pool).await
}
```

Strengths for self-hosting: pure Rust Postgres driver (no libpq), built-in
pooling, transactions, `#[sqlx::test]`, embedded migrations via `migrate!`, and
the same `$1` placeholder style for Postgres and SQLite. Weaknesses for this
brief: there is no schema definition, no relations, no builder — every query,
join, pagination scheme, and error mapping is yours to write and keep portable.
The compile-time checking also has a build-time cost: `query!` needs a database
(or a prepared cache) on every machine/CI job that builds the crate, and the
cache must be regenerated per dialect when you switch — a well-documented
gotcha. If your team thinks in SQL and wants control over every statement
(finance reporting, audit queries), this is arguably better than an ORM. If
you want Drizzle's builder + relations, it is not a substitute.

## Interchangeability, in practice

No candidate makes SQLite and PostgreSQL truly free to swap; they differ in
*where* the dialect work shows up.

- **Placeholders and quoting.** SeaORM and Diesel generate SQL from an AST, so
  `$1` vs `?` and `"col"` vs `` `col` `` are handled for you. sqlx leaves the
  string to you — but helpfully uses `$1` for both Postgres and SQLite (only
  MySQL uses `?`), so many queries are literally identical.
- **Types.** SeaORM's type mapping is the clearest evidence of the seam:
  `Json` → `json`/`jsonb` on Postgres but `json_text` on SQLite; `Enum` →
  native Postgres enums vs. `enum_text`; `Array`, `Inet`, `Cidr`, `LTree` are
  Postgres-only (`N/A` on SQLite); `BigInteger` collapses to `integer`/i64 on
  SQLite. Diesel and sqlx expose the same divergences as distinct Rust types
  per backend. Design rule for all three: keep the shared domain on a portable
  subset (i64 ids, String/Decimal amounts, ISO-8601 timestamps stored as text
  or `timestamptz`/`datetime` by dialect, JSON as text on SQLite), and treat
  Postgres-only features as a deliberate, isolated exception.
- **DDL.** SQLite `ALTER TABLE` is limited — adding/renaming columns is fine,
  changing a column type means create-copy-drop. Postgres migrations can be
  atomic (transactional DDL); SQLite/MySQL atomic migration is not supported
  in SeaORM. Test migrations on *both* databases in CI, not just Postgres.
- **Upserts / `RETURNING`.** `ON CONFLICT ... DO UPDATE` is portable across
  SQLite and Postgres; `RETURNING` is now broadly available (including SQLite
  ≥3.35 and, in Diesel 2.4, MariaDB), but still check it per backend.
- **Concurrency.** SQLite is single-writer (WAL helps readers). "Interchangeable"
  means the *code* runs on both; production load that needs many writers is
  still a Postgres decision.

## Migrations and self-hosting

All three embed migrations in the binary and can run them at startup, so a
single Docker image / binary can migrate itself — pick the mechanism you like:

- SeaORM: Rust `Migrator::up(&db, None)` at startup (or `sea-orm-cli` in dev).
- Diesel: `embed_migrations!("migrations")` + `conn.run_pending_migrations(MIGRATIONS)`
  (sync) or `AsyncMigrationHarness` (diesel-async). Run it once, from one
  process, before serving — replicas racing to migrate is a classic failure.
- sqlx: `sqlx::migrate!()` embedded `Migrator::run(&pool)`; `sqlx migrate
  build-script` is needed so Cargo rebuilds when a `.sql` file changes.

For self-hosting specifically: SQLite default (zero external services, file
path in `DATABASE_URL`) + PostgreSQL when you outgrow it is a clean story with
all three. Prefer running migrations at startup only for the SQLite
single-instance case; for multi-replica Postgres deploys, gate migration on a
single deploy step. Also note the local `api/Cargo.toml` declares
`rust-version = "1.85"`: SeaORM 2.0.4 and sqlx 0.9.1 both require Rust 1.94
(Diesel 2.4.1 needs 1.88), so the declaration must be raised before adopting
any current release. The local toolchain (1.99.1) is already fine.

## Ruled out

- **Prisma Client Rust** — repository archived 21 Mar 2025, README states it is
  "no longer being maintained" (1.9k stars). Prisma ORM itself became
  Rust-free in v7 (Nov 2025). Not a candidate.
- **`orm` crate** — last updated 2017 (v0.2.0). Dead.
- **rbatis 4.9.11** — actively maintained (Nov 2026, 2.5k stars) and broad
  (MySQL, Postgres, SQLite, MSSQL, …), but it is a MyBatis-style compile-time
  dynamic-SQL template engine, not a Drizzle-like Rust-idiomatic builder; docs
  are largely Chinese and the Axum ecosystem around it is thin. Niche, not
  recommended here.
- **Squelette** — no maintained crates.io release could be verified. Not a
  candidate.
- **rusqlite 0.44** — excellent, but SQLite-only and synchronous; it cannot
  satisfy the PostgreSQL requirement on its own.

## Next steps for `tabby-finance`

1. Bump `rust-version` in `api/Cargo.toml` to `1.94` (required by SeaORM 2.0 /
   sqlx 0.9) and confirm CI uses the same toolchain.
2. Prototype one real slice end-to-end on both databases: a `User`/`Account`
   entity with a relation, a paginated list, an insert with `RETURNING`, and a
   migration that runs on an in-memory SQLite and a Postgres testcontainer.
   That single prototype exercises every seam above.
3. Write down the portable-type policy before adding Postgres-only features
   (arrays, native enums, `timestamptz` vs. text dates, decimal handling for
   money) and the migration policy (auto-migrate on SQLite startup; explicit
   step for multi-replica Postgres).
4. Keep sqlx/SeaQuery raw-SQL access available for reporting queries; do not
   force complex finance reports through the ORM builder.

## Sources

- SeaORM: https://www.sea-ql.org/SeaORM/ ; announcement of 2.0:
  https://www.sea-ql.org/blog/2026-07-27-sea-orm-2.0 ; migration docs:
  https://www.sea-ql.org/SeaORM/docs/next/migration/writing-migration/ ;
  type mappings: https://www.sea-ql.org/blog/2024-04-08-whats-new-in-seaorm-1.0-rc.x
- Diesel: https://diesel.rs/ ; 2.4.0 release: https://diesel.rs/news/2_4_0_release ;
  diesel-async docs: https://docs.diesel.rs/main/diesel_async/index.html
- sqlx: https://sqlx.dev/ ; offline mode: https://sqlx.dev/offline ;
  migrations: https://sqlx.dev/migrations ; SQLite chapter: https://sqlx.dev/sqlite ;
  0.9 upgrade guide: https://sqlx.dev/upgrading
- GitHub API / crates.io API, fetched 23 Dec 2026 (stars, pushes, versions,
  downloads, MSRV) — see the snapshot table for the numbers.
- Comparisons used only for corroboration: Rustify (2026), Rustfinity
  "Choosing a Rust ORM in 2026", Encore "How to Add a PostgreSQL to an Axum API",
  tomcn.uk "SQLx vs Diesel vs SeaORM: Transactions Tested" (9 Dec 2026).
- Drizzle: https://orm.drizzle.team/ (schema, type-safe builder, relations,
  Drizzle Kit migrations, Postgres/MySQL/SQLite).
- Prisma Client Rust (archived): https://github.com/Brendonovich/prisma-client-rust
