//! The `api_token` entity: personal access tokens used by direct API
//! users (curl/scripts) and native mobile clients.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "api_token")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub user_id: i64,
    /// SHA-256 (hex) of the full presented token. The raw value is never
    /// stored; a fast hash is sufficient for high-entropy random secrets.
    pub token_hash: String,
    /// Non-secret display hint shown in listings, e.g. `tbl_…abcd`.
    pub display_hint: String,
    /// User-chosen label (one key per purpose, Stripe-style).
    pub name: String,
    /// `None` = does not expire (v1 default; owner decision 2026-12-28).
    pub expires_at: Option<TimeDateTimeWithTimeZone>,
    pub last_used_at: Option<TimeDateTimeWithTimeZone>,
    /// Set on revocation. The row is kept for audit rather than deleted
    /// (owner decision 2026-12-28).
    pub revoked_at: Option<TimeDateTimeWithTimeZone>,
    pub created_at: TimeDateTimeWithTimeZone,
    pub updated_at: TimeDateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
