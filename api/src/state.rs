use sea_orm::DatabaseConnection;

use crate::config::Config;
use crate::features::auth::session_store::SeaOrmSessionStore;

/// The single struct holding every dependency shared by handlers.
///
/// Build it once in `main` and inject it with `Router::with_state`.
/// New shared dependencies (HTTP clients, ...) are added here as typed
/// fields — never as globals or statics.
#[derive(Clone, Debug)]
pub struct AppState {
    pub config: Config,
    pub db: DatabaseConnection,
    pub session_store: SeaOrmSessionStore,
}

impl AppState {
    #[must_use]
    pub fn new(config: Config, db: DatabaseConnection) -> Self {
        let session_store = SeaOrmSessionStore::new(db.clone());
        Self {
            config,
            db,
            session_store,
        }
    }
}
