use bullastrator_core::{
    models::job::{
        AddJobModel, JobDetails, JobFilterType, JobSearchResult, JobStatus, QueueJobCounts,
        RetryJobStatus,
    },
    services::{audit_log::AuditEvent, job::JobService},
    state::AppState,
};
use bullastrator_storage::models::ConnectionRole;
use serde_json::Value;
use tauri::{State, command};

async fn user_id(state: &AppState) -> Result<String, String> {
    state
        .users
        .ensure_default_user()
        .await
        .map(|user| user.id)
        .map_err(|error| error.to_string())
}

async fn service(
    state: &AppState,
    connection_id: &str,
    queue_name: &str,
    role: ConnectionRole,
) -> Result<JobService, String> {
    let user = state
        .users
        .ensure_default_user()
        .await
        .map_err(|error| error.to_string())?;
    let redis = state
        .get_redis_connection(connection_id)
        .await
        .map_err(|error| error.to_string())?;
    JobService::for_queue_user(&redis, &state.connections, queue_name, &user.id, role)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_jobs_in_queue(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    status: JobStatus,
    filters: Vec<JobFilterType>,
    cursor: usize,
    limit: usize,
) -> Result<JobSearchResult, String> {
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::VIEWER).await?;
    service
        .get_jobs_in_queue_service(queue_name, status, filters, cursor, limit)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_jobs_by_id(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    job_id: String,
    status: JobStatus,
) -> Result<Option<JobDetails>, String> {
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::VIEWER).await?;
    service
        .get_jobs_by_id_service(queue_name, job_id, status)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_jobs_data(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    job_ids: Vec<String>,
    status: JobStatus,
    start: Option<i32>,
    end: Option<i32>,
    include_failed_reason: Option<bool>,
) -> Result<Vec<Value>, String> {
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::VIEWER).await?;
    service
        .get_job_data(
            queue_name,
            job_ids,
            status,
            start,
            end,
            include_failed_reason.unwrap_or(false),
        )
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_job_logs(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    job_id: String,
) -> Result<Vec<String>, String> {
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::VIEWER).await?;
    service
        .get_job_logs_service(queue_name, job_id)
        .await
        .map_err(|error| error.to_string())
}

#[command]
pub async fn get_job_count_in_queue(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
) -> Result<Vec<QueueJobCounts>, String> {
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::VIEWER).await?;
    let counts = service
        .get_job_count_in_queue_service(vec![&queue_name])
        .await
        .map_err(|error| error.to_string())?;
    Ok(counts)
}

#[command]
pub async fn add_job_to_queue(
    state: State<'_, AppState>,
    connection_id: String,
    queue_name: String,
    jobs: Vec<AddJobModel>,
) -> Result<Vec<String>, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let ids = service
        .add_job_to_queue_service(queue_name.clone(), jobs)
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
            action: "job.add",
            resource_type: "job",
            resource_id: ids.first().map(String::as_str),
            summary: format!("Added {} job(s) to {}", ids.len(), queue_name),
            metadata: Some(serde_json::json!({
                "count": ids.len(),
                "jobIds": ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "desktop",
        })
        .await;
    Ok(ids)
}

#[command]
pub async fn update_job_data(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    job_id: String,
    job_data: Value,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .update_job_data_service(queue_name.clone(), job_id.clone(), job_data)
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
            action: "job.update",
            resource_type: "job",
            resource_id: Some(&job_id),
            summary: format!("Updated job #{} in {}", job_id, queue_name),
            metadata: Some(serde_json::json!({ "jobId": job_id })),
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn retry_failed_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    job_ids: Vec<String>,
    retry_job_status: RetryJobStatus,
) -> Result<Vec<String>, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let results = service
        .retry_failed_jobs_service(queue_name.clone(), job_ids.clone(), &retry_job_status)
        .await
        .map_err(|error| error.to_string())?;
    let retried = results.iter().filter(|r| r.as_str() == "1").count();
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue_name),
            action: "job.retry_selected",
            resource_type: "job",
            resource_id: None,
            summary: format!(
                "Retried {} selected {} job(s) in {}",
                retried,
                retry_job_status.redis_key_suffix(),
                queue_name
            ),
            metadata: Some(serde_json::json!({
                "status": retry_job_status.redis_key_suffix(),
                "count": retried,
                "requestedCount": job_ids.len(),
                "jobIds": job_ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "desktop",
        })
        .await;
    Ok(results)
}

#[command]
pub async fn retry_all_failed_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    retry_job_status: RetryJobStatus,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .retry_all_failed_jobs_service(queue_name.clone(), &retry_job_status)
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
            action: "job.retry_all",
            resource_type: "job",
            resource_id: None,
            summary: format!(
                "{} ({}) in {}",
                result,
                retry_job_status.redis_key_suffix(),
                queue_name
            ),
            metadata: Some(serde_json::json!({
                "status": retry_job_status.redis_key_suffix(),
            })),
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn retry_filtered_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    filters: Vec<JobFilterType>,
    retry_job_status: RetryJobStatus,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .retry_filtered_jobs_service(queue_name.clone(), filters.clone(), &retry_job_status)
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
            action: "job.retry_filtered",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue_name),
            metadata: Some(serde_json::json!({
                "status": retry_job_status.redis_key_suffix(),
                "filters": filters,
            })),
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn promote_filtered_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    filters: Vec<JobFilterType>,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .promote_filtered_jobs_service(queue_name.clone(), filters.clone())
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
            action: "job.promote_filtered",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue_name),
            metadata: Some(serde_json::json!({ "filters": filters })),
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn delete_filtered_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    status: JobStatus,
    filters: Vec<JobFilterType>,
    remove_children: bool,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let status_label = status.redis_key_suffix().to_string();
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .delete_filtered_jobs_service(queue_name.clone(), status, filters.clone(), remove_children)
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
            action: "job.delete_filtered",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue_name),
            metadata: Some(serde_json::json!({
                "status": status_label,
                "filters": filters,
                "removeChildren": remove_children,
            })),
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn promote_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    job_ids: Vec<String>,
) -> Result<Vec<String>, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let results = service
        .promote_jobs_service(queue_name.clone(), job_ids.clone())
        .await
        .map_err(|error| error.to_string())?;
    let promoted = results.iter().filter(|r| r.as_str() == "0").count();
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue_name),
            action: "job.promote_selected",
            resource_type: "job",
            resource_id: None,
            summary: format!("Promoted {} selected job(s) in {}", promoted, queue_name),
            metadata: Some(serde_json::json!({
                "count": promoted,
                "requestedCount": job_ids.len(),
                "jobIds": job_ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "desktop",
        })
        .await;
    Ok(results)
}

#[command]
pub async fn promote_all_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .promote_all_jobs_service(queue_name.clone())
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
            action: "job.promote_all",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue_name),
            metadata: None,
            source: "desktop",
        })
        .await;
    Ok(result)
}

#[command]
pub async fn delete_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    connection_id: String,
    job_ids: Vec<String>,
) -> Result<Vec<String>, String> {
    let user_id = user_id(&state).await?;
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let results = service
        .delete_jobs_service(queue_name.clone(), job_ids.clone(), false)
        .await
        .map_err(|error| error.to_string())?;
    let deleted = results.iter().filter(|r| r.as_str() == "1").count();
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user_id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue_name),
            action: "job.delete_selected",
            resource_type: "job",
            resource_id: None,
            summary: format!("Deleted {} selected job(s) in {}", deleted, queue_name),
            metadata: Some(serde_json::json!({
                "count": deleted,
                "requestedCount": job_ids.len(),
                "jobIds": job_ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "desktop",
        })
        .await;
    Ok(results)
}

#[command]
pub async fn delete_all_jobs(
    state: State<'_, AppState>,
    queue_name: String,
    status: JobStatus,
    connection_id: String,
) -> Result<String, String> {
    let user_id = user_id(&state).await?;
    let status_label = status.redis_key_suffix().to_string();
    let service = service(&state, &connection_id, &queue_name, ConnectionRole::EDITOR).await?;
    let result = service
        .delete_all_jobs_in_state_service(queue_name.clone(), status, false)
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
            action: "job.delete_all",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue_name),
            metadata: Some(serde_json::json!({ "status": status_label })),
            source: "desktop",
        })
        .await;
    Ok(result)
}
