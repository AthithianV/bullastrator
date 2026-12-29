use std::{
    path::Path,
    process::Child,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result};
use tempfile::TempDir;

use crate::{
    cli::Args,
    collectors::{process, sizes},
    models::{BenchReport, StartupSummary},
    net::http,
    server,
};

pub async fn run_selfhosted(args: &Args, release_dir: &Path) -> Result<BenchReport> {
    let binary = server::resolve_selfhosted_binary(args.binary.as_deref(), release_dir)?;

    let mut size_list = vec![sizes::measure_binary_size(&binary, "self-hosted")?];
    let desktop_bin = release_dir.join(server::exe_name("bullastrator-desktop"));
    if desktop_bin.exists() {
        size_list.push(sizes::measure_binary_size(&desktop_bin, "desktop")?);
    }
    let bundles = sizes::discover_bundles(release_dir);

    let version = server::get_binary_version(&binary);
    let use_foreground = server::supports_foreground_flag(&binary);
    let port = if args.port == 0 {
        server::pick_free_port()?
    } else {
        args.port
    };
    let sample_interval = Duration::from_millis(args.sample_ms.max(50));

    let workdir = TempDir::new().context("Failed to create temp benchmark directory")?;

    // 1) Fresh DB + encryption key boot.
    let (mut fresh_child, fresh_db_ms) = server::start_selfhosted(
        &binary,
        workdir.path(),
        port,
        &args.rust_log,
        use_foreground,
    )
    .await?;
    server::stop_process(&mut fresh_child);

    // 2) Warm boots reusing the DB + key created above.
    let mut warm_runs_ms = Vec::with_capacity(args.runs);
    let mut last_child: Option<Child> = None;
    let total_runs = args.runs.max(1);

    for idx in 0..total_runs {
        let (mut child, elapsed_ms) = server::start_selfhosted(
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
            server::stop_process(&mut child);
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
            http::run_http_load(port, load_path, active_duration, concurrency, load_stop).await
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

    server::stop_process(&mut child);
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

pub async fn run_desktop(args: &Args, release_dir: &Path) -> Result<BenchReport> {
    let pid = args
        .pid
        .context("--target desktop requires --pid <bullastrator-desktop PID>")?;

    let mut size_list = Vec::new();
    let desktop_bin = release_dir.join(server::exe_name("bullastrator-desktop"));
    if desktop_bin.exists() {
        size_list.push(sizes::measure_binary_size(&desktop_bin, "desktop")?);
    }
    let selfhosted_bin = release_dir.join(server::exe_name("bullastrator"));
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
