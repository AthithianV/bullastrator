use std::path::PathBuf;

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Mode {
    Runtime,
    Api,
    Bundle,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Target {
    Selfhosted,
    Desktop,
}

#[derive(Debug, Parser)]
#[command(
    name = "bullastrator-bench",
    about = "Cross-platform benchmark suite for Bullastrator (runtime footprint, Redis/API load, frontend bundle sizes, JSON output)."
)]
pub struct Args {
    /// Benchmark mode to run.
    #[arg(long, value_enum, default_value_t = Mode::Runtime)]
    pub mode: Mode,

    /// Target to benchmark in runtime mode.
    #[arg(long, value_enum, default_value_t = Target::Selfhosted)]
    pub target: Target,

    /// Override path to the self-hosted CLI binary.
    #[arg(long)]
    pub binary: Option<PathBuf>,

    /// Running PID to sample for --target desktop.
    #[arg(long)]
    pub pid: Option<u32>,

    /// Port for the self-hosted server (0 picks a free ephemeral port).
    #[arg(long, default_value_t = 0)]
    pub port: u16,

    /// Number of warm startup trials (runtime mode).
    #[arg(long, default_value_t = 5)]
    pub runs: usize,

    /// Idle sampling window in seconds (runtime mode).
    #[arg(long, default_value_t = 10.0)]
    pub idle_seconds: f64,

    /// Active HTTP load window in seconds (runtime mode, and per-scenario duration in api mode).
    #[arg(long, default_value_t = 10.0)]
    pub active_seconds: f64,

    /// Process sampling interval in milliseconds (runtime mode).
    #[arg(long, default_value_t = 250)]
    pub sample_ms: u64,

    /// Concurrent async HTTP clients.
    #[arg(long, default_value_t = 50)]
    pub concurrency: usize,

    /// HTTP path probed in runtime mode.
    #[arg(long, default_value = "/health")]
    pub path: String,

    /// RUST_LOG level passed to the self-hosted server.
    #[arg(long, default_value = "warn")]
    pub rust_log: String,

    /// External Redis host for api mode (omit to spawn an ephemeral redis-server).
    #[arg(long)]
    pub redis_host: Option<String>,

    /// External Redis port for api mode (omit to spawn an ephemeral redis-server).
    #[arg(long)]
    pub redis_port: Option<u16>,

    /// Number of queues to seed in api mode.
    #[arg(long, default_value_t = 5)]
    pub queues: usize,

    /// Number of BullMQ jobs to seed per queue in api mode.
    #[arg(long, default_value_t = 500)]
    pub jobs_per_queue: usize,

    /// Payload padding size in bytes per seeded job in api mode.
    #[arg(long, default_value_t = 200)]
    pub payload_bytes: usize,

    /// Frontend static build directory for bundle mode.
    #[arg(long)]
    pub build_dir: Option<PathBuf>,

    /// Number of largest assets to print in bundle mode.
    #[arg(long, default_value_t = 15)]
    pub top: usize,

    /// Optional path to write JSON benchmark output.
    #[arg(long)]
    pub json: Option<PathBuf>,
}
