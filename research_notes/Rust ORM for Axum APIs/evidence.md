# Evidence notes — Rust ORM for Axum APIs

Fetched 23 Dec 2026. Subagent research timed out on all 10 attempts (5 initial + 5 retries); this file is built directly from primary sources (GitHub API, crates.io API, official docs/release notes) plus reputable 2026 comparisons where noted.

## Verified snapshot

GitHub API (23 Dec 2026):
- SeaQL/sea-orm: 10,049 stars, 755 forks, 226 open issues, pushed 2026-12-15, created 2021-02-09.
- diesel-rs/diesel: 14,352 stars, 1,315 forks, 208 open issues, pushed 2026-12-23, created 2015-08-29.
- transact-rs/sqlx (moved from launchbadge/sqlx): 17,887 stars, 1,855 forks, 803 open issues, pushed 2026-12-20, created 2019-12-28.
- diesel-rs/diesel_async: 830 stars, pushed 2026-11-24; API returned `archived: true` with `archived_at: null` — ambiguous, but crate 0.10.1 was published 2026-12-04, so do not call it dead on crate evidence alone.
- rbatis/rbatis: 2,491 stars, pushed 2026-11-14.

crates.io API (23 Dec 2026, `max_version`, total downloads, recent downloads, updated_at):
- sea-orm 2.0.4, 32,742,053, 7,248,581, 2026-09-27; MSRV (versions endpoint) 1.94.0.
- diesel 2.4.1, 52,754,104, 15,391,028, 2026-12-04; MSRV 1.88.0.
- sqlx 0.9.1, 227,159,152, 75,493,523, 2026-11-18; MSRV 1.94.0.
- diesel-async 0.10.1, 22,222,735, 8,762,306, 2026-12-04.
- sea-query 1.0.2, 45,148,227, 8,831,351, 2026-08-12.
- rbatis 4.9.11, 689,443, 20,808, 2026-11-13.
- rusqlite 0.44.0, 203,088,155, 91,650,213, 2026-12-10 (SQLite only, sync).
- orm 0.2.0, 5,727 total, updated 2017-05-10 (dead).

Releases:
- SeaORM 2.0 stable 2026-07-20 per SeaQL announcement (43 release candidates; 1.0 on 2024-08-04). Some secondary blogs incorrectly date 2.0 to January 2026 — official date used here. Built on SeaQuery, execution via sqlx.
- Diesel 2.4.0 on 2026-11-13 (14 months of work, 76 contributors), 2.4.1 on 2026-12-04.
- sqlx 0.9.0 in May 2026 (changelog 2026-05-06; announcement 2026-05-21), 0.9.1 on 2026-11-18.

## Key facts

- SeaORM: async, entity-first (`DeriveEntityModel` / 2.0 `#[sea_orm::model]`), fluent builder (`User::find().filter(...).all(db).await`, `find_by_id`, relations, paginator, cursor pagination), migrations as Rust `sea-orm-migration` (`Migrator::up`), `Database::connect(DATABASE_URL)` → `DatabaseConnection` in Axum `State`. Compile-time checks cover Rust types/columns, not live-schema validity (runtime query building). Type mapping: Json→json/jsonb vs json_text (SQLite), Enum→native vs enum_text, Array/Inet/Cidr PG-only, BigInteger→integer (SQLite, i64).
- Diesel: sync core, compile-time DSL against generated `schema.rs`, no DB needed at build. Async only via separate `diesel-async` (AsyncPgConnection via tokio-postgres, AsyncMysqlConnection, SQLite via `SyncConnectionWrapper` wrapping a sync connection). Postgres sync path needs libpq. Migrations: SQL `up.sql`/`down.sql` via diesel_cli + `embed_migrations!` / `run_pending_migrations`.
- sqlx: async SQL toolkit, explicitly "not an ORM". `query!`/`query_as!` check SQL + bind/result types against a live DB at compile time, or a committed `.sqlx` offline cache (`SQLX_OFFLINE`, `cargo sqlx prepare`). Placeholders: `$1..` for Postgres *and* SQLite in sqlx; `?` for MySQL. `Pool` generic over DB type — pool type changes, query code mostly portable but dialect SQL/types diverge. Migrations: SQL files via sqlx-cli, embedded with `migrate!`. No schema definition, no relations.
- Interchangeability: no candidate gives full free switching. Builders (SeaORM, Diesel) abstract placeholders/quoting; raw SQL (sqlx) needs per-dialect handling. SQLite `ALTER TABLE` is limited (type changes = rebuild table); Postgres-only features (arrays, native enums, inet/cidr, RETURNING nuances, money) have no SQLite equivalent. SeaORM migrations branch on `manager.get_database_backend()`.
- Prisma Client Rust: repo archived 2025-03-21, README says "no longer being maintained", 1.9k stars. Prisma ORM itself went Rust-free (v7, Nov 2025). Ruled out.
- rbatis: MyBatis-style compile-time dynamic SQL, broad drivers (incl. SQLite/Postgres), Axum claimed, but 2.5k stars, ~21k recent downloads, docs largely Chinese, not a Drizzle-like Rust-idiomatic builder. Niche, not recommended.
- Squelette / `orm` crate: no maintained crates.io release verified (`orm` last updated 2017). Ruled out.
- Local project: `api/Cargo.toml` has axum 0.8, tokio full, rust-version 1.85, edition 2024, unsafe_code forbid. SeaORM 2.0.4 and sqlx 0.9.1 need Rust 1.94; Diesel 2.4.1 needs 1.88 — `rust-version` must be bumped regardless (local toolchain is 1.99.1).
