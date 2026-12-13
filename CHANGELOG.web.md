CHANGELOG.web.md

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
