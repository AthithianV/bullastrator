use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    pub target: String,
    pub os: String,
    pub arch: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rust_log: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub sizes: Vec<SizeMetrics>,
    pub bundles: Vec<BundleSize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub startup: Option<StartupSummary>,
    pub windows: Vec<WindowSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SizeMetrics {
    pub label: String,
    pub path: String,
    pub raw_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stripped_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targz_raw_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targz_stripped_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BundleSize {
    pub kind: String,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StartupSummary {
    pub fresh_db_ms: f64,
    pub warm_runs_ms: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warm_median_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warm_min_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warm_max_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WindowSummary {
    pub label: String,
    pub duration_s: f64,
    pub samples: usize,
    pub process_count_max: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threads_avg: Option<f64>,
    pub rss_avg_mb: f64,
    pub rss_peak_mb: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hwm_peak_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pss_avg_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pss_peak_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_dirty_avg_mb: Option<f64>,
    pub cpu_avg_pct: f64,
    pub cpu_peak_pct: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_load: Option<HttpLoadResult>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HttpLoadResult {
    pub path: String,
    pub concurrency: usize,
    pub duration_s: f64,
    pub requests_ok: u64,
    pub requests_err: u64,
    pub rps: f64,
    pub min_ms: f64,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    pub max_ms: f64,
}
