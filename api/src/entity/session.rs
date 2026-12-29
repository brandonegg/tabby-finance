//! The `session` entity: server-side web sessions backing the
//! `tower-sessions` store (SSR/SPA form factor).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "session")]
pub struct Model {
    /// SHA-256 (hex) of the tower-sessions session ID. The raw ID never
    /// reaches the database, so a leaked table cannot be replayed as
    /// cookies (the pattern Loco's session stores use).
    #[sea_orm(primary_key)]
    pub id_hash: String,
    pub user_id: i64,
    /// JSON of the session data map. v1 stores only `user_id` — sessions
    /// are pointers; the `user` row stays the source of truth.
    pub data: String,
    pub expiry_date: TimeDateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
