use bullastrator_core::state::AppState;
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
    state
        .audit_logs
        .clear(&user_id, workspace_id)
        .await
        .map_err(|error| error.to_string())
}
