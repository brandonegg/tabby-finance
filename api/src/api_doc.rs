use utoipa::OpenApi;

use crate::features::auth::dto::{LoginRequest, RegisterRequest, UserResponse};
use crate::features::auth::handlers::{__path_login, __path_logout, __path_me, __path_register};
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
    paths(hello, health, register, login, logout, me),
    components(schemas(HelloResponse, HealthResponse, RegisterRequest, LoginRequest, UserResponse)),
    tags(
        (name = "root", description = "Root endpoint"),
        (name = "health", description = "Health checks"),
        (name = "auth", description = "Registration, login, and the authenticated user"),
    )
)]
pub struct ApiDoc;
