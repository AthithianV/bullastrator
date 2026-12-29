use crate::{controller::ApiResult, models::user::AuthenticatedUser};
use axum::{
    Json,
    extract::{Path, State},
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use bullastrator_core::{
    models::user::{
        AuthResponse, CreateUserRequest, LoginRequest, PasswordSetupGrant, RegisterRequest,
        SetPasswordRequest,
    },
    services::audit_log::AuditEvent,
    state::AppState,
};

pub(crate) async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(request): Json<RegisterRequest>,
) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    let response = state.users.register(request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &response.user.id,
            user_email: Some(&response.user.email),
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "user.register",
            resource_type: "user",
            resource_id: Some(&response.user.id),
            summary: format!("Registered user {}", response.user.email),
            metadata: Some(serde_json::json!({ "role": response.user.role })),
            source: "web",
        })
        .await;
    let cookie = session_cookie(&response.token);
    Ok((jar.add(cookie), Json(response)))
}

pub(crate) async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(request): Json<LoginRequest>,
) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    let response = state.users.login(request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &response.user.id,
            user_email: Some(&response.user.email),
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "user.login",
            resource_type: "user",
            resource_id: Some(&response.user.id),
            summary: format!("Signed in {}", response.user.email),
            metadata: None,
            source: "web",
        })
        .await;
    let cookie = session_cookie(&response.token);
    Ok((jar.add(cookie), Json(response)))
}

pub(crate) async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> ApiResult<(CookieJar, Json<serde_json::Value>)> {
    let token = jar
        .get("session")
        .map(|cookie| cookie.value().to_owned())
        .unwrap_or_default();
    let user_id = if token.is_empty() {
        None
    } else {
        state.users.get_user_id(&token).await.ok().flatten()
    };
    let revoked = state.users.logout(&token).await?;
    if revoked {
        if let Some(user_id) = user_id {
            state
                .audit_logs
                .record(AuditEvent {
                    user_id: &user_id,
                    user_email: None,
                    workspace_id: None,
                    connection_id: None,
                    connection_name: None,
                    queue_name: None,
                    action: "user.logout",
                    resource_type: "user",
                    resource_id: Some(&user_id),
                    summary: "Signed out".to_string(),
                    metadata: None,
                    source: "web",
                })
                .await;
        }
    }
    let removal = Cookie::build(("session", ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(true)
        .build();
    Ok((
        jar.remove(removal),
        Json(serde_json::json!({"revoked": revoked})),
    ))
}

/// The session cookie is always marked `Secure`: the token must never travel over a
/// plain-HTTP hop. Browsers treat `localhost` and `127.0.0.1` as trustworthy origins and
/// still store it there, so local development is unaffected; any other host has to be
/// served over HTTPS.
fn session_cookie(token: &str) -> Cookie<'static> {
    Cookie::build(("session", token.to_owned()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(true)
        .build()
}

pub(crate) async fn session(
    axum::extract::Extension(user): axum::Extension<AuthenticatedUser>,
) -> Json<AuthenticatedUser> {
    Json(user)
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateGlobalRoleRequest {
    pub role: String,
}

pub(crate) async fn list_users(
    State(state): State<AppState>,
) -> ApiResult<Json<Vec<bullastrator_storage::models::User>>> {
    Ok(Json(state.users.list_all_users().await?))
}

pub(crate) async fn update_user_global_role(
    State(state): State<AppState>,
    axum::extract::Extension(actor): axum::Extension<AuthenticatedUser>,
    Path(target_user_id): Path<String>,
    Json(request): Json<UpdateGlobalRoleRequest>,
) -> ApiResult<Json<bullastrator_storage::models::User>> {
    let updated = state
        .users
        .update_global_role(&actor.id, &target_user_id, &request.role)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &actor.id,
            user_email: None,
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "user.role_update",
            resource_type: "user",
            resource_id: Some(&updated.id),
            summary: format!("Set {} global role to {}", updated.email, updated.role),
            metadata: Some(serde_json::json!({
                "targetEmail": updated.email,
                "role": updated.role,
            })),
            source: "web",
        })
        .await;
    Ok(Json(updated))
}

/// Public: tells the sign-in screen whether to offer self-registration. Only true while
/// the instance has no accounts at all, i.e. while the first global admin is being set up.
pub(crate) async fn registration_status(
    State(state): State<AppState>,
) -> ApiResult<Json<serde_json::Value>> {
    let open = state.users.registration_is_open().await?;
    Ok(Json(serde_json::json!({ "open": open })))
}

pub(crate) async fn create_user(
    State(state): State<AppState>,
    axum::extract::Extension(actor): axum::Extension<AuthenticatedUser>,
    Json(request): Json<CreateUserRequest>,
) -> ApiResult<Json<PasswordSetupGrant>> {
    let grant = state.users.create_user(&actor.id, request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &actor.id,
            user_email: None,
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "user.create",
            resource_type: "user",
            resource_id: Some(&grant.user.id),
            summary: format!("Created account {}", grant.user.email),
            metadata: Some(serde_json::json!({
                "targetEmail": grant.user.email,
                "role": grant.user.role,
            })),
            source: "web",
        })
        .await;
    Ok(Json(grant))
}

pub(crate) async fn reissue_password_setup_token(
    State(state): State<AppState>,
    axum::extract::Extension(actor): axum::Extension<AuthenticatedUser>,
    Path(target_user_id): Path<String>,
) -> ApiResult<Json<PasswordSetupGrant>> {
    let grant = state
        .users
        .reissue_password_setup_token(&actor.id, &target_user_id)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &actor.id,
            user_email: None,
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "user.setup_token_reissue",
            resource_type: "user",
            resource_id: Some(&grant.user.id),
            summary: format!("Issued a new password setup link for {}", grant.user.email),
            metadata: Some(serde_json::json!({ "targetEmail": grant.user.email })),
            source: "web",
        })
        .await;
    Ok(Json(grant))
}

/// Public: the setup token is itself the credential. A wrong or spent token gives one
/// generic error, so the endpoint cannot be used to confirm that a token or account exists.
pub(crate) async fn set_password(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(request): Json<SetPasswordRequest>,
) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    let response = state
        .users
        .set_password_with_token(&request.token, &request.password)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &response.user.id,
            user_email: Some(&response.user.email),
            workspace_id: None,
            connection_id: None,
            connection_name: None,
            queue_name: None,
            action: "user.set_password",
            resource_type: "user",
            resource_id: Some(&response.user.id),
            summary: format!(
                "{} set their password from a setup link",
                response.user.email
            ),
            metadata: None,
            source: "web",
        })
        .await;
    let cookie = session_cookie(&response.token);
    Ok((jar.add(cookie), Json(response)))
}

pub(crate) async fn list_roles(
    State(state): State<AppState>,
    query: axum::extract::Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Json<bullastrator_storage::models::Paginated<bullastrator_storage::models::UserRole>>>
{
    let offset = query
        .get("offset")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let limit = query
        .get("limit")
        .and_then(|value| value.parse().ok())
        .unwrap_or(50);
    let search = query
        .get("search")
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty());
    Ok(Json(
        state
            .roles
            .list(
                query.get("userId").map(String::as_str),
                query.get("entityType").map(String::as_str),
                search,
                offset,
                limit,
            )
            .await?,
    ))
}

pub(crate) async fn create_role(
    State(state): State<AppState>,
    axum::extract::Extension(actor): axum::extract::Extension<AuthenticatedUser>,
    Json(request): Json<bullastrator_storage::models::CreateUserRole>,
) -> ApiResult<Json<bullastrator_storage::models::UserRole>> {
    let created = state.roles.create(request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &actor.id,
            user_email: None,
            workspace_id: created.workspace_id.as_deref(),
            connection_id: created.connection_id.as_deref(),
            connection_name: created.connection_name.as_deref(),
            queue_name: (created.entity_type == "QUEUE").then_some(created.entity_name.as_str()),
            action: "role.create",
            resource_type: "role",
            resource_id: Some(&created.id),
            summary: format!(
                "Granted {} on {} {}",
                created.role, created.entity_type, created.entity_name
            ),
            metadata: Some(serde_json::json!({
                "targetUserId": created.user_id,
                "entityType": created.entity_type,
                "entityId": created.entity_id,
                "entityName": created.entity_name,
                "role": created.role,
                "folderScope": created.folder_scope,
                "queueScope": created.queue_scope,
            })),
            source: "web",
        })
        .await;
    Ok(Json(created))
}

pub(crate) async fn get_role(
    State(state): State<AppState>,
    Path(role_id): Path<String>,
) -> ApiResult<Json<bullastrator_storage::models::UserRole>> {
    Ok(Json(state.roles.get(&role_id).await?))
}

pub(crate) async fn update_role(
    State(state): State<AppState>,
    axum::extract::Extension(actor): axum::extract::Extension<AuthenticatedUser>,
    Path(role_id): Path<String>,
    Json(request): Json<bullastrator_storage::models::UpdateUserRole>,
) -> ApiResult<Json<bullastrator_storage::models::UserRole>> {
    let updated = state.roles.update(&role_id, request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &actor.id,
            user_email: None,
            workspace_id: updated.workspace_id.as_deref(),
            connection_id: updated.connection_id.as_deref(),
            connection_name: updated.connection_name.as_deref(),
            queue_name: (updated.entity_type == "QUEUE").then_some(updated.entity_name.as_str()),
            action: "role.update",
            resource_type: "role",
            resource_id: Some(&updated.id),
            summary: format!(
                "Updated role on {} {} to {}",
                updated.entity_type, updated.entity_name, updated.role
            ),
            metadata: Some(serde_json::json!({
                "targetUserId": updated.user_id,
                "entityType": updated.entity_type,
                "entityId": updated.entity_id,
                "entityName": updated.entity_name,
                "role": updated.role,
                "folderScope": updated.folder_scope,
                "queueScope": updated.queue_scope,
            })),
            source: "web",
        })
        .await;
    Ok(Json(updated))
}

pub(crate) async fn delete_role(
    State(state): State<AppState>,
    axum::extract::Extension(actor): axum::extract::Extension<AuthenticatedUser>,
    Path(role_id): Path<String>,
) -> ApiResult<Json<u64>> {
    let existing = state.roles.get(&role_id).await.ok();
    let deleted = state.roles.delete(&role_id).await?;
    if deleted > 0 {
        let (workspace_id, connection_id, connection_name, queue_name, summary, metadata) =
            if let Some(role) = existing.as_ref() {
                (
                    role.workspace_id.as_deref(),
                    role.connection_id.as_deref(),
                    role.connection_name.as_deref(),
                    (role.entity_type == "QUEUE").then_some(role.entity_name.as_str()),
                    format!(
                        "Revoked {} on {} {}",
                        role.role, role.entity_type, role.entity_name
                    ),
                    Some(serde_json::json!({
                        "targetUserId": role.user_id,
                        "entityType": role.entity_type,
                        "entityId": role.entity_id,
                        "entityName": role.entity_name,
                        "role": role.role,
                    })),
                )
            } else {
                (
                    None,
                    None,
                    None,
                    None,
                    format!("Revoked role {role_id}"),
                    None,
                )
            };
        state
            .audit_logs
            .record(AuditEvent {
                user_id: &actor.id,
                user_email: None,
                workspace_id,
                connection_id,
                connection_name,
                queue_name,
                action: "role.delete",
                resource_type: "role",
                resource_id: Some(&role_id),
                summary,
                metadata,
                source: "web",
            })
            .await;
    }
    Ok(Json(deleted))
}

pub(crate) async fn role_options(
    State(state): State<AppState>,
    query: axum::extract::Query<std::collections::HashMap<String, String>>,
) -> ApiResult<
    Json<bullastrator_storage::models::Paginated<bullastrator_storage::models::RoleEntityOption>>,
> {
    let entity_type = query
        .get("entityType")
        .map(String::as_str)
        .unwrap_or("WORKSPACE");
    let user_id = query.get("userId").map(String::as_str).unwrap_or_default();
    let offset = query
        .get("offset")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let limit = query
        .get("limit")
        .and_then(|value| value.parse().ok())
        .unwrap_or(50);
    let search = query
        .get("search")
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty());
    let connection_id = query
        .get("connectionId")
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty());
    Ok(Json(
        state
            .roles
            .options(entity_type, user_id, search, connection_id, offset, limit)
            .await?,
    ))
}
