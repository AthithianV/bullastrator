//! Shared harness for the HTTP-level tests: a throwaway SQLite file, the real router,
//! and a small request helper that carries session cookies.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use bullastrator_core::state::AppState;
use tower::ServiceExt;

static TEST_DB_COUNTER: AtomicUsize = AtomicUsize::new(0);

pub struct TempDb(PathBuf);

impl TempDb {
    pub fn new(label: &str) -> Self {
        let id = TEST_DB_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "bullastrator_{}_test_{}_{}.db",
            label,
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

pub struct Reply {
    pub status: StatusCode,
    pub body: serde_json::Value,
    pub session: Option<String>,
}

impl Reply {
    /// The `error` field the API puts on every failure.
    pub fn error(&self) -> &str {
        self.body["error"].as_str().unwrap_or_default()
    }
}

pub async fn send(
    app: &Router,
    method: &str,
    path: &str,
    body: Option<serde_json::Value>,
    session: Option<&str>,
) -> Reply {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(session) = session {
        builder = builder.header(header::COOKIE, session);
    }
    let request = match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("request should build");

    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("router should respond");
    let status = response.status();
    let session = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .and_then(|cookie| cookie.split(';').next())
        .map(str::to_owned);
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body should read");
    let body = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);

    Reply {
        status,
        body,
        session,
    }
}

pub async fn test_app(label: &str) -> (Router, TempDb) {
    let temp_db = TempDb::new(label);
    let pool = bullastrator_storage::initialize_database_at(&temp_db.0)
        .await
        .expect("test database should initialize");
    let state = AppState::new(pool).await.expect("app state should build");
    (bullastrator_web::routes::router(state), temp_db)
}
