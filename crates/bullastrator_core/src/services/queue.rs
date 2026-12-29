use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::bull_drivers::bullmq_driver_v5::BullmqV5Driver;
use crate::bull_drivers::driver_registry::BullmqDriver;

use bullastrator_storage::repositories::QueueRepository;

use super::RedisConnection;
use super::connection::ConnectionService;
use bullastrator_storage::models::ConnectionRole;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueueWorker {
    pub id: String,
    pub addr: String,
    pub ip: String,
    pub port: String,
    pub age_secs: u64,
    pub idle_secs: u64,
    pub cmd: String,
    pub flags: String,
    pub db: u64,
    pub raw_name: String,
    pub worker_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MetricSeries {
    pub total_count: u64,
    pub available_points: u64,
    pub prev_ts: u64,
    pub prev_count: u64,
    pub data: Vec<u64>,
    pub window_total: u64,
    pub avg_per_min: f64,
    pub peak_per_min: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimingStats {
    pub sample_count: usize,
    pub avg_ms: f64,
    pub min_ms: u64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub max_ms: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct JobTimingPoint {
    pub id: String,
    pub status: String,
    pub finished_on: u64,
    pub response_ms: u64,
    pub process_ms: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QueueMetrics {
    pub queue_name: String,
    pub range_minutes: u64,
    pub metrics_enabled: bool,
    pub completed: MetricSeries,
    pub failed: MetricSeries,
    pub error_rate_pct: f64,
    pub response_time: TimingStats,
    pub process_time: TimingStats,
    pub recent_timings: Vec<JobTimingPoint>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QueueDetails {
    pub name: String,
    pub is_paused: bool,
    pub version: String,
    pub prefix: String,
    pub active_workers: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

#[derive(Clone)]
pub struct QueueService {
    redis: RedisConnection,
    repository: QueueRepository,
    connections: ConnectionService,
}

impl QueueService {
    pub fn new(
        redis: RedisConnection,
        repository: QueueRepository,
        connections: ConnectionService,
    ) -> Self {
        Self {
            redis,
            repository,
            connections,
        }
    }

    async fn authorize_queue(
        &self,
        queue_name: &str,
        user_id: &str,
        role: ConnectionRole,
    ) -> Result<String> {
        self.connections
            .authorize_queue(&self.redis.connection_id, queue_name, user_id, role)
            .await
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id), err)]
    pub async fn sync_queues(&self, user_id: &str) -> Result<Vec<String>> {
        self.connections
            .authorize_admin(&self.redis.connection_id, user_id)
            .await?;
        let _sync_lock_guard = self
            .connections
            .acquire_sync_lock(&self.redis.connection_id)?;

        tracing::debug!("discovering BullMQ queues");
        let mut connection = self
            .redis
            .pool
            .get()
            .await
            .map_err(|error| anyhow::anyhow!("Connection failed: {error:#}"))?;
        let pattern = format!("{}:*:meta", self.redis.prefix);
        let key_prefix = format!("{}:", self.redis.prefix);
        let mut cursor = 0_u64;
        let mut names = std::collections::HashSet::new();
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(500)
                .query_async(&mut *connection)
                .await?;
            for key in keys {
                if let Some(name) = key
                    .strip_prefix(&key_prefix)
                    .and_then(|v| v.strip_suffix(":meta"))
                {
                    names.insert(name.to_string());
                }
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        let mut result: Vec<_> = names.into_iter().collect();
        result.sort();
        self.repository
            .sync_all_queues(&self.redis.connection_id, &result, true)
            .await?;
        Ok(result)
    }

    pub async fn list_queues(
        &self,
        user_id: &str,
    ) -> Result<Vec<bullastrator_storage::models::Queue>> {
        let effective = self
            .connections
            .load_effective_access(&self.redis.connection_id, user_id)
            .await?;
        let mut queues = self
            .repository
            .get_all_by_connection(&self.redis.connection_id)
            .await?;
        if effective.is_admin {
            for queue in &mut queues {
                queue.role = Some("ADMIN".to_string());
            }
        } else {
            queues.retain_mut(|queue| {
                if let Some(role) = effective.queue_role(&queue.id) {
                    queue.role = Some(role.to_string());
                    true
                } else {
                    false
                }
            });
        }
        Ok(queues)
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name, paused = should_pause), err)]
    pub async fn pause_queue_service(
        &self,
        queue_name: &str,
        should_pause: bool,
        user_id: &str,
    ) -> Result<String> {
        self.authorize_queue(queue_name, user_id, ConnectionRole::EDITOR)
            .await?;
        tracing::info!("updating queue pause state");

        let arg = if should_pause { "paused" } else { "resumed" };

        let (script_content, key_gen) = BullmqV5Driver.pause();
        let keys = key_gen(&self.redis.prefix, queue_name, should_pause);
        let script = redis::Script::new(script_content);
        let mut redis_conn = self
            .redis
            .pool
            .get()
            .await
            .context("Failed to get Redis connection")?;

        let result: redis::RedisResult<Option<i32>> = script
            .key(keys)
            .arg(arg)
            .invoke_async(&mut redis_conn)
            .await;

        let _: Option<i32> = result.map_err(|error| {
            tracing::error!(?error, queue_name, "Redis pause/resume failed");
            error
        })?;

        Ok(arg.to_string())
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name, force), err)]
    pub async fn obliterate_queue_service(
        &self,
        queue_name: &str,
        force: bool,
        user_id: &str,
    ) -> Result<()> {
        use crate::scripts::script_path::v5::OBLITERATE_QUEUE_SCRIPT;

        self.authorize_queue(queue_name, user_id, ConnectionRole::EDITOR)
            .await?;
        tracing::info!(force, "obliterating queue");

        let mut redis_conn = self
            .redis
            .pool
            .get()
            .await
            .context("Failed to get Redis connection")?;

        let base_key = format!("{}:{}:", self.redis.prefix, queue_name);
        let meta_key = format!("{base_key}meta");
        let active_key = format!("{base_key}active");

        if !force {
            let active_count: i64 = redis::cmd("LLEN")
                .arg(&active_key)
                .query_async(&mut *redis_conn)
                .await
                .context("Failed to check active job count")?;
            if active_count > 0 {
                anyhow::bail!(
                    "Queue '{queue_name}' has {active_count} active job(s). Enable force obliterate to remove it."
                );
            }
        }

        // BullMQ's obliterate-2.lua requires the queue to be paused first.
        let is_paused: bool = redis::cmd("HEXISTS")
            .arg(&meta_key)
            .arg("paused")
            .query_async(&mut *redis_conn)
            .await
            .unwrap_or(false);
        if !is_paused {
            let (pause_script_src, pause_key_gen) = BullmqV5Driver.pause();
            let pause_keys = pause_key_gen(&self.redis.prefix, queue_name, true);
            let pause_script = redis::Script::new(pause_script_src);
            let _: Option<i32> = pause_script
                .key(pause_keys)
                .arg("paused")
                .invoke_async(&mut *redis_conn)
                .await
                .context("Failed to pause queue before obliterating")?;
        }

        let obliterate_script = redis::Script::new(OBLITERATE_QUEUE_SCRIPT);
        let force_arg = if force { "1" } else { "" };
        let batch_count = 1000_i64;

        loop {
            let code: i64 = obliterate_script
                .key(&meta_key)
                .key(&base_key)
                .arg(batch_count)
                .arg(force_arg)
                .invoke_async(&mut *redis_conn)
                .await
                .context("Failed to execute obliterate script")?;

            match code {
                0 => break,
                1 => continue,
                -1 => anyhow::bail!("Queue '{queue_name}' must be paused before obliterating"),
                -2 => anyhow::bail!(
                    "Queue '{queue_name}' has active jobs. Enable force obliterate to remove it."
                ),
                other => anyhow::bail!("Failed to obliterate queue '{queue_name}' (code {other})"),
            }
        }

        if let Some(queue) = self
            .repository
            .get_by_name(&self.redis.connection_id, queue_name)
            .await?
        {
            let _ = self.repository.delete(&queue.id).await?;
        }

        Ok(())
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name), err)]
    pub async fn get_queue_details_service(
        &self,
        queue_name: &str,
        user_id: &str,
    ) -> Result<QueueDetails> {
        let role = self
            .authorize_queue(queue_name, user_id, ConnectionRole::VIEWER)
            .await?;
        tracing::debug!("loading queue details");
        let mut redis_conn = self.redis.pool.get().await.context("Connection Failed!")?;

        let prefix = format!("{}:{}", self.redis.prefix, queue_name);
        let meta_key = format!("{}:meta", prefix);

        let mut pipe = redis::pipe();
        pipe.hgetall(&meta_key); // Get all metadata fields

        let (meta,): (HashMap<String, String>,) = pipe.query_async(&mut redis_conn).await?;

        let target_db = self.redis.bullmq_options.db.unwrap_or(0) as u64;
        let worker_count = match self.redis.client_list().await {
            Ok(list) => parse_queue_workers_from_client_list(
                &list,
                &self.redis.prefix,
                queue_name,
                target_db,
            )
            .len(),
            Err(error) => {
                tracing::warn!(
                    ?error,
                    queue = %queue_name,
                    "Unable to fetch active worker count via CLIENT LIST"
                );
                0
            }
        };

        // 2. Extract specific values from metadata
        let is_paused = meta.get("paused").map(|v| v == "1").unwrap_or(false);
        let bull_version = meta
            .get("version")
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());
        let prefix = meta
            .get("prefix")
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());

        Ok(QueueDetails {
            name: queue_name.to_string(),
            prefix,
            is_paused,
            version: bull_version,
            active_workers: worker_count,
            role: Some(role),
        })
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name), err)]
    pub async fn get_queue_workers_service(
        &self,
        queue_name: &str,
        user_id: &str,
    ) -> Result<Vec<QueueWorker>> {
        self.authorize_queue(queue_name, user_id, ConnectionRole::VIEWER)
            .await?;
        tracing::debug!("loading queue workers via CLIENT LIST");

        let list = self.redis.client_list().await?;
        let target_db = self.redis.bullmq_options.db.unwrap_or(0) as u64;
        let workers =
            parse_queue_workers_from_client_list(&list, &self.redis.prefix, queue_name, target_db);
        tracing::debug!(
            queue = %queue_name,
            prefix = %self.redis.prefix,
            target_db,
            matched_workers = workers.len(),
            "parsed queue workers from CLIENT LIST"
        );
        Ok(workers)
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name, range_minutes), err)]
    pub async fn get_queue_metrics_service(
        &self,
        queue_name: &str,
        range_minutes: u64,
        user_id: &str,
    ) -> Result<QueueMetrics> {
        self.authorize_queue(queue_name, user_id, ConnectionRole::VIEWER)
            .await?;
        tracing::debug!("loading queue metrics directly from Redis");

        let clamped_range = range_minutes.clamp(1, 10_080);
        let end = (clamped_range - 1) as i64;
        let conn_guard = self
            .redis
            .pool
            .get()
            .await
            .context("Failed to get Redis connection from pool")?;
        let conn: redis::aio::MultiplexedConnection = (*conn_guard).clone();

        let (script_content, key_gen) = BullmqV5Driver.get_metrics();
        let metrics_script = redis::Script::new(script_content);
        let completed_keys = key_gen(&self.redis.prefix, queue_name, "completed");
        let failed_keys = key_gen(&self.redis.prefix, queue_name, "failed");

        let (completed_raw, failed_raw, mut recent_timings) = {
            let mut c1 = conn.clone();
            let mut c2 = conn.clone();
            let mut c3 = conn.clone();
            let mut c4 = conn;

            let (completed_val, failed_val, completed_timings, failed_timings) = tokio::try_join!(
                async {
                    metrics_script
                        .key(&completed_keys)
                        .arg(0_i64)
                        .arg(end)
                        .invoke_async::<redis::Value>(&mut c1)
                        .await
                        .context("Failed to fetch completed metrics")
                },
                async {
                    metrics_script
                        .key(&failed_keys)
                        .arg(0_i64)
                        .arg(end)
                        .invoke_async::<redis::Value>(&mut c2)
                        .await
                        .context("Failed to fetch failed metrics")
                },
                fetch_recent_job_timings(&mut c3, &self.redis.prefix, queue_name, "completed", 100),
                fetch_recent_job_timings(&mut c4, &self.redis.prefix, queue_name, "failed", 100),
            )
            .context("Failed to fetch queue metrics")?;

            let mut timings = completed_timings;
            timings.extend(failed_timings);
            (completed_val, failed_val, timings)
        };

        let completed = parse_raw_metrics(completed_raw);
        let failed = parse_raw_metrics(failed_raw);
        let metrics_enabled = completed.prev_ts > 0
            || failed.prev_ts > 0
            || completed.total_count > 0
            || failed.total_count > 0
            || !completed.data.is_empty()
            || !failed.data.is_empty();

        let total_window = completed.window_total + failed.window_total;
        let error_rate_pct = if total_window > 0 {
            (failed.window_total as f64 / total_window as f64) * 100.0
        } else {
            0.0
        };

        recent_timings.sort_by_key(|p| p.finished_on);
        if recent_timings.len() > 100 {
            let drain = recent_timings.len() - 100;
            recent_timings.drain(0..drain);
        }

        let response_samples: Vec<u64> = recent_timings.iter().map(|p| p.response_ms).collect();
        let process_samples: Vec<u64> = recent_timings.iter().map(|p| p.process_ms).collect();

        Ok(QueueMetrics {
            queue_name: queue_name.to_string(),
            range_minutes: clamped_range,
            metrics_enabled,
            completed,
            failed,
            error_rate_pct,
            response_time: compute_timing_stats(&response_samples),
            process_time: compute_timing_stats(&process_samples),
            recent_timings,
        })
    }
}

fn split_addr(addr: &str) -> (String, String) {
    if let Some((ip, port)) = addr.rsplit_once(':') {
        let ip = ip
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(ip);
        (ip.to_string(), port.to_string())
    } else {
        (addr.to_string(), String::new())
    }
}

pub fn parse_queue_workers_from_client_list(
    list: &str,
    prefix: &str,
    queue_name: &str,
    target_db: u64,
) -> Vec<QueueWorker> {
    let encoded_name = BASE64_STANDARD.encode(queue_name.as_bytes());
    let unnamed = format!("{prefix}:{encoded_name}");
    let named_prefix = format!("{unnamed}:w:");

    let mut workers = Vec::new();
    for line in list.split(['\r', '\n']).filter(|l| !l.is_empty()) {
        let mut client: HashMap<String, String> = HashMap::new();
        for key_value in line.split(' ') {
            if let Some((key, value)) = key_value.split_once('=') {
                client.insert(key.to_string(), value.to_string());
            }
        }

        let raw_name = client.get("name").cloned().unwrap_or_default();
        if raw_name.is_empty() || (raw_name != unnamed && !raw_name.starts_with(&named_prefix)) {
            continue;
        }

        client.insert("rawname".to_string(), raw_name.clone());
        client.insert("name".to_string(), queue_name.to_string());

        match worker_from_client_map(client, target_db) {
            Some(worker) => workers.push(worker),
            None => {
                tracing::debug!(
                    queue = %queue_name,
                    raw_name = %raw_name,
                    target_db,
                    "skipping matching worker client on different Redis db"
                );
            }
        }
    }

    workers.sort_by(|a, b| b.age_secs.cmp(&a.age_secs).then_with(|| a.id.cmp(&b.id)));
    workers
}

pub fn worker_from_client_map(
    client: HashMap<String, String>,
    target_db: u64,
) -> Option<QueueWorker> {
    let client_db = client
        .get("db")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(target_db);
    if client_db != target_db {
        return None;
    }

    let raw_name = client
        .get("rawname")
        .or_else(|| client.get("name"))
        .cloned()
        .unwrap_or_default();
    let worker_name = raw_name
        .split_once(":w:")
        .map(|(_, suffix)| suffix)
        .filter(|suffix| !suffix.is_empty())
        .map(str::to_string);

    let addr = client.get("addr").cloned().unwrap_or_default();
    let (ip, port) = split_addr(&addr);

    Some(QueueWorker {
        id: client.get("id").cloned().unwrap_or_default(),
        addr,
        ip,
        port,
        age_secs: client
            .get("age")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0),
        idle_secs: client
            .get("idle")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0),
        cmd: client.get("cmd").cloned().unwrap_or_default(),
        flags: client.get("flags").cloned().unwrap_or_default(),
        db: client_db,
        raw_name,
        worker_name,
    })
}

fn parse_redis_u64(value: &redis::Value) -> u64 {
    match value {
        redis::Value::BulkString(bytes) => String::from_utf8_lossy(bytes).parse().unwrap_or(0),
        redis::Value::SimpleString(s) => s.parse().unwrap_or(0),
        redis::Value::Int(n) => (*n).max(0) as u64,
        _ => 0,
    }
}

pub fn parse_raw_metrics(value: redis::Value) -> MetricSeries {
    let mut total_count = 0_u64;
    let mut prev_ts = 0_u64;
    let mut prev_count = 0_u64;
    let mut available_points = 0_u64;
    let mut data: Vec<u64> = Vec::new();

    if let redis::Value::Array(parts) = value {
        if let Some(redis::Value::Array(meta)) = parts.first() {
            total_count = meta.first().map(parse_redis_u64).unwrap_or(0);
            prev_ts = meta.get(1).map(parse_redis_u64).unwrap_or(0);
            prev_count = meta.get(2).map(parse_redis_u64).unwrap_or(0);
        }
        if let Some(redis::Value::Array(raw_data)) = parts.get(1) {
            data = raw_data.iter().map(parse_redis_u64).collect();
        }
        if let Some(count) = parts.get(2) {
            available_points = parse_redis_u64(count);
        }
    }

    // BullMQ returns newest-first; reverse so charts plot oldest -> newest left-to-right.
    data.reverse();

    let window_total: u64 = data.iter().sum();
    let peak_per_min = data.iter().copied().max().unwrap_or(0);
    let avg_per_min = if data.is_empty() {
        0.0
    } else {
        window_total as f64 / data.len() as f64
    };

    MetricSeries {
        total_count,
        available_points,
        prev_ts,
        prev_count,
        data,
        window_total,
        avg_per_min,
        peak_per_min,
    }
}

pub fn parse_job_timing_point(
    id: String,
    status: &str,
    fields: (Option<String>, Option<String>, Option<String>),
) -> Option<JobTimingPoint> {
    let (timestamp_raw, processed_on_raw, finished_on_raw) = fields;
    let processed_on = processed_on_raw.and_then(|v| v.parse::<u64>().ok())?;
    let finished_on = finished_on_raw.and_then(|v| v.parse::<u64>().ok())?;
    let timestamp = timestamp_raw
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    Some(JobTimingPoint {
        id,
        status: status.to_string(),
        finished_on,
        response_ms: processed_on.saturating_sub(timestamp),
        process_ms: finished_on.saturating_sub(processed_on),
    })
}

async fn fetch_recent_job_timings(
    conn: &mut redis::aio::MultiplexedConnection,
    prefix: &str,
    queue_name: &str,
    status: &str,
    limit: isize,
) -> Result<Vec<JobTimingPoint>> {
    if limit <= 0 {
        return Ok(Vec::new());
    }

    let state_key = format!("{prefix}:{queue_name}:{status}");
    let job_ids: Vec<String> = redis::cmd("ZREVRANGE")
        .arg(&state_key)
        .arg(0_isize)
        .arg(limit - 1)
        .query_async(conn)
        .await
        .with_context(|| format!("Failed to fetch recent {status} job IDs"))?;

    if job_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut pipe = redis::pipe();
    for id in &job_ids {
        let job_key = format!("{prefix}:{queue_name}:{id}");
        pipe.cmd("HMGET")
            .arg(job_key)
            .arg("timestamp")
            .arg("processedOn")
            .arg("finishedOn");
    }

    let rows: Vec<(Option<String>, Option<String>, Option<String>)> = pipe
        .query_async(conn)
        .await
        .with_context(|| format!("Failed to fetch recent {status} job timings"))?;

    let mut timings = Vec::with_capacity(rows.len());
    for (id, fields) in job_ids.into_iter().zip(rows) {
        if let Some(point) = parse_job_timing_point(id, status, fields) {
            timings.push(point);
        }
    }
    Ok(timings)
}

pub fn compute_timing_stats(samples: &[u64]) -> TimingStats {
    if samples.is_empty() {
        return TimingStats::default();
    }

    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let sum: u128 = sorted.iter().map(|&v| v as u128).sum();
    let percentile = |p: f64| -> u64 {
        let idx = ((n as f64 * p).ceil() as usize)
            .saturating_sub(1)
            .min(n - 1);
        sorted[idx]
    };

    TimingStats {
        sample_count: n,
        avg_ms: sum as f64 / n as f64,
        min_ms: sorted[0],
        p50_ms: percentile(0.50),
        p95_ms: percentile(0.95),
        max_ms: sorted[n - 1],
    }
}
