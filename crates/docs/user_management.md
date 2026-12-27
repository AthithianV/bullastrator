# User Management & Roles

This document describes how user accounts, authentication, workspaces, and role-based access control (RBAC) work across Bullastrator (`bullastrator_storage`, `bullastrator_core`, `bullastrator_web`, `bullastrator_desktop`, and the Svelte frontend).

---

## 1. Architecture Overview

Bullastrator separates **global identity** from **scoped resource permissions**:

1. **Global Account Role (`users.role`)**:
   - `GLOBAL_ADMIN` — System-wide administrator with access to User Management, Role Management, and all workspaces, connections, folders, queues, and jobs.
   - `USER` — Standard user whose access is strictly scoped by workspace membership and explicit connection roles.
2. **Workspace Role (`workspace_members.role`)**:
   - `MEMBER`, `ADMIN`
3. **Connection Role (`user_connection_roles.role`)**:
   - `VIEWER`, `EDITOR` (required for `MEMBER` users to access a connection).
4. **Folders, Queues, and Jobs**:
   - Inherit the user's **effective connection role** directly. There are no separate folder-level or queue-level role tables.

---

## 2. User Registration, Authentication & Sessions

### First-User Bootstrap
- The very first user inserted into the `users` table automatically receives `role = 'GLOBAL_ADMIN'`.
- Every user created after the first receives `role = 'USER'` unless the creating admin asks for `GLOBAL_ADMIN`.
- Implemented in `UserRepository::register` and `UserRepository::create_default_user` (`crates/bullastrator_storage/src/repositories/user.rs`), with migration `m2026_12_06_03_backfill_global_admin.sql` backfilling the earliest user as `GLOBAL_ADMIN` if none exists.

### Account Creation (`UserService`)
Self-service registration is **closed**. `POST /auth/register` is accepted only while the
`users` table is empty, so it can create the first global admin and nothing else; after
that it fails with "Registration is closed". `GET /auth/register` reports `{ "open": bool }`
so the sign-in screen can hide the link. This closes the review finding that anyone who
could reach the server could create an account.

Every later account is created by a global admin:
- `POST /users` (global admin only) creates an account with `password_hash = NULL`, which
  cannot sign in, and returns a `PasswordSetupGrant { user, setupToken, expiresAt }`. The
  raw token is shown **once** and never stored — only its SHA-256 digest goes in
  `password_setup_tokens` (migration `m2026_12_26_01_add_password_setup_tokens.sql`).
- The admin passes the recipient a link of the form `/set-password?token=<token>`.
- `POST /auth/set-password` (public; the token is the credential) redeems it: it sets the
  password, marks the token used in the same transaction so it cannot be spent twice,
  revokes any existing sessions for that user, and signs them in.
- Tokens last **7 days**. `POST /users/{user_id}/setup-token` (global admin only) issues a
  fresh one and invalidates the previous one.
- Admin actions are audited as `user.create`, `user.setup_token_reissue` and
  `user.set_password`.

### Registration & Login (`UserService`)
- **Email normalization:** trimmed and lowercased (`normalize_email`), must be unique and contain `@`.
- **Password policy:** minimum 8 characters (`validate_password`), hashed with `Argon2` (`OsRng` salt) in `crates/bullastrator_core/src/services/user.rs`.
- **Sessions:**
  - `register` and `login` generate a UUID v4 session token, store its SHA-256 digest in `sessions.token_hash` with a **30-day TTL**, and return `AuthResponse { user, token, expires_at }`.
  - In `bullastrator_web`, `register` and `login` also set a `session` cookie with `Path=/`, `HttpOnly`, `SameSite=Lax` and `Secure`. `Secure` is unconditional and has no setting: the token must never cross a plain-HTTP hop. Browsers treat `localhost` and `127.0.0.1` as trustworthy origins and still store it there, so local development is unaffected; any other host must be served over HTTPS or sign-in will silently fail. The CLI prints a warning at startup when it binds to a non-loopback address.
  - `POST /auth/logout` marks `sessions.revoked_at` and clears the `session` cookie.
  - `auth_middleware` (`crates/bullastrator_web/src/middleware.rs`) validates the `session` cookie on protected routes (`revoked_at IS NULL AND expires_at > CURRENT_TIMESTAMP`) and injects `AuthenticatedUser { id }`.

### Desktop Mode vs Web Mode
- **Desktop (`bullastrator_desktop`):** On startup (`AppState::initialize_default_desktop_user`), Bullastrator ensures a passwordless default user exists (`desktop@bullastrator.local`). If it is the first user in the database, it is assigned `GLOBAL_ADMIN`, and a default `"Bullastrator"` workspace is created and selected if no active workspace is set.
- **Web (`bullastrator_web`):** The first account is created through `/auth/register`; after that, global admins create accounts via `POST /users` and recipients set a password through `/auth/set-password`. Everyone signs in at `/auth/login`. All protected endpoints require a valid session cookie, and `/users` + `/roles*` routes additionally enforce `global_admin_middleware`.

---

## 3. Role Definitions & Scopes

### Global Role (`users.role`)
| Role | Capabilities |
| :--- | :--- |
| `GLOBAL_ADMIN` | Accesses User Management (`GET /users`) and Role Management (`/roles*`), and is the only role allowed to create new workspaces (`POST /workspaces`). Lists and selects any workspace (even without a `workspace_members` row, appearing with effective role `ADMIN`). Bypasses all workspace and connection permission checks. |
| `USER` | Can only see and select workspaces where they have an entry in `workspace_members`. All actions require sufficient workspace and connection roles. |

### Workspace Role (`workspace_members.role`)
When a user creates a workspace (`WorkspaceRepository::create`), they are automatically added to `workspace_members` with `role = 'ADMIN'`.

| Role | Level | Allowed Actions | Restricted Actions |
| :--- | :---: | :--- | :--- |
| `MEMBER` | `1` | List, get, and select the workspace; create/manage their own personal tabs (`tabs`). Sees and accesses only the connections where they have an explicit `VIEWER` or `EDITOR` role in `user_connection_roles`. | Has **no default access** to connections in the workspace. Cannot create, update, sync, or delete connections; cannot update/delete the workspace or list/add/update/remove workspace members. |
| `ADMIN` | `2` | Full **Workspace administration** (update/delete workspace, list/add/update/remove workspace members), full **Connection administration** (create, update, sync queues, delete connections), and full operational access across all connections, folders, queues, and jobs in the workspace. | Cannot access Global User/Role Management (`/users`, `/roles*`) unless `users.role == 'GLOBAL_ADMIN'`. |

### Connection Role (`user_connection_roles.role`)
- Allowed roles: **`VIEWER`** (level `1`), **`EDITOR`** (level `2`).
- Connection-level `ADMIN` is **not supported** (`UserRoleRepository::normalize_role` and SQLite `CHECK ("role" IN ('VIEWER', 'EDITOR'))` reject it). Managing connections (create, update, sync, delete) is exclusively a Workspace `ADMIN` (or `GLOBAL_ADMIN`) capability.
- **Workspace Membership Prerequisite:** A user must already be a member of the connection's workspace (`workspace_members`) before a connection role can be assigned.
- **Cascade on Workspace Removal:** Removing a user's workspace role via `UserRoleRepository::delete` (or `WorkspaceRepository::remove_member`) deletes all `user_connection_roles` rows for that user in connections belonging to that workspace within the same transaction.

---

## 4. Permission Resolution Rules

### Workspace Operations (`WorkspaceService`)
Every workspace read/write delegates to `WorkspaceRepository::check_permission(workspace_id, user_id, &required_role)`:
1. If `user` is `GLOBAL_ADMIN` -> **Allowed**.
2. Look up `workspace_members` for `(workspace_id, user_id)` -> if missing, fail with `WorkspacePermissionError::NotMember`.
3. Compare `actual_role.level() >= required_role.level()` (`MEMBER=1`, `ADMIN=2`).

### Connection Listing (`ConnectionService::list`, `ConnectionService::list_queues`)
1. Resolve `user`'s `active_workspace_id`.
2. If `user` is `GLOBAL_ADMIN` or has `WorkspaceRole::ADMIN` in that workspace -> return **all** connections in the workspace.
3. If `user` has `WorkspaceRole::MEMBER` -> return **only** connections joined with `user_connection_roles` for that user.

### Connection, Folder, Queue & Job Operations (`ConnectionService`)
1. **Administrative actions** (`ConnectionService::update`, `ConnectionService::delete`, `QueueService::sync_queues` via `ConnectionService::authorize_admin`, and `ConnectionService::create` via `workspaces.check_permission`):
   - Verify the connection belongs to `user`'s active workspace.
   - Require `GLOBAL_ADMIN` or `WorkspaceRole::ADMIN` in that workspace.
2. **Operational actions** (`ConnectionService::authorize(connection_id, user_id, required_role: ConnectionRole)` used by `ConnectionService::get`, `FolderService`, `QueueService`, and `JobService`):
   - Verify the connection belongs to `user`'s active workspace.
   - If `user` is `GLOBAL_ADMIN` -> **Allowed**.
   - Look up `workspace_role` in `workspace_members`. If missing -> fail with `NotMember`.
   - If `workspace_role == WorkspaceRole::ADMIN` -> **Allowed** (full operational access to all workspace connections).
   - If `workspace_role == WorkspaceRole::MEMBER`:
     - Look up `user_connection_roles` for `(connection_id, user_id)`.
     - If missing -> fail with `WorkspacePermissionError::NoConnectionAccess` (`"You do not have access to this connection"`).
     - Require `connection_role.level() >= required_role.level()` (`VIEWER=1`, `EDITOR=2`).

### Effective Role Matrix

| Workspace Role | Connection Role (`user_connection_roles`) | Effective Operational Access (Folders / Queues / Jobs) | Visible in Connection List? | Can Add / Update / Sync / Delete Connections? |
| :--- | :--- | :--- | :---: | :---: |
| *(Any / None)* + `GLOBAL_ADMIN` | *(Ignored)* | Full access | Yes (all) | Yes |
| `ADMIN` | *(Not required)* | Full access | Yes (all) | Yes |
| `MEMBER` | None | **No access** (`NoConnectionAccess`) | No | No |
| `MEMBER` | `VIEWER` | `VIEWER` (read-only on connection, folders, queues, jobs) | Yes (granted only) | No |
| `MEMBER` | `EDITOR` | `EDITOR` (read + write on folders, queues, jobs) | Yes (granted only) | No |
| Not a member (`USER`) | *(Cannot be assigned)* | **No access** (`NotMember`) | No | No |

### Tabs Ownership (`TabService`)
- Tabs in `tabs` belong to individual users (`tabs.user_id`) within a workspace (`TabService::owned_tab`).
- Creating a tab requires at least `WorkspaceRole::MEMBER` in the active workspace.
- When creating a folder (`FolderService::create`), Bullastrator also creates a tab with `id = folder.id` for the creator.
- When another authorized `EDITOR` renames that folder (`FolderService::update`), Bullastrator updates the folder record and only syncs the matching tab if `tabs.get(folder_id, user_id)` succeeds for the acting user—preventing tab ownership errors from blocking multi-user folder edits.

---

## 5. Database Schema & Migrations

Relevant SQLite schema and migrations in `crates/bullastrator_storage/src/migration/`:
- `m2026_10_04_01_init.sql` — Creates `users`, `sessions`, `workspaces`, `workspace_members`, `connections`, `folders`, `queues`, `tabs`.
- `m2026_11_08_01_add_user_roles.sql` — Adds `users.role` (`'USER' | 'GLOBAL_ADMIN'`), promotes existing single user to `GLOBAL_ADMIN`, and originally introduced scoped role tables.
- `m2026_12_06_01_simplify_roles.sql` — Drops `user_folder_roles` and `user_queue_roles`, rebuilds `user_connection_roles` with `CHECK ("role" IN ('VIEWER', 'EDITOR'))`, and collapses `OWNER` -> `ADMIN`.
- `m2026_12_06_02_workspace_member_admin_roles.sql` — Rebuilds `workspace_members` with `CHECK ("role" IN ('MEMBER', 'ADMIN'))` (migrating legacy `VIEWER`/`EDITOR` -> `MEMBER` and `OWNER` -> `ADMIN`).
- `m2026_12_06_03_backfill_global_admin.sql` — Promotes the earliest user to `GLOBAL_ADMIN` if existing `users` rows have no `GLOBAL_ADMIN`.

---

## 6. Web API & Frontend Flow

### Status Codes for Refused Requests
- **401** — no session cookie, or an expired or revoked one (`auth_middleware`).
- **403** — the caller is signed in but not allowed. Either `global_admin_middleware` rejected them, or a service returned a `WorkspacePermissionError`, which `ApiError::status` (`crates/bullastrator_web/src/controller/mod.rs`) turns into a 403. The whole `anyhow` chain is searched, so a refusal stays a 403 after a caller wraps it with `.context(...)`.
- **400** — everything else, including validation failures, with the message in an `error` field.

The test is the error's *type*, never its message. Refusals that used to be bare `bail!` strings — the cross-workspace connection guard, the two folder/queue guards in `FolderService::toggle_queue`, and the three `Global Admin role required` checks in `UserService` — are now `WorkspacePermissionError::Denied`, which carries its own wording so the messages are unchanged.

One refusal-looking error is deliberately left at 400: `Active workspace was not found or is inaccessible`. A removed member hits it, but so does a brand-new account that has not been added to a workspace yet, so it is a precondition rather than a refusal.

### Global Admin Role Management Endpoints
All routes in `user::global_admin_user_routes()` (`crates/bullastrator_web/src/routes/user.rs`) require both `auth_middleware` and `global_admin_middleware`:

- `GET /users` — Lists all users (`UserService::list_all_users`).
- `GET /roles?userId=&entityType=&search=&offset=&limit=` — Lists paginated role assignments across `WORKSPACE`, `CONNECTION`, or `ALL`.
- `GET /roles/options?entityType=&userId=&search=&offset=&limit=` — Lists assignable entities:
  - For `WORKSPACE`: all workspaces.
  - For `CONNECTION`: only connections whose workspace the target `userId` is already a member of.
- `POST /roles` — Creates or replaces a `WORKSPACE` (`MEMBER`/`ADMIN`) or `CONNECTION` (`VIEWER`/`EDITOR`) role (`CreateUserRole`).
- `GET /roles/{role_id}`, `PATCH /roles/{role_id}`, `DELETE /roles/{role_id}` — Read, update, or remove a role using a composite `role_id`:
  - `WORKSPACE:<user_id>:<workspace_id>`
  - `CONNECTION:<user_id>:<connection_id>`

### Workspace Member Endpoints
Routes in `crates/bullastrator_web/src/routes/workspace.rs` require authentication and Workspace `ADMIN` (or `GLOBAL_ADMIN`) verified in `WorkspaceService`:
- `GET /connections/{connection_id}/members` / `POST /connections/{connection_id}/members`
- `PATCH /connections/{connection_id}/members/{user_id}` / `DELETE /connections/{connection_id}/members/{user_id}`

*(Note: route path parameters map to `workspace_id` in `controller::workspace`.)*

### Frontend UI
- **`UserManagementPanel.svelte` (`src/lib/features/user/components/UserManagementPanel.svelte`):** Displays the list of users (`useGetAllUsers`) and opens `RoleManagement` for the selected user.
- **`RoleManagement.svelte` (`src/lib/features/user/components/RoleManagement.svelte`):** Provides `Workspaces` and `Connections` tabs with search, infinite-scroll pagination, assignment checkboxes (defaulting to `MEMBER` on Workspaces and `VIEWER` on Connections), and role `<Select>` dropdowns (`Member`, `Admin` for workspaces; `Viewer`, `Editor` for connections).

---

## 7. Automated Tests

Role and access control behavior is covered by integration tests in `crates/bullastrator_core/tests/`:
- `user/mod.rs` — `GLOBAL_ADMIN` full-access bypass, repository validation (legacy workspace roles, `FOLDER`/`QUEUE`, connection `ADMIN`, and non-member rejections), and workspace role deletion cascading to connection overrides.
- `workspace/mod.rs` — Workspace creator `ADMIN` assignment, `OWNER`/`VIEWER`/`EDITOR` workspace role rejection, and Workspace `ADMIN` vs `MEMBER` boundaries on workspace and member management.
- `connection/mod.rs` — Workspace `ADMIN` vs `MEMBER` on connection management, connection listing isolation for `MEMBER`, explicit `VIEWER`/`EDITOR` connection grants, and folder inheritance.
- `security/mod.rs` — Regressions for the three vulnerabilities found in the 23 Dec 2026 review (credential replay on a retargeted connection, folder-to-queue privilege escalation, unauthenticated Redis probing), plus closed registration and single-use password setup links.
- `rbac/mod.rs` — The negative matrix: every role tried against the resources it must not reach. One fixture holds two workspaces and eight accounts (global admin, workspace admin, connection `EDITOR` with `ALL` scopes, connection `VIEWER` with `SELECTED` scopes, a workspace member with no connection role, an admin of the other workspace, a removed member whose `active_workspace_id` still points at the workspace, and an account in no workspace). The cases cover the workspace boundary, connection read/write/admin separation, `SELECTED` scope leakage (including through the built-in All Queues folder), workspace and user administration, audit-log scoping, tab ownership, and the queue endpoints.

  `crates/bullastrator_web/tests/rbac_api.rs` covers the same ground over HTTP, including `refusals_are_forbidden_and_bad_input_is_not`, which pins 403 for refusals against 400 for bad input so the two cannot blur together.

  Two things make the matrix load-bearing rather than decorative. A shared `denied` helper asserts that a call failed *with a permission error*, matched against a fixed list of refusal messages, so a case cannot pass because a fixture broke or a row went missing. And the queue cases point `QueueService` at a closed port, so any call that reached Redis would fail with a connection error that `denied` rejects — proving authorization runs before the network does.
