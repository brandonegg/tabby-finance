use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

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

/// The public view of an account. Never carries the password hash.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct UserResponse {
    pub id: i64,
    pub email: String,
}
