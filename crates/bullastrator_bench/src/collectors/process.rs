use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::models::WindowSummary;

const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

#[derive(Debug, Clone)]
struct Snapshot {
    timestamp: Instant,
    pids: Vec<u32>,
    rss_bytes: u64,
    hwm_bytes: Option<u64>,
    pss_bytes: Option<u64>,
    private_dirty_bytes: Option<u64>,
    threads: Option<u64>,
    cpu_ticks: Option<u64>,
    sysinfo_cpu_pct: f64,
}

pub async fn sample_window(
    root_pid: u32,
    label: String,
    duration: Duration,
    sample_interval: Duration,
) -> Result<WindowSummary> {
    let mut sys = System::new();
    let refresh_kind = ProcessRefreshKind::nothing()
        .with_memory()
        .with_cpu()
        .with_cmd(UpdateKind::Never);

    let mut snaps = Vec::new();
    // Prime sysinfo CPU baseline.
    let first = take_snapshot(&mut sys, refresh_kind, root_pid);
    if first.pids.is_empty() {
        bail!("Process tree for PID {root_pid} is not running");
    }
    snaps.push(first);

    let deadline = Instant::now() + duration;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let sleep_for = (deadline - now).min(sample_interval);
        tokio::time::sleep(sleep_for).await;

        let snap = take_snapshot(&mut sys, refresh_kind, root_pid);
        if snap.pids.is_empty() {
            break;
        }
        snaps.push(snap);
    }

    if snaps.len() < 2 {
        bail!("Not enough samples collected for window '{label}'");
    }

    let first = snaps
        .first()
        .context("Snapshot buffer unexpectedly empty")?;
    let last = snaps.last().context("Snapshot buffer unexpectedly empty")?;
    let total_dt = (last.timestamp - first.timestamp).as_secs_f64();
    if total_dt <= 0.0 {
        bail!("Invalid sampling duration for window '{label}'");
    }

    let (cpu_avg_pct, cpu_peak_pct) = compute_cpu_stats(&snaps, total_dt);

    let rss_vals: Vec<u64> = snaps.iter().map(|s| s.rss_bytes).collect();
    let hwm_peak_mb = snaps
        .iter()
        .filter_map(|s| s.hwm_bytes)
        .max()
        .map(bytes_to_mb);
    let pss_vals: Vec<u64> = snaps.iter().filter_map(|s| s.pss_bytes).collect();
    let priv_vals: Vec<u64> = snaps.iter().filter_map(|s| s.private_dirty_bytes).collect();
    let thread_vals: Vec<u64> = snaps.iter().filter_map(|s| s.threads).collect();

    Ok(WindowSummary {
        label,
        duration_s: round2(total_dt),
        samples: snaps.len(),
        process_count_max: snaps.iter().map(|s| s.pids.len()).max().unwrap_or(0),
        threads_avg: mean_u64(&thread_vals).map(round1),
        rss_avg_mb: round2(bytes_to_mb(mean_u64(&rss_vals).unwrap_or(0.0) as u64)),
        rss_peak_mb: round2(bytes_to_mb(rss_vals.iter().copied().max().unwrap_or(0))),
        hwm_peak_mb: hwm_peak_mb.map(round2),
        pss_avg_mb: mean_u64(&pss_vals).map(|v| round2(v / BYTES_PER_MB)),
        pss_peak_mb: pss_vals
            .iter()
            .copied()
            .max()
            .map(|v| round2(bytes_to_mb(v))),
        private_dirty_avg_mb: mean_u64(&priv_vals).map(|v| round2(v / BYTES_PER_MB)),
        cpu_avg_pct: round2(cpu_avg_pct),
        cpu_peak_pct: round2(cpu_peak_pct),
        http_load: None,
    })
}

fn take_snapshot(sys: &mut System, refresh_kind: ProcessRefreshKind, root_pid: u32) -> Snapshot {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind);

    let pids = collect_process_tree(sys, root_pid);
    let mut rss_bytes: u64 = 0;
    let mut sysinfo_cpu_pct: f64 = 0.0;

    for &pid in &pids {
        if let Some(proc_info) = sys.process(Pid::from_u32(pid)) {
            rss_bytes = rss_bytes.saturating_add(proc_info.memory());
            sysinfo_cpu_pct += f64::from(proc_info.cpu_usage());
        }
    }

    #[cfg(target_os = "linux")]
    let linux = linux_proc::read_tree(&pids);

    #[cfg(target_os = "linux")]
    {
        Snapshot {
            timestamp: Instant::now(),
            pids,
            rss_bytes: linux.rss_bytes.unwrap_or(rss_bytes),
            hwm_bytes: linux.hwm_bytes,
            pss_bytes: linux.pss_bytes,
            private_dirty_bytes: linux.private_dirty_bytes,
            threads: linux.threads,
            cpu_ticks: linux.cpu_ticks,
            sysinfo_cpu_pct,
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        Snapshot {
            timestamp: Instant::now(),
            pids,
            rss_bytes,
            hwm_bytes: None,
            pss_bytes: None,
            private_dirty_bytes: None,
            threads: None,
            cpu_ticks: None,
            sysinfo_cpu_pct,
        }
    }
}

fn collect_process_tree(sys: &System, root_pid: u32) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, proc_info) in sys.processes() {
        // On Linux, sysinfo exposes OS threads as entries with thread_kind() == Some(..).
        // Skip them so we never double-count a process's own threads as child processes.
        if proc_info.thread_kind().is_some() {
            continue;
        }
        if let Some(parent) = proc_info.parent() {
            children
                .entry(parent.as_u32())
                .or_default()
                .push(pid.as_u32());
        }
    }

    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![root_pid];

    while let Some(pid) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        if sys.process(Pid::from_u32(pid)).is_none() {
            continue;
        }
        result.push(pid);
        if let Some(kids) = children.get(&pid) {
            stack.extend(kids.iter().copied());
        }
    }

    result
}

fn compute_cpu_stats(snaps: &[Snapshot], total_dt: f64) -> (f64, f64) {
    #[cfg(target_os = "linux")]
    if let Some(ticks_per_sec) = linux_proc::clk_tck() {
        let mut rates = Vec::new();
        for pair in snaps.windows(2) {
            let Some(prev) = pair.first() else { continue };
            let Some(curr) = pair.get(1) else { continue };
            let dt = (curr.timestamp - prev.timestamp).as_secs_f64();
            if dt <= 0.0 {
                continue;
            }
            let prev_set: HashSet<u32> = prev.pids.iter().copied().collect();
            let curr_set: HashSet<u32> = curr.pids.iter().copied().collect();
            if prev_set.is_subset(&curr_set) {
                if let (Some(t0), Some(t1)) = (prev.cpu_ticks, curr.cpu_ticks) {
                    if t1 >= t0 {
                        rates.push(100.0 * (t1 - t0) as f64 / (ticks_per_sec * dt));
                    }
                }
            }
        }

        let overall = match (
            snaps.first().and_then(|s| s.cpu_ticks),
            snaps.last().and_then(|s| s.cpu_ticks),
        ) {
            (Some(t0), Some(t1)) if t1 >= t0 => {
                100.0 * (t1 - t0) as f64 / (ticks_per_sec * total_dt)
            }
            _ => 0.0,
        };
        let peak = rates.into_iter().fold(overall, f64::max);
        return (overall, peak);
    }

    // Cross-platform fallback via sysinfo (skip sample 0 which is the baseline refresh).
    let samples = if snaps.len() > 1 { &snaps[1..] } else { snaps };
    let avg = samples.iter().map(|s| s.sysinfo_cpu_pct).sum::<f64>() / samples.len() as f64;
    let peak = samples
        .iter()
        .map(|s| s.sysinfo_cpu_pct)
        .fold(avg, f64::max);
    let _ = total_dt;
    (avg, peak)
}

fn mean_u64(vals: &[u64]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    let sum: u128 = vals.iter().map(|&v| u128::from(v)).sum();
    Some(sum as f64 / vals.len() as f64)
}

fn bytes_to_mb(bytes: u64) -> f64 {
    bytes as f64 / BYTES_PER_MB
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(target_os = "linux")]
mod linux_proc {
    use std::fs;

    #[derive(Default)]
    pub struct TreeProcMetrics {
        pub rss_bytes: Option<u64>,
        pub hwm_bytes: Option<u64>,
        pub pss_bytes: Option<u64>,
        pub private_dirty_bytes: Option<u64>,
        pub threads: Option<u64>,
        pub cpu_ticks: Option<u64>,
    }

    pub fn clk_tck() -> Option<f64> {
        // SAFETY: sysconf with _SC_CLK_TCK is a read-only POSIX query.
        let val = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if val > 0 { Some(val as f64) } else { None }
    }

    pub fn read_tree(pids: &[u32]) -> TreeProcMetrics {
        if pids.is_empty() {
            return TreeProcMetrics::default();
        }

        let mut rss_kb: u64 = 0;
        let mut hwm_kb: u64 = 0;
        let mut threads: u64 = 0;
        let mut cpu_ticks: u64 = 0;
        let mut pss_kb: u64 = 0;
        let mut pss_ok = true;
        let mut priv_dirty_kb: u64 = 0;
        let mut priv_ok = true;
        let mut any_ok = false;

        for &pid in pids {
            let Ok(status) = fs::read_to_string(format!("/proc/{pid}/status")) else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            let Some(ticks) = parse_stat_cpu_ticks(&stat) else {
                continue;
            };

            let (r, h, t) = parse_status(&status);
            rss_kb = rss_kb.saturating_add(r);
            hwm_kb = hwm_kb.saturating_add(h);
            threads = threads.saturating_add(t);
            cpu_ticks = cpu_ticks.saturating_add(ticks);
            any_ok = true;

            match fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
                Ok(rollup) => {
                    let (p, pd) = parse_smaps_rollup(&rollup);
                    match p {
                        Some(v) => pss_kb = pss_kb.saturating_add(v),
                        None => pss_ok = false,
                    }
                    match pd {
                        Some(v) => priv_dirty_kb = priv_dirty_kb.saturating_add(v),
                        None => priv_ok = false,
                    }
                }
                Err(_) => {
                    pss_ok = false;
                    priv_ok = false;
                }
            }
        }

        if !any_ok {
            return TreeProcMetrics::default();
        }

        TreeProcMetrics {
            rss_bytes: Some(rss_kb.saturating_mul(1024)),
            hwm_bytes: Some(hwm_kb.saturating_mul(1024)),
            pss_bytes: pss_ok.then_some(pss_kb.saturating_mul(1024)),
            private_dirty_bytes: priv_ok.then_some(priv_dirty_kb.saturating_mul(1024)),
            threads: Some(threads),
            cpu_ticks: Some(cpu_ticks),
        }
    }

    pub fn parse_status(text: &str) -> (u64, u64, u64) {
        let mut rss_kb = 0;
        let mut hwm_kb = 0;
        let mut threads = 0;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                rss_kb = parse_first_u64(rest).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("VmHWM:") {
                hwm_kb = parse_first_u64(rest).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("Threads:") {
                threads = parse_first_u64(rest).unwrap_or(0);
            }
        }
        (rss_kb, hwm_kb, threads)
    }

    pub fn parse_smaps_rollup(text: &str) -> (Option<u64>, Option<u64>) {
        let mut pss = None;
        let mut priv_dirty = None;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("Pss:") {
                pss = parse_first_u64(rest);
            } else if let Some(rest) = line.strip_prefix("Private_Dirty:") {
                priv_dirty = parse_first_u64(rest);
            }
        }
        (pss, priv_dirty)
    }

    pub fn parse_stat_cpu_ticks(text: &str) -> Option<u64> {
        let rparen = text.rfind(')')?;
        let rest = text.get(rparen + 2..)?;
        let mut fields = rest.split_whitespace();
        let utime: u64 = fields.nth(11)?.parse().ok()?;
        let stime: u64 = fields.next()?.parse().ok()?;
        Some(utime.saturating_add(stime))
    }

    fn parse_first_u64(s: &str) -> Option<u64> {
        s.split_whitespace().next()?.parse().ok()
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::linux_proc;

    #[test]
    fn parses_proc_status_and_smaps_rollup() {
        let status = "Name:\tbullastrator\nVmHWM:\t14000 kB\nVmRSS:\t13700 kB\nThreads:\t11\n";
        assert_eq!(linux_proc::parse_status(status), (13700, 14000, 11));

        let rollup = "Rss:\t13700 kB\nPss:\t9900 kB\nPrivate_Dirty:\t2100 kB\n";
        assert_eq!(
            linux_proc::parse_smaps_rollup(rollup),
            (Some(9900), Some(2100)),
        );
    }

    #[test]
    fn parses_proc_stat_cpu_ticks() {
        let stat = "1234 (bullastrator) S 1 1234 1234 0 -1 4194304 100 0 0 0 42 18 0 0 20 0 11 0";
        assert_eq!(linux_proc::parse_stat_cpu_ticks(stat), Some(60));
    }
}
