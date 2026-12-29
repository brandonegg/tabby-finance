use sea_orm::DatabaseConnection;

use crate::config::Config;

/// The single struct holding every dependency shared by handlers.
///
/// Build it once in `main` and inject it with `Router::with_state`.
/// New shared dependencies (HTTP clients, ...) are added here as typed
/// fields — never as globals or statics.
#[derive(Clone, Debug)]
pub struct AppState {
    pub config: Config,
    pub db: DatabaseConnection,
}

impl AppState {
    #[must_use]
    pub fn new(config: Config, db: DatabaseConnection) -> Self {
        Self { config, db }
    }
}
