//! Thin auth handlers: extract input, delegate to the service, map the
//! result (per `docs/conventions.md`).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use tower_sessions::Session;

use crate::errors::ApiError;
use crate::features::auth::{
    dto::{
        CreateTokenRequest, CreatedTokenResponse, LoginRequest, RegisterRequest, TokenResponse,
        UserResponse,
    },
    extractor::AuthenticatedUser,
    service,
};
use crate::state::AppState;

/// Create an account (open signup). Returns the new user; login is a
/// separate step so signup never inherits a pre-login session id.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid email or password
/// policy violation, or [`ApiError::Conflict`] when the email is already
/// registered.
#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tags = ["auth"],
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "Account created", body = UserResponse),
        (status = 400, description = "Invalid email or password"),
        (status = 409, description = "Email already registered"),
    )
)]
pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<UserResponse>), ApiError> {
    let email = service::normalize_email(&payload.email)?;
    service::validate_password(&payload.password)?;

    let user = service::create_user(&state.db, &email, &payload.password).await?;

    Ok((
        StatusCode::CREATED,
        Json(UserResponse {
            id: user.id,
            email: user.email,
        }),
    ))
}

/// Email/password login for the web form factors (SSR/SPA). Issues a
/// server-side session cookie; the session id is cycled on success
/// (fixation defense).
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid email shape, or
/// [`ApiError::Unauthorized`] with one generic message for unknown email
/// and wrong password alike (no user enumeration).
#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tags = ["auth"],
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Logged in; session cookie set", body = UserResponse),
        (status = 400, description = "Invalid email shape"),
        (status = 401, description = "Invalid credentials"),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    session: Session,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<UserResponse>, ApiError> {
    let email = service::normalize_email(&payload.email)?;

    // One generic failure for unknown email and wrong password (no user
    // enumeration). Timing differs (the hash only runs for known
    // accounts); dummy verification to equalize it is a deferred
    // hardening step.
    let Some(user) = service::find_user_by_email(&state.db, &email).await? else {
        return Err(invalid_credentials());
    };

    if !service::verify_password(&user.password_hash, &payload.password).await? {
        return Err(invalid_credentials());
    }

    // Fixation defense: a fresh session id on privilege change.
    session
        .cycle_id()
        .await
        .map_err(|error| internal_session_error(&error))?;
    session
        .insert(service::SESSION_USER_ID_KEY, user.id)
        .await
        .map_err(|error| internal_session_error(&error))?;
    session
        .save()
        .await
        .map_err(|error| internal_session_error(&error))?;

    Ok(Json(UserResponse {
        id: user.id,
        email: user.email,
    }))
}

/// End the web session: the row is deleted server-side and the cookie is
/// removed. Idempotent — safe to call without an active session.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] if the session store cannot be reached.
#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tags = ["auth"],
    responses(
        (status = 204, description = "Logged out"),
    )
)]
pub async fn logout(session: Session) -> Result<StatusCode, ApiError> {
    // flush() clears the data, deletes the row, and empties the session,
    // which makes the middleware emit a proper cookie-removal header.
    session
        .flush()
        .await
        .map_err(|error| internal_session_error(&error))?;
    Ok(StatusCode::NO_CONTENT)
}

/// The authenticated user's own profile — also the reference example of
/// protecting a route with [`AuthenticatedUser`].
///
/// # Errors
///
/// Returns [`ApiError::Unauthorized`] when no valid session is present.
#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tags = ["auth"],
    responses(
        (status = 200, description = "The authenticated user", body = UserResponse),
        (status = 401, description = "Not authenticated"),
    )
)]
pub async fn me(user: AuthenticatedUser) -> Result<Json<UserResponse>, ApiError> {
    Ok(Json(UserResponse {
        id: user.id,
        email: user.email,
    }))
}

/// Create a personal access token for direct API use (curl/scripts) or
/// native mobile. The raw token is returned **once** — only its hash is
/// stored, so it is never recoverable afterwards.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] for an invalid token name, or
/// [`ApiError::Internal`] on a database error.
#[utoipa::path(
    post,
    path = "/api/v1/auth/tokens",
    tags = ["auth"],
    request_body = CreateTokenRequest,
    responses(
        (status = 201, description = "Token created; the raw value is shown once", body = CreatedTokenResponse),
        (status = 400, description = "Invalid token name"),
        (status = 401, description = "Not authenticated"),
    )
)]
pub async fn create_token(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateTokenRequest>,
) -> Result<(StatusCode, Json<CreatedTokenResponse>), ApiError> {
    let name = service::validate_token_name(&payload.name)?;
    let (token, record) = service::create_token(&state.db, user.id, &name).await?;

    Ok((
        StatusCode::CREATED,
        Json(CreatedTokenResponse::from_created(token, &record)),
    ))
}

/// List the authenticated user's personal access tokens (newest first).
/// Never exposes token hashes.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
#[utoipa::path(
    get,
    path = "/api/v1/auth/tokens",
    tags = ["auth"],
    responses(
        (status = 200, description = "The user's tokens", body = Vec<TokenResponse>),
        (status = 401, description = "Not authenticated"),
    )
)]
pub async fn list_tokens(
    user: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<TokenResponse>>, ApiError> {
    let records = service::list_tokens(&state.db, user.id).await?;
    Ok(Json(records.iter().map(TokenResponse::from).collect()))
}

/// Revoke a personal access token. The row is kept (with `revoked_at`)
/// for audit; revoking a token that is not yours (or does not exist)
/// returns 404 so token existence is not leaked across users.
///
/// # Errors
///
/// Returns [`ApiError::NotFound`] when no token owned by the caller
/// matches, or [`ApiError::Internal`] on a database error.
#[utoipa::path(
    delete,
    path = "/api/v1/auth/tokens/{id}",
    tags = ["auth"],
    params(("id" = i64, Path, description = "Token id")),
    responses(
        (status = 204, description = "Token revoked"),
        (status = 401, description = "Not authenticated"),
        (status = 404, description = "No such token for this user"),
    )
)]
pub async fn revoke_token(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(token_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let revoked = service::revoke_token(&state.db, user.id, token_id).await?;
    if !revoked {
        return Err(ApiError::NotFound("Token not found".to_owned()));
    }
    Ok(StatusCode::NO_CONTENT)
}

fn invalid_credentials() -> ApiError {
    ApiError::Unauthorized("Invalid email or password".to_owned())
}

fn internal_session_error(error: &tower_sessions::session::Error) -> ApiError {
    ApiError::Internal(error.to_string())
}
