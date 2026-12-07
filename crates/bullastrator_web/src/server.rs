use std::collections::HashSet;
use std::net::SocketAddr;

use anyhow::Result;
use axum::{
    Router,
    http::{HeaderName, HeaderValue, Method, header},
    middleware,
};
use bullastrator_core::state::AppState;
use tower_http::cors::CorsLayer;

use crate::{
    frontend::{FrontendRuntimeConfig, fallback_handler, has_embedded_frontend},
    middleware::vpn_restriction_middleware,
    routes::router,
};

#[derive(Debug, Clone, Default)]
pub struct WebServerConfig {
    pub allowed_origins: Vec<String>,
    pub serve_frontend: bool,
}

pub async fn serve(state: AppState, address: SocketAddr) -> Result<()> {
    serve_with_config(state, address, WebServerConfig::default()).await
}

pub async fn serve_with_config(
    state: AppState,
    address: SocketAddr,
    config: WebServerConfig,
) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(address).await?;
    let origins = build_allowed_origins(address, &config);

    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::ACCEPT,
            HeaderName::from_static("x-requested-with"),
        ]);

    let mut app = router(state.clone());

    if config.serve_frontend {
        if !has_embedded_frontend() {
            tracing::warn!(
                "serve_frontend is enabled, but no frontend build assets were embedded at compile time"
            );
        }
        let runtime_config = FrontendRuntimeConfig {
            theme_color: state.settings.theme_color.clone(),
        };
        let spa_router = Router::new()
            .fallback(fallback_handler)
            .with_state(runtime_config);
        app = app.fallback_service(spa_router);
    }

    let app = app.layer(cors).layer(middleware::from_fn_with_state(
        state,
        vpn_restriction_middleware,
    ));

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

fn build_allowed_origins(address: SocketAddr, config: &WebServerConfig) -> Vec<HeaderValue> {
    let mut candidates = vec![
        "http://localhost:1420".to_string(),
        "http://127.0.0.1:1420".to_string(),
        "http://localhost:5173".to_string(),
        "http://127.0.0.1:5173".to_string(),
        "http://localhost:4173".to_string(),
        "http://127.0.0.1:4173".to_string(),
        format!("http://localhost:{}", address.port()),
        format!("http://127.0.0.1:{}", address.port()),
    ];

    if !address.ip().is_unspecified() {
        candidates.push(format!("http://{address}"));
    }

    for origin in &config.allowed_origins {
        if let Some(parsed) = extract_origin(origin) {
            candidates.push(parsed);
        } else if !origin.trim().is_empty() {
            tracing::warn!(origin = %origin, "ignoring invalid CORS origin");
        }
    }

    let mut seen = HashSet::new();
    let mut values = Vec::new();
    for origin in candidates {
        if seen.insert(origin.clone()) {
            match HeaderValue::from_str(&origin) {
                Ok(value) => values.push(value),
                Err(error) => {
                    tracing::warn!(origin = %origin, %error, "ignoring invalid CORS header value");
                }
            }
        }
    }
    values
}

pub fn extract_origin(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let (scheme, rest) = trimmed.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }
    Some(format!("{}://{}", scheme.to_ascii_lowercase(), authority))
}
