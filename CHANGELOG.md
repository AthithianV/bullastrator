CHANGELOG.md

### [0.2.8] - 24-12-2026

#### Fixed
- **Queue Workers Visibility**:
  - Bypassed `bullmq::Queue` in `QueueService::get_queue_workers_service` and `get_queue_details_service` by querying Redis `CLIENT LIST` directly via `RedisConnection::direct_connection()` (`5s` connect / `10s` response timeouts), avoiding the `500 ms` default `redis-rs` timeout and `update_meta()` write.
  - Added `parse_queue_workers_from_client_list` to match unnamed and named BullMQ workers (`{prefix}:{base64(queue)}[:w:*]`) scoped to the configured Redis database.
- **Queue Metrics Reliability & Performance**:
  - Replaced `self.redis.queue()` in `QueueService::get_queue_metrics_service` with the bundled `getMetrics-2.lua` script (`BullmqV5Driver::get_metrics`) and lightweight `ZREVRANGE` + pipelined `HMGET` (`timestamp`, `processedOn`, `finishedOn`) calls over a single `direct_connection()`.
  - Eliminated the `500 ms` default timeout, the per-poll `HSET <queue>:meta` write from `bullmq::Queue::with_options()`, and full-hash hydration of up to 200 completed/failed jobs.

#### Changed
- **Production Logging**:
  - Gated `tauri-plugin-log` registration and log calls behind `#[cfg(debug_assertions)]` in `bullastrator_desktop` so release desktop builds do not register the log plugin, write log files, or emit debug logs to stdout.
  - Gated `console.info`, `console.error`, and `tauriLogError` calls in `invokeWrapper.ts` behind `import.meta.env.DEV`.

### [0.2.7] - 21-12-2026

#### Added
- **Queue Workers & Metrics**:
  - Added `QueueWorkersDialog` and `QueueMetricsDialog` in `QueueToolbar` powered by `bullmq::Queue` (`get_queue_workers` and `get_queue_metrics`), surfacing active worker connections, throughput, error rate, response time, and process time across `15m`/`1h`/`6h`/`24h` windows.
- **Filtered Bulk Job Operations**:
  - Added **Retry Filtered**, **Promote Filtered**, and **Delete Filtered** actions (`retry_filtered_jobs`, `promote_filtered_jobs`, `delete_filtered_jobs`) so users can run bulk operations on matching jobs without loading every page into the UI.
- **Audit Log / Action History**:
  - Added admin-only persistent audit logging (`m2026_12_20_01_add_audit_logs.sql`, `AuditLogService`, `get_audit_logs`, `clear_audit_logs`) recording metadata for mutating job, queue, connection, folder, and workspace actions.
  - Added the `AuditLogTab` workspace view (opened from the `Explorer` header) with debounced search/resource filters, connection filter dropdown, virtualized infinite scrolling, single-line truncated summaries with scrollable tooltips, and a resizable JSON metadata side panel.
- **Export Failed Reasons & Pagination**:
  - Converted job export (`JobExportData`) to infinite pagination (100 jobs per page) with a **Load More** button, loaded-count indicator, `InfiniteScanLoader`, virtualized rendering (`@tanstack/svelte-virtual`), and a **Show Failed Reason** checkbox (`includeFailedReason` in `getJobData.lua`).
- **Context Menus**:
  - Added shared `ContextMenu` UI components (`bits-ui`) and right-click context menus for connections (`Explorer`) and custom folders (`FolderCommands`).

#### Changed
- **Explorer & Live Queue Sync UX**:
  - Replaced connection/folder dropdowns with contextual `Explorer` header actions based on selection and right-click menus, and refreshed folder/edit icons (`FolderPen`, `SquarePen`, bold filled `Folder`).
  - Updated `QueueService::sync_queues` to persist discovered queue batches incrementally, automatically open the connection's **All Queues** tab on sync start without locking focus, and poll while scanning with an in-tab scanning banner.
- **Bulk Job Actions & Confirmations**:
  - Migrated `promote_all_jobs`, `retry_all_failed_jobs`, and `delete_all_jobs_in_state` (when not removing children) to `bullmq::Queue` APIs (`promote_jobs`, `retry_jobs`, `clean`).
  - Removed the `RetryStrategy` option (`ToFront`/`ToBack`) so retries always use the default FIFO behavior.
  - Removed the typed confirmation prompt (`requiredText`) from `ConfirmActionDialog`.
- **Editor & Tooltips**:
  - Added read-only/large-document optimizations (`LARGE_DOC_THRESHOLD`) in `Editor` and fixed tooltip/scroll styling (`max-w-md max-h-48 overflow-auto`) on `TooltipContent`.
- **Cleanup**:
  - Removed the unused `getAllQueues.lua` script path and `crates/bullastrator_cli/README.md`.

#### Fixed
- **Workspace Switching**:
  - Automatically switched the active workspace to a newly created workspace, and switched to another accessible workspace when deleting the active workspace.
- **Folder View Tab Focus**:
  - Fixed clicking an already-open queue in Folder View (`QueueJobCount`) so it activates the existing tab and syncs sidebar selection.
- **Add Job Button Count**:
  - Fixed the `JobForm` submit button to display the parsed JSON job count instead of the raw payload string length.
- **Queue Sync Repository Bug**:
  - Removed a duplicate `.bind(name)` parameter in `QueueRepository::sync_all_queues`.

### [0.2.6] - 14-12-2026

#### Added
- **Tab State Persistence**:
  - Persisted per-status selected job, active job details tab, and `JobView` pane size inside `QueueTab` state (`statusStates`) with optimistic tab updates in `useUpdateTab`.

#### Changed
- **Tab & Query Performance**:
  - Updated `TabContainer` to render only the active tab and gated folder, job detail, job log, and job count queries on active-tab visibility for snappier tab switching.

#### Fixed
- **Default Connection Folders**:
  - Added migration `m2026_12_12_01_ensure_default_folders.sql` to ensure every Redis connection has its default folder.

### [0.2.5] - 06-12-2026

#### Added
- **Connection Password Encryption**:
  - Added AES-256-GCM encryption (`enc:v1:`) for stored Redis connection passwords using OS keychain storage (`keyring`) or `BULLASTRATOR_ENCRYPTION_KEY`, with automatic encryption-on-read for legacy plaintext passwords.
- **About & Release Notes Modal**:
  - Added an info button (`AppInfoButton`) in the titlebar showing the app name, desktop version, GitHub star link, and the latest desktop changelog.

#### Changed
- **Desktop Updater**:
  - Moved the desktop auto-update experience from `UpdateToaster` to an `UpdateButton` popover in `TitleBar`.
- **Confirmation Dialogs**:
  - Unified action confirmations on `ConfirmActionDialog` with optional typed-text confirmation (`requiredText`).
- **Runtime Detection**:
  - Replaced `PUBLIC_IS_WEB` build-time environment checks with dynamic Tauri runtime detection (`runtime.isDesktop` / `runtime.isWeb`).
- **UI & Branding**:
  - Redesigned `EmptyWorkspace` as a full-page wrapper.
  - Moved `QueueSearch` into a shared header slot in `TitleBar`, refined `DialogWrapper`, `ColorPicker`, and `JobView` styling, and updated desktop/mobile application icons.

#### Fixed
- Prevented concurrent queue syncs on the same connection using a backend sync lock and surfaced active `isSyncing` state in `Explorer`.
- Invalidated cached Redis and queue clients in `AppState` when a connection is updated so credential or option changes apply immediately.
- Returned `null` instead of an error when no active workspace is set (`active_optional`).
- Fixed `TabContainer` behavior when closing the last open tab and prevented redundant active-tab mutations.

### [0.2.4] - 03-11-2026
- Added workspace management with case-insensitive duplicate-name validation across the user's workspaces.
- Prevented submitting empty, duplicate, or unchanged workspace names, and preserved form values when workspace operations fail.
- Opened job details with a single click and fixed the first opened job remaining in a loading state.
- Fixed Job View loading behavior during job refetches and added a message when a job is no longer found.
- Closed Job View after promoting, deleting, or retrying a job.

### [0.2.3] - 24-10-2026
- Added a skeleton loading state for Job View, keeping the selected job header visible while details load.
- Added job summary data from the job list for faster Job View header rendering.
- Debounced job detail and log requests to reduce API calls while navigating jobs with the keyboard.
- Updated refresh shortcuts to `Ctrl/Cmd + Shift + R` to avoid conflicting with browser refresh.
- Prevented queue shortcuts from triggering while editing job data or using dialogs.
- Improved Job View and job data editor presentation.

### [0.2.2] - 19-10-2026
- Every Connection will have default folder that will have all queues in the connection. This is not editable.
- Added Short cut support for both folder and Queue Views.
- Search Queue inside Folder View
- Improve UI for Search Command

### [0.2.1] - 17-10-2026
- Show Workers in Folder View.
- Changes Card color for Queues inside Folder View.

## [0.2.0] - 2026-09-16

### Added

- Redis connection management
- BullMQ queue browser
- Queue search
- Job inspection
- Job retry
- Job deletion
- Delayed job promotion
- Queue folders
- Multiple queue tabs
- Bulk job operations
- Folders
