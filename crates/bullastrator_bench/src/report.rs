use std::{fs, path::Path};

use anyhow::{Context, Result};

use crate::types::BenchReport;

pub fn print_markdown(report: &BenchReport) {
    let mut header = format!("_Platform: `{}/{}`", report.os, report.arch);
    if let Some(version) = &report.version {
        header.push_str(&format!(" | Binary: `{version}`"));
    }
    if let Some(rust_log) = &report.rust_log {
        header.push_str(&format!(" | `RUST_LOG={rust_log}`"));
    }
    header.push('_');
    println!("{header}\n");

    println!("## Binary & Bundle Sizes\n");
    println!("| Artifact | Raw | Stripped | .tar.gz (raw) | .tar.gz (stripped) |");
    println!("| --- | ---: | ---: | ---: | ---: |");
    for s in &report.sizes {
        let name = Path::new(&s.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| s.path.clone());
        println!(
            "| {} (`{name}`) | {} | {} | {} | {} |",
            s.label,
            fmt_bytes_mb(Some(s.raw_bytes)),
            fmt_bytes_mb(s.stripped_bytes),
            fmt_bytes_mb(s.targz_raw_bytes),
            fmt_bytes_mb(s.targz_stripped_bytes),
        );
    }

    if !report.bundles.is_empty() {
        println!("\n| Bundle | Size |");
        println!("| --- | ---: |");
        for b in &report.bundles {
            println!(
                "| `{}` ({}) | {} |",
                b.name,
                b.kind,
                fmt_bytes_mb(Some(b.size_bytes))
            );
        }
    }

    if let Some(startup) = &report.startup {
        println!("\n## Startup Time (to HTTP `/health` 200)\n");
        println!("| Phase | Time |");
        println!("| --- | ---: |");
        println!(
            "| Fresh DB + key (first boot) | {:.1} ms |",
            startup.fresh_db_ms
        );
        if let (Some(med), Some(min), Some(max)) = (
            startup.warm_median_ms,
            startup.warm_min_ms,
            startup.warm_max_ms,
        ) {
            println!(
                "| Existing DB (median of {}) | {med:.1} ms (min {min:.1} ms, max {max:.1} ms) |",
                startup.warm_runs_ms.len(),
            );
        }
    }

    println!("\n## CPU & Memory (Process Tree)\n");
    println!(
        "| Window | Procs | Threads | RSS avg | RSS peak | HWM peak | PSS avg | PrivDirty avg | CPU avg | CPU peak |",
    );
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for w in &report.windows {
        println!(
            "| {} | {} | {} | {:.2} MB | {:.2} MB | {} | {} | {} | {:.2}% | {:.2}% |",
            w.label,
            w.process_count_max,
            fmt_opt(w.threads_avg, 1, ""),
            w.rss_avg_mb,
            w.rss_peak_mb,
            fmt_opt(w.hwm_peak_mb, 2, " MB"),
            fmt_opt(w.pss_avg_mb, 2, " MB"),
            fmt_opt(w.private_dirty_avg_mb, 2, " MB"),
            w.cpu_avg_pct,
            w.cpu_peak_pct,
        );
    }

    for w in &report.windows {
        if let Some(load) = &w.http_load {
            println!(
                "\n**Active HTTP probe ({}):** {:.1} req/s | ok={}, err={} | min={:.3} ms, mean={:.3} ms, p50={:.3} ms, p95={:.3} ms, p99={:.3} ms, p99.9={:.3} ms, max={:.3} ms",
                w.label,
                load.rps,
                load.requests_ok,
                load.requests_err,
                load.min_ms,
                load.mean_ms,
                load.p50_ms,
                load.p95_ms,
                load.p99_ms,
                load.p999_ms,
                load.max_ms,
            );
            println!(
                "_Note: Async `tokio`/`hyper` HTTP load generator runs inside `bullastrator-bench`, separate from the measured server process tree._",
            );
        }
    }
}

pub fn write_json(report: &BenchReport, out_path: &Path) -> Result<()> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory {}", parent.display()))?;
        }
    }
    let json = serde_json::to_string_pretty(report).context("Failed to serialize report")?;
    fs::write(out_path, format!("{json}\n"))
        .with_context(|| format!("Failed to write {}", out_path.display()))?;
    println!("\nSaved JSON report to {}", out_path.display());
    Ok(())
}

fn fmt_bytes_mb(bytes: Option<u64>) -> String {
    match bytes {
        Some(b) => format!("{:.2} MB", b as f64 / (1024.0 * 1024.0)),
        None => "n/a".to_string(),
    }
}

fn fmt_opt(val: Option<f64>, decimals: usize, suffix: &str) -> String {
    match val {
        Some(v) => format!("{v:.decimals$}{suffix}"),
        None => "n/a".to_string(),
    }
}
