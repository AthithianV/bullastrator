# Plan 10: BullMQ Flows & Scheduled Jobs

> Status: **📅 planned** · Core queue workflows (`bullastrator_core`, `bullastrator_web`, `bullastrator_desktop`, `src/`)

BullMQ isn't just flat queues of one-off jobs. In production, teams rely on
two higher-level primitives:

1. **Scheduled Jobs / Repeatables** — cron and interval jobs that keep billing,
   digests, cleanup, and sync pipelines running on a schedule.
2. **Flows** — parent/child dependency trees where a parent job waits in
   `waiting-children` until its children complete (or fail).

Bullastrator already embeds the BullMQ v5 Lua scripts for both under
`crates/bullastrator_core/lua-scripts/v5/` (`addJobScheduler-11.lua`,
`getJobScheduler-1.lua`, `updateJobScheduler-12.lua`,
`removeJobScheduler-3.lua`, `addRepeatableJob-2.lua`, `removeRepeatable-3.lua`,
`addParentJob-6.lua`, `getDependencyCounts-4.lua`,
`moveToWaitingChildren-7.lua`, `removeChildDependency-1.lua`,
`removeUnprocessedChildren-2.lua`). Plan 10 wires those scripts into first-class
domain services, APIs, and Svelte views — without requiring a Node.js sidecar.

---

## 1. Scheduled Jobs & Repeatables

### Core & Driver Layer (`bullastrator_core`)
- Expose unified models in `bullastrator_core`:
  - `JobScheduler` / `RepeatableJob` (key, name, pattern or `every` millis,
    timezone, next run timestamp, limit, iteration count, template data/opts).
  - Support both **BullMQ v5 Job Schedulers** (`*JobScheduler*` Lua scripts)
    and legacy **Repeatable Jobs** (`*Repeatable*` scripts) so older queues
    still render cleanly.
- Operations on `BullmqDriver` & `QueueService`:
  - `list_schedulers(connection_id, queue_name)` (read: `VIEWER`)
  - `get_scheduler(connection_id, queue_name, scheduler_id)` (read: `VIEWER`)
  - `upsert_scheduler(...)` — create or update cron / interval schedule
    (write: `EDITOR`)
  - `remove_scheduler(...)` — delete schedule with confirmation
    (write: `EDITOR`)
  - `trigger_scheduler_now(...)` — enqueue a one-off copy using the scheduler
    template without mutating its schedule (write: `EDITOR`)

### Web & Desktop Parity
- Add routes in `bullastrator_web` (`GET/POST /connections/{id}/queues/{name}/schedulers`,
  `GET/PATCH/DELETE .../schedulers/{scheduler_id}`) and matching Tauri commands
  in `bullastrator_desktop`.
- Record mutations (`scheduler.create`, `scheduler.update`, `scheduler.delete`,
  `scheduler.trigger`) in `audit_logs`.

### Frontend UI (`src/`)
- Add a **Schedules** tab/view inside the queue workspace showing:
  - Name, cron expression (human-readable preview) or `every` interval,
    timezone, next run countdown, iteration count, and limit.
  - Create / Edit dialog (cron vs. interval toggle, JSON payload via CodeMirror,
    job options template).
  - Quick actions: **Run now**, **Edit**, **Delete** (with confirmation), all
    gated behind `EDITOR` permission.

---

## 2. Flows (Parent / Child Dependency Trees)

### Design Constraints
- **Scoped to one Redis connection:** BullMQ's parent/child scripts execute
  atomically inside a single Redis keyspace, so Flow trees resolve within one
  `connection_id` (spanning multiple queues on that connection).
- **Cross-queue RBAC aware:** When a child or parent lives in another queue on
  the same connection, check the user's effective queue permission (`PLAN_7`)
  before returning its payload or allowing mutations. Unauthorized sibling nodes
  either stay hidden or render as redacted placeholders (`No access`).
- **Bounded traversal:** Enforce max depth and max node limits per request so
  a fan-out parent with 10,000 children never stalls Redis or freezes the browser.

### Core & Driver Layer (`bullastrator_core`)
- Resolve job dependencies using BullMQ's existing Redis structures and Lua
  scripts (`getDependencyCounts-4.lua`, parent references, processed/unprocessed
  child sets):
  - `get_job_flow(connection_id, queue_name, job_id, depth, limit)` — returns a
    tree/graph of `FlowNode { queue, job_id, name, state, progress, parent,
    children_summary, children }` plus counts (`processed`, `unprocessed`,
    `failed`, `ignored`).
  - `create_flow(connection_id, root_node)` — optional atomic flow creation
    using `addParentJob-6.lua` + child inserts (`EDITOR`).
  - `remove_unprocessed_children(...)` (`removeUnprocessedChildren-2.lua`) for
    recovering stuck `waiting-children` parents (`EDITOR` + confirmation).

### Frontend UI (`src/`)
- Add a **Flow** tab inside `JobView.svelte` whenever a job has a parent or
  children (plus a top-level Flows filter for `waiting-children`).
- Render an expandable dependency tree (status badge, queue name, job name,
  duration/progress, click to jump to that job in a tab).
- Show aggregate child counts (`completed / pending / failed`) and lazy-load
  large child sets so huge fan-outs stay fast.

---

## What Remains to Build

- Implement scheduler and repeatable driver methods in `bullastrator_core` using
  the existing embedded Lua scripts.
- Implement bounded `get_job_flow` resolution with per-queue RBAC checks on
  cross-queue nodes.
- Expose matching REST routes (`bullastrator_web`), Tauri commands
  (`bullastrator_desktop`), and audit events.
- Build the **Schedules** view, create/edit scheduler modal, and interactive
  **Flow** tree inside `JobView.svelte`.
- Add real-Redis integration tests covering cron/interval schedulers, legacy
  repeatables, multi-queue parent/child flows, and RBAC redaction.
