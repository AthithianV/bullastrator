use crate::{controller::ApiResult, models::user::AuthenticatedUser};
use anyhow::Context;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use bullastrator_core::{
    models::folder::FolderQueuePage, services::audit_log::AuditEvent, state::AppState,
};
use bullastrator_storage::models::{CreateFolder, Folder, FolderWithQueues, UpdateFolder};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReorderFolderQueuesRequest {
    pub ordered_queue_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReorderFoldersRequest {
    pub ordered_folder_ids: Vec<String>,
}

pub(crate) async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(request): Json<CreateFolder>,
) -> ApiResult<Json<Folder>> {
    let folder = state.folders.create(&user.id, request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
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
            source: "web",
        })
        .await;
    Ok(Json(folder))
}

pub(crate) async fn list(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<Vec<FolderWithQueues>>> {
    Ok(Json(state.folders.list(&connection_id, &user.id).await?))
}

pub(crate) async fn get(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(folder_id): Path<String>,
) -> ApiResult<Json<Option<Folder>>> {
    Ok(Json(state.folders.get(&folder_id, &user.id).await?))
}

pub(crate) async fn update(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(folder_id): Path<String>,
    Json(request): Json<UpdateFolder>,
) -> ApiResult<Json<Folder>> {
    let folder = state.folders.update(&folder_id, &user.id, request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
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
            source: "web",
        })
        .await;
    Ok(Json(folder))
}

pub(crate) async fn delete(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(folder_id): Path<String>,
) -> ApiResult<Json<u64>> {
    let existing = state.folders.get(&folder_id, &user.id).await.ok().flatten();
    let deleted = state.folders.delete(&folder_id, &user.id).await?;
    let title = existing
        .as_ref()
        .map(|f| f.title.as_str())
        .unwrap_or(&folder_id);
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: existing.as_ref().map(|f| f.connection_id.as_str()),
            connection_name: None,
            queue_name: None,
            action: "folder.delete",
            resource_type: "folder",
            resource_id: Some(&folder_id),
            summary: format!("Deleted folder {}", title),
            metadata: None,
            source: "web",
        })
        .await;
    Ok(Json(deleted))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FolderQueuesQuery {
    pub search: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

pub(crate) async fn queues(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(folder_id): Path<String>,
    Query(query): Query<FolderQueuesQuery>,
) -> ApiResult<Json<FolderQueuePage>> {
    let folder = state
        .folders
        .get(&folder_id, &user.id)
        .await?
        .context("Folder not found")?;
    let redis = state.get_redis_connection(&folder.connection_id).await?;
    Ok(Json(
        state
            .folders
            .queues(
                &folder_id,
                &user.id,
                &redis,
                query.search,
                query.limit,
                query.offset,
            )
            .await?,
    ))
}

pub(crate) async fn toggle_queue(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((folder_id, queue_id)): Path<(String, String)>,
) -> ApiResult<Json<bool>> {
    let existing = state.folders.get(&folder_id, &user.id).await.ok().flatten();
    let queue_name = state.folders.get_queue_name(&queue_id).await.ok().flatten();
    let added = state
        .folders
        .toggle_queue(&folder_id, &queue_id, &user.id)
        .await?;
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
            user_id: &user.id,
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
            source: "web",
        })
        .await;
    Ok(Json(added))
}

pub(crate) async fn reorder(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(folder_id): Path<String>,
    Json(request): Json<ReorderFolderQueuesRequest>,
) -> ApiResult<Json<()>> {
    state
        .folders
        .reorder(&folder_id, request.ordered_queue_ids, &user.id)
        .await?;
    Ok(Json(()))
}

pub(crate) async fn reorder_folders(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
    Json(request): Json<ReorderFoldersRequest>,
) -> ApiResult<Json<()>> {
    state
        .folders
        .reorder_folders(&connection_id, request.ordered_folder_ids, &user.id)
        .await?;
    Ok(Json(()))
}
