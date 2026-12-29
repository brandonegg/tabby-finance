//! Auth business logic: password policy and hashing, email normalization,
//! and user lookups. Handlers call into this module; it never touches
//! axum request/response types (per `docs/conventions.md`).

use argon2::password_hash::PasswordHasher;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter,
};
use time::OffsetDateTime;

use crate::entity::user;
use crate::errors::ApiError;

/// Minimum password length. Owner decision (2026-12-28): 12, a middle
/// ground between the NIST SP 800-63B minimum (8) and the OWASP guidance
/// for password-only accounts (15). Raise to 15 when MFA lands.
pub const MIN_PASSWORD_LENGTH: usize = 12;

/// Maximum password length. `Argon2` handles long inputs fine; the cap is
/// a guard against hashing-path abuse, not a security property.
pub const MAX_PASSWORD_LENGTH: usize = 1024;

/// Maximum email length (practical RFC limit; prevents unbounded input).
pub const MAX_EMAIL_LENGTH: usize = 254;

/// Key under which the authenticated user id lives in the session.
pub const SESSION_USER_ID_KEY: &str = "user_id";

/// Normalize an email for storage and comparison: trim + lowercase, with
/// a light shape check. Full address validation (RFC 5321/5322) is
/// deliberately not attempted; deliverability is proven by verification
/// emails when those land.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] when the address is empty, too long,
/// or lacks the minimal `local@domain.tld` shape.
pub fn normalize_email(email: &str) -> Result<String, ApiError> {
    let email = email.trim().to_lowercase();
    let invalid = || ApiError::BadRequest("Invalid email address".to_owned());

    if email.is_empty() || email.len() > MAX_EMAIL_LENGTH {
        return Err(invalid());
    }
    let mut parts = email.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(invalid());
    };
    if local.is_empty() || !domain.contains('.') {
        return Err(invalid());
    }
    Ok(email)
}

/// Enforce the password policy (length bounds; OWASP-style: no
/// composition rules, blocklist screening deferred with rate limiting).
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] outside the length bounds.
pub fn validate_password(password: &str) -> Result<(), ApiError> {
    let length = password.chars().count();
    if !(MIN_PASSWORD_LENGTH..=MAX_PASSWORD_LENGTH).contains(&length) {
        return Err(ApiError::BadRequest(format!(
            "Password must be between {MIN_PASSWORD_LENGTH} and {MAX_PASSWORD_LENGTH} characters"
        )));
    }
    Ok(())
}

/// Hash a password with Argon2id.
///
/// `Argon2::default()` is Argon2id v19 with the OWASP minimum parameters
/// (m=19456 KiB, t=2, p=1) — verified against the argon2 0.6.0 source.
/// The PHC output embeds algorithm and parameters, so work factors can be
/// upgraded later by re-hashing on next login. Argon2 is CPU-bound, so
/// hashing runs off the async worker pool.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] if hashing fails or the blocking task
/// panics.
pub async fn hash_password(password: &str) -> Result<String, ApiError> {
    let password = password.to_owned();
    tokio::task::spawn_blocking(move || {
        let hash = argon2::Argon2::default()
            .hash_password(password.as_bytes())
            .map_err(|error| ApiError::Internal(error.to_string()))?;
        Ok::<String, ApiError>(hash.to_string())
    })
    .await
    .map_err(|error| ApiError::Internal(error.to_string()))?
}

/// Verify a password against a stored PHC hash.
///
/// The stored hash carries its own parameters, so upgraded work factors
/// take effect on next login. Any parse or verification failure is a
/// failed authentication (`false`), never an error — callers map that to
/// the same generic 401 used for unknown accounts.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] only if the blocking task panics; a
/// wrong password is `Ok(false)`, not an error.
pub async fn verify_password(hash: &str, password: &str) -> Result<bool, ApiError> {
    let hash = hash.to_owned();
    let password = password.to_owned();
    tokio::task::spawn_blocking(move || {
        use argon2::password_hash::{PasswordVerifier, phc::PasswordHash};
        let Ok(parsed) = PasswordHash::new(&hash) else {
            return false;
        };
        argon2::Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
    .await
    .map_err(|error| ApiError::Internal(error.to_string()))
}

/// Look up a user by normalized email.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
pub async fn find_user_by_email(
    db: &DatabaseConnection,
    email: &str,
) -> Result<Option<user::Model>, ApiError> {
    user::Entity::find()
        .filter(user::Column::Email.eq(email))
        .one(db)
        .await
        .map_err(internal)
}

/// Look up a user by id.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
pub async fn find_user_by_id(
    db: &DatabaseConnection,
    id: i64,
) -> Result<Option<user::Model>, ApiError> {
    user::Entity::find_by_id(id).one(db).await.map_err(internal)
}

/// Create an account: hash the password, then insert. A duplicate email
/// (unique constraint) maps to 409; anything else is an internal error.
///
/// # Errors
///
/// Returns [`ApiError::Conflict`] for a duplicate email, or
/// [`ApiError::Internal`], including when password hashing fails.
pub async fn create_user(
    db: &DatabaseConnection,
    email: &str,
    password: &str,
) -> Result<user::Model, ApiError> {
    let password_hash = hash_password(password).await?;
    let now = OffsetDateTime::now_utc();
    let model = user::ActiveModel {
        email: ActiveValue::Set(email.to_owned()),
        password_hash: ActiveValue::Set(password_hash),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        ..Default::default()
    };

    match model.insert(db).await {
        Ok(model) => Ok(model),
        Err(error) if is_unique_violation(&error) => Err(ApiError::Conflict(
            "An account with this email already exists".to_owned(),
        )),
        Err(error) => Err(internal(error)),
    }
}

/// Portable unique-constraint detection: SQLite reports "UNIQUE constraint
/// failed", PostgreSQL "duplicate key value violates unique constraint".
fn is_unique_violation(error: &DbErr) -> bool {
    let message = error.to_string().to_lowercase();
    message.contains("unique") || message.contains("duplicate key")
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> ApiError {
    ApiError::Internal(error.to_string())
}
