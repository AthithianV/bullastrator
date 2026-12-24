#!/usr/bin/env python3
"""
Zero-dependency runtime footprint benchmark for Bullastrator (Linux /proc).

Measures:
  - Binary & package sizes (raw, stripped copy, tar.gz, and release bundles)
  - Startup time:
      * self-hosted: first boot (fresh DB + key) and subsequent boots -> HTTP /health 200
      * desktop: process launch -> optional settle window (or attach via --pid)
  - Process-tree memory: RSS, Peak RSS (VmHWM), PSS, Private_Dirty, and thread count
  - Process-tree CPU%: average and peak over idle and active windows
  - Active HTTP throughput & latency (self-hosted /health probe)

Example:
  python3 scripts/bench-runtime.py
  python3 scripts/bench-runtime.py --runs 7 --idle-seconds 15 --active-seconds 15 --json /tmp/bench.json
  python3 scripts/bench-runtime.py --target desktop --pid $(pgrep -f bullastrator-desktop | head -n1)
"""

from __future__ import annotations

import argparse
import gzip
import http.client
import json
import os
import shutil
import signal
import socket
import statistics
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Tuple


REPO_ROOT = Path(__file__).resolve().parent.parent
RELEASE_DIR = REPO_ROOT / "crates" / "target" / "release"
DEFAULT_SELFHOSTED_BIN = RELEASE_DIR / "bullastrator"
DEFAULT_DESKTOP_BIN = RELEASE_DIR / "bullastrator-desktop"
CLK_TCK = os.sysconf("SC_CLK_TCK")


@dataclass
class SizeMetrics:
    label: str
    path: str
    raw_bytes: int
    stripped_bytes: Optional[int] = None
    targz_raw_bytes: Optional[int] = None
    targz_stripped_bytes: Optional[int] = None


@dataclass
class BundleSize:
    kind: str
    name: str
    size_bytes: int


@dataclass
class ProcSnapshot:
    timestamp: float
    pids: List[int]
    rss_bytes: int
    hwm_bytes: int
    pss_bytes: Optional[int]
    private_dirty_bytes: Optional[int]
    threads: int
    cpu_ticks: int


@dataclass
class WindowSummary:
    label: str
    duration_s: float
    samples: int
    process_count_max: int
    threads_avg: float
    rss_avg_mb: float
    rss_peak_mb: float
    hwm_peak_mb: float
    pss_avg_mb: Optional[float]
    pss_peak_mb: Optional[float]
    private_dirty_avg_mb: Optional[float]
    cpu_avg_pct: float
    cpu_peak_pct: float
    extra: Dict[str, float] = field(default_factory=dict)


@dataclass
class StartupSummary:
    fresh_db_ms: Optional[float]
    warm_runs_ms: List[float]
    warm_median_ms: Optional[float]
    warm_min_ms: Optional[float]
    warm_max_ms: Optional[float]


def fmt_mb(num_bytes: Optional[float]) -> str:
    if num_bytes is None:
        return "n/a"
    return f"{num_bytes / (1024 * 1024):.2f} MB"


def fmt_bytes_mb(num_bytes: Optional[int]) -> str:
    if num_bytes is None:
        return "n/a"
    return f"{num_bytes / (1024 * 1024):.2f} MB"


def pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def is_stripped(binary: Path) -> bool:
    file_cmd = shutil.which("file")
    if not file_cmd:
        return False
    out = subprocess.run(
        [file_cmd, str(binary)],
        capture_output=True,
        text=True,
        check=False,
    ).stdout
    return "stripped" in out and "not stripped" not in out


def make_targz_size(src: Path, arcname: str, tmpdir: Path) -> int:
    out_path = tmpdir / f"{arcname}.{time.monotonic_ns()}.tar.gz"
    with out_path.open("wb") as raw_f:
        with gzip.GzipFile(filename="", mode="wb", compresslevel=6, fileobj=raw_f, mtime=0) as gz_f:
            with tarfile.open(fileobj=gz_f, mode="w") as tf:
                tf.add(src, arcname=arcname)
    return out_path.stat().st_size


def measure_binary_size(binary: Path, label: str) -> SizeMetrics:
    raw_bytes = binary.stat().st_size
    metrics = SizeMetrics(label=label, path=str(binary), raw_bytes=raw_bytes)
    with tempfile.TemporaryDirectory(prefix="bull-size-") as tmp:
        tmpdir = Path(tmp)
        metrics.targz_raw_bytes = make_targz_size(binary, binary.name, tmpdir)

        strip_cmd = shutil.which("strip")
        if strip_cmd and not is_stripped(binary):
            stripped_copy = tmpdir / binary.name
            shutil.copy2(binary, stripped_copy)
            res = subprocess.run([strip_cmd, str(stripped_copy)], capture_output=True, check=False)
            if res.returncode == 0:
                metrics.stripped_bytes = stripped_copy.stat().st_size
                metrics.targz_stripped_bytes = make_targz_size(stripped_copy, binary.name, tmpdir)
        elif is_stripped(binary):
            metrics.stripped_bytes = raw_bytes
            metrics.targz_stripped_bytes = metrics.targz_raw_bytes
    return metrics


def discover_bundles() -> List[BundleSize]:
    bundle_dir = RELEASE_DIR / "bundle"
    if not bundle_dir.exists():
        return []
    found: List[BundleSize] = []
    for kind, pattern in [
        ("deb", "deb/*.deb"),
        ("rpm", "rpm/*.rpm"),
        ("appimage", "appimage/*.AppImage"),
    ]:
        for path in sorted(bundle_dir.glob(pattern)):
            found.append(BundleSize(kind=kind, name=path.name, size_bytes=path.stat().st_size))
    return found


def get_process_tree(root_pid: int) -> List[int]:
    """Return root_pid and all descendant PIDs."""
    children_map: Dict[int, List[int]] = {}
    proc_root = Path("/proc")
    for entry in proc_root.iterdir():
        if not entry.name.isdigit():
            continue
        pid = int(entry.name)
        stat_path = entry / "stat"
        try:
            content = stat_path.read_text()
            rparen = content.rfind(")")
            if rparen == -1:
                continue
            fields = content[rparen + 2 :].split()
            ppid = int(fields[1])
            children_map.setdefault(ppid, []).append(pid)
        except OSError:
            continue

    result: List[int] = []
    stack = [root_pid]
    seen = set()
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        if not (proc_root / str(pid)).exists():
            continue
        seen.add(pid)
        result.append(pid)
        stack.extend(children_map.get(pid, []))
    return result


def read_pid_metrics(pid: int) -> Optional[Tuple[int, int, Optional[int], Optional[int], int, int]]:
    """Return (rss_bytes, hwm_bytes, pss_bytes, private_dirty_bytes, threads, cpu_ticks)."""
    proc_dir = Path("/proc") / str(pid)
    try:
        status_text = (proc_dir / "status").read_text()
        stat_text = (proc_dir / "stat").read_text()
    except OSError:
        return None

    rss_kb = 0
    hwm_kb = 0
    threads = 0
    for line in status_text.splitlines():
        if line.startswith("VmRSS:"):
            rss_kb = int(line.split()[1])
        elif line.startswith("VmHWM:"):
            hwm_kb = int(line.split()[1])
        elif line.startswith("Threads:"):
            threads = int(line.split()[1])

    rparen = stat_text.rfind(")")
    if rparen == -1:
        return None
    fields = stat_text[rparen + 2 :].split()
    utime = int(fields[11])
    stime = int(fields[12])
    cpu_ticks = utime + stime

    pss_kb: Optional[int] = None
    priv_dirty_kb: Optional[int] = None
    try:
        rollup_text = (proc_dir / "smaps_rollup").read_text()
        for line in rollup_text.splitlines():
            if line.startswith("Pss:"):
                pss_kb = int(line.split()[1])
            elif line.startswith("Private_Dirty:"):
                priv_dirty_kb = int(line.split()[1])
    except OSError:
        pass

    return (
        rss_kb * 1024,
        hwm_kb * 1024,
        pss_kb * 1024 if pss_kb is not None else None,
        priv_dirty_kb * 1024 if priv_dirty_kb is not None else None,
        threads,
        cpu_ticks,
    )


def take_snapshot(root_pid: int) -> ProcSnapshot:
    pids = get_process_tree(root_pid)
    rss = 0
    hwm = 0
    pss_total = 0
    pss_ok = True
    priv_total = 0
    priv_ok = True
    threads = 0
    ticks = 0
    live_pids: List[int] = []

    for pid in pids:
        m = read_pid_metrics(pid)
        if m is None:
            continue
        live_pids.append(pid)
        r, h, p, pd, t, c = m
        rss += r
        hwm += h
        if p is None:
            pss_ok = False
        else:
            pss_total += p
        if pd is None:
            priv_ok = False
        else:
            priv_total += pd
        threads += t
        ticks += c

    return ProcSnapshot(
        timestamp=time.monotonic(),
        pids=live_pids,
        rss_bytes=rss,
        hwm_bytes=hwm,
        pss_bytes=pss_total if pss_ok and live_pids else None,
        private_dirty_bytes=priv_total if priv_ok and live_pids else None,
        threads=threads,
        cpu_ticks=ticks,
    )


def sample_window(
    root_pid: int,
    label: str,
    duration_s: float,
    interval_s: float = 0.5,
    extra: Optional[Dict[str, float]] = None,
) -> WindowSummary:
    snaps: List[ProcSnapshot] = [take_snapshot(root_pid)]
    end_time = time.monotonic() + duration_s
    while True:
        remaining = end_time - time.monotonic()
        if remaining <= 0:
            break
        time.sleep(min(interval_s, remaining))
        snap = take_snapshot(root_pid)
        if not snap.pids:
            break
        snaps.append(snap)

    if len(snaps) < 2:
        raise RuntimeError(f"Not enough samples collected for window '{label}'")

    cpu_rates: List[float] = []
    for prev, curr in zip(snaps, snaps[1:]):
        dt = curr.timestamp - prev.timestamp
        if dt <= 0:
            continue
        # Only compute tick delta safely when no PID disappeared mid-interval
        if set(prev.pids).issubset(set(curr.pids)):
            dticks = curr.cpu_ticks - prev.cpu_ticks
            if dticks >= 0:
                cpu_rates.append(100.0 * dticks / (CLK_TCK * dt))

    total_dt = snaps[-1].timestamp - snaps[0].timestamp
    overall_cpu = (
        100.0 * max(0, snaps[-1].cpu_ticks - snaps[0].cpu_ticks) / (CLK_TCK * total_dt)
        if total_dt > 0
        else 0.0
    )

    rss_vals = [s.rss_bytes for s in snaps]
    hwm_vals = [s.hwm_bytes for s in snaps]
    pss_vals = [s.pss_bytes for s in snaps if s.pss_bytes is not None]
    priv_vals = [s.private_dirty_bytes for s in snaps if s.private_dirty_bytes is not None]

    return WindowSummary(
        label=label,
        duration_s=round(total_dt, 2),
        samples=len(snaps),
        process_count_max=max(len(s.pids) for s in snaps),
        threads_avg=round(statistics.mean(s.threads for s in snaps), 1),
        rss_avg_mb=round(statistics.mean(rss_vals) / (1024 * 1024), 2),
        rss_peak_mb=round(max(rss_vals) / (1024 * 1024), 2),
        hwm_peak_mb=round(max(hwm_vals) / (1024 * 1024), 2),
        pss_avg_mb=round(statistics.mean(pss_vals) / (1024 * 1024), 2) if pss_vals else None,
        pss_peak_mb=round(max(pss_vals) / (1024 * 1024), 2) if pss_vals else None,
        private_dirty_avg_mb=round(statistics.mean(priv_vals) / (1024 * 1024), 2)
        if priv_vals
        else None,
        cpu_avg_pct=round(overall_cpu, 2),
        cpu_peak_pct=round(max(cpu_rates), 2) if cpu_rates else round(overall_cpu, 2),
        extra=extra or {},
    )


def get_binary_version(binary: Path) -> str:
    res = subprocess.run([str(binary), "--version"], capture_output=True, text=True, check=False)
    out = (res.stdout or res.stderr).strip()
    return out.splitlines()[0] if out else "unknown"


def supports_foreground_flag(binary: Path) -> bool:
    res = subprocess.run([str(binary), "start", "--help"], capture_output=True, text=True, check=False)
    text = (res.stdout or "") + "\n" + (res.stderr or "")
    return "--foreground" in text


def wait_for_health(port: int, proc: Optional[subprocess.Popen] = None, timeout_s: float = 15.0) -> float:
    start = time.monotonic()
    deadline = start + timeout_s
    while time.monotonic() < deadline:
        if proc is not None and proc.poll() is not None:
            stderr = ""
            if proc.stderr is not None:
                try:
                    stderr = proc.stderr.read().decode("utf-8", errors="replace").strip()
                except OSError:
                    pass
            raise RuntimeError(
                f"Process exited prematurely with code {proc.returncode}"
                + (f": {stderr}" if stderr else "")
            )
        conn: Optional[http.client.HTTPConnection] = None
        try:
            conn = http.client.HTTPConnection("127.0.0.1", port, timeout=0.25)
            conn.request("GET", "/health")
            resp = conn.getresponse()
            resp.read()
            if resp.status == 200:
                return (time.monotonic() - start) * 1000.0
        except OSError:
            time.sleep(0.005)
        finally:
            if conn is not None:
                try:
                    conn.close()
                except OSError:
                    pass
    raise TimeoutError(f"Server did not respond 200 on 127.0.0.1:{port}/health within {timeout_s}s")


def start_selfhosted(
    binary: Path,
    workdir: Path,
    port: int,
    rust_log: str,
    use_foreground: bool,
) -> Tuple[subprocess.Popen, float]:
    config_path = workdir / "config.json"
    db_path = workdir / "bench.db"
    key_path = workdir / "bench.key"
    env = os.environ.copy()
    env["RUST_LOG"] = rust_log

    cmd = [
        str(binary),
        "start",
    ]
    if use_foreground:
        cmd.append("-f")
    cmd.extend([
        "-y",
        "-c",
        str(config_path),
        "--bind",
        "127.0.0.1",
        "--port",
        str(port),
        "--db-path",
        str(db_path),
        "--key-file",
        str(key_path),
    ])

    t0 = time.monotonic()
    proc = subprocess.Popen(
        cmd,
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    try:
        wait_for_health(port, proc=proc)
        elapsed_ms = (time.monotonic() - t0) * 1000.0
        if proc.poll() is not None:
            raise RuntimeError(f"Process exited prematurely with code {proc.returncode}")
        return proc, elapsed_ms
    except Exception:
        stop_process(proc)
        raise


def stop_process(proc: subprocess.Popen, timeout_s: float = 5.0) -> None:
    if proc.poll() is not None:
        return
    try:
        proc.send_signal(signal.SIGTERM)
        proc.wait(timeout=timeout_s)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=2.0)


def percentile(sorted_vals: List[float], pct: float) -> float:
    if not sorted_vals:
        return 0.0
    idx = min(len(sorted_vals) - 1, max(0, int(round((pct / 100.0) * (len(sorted_vals) - 1)))))
    return sorted_vals[idx]


def run_http_load(
    port: int,
    path: str,
    duration_s: float,
    concurrency: int,
    stop_event: threading.Event,
) -> Dict[str, float]:
    latencies_ms: List[float] = []
    errors = 0
    lock = threading.Lock()
    deadline = time.monotonic() + duration_s

    def worker() -> None:
        nonlocal errors
        local_lats: List[float] = []
        local_errs = 0
        conn: Optional[http.client.HTTPConnection] = None
        while not stop_event.is_set() and time.monotonic() < deadline:
            try:
                if conn is None:
                    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=2.0)
                t0 = time.monotonic()
                conn.request("GET", path, headers={"Connection": "keep-alive"})
                resp = conn.getresponse()
                resp.read()
                dt_ms = (time.monotonic() - t0) * 1000.0
                if resp.status == 200:
                    local_lats.append(dt_ms)
                else:
                    local_errs += 1
            except OSError:
                local_errs += 1
                if conn is not None:
                    try:
                        conn.close()
                    except OSError:
                        pass
                    conn = None
        if conn is not None:
            try:
                conn.close()
            except OSError:
                pass
        with lock:
            latencies_ms.extend(local_lats)
            errors += local_errs

    t_start = time.monotonic()
    threads = [threading.Thread(target=worker, daemon=True) for _ in range(concurrency)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    elapsed = max(0.001, time.monotonic() - t_start)

    latencies_ms.sort()
    ok = len(latencies_ms)
    return {
        "requests_ok": float(ok),
        "requests_err": float(errors),
        "rps": round(ok / elapsed, 1),
        "p50_ms": round(percentile(latencies_ms, 50), 3),
        "p95_ms": round(percentile(latencies_ms, 95), 3),
        "p99_ms": round(percentile(latencies_ms, 99), 3),
    }


def benchmark_selfhosted(args: argparse.Namespace) -> Dict[str, object]:
    binary = Path(args.binary).resolve() if args.binary else DEFAULT_SELFHOSTED_BIN
    if not binary.exists():
        raise FileNotFoundError(f"Self-hosted binary not found: {binary}")

    sizes = [measure_binary_size(binary, "self-hosted")]
    if DEFAULT_DESKTOP_BIN.exists():
        sizes.append(measure_binary_size(DEFAULT_DESKTOP_BIN, "desktop"))
    bundles = discover_bundles()

    version = get_binary_version(binary)
    use_foreground = supports_foreground_flag(binary)

    port = args.port or pick_free_port()
    with tempfile.TemporaryDirectory(prefix="bull-bench-") as tmp:
        workdir = Path(tmp)

        # 1) Fresh DB + encryption key first boot
        proc, fresh_ms = start_selfhosted(binary, workdir, port, args.rust_log, use_foreground)
        stop_process(proc)

        # 2) Warm startup trials (reusing DB + key created above)
        warm_runs_ms: List[float] = []
        last_proc: Optional[subprocess.Popen] = None
        for i in range(args.runs):
            p, elapsed_ms = start_selfhosted(binary, workdir, port, args.rust_log, use_foreground)
            warm_runs_ms.append(round(elapsed_ms, 2))
            if i == args.runs - 1:
                last_proc = p
            else:
                stop_process(p)

        assert last_proc is not None
        try:
            # Settle briefly before idle sampling
            time.sleep(2.0)
            idle_summary = sample_window(
                last_proc.pid,
                label="idle (no Redis)",
                duration_s=args.idle_seconds,
                interval_s=0.5,
            )

            # Active HTTP load against /health
            stop_event = threading.Event()
            load_result: Dict[str, float] = {}

            def run_load() -> None:
                load_result.update(
                    run_http_load(
                        port=port,
                        path="/health",
                        duration_s=args.active_seconds,
                        concurrency=args.concurrency,
                        stop_event=stop_event,
                    )
                )

            load_thread = threading.Thread(target=run_load, daemon=True)
            load_thread.start()
            active_summary = sample_window(
                last_proc.pid,
                label=f"active (/health, c={args.concurrency})",
                duration_s=args.active_seconds,
                interval_s=0.5,
            )
            stop_event.set()
            load_thread.join()
            active_summary.extra = load_result
        finally:
            stop_process(last_proc)

    startup = StartupSummary(
        fresh_db_ms=round(fresh_ms, 2),
        warm_runs_ms=warm_runs_ms,
        warm_median_ms=round(statistics.median(warm_runs_ms), 2) if warm_runs_ms else None,
        warm_min_ms=round(min(warm_runs_ms), 2) if warm_runs_ms else None,
        warm_max_ms=round(max(warm_runs_ms), 2) if warm_runs_ms else None,
    )

    return {
        "target": "selfhosted",
        "version": version,
        "rust_log": args.rust_log,
        "sizes": [asdict(s) for s in sizes],
        "bundles": [asdict(b) for b in bundles],
        "startup": asdict(startup),
        "windows": [asdict(idle_summary), asdict(active_summary)],
    }


def benchmark_desktop_pid(args: argparse.Namespace) -> Dict[str, object]:
    if not args.pid:
        raise ValueError("--target desktop requires --pid <bullastrator-desktop PID>")
    sizes = []
    if DEFAULT_DESKTOP_BIN.exists():
        sizes.append(measure_binary_size(DEFAULT_DESKTOP_BIN, "desktop"))
    if DEFAULT_SELFHOSTED_BIN.exists():
        sizes.append(measure_binary_size(DEFAULT_SELFHOSTED_BIN, "self-hosted"))
    bundles = discover_bundles()

    summary = sample_window(
        args.pid,
        label=f"desktop process tree (pid={args.pid})",
        duration_s=args.idle_seconds,
        interval_s=0.5,
    )
    return {
        "target": "desktop",
        "pid": args.pid,
        "sizes": [asdict(s) for s in sizes],
        "bundles": [asdict(b) for b in bundles],
        "startup": None,
        "windows": [asdict(summary)],
    }


def print_markdown_report(report: Dict[str, object]) -> None:
    if report.get("version"):
        print(f"_Self-hosted binary version: `{report['version']}` | `RUST_LOG={report.get('rust_log')}`_\n")
    print("## Binary & Bundle Sizes\n")
    print("| Artifact | Raw | Stripped | .tar.gz (raw) | .tar.gz (stripped) |")
    print("|---|---:|---:|---:|---:|")
    for s in report["sizes"]:
        print(
            f"| {s['label']} (`{Path(s['path']).name}`) "
            f"| {fmt_bytes_mb(s['raw_bytes'])} "
            f"| {fmt_bytes_mb(s['stripped_bytes'])} "
            f"| {fmt_bytes_mb(s['targz_raw_bytes'])} "
            f"| {fmt_bytes_mb(s['targz_stripped_bytes'])} |"
        )

    bundles = report.get("bundles") or []
    if bundles:
        print("\n| Bundle | Size |")
        print("|---|---:|")
        for b in bundles:
            print(f"| `{b['name']}` ({b['kind']}) | {fmt_bytes_mb(b['size_bytes'])} |")

    startup = report.get("startup")
    if startup:
        print("\n## Startup Time (to HTTP `/health` 200)\n")
        print("| Phase | Time |")
        print("|---|---:|")
        print(f"| Fresh DB + key (first boot) | {startup['fresh_db_ms']:.1f} ms |")
        print(
            f"| Existing DB (median of {len(startup['warm_runs_ms'])}) "
            f"| {startup['warm_median_ms']:.1f} ms "
            f"(min {startup['warm_min_ms']:.1f} ms, max {startup['warm_max_ms']:.1f} ms) |"
        )

    print("\n## CPU & Memory (Process Tree via `/proc`)\n")
    print("| Window | Procs | Threads | RSS avg | RSS peak | HWM peak | PSS avg | PrivDirty avg | CPU avg | CPU peak |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for w in report["windows"]:
        pss_avg = f"{w['pss_avg_mb']:.2f} MB" if w["pss_avg_mb"] is not None else "n/a"
        priv_avg = (
            f"{w['private_dirty_avg_mb']:.2f} MB"
            if w["private_dirty_avg_mb"] is not None
            else "n/a"
        )
        print(
            f"| {w['label']} "
            f"| {w['process_count_max']} "
            f"| {w['threads_avg']:.1f} "
            f"| {w['rss_avg_mb']:.2f} MB "
            f"| {w['rss_peak_mb']:.2f} MB "
            f"| {w['hwm_peak_mb']:.2f} MB "
            f"| {pss_avg} "
            f"| {priv_avg} "
            f"| {w['cpu_avg_pct']:.2f}% "
            f"| {w['cpu_peak_pct']:.2f}% |"
        )

    for w in report["windows"]:
        extra = w.get("extra") or {}
        if extra:
            print(
                f"\n**Active HTTP probe ({w['label']}):** "
                f"{extra['rps']:.1f} req/s | "
                f"ok={int(extra['requests_ok'])}, err={int(extra['requests_err'])} | "
                f"p50={extra['p50_ms']:.3f} ms, p95={extra['p95_ms']:.3f} ms, p99={extra['p99_ms']:.3f} ms"
            )
            print(
                "_Note: CPU% above is measured only on the Bullastrator process tree; "
                "the Python load generator runs in this script's separate process._"
            )


def main() -> int:
    parser = argparse.ArgumentParser(description="Benchmark Bullastrator size, startup, RAM, and CPU.")
    parser.add_argument(
        "--target",
        choices=["selfhosted", "desktop"],
        default="selfhosted",
        help="Target to benchmark (default: selfhosted).",
    )
    parser.add_argument("--binary", type=str, default=None, help="Override path to self-hosted binary.")
    parser.add_argument("--pid", type=int, default=None, help="Running PID to sample for --target desktop.")
    parser.add_argument("--port", type=int, default=0, help="Port for self-hosted server (default: free ephemeral).")
    parser.add_argument("--runs", type=int, default=5, help="Number of warm startup trials (default: 5).")
    parser.add_argument("--idle-seconds", type=float, default=10.0, help="Idle sampling window in seconds.")
    parser.add_argument("--active-seconds", type=float, default=10.0, help="Active HTTP load window in seconds.")
    parser.add_argument("--concurrency", type=int, default=10, help="Concurrent HTTP clients for active load.")
    parser.add_argument("--rust-log", type=str, default="warn", help="RUST_LOG level (default: warn).")
    parser.add_argument("--json", type=str, default=None, help="Optional path to write JSON results.")
    args = parser.parse_args()

    if args.target == "selfhosted":
        report = benchmark_selfhosted(args)
    else:
        report = benchmark_desktop_pid(args)

    print_markdown_report(report)

    if args.json:
        out_path = Path(args.json)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(report, indent=2) + "\n")
        print(f"\nSaved JSON report to {out_path}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
