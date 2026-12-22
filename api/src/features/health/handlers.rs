use axum::Json;
use axum::extract::State;

use crate::errors::ApiError;
use crate::features::health::dto::HealthResponse;
use crate::state::AppState;

/// Report that the service is healthy.
///
/// # Errors
///
/// Returns an [`ApiError`] if the health status cannot be produced.
#[utoipa::path(
    get,
    path = "/health",
    tags = ["health"],
    responses((status = 200, description = "Service health", body = HealthResponse))
)]
pub async fn health(State(_state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    Ok(Json(HealthResponse { status: "ok" }))
}
