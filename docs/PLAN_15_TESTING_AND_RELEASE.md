# Plan 15: Testing Without Faking Redis and Shipping Strict Rust in CI

> Status: **📅 planned** · Cross-cutting verification for v1.0

With one core powering a native desktop app, an HTTP API server, and a CLI
binary, confidence comes down to where tests sit — and what failures CI catches
before code ever lands on `main`.

---

## Real SQLite and Real Redis Instead of Mocks

When testing database and queue software, it is tempting to build an in-memory
fake Redis in Rust so every test runs without Docker. We intentionally avoided
that trap.

Bullastrator's hardest bugs live in SQL foreign-key cascades, migration order,
and BullMQ's Lua + MessagePack interactions. A hand-written Redis mock almost
always mirrors the author's assumptions rather than real Redis 6.2+/7.x Lua
semantics — giving green tests on bugs that blow up in production.

So we split verification cleanly:
- **Fast local tests (`cargo test`)** run `bullastrator_core`,
  `bullastrator_storage`, `bullastrator_web` middleware, and `bullastrator_cli`
  against real temporary **SQLite** databases with zero external services.
- **Driver & queue integration tests** run against a real **Redis** server
  (gated by `REDIS_TEST_URL` / CI service container) so every Lua script and
  MessagePack payload is verified against actual Redis.

The trade-off is simple: contributors can run storage, RBAC, and CLI tests
anywhere offline, while full BullMQ driver tests require Docker or a local
Redis instance.

---

## Strict Clippy Bans Against Panics

Our CI pipeline (`.github/workflows/ci.yml`) compiles with `-D warnings` and
explicitly forbids `clippy::unwrap_used`, `clippy::expect_used`, `panic`,
`todo`, `unimplemented`, and `dbg_macro` across all workspace targets.

That makes helper code slightly more verbose when propagating errors, yet it
guarantees a strange Redis job hash or unexpected `NULL` never crashes the
desktop process or takes down the web server for every connected team member.

---

## What Remains for v1.0

- Expand `bullastrator_web` HTTP integration coverage across all endpoints and
  negative authorization paths (`401` / `403`, including `PLAN_7` queue grants).
- Wire the Redis-backed `QueueService` / `JobService` / `PLAN_14` driver test
  harness into CI.
- Add `npm run check` (`svelte-check`) to CI, unit-test `apiServices/*` and
  permission helpers, and run a Playwright smoke flow (`register` → `login` →
  `workspace` → `connect Redis` → `inspect/retry job`).
- Validate signed Tauri desktop installers (Linux, macOS, Windows) and
  `bullastrator` CLI release tarballs + `install.sh` on clean VMs.
