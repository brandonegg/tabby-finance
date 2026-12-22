use axum::Json;
use axum::extract::State;

use crate::errors::ApiError;
use crate::features::root::dto::HelloResponse;
use crate::state::AppState;

/// Return the root greeting.
///
/// # Errors
///
/// Returns an [`ApiError`] if the greeting cannot be produced.
#[utoipa::path(
    get,
    path = "/",
    tags = ["root"],
    responses((status = 200, description = "Hello world", body = HelloResponse))
)]
pub async fn hello(State(_state): State<AppState>) -> Result<Json<HelloResponse>, ApiError> {
    Ok(Json(HelloResponse {
        message: "Hello, World!",
    }))
}
