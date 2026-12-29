use tabby_api::config::Config;
use tabby_api::{AppState, build_router, spawn_session_cleanup};
use tabby_api_migration::MigratorTrait;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let config = Config::from_env().map_err(|error| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, error.to_string())
    })?;

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(&config.rust_log))
        .init();

    let db = sea_orm::Database::connect(&config.database_url)
        .await
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    tabby_api_migration::Migrator::up(&db, None)
        .await
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    tracing::info!(database = %config.database_url, "database ready");

    let state = AppState::new(config.clone(), db);
    let _cleanup = spawn_session_cleanup(state.clone());

    let listener =
        tokio::net::TcpListener::bind((state.config.host.as_str(), state.config.port)).await?;
    tracing::info!(address = %listener.local_addr()?, "listening");

    axum::serve(listener, build_router(state)).await
}
