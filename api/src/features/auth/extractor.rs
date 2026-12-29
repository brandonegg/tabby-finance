//! The single point where an authenticated identity enters handlers.
//!
//! v1 resolves web session cookies; the bearer/PAT path (next PR in the
//! stack) resolves through this same type, so handlers never see which
//! transport authenticated them.

use axum::extract::FromRequestParts;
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
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(_status, message)| ApiError::Internal(message.to_owned()))?;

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
            Some(user) => Ok(Self {
                id: user.id,
                email: user.email,
            }),
            None => Err(unauthenticated()),
        }
    }
}

fn unauthenticated() -> ApiError {
    ApiError::Unauthorized("Authentication required".to_owned())
}
