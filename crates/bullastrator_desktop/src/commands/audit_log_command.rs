use bullastrator_core::{services::audit_log::AuditEvent, state::AppState};
use bullastrator_storage::models::{AuditLogPage, AuditLogQuery};
use tauri::{State, command};

async fn user_id(state: &AppState) -> Result<String, String> {
    state
        .users
        .ensure_default_user()
        .await
        .map(|user| user.id)
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_audit_logs(
    state: State<'_, AppState>,
    query: Option<AuditLogQuery>,
) -> Result<AuditLogPage, String> {
    let user_id = user_id(&state).await?;
    state
        .audit_logs
        .list(&user_id, query.unwrap_or_default())
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn clear_audit_logs(
    state: State<'_, AppState>,
    workspace_id: Option<String>,
) -> Result<u64, String> {
    let user_id = user_id(&state).await?;
    let deleted = state
        .audit_logs
        .clear(&user_id, workspace_id.clone())
        .await
        .map_err(|error| error.to_string())?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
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
            source: "desktop",
        })
        .await;
    Ok(deleted)
}
