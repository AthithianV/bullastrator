use std::future::Future;
use std::net::SocketAddr;

use anyhow::Result;
use axum::{
    Router,
    http::{HeaderName, Method, header},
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
    serve_with_shutdown(state, address, config, std::future::pending()).await
}

pub async fn serve_with_shutdown<F>(
    state: AppState,
    address: SocketAddr,
    config: WebServerConfig,
    shutdown: F,
) -> Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let listener = tokio::net::TcpListener::bind(address).await?;

    let cors = CorsLayer::new()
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
    .with_graceful_shutdown(shutdown)
    .await?;
    Ok(())
}
