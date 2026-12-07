use axum::{
    body::Body,
    extract::State,
    http::{Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

include!(concat!(env!("OUT_DIR"), "/embedded_frontend.rs"));

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontendRuntimeConfig {
    pub theme_color: String,
}

pub fn has_embedded_frontend() -> bool {
    HAS_EMBEDDED_FRONTEND
}

pub async fn fallback_handler(
    State(config): State<FrontendRuntimeConfig>,
    method: Method,
    uri: Uri,
) -> Response {
    if !HAS_EMBEDDED_FRONTEND {
        return (
            StatusCode::NOT_FOUND,
            "Frontend assets are not bundled in this binary. Build the frontend with `npm run build` before compiling.",
        )
            .into_response();
    }

    if method != Method::GET && method != Method::HEAD {
        return StatusCode::NOT_FOUND.into_response();
    }

    let raw_path = uri.path();
    if raw_path.contains("..") {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let normalized = if raw_path == "/" || raw_path.is_empty() {
        "/index.html"
    } else {
        raw_path
    };

    if let Some((path, bytes, mime)) = find_asset(normalized) {
        if path == "/index.html" {
            return index_response(bytes, &config);
        }
        return asset_response(path, bytes, mime);
    }

    if should_not_fallback_to_spa(raw_path) {
        return StatusCode::NOT_FOUND.into_response();
    }

    match find_asset("/index.html") {
        Some((_, bytes, _)) => index_response(bytes, &config),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn find_asset(path: &str) -> Option<(&'static str, &'static [u8], &'static str)> {
    EMBEDDED_ASSETS
        .binary_search_by(|entry| entry.0.cmp(path))
        .ok()
        .map(|idx| EMBEDDED_ASSETS[idx])
}

pub fn should_not_fallback_to_spa(path: &str) -> bool {
    if path.starts_with("/_app/") {
        return true;
    }

    let last_segment = path.rsplit('/').next().unwrap_or("");
    last_segment.contains('.')
}

fn asset_response(path: &str, bytes: &'static [u8], mime: &'static str) -> Response {
    let cache_control = if path.starts_with("/_app/immutable/") {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, cache_control)
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn index_response(bytes: &'static [u8], config: &FrontendRuntimeConfig) -> Response {
    let html = String::from_utf8_lossy(bytes);
    let injected = inject_runtime_config(&html, config);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(injected))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub fn inject_runtime_config(html: &str, config: &FrontendRuntimeConfig) -> String {
    let json = serde_json::to_string(config)
        .unwrap_or_else(|_| "{}".to_string())
        .replace("</", "<\\/");
    let script = format!("<script>window.__BULLASTRATOR_CONFIG__={json};</script>");

    if let Some(pos) = html.find("</head>") {
        let mut out = String::with_capacity(html.len() + script.len());
        out.push_str(&html[..pos]);
        out.push_str(&script);
        out.push_str(&html[pos..]);
        out
    } else {
        format!("{script}{html}")
    }
}
