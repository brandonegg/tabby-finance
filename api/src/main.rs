use tabby_api::config::Config;
use tabby_api::{AppState, build_router};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let config = Config::from_env().map_err(|error| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, error.to_string())
    })?;

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(&config.rust_log))
        .init();

    let state = AppState::new(config.clone());
    let listener = tokio::net::TcpListener::bind((config.host, config.port)).await?;
    tracing::info!(address = %listener.local_addr()?, "listening");

    axum::serve(listener, build_router(state)).await
}
