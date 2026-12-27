//! The session cookie must always carry `Secure`, so the token cannot travel over a
//! plain-HTTP hop. Regression test for the 23 Dec 2026 security review, which found the
//! flag off with no setting to turn it on.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use bullastrator_core::state::AppState;
use tower::ServiceExt;

static TEST_DB_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDb(PathBuf);

impl TempDb {
    fn new() -> Self {
        let id = TEST_DB_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "bullastrator_session_cookie_test_{}_{}.db",
            std::process::id(),
            id
        ));
        Self(path)
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn assert_hardened_session_cookie(cookie: &str) {
    let lowered = cookie.to_ascii_lowercase();
    assert!(
        lowered.starts_with("session="),
        "expected the session cookie, got: {cookie}"
    );
    assert!(
        lowered.contains("secure"),
        "session cookie must be marked Secure, got: {cookie}"
    );
    assert!(
        lowered.contains("httponly"),
        "session cookie must be marked HttpOnly, got: {cookie}"
    );
    assert!(
        lowered.contains("samesite=lax"),
        "session cookie must be marked SameSite=Lax, got: {cookie}"
    );
    assert!(
        lowered.contains("path=/"),
        "session cookie must be scoped to Path=/, got: {cookie}"
    );
}

async fn post_json(
    app: axum::Router,
    path: &str,
    body: serde_json::Value,
) -> (StatusCode, Vec<String>) {
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .expect("request should build"),
        )
        .await
        .expect("router should respond");
    let status = response.status();
    let cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| {
            value
                .to_str()
                .expect("Set-Cookie should be valid UTF-8")
                .to_owned()
        })
        .collect();
    (status, cookies)
}

#[tokio::test]
async fn register_login_and_logout_always_set_a_secure_session_cookie() {
    let temp_db = TempDb::new();
    let pool = bullastrator_storage::initialize_database_at(&temp_db.0)
        .await
        .expect("test database should initialize");
    let state = AppState::new(pool).await.expect("app state should build");
    let app = bullastrator_web::routes::router(state);

    let credentials = serde_json::json!({
        "name": "Cookie Tester",
        "email": "cookie@example.com",
        "password": "correct-horse-battery",
    });

    let (status, cookies) = post_json(app.clone(), "/auth/register", credentials.clone()).await;
    assert_eq!(status, StatusCode::OK, "register should succeed");
    assert_eq!(cookies.len(), 1, "register should set exactly one cookie");
    assert_hardened_session_cookie(&cookies[0]);

    let (status, cookies) = post_json(
        app.clone(),
        "/auth/login",
        serde_json::json!({
            "email": "cookie@example.com",
            "password": "correct-horse-battery",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login should succeed");
    assert_eq!(cookies.len(), 1, "login should set exactly one cookie");
    assert_hardened_session_cookie(&cookies[0]);

    // The removal cookie has to match the original's attributes, Secure included, or the
    // browser keeps the live one.
    let session = cookies[0]
        .split(';')
        .next()
        .expect("cookie should have a value")
        .to_owned();
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/logout")
                .header(header::COOKIE, session)
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("router should respond");
    assert_eq!(response.status(), StatusCode::OK, "logout should succeed");
    let removal = response
        .headers()
        .get(header::SET_COOKIE)
        .expect("logout should clear the cookie")
        .to_str()
        .expect("Set-Cookie should be valid UTF-8");
    assert_hardened_session_cookie(removal);
}
