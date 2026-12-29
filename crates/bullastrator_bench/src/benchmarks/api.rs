use std::{
    path::Path,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::{
    models::{ApiBenchReport, ApiScenarioResult},
    net::{
        http::{self, HttpSpec},
        redis,
    },
    server,
};

pub struct ApiBenchConfig<'a> {
    pub binary: &'a Path,
    pub rust_log: &'a str,
    pub redis_host: Option<&'a str>,
    pub redis_port: Option<u16>,
    pub queues: usize,
    pub jobs_per_queue: usize,
    pub payload_bytes: usize,
    pub duration_s: f64,
    pub concurrency: usize,
}

pub async fn run(cfg: ApiBenchConfig<'_>) -> Result<ApiBenchReport> {
    let (_ephemeral_redis, redis_host, redis_port, redis_mode) =
        match (cfg.redis_host, cfg.redis_port) {
            (Some(host), Some(port)) => (
                None,
                host.to_string(),
                port,
                format!("external ({host}:{port})"),
            ),
            _ => {
                let r_port = server::pick_free_port()?;
                let redis_srv = redis::EphemeralRedis::start(r_port).await?;
                let host = redis_srv.host.clone();
                (
                    Some(redis_srv),
                    host,
                    r_port,
                    "ephemeral redis-server".to_string(),
                )
            }
        };

    let port = server::pick_free_port()?;
    let version = server::get_binary_version(cfg.binary);
    let use_foreground = server::supports_foreground_flag(cfg.binary);
    let workdir = TempDir::new().context("Failed to create temp benchmark directory")?;

    let (mut child, _startup_ms) = server::start_selfhosted(
        cfg.binary,
        workdir.path(),
        port,
        cfg.rust_log,
        use_foreground,
    )
    .await?;

    let res = run_scenarios(port, &redis_host, redis_port, &cfg, &version, &redis_mode).await;
    server::stop_process(&mut child);
    res
}

async fn run_scenarios(
    port: u16,
    redis_host: &str,
    redis_port: u16,
    cfg: &ApiBenchConfig<'_>,
    version: &str,
    redis_mode: &str,
) -> Result<ApiBenchReport> {
    // 1) Register first user (becomes GLOBAL_ADMIN).
    let reg_body = json!({
        "name": "Bench Admin",
        "email": "bench@example.com",
        "password": "bench-password-123!",
    });
    let reg = post_json_expect_ok(port, "/auth/register", None, &reg_body).await?;
    let token = reg
        .get("token")
        .and_then(Value::as_str)
        .context("Missing token in /auth/register response")?;
    let cookie = format!("session={token}");

    // 2) Create and select a benchmark workspace.
    let ws_body = json!({
        "name": "Bench Workspace",
        "color": null,
        "icon": null,
    });
    let ws = post_json_expect_ok(port, "/workspaces", Some(cookie.clone()), &ws_body).await?;
    let ws_id = ws
        .get("id")
        .and_then(Value::as_str)
        .context("Missing id in /workspaces response")?;
    let _ = post_json_expect_ok(
        port,
        &format!("/workspaces/{ws_id}/select"),
        Some(cookie.clone()),
        &json!({}),
    )
    .await?;

    // 3) Create Redis connection pointing at our real Redis server.
    let conn_body = json!({
        "name": "Bench Redis",
        "host": redis_host,
        "port": i32::from(redis_port),
        "username": null,
        "password": null,
        "db": 0,
        "bullmqPrefix": "bull",
        "color": null,
        "label": null,
        "isTlsEnabled": false,
    });
    let conn = post_json_expect_ok(port, "/connections", Some(cookie.clone()), &conn_body).await?;
    let conn_id = conn
        .get("id")
        .and_then(Value::as_str)
        .context("Missing id in /connections response")?
        .to_string();

    // 4) Seed real BullMQ v5 queues and jobs through Bullastrator itself.
    let queue_count = cfg.queues.max(1);
    let jobs_per_queue = cfg.jobs_per_queue.max(1);
    let queue_names: Vec<String> = (0..queue_count).map(|i| format!("bench-q-{i}")).collect();
    let payload_pad = "x".repeat(cfg.payload_bytes);

    let seed_start = Instant::now();
    let mut sample_job_ids = Vec::new();
    for (q_idx, queue_name) in queue_names.iter().enumerate() {
        let mut remaining = jobs_per_queue;
        let mut offset = 0_usize;
        while remaining > 0 {
            let batch_size = remaining.min(200);
            let batch: Vec<Value> = (0..batch_size)
                .map(|j| {
                    json!({
                        "name": "bench-job",
                        "data": {
                            "queue": queue_name,
                            "seq": offset + j,
                            "payload": payload_pad,
                        },
                        "opts": {},
                    })
                })
                .collect();
            let resp = post_json_expect_ok(
                port,
                &format!("/connections/{conn_id}/queues/{queue_name}/jobs"),
                Some(cookie.clone()),
                &Value::Array(batch),
            )
            .await?;
            if q_idx == 0 && sample_job_ids.len() < 20 {
                if let Some(arr) = resp.as_array() {
                    for id in arr.iter().filter_map(Value::as_str) {
                        if sample_job_ids.len() >= 20 {
                            break;
                        }
                        sample_job_ids.push(id.to_string());
                    }
                }
            }
            offset += batch_size;
            remaining -= batch_size;
        }
    }
    let seed_ms = round2(seed_start.elapsed().as_secs_f64() * 1000.0);

    // Ensure queues are synced once before timed read scenarios.
    let _ = get_expect_ok(
        port,
        &format!("/queues/sync/{conn_id}"),
        Some(cookie.clone()),
    )
    .await?;

    let redis_mem_mb = redis::snapshot(redis_host, redis_port)
        .await
        .ok()
        .and_then(|s| s.used_memory_bytes)
        .map(|b| round2(b as f64 / (1024.0 * 1024.0)));

    let primary_queue = queue_names
        .first()
        .map(String::as_str)
        .unwrap_or("bench-q-0");
    let deep_cursor = (jobs_per_queue / 2).min(jobs_per_queue.saturating_sub(50));

    let scenarios_specs: Vec<(&str, HttpSpec)> = vec![
        ("health (public)", HttpSpec::get("/health")),
        (
            "auth/session (SQLite)",
            HttpSpec::get_auth("/auth/session", cookie.clone()),
        ),
        (
            "queues/sync",
            HttpSpec::get_auth(format!("/queues/sync/{conn_id}"), cookie.clone()),
        ),
        (
            "jobs/counts (all queues)",
            HttpSpec::post_json(
                format!("/connections/{conn_id}/queues/{primary_queue}/jobs/counts"),
                Some(cookie.clone()),
                &json!({ "queueNames": queue_names }),
            )?,
        ),
        (
            "jobs list (cursor=0, limit=50)",
            HttpSpec::get_auth(
                format!(
                    "/connections/{conn_id}/queues/{primary_queue}/jobs?status=wait&cursor=0&limit=50",
                ),
                cookie.clone(),
            ),
        ),
        (
            "jobs list (deep cursor, limit=50)",
            HttpSpec::get_auth(
                format!(
                    "/connections/{conn_id}/queues/{primary_queue}/jobs?status=wait&cursor={deep_cursor}&limit=50",
                ),
                cookie.clone(),
            ),
        ),
        (
            "jobs/data (batch of 20)",
            HttpSpec::post_json(
                format!("/connections/{conn_id}/queues/{primary_queue}/jobs/data"),
                Some(cookie.clone()),
                &json!({
                    "jobIds": sample_job_ids,
                    "status": "wait",
                    "includeFailedReason": false,
                }),
            )?,
        ),
        (
            "queue/workers (CLIENT LIST)",
            HttpSpec::get_auth(
                format!("/queues/{conn_id}/{primary_queue}/workers"),
                cookie.clone(),
            ),
        ),
        (
            "queue/metrics (range=60)",
            HttpSpec::get_auth(
                format!("/queues/{conn_id}/{primary_queue}/metrics?range=60"),
                cookie.clone(),
            ),
        ),
        (
            "jobs add (batch of 10)",
            HttpSpec::post_json(
                format!("/connections/{conn_id}/queues/{primary_queue}/jobs"),
                Some(cookie.clone()),
                &Value::Array(
                    (0..10)
                        .map(|j| {
                            json!({
                                "name": "bench-write",
                                "data": { "seq": j, "payload": payload_pad },
                                "opts": {},
                            })
                        })
                        .collect(),
                ),
            )?,
        ),
    ];

    let duration = Duration::from_secs_f64(cfg.duration_s.max(1.0));
    let concurrency = cfg.concurrency.max(1);
    let mut results = Vec::with_capacity(scenarios_specs.len());

    for (name, spec) in scenarios_specs {
        let method = spec.method.to_string();
        redis::reset_slowlog(redis_host, redis_port).await;
        let before = redis::snapshot(redis_host, redis_port).await?;

        let stop = Arc::new(AtomicBool::new(false));
        let load = http::run_http_scenario(port, spec, duration, concurrency, stop).await;

        let after = redis::snapshot(redis_host, redis_port).await?;
        let slowlog_entries = redis::slowlog_len(redis_host, redis_port).await;
        let deltas = redis::command_deltas(&before, &after, 50);
        let redis_calls: u64 = deltas.iter().map(|d| d.calls).sum();
        let redis_usec: u64 = deltas.iter().map(|d| d.usec).sum();
        let top_commands = deltas.into_iter().take(5).collect();

        results.push(ApiScenarioResult {
            name: name.to_string(),
            method,
            load,
            redis_calls,
            redis_usec,
            slowlog_entries,
            top_commands,
        });
    }

    Ok(ApiBenchReport {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        version: version.to_string(),
        redis_mode: redis_mode.to_string(),
        queues: queue_count,
        jobs_per_queue,
        payload_bytes: cfg.payload_bytes,
        seed_ms,
        redis_used_memory_mb: redis_mem_mb,
        duration_s: round2(duration.as_secs_f64()),
        concurrency,
        scenarios: results,
    })
}

async fn post_json_expect_ok(
    port: u16,
    path: &str,
    cookie: Option<String>,
    body: &Value,
) -> Result<Value> {
    let spec = HttpSpec::post_json(path, cookie, body)?;
    let (status, resp_bytes) = http::send_once(port, &spec).await?;
    if !status.is_success() {
        let text = String::from_utf8_lossy(&resp_bytes);
        bail!("POST {path} returned {status}: {text}");
    }
    serde_json::from_slice(&resp_bytes)
        .with_context(|| format!("Invalid JSON response from POST {path}"))
}

async fn get_expect_ok(port: u16, path: &str, cookie: Option<String>) -> Result<Value> {
    let spec = match cookie {
        Some(c) => HttpSpec::get_auth(path, c),
        None => HttpSpec::get(path),
    };
    let (status, resp_bytes) = http::send_once(port, &spec).await?;
    if !status.is_success() {
        let text = String::from_utf8_lossy(&resp_bytes);
        bail!("GET {path} returned {status}: {text}");
    }
    serde_json::from_slice(&resp_bytes)
        .with_context(|| format!("Invalid JSON response from GET {path}"))
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
