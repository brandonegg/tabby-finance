use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::entity::api_token;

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
            created_at: record.created_at.to_string(),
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
            created_at: record.created_at.to_string(),
            last_used_at: record.last_used_at.map(|value| value.to_string()),
            expires_at: record.expires_at.map(|value| value.to_string()),
            revoked_at: record.revoked_at.map(|value| value.to_string()),
        }
    }
}
