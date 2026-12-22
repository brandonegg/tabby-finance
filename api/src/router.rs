use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_scalar::{Scalar, Servable};

use crate::api_doc::ApiDoc;
use crate::features::{health, root};
use crate::state::AppState;

/// Build the application's router.
///
/// This is the only place middleware layers are added. Layer order is fixed:
/// `TraceLayer` is outermost, then `CorsLayer`. Features are merged as
/// `Router<AppState>`s and state is injected once, at the root.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .merge(root::routes())
        .merge(health::routes())
        .merge(Scalar::with_url("/scalar", ApiDoc::openapi()))
        .with_state(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}
