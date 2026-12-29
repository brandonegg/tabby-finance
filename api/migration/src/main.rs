//! CLI entry point for applying migrations out-of-band.
//!
//! Reads `DATABASE_URL` (or `--database-url`) and applies pending
//! migrations:
//!
//! ```sh
//! DATABASE_URL=sqlite://tabby.db cargo run -p tabby-api-migration
//! ```

#[tokio::main]
async fn main() {
    sea_orm_migration::cli::run_cli(tabby_api_migration::Migrator).await;
}
