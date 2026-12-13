use std::net::{IpAddr, SocketAddr};

use axum::{
    Json,
    body::Body,
    extract::{ConnectInfo, State},
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;
use bullastrator_core::state::AppState;

use crate::models::{user::AuthenticatedUser, workspace::RequiredWorkspaceRole};

fn forbidden_json(message: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({ "error": message })),
    )
        .into_response()
}

pub async fn vpn_restriction_middleware(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, Response> {
    if state.settings.vpn_restricted {
        let Some(ConnectInfo(addr)) = request.extensions().get::<ConnectInfo<SocketAddr>>() else {
            tracing::warn!("blocked request without ConnectInfo while vpn_restricted is enabled");
            return Err(forbidden_json(
                "Access denied: unable to verify client IP while VPN restriction is enabled.",
            ));
        };

        if !is_private_or_vpn_ip(addr.ip()) {
            tracing::warn!(remote_ip = %addr.ip(), "blocked request from non-private IP");
            return Err(forbidden_json(
                "Access denied: Bullastrator is restricted to private/VPN networks.",
            ));
        }
    }

    Ok(next.run(request).await)
}

pub fn is_private_or_vpn_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            let is_cgnat = octets[0] == 100 && (octets[1] & 0b1100_0000) == 64;
            v4.is_loopback() || v4.is_private() || v4.is_link_local() || is_cgnat
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_private_or_vpn_ip(IpAddr::V4(mapped));
            }
            let segments = v6.segments();
            let is_ula = (segments[0] & 0xfe00) == 0xfc00;
            let is_link_local = (segments[0] & 0xffc0) == 0xfe80;
            v6.is_loopback() || is_ula || is_link_local
        }
    }
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    jar: CookieJar,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let session_token = jar
        .get("session")
        .map(|cookie| cookie.value().to_owned())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let user_id = state
        .users
        .get_user_id(&session_token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let is_global_admin = state
        .users
        .is_global_admin(&user_id)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let role = if is_global_admin {
        "GLOBAL_ADMIN".to_string()
    } else {
        "USER".to_string()
    };

    request
        .extensions_mut()
        .insert(AuthenticatedUser { id: user_id, role });

    Ok(next.run(request).await)
}

pub async fn global_admin_middleware(
    State(state): State<AppState>,
    axum::Extension(user): axum::Extension<AuthenticatedUser>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let is_global_admin = state
        .users
        .is_global_admin(&user.id)
        .await
        .map_err(|_| StatusCode::FORBIDDEN)?;

    if !is_global_admin {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(next.run(request).await)
}

pub async fn role_middleware(
    State(state): State<AppState>,
    axum::Extension(user): axum::Extension<AuthenticatedUser>,
    axum::Extension(required_role): axum::Extension<RequiredWorkspaceRole>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let workspace_id = state
        .workspaces
        .active_id(&user.id)
        .await
        .map_err(|_| StatusCode::FORBIDDEN)?;

    state
        .workspaces
        .check_permission(&workspace_id, &user.id, required_role.workspace_role)
        .await
        .map_err(|_| StatusCode::FORBIDDEN)?;

    Ok(next.run(request).await)
}
