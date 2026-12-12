# Plan 9: Testing, Verification & Release Readiness

Status: **📅 planned** (cross-cutting, required for v1.0)

Close the verification gaps across Desktop, Web, CLI, and RBAC so every v1.0
release is backed by automated checks and reproducible platform validation.

## Current Baseline

- CI (`.github/workflows/ci.yml`) runs `npm run build`, `cargo fmt --all -- --check`, `cargo check`, strict `cargo clippy --workspace --all-targets` (`-D warnings`, `-D clippy::unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`), and `cargo test`.
- `crates/bullastrator_core/tests/` covers `user`, `workspace`, `connection`, `tab`, and `utils` against temporary SQLite pools.
- `crates/bullastrator_web/tests/` covers middleware and frontend embedding.
- `crates/bullastrator_cli/tests/` covers CLI arg parsing, config serialization, and updater manifest verification.

## Feature Milestones

### M1: User Management & RBAC Test Matrix
- [ ] Full HTTP API integration tests for `/auth/*`, `/users`, `/roles*`, `/workspaces*`, `/connections*`, `/folders*`, `/queues*`, `/tabs*`, `/jobs*`
- [ ] Negative authorization tests (`401` unauthenticated, `403` `USER` on admin routes, `MEMBER` isolation, `VIEWER` read-only enforcement)
- [ ] Queue-level RBAC contract tests (once `PLAN_7` lands)

### M2: Redis & BullMQ Driver Integration Harness
- [ ] Ephemeral Redis test harness (skipping cleanly or gated behind `REDIS_TEST_URL` / Docker in CI) for `QueueService` and `JobService`
- [ ] End-to-end Lua script tests covering job add/update/search/retry/promote/delete, queue sync/pause, schedulers, and worker telemetry (`PLAN_8`)

### M3: Frontend Verification
- [ ] Run `npm run check` (`svelte-check`) in CI alongside `npm run build`
- [ ] Add unit tests for `runtime.ts`, `apiServices/*`, permission guards, and job/queue state helpers
- [ ] Add Playwright/E2E smoke suite against `bullastrator-web` (register -> login -> create workspace -> connect Redis -> inspect/retry job)

### M4: Desktop & CLI Release Verification
- [ ] Validate Tauri v2 desktop builds & auto-updater signature flow on Linux (`.AppImage`/`.deb`), macOS (`universal-apple-darwin`), and Windows
- [ ] Validate `bullastrator` CLI release tarballs, `cli-latest.json` Minisign verification, and `install.sh` on fresh Linux VMs
- [ ] Unify release checklists in `.github/workflows/release.yml` / release runbook
