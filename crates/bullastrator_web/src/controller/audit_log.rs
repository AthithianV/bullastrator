use crate::{controller::ApiResult, models::user::AuthenticatedUser};
use axum::{
    Extension, Json,
    extract::{Query, State},
};
use bullastrator_core::state::AppState;
use bullastrator_storage::models::{AuditLogPage, AuditLogQuery};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClearAuditLogsQuery {
    workspace_id: Option<String>,
}

pub(crate) async fn list_audit_logs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Query(query): Query<AuditLogQuery>,
) -> ApiResult<Json<AuditLogPage>> {
    Ok(Json(state.audit_logs.list(&user.id, query).await?))
}

pub(crate) async fn clear_audit_logs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Query(query): Query<ClearAuditLogsQuery>,
) -> ApiResult<Json<u64>> {
    Ok(Json(
        state.audit_logs.clear(&user.id, query.workspace_id).await?,
    ))
}
