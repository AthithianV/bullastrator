# Plan 8: Benchmarking & Performance Baselines

> Status: **📅 planned** · Cross-cutting performance verification (`scripts/`, `crates/`, `src/`)

Bullastrator ships two targets from one Rust + Svelte 5 codebase: a native
desktop app (`Tauri`) and a single-binary self-hosted web server (`Axum` +
embedded SPA): sitting directly in front of production Redis/BullMQ instances.
A slow Lua script, an unbounded `SCAN`, a bloated WebView bundle, or a subtle
SQLite query regression can turn a lightweight queue inspector into something
that stalls workers or eats gigabytes of RAM.

Plan 8 establishes **reproducible, multi-layer benchmarks** covering what
already exists in the repo and the gaps we still need to automate before v1.0.

---

## Design Principles

1. **Benchmark real Redis and real SQLite.**
   - Consistent with [Plan 15 (Testing & Release)](PLAN_15_TESTING_AND_RELEASE.md),
     queue and storage benchmarks run against real Redis (6.2+/7.x) and real
     SQLite files: never mocked drivers.
2. **Always measure release builds.**
   - Use the workspace release profile (`opt-level = 3`, `lto = "thin"`) in
     `crates/Cargo.toml` and rebuild both `bullastrator` and
     `bullastrator-desktop` before comparing runs.
3. **Measure Redis impact, not just Bullastrator latency.**
   - A fast HTTP response means little if it spiked Redis CPU or saturated
     bandwidth with `KEYS`/`SCAN`/`HGETALL`. Always capture Redis-side stats
     alongside client latency.
4. **Save structured JSON baselines.**
   - Store benchmark outputs as JSON so regressions can be diffed across
     commits and releases rather than judged by eyeballing terminal output.

---

## What Already Exists

- **Runtime footprint harness:** [`scripts/bench-runtime.py`](../scripts/bench-runtime.py)
  (Linux `/proc`, zero external Python dependencies). Measures:
  - **Binary & bundle sizes:** raw binary, stripped copy, `.tar.gz`, and
    discovered `.deb` / `.rpm` / `.AppImage` bundles.
  - **Startup time:** fresh DB + encryption key creation (first boot) and warm
    boots (median/min/max) until `GET /health` returns `200`.
  - **Process-tree RAM & CPU:** RSS avg/peak, `VmHWM` peak, PSS,
    `Private_Dirty`, thread count, and CPU avg/peak across idle and active
    windows (walks child processes, including Tauri WebView helpers).
  - **Basic HTTP load:** RPS and p50/p95/p99 latency against `GET /health`.
- **BullMQ seed/worker script:** `bullastrator_test/index.ts` for spinning up
  named/unnamed BullMQ workers and seeding sample queues against a local Redis
  instance.

### Quick Start

```bash
# Self-hosted binary: sizes, startup, idle & /health load RAM/CPU, RPS, latency
python3 scripts/bench-runtime.py

# Save a baseline JSON to compare before/after changes
python3 scripts/bench-runtime.py \
  --runs 7 \
  --idle-seconds 15 \
  --active-seconds 15 \
  --concurrency 10 \
  --json /tmp/bull-baseline.json

# Desktop app (samples the full process tree, including WebView processes)
python3 scripts/bench-runtime.py --target desktop --pid $(pgrep -f bullastrator-desktop | head -n1)
```

---

## Benchmark Suite

### 1. Runtime Footprint (Size, Startup, RAM, CPU)
Covered today by `scripts/bench-runtime.py` for both self-hosted and desktop
targets. Tracks binary/bundle bloat, cold vs. warm boot latency, idle footprint
(no Redis connected), and CPU/RAM under active load.

### 2. Authenticated & Redis-Backed HTTP API (`bullastrator_web`)
Using `oha`, `wrk`, `hey`, or `k6` against a running `bullastrator` server
connected to a real Redis instance, benchmark the real hot endpoints in
`crates/bullastrator_web/src/routes/`:
- **Read paths:**
  - `GET /queues/sync/{connection_id}`: discovery latency as queue count grows
    (10 / 100 / 500 queues).
  - `GET /queues/{connection_id}/{queue_name}/workers` and `/metrics`.
  - `GET /connections/{connection_id}/queues/{queue_name}/jobs`: shallow vs.
    deep pagination offsets.
  - `POST .../jobs/counts` and `POST .../jobs/data`.
- **Write / bulk paths:**
  - `POST .../jobs`: batch enqueue throughput.
  - `POST .../jobs/retry-filtered`, `promote-filtered`, `delete-state`, and
    `delete-filtered`.
- **Auth & RBAC overhead:** compare `GET /health` (public) against
  `GET /auth/session` and a protected queue endpoint to isolate SQLite session
  lookup and queue-level RBAC check cost.

### 3. BullMQ Driver & Redis Impact (`bullastrator_core`)
Benchmark `bullmq_driver_v5.rs` across a reproducible scale and payload matrix
using a real Redis server:
- **Queue depth:** 1k, 10k, 100k, and 1M jobs per state (`waiting`, `completed`,
  `failed`, `delayed`).
- **Payload size:** small (~200 B), medium (~10 KB), and large (~250 KB–1 MB)
  JSON job payloads.
- **Redis-side cost:** capture command frequency, latency, and slow queries
  while Bullastrator browses and polls queues:
  ```bash
  redis-cli --stat
  redis-cli INFO commandstats
  redis-cli SLOWLOG GET 20
  ```
  Watch specifically for expensive `KEYS`/`SCAN` patterns, slow Lua executions,
  and excessive network bytes/sec during polling.

### 4. Rust Microbenchmarks (`criterion`)
Isolate hot CPU/IO code without HTTP or UI noise:
- **SQLite repositories** (`bullastrator_storage`): `audit_log.rs`, queues,
  folders, tabs, and RBAC permission lookups at 1k / 50k / 500k rows.
- **Fresh DB migrations:** total startup time across all forward-only SQL
  migrations.
- **Crypto overhead:** AES-256-GCM encrypt/decrypt throughput in
  `bullastrator_core::utils::crypto` for stored credentials.
- **BullMQ parsing & filtering:** MessagePack/hash deserialization and filter
  matching on synthetic job payloads.

### 5. Frontend Rendering & Bundle Size (`src/`)
- **Bundle & chunk budgets:** run `npm run build` and track emitted JS/CSS chunk
  sizes (especially heavy dependencies such as CodeMirror, Shiki, and icons).
- **Virtualized list scrolling:** profile `JobList.svelte`
  (`@tanstack/svelte-virtual`) with 10k+ jobs in DevTools Performance (scroll
  FPS, long tasks >50 ms, layout thrashing).
- **Large payload inspection:** measure time-to-render and memory spike when
  opening 100 KB–2 MB JSON jobs in `JobData.svelte` (CodeMirror / Shiki).
- **Search & tab responsiveness:** keystroke-to-result latency in queue/job
  search and multi-tab switching overhead.

### 6. Soak / Memory Leak & Idle Polling Test
Run Bullastrator (desktop app or self-hosted server with active polling clients)
for 30–60+ minutes against live BullMQ workers. Periodically sample:
- RSS and `Private_Dirty`
- Thread count
- Open file descriptors (`ls /proc/<pid>/fd | wc -l`)
- Redis connection count (`CLIENT LIST`)

Verify memory and handles plateau cleanly instead of climbing monotonically.

### 7. Desktop vs. Self-Hosted Comparison
- Compare total process-tree RAM/CPU between the native Axum binary and the
  Tauri + WebKitGTK desktop shell using `scripts/bench-runtime.py`.
- Compare Tauri IPC (`invoke`) latency against localhost HTTP fetch for the same
  `queue_details` and `list_jobs` operations.

---

## What Remains to Build

- Extend `scripts/bench-runtime.py` (or add a companion Redis benchmark script)
  to exercise authenticated, Redis-backed HTTP endpoints (`sync_queues`,
  `list_jobs`, `job_counts`, `queue_workers`, bulk actions) and record
  Redis-side `INFO commandstats` deltas.
- Add a deterministic scale seeder to `bullastrator_test` supporting configurable
  queue counts, job counts per state, and payload sizes.
- Add `criterion` benches for SQLite repositories (`audit_logs`, RBAC lookups),
  migrations, `utils::crypto`, and BullMQ payload decoding.
- Add a repeatable JSON baseline comparison step (and bundle-size check) so
  regressions are caught before cutting releases.
- Capture macOS/Windows startup & memory spot checks for v1.0 (Linux
  `bullastrator` and `bullastrator-desktop` `0.2.8` baselines recorded above).
