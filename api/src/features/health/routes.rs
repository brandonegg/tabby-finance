use axum::Router;
use axum::routing::get;

use crate::features::health::handlers::health;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/health", get(health))
}
