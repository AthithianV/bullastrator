use anyhow::{Context, Result};
use deadpool_redis::Connection;
use redis::{AsyncCommands, Script};
use serde_json::{Value, to_string};
use std::collections::{HashMap, HashSet};

use crate::bull_drivers::bullmq_driver_v5::BullmqV5Driver;
use crate::bull_drivers::driver_registry::BullmqDriver;
use crate::models::job::{
    AddJobModel, Job, JobDataResponse, JobDetails, JobFilterType, JobSearchResult, JobStatus,
    QueueJobCounts, RetryJobStatus, TimeOperator,
};
use crate::services::RedisConnection;
use crate::services::connection::ConnectionService;
use bullastrator_storage::models::ConnectionRole;

#[derive(Debug, Default, PartialEq)]
pub struct ParsedJobFilters {
    pub exact_job_id: Option<String>,
    pub exclude_job_id: Option<String>,
    pub data_kw: String,
    pub data_negate: bool,
    pub reason_kw: String,
    pub reason_negate: bool,
    pub timestamp_value: Option<i64>,
    pub timestamp_op: TimeOperator,
}

impl ParsedJobFilters {
    pub fn from_filters(filters: &[JobFilterType]) -> Self {
        let mut parsed = Self::default();
        for filter in filters {
            match filter {
                JobFilterType::JobId { value, negate } => {
                    if !value.is_empty() {
                        if *negate {
                            parsed.exclude_job_id = Some(value.clone());
                        } else {
                            parsed.exact_job_id = Some(value.clone());
                        }
                    }
                }
                JobFilterType::Keyword { value, negate } => {
                    if !value.is_empty() {
                        parsed.data_kw = value.clone();
                        parsed.data_negate = *negate;
                    }
                }
                JobFilterType::FailedReason { value, negate } => {
                    if !value.is_empty() {
                        parsed.reason_kw = value.clone();
                        parsed.reason_negate = *negate;
                    }
                }
                JobFilterType::Timestamp { value, operator } => {
                    parsed.timestamp_value = Some(*value);
                    parsed.timestamp_op = *operator;
                }
            }
        }
        parsed
    }

    pub fn has_any_filter(&self) -> bool {
        self.exact_job_id.is_some()
            || self.exclude_job_id.is_some()
            || !self.data_kw.is_empty()
            || !self.reason_kw.is_empty()
            || self.timestamp_value.is_some()
    }

    pub fn matches_job_fields(
        &self,
        id: &str,
        data: Option<&str>,
        failed_reason: Option<&str>,
        timestamp: Option<i64>,
    ) -> bool {
        if self.exclude_job_id.as_deref() == Some(id) {
            return false;
        }

        if let Some(ts_value) = self.timestamp_value {
            let Some(job_ts) = timestamp else {
                return false;
            };
            match self.timestamp_op {
                TimeOperator::Gte => {
                    if job_ts < ts_value {
                        return false;
                    }
                }
                TimeOperator::Lte => {
                    if job_ts > ts_value {
                        return false;
                    }
                }
            }
        }

        if !self.reason_kw.is_empty() {
            let found = failed_reason.is_some_and(|value| value.contains(&self.reason_kw));
            if self.reason_negate == found {
                return false;
            }
        }

        if !self.data_kw.is_empty() {
            let found = data.is_some_and(|value| value.contains(&self.data_kw));
            if self.data_negate == found {
                return false;
            }
        }

        true
    }
}

const MAX_SEARCH_BATCH_SIZE: usize = 500;
const MAX_SEARCH_MATCH_LIMIT: usize = 250;

pub fn clamp_search_match_limit(limit: usize) -> usize {
    if limit == 0 {
        50
    } else {
        limit.clamp(1, MAX_SEARCH_MATCH_LIMIT)
    }
}

pub struct JobService {
    connection_pool: RedisConnection,
    prefix: String,
    bull_driver: &'static BullmqV5Driver,
}

impl JobService {
    pub fn new(connection_pool: &RedisConnection) -> Self {
        Self {
            connection_pool: connection_pool.clone(),
            prefix: connection_pool.prefix.clone(),
            bull_driver: &BullmqV5Driver,
        }
    }

    pub async fn authorize(
        &self,
        connections: &ConnectionService,
        user_id: &str,
        role: ConnectionRole,
    ) -> Result<()> {
        connections
            .authorize(&self.connection_pool.connection_id, user_id, role)
            .await
            .map(|_| ())
    }

    pub async fn for_user(
        connection_pool: &RedisConnection,
        connections: &ConnectionService,
        user_id: &str,
        role: ConnectionRole,
    ) -> Result<Self> {
        let service = Self::new(connection_pool);
        service.authorize(connections, user_id, role).await?;
        Ok(service)
    }

    pub async fn for_queue_user(
        connection_pool: &RedisConnection,
        connections: &ConnectionService,
        queue_name: &str,
        user_id: &str,
        role: ConnectionRole,
    ) -> Result<Self> {
        let service = Self::new(connection_pool);
        connections
            .authorize_queue(&connection_pool.connection_id, queue_name, user_id, role)
            .await?;
        Ok(service)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn get_jobs_in_queue_service(
        &self,
        queue_name: String,
        status: JobStatus,
        filters: Vec<JobFilterType>,
        cursor: usize,
        limit: usize,
    ) -> Result<JobSearchResult> {
        if !filters.is_empty() {
            let jobs = self
                .search_jobs_in_queue_service(queue_name, status, filters, cursor, limit)
                .await?;

            Ok(jobs)
        } else {
            let mut conn = self
                .connection_pool
                .pool
                .get()
                .await
                .context("Connection failed")?;
            let status_suffix = status.redis_key_suffix();
            let (range_cmd, count_cmd) = match status {
                JobStatus::Wait | JobStatus::Active | JobStatus::Paused => ("LRANGE", "LLEN"),
                JobStatus::Completed | JobStatus::Failed => ("ZREVRANGE", "ZCARD"),
                JobStatus::Delayed | JobStatus::Prioritized => ("ZRANGE", "ZCARD"),
            };
            let (script_content, key_gen) = self.bull_driver.get();
            let key = key_gen(&self.prefix, &queue_name, status_suffix);
            let limit = clamp_search_match_limit(limit);
            let start = cursor;
            let end = cursor.saturating_add(limit).saturating_sub(1);
            type RawJobsResponse = (usize, Vec<(String, Vec<Option<String>>)>);
            let (total_count, raw_jobs): RawJobsResponse = Script::new(script_content)
                .key(key)
                .arg(range_cmd)
                .arg(count_cmd)
                .arg(start)
                .arg(end)
                .arg(format!("{}:{}:", self.prefix, queue_name))
                .invoke_async(&mut *conn)
                .await?;
            let jobs = raw_jobs
                .into_iter()
                .filter_map(|(id, fields)| {
                    (!fields.is_empty()).then(|| Job::from_hmget_values(id, &fields))
                })
                .collect::<Vec<_>>();
            let scanned_count = start + jobs.len();
            Ok(JobSearchResult {
                jobs,
                next_cursor: scanned_count,
                has_more: scanned_count < total_count,
                scanned_count,
            })
        }
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn get_job_logs_service(
        &self,
        queue_name: String,
        job_id: String,
    ) -> Result<Vec<String>> {
        let queue = self.connection_pool.queue(&queue_name).await?;
        let (logs, _) = queue.get_job_logs(&job_id, 0, -1, false).await?;
        Ok(logs)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn check_if_job_exists_in_a_status(
        &self,
        prefix: &str,
        queue_name: &str,
        job_id: &str,
        status: JobStatus,
        redis_conn: &mut Connection,
    ) -> Result<bool> {
        let status_key = format!("{}:{}:{}", prefix, queue_name, status.redis_key_suffix());

        let is_in_state = match status {
            JobStatus::Completed
            | JobStatus::Failed
            | JobStatus::Delayed
            | JobStatus::Prioritized => {
                // zscore returns a double (f64) if the member exists
                let z_exists: Option<f64> = redis_conn.zscore(&status_key, job_id).await.ok();

                // sismember returns a 0 or 1 (bool)
                let s_exists: bool = redis_conn
                    .sismember(&status_key, job_id)
                    .await
                    .unwrap_or(false);

                z_exists.is_some() || s_exists
            }
            _ => {
                let list_pos: Option<i64> = redis_conn
                    .lpos(&status_key, job_id, Default::default())
                    .await?;
                list_pos.is_some()
            }
        };

        Ok(is_in_state)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn get_jobs_by_id_service(
        &self,
        queue_name: String,
        job_id: String,
        status: JobStatus,
    ) -> Result<Option<JobDetails>> {
        let queue = self.connection_pool.queue(&queue_name).await?;
        let Some(job) = queue.get_job(&job_id).await? else {
            return Ok(None);
        };
        let actual_state = queue.get_job_state(&job_id).await?;
        let requested_state = match status {
            JobStatus::Wait | JobStatus::Paused => "wait",
            JobStatus::Active => "active",
            JobStatus::Completed => "completed",
            JobStatus::Failed => "failed",
            JobStatus::Delayed => "delayed",
            JobStatus::Prioritized => "prioritized",
        };
        if actual_state.to_string() != requested_state {
            return Ok(None);
        }
        let opts = serde_json::from_value(serde_json::to_value(job.opts())?)?;
        let return_value =
            serde_json::from_str(job.returnvalue()).unwrap_or(serde_json::Value::Null);
        let raw_job = serde_json::to_value(&job)?;
        let stacktrace_value = raw_job
            .get("stacktrace")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        let stacktrace = if stacktrace_value.is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(stacktrace_value)
                .unwrap_or_else(|_| vec![stacktrace_value.to_string()])
        };
        Ok(Some(JobDetails {
            id: job.id().to_string(),
            name: job.name().to_string(),
            data: job.data().clone(),
            return_value: return_value.clone(),
            opts,
            progress: serde_json::to_value(job.progress())?,
            attempts_made: job.attempts_made(),
            timestamp: job.timestamp(),
            delay: job.delay(),
            finished_on: job.finished_on(),
            processed_on: job.processed_on(),
            returnvalue: Some(return_value),
            failed_reason: (!job.failed_reason().is_empty())
                .then(|| job.failed_reason().to_string()),
            stacktrace,
        }))
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn get_job_data(
        &self,
        queue_name: String,
        job_ids: Vec<String>,
        status: JobStatus,
        start_opt: Option<i32>,
        end_opt: Option<i32>,
        include_failed_reason: bool,
    ) -> Result<Vec<serde_json::Value>> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let prefix = &self.prefix;

        let (range_cmd, count_cmd) = match status {
            JobStatus::Wait | JobStatus::Active | JobStatus::Paused => ("LRANGE", "LLEN"),
            JobStatus::Completed | JobStatus::Failed => ("ZREVRANGE", "ZCARD"),
            JobStatus::Delayed | JobStatus::Prioritized => ("ZRANGE", "ZCARD"),
        };

        let start = start_opt.unwrap_or(0);
        let end = end_opt.unwrap_or(start + 99);

        let (script_content, key_gen) = self.bull_driver.get_job_data();

        let state_key = key_gen(prefix, &queue_name, status.redis_key_suffix());

        let job_key_prefix = format!("{}:{}:", prefix, queue_name);

        let script = Script::new(script_content);

        let include_failed_reason_arg = if include_failed_reason { "1" } else { "0" };

        let mut all_jobs: Vec<serde_json::Value> = Vec::new();

        // ============================================================
        // SELECTED JOBS
        // ============================================================

        if !job_ids.is_empty() {
            for chunk in job_ids.chunks(100) {
                let mut invocation = script.prepare_invoke();

                invocation.key(&state_key);

                invocation.arg(range_cmd);
                invocation.arg(count_cmd);
                invocation.arg(start);
                invocation.arg(end);
                invocation.arg(&job_key_prefix);
                invocation.arg(include_failed_reason_arg);

                for id in chunk {
                    invocation.arg(id);
                }

                let json: String = invocation
                    .invoke_async(&mut *redis_conn)
                    .await
                    .context("Failed to execute job data script")?;

                let response: JobDataResponse = serde_json::from_str(&json)
                    .context("Invalid JSON returned from Redis script")?;

                all_jobs.extend(merge_job_data_response(response, include_failed_reason)?);
            }
        }
        // ============================================================
        // RANGE
        // ============================================================
        else {
            let mut current_start = start;

            while current_start <= end {
                let current_end = std::cmp::min(current_start + 99, end);

                let mut invocation = script.prepare_invoke();

                invocation.key(&state_key);

                invocation.arg(range_cmd);
                invocation.arg(count_cmd);
                invocation.arg(current_start);
                invocation.arg(current_end);
                invocation.arg(&job_key_prefix);
                invocation.arg(include_failed_reason_arg);

                let json: String = invocation
                    .invoke_async(&mut *redis_conn)
                    .await
                    .context("Failed to execute job data script")?;

                let response: JobDataResponse = serde_json::from_str(&json)
                    .context("Invalid JSON returned from Redis script")?;

                all_jobs.extend(merge_job_data_response(response, include_failed_reason)?);

                current_start = current_end + 1;
            }
        }

        Ok(all_jobs)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn search_jobs_in_queue_service(
        &self,
        queue_name: String,
        status: JobStatus,
        filters: Vec<JobFilterType>,
        cursor: usize,
        limit: usize,
    ) -> Result<JobSearchResult> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let prefix = &self.prefix;
        let job_prefix = format!("{}:{}:", prefix, queue_name);

        let parsed = ParsedJobFilters::from_filters(&filters);

        // --- 1. DIRECT ID LOOKUP (Fast Path) ---
        if let Some(target_id) = parsed.exact_job_id.as_deref() {
            let job_key = format!("{}:{}:{}", prefix, queue_name, target_id);

            let is_in_state = self
                .check_if_job_exists_in_a_status(
                    prefix,
                    &queue_name,
                    target_id,
                    status,
                    &mut redis_conn,
                )
                .await?;

            let map: HashMap<String, String> = redis_conn.hgetall(&job_key).await?;
            let job_ts = map.get("timestamp").and_then(|s| s.parse::<i64>().ok());

            if map.is_empty()
                || !is_in_state
                || !parsed.matches_job_fields(
                    target_id,
                    map.get("data").map(String::as_str),
                    map.get("failedReason").map(String::as_str),
                    job_ts,
                )
            {
                return Ok(JobSearchResult {
                    jobs: vec![],
                    next_cursor: 0,
                    has_more: false,
                    scanned_count: 0,
                });
            }

            return Ok(JobSearchResult {
                jobs: vec![Job::from_map(target_id.to_string(), &map)],
                next_cursor: 0,
                has_more: false,
                scanned_count: 1,
            });
        }

        let is_zset = match status {
            JobStatus::Wait | JobStatus::Active | JobStatus::Paused => "0",
            _ => "1",
        };

        // --- 2. SCANNING LOGIC ---
        let mut matches = Vec::new();

        // SAFE BATCH SIZE: Never exceeds 500 to avoid blocking Redis;
        // `limit` directly controls the Lua match limit (clamped to 1..=250).
        let batch_size = MAX_SEARCH_BATCH_SIZE;
        let match_limit = clamp_search_match_limit(limit);
        let start = cursor;
        let end = start + batch_size - 1;

        let (script_content, key_gen) = self.bull_driver.search();

        let script = Script::new(script_content);
        let key = key_gen(prefix, &queue_name, status);

        // A. Execute Lua Script
        // This returns ONLY the IDs that matched our criteria
        let result: Vec<redis::Value> = script
            .key(&key)
            .arg(is_zset)
            .arg(start)
            .arg(end)
            .arg(&job_prefix)
            .arg(&parsed.data_kw)
            .arg(&parsed.reason_kw)
            .arg(if parsed.data_negate { "1" } else { "0" })
            .arg(if parsed.reason_negate { "1" } else { "0" })
            .arg(parsed.exclude_job_id.as_deref().unwrap_or(""))
            .arg(
                parsed
                    .timestamp_value
                    .map(|ts| ts.to_string())
                    .unwrap_or_default(),
            )
            .arg(parsed.timestamp_op.as_str())
            .arg(match_limit)
            .invoke_async(&mut redis_conn)
            .await?;

        // Parse the complex return from Lua
        let matched_ids: Vec<String> = redis::from_redis_value(&result[0])?;
        let actual_scanned_count: usize = redis::from_redis_value(&result[1])?;

        if !matched_ids.is_empty() {
            let mut pipe = redis::pipe();
            for job_id in &matched_ids {
                let job_key = format!("{}{}", job_prefix, job_id);
                pipe.cmd("HGETALL").arg(job_key);
            }

            let job_maps: Vec<HashMap<String, String>> = pipe.query_async(&mut redis_conn).await?;

            for (id, map) in matched_ids.into_iter().zip(job_maps.into_iter()) {
                if !map.is_empty() {
                    matches.push(Job::from_map(id, &map));
                }
            }
        }

        let next_cursor = cursor + actual_scanned_count;

        let hit_match_limit = matches.len() >= match_limit;
        let exhausted_batch = actual_scanned_count == batch_size;
        let has_more = hit_match_limit || exhausted_batch;

        Ok(JobSearchResult {
            jobs: matches,
            next_cursor,
            has_more,
            scanned_count: actual_scanned_count,
        })
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn get_job_count_in_queue_service(
        &self,
        queue_names: Vec<&str>,
    ) -> Result<Vec<QueueJobCounts>> {
        let prefix = &self.prefix;

        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let script_content = self.bull_driver.get_counts();

        let script = Script::new(script_content);

        let mut all_counts = Vec::with_capacity(queue_names.len());

        // Batch in chunks of 100
        for chunk in queue_names.chunks(100) {
            let chunk_vec: Vec<&str> = chunk.to_vec();

            let mut invocation = script.prepare_invoke();

            invocation.key(prefix);

            // 4. Pass the queue names to the ARGV table in Lua
            // Your Lua script uses ARGV to loop and identify the queue names
            for name in &chunk_vec {
                invocation.arg(name);
            }

            // Execute this specific batch
            let raw_data: Vec<Vec<redis::Value>> =
                invocation
                    .invoke_async(&mut redis_conn)
                    .await
                    .context("Lua script execution failed for batch")?;

            // Map and append to our main result vector
            let chunk_results = raw_data
                .into_iter()
                // The script returns the queue name plus eight counters.
                .filter(|row| row.len() >= 9)
                .map(|row| {
                    let wait: i64 = redis::from_redis_value(&row[1]).unwrap_or(0);
                    let active: i64 = redis::from_redis_value(&row[2]).unwrap_or(0);
                    let completed: i64 = redis::from_redis_value(&row[3]).unwrap_or(0);
                    let failed: i64 = redis::from_redis_value(&row[4]).unwrap_or(0);
                    let delayed: i64 = redis::from_redis_value(&row[5]).unwrap_or(0);
                    let paused: i64 = redis::from_redis_value(&row[6]).unwrap_or(0);
                    let prioritized: i64 = redis::from_redis_value(&row[7]).unwrap_or(0);
                    let is_paused: i64 = redis::from_redis_value(&row[8]).unwrap_or(0);

                    // Sum them up here
                    let total = wait + active + completed + failed + delayed + paused;

                    QueueJobCounts {
                        queue_name: redis::from_redis_value(&row[0])
                            .unwrap_or_else(|_| "unknown".to_string()),
                        wait,
                        active,
                        completed,
                        failed,
                        delayed,
                        paused,
                        prioritized,
                        is_paused: is_paused != 0,
                        total,
                    }
                });

            all_counts.extend(chunk_results);
        }

        Ok(all_counts)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn add_job_to_queue_service(
        &self,
        queue_name: String,
        jobs: Vec<AddJobModel>,
    ) -> Result<Vec<String>> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        if jobs.is_empty() {
            return Ok(Vec::new());
        }

        let first_job_opts = &jobs[0].opts;
        let (script_content, key_gen) = if first_job_opts.delay.unwrap_or(0) > 0 {
            self.bull_driver.add_delayed()
        } else if first_job_opts.priority.unwrap_or(0) > 0 {
            self.bull_driver.add_prioritized()
        } else {
            self.bull_driver.add()
        };
        let keys = key_gen(&self.prefix, &queue_name);

        let script = Script::new(script_content);
        let mut all_job_ids = Vec::with_capacity(jobs.len());

        for chunk in jobs.chunks(200) {
            let mut pipe = redis::pipe();

            for job in chunk {
                let args = self.bull_driver.add_job_args(
                    &self.prefix,
                    &queue_name,
                    &job.name,
                    &job.data,
                    &job.opts,
                )?;

                let mut invocation = script.prepare_invoke();
                for key in &keys {
                    invocation.key(key);
                }
                for arg in &args {
                    invocation.arg(arg);
                }

                pipe.invoke_script(&invocation);
            }

            // Execute the chunk with cached SCRIPT LOAD + single NOSCRIPT retry
            let results: Vec<String> = self
                .query_script_pipe(&mut redis_conn, &script, &pipe)
                .await?;
            all_job_ids.extend(results);
        }

        Ok(all_job_ids)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn update_job_data_service(
        &self,
        queue_name: String,
        job_id: String,
        job_data: Value,
    ) -> Result<String> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let (script_content, key_gen) = self.bull_driver.update();
        let script = Script::new(script_content);

        let key = key_gen(&self.prefix, &queue_name, &job_id);

        // 2. Serialize Data and Options
        let data_json = to_string(&job_data).unwrap_or("{}".to_string());

        // 3. Invoke the Script
        let result: String = script
            .key(key)
            .arg(data_json)
            .invoke_async(&mut redis_conn)
            .await?;

        Ok(result)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn retry_failed_jobs_service(
        &self,
        queue_name: String,
        job_ids: Vec<String>,
        retry_job_status: &RetryJobStatus,
    ) -> Result<Vec<String>> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let (script_content, key_gen, arg_gen) = match retry_job_status {
            RetryJobStatus::Completed => self.bull_driver.reprocess(),
            RetryJobStatus::Failed => self.bull_driver.retry(),
        };

        let script = Script::new(script_content);

        let mut all_results = Vec::with_capacity(job_ids.len());

        // 1. Chunk the retries (300 is a safe middle ground)
        for chunk in job_ids.chunks(300) {
            let mut pipe = redis::pipe();

            for job_id in chunk {
                let keys = key_gen(&self.prefix, &queue_name, job_id);
                let args = arg_gen(job_id);

                let mut invocation = script.prepare_invoke();

                // Define KEYS
                for key in &keys {
                    invocation.key(key);
                }

                // Define ARGV
                for arg in &args {
                    invocation.arg(arg);
                }

                pipe.invoke_script(&invocation);
            }

            // 2. Execute chunk and map result
            // BullMQ scripts usually return 1 for success or a negative code for failure
            let chunk_results: Vec<i64> = self
                .query_script_pipe(&mut redis_conn, &script, &pipe)
                .await?;
            all_results.extend(chunk_results.iter().map(|r| r.to_string()));
        }

        Ok(all_results)
    }

    async fn collect_matching_job_ids(
        &self,
        queue_name: &str,
        status: JobStatus,
        filters: &[JobFilterType],
    ) -> Result<Vec<String>> {
        if filters.is_empty() {
            anyhow::bail!("At least one filter is required for filtered bulk actions");
        }

        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let prefix = &self.prefix;
        let job_prefix = format!("{}:{}:", prefix, queue_name);

        let parsed = ParsedJobFilters::from_filters(filters);

        if !parsed.has_any_filter() {
            anyhow::bail!("At least one non-empty filter is required for filtered bulk actions");
        }

        // Fast path: direct JobId lookup (also validates accompanying filters).
        if let Some(id) = parsed.exact_job_id.as_deref() {
            let is_in_state = self
                .check_if_job_exists_in_a_status(prefix, queue_name, id, status, &mut redis_conn)
                .await?;
            if !is_in_state {
                return Ok(Vec::new());
            }

            let job_key = format!("{}{}", job_prefix, id);
            let (failed_reason, data, timestamp): (Option<String>, Option<String>, Option<String>) =
                redis::cmd("HMGET")
                    .arg(&job_key)
                    .arg("failedReason")
                    .arg("data")
                    .arg("timestamp")
                    .query_async(&mut *redis_conn)
                    .await?;
            let job_ts = timestamp.and_then(|s| s.parse::<i64>().ok());

            if !parsed.matches_job_fields(id, data.as_deref(), failed_reason.as_deref(), job_ts) {
                return Ok(Vec::new());
            }

            return Ok(vec![id.to_string()]);
        }

        let is_zset = match status {
            JobStatus::Wait | JobStatus::Active | JobStatus::Paused => "0",
            _ => "1",
        };

        let (script_content, key_gen) = self.bull_driver.search();
        let script = Script::new(script_content);
        let key = key_gen(prefix, queue_name, status);

        let batch_size = MAX_SEARCH_BATCH_SIZE;
        let match_limit = MAX_SEARCH_MATCH_LIMIT;
        let mut cursor = 0_usize;
        let mut seen = HashSet::new();
        let mut matched = Vec::new();

        loop {
            let end = cursor + batch_size - 1;
            let result: Vec<redis::Value> = script
                .key(&key)
                .arg(is_zset)
                .arg(cursor)
                .arg(end)
                .arg(&job_prefix)
                .arg(&parsed.data_kw)
                .arg(&parsed.reason_kw)
                .arg(if parsed.data_negate { "1" } else { "0" })
                .arg(if parsed.reason_negate { "1" } else { "0" })
                .arg(parsed.exclude_job_id.as_deref().unwrap_or(""))
                .arg(
                    parsed
                        .timestamp_value
                        .map(|ts| ts.to_string())
                        .unwrap_or_default(),
                )
                .arg(parsed.timestamp_op.as_str())
                .arg(match_limit)
                .invoke_async(&mut redis_conn)
                .await?;

            let matched_ids: Vec<String> = redis::from_redis_value(&result[0])?;
            let actual_scanned_count: usize = redis::from_redis_value(&result[1])?;

            if actual_scanned_count == 0 {
                break;
            }

            let hit_match_limit = matched_ids.len() >= match_limit;
            for id in matched_ids {
                if seen.insert(id.clone()) {
                    matched.push(id);
                }
            }

            if actual_scanned_count < batch_size && !hit_match_limit {
                break;
            }

            cursor += actual_scanned_count;
        }

        Ok(matched)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn retry_all_failed_jobs_service(
        &self,
        queue_name: String,
        retry_job_status: &RetryJobStatus,
    ) -> Result<String> {
        let job_status = retry_job_status.redis_key_suffix();
        let queue = self.connection_pool.queue(&queue_name).await?;
        let count = match retry_job_status {
            RetryJobStatus::Failed => queue.get_failed_count().await?,
            RetryJobStatus::Completed => queue.get_completed_count().await?,
        };
        queue
            .retry_jobs(job_status, 1000, None)
            .await
            .context("Failed to retry jobs")?;
        Ok(format!("Successfully retried {} jobs", count))
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn retry_filtered_jobs_service(
        &self,
        queue_name: String,
        filters: Vec<JobFilterType>,
        retry_job_status: &RetryJobStatus,
    ) -> Result<String> {
        let status = match retry_job_status {
            RetryJobStatus::Failed => JobStatus::Failed,
            RetryJobStatus::Completed => JobStatus::Completed,
        };
        let job_ids = self
            .collect_matching_job_ids(&queue_name, status, &filters)
            .await?;

        if job_ids.is_empty() {
            return Ok("No matching jobs found to retry".to_string());
        }

        let results = self
            .retry_failed_jobs_service(queue_name, job_ids, retry_job_status)
            .await?;
        let retried = results.iter().filter(|r| r.as_str() == "1").count();
        Ok(format!("Successfully retried {} matching jobs", retried))
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn promote_jobs_service(
        &self,
        queue_name: String,
        job_ids: Vec<String>,
    ) -> Result<Vec<String>> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        // 1. Prepare Script via Driver
        let (script_content, key_gen) = self.bull_driver.promote();
        let script = Script::new(script_content);

        let prefix = format!("{}:{}:", self.connection_pool.prefix, queue_name);

        let mut all_results = Vec::with_capacity(job_ids.len());

        // 2. Chunk the promotions (300 is efficient for ZSET/LIST moves)
        for chunk in job_ids.chunks(300) {
            let mut pipe = redis::pipe();

            for job_id in chunk {
                // Generate the 9 keys required by the promote script
                let keys = key_gen(&self.prefix, &queue_name);
                let mut invocation = script.prepare_invoke();

                for key in &keys {
                    invocation.key(key);
                }

                // Define ARGV based on the BullMQ promote script header
                invocation
                    .arg(&prefix) // ARGV[1]
                    .arg(job_id); // ARGV[2]

                pipe.invoke_script(&invocation);
            }

            // 3. Execute and map
            // Results: 0 = Success, -3 = Job not found in delayed set
            let chunk_results: Vec<i64> = self
                .query_script_pipe(&mut redis_conn, &script, &pipe)
                .await?;
            all_results.extend(chunk_results.iter().map(|r| r.to_string()));
        }

        Ok(all_results)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn promote_all_jobs_service(&self, queue_name: String) -> Result<String> {
        let queue = self.connection_pool.queue(&queue_name).await?;
        let count = queue.get_delayed_count().await?;
        queue
            .promote_jobs(1000)
            .await
            .context("Failed to promote delayed jobs")?;

        Ok(format!("Successfully promoted {} jobs", count))
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn promote_filtered_jobs_service(
        &self,
        queue_name: String,
        filters: Vec<JobFilterType>,
    ) -> Result<String> {
        let job_ids = self
            .collect_matching_job_ids(&queue_name, JobStatus::Delayed, &filters)
            .await?;

        if job_ids.is_empty() {
            return Ok("No matching jobs found to promote".to_string());
        }

        let results = self.promote_jobs_service(queue_name, job_ids).await?;
        let promoted = results.iter().filter(|r| r.as_str() == "0").count();
        Ok(format!("Successfully promoted {} matching jobs", promoted))
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn delete_jobs_service(
        &self,
        queue_name: String,
        job_ids: Vec<String>,
        remove_children: bool,
    ) -> Result<Vec<String>> {
        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        // 1. Prepare Script via Driver
        let (script_content, key_gen) = self.bull_driver.remove();
        let script = Script::new(script_content);

        let prefix = format!("{}:{}:", self.connection_pool.prefix, queue_name);

        let remove_children_val = if remove_children { "1" } else { "0" };
        let mut all_results = Vec::with_capacity(job_ids.len());

        // 2. Chunk the deletions (200 is better here as deletion triggers more internal logic)
        for chunk in job_ids.chunks(200) {
            let mut pipe = redis::pipe();

            for job_id in chunk {
                // Generate the keys required for removal
                // Standard BullMQ remove script usually requires 2 keys: [jobKey, repeatKey]
                let keys = key_gen(&self.prefix, &queue_name, job_id);
                let mut invocation = script.prepare_invoke();

                for key in &keys {
                    invocation.key(key);
                }

                // Define ARGV based on the BullMQ remove script header
                invocation
                    .arg(job_id) // ARGV[1] jobId
                    .arg(remove_children_val) // ARGV[2] remove children flag
                    .arg(&prefix); // ARGV[3] prefix

                pipe.invoke_script(&invocation);
            }

            // 3. Execute and map
            // Results: 1 = Successfully removed, 0 = Job not found
            let chunk_results: Vec<i64> = self
                .query_script_pipe(&mut redis_conn, &script, &pipe)
                .await?;
            all_results.extend(chunk_results.iter().map(|r| r.to_string()));
        }

        Ok(all_results)
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn delete_all_jobs_in_state_service(
        &self,
        queue_name: String,
        state: JobStatus, // "failed", "completed", "delayed", "wait"
        remove_children: bool,
    ) -> Result<String> {
        let suffix = state.redis_key_suffix();

        if !remove_children {
            let queue = self.connection_pool.queue(&queue_name).await?;
            let deleted = queue
                .clean(0, 0, suffix)
                .await
                .context("Failed to delete jobs")?;

            return Ok(format!(
                "Successfully deleted {} jobs from {}",
                deleted.len(),
                suffix
            ));
        }

        let mut redis_conn = self
            .connection_pool
            .pool
            .get()
            .await
            .context("Connection Failed!")?;

        let raw_prefix = self.prefix.trim_end_matches(':');
        let prefix = format!("{}:{}:", raw_prefix, queue_name);
        let target_key = format!("{}{}", prefix, suffix);

        let chunk_size = 1000;
        let mut total_deleted = 0;

        loop {
            // 1. Fetch IDs based on structure type
            // Wait/Active/Paused are LISTS (LRANGE). Failed/Completed/Delayed are ZSETS (ZRANGE).
            let job_ids: Vec<String> = match state {
                JobStatus::Wait | JobStatus::Paused | JobStatus::Active => {
                    redis_conn.lrange(&target_key, 0, chunk_size - 1).await?
                }
                _ => redis_conn.zrange(&target_key, 0, chunk_size - 1).await?,
            };

            if job_ids.is_empty() {
                break;
            }

            // 2. Call the bulk delete logic
            let results = self
                .delete_jobs_service(queue_name.clone(), job_ids, remove_children)
                .await?;

            let deleted_in_batch = results.iter().filter(|r| r.as_str() == "1").count();
            total_deleted += deleted_in_batch;
            if deleted_in_batch == 0 {
                break;
            }
        }

        Ok(format!(
            "Successfully deleted {} jobs from {}",
            total_deleted, suffix
        ))
    }

    #[tracing::instrument(skip_all, err)]
    pub async fn delete_filtered_jobs_service(
        &self,
        queue_name: String,
        state: JobStatus,
        filters: Vec<JobFilterType>,
        remove_children: bool,
    ) -> Result<String> {
        let suffix = state.redis_key_suffix().to_string();
        let job_ids = self
            .collect_matching_job_ids(&queue_name, state, &filters)
            .await?;

        if job_ids.is_empty() {
            return Ok(format!("No matching jobs found in {}", suffix));
        }

        let results = self
            .delete_jobs_service(queue_name, job_ids, remove_children)
            .await?;
        let deleted = results.iter().filter(|r| r.as_str() == "1").count();
        Ok(format!(
            "Successfully deleted {} matching jobs from {}",
            deleted, suffix
        ))
    }
    async fn query_script_pipe<T: redis::FromRedisValue>(
        &self,
        redis_conn: &mut deadpool_redis::Connection,
        script: &Script,
        pipe: &redis::Pipeline,
    ) -> Result<T> {
        self.connection_pool
            .ensure_script_loaded(redis_conn, script)
            .await
            .context("Failed to load script")?;

        match pipe.query_async::<T>(&mut **redis_conn).await {
            Ok(val) => Ok(val),
            Err(err) if RedisConnection::is_noscript_error(&err) => {
                self.connection_pool.invalidate_script(script.get_hash());
                self.connection_pool
                    .ensure_script_loaded(redis_conn, script)
                    .await
                    .context("Failed to reload script after NOSCRIPT")?;
                pipe.query_async::<T>(&mut **redis_conn)
                    .await
                    .context("Failed to execute script pipeline after reload")
            }
            Err(err) => Err(err.into()),
        }
    }
}

pub fn merge_job_data_response(
    response: JobDataResponse,
    include_failed_reason: bool,
) -> Result<Vec<Value>> {
    let mut merged = Vec::with_capacity(response.jobs.len());
    let mut reasons = response.failed_reasons.into_iter();

    for raw_job in response.jobs {
        let job: Value = serde_json::from_str(&raw_job).context("Invalid job JSON")?;
        if include_failed_reason {
            let reason = reasons.next().flatten();
            let reason_value = reason.map(Value::String).unwrap_or(Value::Null);
            let job = match job {
                Value::Object(mut map) => {
                    map.insert("failedReason".to_string(), reason_value);
                    Value::Object(map)
                }
                other => serde_json::json!({
                    "data": other,
                    "failedReason": reason_value,
                }),
            };
            merged.push(job);
        } else {
            merged.push(job);
        }
    }

    Ok(merged)
}
