# Inspiration and prior art

Projects worth studying before and while building `bullastrator`. For each: what
to learn from it, and where we want to differ.

## The reference: BullMQ ecosystem

- **Taskforce.sh / BullMQ** — <https://github.com/taskforcesh/bullmq> · <https://taskforce.sh>
  The upstream protocol and commercial UX benchmark. `taskforcesh/bullmq` is the
  source of truth for Redis key layout, MessagePack serialization, job
  schedulers, and Lua state transitions (`crates/bullastrator_core/lua-scripts/v5/`).
  Taskforce.sh demonstrates multi-queue flows, team access roles, live worker
  views, and metrics.
  We differ: open-source (MIT), self-hosted, runs natively as a Tauri desktop
  app or single-binary CLI (`bullastrator`) with zero Node.js runtime dependency.

- **Bull-Board** — <https://github.com/felixmosh/bull-board> (TypeScript, MIT)
  The baseline open-source Bull & BullMQ web dashboard. Clean queue status tabs
  (waiting, active, completed, failed, delayed, paused, prioritized), job payload
  / stacktrace inspection, and quick retry/promote/clean controls.
  We differ: standalone desktop + multi-user web server instead of Express/Fastify
  middleware wired inside an app; encrypted connection storage, workspace folders,
  multi-tab inspection, and granular RBAC (`PLAN_7`).

- **Bull-Arena** — <https://github.com/bee-queue/arena> (JavaScript, MIT)
  Early multi-connection Bull/BullMQ web UI. Useful reference for multi-host
  connection organization and simple job list pagination.
  We differ: dynamic queue discovery (`sync_queues`) without static JSON config
  files, native desktop performance, and full bulk/editor workflows.

## Adjacent BullMQ & Redis tools

- **BullMQ TUI** — <https://github.com/AurelienConte/bullmq-tui> (Go, Bubbletea)
  Terminal dashboard for BullMQ queue statistics, bulk retry/drain, and job
  creation. Good reference for keyboard-first navigation (`Ctrl+K` command
  palette and queue shortcuts in Bullastrator).

- **Bull REPL** — <https://github.com/darky/bull-repl> (JavaScript)
  Interactive CLI for inspecting and mutating Bull/BullMQ queues directly.
  Useful mental model for fast ad-hoc triage when debugging stuck or stalled jobs.

- **Redis Insight** — <https://github.com/redis/RedisInsight> (TypeScript / Desktop + Web)
  Official Redis desktop & web GUI. Worth studying for how it handles TLS
  connection forms, connection health/version checks, virtualized large-list
  browsing, and shipping one UI across desktop and browser targets.
  We differ: BullMQ-native workflows (job lifecycles, flows, workers) rather than
  raw Redis key browsing.

## Worker orchestration & queue UIs (other ecosystems)

- **Asynqmon** — <https://github.com/hibiken/asynqmon> (Go + React, MIT)
  Web UI and CLI for Go's Redis-backed Asynq queue. Strong reference for
  **worker & server inspection tables**, queue pause/archive controls, scheduler
  views, and shipping a web dashboard as a single binary (`PLAN_6`, `PLAN_8`).

- **Flower** — <https://github.com/mher/flower> (Python, BSD)
  Real-time monitor for Celery clusters. Worth studying for **worker cluster
  visibility** (worker concurrency, active/reserved tasks, pool/rate-limit
  controls, and per-worker drill-down) as we build `PLAN_8_WORKER_ORCHESTRATION.md`.

- **Sidekiq Web UI** — <https://github.com/sidekiq/sidekiq> (Ruby, LGPL)
  Gold standard for minimal, high-signal queue triage: Busy/Workers tab showing
  exact process + thread work in flight, Retries/Dead-letter queues, and clear
  bulk retry/delete ergonomics.

- **Temporal UI** — <https://github.com/temporalio/ui> (SvelteKit + TypeScript, MIT)
  Built with SvelteKit—directly relevant to `src/`. Study how it renders
  parent/child workflow dependency trees (`PLAN_8` Flows), event timelines
  (`JobTimeline.svelte`), and dense virtualized execution tables.

## Single-binary self-hosted architecture

- **PocketBase** — <https://github.com/pocketbase/pocketbase> (Go, MIT)
  The gold standard for "one binary + embedded SQLite + embedded SPA + built-in
  auth/RBAC": zero external runtime setup on a VM, single `start` command, and
  simple backup story (`bullastrator.db` + `encryption.key`). Reference for
  `bullastrator_cli` + `bullastrator_web` (`PLAN_6`).

## Core Rust & frontend stack

- **Tauri v2 + Axum + `sqlx` (SQLite)**: Shared `bullastrator_core` domain crate
  driving both native desktop IPC and HTTP REST from one source of truth.
- **`deadpool-redis` + `rmp_serde`**: Pooled async Redis access and BullMQ v5
  MessagePack argument encoding against embedded Lua scripts.
- **Svelte 5 + `@tanstack/svelte-query` + `@tanstack/svelte-virtual` + CodeMirror 6**:
  Responsive virtualized job tables, cached debounced job details, and structured
  JSON payload editing.
- **`minisign-verify` + `aes-gcm` + `argon2`**: Signed CLI self-updates, encrypted
  Redis credentials at rest (`enc:v1:`), and salted password hashing.

## What Bullastrator should take from all of this

- **Bull-Board's** immediate clarity across every BullMQ job state
- **Sidekiq / Asynqmon / Flower's** live worker visibility and safe queue/worker controls (`PLAN_8`)
- **Temporal UI's** SvelteKit ergonomics for parent/child Flow trees and job timelines
- **Redis Insight's** native desktop + browser parity with encrypted connection profiles
- **PocketBase's** single-binary + SQLite self-hosting simplicity (`PLAN_6`)
- **Taskforce.sh's** team RBAC discipline, extended down to queue-level granularity (`PLAN_7`)
- A strict crate boundary: `bullastrator_core` + `bullastrator_storage` stay
  headless and testable, while `desktop`, `web`, and `cli` remain thin adapters
