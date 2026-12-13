# Plan 4: Taking Bullastrator to the Web — Simplifying RBAC and Embedding the UI

> Status: **✅ done** · Living architecture notes for `crates/bullastrator_web/`

Turning a local single-user desktop tool into a shared team web application
meant solving two problems cleanly: **who is allowed to touch which queues**,
and **how to ship the frontend without turning deployment into a multi-container
chore**.

---

## How RBAC Evolved: From Four Overlapping Roles to Two

Our first pass at multi-user permissions (`m2026_11_08_01` and
`m2026_11_16_01`) tried to model everything at once: `OWNER`, `ADMIN`,
`EDITOR`, and `VIEWER` on workspaces, alongside separate `user_folder_roles` and
`user_queue_roles` tables.

In real usage, that hierarchy quickly became confusing:
- What should happen when someone is a workspace `VIEWER` but a connection
  `EDITOR`?
- What is the difference between a workspace `OWNER` and a workspace `ADMIN`?
- What does a folder-level permission even mean when the same queue can sit in
  two custom folders *and* always appears in the default connection folder?

Before shipping web RBAC, we stepped back and simplified the model in migrations
`m2026_12_06_01` and `m2026_12_06_02`:

1. **Global role (`GLOBAL_ADMIN` vs `USER`)** controls system-wide user/role
   management and workspace creation.
2. **Workspace role** collapsed to just **2 roles**: `ADMIN` (manages workspace
   settings, members, and all connections inside it) and `MEMBER` (personal tabs
   plus explicitly granted connections).
3. **Connection role** collapsed to **2 roles**: `VIEWER` (read-only across
   folders, queues, and jobs) and `EDITOR` (full job & folder operations, no
   connection admin).

Dropping legacy `OWNER` and the premature folder/queue tables eliminated an
entire class of contradictory permission states. The obvious trade-off is that
today a `MEMBER`'s access is connection-wide — every queue on a connection
shares `VIEWER` or `EDITOR`. Now that the two-role foundation is solid,
[`PLAN_7_GRANULAR_QUEUE_RBAC.md`](PLAN_7_GRANULAR_QUEUE_RBAC.md) builds
per-queue overrides cleanly on top of it.

### Zero-Config Onboarding (`GLOBAL_ADMIN` Bootstrap)

Forcing operators to run a separate `create-admin` CLI step or ship hardcoded
`admin/admin` passwords adds friction and security footguns. Instead, the **very
first user** registered in an empty `users` table automatically becomes
`GLOBAL_ADMIN`, and every user after that registers as `USER`.

The catch is the "first-register race" if someone exposes a brand-new server to
the public internet before claiming the first account. We mitigate that by
binding to `127.0.0.1` by default and offering socket-level `vpn_restricted`
middleware that limits access to loopback, RFC1918 private subnets, IPv6 ULA,
and Tailscale/WireGuard CGNAT (`100.64.0.0/10`) ranges.

---

## Embedding the SvelteKit Frontend Inside Axum

Early on, web mode relied on compile-time `PUBLIC_API_URL` and `PUBLIC_IS_WEB`
environment flags, which meant rebuilding the frontend for every host URL.

In `bullastrator_web`, `build.rs` embeds the compiled SvelteKit `build/`
directory directly into the Rust binary, and `frontend.rs` serves it as an Axum
SPA fallback while dynamically injecting `window.__BULLASTRATOR_CONFIG__`
(`themeColor`) into HTML responses. On the frontend, API calls resolve relative
to `window.location.origin`.

That single decision means one compiled binary works on `localhost`, a private
VM IP, or behind any reverse proxy with zero separate Nginx/Node static server.
The only trade-off is build order: `npm run build` must run before `cargo build`
whenever frontend assets change.
