use crate::{
    controller::ApiResult,
    models::{user::AuthenticatedUser, workspace::AddMemberRequest},
};
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use bullastrator_core::{services::audit_log::AuditEvent, state::AppState};
use bullastrator_storage::models::{
    CreateWorkspace, CreateWorkspaceMember, UpdateWorkspace, UpdateWorkspaceMember, Workspace,
    WorkspaceMember,
};

pub(crate) async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(request): Json<CreateWorkspace>,
) -> ApiResult<Json<Workspace>> {
    let workspace = state.workspaces.create(&user.id, request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: Some(&workspace.id),
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "workspace.create",
            resource_type: "workspace",
            resource_id: Some(&workspace.id),
            summary: format!("Created workspace {}", workspace.name),
            metadata: Some(serde_json::json!({ "workspaceName": workspace.name })),
            source: "web",
        })
        .await;
    Ok(Json(workspace))
}

pub(crate) async fn get(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(workspace_id): Path<String>,
) -> ApiResult<Json<Option<Workspace>>> {
    Ok(Json(state.workspaces.get(&workspace_id, &user.id).await?))
}

pub(crate) async fn list_for_user(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
) -> ApiResult<Json<Vec<Workspace>>> {
    Ok(Json(state.workspaces.list_for_user(&user.id).await?))
}

pub(crate) async fn update(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(workspace_id): Path<String>,
    Json(request): Json<UpdateWorkspace>,
) -> ApiResult<Json<Workspace>> {
    let workspace = state
        .workspaces
        .update(&workspace_id, &user.id, request)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: Some(&workspace.id),
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "workspace.update",
            resource_type: "workspace",
            resource_id: Some(&workspace.id),
            summary: format!("Updated workspace {}", workspace.name),
            metadata: Some(serde_json::json!({ "workspaceName": workspace.name })),
            source: "web",
        })
        .await;
    Ok(Json(workspace))
}

pub(crate) async fn delete(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(workspace_id): Path<String>,
) -> ApiResult<Json<u64>> {
    let existing = state
        .workspaces
        .get(&workspace_id, &user.id)
        .await
        .ok()
        .flatten();
    let deleted = state.workspaces.delete(&workspace_id, &user.id).await?;
    let name = existing
        .as_ref()
        .map(|w| w.name.as_str())
        .unwrap_or(&workspace_id);
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "workspace.delete",
            resource_type: "workspace",
            resource_id: Some(&workspace_id),
            summary: format!("Deleted workspace {}", name),
            metadata: None,
            source: "web",
        })
        .await;
    Ok(Json(deleted))
}

pub(crate) async fn select(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(workspace_id): Path<String>,
) -> ApiResult<Json<Workspace>> {
    Ok(Json(
        state.workspaces.select(&workspace_id, &user.id).await?,
    ))
}

pub(crate) async fn active(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
) -> ApiResult<Json<Option<Workspace>>> {
    Ok(Json(state.workspaces.active_optional(&user.id).await?))
}

pub(crate) async fn list_members(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(workspace_id): Path<String>,
) -> ApiResult<Json<Vec<WorkspaceMember>>> {
    Ok(Json(
        state
            .workspaces
            .list_members(&workspace_id, &user.id)
            .await?,
    ))
}

pub(crate) async fn add_member(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(workspace_id): Path<String>,
    Json(request): Json<AddMemberRequest>,
) -> ApiResult<Json<WorkspaceMember>> {
    let target_user_id = request.user_id.clone();
    let role = request.role;
    let member = state
        .workspaces
        .add_member(
            &workspace_id,
            &user.id,
            CreateWorkspaceMember {
                user_id: request.user_id,
                workspace_id: workspace_id.clone(),
                role: request.role,
            },
        )
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: Some(&workspace_id),
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "workspace.member_add",
            resource_type: "workspace_member",
            resource_id: Some(&target_user_id),
            summary: format!("Added member {} with role {}", target_user_id, role),
            metadata: Some(serde_json::json!({
                "targetUserId": target_user_id,
                "role": role,
            })),
            source: "web",
        })
        .await;
    Ok(Json(member))
}

pub(crate) async fn update_member(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthenticatedUser>,
    Path((workspace_id, user_id)): Path<(String, String)>,
    Json(request): Json<UpdateWorkspaceMember>,
) -> ApiResult<Json<WorkspaceMember>> {
    let member = state
        .workspaces
        .update_member(&actor.id, &user_id, &workspace_id, request)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &actor.id,
            user_email: None,
            workspace_id: Some(&workspace_id),
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "workspace.member_update",
            resource_type: "workspace_member",
            resource_id: Some(&user_id),
            summary: format!("Updated member {} role to {}", user_id, member.role),
            metadata: Some(serde_json::json!({
                "targetUserId": user_id,
                "role": member.role,
            })),
            source: "web",
        })
        .await;
    Ok(Json(member))
}

pub(crate) async fn remove_member(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthenticatedUser>,
    Path((workspace_id, user_id)): Path<(String, String)>,
) -> ApiResult<Json<u64>> {
    let deleted = state
        .workspaces
        .remove_member(&actor.id, &user_id, &workspace_id)
        .await?;
    if deleted > 0 {
        state
            .audit_logs
            .record(AuditEvent {
                user_id: &actor.id,
                user_email: None,
                workspace_id: Some(&workspace_id),
                connection_id: None,
                connection_name: None,
                queue_name: None,
                action: "workspace.member_remove",
                resource_type: "workspace_member",
                resource_id: Some(&user_id),
                summary: format!("Removed member {}", user_id),
                metadata: Some(serde_json::json!({
                    "targetUserId": user_id,
                })),
                source: "web",
            })
            .await;
    }
    Ok(Json(deleted))
}
