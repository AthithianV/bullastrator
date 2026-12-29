use serde::Serialize;

use super::runtime::HttpLoadResult;

#[derive(Debug, Clone, Serialize)]
pub struct RedisCommandDelta {
    pub command: String,
    pub calls: u64,
    pub usec: u64,
    pub usec_per_call: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiScenarioResult {
    pub name: String,
    pub method: String,
    pub load: HttpLoadResult,
    pub redis_calls: u64,
    pub redis_usec: u64,
    pub slowlog_entries: u64,
    pub top_commands: Vec<RedisCommandDelta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiBenchReport {
    pub os: String,
    pub arch: String,
    pub version: String,
    pub redis_mode: String,
    pub queues: usize,
    pub jobs_per_queue: usize,
    pub payload_bytes: usize,
    pub seed_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redis_used_memory_mb: Option<f64>,
    pub duration_s: f64,
    pub concurrency: usize,
    pub scenarios: Vec<ApiScenarioResult>,
}
