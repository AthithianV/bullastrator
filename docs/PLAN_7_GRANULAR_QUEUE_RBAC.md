# Plan 7: Granular Queue-Level RBAC

Status: **📅 planned** (v1.0 requirement)

Extend Bullastrator's permission model from workspace/connection scope down to
**individual queues** (and explicit capability granularity), so team members
can be restricted to specific queues within a shared Redis connection.

## Context & Current State

Today (`crates/docs/user_management.md`), `WorkspaceRole::MEMBER` users receive
per-connection roles (`VIEWER` or `EDITOR` in `user_connection_roles`), and all
folders, queues, and jobs under that connection inherit that single role.
Legacy `user_folder_roles` / `user_queue_roles` tables were dropped in
`m2026_12_06_01_simplify_roles.sql` before introducing a clean, unified
resolution model.

## Design Goals

1. **Predictable precedence**: `GLOBAL_ADMIN` > Workspace `ADMIN` > Queue-level
   override (if present) > Connection-level default (`user_connection_roles`).
2. **Least surprise for listing**: A user with queue-level grants (even without
   a blanket connection grant) sees only the granted queues in `Explorer`,
   `QueueSearch`, and `FolderList`.
3. **Fine-grained action separation**: Distinguish read inspection (`VIEWER`),
   job operations like retry/promote/add (`OPERATOR` or `EDITOR`), and
   destructive/queue-admin actions like pause/drain/delete-all (`EDITOR` /
   connection-scoped admin).

## Feature Milestones

### M1: Data Model & SQLite Migration
- [ ] Design `user_queue_roles` schema (`user_id`, `connection_id`, `queue_name` or `queue_id`, `role`, timestamps) with `UNIQUE` constraint and `CHECK` constraints
- [ ] Decide action-tier enum (`VIEWER`, `OPERATOR`, `EDITOR` — or capability flags) and document exact capabilities per tier
- [ ] Add forward-only SQLite migration in `crates/bullastrator_storage/src/migration/` with cascade cleanup on connection removal or workspace member removal
- [ ] Add `UserQueueRole` model and `UserRoleRepository` CRUD/query methods

### M2: Core Permission Resolution (`bullastrator_core`)
- [ ] Implement `QueueService::authorize_queue(connection_id, queue_name, user_id, required_role)` and wire `JobService` / `QueueService` methods through it
- [ ] Update `ConnectionService::list_queues` and `QueueService::list_queues` to return only queues readable by the acting user
- [ ] Update `FolderService::list` / `queues` to filter folder contents by queue-level read access (and hide inaccessible queues inside the default connection folder)
- [ ] Ensure `TabService` validates queue access when opening or refreshing a queue tab

### M3: Web API & Role Management Endpoints (`bullastrator_web`)
- [ ] Extend `GET /roles`, `GET /roles/options`, `POST /roles`, `PATCH /roles/{role_id}`, `DELETE /roles/{role_id}` to support `entityType = QUEUE` (`QUEUE:<user_id>:<connection_id>:<queue_name>`)
- [ ] Allow Workspace `ADMIN` (in addition to `GLOBAL_ADMIN`) to manage queue-level grants within their own workspace
- [ ] Update [`crates/docs/user_management.md`](../crates/docs/user_management.md) and [`crates/docs/web.md`](../crates/docs/web.md) with the updated matrix and endpoints

### M4: Frontend Role Management & Guarded UI (`src/`)
- [ ] Add a `Queues` tab inside `RoleManagement.svelte` (scoped by workspace/connection, searchable, paginated)
- [ ] Surface effective per-queue permissions in `Explorer.svelte`, `QueueToolbar.svelte`, `JobView.svelte`, and `QueueSearch.svelte`
- [ ] Disable/hide unauthorized job mutations and destructive actions per queue rather than only per connection

### M5: Exhaustive RBAC Verification
- [ ] Integration tests in `crates/bullastrator_core/tests/` verifying override precedence (queue override > connection default, deny-by-default for `MEMBER` with no grants, cascade cleanup)
- [ ] Web middleware/controller tests verifying HTTP `403` on unauthorized queue & job endpoints
