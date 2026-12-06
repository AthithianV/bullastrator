CHANGELOG.web.md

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
