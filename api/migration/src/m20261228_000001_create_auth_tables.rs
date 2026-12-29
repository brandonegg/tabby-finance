//! Creates the auth schema: `user`, `api_token`, `session`.
//!
//! Written with `sea-orm-migration`'s schema helpers so the same migration
//! targets SQLite and PostgreSQL. Integer primary keys and `TIMESTAMP WITH
//! TIME ZONE` timestamps keep the two backends interchangeable; the
//! application sets timestamps explicitly (no server-side defaults), so
//! behaviour is identical on both.
//!
//! Foreign keys are declared inline on `CREATE TABLE` — sea-query's SQLite
//! backend only supports FK constraints in creation mode, and inline
//! declarations are the portable form (SQLite and PostgreSQL both accept
//! them).

use sea_orm_migration::{
    prelude::{
        ColumnDef, DbErr, DeriveMigrationName, ForeignKey, ForeignKeyAction, Index, MigrationTrait,
        SchemaManager, Table, async_trait,
    },
    schema::{
        integer, pk_auto, string, string_uniq, timestamp_with_time_zone,
        timestamp_with_time_zone_null,
    },
};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table("user")
                    .if_not_exists()
                    .col(pk_auto("id"))
                    .col(string_uniq("email"))
                    .col(string("password_hash"))
                    .col(timestamp_with_time_zone("created_at"))
                    .col(timestamp_with_time_zone("updated_at"))
                    .to_owned(),
            )
            .await?;

        let mut api_token_user_fkey = ForeignKey::create();
        api_token_user_fkey
            .name("api_token_user_id_fkey")
            .from("api_token", "user_id")
            .to("user", "id")
            .on_delete(ForeignKeyAction::Cascade);

        manager
            .create_table(
                Table::create()
                    .table("api_token")
                    .if_not_exists()
                    .col(pk_auto("id"))
                    .col(integer("user_id"))
                    .col(string_uniq("token_hash"))
                    .col(string("display_hint"))
                    .col(string("name"))
                    .col(timestamp_with_time_zone_null("expires_at"))
                    .col(timestamp_with_time_zone_null("last_used_at"))
                    .col(timestamp_with_time_zone_null("revoked_at"))
                    .col(timestamp_with_time_zone("created_at"))
                    .col(timestamp_with_time_zone("updated_at"))
                    .foreign_key(&mut api_token_user_fkey)
                    .to_owned(),
            )
            .await?;

        let mut session_user_fkey = ForeignKey::create();
        session_user_fkey
            .name("session_user_id_fkey")
            .from("session", "user_id")
            .to("user", "id")
            .on_delete(ForeignKeyAction::Cascade);

        manager
            .create_table(
                Table::create()
                    .table("session")
                    .if_not_exists()
                    .col(
                        ColumnDef::new("id_hash")
                            .string()
                            .not_null()
                            .primary_key()
                            .take(),
                    )
                    .col(integer("user_id"))
                    .col(string("data"))
                    .col(timestamp_with_time_zone("expiry_date"))
                    .foreign_key(&mut session_user_fkey)
                    .to_owned(),
            )
            .await?;

        // The expired-session cleanup task scans by expiry_date.
        manager
            .create_index(
                Index::create()
                    .name("idx_session_expiry_date")
                    .table("session")
                    .col("expiry_date")
                    .take(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Children first so foreign keys resolve without dropping constraints.
        for table in ["session", "api_token", "user"] {
            manager
                .drop_table(Table::drop().table(table).to_owned())
                .await?;
        }
        Ok(())
    }
}
