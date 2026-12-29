use bullastrator_core::{
    models::folder::FolderQueuePage, services::audit_log::AuditEvent, state::AppState,
};
use bullastrator_storage::models::{CreateFolder, Folder, FolderWithQueues, UpdateFolder};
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
pub async fn create_folder(
    state: State<'_, AppState>,
    data: CreateFolder,
) -> Result<Folder, String> {
    let user_id = user_id(&state).await?;
    let folder = state
        .folders
        .create(&user_id, data)
        .await
        .map_err(|error| error.to_string())?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&folder.connection_id),
            connection_name: None,
            queue_name: None,
            action: "folder.create",
            resource_type: "folder",
            resource_id: Some(&folder.id),
            summary: format!("Created folder {}", folder.title),
            metadata: Some(serde_json::json!({ "folderName": folder.title })),
            source: "desktop",
        })
        .await;
    Ok(folder)
}

#[command]
pub async fn get_all_folders(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<Vec<FolderWithQueues>, String> {
    let user_id = user_id(&state).await?;
    state
        .folders
        .list(&connection_id, &user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_folder_by_id(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<Folder>, String> {
    let user_id = user_id(&state).await?;
    state
        .folders
        .get(&id, &user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn update_folder(
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> Result<Folder, String> {
    let user_id = user_id(&state).await?;
    let folder = state
        .folders
        .update(&id, &user_id, UpdateFolder { title })
        .await
        .map_err(|error| error.to_string())?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&folder.connection_id),
            connection_name: None,
            queue_name: None,
            action: "folder.update",
            resource_type: "folder",
            resource_id: Some(&folder.id),
            summary: format!("Renamed folder to {}", folder.title),
            metadata: Some(serde_json::json!({ "folderName": folder.title })),
            source: "desktop",
        })
        .await;
    Ok(folder)
}

#[command]
pub async fn delete_folder(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let existing = state.folders.get(&id, &user_id).await.ok().flatten();
    state
        .folders
        .delete(&id, &user_id)
        .await
        .map_err(|error| error.to_string())?;
    let title = existing.as_ref().map(|f| f.title.as_str()).unwrap_or(&id);
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: existing.as_ref().map(|f| f.connection_id.as_str()),
            connection_name: None,
            queue_name: None,
            action: "folder.delete",
            resource_type: "folder",
            resource_id: Some(&id),
            summary: format!("Deleted folder {}", title),
            metadata: None,
            source: "desktop",
        })
        .await;
    Ok("Folder deleted successfully".to_owned())
}

#[command]
pub async fn toggle_queue_in_folder(
    state: State<'_, AppState>,
    folder_id: String,
    queue_id: String,
) -> Result<bool, String> {
    let user_id = user_id(&state).await?;
    let existing = state.folders.get(&folder_id, &user_id).await.ok().flatten();
    let queue_name = state.folders.get_queue_name(&queue_id).await.ok().flatten();
    let added = state
        .folders
        .toggle_queue(&folder_id, &queue_id, &user_id)
        .await
        .map_err(|error| error.to_string())?;
    let folder_label = existing
        .as_ref()
        .map(|f| f.title.as_str())
        .unwrap_or(&folder_id);
    let queue_label = queue_name.as_deref().unwrap_or(&queue_id);
    let (action, summary) = if added {
        (
            "folder.add_queue",
            format!("Added queue {queue_label} to folder {folder_label}"),
        )
    } else {
        (
            "folder.remove_queue",
            format!("Removed queue {queue_label} from folder {folder_label}"),
        )
    };
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: existing.as_ref().map(|f| f.connection_id.as_str()),
            connection_name: None,
            queue_name: queue_name.as_deref(),
            action,
            resource_type: "folder",
            resource_id: Some(&folder_id),
            summary,
            metadata: Some(serde_json::json!({
                "queueId": queue_id,
                "queueName": queue_name,
                "added": added,
            })),
            source: "desktop",
        })
        .await;
    Ok(added)
}

#[command]
pub async fn reorder_folder_queues(
    state: State<'_, AppState>,
    folder_id: String,
    ordered_queue_ids: Vec<String>,
) -> Result<(), String> {
    let user_id = user_id(&state).await?;
    state
        .folders
        .reorder(&folder_id, ordered_queue_ids, &user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn reorder_folders(
    state: State<'_, AppState>,
    connection_id: String,
    ordered_folder_ids: Vec<String>,
) -> Result<(), String> {
    let user_id = user_id(&state).await?;
    state
        .folders
        .reorder_folders(&connection_id, ordered_folder_ids, &user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_queues_for_folder(
    state: State<'_, AppState>,
    folder_id: String,
    search: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<FolderQueuePage, String> {
    let user_id = user_id(&state).await?;
    let folder = state
        .folders
        .get(&folder_id, &user_id)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Folder not found".to_owned())?;
    let redis = state
        .get_redis_connection(&folder.connection_id)
        .await
        .map_err(|error| error.to_string())?;
    state
        .folders
        .queues(&folder_id, &user_id, &redis, search, limit, offset)
        .await
        .map_err(|error| error.to_string())
}
