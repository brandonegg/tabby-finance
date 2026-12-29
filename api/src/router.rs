use axum::Router;
use time::Duration;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tower_sessions::cookie::SameSite;
use tower_sessions::{Expiry, SessionManagerLayer};
use utoipa::OpenApi;
use utoipa_scalar::{Scalar, Servable};

use crate::api_doc::ApiDoc;
use crate::features::{auth, health, root};
use crate::state::AppState;

/// Name of the session cookie. The `__Host-` prefix requires `Secure`,
/// no `Domain`, and `Path=/` — all satisfied by the configuration below.
/// Browsers treat `http://localhost`/`127.0.0.1` as trustworthy, so the
/// `Secure` attribute works in local development too.
const SESSION_COOKIE_NAME: &str = "__Host-tabby_session";

/// Idle window for web sessions. GitHub's browser sessions use two weeks;
/// combined with `with_always_save(true)` this slides on every request.
const SESSION_IDLE_TTL: Duration = Duration::weeks(2);

/// How often the expired-session cleanup task runs.
const SESSION_CLEANUP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);

/// Build the application's router.
///
/// This is the only place middleware layers are added. Layer order is fixed:
/// `TraceLayer` is outermost, then `CorsLayer`, then the session layer
/// (innermost — sessions load lazily, only where a handler asks for them).
/// Features are merged as `Router<AppState>`s and state is injected once,
/// at the root.
pub fn build_router(state: AppState) -> Router {
    let session_layer = SessionManagerLayer::new(state.session_store.clone())
        .with_name(SESSION_COOKIE_NAME)
        .with_secure(true)
        .with_http_only(true)
        .with_same_site(SameSite::Strict)
        .with_expiry(Expiry::OnInactivity(SESSION_IDLE_TTL))
        .with_always_save(true);

    Router::new()
        .merge(root::routes())
        .merge(health::routes())
        .merge(auth::routes())
        .merge(Scalar::with_url("/scalar", ApiDoc::openapi()))
        .with_state(state)
        .layer(session_layer)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

/// Spawn the expired-session cleanup loop. Returns the join handle so
/// `main` can abort it on shutdown.
#[must_use]
pub fn spawn_session_cleanup(state: AppState) -> tokio::task::JoinHandle<()> {
    use tower_sessions::session_store::ExpiredDeletion;

    let session_store = state.session_store;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(SESSION_CLEANUP_INTERVAL);
        loop {
            interval.tick().await;
            if let Err(error) = session_store.delete_expired().await {
                tracing::warn!(error = %error, "session cleanup failed");
            }
        }
    })
}
