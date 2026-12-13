# Plan 1: Why Tauri, Embedding BullMQ's Lua Scripts in Rust, and Managing Redis State

> Status: **✅ done** · Living architecture notes for `crates/bullastrator_core/`

When I started building **Bullastrator**, the first big question was simple: what should power a desktop GUI for BullMQ queues? Most developer tools in this space reach for Electron and Node.js. It is the path of least resistance — especially for BullMQ, which lives in the Node.js ecosystem — yet it comes with a familiar tax: hundreds of megabytes of bundled Chromium and a background runtime that quietly eats RAM just sitting idle in your dock.

I wanted Bullastrator to feel like a real native desktop utility: **fast startup, crisp interactions, a tiny memory footprint, and a small installer binary**. That led straight to **Tauri and Rust**.

---

## The Tauri Trade-off: No Rust Library for BullMQ

Choosing Tauri solved the footprint and performance problem, and immediately created the hardest architectural problem in the project: **at the time of building Bullastrator, there was no Rust library for BullMQ.**

BullMQ isn't a simple Redis `LPUSH` / `RPOP` queue. Every job state transition — adding a job, delaying it, retrying a failed job, promoting it, cleaning a set, or updating payloads — atomically touches multiple Redis sorted sets, hashes, streams, and deduplication keys.

That left two very different paths:

1. **Bundle a Node.js service inside the desktop app** and shell out or talk over localhost to the official `bullmq` npm package.
2. **Talk directly to Redis from Rust**, executing BullMQ's own atomic operations ourselves.

Bundling Node.js inside a Tauri app would have defeated the entire point of choosing Tauri in the first place. Shipping a Node runtime alongside the binary bloats the distribution size, increases RAM usage, and introduces a second process lifecycle to babysit and debug across Windows, macOS, and Linux.

So I took the second route: **embed BullMQ's open-source Lua scripts directly into the Rust codebase** (`crates/bullastrator_core/lua-scripts/v5/`), alongside a small set of custom Lua scripts (`lua-scripts/v5/custom/`) tailored for fast queue discovery, job inspection, and search. In Rust, `rmp_serde` packs job arguments into MessagePack just like BullMQ expects, and every operation — adding jobs, deleting jobs, retrying failures, promoting delayed jobs — goes straight to Redis through those Lua scripts.

### What that costs us (and why `DriverRegistry` exists)

Directly embedding BullMQ's Lua scripts keeps Bullastrator light, fast, and completely free of any Node.js runtime dependency. The trade-off is **protocol coupling**: our core is pinned to BullMQ v5's Redis key layout and Lua script argument contracts. If BullMQ v6 changes a script signature or adds new Redis keys, we can't just bump an npm dependency.

To keep that coupling contained, `DriverRegistry` wraps script selection and argument packing behind a `BullmqDriver` trait keyed by version (`"5.x"` -> `BullmqV5Driver`). `JobService` and `QueueService` talk to the trait rather than hardcoding v5 scripts everywhere, giving us a clean seam to plug in v4 or future BullMQ drivers later. We also enforce **Redis 6.2+** up front when creating a connection, because BullMQ v5 relies on Redis 6.2+ semantics — failing fast at connection setup is much better than hitting cryptic Lua errors mid-inspection.

---

## Keeping Redis Connections Thread-Safe Inside `AppState`

Once Bullastrator is connected to Redis, dozens of UI actions hit `AppState` concurrently: tabs refreshing job counts, a user clicking into job details, and folder views syncing queue metadata. Opening a fresh TCP/TLS connection to Redis on every request would kill the snappy desktop feel, yet sharing mutable connection state across async Tokio tasks requires careful ownership.

Inside `bullastrator_core/src/state.rs`, `AppState` caches `deadpool_redis` connection pools (`redis_connections`) and `QueueService` handles (`queue_services`) keyed by `connection_id`, wrapped in **`Arc<RwLock<HashMap<String, ...>>>`**:

- **Many concurrent readers:** Normal queue and job operations acquire a read lock, clone the cheap `Arc`-backed pool handle, and release the lock immediately — so multiple tabs, UI panes, or HTTP users never block each other while reading from Redis.
- **Exclusive writer on mutation:** Only when a connection is initialized for the first time, or updated/deleted (requiring cache invalidation so new credentials or TLS flags take effect right away), does a task take the write lock.

That gives us thread-safe, multi-owner access across Tauri commands and Axum handlers without sacrificing concurrency.

### Preventing Duplicate Queue Scans with `SyncLockGuard`

Queue discovery (`sync_queues`) scans Redis keys and syncs discovered queue names into SQLite. If a user double-clicks sync or triggers overlapping refreshes, two scans racing on the same connection waste Redis CPU and collide on storage writes.

`ConnectionService` solves this with an in-memory `Arc<Mutex<HashSet<String>>>` and an RAII **`SyncLockGuard`**. Acquiring the guard inserts the `connection_id` into the active set; dropping the guard automatically removes it — even if the Redis scan fails halfway through and returns an error early.

### Where this design hits its limit

Process-local `RwLock` maps and `SyncLockGuard` work great for a single-process desktop app or a single self-hosted `bullastrator` web server. If you ever run **two or more `bullastrator_web` instances** behind a load balancer against a shared database, two limits show up immediately:

1. Two admins hitting different instances can trigger `sync_queues` on the same connection simultaneously.
2. Updating a connection on Server A invalidates Server A's `RwLock` cache, while Server B keeps serving stale pooled credentials until restarted.

Scaling beyond a single web instance would mean moving sync locks into Redis (`SET NX PX`) and publishing cache-invalidation events over Redis Pub/Sub so every instance drops stale pools together.

---

## Why `bullastrator_core` Never Touches Tauri or Axum

One last rule ties Plan 1 together: `bullastrator_core` knows nothing about Tauri windows, HTTP cookies, or Axum routers. All authorization, encryption, Redis pooling, and BullMQ Lua execution live here as pure async Rust services. That single boundary is what later allowed us to take a Tauri desktop app and ship a multi-user web server and CLI from the exact same engine.
