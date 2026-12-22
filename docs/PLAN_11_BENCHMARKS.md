# Plan 11: Performance Benchmarks (speed and RAM)

> Status: **👉 in progress** · Started on branch `suggestions_w4_benchmarks`

Bullastrator sits in front of production Redis instances. Two questions decide
whether a team can trust it there:

1. **Speed**: does the UI stay fast when a queue grows from 1k to 100k+ jobs,
   and do bulk actions stay bounded?
2. **RAM**: how much memory do the web server and the desktop app hold when a
   big queue is open, and does it grow without limit?

The v0.2.7 metrics dialog measures the throughput of *your users' workers*.
This plan measures *Bullastrator itself*.

---

## How to run

```bash
scripts/bench/run.sh            # every bench
scripts/bench/run.sh jobs_read  # one bench
```

The script starts a dedicated Redis on port **6390** (`docker-compose.bench.yml`),
never your dev Redis on 6379: seeding deletes every `bench:*` key.
HTML reports: `crates/target/criterion/report/index.html`.

Seeding goes through the real `add_job_to_queue_service` (BullMQ Lua add
script), so the data has exactly the shape BullMQ writes. A queue already
seeded with the right size is reused on the next run.

---

## Done

### `jobs_read`: job list read path

`get_jobs_in_queue_service`, `Wait` state, no filters, page of 100 (what the UI
calls when a queue tab opens or scrolls). Local Redis 7, Apple Silicon,
median of 50 samples:

| Queue size | First page (cursor 0) | Last page (cursor = size - 100) |
| ---------: | --------------------: | ------------------------------: |
|      1,000 |               1.38 ms |                         1.41 ms |
|     10,000 |               1.34 ms |                         1.83 ms |
|    100,000 |               1.32 ms |                         1.35 ms |

**Reading:** flat. Queue size does not change the cost of a page, so the
~1.3 ms is round trip + Lua script + HMGET of 100 hashes + Rust parsing
(`Job::from_hmget_values`), not the size of the list.

---

## TODO (Athithian)

Follow the `jobs_read` pattern: one file in `crates/bullastrator_core/benches/`,
a `[[bench]]` entry in `Cargo.toml`, helpers in `benches/common/mod.rs`.

- [ ] **Explain the `jobs_read` numbers**: why is a page flat between 1k and
      100k? What is the complexity of `LRANGE` and of `ZREVRANGE`? Would
      `Completed`/`Failed` (sorted sets) behave the same? Add those states.
- [ ] **Where do the 1.3 ms go?** Split the time: Redis side (`SLOWLOG`,
      `redis-cli --latency`) vs Rust side (parsing). Try a page of 1,000.
- [ ] **`jobs_search`**: `search_jobs_in_queue_service` with a filter that
      matches 1% of jobs. This one should grow with queue size: by how much?
- [ ] **`jobs_bulk`**: `retry_filtered_jobs_service` and
      `delete_filtered_jobs_service` on 10k and 100k jobs. Measure total time
      and whether Redis stays responsive for other clients meanwhile.
- [ ] **`queue_sync`**: `QueueService::sync_queues` with 100 and 1,000 queues.
- [ ] **RAM, heap**: add a `dhat-heap` feature on `bullastrator_web`
      (`dhat` crate) and report peak heap while listing and exporting a
      100k-job queue.
- [ ] **RAM, process**: load the web API with `oha` (e.g. 50 concurrent
      users opening job pages) and record RSS before, during and after.
      Does it go back down?
- [ ] Fill the tables here with your numbers and the machine they ran on.

---

## Decisions & trade-offs (to write)

- Why Criterion against a real Redis instead of mocking Redis: what you
  gain (real Lua + network cost) and what you lose (noise, needs Docker).
- Why benches are not in CI yet: shared runners are too noisy for timing
  assertions. What would you need to catch regressions automatically?
- What number would make you change the design (e.g. switch the export to
  streaming, cap bulk actions per batch)?
