use bullastrator_core::services::audit_log::AuditEvent;
use bullastrator_core::services::queue::{QueueDetails, QueueMetrics, QueueWorker};
use bullastrator_core::state::AppState;
use bullastrator_storage::models::{ConnectionWithQueues, Queue};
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
pub async fn sync_all_queue_names(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), String> {
    let user_id = user_id(&state).await?;
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    let queues = service
        .sync_queues(&user_id)
        .await
        .map_err(|error| error.to_string())?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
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
            source: "desktop",
        })
        .await;
    Ok(())
}

#[command]
pub async fn get_all_queues_by_connection(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<Vec<Queue>, String> {
    let user_id = user_id(&state).await?;
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    service
        .list_queues(&user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_all_queues_by_workspace(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionWithQueues>, String> {
    let user_id = user_id(&state).await?;
    state
        .connections
        .list_queues(&user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn pause_queue(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    should_pause: bool,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    let result = service
        .pause_queue_service(&queue_name, should_pause, &user_id)
        .await
        .map_err(|error| error.to_string())?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue_name),
            action: if should_pause {
                "queue.pause"
            } else {
                "queue.resume"
            },
            resource_type: "queue",
            resource_id: Some(&queue_name),
            summary: format!(
                "{} queue {}",
                if should_pause { "Paused" } else { "Resumed" },
                queue_name
            ),
            metadata: Some(serde_json::json!({ "paused": should_pause })),
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn obliterate_queue(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    force: Option<bool>,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let force = force.unwrap_or(false);
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    service
        .obliterate_queue_service(&queue_name, force, &user_id)
        .await
        .map_err(|error| error.to_string())?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue_name),
            action: "queue.obliterate",
            resource_type: "queue",
            resource_id: Some(&queue_name),
            summary: format!(
                "Obliterated queue {}{}",
                queue_name,
                if force { " (forced)" } else { "" }
            ),
            metadata: Some(serde_json::json!({ "force": force })),
            source: "desktop",
        })
        .await;
    Ok(format!("Obliterated queue {queue_name}"))
}

#[command]
pub async fn get_queue_details(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
) -> Result<QueueDetails, String> {
    let user_id = user_id(&state).await?;
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    service
        .get_queue_details_service(&queue_name, &user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_queue_workers(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
) -> Result<Vec<QueueWorker>, String> {
    let user_id = user_id(&state).await?;
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    service
        .get_queue_workers_service(&queue_name, &user_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_queue_metrics(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    range_minutes: Option<u64>,
) -> Result<QueueMetrics, String> {
    let user_id = user_id(&state).await?;
    let service = state
        .get_queue_service(&connection_id)
        .await
        .map_err(|error| error.to_string())?;
    service
        .get_queue_metrics_service(&queue_name, range_minutes.unwrap_or(60), &user_id)
        .await
        .map_err(|error| error.to_string())
}
