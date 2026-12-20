use crate::controller::ApiResult;
use crate::models::{connection::RedisVersionRequest, user::AuthenticatedUser};
use axum::{
    Extension, Json,
    extract::{Path, State},
};
use bullastrator_core::{
    services::{audit_log::AuditEvent, connection as connection_service},
    state::AppState,
};
use bullastrator_storage::models::{
    Connection, ConnectionDetails, ConnectionWithQueues, CreateConnection, UpdateConnection,
};

pub(crate) async fn create(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(request): Json<CreateConnection>,
) -> ApiResult<Json<Connection>> {
    let metadata = serde_json::json!({
        "host": request.host,
        "port": request.port,
        "db": request.db,
        "prefix": request.bullmq_prefix,
    });
    let created = state.connections.create(&user.id, request).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: Some(&created.workspace_id),
            connection_id: Some(&created.id),
            connection_name: Some(&created.name),
            queue_name: None,
            action: "connection.create",
            resource_type: "connection",
            resource_id: Some(&created.id),
            summary: format!("Created connection {}", created.name),
            metadata: Some(metadata),
            source: "web",
        })
        .await;
    Ok(Json(created))
}

pub(crate) async fn list(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
) -> ApiResult<Json<Vec<Connection>>> {
    Ok(Json(state.connections.list(&user.id).await?))
}

pub(crate) async fn list_queues(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
) -> ApiResult<Json<Vec<ConnectionWithQueues>>> {
    Ok(Json(state.connections.list_queues(&user.id).await?))
}

pub(crate) async fn get(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<Option<ConnectionDetails>>> {
    Ok(Json(state.connections.get(&connection_id, &user.id).await?))
}

pub(crate) async fn update(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
    Json(request): Json<UpdateConnection>,
) -> ApiResult<Json<Connection>> {
    let metadata = serde_json::json!({
        "host": request.host,
        "port": request.port,
        "db": request.db,
        "prefix": request.bullmq_prefix,
    });
    let connection = state
        .connections
        .update(&connection_id, &user.id, request)
        .await?;
    state.invalidate_connection(&connection_id).await;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: Some(&connection.workspace_id),
            connection_id: Some(&connection.id),
            connection_name: Some(&connection.name),
            queue_name: None,
            action: "connection.update",
            resource_type: "connection",
            resource_id: Some(&connection.id),
            summary: format!("Updated connection {}", connection.name),
            metadata: Some(metadata),
            source: "web",
        })
        .await;
    Ok(Json(connection))
}

pub(crate) async fn delete(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<u64>> {
    let existing = state
        .connections
        .get(&connection_id, &user.id)
        .await
        .ok()
        .flatten();
    let deleted = state.connections.delete(&connection_id, &user.id).await?;
    let name = existing
        .as_ref()
        .map(|conn| conn.name.as_str())
        .unwrap_or(&connection_id);
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: existing.as_ref().map(|conn| conn.workspace_id.as_str()),
            connection_id: Some(&connection_id),
            connection_name: Some(name),
            queue_name: None,
            action: "connection.delete",
            resource_type: "connection",
            resource_id: Some(&connection_id),
            summary: format!("Deleted connection {}", name),
            metadata: None,
            source: "web",
        })
        .await;
    Ok(Json(deleted))
}

pub(crate) async fn test_redis(Json(request): Json<RedisVersionRequest>) -> ApiResult<Json<bool>> {
    let connection = CreateConnection {
        name: String::new(),
        host: request.host,
        port: request.port,
        username: request.username,
        password: request.password,
        db: Some(request.db),
        bullmq_prefix: None,
        color: None,
        label: None,
        is_tls_enabled: request.is_tls_enabled,
    };
    Ok(Json(
        connection_service::test_redis_connection_service(&connection)
            .await
            .map_err(anyhow::Error::msg)?,
    ))
}

pub(crate) async fn redis_health(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<bool>> {
    state
        .connections
        .authorize(
            &connection_id,
            &user.id,
            bullastrator_storage::models::ConnectionRole::VIEWER,
        )
        .await?;
    Ok(Json(
        connection_service::start_health_check_service(
            &state.get_redis_connection(&connection_id).await?.pool,
        )
        .await?,
    ))
}

pub(crate) async fn redis_version(
    Json(request): Json<RedisVersionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let connection = CreateConnection {
        name: String::new(),
        host: request.host,
        port: request.port,
        username: request.username,
        password: request.password,
        db: Some(request.db),
        bullmq_prefix: None,
        color: None,
        label: None,
        is_tls_enabled: request.is_tls_enabled,
    };
    connection_service::check_redis_version(&connection).await?;
    Ok(Json(serde_json::json!({"supported": true})))
}
