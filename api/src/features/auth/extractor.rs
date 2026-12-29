//! The single point where an authenticated identity enters handlers.
//!
//! Two transports resolve through this one type, so handlers never see
//! which one authenticated them:
//!
//! - **Web (SSR/SPA):** the session cookie (`tower-sessions`).
//! - **Direct API (curl/scripts) and native mobile:** `Authorization:
//!   Bearer tbl_…` personal access tokens. A present bearer header is
//!   authoritative — if it does not resolve, the request is rejected
//!   rather than silently falling back to a session cookie.

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use tower_sessions::Session;

use crate::entity::user;
use crate::errors::ApiError;
use crate::features::auth::service;
use crate::state::AppState;

/// An authenticated user: the identity both credential families resolve to.
#[derive(Clone, Debug)]
pub struct AuthenticatedUser {
    pub id: i64,
    pub email: String,
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(token) = bearer_token(parts) {
            return match service::authenticate_bearer_token(&state.db, &token).await? {
                Some(user) => Ok(Self::from_user(&user)),
                None => Err(unauthenticated()),
            };
        }

        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(_status, message)| ApiError::Internal(message.to_string()))?;

        let Some(user_id) = session
            .get::<i64>(service::SESSION_USER_ID_KEY)
            .await
            .map_err(|error| ApiError::Internal(error.to_string()))?
        else {
            return Err(unauthenticated());
        };

        // Re-fetch the user on every request: the session is only a
        // pointer, so a deleted account's sessions stop working at once.
        let found: Option<user::Model> = service::find_user_by_id(&state.db, user_id).await?;

        match found {
            Some(user) => Ok(Self::from_user(&user)),
            None => Err(unauthenticated()),
        }
    }
}

impl AuthenticatedUser {
    fn from_user(user: &user::Model) -> Self {
        Self {
            id: user.id,
            email: user.email.clone(),
        }
    }
}

/// Extract the token from an `Authorization: Bearer <token>` header.
/// Headers without a bearer scheme yield `None` — the session path then
/// applies, and unauthenticated requests still 401.
fn bearer_token(parts: &Parts) -> Option<String> {
    let header = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    (!token.is_empty()).then(|| token.to_owned())
}

fn unauthenticated() -> ApiError {
    ApiError::Unauthorized("Authentication required".to_owned())
}
