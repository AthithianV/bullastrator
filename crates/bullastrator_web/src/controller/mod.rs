pub(crate) mod audit_log;
pub(crate) mod connection;
pub(crate) mod folder;
pub(crate) mod job;
pub(crate) mod queue;
pub(crate) mod tab;
pub(crate) mod user;
pub(crate) mod workspace;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use bullastrator_storage::models::WorkspacePermissionError;

pub(crate) async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok"}))
}

pub(crate) type ApiResult<T> = std::result::Result<T, ApiError>;

pub(crate) struct ApiError(anyhow::Error);

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        Self(error)
    }
}

impl From<bullastrator_core::error::BullastratorError> for ApiError {
    fn from(error: bullastrator_core::error::BullastratorError) -> Self {
        Self(anyhow::Error::new(error))
    }
}

impl ApiError {
    /// A refusal from the permission model is a 403; everything else is a 400.
    ///
    /// The whole error chain is walked, so a denial still reports 403 after a caller
    /// has wrapped it with `.context(...)`. The test is the error's *type*, never its
    /// message, which is why the refusals that used to be bare `bail!` strings are now
    /// [`WorkspacePermissionError::Denied`].
    fn status(&self) -> StatusCode {
        if self
            .0
            .chain()
            .any(|cause| cause.is::<WorkspacePermissionError>())
        {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::BAD_REQUEST
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status(),
            Json(serde_json::json!({"error": self.0.to_string()})),
        )
            .into_response()
    }
}
