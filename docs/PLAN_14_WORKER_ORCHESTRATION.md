# Plan 14: From Queue Viewer to Worker Orchestrator

> Status: **📅 planned** · Required for v1.0

Seeing queued and failed jobs is only half of operating BullMQ in production.
When a queue backs up at 2 AM, the next questions are always operational: *Are
any workers actually connected? Which worker is holding an active job? Is the
queue rate-limited? Can I recover stalled jobs or cleanly drain a broken queue?*

Today `QueueDetails` only surfaces an `active_workers` count, and several
lifecycle hooks in `BullmqDriver` remain commented placeholders. Plan 14 turns
Bullastrator from a passive inspector into an active **worker orchestrator**
(Flows and Scheduled Jobs are split into [Plan 10](PLAN_10_FLOWS_AND_SCHEDULED_JOBS.md)).

---

## Orchestrating Purely Over Redis & Lua (No Sidecar)

Just like in [Plan 1](PLAN_1_CORE_AND_DRIVERS.md), the biggest architectural
constraint is staying **100% free of a Node.js sidecar**. Whether your workers
are written in TypeScript, Python (`bullmq-python`), Elixir, or .NET, Redis is
the shared protocol layer.

By implementing worker discovery (`CLIENT LIST` + BullMQ client naming/metadata)
and lifecycle operations (`drain`, `obliterate`, `moveStalledJobsToWait`,
and rate-limit TTL checks) directly in Rust and embedded Lua scripts,
Bullastrator keeps working out of the box with zero agents to install inside
your worker containers.

### Being honest about the limits

Talking purely through Redis comes with two real constraints we shouldn't hide:

1. **Worker telemetry depends on Redis `CLIENT LIST`.** BullMQ doesn't maintain
   a rich persistent worker registry in Redis — worker presence comes from live
   TCP connections carrying BullMQ's client-name convention. If workers sit
   behind certain proxies or customize client names, Bullastrator can surface
   fewer details, and it can manage Redis locks and stalled states rather than
   `SIGKILL`ing an OS process on a remote host.
2. **Flows & Job Schedulers live in [Plan 10](PLAN_10_FLOWS_AND_SCHEDULED_JOBS.md).**
   Keeping worker telemetry and lifecycle controls separate from Flows and
   Scheduled Jobs lets both ship incrementally behind the same `EDITOR` /
   queue-level permissions (`PLAN_7`).

Because actions like `obliterate` and `drain` irreversibly wipe waiting jobs,
they sit strictly behind `EDITOR` / queue-level permissions (`PLAN_7`) and
typed-confirmation `ConfirmActionDialog` prompts.

---

## What Remains to Build

- Parse live worker metadata into `WorkerInfo`, expose worker endpoints/IPC, and
  add a live Workers view inside `src/lib/features/queue/`.
- Wire `drain`, `obliterate`, `move_stalled`, manual active/delayed moves, and
  rate-limit TTL inspection.
- Auto-select matching `BullmqDriver` implementations in `DriverRegistry` based
  on detected queue versions.
