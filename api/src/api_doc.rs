use utoipa::OpenApi;

use crate::features::health::dto::HealthResponse;
use crate::features::health::handlers::__path_health;
use crate::features::root::dto::HelloResponse;
use crate::features::root::handlers::__path_hello;

/// The `OpenAPI` document for the API.
///
/// Every handler must be registered here (and annotated with
/// `#[utoipa::path]`). Scalar serves this document at `/scalar`.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Tabby Finance API",
        version = "0.1.0",
        description = "API for the Tabby Finance monorepo."
    ),
    paths(hello, health),
    components(schemas(HelloResponse, HealthResponse)),
    tags(
        (name = "root", description = "Root endpoint"),
        (name = "health", description = "Health checks"),
    )
)]
pub struct ApiDoc;
