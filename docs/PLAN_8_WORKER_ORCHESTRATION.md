# Plan 8: From Queue Viewer to Worker Orchestrator & BullMQ Flows

> Status: **📅 planned** · Required for v1.0

Seeing queued and failed jobs is only half of operating BullMQ in production.
When a queue backs up at 2 AM, the next questions are always operational: *Are
any workers actually connected? Which worker is holding an active job? Is the
queue rate-limited? Can I recover stalled jobs, inspect a parent/child Flow
tree, or cleanly drain a broken queue?*

Today `QueueDetails` only surfaces an `active_workers` count, and several
lifecycle hooks in `BullmqDriver` remain commented placeholders. Plan 8 turns
Bullastrator from a passive inspector into an active **worker and flow
orchestrator**.

---

## Orchestrating Purely Over Redis & Lua (No Sidecar)

Just like in [Plan 1](PLAN_1_CORE_AND_DRIVERS.md), the biggest architectural
constraint is staying **100% free of a Node.js sidecar**. Whether your workers
are written in TypeScript, Python (`bullmq-python`), Elixir, or .NET, Redis is
the shared protocol layer.

By implementing worker discovery (`CLIENT LIST` + BullMQ client naming/metadata)
and lifecycle operations (`drain`, `obliterate`, `moveStalledJobsToWait`,
rate-limit TTL checks, Job Schedulers, and Flow parent-child resolution)
directly in Rust and embedded Lua scripts, Bullastrator keeps working out of
the box with zero agents to install inside your worker containers.

### Being honest about the limits

Talking purely through Redis comes with two real constraints we shouldn't hide:

1. **Worker telemetry depends on Redis `CLIENT LIST`.** BullMQ doesn't maintain
   a rich persistent worker registry in Redis — worker presence comes from live
   TCP connections carrying BullMQ's client-name convention. If workers sit
   behind certain proxies or customize client names, Bullastrator can surface
   fewer details, and it can manage Redis locks and stalled states rather than
   `SIGKILL`ing an OS process on a remote host.
2. **Flows stay scoped to one Redis connection.** Parent/child dependency
   scripts (`getDependencyCounts`, `moveToWaitingChildren`, `addParentJob`) only
   work atomically inside one Redis keyspace, so Bullastrator's Flow tree view
   naturally mirrors one `connection_id` at a time.

Because actions like `obliterate` and `drain` irreversibly wipe waiting jobs,
they sit strictly behind `EDITOR` / queue-level permissions (`PLAN_7`) and
typed-confirmation `ConfirmActionDialog` prompts.

---

## What Remains to Build

- Parse live worker metadata into `WorkerInfo`, expose worker endpoints/IPC, and
  add a live Workers view inside `src/lib/features/queue/`.
- Wire `drain`, `obliterate`, `move_stalled`, manual active/delayed moves,
  rate-limit TTL inspection, and BullMQ Job Schedulers / Repeatables.
- Resolve parent/child Flow dependency graphs and render interactive Flow trees
  inside `JobView.svelte`.
- Auto-select matching `BullmqDriver` implementations in `DriverRegistry` based
  on detected queue versions.
