use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;

use crate::entity::api_token;

/// Render a timestamp for an API response: RFC 3339 (UTC). The `time`
/// crate's `Display` format is not RFC 3339 (space separator), so format
/// explicitly; the well-known description cannot fail on a valid value,
/// with `Display` as a belt-and-braces fallback.
fn format_timestamp(value: time::OffsetDateTime) -> String {
    value.format(&Rfc3339).unwrap_or_else(|_| value.to_string())
}

/// Open-signup registration payload. The email is normalized (trimmed,
/// lowercased) server-side before storage.
#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
}

/// Login payload.
#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

/// Personal access token creation payload.
#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateTokenRequest {
    /// User-chosen label; one key per purpose (Stripe-style).
    pub name: String,
}

/// The public view of an account. Never carries the password hash.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct UserResponse {
    pub id: i64,
    pub email: String,
}

/// A newly created personal access token. The `token` field is the only
/// time the raw value exists anywhere — it is never recoverable
/// afterwards (only its hash is stored).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CreatedTokenResponse {
    /// The raw token. Shown once; store it now.
    pub token: String,
    pub id: i64,
    pub name: String,
    pub display_hint: String,
    pub created_at: String,
}

impl CreatedTokenResponse {
    /// Build from a stored record plus the raw (one-time) token.
    #[must_use]
    pub fn from_created(token: String, record: &api_token::Model) -> Self {
        Self {
            token,
            id: record.id,
            name: record.name.clone(),
            display_hint: record.display_hint.clone(),
            created_at: format_timestamp(record.created_at),
        }
    }
}

/// A personal access token listing item. Never carries the hash or the
/// raw token.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct TokenResponse {
    pub id: i64,
    pub name: String,
    pub display_hint: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
}

impl From<&api_token::Model> for TokenResponse {
    fn from(record: &api_token::Model) -> Self {
        Self {
            id: record.id,
            name: record.name.clone(),
            display_hint: record.display_hint.clone(),
            created_at: format_timestamp(record.created_at),
            last_used_at: record.last_used_at.map(format_timestamp),
            expires_at: record.expires_at.map(format_timestamp),
            revoked_at: record.revoked_at.map(format_timestamp),
        }
    }
}
