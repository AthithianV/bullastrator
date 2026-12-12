# Plan 1: Core & BullMQ Drivers

Status: **✅ done** (living baseline in `crates/bullastrator_core/`)

Headless domain layer for Redis connectivity, BullMQ protocol execution, and
workspace/folder/queue/job/tab/user business logic. Neither Tauri nor Axum is
referenced here.

## Architecture & Boundaries

- **`AppState` (`src/state.rs`)**: Holds the `SqlitePool`, all domain services,
  `ServerSettings`, and cached `RwLock<HashMap<String, RedisConnection>>` +
  `RwLock<HashMap<String, QueueService>>` keyed by `connection_id`.
- **`BullmqDriver` + `DriverRegistry` (`src/bull_drivers/`)**: Trait-based
  abstraction mapping BullMQ versions (currently `"5.x"` via `BullmqV5Driver`)
  to Lua scripts (`lua-scripts/v5/` + `custom/`) and MessagePack (`rmp_serde`)
  argument packing.
- **`services/`**: Enforces workspace/connection authorization before executing
  Redis/SQLite mutations, and serializes per-connection queue discovery via an
  in-memory sync lock (`SyncLockGuard`).

## Feature Milestones

### M1: Redis Connectivity & State Cache
- [x] `deadpool_redis` connection pool creation with optional TLS (`create_redis_url`, `create_redis_connection`)
- [x] Redis `PING` health check (`start_health_check_service`, `test_redis_connection_service`)
- [x] Minimum Redis version guard (`check_redis_version` enforcing Redis 6.2+)
- [x] Per-connection `RedisConnection` and `QueueService` caching in `AppState`
- [x] Cache invalidation when connection settings or credentials are updated

### M2: BullMQ v5 Driver & Lua Script Pipeline
- [x] `BullmqDriver` trait and `DriverRegistry` (`"5.x"` registered)
- [x] Upstream BullMQ v5 Lua scripts embedded via `build.rs` / `scripts/`
- [x] Custom Lua scripts (`lua-scripts/v5/custom/`): `getAllQueues.lua`, `getJobCountInQueue.lua`, `getJobData.lua`, `getJobInQueue.lua`, `getJobLog.lua`, `searchJobInQueue.lua`
- [x] MessagePack argument serialization for job creation (`add_job_args`)

### M3: Queue, Folder & Tab Services
- [x] Queue discovery (`sync_queues`) with concurrent sync lock per `connection_id`
- [x] Queue details (`QueueDetails`: `is_paused`, `version`, `prefix`, `active_workers`) and pause/resume (`pause_queue_service`)
- [x] Folder CRUD, default per-connection folder support, queue-to-folder toggling, and folder/queue reordering (`FolderService`)
- [x] User-scoped tabs CRUD, active tab tracking, and reordering (`TabService`)

### M4: Job Lifecycle & Inspection Services
- [x] List jobs across all BullMQ states (`Wait`, `Active`, `Completed`, `Failed`, `Delayed`, `Paused`, `Prioritized`)
- [x] Single and bulk job retrieval (`get_jobs_by_id_service`, `get_job_data`, `get_job_logs_service`)
- [x] Queue counts by state (`get_job_count_in_queue_service`) and in-queue job search (`search_jobs_in_queue_service`)
- [x] Add job (`add_job_to_queue_service`) and update job payload (`update_job_data_service`)
- [x] Retry single/all failed jobs (`retry_failed_jobs_service`, `retry_all_failed_jobs_service`)
- [x] Promote single/all delayed jobs (`promote_jobs_service`, `promote_all_jobs_service`)
- [x] Delete single/bulk/all-in-state jobs (`delete_jobs_service`, `delete_all_jobs_in_state_service`)

### M5: Typed Errors & Core Tests
- [x] Domain error types in `src/error.rs`
- [x] Integration test harness in `tests/common/mod.rs` covering `user`, `workspace`, `connection`, `tab`, and `utils`

## Verification

```bash
cd crates
cargo test -p bullastrator-core
```
