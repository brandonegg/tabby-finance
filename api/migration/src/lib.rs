//! Database migrations for the Tabby Finance API.
//!
//! Migrations are written with `sea-orm-migration`'s schema helpers so the
//! same source targets SQLite and PostgreSQL. The server runs them at
//! startup; the CLI binary in this crate applies them out-of-band too.

mod m20261228_000001_create_auth_tables;

pub use sea_orm_migration::prelude::*;

/// The migration set for the whole API.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(
            crate::m20261228_000001_create_auth_tables::Migration,
        )]
    }
}
