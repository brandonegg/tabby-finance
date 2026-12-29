//! Auth flow tests against `build_router` (tower `oneshot`), per
//! `docs/conventions.md`: assert status, body, and content type.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use sea_orm::{ActiveModelTrait, Database, EntityTrait};
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::session_store::{ExpiredDeletion, SessionStore};

use tabby_api::config::Config;
use tabby_api::entity::{session as session_entity, user};
use tabby_api::{AppState, build_router};
use tabby_api_migration::{Migrator, MigratorTrait};

/// In-memory SQLite with a single pooled connection (see
/// `migrations_tests.rs` for why).
async fn migrated_db() -> sea_orm::DatabaseConnection {
    let mut options = sea_orm::ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let db = Database::connect(options).await.expect("connect");
    Migrator::up(&db, None).await.expect("migrate");
    db
}

/// Surface tracing output (the session middleware logs save failures).
fn init_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .try_init();
}

fn app(db: sea_orm::DatabaseConnection) -> axum::Router {
    build_router(AppState::new(Config::default(), db))
}

/// POST a JSON body to a path, returning (status, body value, set-cookie
/// header values).
async fn post_json(
    router: axum::Router,
    path: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value, Vec<String>) {
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");

    let status = response.status();
    let cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_else(|error| {
        panic!("body is JSON (status {status}, cookies {cookies:?}): {error}")
    });
    (status, body, cookies)
}

/// Extract the session cookie value (the part before the first `;`) from
/// a Set-Cookie header value.
fn cookie_value(set_cookie: &str) -> String {
    set_cookie
        .split(';')
        .next()
        .expect("cookie has a name=value part")
        .to_owned()
}

fn credentials(email: &str, password: &str) -> serde_json::Value {
    serde_json::json!({ "email": email, "password": password })
}

#[tokio::test]
async fn register_creates_a_user_and_rejects_duplicates() {
    let router = app(migrated_db().await);

    let (status, body, _) = post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("User@Example.com", "correct-horse-battery"),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(body["id"].as_i64().is_some());
    // Email is normalized (lowercased) before storage.
    assert_eq!(body["email"], serde_json::json!("user@example.com"));

    let (status, body, _) = post_json(
        router,
        "/api/v1/auth/register",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], serde_json::json!("conflict"));
}

#[tokio::test]
async fn register_enforces_the_password_policy() {
    let router = app(migrated_db().await);

    let (status, _, _) = post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("short@example.com", "too-short"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = post_json(
        router,
        "/api/v1/auth/register",
        credentials("not-an-email", "correct-horse-battery"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn login_sets_a_session_cookie_and_me_resolves_it() {
    init_tracing();
    let db = migrated_db().await;
    let router = app(db.clone());

    post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;

    let (status, body, cookies) = post_json(
        router.clone(),
        "/api/v1/auth/login",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["email"], serde_json::json!("user@example.com"));

    let cookie = cookies.first().expect("login sets a session cookie");
    assert!(cookie.starts_with("__Host-tabby_session="), "cookie name");
    assert!(cookie.contains("HttpOnly"), "HttpOnly attribute");
    assert!(cookie.contains("Secure"), "Secure attribute");
    assert!(cookie.contains("SameSite=Strict"), "SameSite attribute");
    assert!(cookie.contains("Path=/"), "Path attribute");

    // The cookie authenticates subsequent requests.
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, cookie_value(cookie))
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
    assert_eq!(body["email"], serde_json::json!("user@example.com"));
}

#[tokio::test]
async fn login_failures_are_generic_and_unauthenticated_is_401() {
    let db = migrated_db().await;
    let router = app(db.clone());

    post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;

    // Wrong password and unknown email produce the same envelope.
    let (status, body, _) = post_json(
        router.clone(),
        "/api/v1/auth/login",
        credentials("user@example.com", "wrong-password-here"),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], serde_json::json!("unauthorized"));
    let wrong_password_message = body["error"]["message"].clone();

    let (status, body, _) = post_json(
        router,
        "/api/v1/auth/login",
        credentials("nobody@example.com", "wrong-password-here"),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["message"], wrong_password_message);

    // No credentials at all.
    let response = app(db)
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_removes_the_session_server_side() {
    let db = migrated_db().await;
    let router = app(db.clone());

    post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;
    let (_, _, cookies) = post_json(
        router.clone(),
        "/api/v1/auth/login",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;
    let cookie = cookie_value(cookies.first().expect("session cookie"));

    // Logout: 204 + a removal cookie.
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/logout")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let removal = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("__Host-tabby_session="))
        .expect("logout removes the cookie");
    assert!(
        removal.contains("Max-Age=0") || removal.contains("Expires="),
        "removal cookie expires: {removal}"
    );

    // The old session no longer authenticates.
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_cycles_the_session_id_fixation_defense() {
    let db = migrated_db().await;
    let router = app(db.clone());

    post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("user@example.com", "correct-horse-battery"),
    )
    .await;

    // Present a pre-existing (fixation) session id with the login request.
    let fixation_cookie = "AAAAAAAAAAAAAAAAAAAAAA"; // 22 chars of base64-ish filler
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, fixation_cookie)
                .body(Body::from(
                    credentials("user@example.com", "correct-horse-battery").to_string(),
                ))
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::OK);

    let new_cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with("__Host-tabby_session="))
        .expect("login sets a cookie")
        .to_owned();
    let new_value = cookie_value(&new_cookie);
    assert_ne!(
        new_value, fixation_cookie,
        "session id must change on login"
    );
}

/// Register + log in, returning the session cookie value.
async fn login_cookie(router: axum::Router, email: &str) -> String {
    post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials(email, "correct-horse-battery"),
    )
    .await;
    let (_, _, cookies) = post_json(
        router,
        "/api/v1/auth/login",
        credentials(email, "correct-horse-battery"),
    )
    .await;
    cookie_value(cookies.first().expect("session cookie"))
}

/// Create a personal access token through the session-authenticated API
/// and return the (id, raw token) pair.
async fn create_token(router: axum::Router, cookie: &str, name: &str) -> (i64, String) {
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(serde_json::json!({ "name": name }).to_string()))
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::CREATED);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let created: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
    (
        created["id"].as_i64().expect("token id"),
        created["token"].as_str().expect("raw token").to_owned(),
    )
}

#[tokio::test]
async fn personal_access_token_authenticates_and_lists() {
    let db = migrated_db().await;
    let router = app(db.clone());
    let cookie = login_cookie(router.clone(), "tokens@example.com").await;

    // The raw token is returned once, with the `tbl_` prefix.
    let (token_id, token) = create_token(router.clone(), &cookie, "curl script").await;
    assert!(token.starts_with("tbl_"), "prefix: {token}");
    assert!(token_id > 0);

    // The raw token authenticates as the same user (bearer path).
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::OK);

    // Listings never expose the hash or the raw token.
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/tokens")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let listing: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
    let listing_text = listing.to_string();
    assert!(listing_text.contains("curl script"), "name listed");
    assert!(listing_text.contains("tbl_"), "display hint listed");
    assert!(
        !listing_text.contains(&tabby_api::features::auth::service::hash_token(&token)),
        "hash never listed"
    );
    assert!(!listing_text.contains(&token), "raw token never listed");
}

#[tokio::test]
async fn revoked_token_stops_working_and_keeps_its_row() {
    let db = migrated_db().await;
    let router = app(db.clone());
    let cookie = login_cookie(router.clone(), "tokens@example.com").await;

    let (token_id, token) = create_token(router.clone(), &cookie, "to be revoked").await;

    // Revoking returns 204...
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/auth/tokens/{token_id}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    // ...and the token stops authenticating.
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // The revoked row is kept, with revoked_at set (owner decision).
    let revoked = tabby_api::entity::api_token::Entity::find_by_id(token_id)
        .one(&db)
        .await
        .expect("query")
        .expect("revoked row kept for audit");
    assert!(revoked.revoked_at.is_some(), "revoked_at set");
}

#[tokio::test]
async fn invalid_and_expired_bearer_tokens_are_rejected() {
    let db = migrated_db().await;
    let router = app(db.clone());

    // Wrong prefix, unknown token: both 401 with the generic envelope.
    for token in [
        "not-a-tabby-token",
        "tbl_unknown00000000000000000000000000000000000000000000000",
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("request succeeds");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    // An expired token (written directly) is rejected too.
    let expired = tabby_api::entity::api_token::ActiveModel {
        user_id: sea_orm::ActiveValue::Set(1), // FK satisfied below by inserting a user first
        token_hash: sea_orm::ActiveValue::Set(tabby_api::features::auth::service::hash_token(
            "tbl_expired",
        )),
        display_hint: sea_orm::ActiveValue::Set("tbl_… expired".to_owned()),
        name: sea_orm::ActiveValue::Set("expired".to_owned()),
        expires_at: sea_orm::ActiveValue::Set(Some(
            time::OffsetDateTime::now_utc() - time::Duration::hours(1),
        )),
        created_at: sea_orm::ActiveValue::Set(time::OffsetDateTime::now_utc()),
        updated_at: sea_orm::ActiveValue::Set(time::OffsetDateTime::now_utc()),
        ..Default::default()
    };
    // Insert a user so the FK holds, then the token.
    let user_row = tabby_api::entity::user::ActiveModel {
        email: sea_orm::ActiveValue::Set("expired-token@example.com".to_owned()),
        password_hash: sea_orm::ActiveValue::Set("x".to_owned()),
        created_at: sea_orm::ActiveValue::Set(time::OffsetDateTime::now_utc()),
        updated_at: sea_orm::ActiveValue::Set(time::OffsetDateTime::now_utc()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .expect("insert user");
    let mut expired = expired;
    expired.user_id = sea_orm::ActiveValue::Set(user_row.id);
    expired.insert(&db).await.expect("insert expired token");

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(
                    header::AUTHORIZATION,
                    "Bearer tbl_expired", // hash matches, but it is expired
                )
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn revoking_another_users_token_is_404() {
    let db = migrated_db().await;
    let router = app(db.clone());

    // Two users.
    for email in ["owner@example.com", "other@example.com"] {
        post_json(
            router.clone(),
            "/api/v1/auth/register",
            credentials(email, "correct-horse-battery"),
        )
        .await;
    }

    // Owner creates a token.
    let (_, _, owner_cookies) = post_json(
        router.clone(),
        "/api/v1/auth/login",
        credentials("owner@example.com", "correct-horse-battery"),
    )
    .await;
    let owner_cookie = cookie_value(owner_cookies.first().expect("cookie"));
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(
                    serde_json::json!({ "name": "owner key" }).to_string(),
                ))
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::CREATED);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let created: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
    let token_id = created["id"].as_i64().expect("token id");

    // Other user tries to revoke it: 404 (existence not leaked).
    let (_, _, other_cookies) = post_json(
        router.clone(),
        "/api/v1/auth/login",
        credentials("other@example.com", "correct-horse-battery"),
    )
    .await;
    let other_cookie = cookie_value(other_cookies.first().expect("cookie"));
    let response = router
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/auth/tokens/{token_id}"))
                .header(header::COOKIE, &other_cookie)
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bearer_auth_tracks_last_used_at() {
    let db = migrated_db().await;
    let router = app(db.clone());

    post_json(
        router.clone(),
        "/api/v1/auth/register",
        credentials("usage@example.com", "correct-horse-battery"),
    )
    .await;
    let (_, _, cookies) = post_json(
        router.clone(),
        "/api/v1/auth/login",
        credentials("usage@example.com", "correct-horse-battery"),
    )
    .await;
    let cookie = cookie_value(cookies.first().expect("cookie"));

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "name": "usage key" }).to_string(),
                ))
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads");
    let created: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
    let token = created["token"].as_str().expect("token").to_owned();
    let token_id = created["id"].as_i64().expect("id");

    // Bearer-authenticated request...
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("request succeeds");
    assert_eq!(response.status(), StatusCode::OK);

    // ...eventually updates last_used_at (fire-and-forget; poll briefly).
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let record = tabby_api::entity::api_token::Entity::find_by_id(token_id)
            .one(&db)
            .await
            .expect("query");
        if record.and_then(|r| r.last_used_at).is_some() {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "last_used_at was never set"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn expired_sessions_do_not_authenticate() {
    let db = migrated_db().await;

    // The session row's FK requires a real user.
    let user_row = user::ActiveModel {
        email: sea_orm::ActiveValue::Set("expired-session@example.com".to_owned()),
        password_hash: sea_orm::ActiveValue::Set("x".to_owned()),
        created_at: sea_orm::ActiveValue::Set(time::OffsetDateTime::now_utc()),
        updated_at: sea_orm::ActiveValue::Set(time::OffsetDateTime::now_utc()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .expect("insert user");

    // Write an already-expired session row directly, then present its id.
    let store = tabby_api::features::auth::session_store::SeaOrmSessionStore::new(db.clone());
    let expired_id = Id::default();
    let record = Record {
        id: expired_id,
        data: [("user_id".to_owned(), serde_json::json!(user_row.id))]
            .into_iter()
            .collect(),
        expiry_date: time::OffsetDateTime::now_utc() - time::Duration::hours(1),
    };
    store.save(&record).await.expect("save expired session");

    // The store itself refuses to load it...
    assert!(
        store.load(&expired_id).await.expect("load").is_none(),
        "expired sessions are filtered by the store"
    );
    // ...and delete_expired removes it.
    store.delete_expired().await.expect("delete expired");
    assert!(
        session_entity::Entity::find()
            .all(&db)
            .await
            .expect("query")
            .is_empty(),
        "expired rows are cleaned up"
    );
}
