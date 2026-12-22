use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use tabby_api::config::Config;
use tabby_api::{AppState, build_router};

#[tokio::test]
async fn hello_returns_json_greeting() {
    let app = build_router(AppState::new(Config::default()));
    let response = app
        .oneshot(
            Request::builder()
                .uri("/")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("request should succeed");

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("application/json")
    );

    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body should read");
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("body should be JSON");
    assert_eq!(body, serde_json::json!({ "message": "Hello, World!" }));
}
