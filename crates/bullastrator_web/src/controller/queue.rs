use crate::{
    controller::ApiResult,
    models::{
        queue::{ObliterateRequest, PauseRequest},
        user::AuthenticatedUser,
    },
};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use bullastrator_core::{
    services::{
        audit_log::AuditEvent,
        queue::{QueueDetails, QueueMetrics, QueueWorker},
    },
    state::AppState,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct MetricsQuery {
    range: Option<u64>,
}

pub(crate) async fn sync_queues(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<Vec<String>>> {
    let queue_service = state.get_queue_service(&connection_id).await?;

    let queues = queue_service.sync_queues(&user.id).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: None,
            action: "queue.sync",
            resource_type: "queue",
            resource_id: None,
            summary: format!("Synced {} queue(s)", queues.len()),
            metadata: Some(serde_json::json!({ "discoveredCount": queues.len() })),
            source: "web",
        })
        .await;
    Ok(Json(queues))
}

pub(crate) async fn queue_details(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
) -> ApiResult<Json<QueueDetails>> {
    let queue_service = state.get_queue_service(&connection_id).await?;

    Ok(Json(
        queue_service
            .get_queue_details_service(&queue, &user.id)
            .await?,
    ))
}

pub(crate) async fn queue_workers(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
) -> ApiResult<Json<Vec<QueueWorker>>> {
    let queue_service = state.get_queue_service(&connection_id).await?;

    Ok(Json(
        queue_service
            .get_queue_workers_service(&queue, &user.id)
            .await?,
    ))
}

pub(crate) async fn queue_metrics(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Query(query): Query<MetricsQuery>,
) -> ApiResult<Json<QueueMetrics>> {
    let queue_service = state.get_queue_service(&connection_id).await?;

    Ok(Json(
        queue_service
            .get_queue_metrics_service(&queue, query.range.unwrap_or(60), &user.id)
            .await?,
    ))
}

pub(crate) async fn pause_queue(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(request): Json<PauseRequest>,
) -> ApiResult<Json<String>> {
    let queue_service = state.get_queue_service(&connection_id).await?;

    let result = queue_service
        .pause_queue_service(&queue, request.paused, &user.id)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: if request.paused {
                "queue.pause"
            } else {
                "queue.resume"
            },
            resource_type: "queue",
            resource_id: Some(&queue),
            summary: format!(
                "{} queue {}",
                if request.paused { "Paused" } else { "Resumed" },
                queue
            ),
            metadata: Some(serde_json::json!({ "paused": request.paused })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn obliterate_queue(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(request): Json<ObliterateRequest>,
) -> ApiResult<Json<String>> {
    let queue_service = state.get_queue_service(&connection_id).await?;

    queue_service
        .obliterate_queue_service(&queue, request.force, &user.id)
        .await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: "queue.obliterate",
            resource_type: "queue",
            resource_id: Some(&queue),
            summary: format!(
                "Obliterated queue {}{}",
                queue,
                if request.force { " (forced)" } else { "" }
            ),
            metadata: Some(serde_json::json!({ "force": request.force })),
            source: "web",
        })
        .await;
    Ok(Json(format!("Obliterated queue {queue}")))
}
