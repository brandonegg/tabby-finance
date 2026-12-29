use axum::Router;
use axum::routing::{delete, get, post};

use crate::features::auth::handlers;
use crate::state::AppState;

/// Auth routes are action-oriented rather than a plural-noun resource,
/// so they live under `/api/v1/auth` (noted in `docs/conventions.md`).
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/register", post(handlers::register))
        .route("/api/v1/auth/login", post(handlers::login))
        .route("/api/v1/auth/logout", post(handlers::logout))
        .route("/api/v1/auth/me", get(handlers::me))
        .route(
            "/api/v1/auth/tokens",
            get(handlers::list_tokens).post(handlers::create_token),
        )
        .route("/api/v1/auth/tokens/{id}", delete(handlers::revoke_token))
}
