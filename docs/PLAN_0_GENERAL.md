# Plan 0: Overview — Building Bullastrator

The map for `bullastrator`. Rather than a dry checklist of symbols, each
`PLAN_N_*.md` reads like a short engineering post covering **why** that layer
is designed the way it is, what alternatives were left behind, and where the
current limits sit.

## North star

The everyday BullMQ & Redis queue manager, built in Rust and Svelte 5, for two
deployment modes from one codebase: a fast native desktop app (`Tauri`) and a
self-hostable single-binary web server (`Axum` + embedded static UI). Built for
**Connect → Explore → Inspect → Manage → Orchestrate** without dropping to
`redis-cli` or ad-hoc Node scripts.

## Principles

- **Core logic stays headless.** Redis pooling, BullMQ Lua drivers, encryption,
  and RBAC live in `bullastrator_core` and `bullastrator_storage`; `desktop`,
  `web`, and `cli` are thin adapters.
- **One UI for Desktop and Web.** `src/` adapts at runtime (`runtime.isDesktop` /
  `runtime.isWeb`) instead of splitting into two codebases.
- **Least-privilege RBAC & explicit confirmations.** Web mode enforces session
  auth and scoped permissions; destructive actions require confirmation.
- **Secrets stay encrypted at rest.** Redis passwords use `enc:v1:` AES-256-GCM
  backed by env, key file, or OS keychain.
- **Every change ships green.** Frontend check/build and Rust `fmt`, `check`,
  `clippy`, and `test` pass before commit, with notes in `CHANGELOG.md` /
  `CHANGELOG.web.md`.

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

## Series Index

| # | File | Topic | Status |
| --- | --- | --- | --- |
| 0 | `PLAN_0_GENERAL.md` | this overview | living |
| 1 | `PLAN_1_CORE_AND_DRIVERS.md` | Why Tauri, embedding BullMQ Lua scripts in Rust, and `AppState` `RwLock` connection caches | ✅ done |
| 2 | `PLAN_2_STORAGE_AND_SECURITY.md` | Why SQLite, hashed sessions over JWTs, and `env` > `file` > `keychain` encryption | ✅ done |
| 3 | `PLAN_3_DESKTOP_SHELL.md` | Direct Tauri IPC vs localhost HTTP, passwordless desktop user, and OS chrome | ✅ done |
| 4 | `PLAN_4_WEB_AND_RBAC.md` | Evolving RBAC to 2 workspace roles, first-user admin, and embedding the SPA in Axum | ✅ done |
| 5 | `PLAN_5_FRONTEND_UI.md` | One Svelte 5 bundle across Desktop and Web, virtualized queues, and viewer mode | ✅ done |
| 6 | `PLAN_6_CLI_AND_DEPLOYMENT.md` | Single-binary CLI, replacing our custom parser with `clap`, and Minisign updates | ✅ done |
| 7 | `PLAN_7_GRANULAR_QUEUE_RBAC.md` | Bringing RBAC down to individual queues without folder-ACL ambiguity | ✅ done |
| 8 | `PLAN_8_BENCHMARKING.md` | Multi-layer benchmarking: runtime footprint, Redis/HTTP API load, microbenches, UI & soak tests | 📅 planned |
| 9 | `PLAN_9_OIDC_AND_SESSION_REVOCATION.md` | Single-provider pre-provisioned OIDC alongside local login, plus session revocation | 📅 planned |
| 10 | `PLAN_10_FLOWS_AND_SCHEDULED_JOBS.md` | BullMQ parent/child Flows and Job Schedulers / Repeatables without Node.js | 📅 planned |
| 11 | `PLAN_11_ALERTS.md` | Queue health rules, failure spikes, and notification channels (Webhook, Slack, Email) | 📅 planned |
| 12 | `PLAN_12_MCP.md` | Read-first Model Context Protocol (MCP) server for inspecting and managing queues safely | 📅 planned |
| 13 | `PLAN_13_AI_PANEL.md` | In-app AI assistant panel grounded in queue state, stacktraces, and MCP tools | 📅 planned |
| 14 | `PLAN_14_WORKER_ORCHESTRATION.md` | Live worker discovery and queue lifecycle controls without Node.js | 📅 planned |
| 15 | `PLAN_15_TESTING_AND_RELEASE.md` | Testing against real SQLite & Redis, strict Clippy lints, and v1.0 release checks | 📅 planned |
| 16 | `PLAN_16_SEARCH_AND_MONITORING.md` | Post-v1.0: bounded cross-queue search, metrics sampling, and SQLite audit logs | 👉 todo |

## Reference specs

- [`crates/docs/desktop.md`](../crates/docs/desktop.md) — Tauri command inventory
- [`crates/docs/web.md`](../crates/docs/web.md) — HTTP endpoints & auth requirements
- [`crates/docs/user_management.md`](../crates/docs/user_management.md) — RBAC architecture & permission matrix
- [`docs/INSPIRATION.md`](INSPIRATION.md) — Prior art & architectural references

## Definition of "v1.0"

Phases `1` through `15` complete and verified across Linux, macOS, and Windows
(Desktop) and Linux VMs (Web/CLI): Desktop + Web parity from one codebase,
granular queue-level RBAC, worker orchestration & Flow inspection, and tested
release pipelines for both Tauri installers and the signed `bullastrator` CLI.

## Working agreement

- Keep domain logic in `bullastrator_core`, persistence in `bullastrator_storage`,
  and transport wiring in `bullastrator_desktop` / `bullastrator_web` / `bullastrator_cli`.
- Record visible behavior changes in `CHANGELOG.md` and/or `CHANGELOG.web.md`.
- Pre-commit checks: `npm run check && npm run build` and `cargo fmt --all -- --check && cargo check && cargo clippy --workspace --all-targets -- -D warnings && cargo test`.
