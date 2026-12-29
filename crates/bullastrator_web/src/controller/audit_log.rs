use crate::{controller::ApiResult, models::user::AuthenticatedUser};
use axum::{
    Extension, Json,
    extract::{Query, State},
};
use bullastrator_core::{services::audit_log::AuditEvent, state::AppState};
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
    let workspace_id = query.workspace_id;
    let deleted = state
        .audit_logs
        .clear(&user.id, workspace_id.clone())
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: workspace_id.as_deref(),
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "audit_log.clear",
            resource_type: "audit_log",
            resource_id: workspace_id.as_deref(),
            summary: format!(
                "Cleared {deleted} audit log entr{}",
                if deleted == 1 { "y" } else { "ies" }
            ),
            metadata: Some(serde_json::json!({
                "deletedCount": deleted,
                "workspaceId": workspace_id,
            })),
            source: "web",
        })
        .await;
    Ok(Json(deleted))
}
