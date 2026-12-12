# Plan 0: overview

The map for `bullastrator`. Each phase or capability area has its own
`PLAN_N_*.md` with detailed feature milestones. This file holds the vision, the
principles, the architecture, and the phase index. Keep it short; the phase
files carry the weight.

## North star

The everyday BullMQ & Redis queue manager, built in Rust and Svelte 5, for two
deployment modes from one codebase: a fast native desktop app (`Tauri`) and a
self-hostable web server / single-binary CLI (`Axum` + embedded static UI).
Built for the full queue workflow — **Connect → Explore → Inspect → Manage →
Orchestrate** — across workspaces, folders, multi-tab queues, jobs, granular
access control, and worker operations without dropping to raw `redis-cli` or
ad-hoc scripts.

## Principles

- **Core logic is headless and adapter-free.** All Redis, BullMQ, encryption,
  and permission logic lives in `bullastrator_core` and `bullastrator_storage`.
  `bullastrator_desktop`, `bullastrator_web`, and `bullastrator_cli` are thin
  transport and runtime adapters.
- **One UI for Desktop and Web.** The SvelteKit frontend (`src/`) adapts at
  runtime (`runtime.isDesktop` / `runtime.isWeb`) rather than maintaining
  separate codebases or build-time forks.
- **Least-privilege RBAC by default.** Web deployments enforce session auth and
  explicit role checks (`GLOBAL_ADMIN`/`USER`, workspace `ADMIN`/`MEMBER`,
  connection `EDITOR`/`VIEWER`, moving toward queue-level granularity).
- **Destructive actions confirm.** Bulk deletes, queue drains/cleanups, and
  workspace/connection removals require explicit user confirmation
  (`ConfirmActionDialog`).
- **Secrets stay encrypted at rest.** Redis credentials use AES-256-GCM
  (`enc:v1:`) backed by the OS keychain or an explicit key file / env var, and
  are never logged or committed.
- **MIT.** External contributions follow `CONTRIBUTING.md`.
- **Every change ships green.** Frontend check/build and Rust `fmt`, `check`,
  `clippy`, and `test` pass before commit, with user-visible changes recorded
  in `CHANGELOG.md` / `CHANGELOG.web.md`.

## Architecture

```
crates/
  bullastrator_core/      Domain services, AppState, BullMQ drivers, Redis pooling, crypto
  bullastrator_storage/   SQLite pool, forward-only migrations, repositories & models
  bullastrator_web/       Axum HTTP API, auth/RBAC/VPN middleware, embedded SPA server
  bullastrator_cli/       Single-binary server CLI (start, init, config, update)
  bullastrator_desktop/   Tauri v2 shell, native IPC commands, keychain & auto-updater
src/
  routes/                 SvelteKit pages (+page, login, register)
  lib/features/           Feature slices (connection, explorer, folder, queue, job, search, sidebar, tabs, user, workspace, settings)
  lib/layouts/            Shell chrome (TitleBar, WebTitlebar, MainPanel, Brand)
  lib/shared/             Transport adapter (runtime.ts, apiServices), UI primitives, stores, helpers
```

`bullastrator_core` never depends on Tauri or Axum. `src/lib/shared/apiServices/`
is the single seam where frontend features branch between Tauri `invoke` and
HTTP `fetch`.

## Phases

| # | File | Scope | Status |
| --- | --- | --- | --- |
| 0 | `PLAN_0_GENERAL.md` | this overview | living |
| 1 | `PLAN_1_CORE_AND_DRIVERS.md` | `bullastrator_core`: `AppState`, services, Redis pool cache, `DriverRegistry`, BullMQ v5 Lua/MessagePack driver | ✅ done |
| 2 | `PLAN_2_STORAGE_AND_SECURITY.md` | `bullastrator_storage` & crypto: SQLite schema/migrations, repositories, `enc:v1:` AES-256-GCM, keychain & `encryption.key`, Argon2 + SHA-256 sessions | ✅ done |
| 3 | `PLAN_3_DESKTOP_SHELL.md` | `bullastrator_desktop`: Tauri v2 window/titlebar, IPC commands, deep links, auto-updater, default desktop user bootstrap | ✅ done |
| 4 | `PLAN_4_WEB_AND_RBAC.md` | `bullastrator_web`: Axum REST API, cookie auth, global/workspace/connection RBAC, embedded frontend, runtime config injection | ✅ done |
| 5 | `PLAN_5_FRONTEND_UI.md` | `src/`: Svelte 5 UI, dual-mode transport, explorer/folders/tabs/queues/jobs, TanStack Query & Virtual, CodeMirror, keyboard shortcuts, viewer mode | ✅ done |
| 6 | `PLAN_6_CLI_AND_DEPLOYMENT.md` | `bullastrator_cli`: `start`/`init`/`config`/`update`, `config.json`, VPN/private-IP middleware, Minisign self-updater, VM/`systemd` deployment | 🔄 in progress |
| 7 | `PLAN_7_GRANULAR_QUEUE_RBAC.md` | Queue-level RBAC: per-queue `VIEWER`/`EDITOR`/operation permissions, schema & resolution order, Web API, and Role Management UI | 📅 planned |
| 8 | `PLAN_8_WORKER_ORCHESTRATION.md` | Worker orchestration & Flows: active worker telemetry, queue/worker lifecycle controls, rate limits, stalled recovery, BullMQ Flows, multi-driver support | 📅 planned |
| 9 | `PLAN_9_TESTING_AND_RELEASE.md` | Cross-cutting verification: core/RBAC/Redis integration suite, web & CLI tests, frontend checks/E2E, desktop & CLI release testing | 📅 planned |
| 10 | `PLAN_10_SEARCH_AND_MONITORING.md` | Cross-queue/payload search, throughput & latency metrics, audit log, and team collaboration polish | 👉 todo |

Status legend: `✅ done`, `🔄 in progress`, `📅 planned` (has a `PLAN_N` file),
`👉 todo` (backlog/early), `living` (this page).

## Cross-cutting & reference docs

- Detailed API/command and RBAC specs live in `crates/docs/`:
  - [`crates/docs/desktop.md`](../crates/docs/desktop.md) — Tauri command inventory
  - [`crates/docs/web.md`](../crates/docs/web.md) — HTTP endpoints & auth requirements
  - [`crates/docs/user_management.md`](../crates/docs/user_management.md) — Current RBAC architecture & permission matrix
- Operator setup guides live in [`docs/getting_started/cli_deployment.md`](getting_started/cli_deployment.md).
- Prior art and architectural references live in [`INSPIRATION.md`](INSPIRATION.md).
- Verification & release readiness (`PLAN_9_TESTING_AND_RELEASE.md`) applies across all active phases (`6`–`8`).

### Not scheduled (revisit after v1.0)

- Multi-node Redis Cluster / Sentinel topology UI
- Custom Lua script runner / ad-hoc Redis console
- Webhook / Slack / PagerDuty alerting on dead-letter spikes
- OIDC / SAML external SSO providers

## Definition of "v1.0"

Phases `1` through `9` done and verified across Linux, macOS, and Windows
(Desktop) and Linux server VMs (Web/CLI):
- **Desktop + Web parity** from one embedded SvelteKit UI and shared Rust core.
- **Granular RBAC down to the queue level** (workspace → connection → queue
  permissions with strict viewer/editor enforcement).
- **Worker orchestration** (live worker visibility, queue/worker controls, flow
  inspection, and safe recovery actions).
- **Tested release pipelines** for both Tauri desktop installers and the
  signed `bullastrator` CLI binary.

## Working agreement

- Keep domain changes in `bullastrator_core`, persistence in
  `bullastrator_storage`, and transport wiring in `bullastrator_desktop` /
  `bullastrator_web` / `bullastrator_cli`.
- Every commit that changes visible behavior adds an entry under
  `CHANGELOG.md` (desktop) and/or `CHANGELOG.web.md` (web/CLI).
- Before committing:
  - Frontend: `npm run check && npm run build`
  - Rust (`crates/`): `cargo fmt --all -- --check && cargo check && cargo clippy --workspace --all-targets -- -D warnings && cargo test`
- When starting a phase, refine its `PLAN_N_*.md` milestones first, implement
  against them, tick checkboxes as work lands, and update the Status column in
  this file.
