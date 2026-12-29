mod http_load;
mod process;
mod report;
mod sizes;
mod types;

use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use tempfile::TempDir;

use crate::types::{BenchReport, StartupSummary};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Target {
    Selfhosted,
    Desktop,
}

#[derive(Debug, Parser)]
#[command(
    name = "bullastrator-bench",
    about = "Cross-platform runtime benchmark for Bullastrator (sizes, startup, RAM/CPU, HTTP load, JSON output)."
)]
struct Args {
    /// Target to benchmark.
    #[arg(long, value_enum, default_value_t = Target::Selfhosted)]
    target: Target,

    /// Override path to the self-hosted CLI binary.
    #[arg(long)]
    binary: Option<PathBuf>,

    /// Running PID to sample for --target desktop.
    #[arg(long)]
    pid: Option<u32>,

    /// Port for the self-hosted server (0 picks a free ephemeral port).
    #[arg(long, default_value_t = 0)]
    port: u16,

    /// Number of warm startup trials.
    #[arg(long, default_value_t = 5)]
    runs: usize,

    /// Idle sampling window in seconds.
    #[arg(long, default_value_t = 10.0)]
    idle_seconds: f64,

    /// Active HTTP load window in seconds.
    #[arg(long, default_value_t = 10.0)]
    active_seconds: f64,

    /// Process sampling interval in milliseconds.
    #[arg(long, default_value_t = 250)]
    sample_ms: u64,

    /// Concurrent async HTTP clients for the active load probe.
    #[arg(long, default_value_t = 50)]
    concurrency: usize,

    /// HTTP path probed on the self-hosted server.
    #[arg(long, default_value = "/health")]
    path: String,

    /// RUST_LOG level passed to the self-hosted server.
    #[arg(long, default_value = "warn")]
    rust_log: String,

    /// Optional path to write JSON benchmark output.
    #[arg(long)]
    json: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let release_dir = resolve_release_dir();

    let report = match args.target {
        Target::Selfhosted => run_selfhosted(&args, &release_dir).await?,
        Target::Desktop => run_desktop(&args, &release_dir).await?,
    };

    report::print_markdown(&report);
    if let Some(json_path) = &args.json {
        report::write_json(&report, json_path)?;
    }

    Ok(())
}

async fn run_selfhosted(args: &Args, release_dir: &Path) -> Result<BenchReport> {
    let default_bin = release_dir.join(exe_name("bullastrator"));
    let binary = match &args.binary {
        Some(p) => p
            .canonicalize()
            .with_context(|| format!("Binary not found: {}", p.display()))?,
        None => {
            if !default_bin.exists() {
                bail!("Self-hosted binary not found: {}", default_bin.display());
            }
            default_bin
        }
    };

    let mut size_list = vec![sizes::measure_binary_size(&binary, "self-hosted")?];
    let desktop_bin = release_dir.join(exe_name("bullastrator-desktop"));
    if desktop_bin.exists() {
        size_list.push(sizes::measure_binary_size(&desktop_bin, "desktop")?);
    }
    let bundles = sizes::discover_bundles(release_dir);

    let version = get_binary_version(&binary);
    let use_foreground = supports_foreground_flag(&binary);
    let port = if args.port == 0 {
        pick_free_port()?
    } else {
        args.port
    };
    let sample_interval = Duration::from_millis(args.sample_ms.max(50));

    let workdir = TempDir::new().context("Failed to create temp benchmark directory")?;

    // 1) Fresh DB + encryption key boot.
    let (mut fresh_child, fresh_db_ms) = start_selfhosted(
        &binary,
        workdir.path(),
        port,
        &args.rust_log,
        use_foreground,
    )
    .await?;
    stop_process(&mut fresh_child);

    // 2) Warm boots reusing the DB + key created above.
    let mut warm_runs_ms = Vec::with_capacity(args.runs);
    let mut last_child: Option<Child> = None;
    let total_runs = args.runs.max(1);

    for idx in 0..total_runs {
        let (mut child, elapsed_ms) = start_selfhosted(
            &binary,
            workdir.path(),
            port,
            &args.rust_log,
            use_foreground,
        )
        .await?;
        warm_runs_ms.push(round2(elapsed_ms));
        if idx + 1 == total_runs {
            last_child = Some(child);
        } else {
            stop_process(&mut child);
        }
    }

    let mut child = last_child.context("No warm server instance launched")?;
    let server_pid = child.id();

    let windows_res = async {
        // Brief settle before idle sampling.
        tokio::time::sleep(Duration::from_secs(2)).await;

        let idle_summary = process::sample_window(
            server_pid,
            "idle (no Redis)".to_string(),
            Duration::from_secs_f64(args.idle_seconds.max(1.0)),
            sample_interval,
        )
        .await?;

        let active_duration = Duration::from_secs_f64(args.active_seconds.max(1.0));
        let stop = Arc::new(AtomicBool::new(false));
        let load_stop = Arc::clone(&stop);
        let load_path = args.path.clone();
        let concurrency = args.concurrency.max(1);

        let load_handle = tokio::spawn(async move {
            http_load::run_http_load(port, load_path, active_duration, concurrency, load_stop).await
        });

        let mut active_summary = process::sample_window(
            server_pid,
            format!("active ({}, c={concurrency})", args.path),
            active_duration,
            sample_interval,
        )
        .await?;

        stop.store(true, Ordering::Relaxed);
        let load_result = load_handle.await.context("HTTP load task panicked")?;
        active_summary.http_load = Some(load_result);

        Ok::<_, anyhow::Error>(vec![idle_summary, active_summary])
    }
    .await;

    stop_process(&mut child);
    let windows = windows_res?;

    let mut sorted_warm = warm_runs_ms.clone();
    sorted_warm.sort_by(f64::total_cmp);
    let startup = StartupSummary {
        fresh_db_ms: round2(fresh_db_ms),
        warm_runs_ms,
        warm_median_ms: median(&sorted_warm).map(round2),
        warm_min_ms: sorted_warm.first().copied(),
        warm_max_ms: sorted_warm.last().copied(),
    };

    Ok(BenchReport {
        target: "selfhosted".to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        version: Some(version),
        rust_log: Some(args.rust_log.clone()),
        pid: None,
        sizes: size_list,
        bundles,
        startup: Some(startup),
        windows,
    })
}

async fn run_desktop(args: &Args, release_dir: &Path) -> Result<BenchReport> {
    let pid = args
        .pid
        .context("--target desktop requires --pid <bullastrator-desktop PID>")?;

    let mut size_list = Vec::new();
    let desktop_bin = release_dir.join(exe_name("bullastrator-desktop"));
    if desktop_bin.exists() {
        size_list.push(sizes::measure_binary_size(&desktop_bin, "desktop")?);
    }
    let selfhosted_bin = release_dir.join(exe_name("bullastrator"));
    if selfhosted_bin.exists() {
        size_list.push(sizes::measure_binary_size(&selfhosted_bin, "self-hosted")?);
    }
    let bundles = sizes::discover_bundles(release_dir);

    let summary = process::sample_window(
        pid,
        format!("desktop process tree (pid={pid})"),
        Duration::from_secs_f64(args.idle_seconds.max(1.0)),
        Duration::from_millis(args.sample_ms.max(50)),
    )
    .await?;

    Ok(BenchReport {
        target: "desktop".to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        version: None,
        rust_log: None,
        pid: Some(pid),
        sizes: size_list,
        bundles,
        startup: None,
        windows: vec![summary],
    })
}

async fn start_selfhosted(
    binary: &Path,
    workdir: &Path,
    port: u16,
    rust_log: &str,
    use_foreground: bool,
) -> Result<(Child, f64)> {
    let mut cmd = Command::new(binary);
    cmd.arg("start");
    if use_foreground {
        cmd.arg("-f");
    }
    cmd.arg("-y")
        .arg("-c")
        .arg(workdir.join("config.json"))
        .arg("--bind")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("--db-path")
        .arg(workdir.join("bench.db"))
        .arg("--key-file")
        .arg(workdir.join("bench.key"))
        .env("RUST_LOG", rust_log)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let t0 = Instant::now();
    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to spawn {}", binary.display()))?;

    let ready = http_load::wait_for_health(port, Duration::from_secs(15)).await;
    if let Err(err) = ready {
        stop_process(&mut child);
        return Err(err);
    }

    if let Ok(Some(status)) = child.try_wait() {
        bail!("Server exited prematurely with status {status}");
    }

    Ok((child, t0.elapsed().as_secs_f64() * 1000.0))
}

fn stop_process(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }

    #[cfg(target_os = "linux")]
    {
        // SAFETY: sending SIGTERM to our own spawned child PID.
        let _ = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    let _ = child.kill();
    let _ = child.wait();
}

fn resolve_release_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|crates_dir| crates_dir.join("target").join("release"))
        .unwrap_or_else(|| PathBuf::from("crates/target/release"))
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

fn pick_free_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0").context("Failed to bind ephemeral port")?;
    Ok(listener.local_addr()?.port())
}

fn get_binary_version(binary: &Path) -> String {
    Command::new(binary)
        .arg("--version")
        .output()
        .ok()
        .and_then(|out| {
            let text = if out.stdout.is_empty() {
                out.stderr
            } else {
                out.stdout
            };
            String::from_utf8(text).ok()
        })
        .and_then(|s| s.lines().next().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

fn supports_foreground_flag(binary: &Path) -> bool {
    let Ok(out) = Command::new(binary).args(["start", "--help"]).output() else {
        return false;
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    stdout.contains("--foreground") || stderr.contains("--foreground")
}

fn median(sorted: &[f64]) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted.get(mid).copied()
    } else {
        let a = sorted.get(mid - 1)?;
        let b = sorted.get(mid)?;
        Some((a + b) / 2.0)
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::median;

    #[test]
    fn computes_median() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[10.0]), Some(10.0));
        assert_eq!(median(&[1.0, 2.0, 3.0]), Some(2.0));
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), Some(2.5));
    }
}
