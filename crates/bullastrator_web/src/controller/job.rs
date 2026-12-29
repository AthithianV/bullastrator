use crate::models::user::AuthenticatedUser;
use crate::{
    controller::ApiResult,
    models::job::{
        DeleteFilteredRequest, DeleteJobsRequest, DeleteStateRequest, JobCountsRequest,
        JobDataRequest, JobIdsRequest, JobSearchRequest, JobStatusQuery, PromoteFilteredRequest,
        RetryAllRequest, RetryFilteredRequest, RetryJobsRequest, UpdateJobRequest,
    },
};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use bullastrator_core::{
    models::job::{AddJobModel, JobSearchResult},
    services::{audit_log::AuditEvent, job::JobService},
    state::AppState,
};
use bullastrator_storage::models::ConnectionRole;

pub(crate) async fn list_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Query(query): Query<JobSearchRequest>,
) -> ApiResult<Json<JobSearchResult>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::VIEWER,
    )
    .await?;
    Ok(Json(
        s.get_jobs_in_queue_service(
            queue,
            query.status,
            query.filters,
            query.cursor.unwrap_or(0),
            query.limit.unwrap_or(50),
        )
        .await?,
    ))
}

pub(crate) async fn get_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue, job_id)): Path<(String, String, String)>,
    Query(query): Query<JobStatusQuery>,
) -> ApiResult<Json<Option<bullastrator_core::models::job::JobDetails>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::VIEWER,
    )
    .await?;
    Ok(Json(
        s.get_jobs_by_id_service(queue, job_id, query.status)
            .await?,
    ))
}

pub(crate) async fn job_logs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue, job_id)): Path<(String, String, String)>,
) -> ApiResult<Json<Vec<String>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::VIEWER,
    )
    .await?;
    Ok(Json(s.get_job_logs_service(queue, job_id).await?))
}

pub(crate) async fn add_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(jobs): Json<Vec<AddJobModel>>,
) -> ApiResult<Json<Vec<String>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let ids = s.add_job_to_queue_service(queue.clone(), jobs).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: "job.add",
            resource_type: "job",
            resource_id: ids.first().map(String::as_str),
            summary: format!("Added {} job(s) to {}", ids.len(), queue),
            metadata: Some(serde_json::json!({
                "count": ids.len(),
                "jobIds": ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "web",
        })
        .await;
    Ok(Json(ids))
}

pub(crate) async fn job_data(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<JobDataRequest>,
) -> ApiResult<Json<Vec<serde_json::Value>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::VIEWER,
    )
    .await?;
    Ok(Json(
        s.get_job_data(
            queue,
            r.job_ids,
            r.status,
            r.start,
            r.end,
            r.include_failed_reason,
        )
        .await?,
    ))
}

pub(crate) async fn job_counts(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, _queue)): Path<(String, String)>,
    Json(r): Json<JobCountsRequest>,
) -> ApiResult<Json<Vec<bullastrator_core::models::job::QueueJobCounts>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_user(
        &redis_connection,
        &state.connections,
        &user.id,
        ConnectionRole::VIEWER,
    )
    .await?;
    let mut allowed_names = Vec::new();
    for name in &r.queue_names {
        if state
            .connections
            .authorize_queue(&connection_id, name, &user.id, ConnectionRole::VIEWER)
            .await
            .is_ok()
        {
            allowed_names.push(name.as_str());
        }
    }
    if allowed_names.is_empty() {
        return Ok(Json(vec![]));
    }
    Ok(Json(s.get_job_count_in_queue_service(allowed_names).await?))
}

pub(crate) async fn update_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<UpdateJobRequest>,
) -> ApiResult<Json<String>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s
        .update_job_data_service(queue.clone(), r.job_id.clone(), r.data)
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
            action: "job.update",
            resource_type: "job",
            resource_id: Some(&r.job_id),
            summary: format!("Updated job #{} in {}", r.job_id, queue),
            metadata: Some(serde_json::json!({ "jobId": r.job_id })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn retry_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<RetryJobsRequest>,
) -> ApiResult<Json<Vec<String>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let results = s
        .retry_failed_jobs_service(queue.clone(), r.job_ids.clone(), &r.status)
        .await?;
    let retried = results.iter().filter(|res| res.as_str() == "1").count();
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: "job.retry_selected",
            resource_type: "job",
            resource_id: None,
            summary: format!(
                "Retried {} selected {} job(s) in {}",
                retried,
                r.status.redis_key_suffix(),
                queue
            ),
            metadata: Some(serde_json::json!({
                "status": r.status.redis_key_suffix(),
                "count": retried,
                "requestedCount": r.job_ids.len(),
                "jobIds": r.job_ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "web",
        })
        .await;
    Ok(Json(results))
}

pub(crate) async fn promote_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<JobIdsRequest>,
) -> ApiResult<Json<Vec<String>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let results = s
        .promote_jobs_service(queue.clone(), r.job_ids.clone())
        .await?;
    let promoted = results.iter().filter(|res| res.as_str() == "0").count();
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: "job.promote_selected",
            resource_type: "job",
            resource_id: None,
            summary: format!("Promoted {} selected job(s) in {}", promoted, queue),
            metadata: Some(serde_json::json!({
                "count": promoted,
                "requestedCount": r.job_ids.len(),
                "jobIds": r.job_ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "web",
        })
        .await;
    Ok(Json(results))
}

pub(crate) async fn delete_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<DeleteJobsRequest>,
) -> ApiResult<Json<Vec<String>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let results = s
        .delete_jobs_service(queue.clone(), r.job_ids.clone(), r.remove_children)
        .await?;
    let deleted = results.iter().filter(|res| res.as_str() == "1").count();
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: "job.delete_selected",
            resource_type: "job",
            resource_id: None,
            summary: format!("Deleted {} selected job(s) in {}", deleted, queue),
            metadata: Some(serde_json::json!({
                "count": deleted,
                "requestedCount": r.job_ids.len(),
                "removeChildren": r.remove_children,
                "jobIds": r.job_ids.iter().take(20).collect::<Vec<_>>(),
            })),
            source: "web",
        })
        .await;
    Ok(Json(results))
}

pub(crate) async fn retry_all(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<RetryAllRequest>,
) -> ApiResult<Json<String>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s
        .retry_all_failed_jobs_service(queue.clone(), &r.status)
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
            action: "job.retry_all",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} ({}) in {}", result, r.status.redis_key_suffix(), queue),
            metadata: Some(serde_json::json!({ "status": r.status.redis_key_suffix() })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn retry_filtered(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<RetryFilteredRequest>,
) -> ApiResult<Json<String>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s
        .retry_filtered_jobs_service(queue.clone(), r.filters.clone(), &r.status)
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
            action: "job.retry_filtered",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue),
            metadata: Some(serde_json::json!({
                "status": r.status.redis_key_suffix(),
                "filters": r.filters,
            })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn promote_filtered(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<PromoteFilteredRequest>,
) -> ApiResult<Json<String>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s
        .promote_filtered_jobs_service(queue.clone(), r.filters.clone())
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
            action: "job.promote_filtered",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue),
            metadata: Some(serde_json::json!({ "filters": r.filters })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn delete_filtered(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<DeleteFilteredRequest>,
) -> ApiResult<Json<String>> {
    let status_label = r.state.redis_key_suffix().to_string();
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s
        .delete_filtered_jobs_service(queue.clone(), r.state, r.filters.clone(), r.remove_children)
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
            action: "job.delete_filtered",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue),
            metadata: Some(serde_json::json!({
                "status": status_label,
                "filters": r.filters,
                "removeChildren": r.remove_children,
            })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn promote_all(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
) -> ApiResult<Json<String>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s.promote_all_jobs_service(queue.clone()).await?;
    state
        .audit_logs
        .record(AuditEvent {
            user_id: &user.id,
            user_email: None,
            workspace_id: None,
            connection_id: Some(&connection_id),
            connection_name: None,
            queue_name: Some(&queue),
            action: "job.promote_all",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue),
            metadata: None,
            source: "web",
        })
        .await;
    Ok(Json(result))
}

pub(crate) async fn delete_state(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue)): Path<(String, String)>,
    Json(r): Json<DeleteStateRequest>,
) -> ApiResult<Json<String>> {
    let status_label = r.state.redis_key_suffix().to_string();
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_queue_user(
        &redis_connection,
        &state.connections,
        &queue,
        &user.id,
        ConnectionRole::EDITOR,
    )
    .await?;
    let result = s
        .delete_all_jobs_in_state_service(queue.clone(), r.state, r.remove_children)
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
            action: "job.delete_all",
            resource_type: "job",
            resource_id: None,
            summary: format!("{} in {}", result, queue),
            metadata: Some(serde_json::json!({
                "status": status_label,
                "removeChildren": r.remove_children,
            })),
            source: "web",
        })
        .await;
    Ok(Json(result))
}
