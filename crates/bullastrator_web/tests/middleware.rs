use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
    middleware::{Next, from_fn, from_fn_with_state},
    response::Response,
    routing::get,
};
use bullastrator_core::state::{AppState, ServerSettings};
use bullastrator_web::middleware::{is_private_or_vpn_ip, vpn_restriction_middleware};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

static TEST_DB_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDb(PathBuf);

impl TempDb {
    fn new() -> Self {
        let id = TEST_DB_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "bullastrator_web_middleware_test_{}_{}.db",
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

#[test]
fn detects_private_and_vpn_ips() {
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        127, 0, 0, 1
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        172, 16, 1, 2
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        192, 168, 1, 10
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        100, 64, 0, 1
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        100, 127, 255, 254
    ))));
    assert!(!is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    assert!(!is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        100, 128, 0, 1
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    assert!(is_private_or_vpn_ip(IpAddr::V6("fd00::1".parse().unwrap())));
}

async fn test_app(vpn_restricted: bool) -> (Router, TempDb) {
    let temp_db = TempDb::new();
    let pool = bullastrator_storage::initialize_database_at(&temp_db.0)
        .await
        .expect("test database should initialize");
    let state = AppState::new_with_settings(
        pool,
        ServerSettings {
            vpn_restricted,
            ..Default::default()
        },
    )
    .await
    .expect("app state should initialize");

    let app = Router::new()
        .route("/", get(|| async { StatusCode::OK }))
        .layer(from_fn_with_state(state, vpn_restriction_middleware));

    (app, temp_db)
}

async fn send_request(addr: SocketAddr) -> (u16, String) {
    let mut stream = TcpStream::connect(addr)
        .await
        .expect("test client should connect");
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .expect("request write should succeed");

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .await
        .expect("response read should succeed");

    let status = response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .expect("response should include HTTP status code");
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default();
    (status, body)
}

async fn request_response(app: Router, with_connect_info: bool) -> (u16, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        if with_connect_info {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        } else {
            let _ = axum::serve(listener, app).await;
        }
    });

    let response = send_request(addr).await;
    server.abort();
    response
}

#[tokio::test]
async fn vpn_restriction_fails_closed_when_connect_info_is_missing() {
    let (app, _db) = test_app(true).await;
    let (status, body) = request_response(app, false).await;
    assert_eq!(status, StatusCode::FORBIDDEN.as_u16());
    let json: serde_json::Value = serde_json::from_str(&body).expect("error body should be JSON");
    assert_eq!(
        json["error"],
        "Access denied: unable to verify client IP while VPN restriction is enabled."
    );
}

#[tokio::test]
async fn vpn_restriction_allows_private_ip_with_connect_info() {
    let (app, _db) = test_app(true).await;
    let (status, _) = request_response(app, true).await;
    assert_eq!(status, StatusCode::OK.as_u16());
}

#[tokio::test]
async fn vpn_restriction_blocks_non_private_ip() {
    async fn inject_public_ip(mut request: Request<Body>, next: Next) -> Response {
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([8, 8, 8, 8], 12345))));
        next.run(request).await
    }

    let (app, _db) = test_app(true).await;
    let app = app.layer(from_fn(inject_public_ip));
    let (status, body) = request_response(app, false).await;
    assert_eq!(status, StatusCode::FORBIDDEN.as_u16());
    let json: serde_json::Value = serde_json::from_str(&body).expect("error body should be JSON");
    assert_eq!(
        json["error"],
        "Access denied: Bullastrator is restricted to private/VPN networks."
    );
}

#[tokio::test]
async fn vpn_restriction_disabled_allows_requests_without_connect_info() {
    let (app, _db) = test_app(false).await;
    let (status, _) = request_response(app, false).await;
    assert_eq!(status, StatusCode::OK.as_u16());
}
