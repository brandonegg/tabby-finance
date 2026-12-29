//! Auth business logic: password policy and hashing, email normalization,
//! and user lookups. Handlers call into this module; it never touches
//! axum request/response types (per `docs/conventions.md`).

use argon2::password_hash::PasswordHasher;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, QueryOrder,
};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::entity::{api_token, user};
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

/// Prefix identifying a Tabby personal access token. Prefixes are an
/// industry-wide convention (Stripe `sk_`/`rk_`, GitHub `ghp_`/`github_pat_`):
/// they identify the credential type, help secret scanners, and make
/// leaked tokens recognizable in listings and logs.
pub const TOKEN_PREFIX: &str = "tbl_";

/// Bytes of entropy behind a generated token: 256 bits, above the
/// OWASP ≥128-bit (prefer ≥160) guidance for generated credentials.
const TOKEN_ENTROPY_BYTES: usize = 32;

/// SHA-256 (hex) of arbitrary bytes — the storage form for high-entropy
/// secrets (session IDs, PATs). OWASP: "a fast hash is sufficient for
/// these random verifiers; password hashing algorithms are unnecessary."
pub(crate) fn sha256_hex(input: &[u8]) -> String {
    use std::fmt::Write as _;

    let digest = Sha256::digest(input);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        // Writing to a `String` via `fmt::Write` cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// base64url (RFC 4648 §5) encoding without padding — the token payload
/// encoding. Hand-rolled to avoid a dependency; covered by unit tests.
pub(crate) fn base64url_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    let mut out = String::with_capacity((bytes.len() + 2).div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(triple & 0x3F) as usize] as char);
        }
    }
    out
}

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

/// Maximum personal-access-token name length (a label, not a secret).
pub const MAX_TOKEN_NAME_LENGTH: usize = 100;

/// Validate and normalize a token name: trimmed, non-empty, bounded.
///
/// # Errors
///
/// Returns [`ApiError::BadRequest`] outside the bounds.
pub fn validate_token_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_TOKEN_NAME_LENGTH {
        return Err(ApiError::BadRequest(format!(
            "Token name must be between 1 and {MAX_TOKEN_NAME_LENGTH} characters"
        )));
    }
    Ok(name.to_owned())
}

/// Generate a new personal access token: [`TOKEN_PREFIX`] + 256 bits of
/// CSPRNG entropy, base64url-encoded (no padding).
///
/// The raw value exists only here: callers must show it once and store
/// only [`hash_token`]. (One-time reveal is the Stripe/Twilio/GitHub
/// model; hash-only storage makes re-display impossible by design.)
#[must_use]
pub fn generate_token() -> String {
    use rand::Rng;

    let mut entropy = [0u8; TOKEN_ENTROPY_BYTES];
    rand::rng().fill_bytes(&mut entropy);
    format!("{TOKEN_PREFIX}{}", base64url_encode(&entropy))
}

/// The storage form of a PAT: SHA-256 (hex) of the full presented token
/// (prefix included). Lookup happens by this digest; the raw value is
/// never stored.
#[must_use]
pub fn hash_token(token: &str) -> String {
    sha256_hex(token.as_bytes())
}

/// Non-secret display hint for listings: prefix + last 4 characters
/// (the last-4 convention key-management UIs use).
fn display_hint(token: &str) -> String {
    let last4 = &token[token.len().saturating_sub(4)..];
    format!("{TOKEN_PREFIX}…{last4}")
}

/// Create a personal access token for a user.
///
/// Returns the raw token — show it once; it is never recoverable
/// afterwards — and the stored record.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
pub async fn create_token(
    db: &DatabaseConnection,
    user_id: i64,
    name: &str,
) -> Result<(String, api_token::Model), ApiError> {
    let token = generate_token();
    let now = OffsetDateTime::now_utc();
    let record = api_token::ActiveModel {
        user_id: ActiveValue::Set(user_id),
        token_hash: ActiveValue::Set(hash_token(&token)),
        display_hint: ActiveValue::Set(display_hint(&token)),
        name: ActiveValue::Set(name.to_owned()),
        created_at: ActiveValue::Set(now),
        updated_at: ActiveValue::Set(now),
        ..Default::default()
    };
    let record = record.insert(db).await.map_err(internal)?;
    Ok((token, record))
}

/// List a user's tokens, newest first. Never exposes hashes.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
pub async fn list_tokens(
    db: &DatabaseConnection,
    user_id: i64,
) -> Result<Vec<api_token::Model>, ApiError> {
    api_token::Entity::find()
        .filter(api_token::Column::UserId.eq(user_id))
        .order_by_desc(api_token::Column::Id)
        .all(db)
        .await
        .map_err(internal)
}

/// Revoke a token: sets `revoked_at` and keeps the row for audit (owner
/// decision 2026-12-28). Returns whether a row owned by the user was
/// updated; `false` means "not yours (or gone)" — callers map that to
/// 404 so token existence is not leaked across users.
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
pub async fn revoke_token(
    db: &DatabaseConnection,
    user_id: i64,
    token_id: i64,
) -> Result<bool, ApiError> {
    let now = OffsetDateTime::now_utc();
    let result = api_token::Entity::update_many()
        .col_expr(api_token::Column::RevokedAt, Expr::value(now))
        .col_expr(api_token::Column::UpdatedAt, Expr::value(now))
        .filter(api_token::Column::Id.eq(token_id))
        .filter(api_token::Column::UserId.eq(user_id))
        .exec(db)
        .await
        .map_err(internal)?;
    Ok(result.rows_affected > 0)
}

/// Resolve a presented bearer token to its user.
///
/// Returns `None` for a missing prefix, unknown, revoked, or expired
/// token — callers map that to the same generic 401 as every other
/// authentication failure. On success, fires a best-effort `last_used_at`
/// update off the request path (owner decision: track last use).
///
/// # Errors
///
/// Returns [`ApiError::Internal`] on a database error.
pub async fn authenticate_bearer_token(
    db: &DatabaseConnection,
    token: &str,
) -> Result<Option<user::Model>, ApiError> {
    if !token.starts_with(TOKEN_PREFIX) {
        return Ok(None);
    }

    let token_hash = hash_token(token);
    let record = api_token::Entity::find()
        .filter(api_token::Column::TokenHash.eq(token_hash))
        .one(db)
        .await
        .map_err(internal)?;

    let Some(record) = record else {
        return Ok(None);
    };
    if record.revoked_at.is_some() {
        return Ok(None);
    }
    if let Some(expires_at) = record.expires_at {
        if expires_at <= OffsetDateTime::now_utc() {
            return Ok(None);
        }
    }

    // Best-effort usage tracking, off the request path. A failed update
    // is logged, never surfaced: authentication already succeeded.
    let usage_db = db.clone();
    let token_id = record.id;
    let now = OffsetDateTime::now_utc();
    tokio::spawn(async move {
        if let Err(error) = api_token::Entity::update_many()
            .col_expr(api_token::Column::LastUsedAt, Expr::value(now))
            .filter(api_token::Column::Id.eq(token_id))
            .exec(&usage_db)
            .await
        {
            tracing::warn!(error = %error, "failed to update token last_used_at");
        }
    });

    find_user_by_id(db, record.user_id).await
}

#[cfg(test)]
mod tests {
    use super::{TOKEN_ENTROPY_BYTES, base64url_encode, generate_token, hash_token};

    /// RFC 4648 base64url vectors (padding stripped), plus the token
    /// encoding's own boundaries.
    #[test]
    fn base64url_matches_rfc4648_vectors() {
        assert_eq!(base64url_encode(b""), "");
        assert_eq!(base64url_encode(&[0x00]), "AA");
        assert_eq!(base64url_encode(&[0xFF]), "_w");
        assert_eq!(base64url_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64url_encode(&[0xFB, 0xFF]), "-_8");
    }

    #[test]
    fn generated_tokens_are_prefixed_unique_and_full_entropy() {
        let token = generate_token();
        assert!(token.starts_with("tbl_"), "prefix: {token}");
        let payload = &token[4..];
        // 256 bits of entropy, base64url without padding: 43 chars.
        assert_eq!(payload.len(), (TOKEN_ENTROPY_BYTES * 8).div_ceil(6));
        assert_ne!(token, generate_token(), "tokens must not repeat");
    }

    #[test]
    fn token_hash_is_stable_hex() {
        let hash = hash_token("tbl_abc");
        assert_eq!(hash.len(), 64, "SHA-256 hex length");
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(hash, hash_token("tbl_abc"));
        assert_ne!(hash, hash_token("tbl_abd"));
    }
}
