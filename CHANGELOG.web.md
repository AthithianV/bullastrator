CHANGELOG.web.md

### [0.3.0] - 29-12-2026

#### Added
- **Admin User Provisioning & Password Setup Links**:
  - Added migration `m2026_12_26_01_add_password_setup_tokens.sql` and single-use password setup token flows (`POST /users`, `POST /users/{user_id}/setup-token`, `POST /auth/set-password`, `GET /auth/register` status).
  - Closed self-registration automatically after the first account (`GLOBAL_ADMIN`) is created, and added the `/set-password` UI (`SetPasswordPage.svelte`).
- **Queue Obliteration**:
  - Added `POST /queues/{connection_id}/{queue_name}/obliterate` (`EDITOR`-gated, active-job check when `force = false`, auto-pause, batched `obliterate-2.lua` loop, and SQLite cleanup) with `queue.obliterate` audit logging.
  - Added the **Obliterate Queue** button and `ObliterateQueueDialog` beside Pause/Resume in `QueueToolbar` requiring exact queue-name confirmation with an optional **Force obliterate** checkbox.
- **Job Search Filters & Limits**:
  - Added **Not Equal** (`negate`) operator support, **Timestamp** filtering (`gte`/`lte`), and bounded search limits (`MAX_SEARCH_BATCH_SIZE = 500`, `MAX_SEARCH_MATCH_LIMIT = 250`) across `searchJobInQueue.lua`, `JobService`, and the job search UI.
- **Folder View Pagination**:
  - Added paginated Folder View endpoints, services, hooks, and UI controls.
- **Benchmark Suite**:
  - Added the cross-platform `bullastrator-bench` workspace crate (`runtime`, `api`, and `bundle` modes using `sysinfo`, Linux `/proc`, async `tokio`/`hyper`, and ephemeral Redis `INFO commandstats`/`SLOWLOG`), replacing `scripts/bench-runtime.py`.
- **Audit Logging Coverage**:
  - Recorded `user.logout`, `role.create`, `role.update`, `role.delete`, `workspace.member_add`, `workspace.member_update`, `workspace.member_remove`, `queue.obliterate`, and `audit_log.clear` events in `audit_logs`.
- **Tests**:
  - Added integration test suites covering RBAC API paths, user provisioning, secure session cookies, security guards, folder pagination, and search filters/limits.

#### Changed
- **Redis & Lua Script Performance**:
  - Added per-connection Lua script SHA caching (`RedisConnection::ensure_script_loaded` and `JobService::query_script_pipe`) with automatic `NOSCRIPT` reload/retry across pipelined job actions, and removed redundant `script.load_async` calls on `invoke_async` paths.
  - Switched `RedisConnection::client_list()` and `QueueService::get_queue_metrics_service()` from `direct_connection()` to `self.redis.pool`, eliminating per-request TCP handshakes and `CLIENT SETINFO` commands.
  - Reduced `QueueService::sync_queues` `SCAN COUNT` from `5000` to `500` and deferred SQLite upserts until the scan finishes.
- **SQLite Concurrency & Auth Lookup**:
  - Enabled `WAL` journal mode, `synchronous = NORMAL`, and a `5s` `busy_timeout` in `initialize_database_at`.
  - Combined `get_user_id` and `is_global_admin` into a single live `JOIN` query (`get_session_user`) inside `auth_middleware`, halving DB round-trips on every protected route.
- **Asset Optimization**:
  - Resized and compressed `static/favicon.png` (`64×64`) and `static/logo.png` (`256×256`), shrinking the gzipped frontend bundle from `3.02 MB` to `2.18 MB`.
- **Audit Log Events**:
  - Split `folder.toggle_queue` into `folder.add_queue` and `folder.remove_queue`, populating `queue_name`, description, and metadata.
- **Job List & Audit Log UI**:
  - Updated `getJobInQueue.lua` to support `attemptsMade`, improved job list row hover highlighting, and adjusted audit log table text sizing.
- **Docs & Tooling**:
  - Added `PLAN_8_BENCHMARKING.md`, added plans for OIDC, Flows, Alerts, MCP, and AI Panel (re-numbering later plans `9–16`), added the `bullastrator-release` skill, and removed `Todo.md`.

#### Fixed
- **Tab Focus on Close**:
  - Moved `moveToNextTabOnClose` (and `set_active_tab` persistence) into `useDeleteTab` so programmatic tab closes (such as after obliterating a queue) move focus cleanly to the next tab.
- **Authorization & Cookie Hardening**:
  - Returned typed `WorkspacePermissionError::Denied` errors (`403 Forbidden`) for cross-workspace connection and folder/queue permission refusals instead of generic errors.
  - Ensured `session` cookies are always marked `HttpOnly`, `SameSite=Lax`, and `Secure` across register, login, logout, and password setup.

### [0.2.8] - 24-12-2026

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
  - Updated `bullastrator_web` and `bullastrator_cli` to skip initializing `tracing_subscriber` by default in release builds unless `RUST_LOG` is explicitly set (keeping `debug`/`info` defaults in dev builds).
  - Gated `console.info`, `console.error`, and `tauriLogError` calls in `invokeWrapper.ts` behind `import.meta.env.DEV`.

### [0.2.7] - 21-12-2026

#### Added
- **Granular Folder & Queue RBAC**:
  - Added migration `m2026_12_20_02_add_folder_queue_roles.sql` restoring `user_folder_roles` and `user_queue_roles` (`VIEWER`/`EDITOR`) and adding `folder_scope` and `queue_scope` (`'SELECTED' | 'ALL'`) to `user_connection_roles` (migrating existing grants as `'ALL'` and defaulting new grants to `'SELECTED'`).
  - Enforced least-privilege access and precedence (admin bypass → explicit queue role → folder inheritance → connection scope fallback) across `ConnectionService`, `FolderService`, `QueueService`, `JobService::for_queue_user`, and web API controllers, returning effective roles with folder/queue metadata and filtering `All Queues` and batch count requests.
  - Added **Folders** and **Queues** tabs, `Read (Viewer)` / `Write (Editor)` selectors, connection scope toggles (`Selected`/`All`), connection filter dropdown, and `Workspace · Connection` grouping in `RoleManagement`, and gated `QueueToolbar`/`FolderTab`/`FolderCommands` editing on effective per-resource roles.
  - Added cascading cleanup for `user_folder_roles` and `user_queue_roles` when removing workspace members or connection roles.
- **Global Admin Management**:
  - Added `PATCH /users/{user_id}/role` (`UserService::update_global_role` / `UserRepository::update_role`) with audit logging so Global Admins can promote or demote other users, while preventing removal of Global Admin access from the first created user or the last remaining Global Admin.
  - Added `isFirstUser` on `User`, inline **Global Admin** badges in the `UserManagementPanel` sidebar and selected-user header, and a **Make Global Admin** / **Remove Global Admin** button on the user header row (hidden for the first user).
- **Queue Workers & Metrics**:
  - Added `GET /queues/{connection_id}/{queue_name}/{workers,metrics}` endpoints and `QueueWorkersDialog` / `QueueMetricsDialog` in `QueueToolbar` powered by `bullmq::Queue`.
- **Filtered Bulk Job Operations**:
  - Added `POST .../jobs/{retry,promote,delete}-filtered` endpoints and **Retry Filtered**, **Promote Filtered**, and **Delete Filtered** actions in `QueueToolbar`.
- **Audit Log / Action History**:
  - Added admin-only persistent audit logging (`m2026_12_20_01_add_audit_logs.sql`, `GET`/`DELETE /audit-logs`) recording metadata for mutating user, job, queue, connection, folder, and workspace actions.
  - Added the `AuditLogTab` workspace view with debounced search/resource filters, connection filter dropdown, virtualized infinite scrolling, single-line truncated summaries with scrollable tooltips, and a resizable JSON metadata side panel.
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
- **Dev Proxy**:
  - Added a Vite dev proxy in `vite.config.js` forwarding API routes (including query strings) to `http://127.0.0.1:3000` to avoid CORS errors in local development.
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
- **Single-Binary CLI & Embedded Web Server (`bullastrator_cli`)**:
  - Embedded the SvelteKit frontend bundle inside `bullastrator_web` so one binary serves both the UI and Axum API.
  - Added `clap`-based CLI subcommands (`start`, `stop`, `restart`, `status`, `logs`, `init`/`configure`, `config`, `update`) with interactive first-run onboarding, `--non-interactive` flags, background service management, and theme color presets.
  - Added Linux signed self-updates (`bullastrator update` / `--check`) verified with SHA-256 and Minisign, alongside `scripts/install.sh`.
- **Headless Encryption Key Persistence**:
  - Persisted a `0600` `encryption.key` file next to `config.json` (with `BULLASTRATOR_ENCRYPTION_KEY` precedence) so encrypted Redis passwords survive headless VM reboots.
- **Tab State Persistence**:
  - Persisted per-status selected job, active job details tab, and `JobView` pane size inside `QueueTab` state (`statusStates`) with optimistic tab updates in `useUpdateTab`.

#### Changed
- **Same-Origin Web API**:
  - Updated the web client to target `window.location.origin` directly, removing hardcoded CORS origin lists and `BullastratorRuntimeConfig`.
- **Tab & Query Performance**:
  - Updated `TabContainer` to render only the active tab and gated folder, job detail, job log, and job count queries on active-tab visibility for snappier tab switching.

#### Fixed
- **VPN Restriction Errors**:
  - Returned explicit `403` JSON error messages from `vpn_restriction_middleware` when client IPs are outside private/VPN ranges or connection metadata is unavailable.
- **Default Connection Folders**:
  - Added migration `m2026_12_12_01_ensure_default_folders.sql` to ensure every Redis connection has its default folder.

### [0.2.5] - 06-12-2026

#### Added
- **User & Role Management (RBAC)**:
  - Introduced global account roles (`GLOBAL_ADMIN`, `USER`) with automatic `GLOBAL_ADMIN` assignment for the first registered user and migration backfill (`m2026_12_06_03_backfill_global_admin.sql`).
  - Scoped workspace membership roles to `ADMIN` and `MEMBER` (`m2026_12_06_02_workspace_member_admin_roles.sql`), restricting workspace creation (`POST /workspaces`) and `/users` + `/roles*` endpoints to `GLOBAL_ADMIN`, and workspace/connection administration to workspace `ADMIN` or `GLOBAL_ADMIN`.
  - Added connection-level roles (`VIEWER`, `EDITOR`) in `user_connection_roles` (`m2026_12_06_01_simplify_roles.sql`) inherited by folders, queues, and jobs, with automatic cascade cleanup when removing workspace members.
  - Added `UserManagementPanel` and `RoleManagement` UI in `WebTitlebar` for `GLOBAL_ADMIN` users with search and infinite-scroll pagination across Workspaces and Connections tabs, alongside a logout button.
- **Viewer / Read-Only UI Mode**:
  - Enforced role-based UI controls across `Explorer`, `FolderList`, `FolderTab`, `QueueToolbar`, `JobView`, `JobData`, `Editor` (`readOnly` mode), `WorkspaceSelector`, `EmptyWorkspace`, and `EmptyConnectionSideBar`, and disabled mutating folder/queue keyboard shortcuts for `VIEWER` users.
- **Connection Password Encryption**:
  - Added AES-256-GCM encryption (`enc:v1:`) for stored Redis connection passwords using `BULLASTRATOR_ENCRYPTION_KEY` (or OS keychain when available), with automatic encryption-on-read for legacy plaintext passwords.
- **About & Release Notes Modal**:
  - Added an info button (`AppInfoButton`) in `WebTitlebar` showing the app name, version, GitHub star link, and the latest web changelog.

#### Changed
- **User-Scoped Tabs**:
  - Scoped `tabs` by `(id, user_id)` with per-user `is_active` tracking (`m2026_12_06_04_user_scoped_tabs.sql`), and ensured multi-user folder renames sync matching tabs without failing on tab ownership.
- **Web Session Logout**:
  - Updated `POST /auth/logout` to revoke and clear the HTTP-only `session` cookie directly without requiring a token payload.
- **Runtime Detection**:
  - Replaced `PUBLIC_IS_WEB` build-time environment checks with dynamic runtime detection (`runtime.isWeb`).
- **UI & Forms**:
  - Redesigned `EmptyWorkspace` with clear messaging for unassigned non-admin users.
  - Moved `QueueSearch` into `WebTitlebar`, unified `ConfirmActionDialog` with optional typed-text confirmation (`requiredText`), and refined `LoginPage`, `RegisterPage`, `DialogWrapper`, and `ColorPicker` layouts.

#### Fixed
- Passed the acting user ID separately from the target user ID in `WorkspaceService::update_member` and `remove_member` so permission checks evaluate the actor rather than the target user.
- Prevented concurrent queue syncs on the same connection using a backend sync lock and surfaced active `isSyncing` state in `Explorer`.
- Invalidated cached Redis and queue clients in `AppState` when a connection is updated so credential or option changes apply immediately.
- Returned `null` instead of an error when a user has no active workspace (`active_optional`).
- Fixed `TabContainer` behavior when closing the last open tab and prevented redundant active-tab mutations.
