# Plan 4: Web API, Embedded SPA & RBAC

Status: **✅ done** (living baseline in `crates/bullastrator_web/`)

Multi-user HTTP API server (`Axum`) with cookie-based authentication, global/
workspace/connection RBAC, optional VPN/private-IP restriction, and compile-time
embedded SvelteKit static assets.

## Architecture & Boundaries

- **Server (`src/server.rs`)**: Mounts API routes (`routes/mod.rs`), CORS layer,
  optional embedded SPA fallback (`frontend.rs`), and outer `vpn_restriction_middleware`.
- **Middleware (`src/middleware.rs`)**:
  - `auth_middleware`: validates HTTP-only `session` cookie and resolves `AuthenticatedUser` + global role.
  - `global_admin_middleware`: gates `/users` and `/roles*` routes to `GLOBAL_ADMIN`.
  - `vpn_restriction_middleware`: optionally blocks non-loopback / non-RFC1918 / non-CGNAT (`100.64.0.0/10`) clients.
- **Reference specs**:
  - HTTP endpoints: [`crates/docs/web.md`](../crates/docs/web.md)
  - Role model & matrix: [`crates/docs/user_management.md`](../crates/docs/user_management.md)

## Feature Milestones

### M1: Authentication & Session Lifecycle
- [x] Public `/health`, `POST /auth/register`, `POST /auth/login`, `POST /auth/logout`
- [x] First registered user automatically promoted to `GLOBAL_ADMIN`; subsequent registrations receive `USER`
- [x] HTTP-only `session` cookie (`SameSite=Lax`, optional `Secure`) backed by 30-day SHA-256 session tokens
- [x] `GET /auth/session` returning current user ID and global role

### M2: Role-Based Access Control (Global, Workspace, Connection)
- [x] Global role enforcement (`GLOBAL_ADMIN` vs `USER`) for `/users`, `/roles*`, and `POST /workspaces`
- [x] Workspace membership roles (`ADMIN`, `MEMBER`) enforcing workspace/member administration boundaries
- [x] Connection-level roles (`VIEWER`, `EDITOR`) inherited by folders, queues, and jobs (`ConnectionService::authorize`)
- [x] Workspace `MEMBER` isolation in `ConnectionService::list` and `list_queues` (only explicitly granted connections visible)
- [x] Composite role endpoints (`WORKSPACE:<user>:<workspace>`, `CONNECTION:<user>:<connection>`) and assignable entity options (`GET /roles/options`)
- [x] Transactional cascade cleanup of `user_connection_roles` when removing a workspace member

### M3: Full REST API Surface
- [x] Workspace & member routes (`routes/workspace.rs`)
- [x] Connection routes including health & Redis version checks (`routes/connection.rs`)
- [x] Folder routes including queue toggling and sorting (`routes/folder.rs`)
- [x] Queue routes: sync, details, pause/resume (`routes/queue.rs`)
- [x] User-scoped tab routes (`routes/tab.rs`)
- [x] Job routes: list, search, counts, details, logs, add, update, retry, promote, delete (`routes/job.rs`)

### M4: Embedded Frontend & Runtime Injection
- [x] `build.rs` embeds `build/` static SvelteKit assets into `bullastrator_web`
- [x] `fallback_handler` serves SPA routes and injects `window.__BULLASTRATOR_CONFIG__` (`themeColor`) into HTML responses
- [x] Path-traversal guard (`..` rejection) and graceful fallback message when assets are absent

## Open Follow-ups

- Queue-level granular RBAC is planned in [`PLAN_7_GRANULAR_QUEUE_RBAC.md`](PLAN_7_GRANULAR_QUEUE_RBAC.md).
- Web API integration & RBAC end-to-end test expansion is tracked in [`PLAN_9_TESTING_AND_RELEASE.md`](PLAN_9_TESTING_AND_RELEASE.md).
