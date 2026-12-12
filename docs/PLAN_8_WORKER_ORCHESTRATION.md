# Plan 8: Worker Orchestration, Queue Controls & Flows

Status: **📅 planned** (v1.0 requirement)

Move from passive queue/job inspection to active **worker orchestration** and
full BullMQ lifecycle control: live worker visibility, queue rate-limiting and
draining, stalled-job recovery, BullMQ Flow dependency trees, and multi-version
driver support.

## Context & Current State

Currently `QueueService::get_queue_details_service` only counts `active_workers`
from Redis client metadata, and `DriverRegistry` only registers `"5.x"` with
commented placeholders in `BullmqDriver` (`move_to_active`, `move_to_completed`,
`move_to_failed`, `move_stalled`, `obliterate_queue`).

## Feature Milestones

### M1: Live Worker Discovery & Telemetry
- [ ] Define `WorkerInfo` model in `bullastrator_core` (client ID, name/queue, host/IP, idle/age, active job ID if traceable, Redis `CLIENT LIST` / BullMQ worker metadata)
- [ ] Add `QueueService::list_workers(connection_id, queue_name)` and workspace/connection worker aggregation
- [ ] Expose worker endpoints in `bullastrator_web` and IPC commands in `bullastrator_desktop`
- [ ] Build Worker Inspector panel/tab in `src/lib/features/queue/` showing live connected workers, idle vs busy state, and active job links

### M2: Queue & Worker Lifecycle Controls
- [ ] Expose `obliterate_queue` (with strict typed confirmation in UI) and `drain_queue` via `BullmqDriver` + `QueueService`
- [ ] Expose `move_stalled` (`moveStalledJobsToWait-8.lua`) and manual job state recovery (`moveJobFromActiveToWait-9.lua`, `moveToDelayed-8.lua`)
- [ ] Support queue rate-limit inspection and clear/override (`getRateLimitTtl-2.lua` / rate-limit keys)
- [ ] Support BullMQ Job Schedulers / Repeatables (`getJobScheduler-1.lua`, `addJobScheduler-11.lua`, `updateJobScheduler-12.lua`, `removeJobScheduler-3.lua`, `removeRepeatable-3.lua`) in core + UI
- [ ] Gate all orchestration mutations behind `EDITOR` / granular queue permissions (`PLAN_7`) and `ConfirmActionDialog`

### M3: BullMQ Flows (Parent / Child Dependencies)
- [ ] Model parent-child job relationships and dependency counts (`getDependencyCounts-4.lua`, `moveToWaitingChildren-7.lua`)
- [ ] Implement `JobService::get_job_flow_tree` resolving parent/children across queues on the same connection
- [ ] Add Flow tree visualization inside `JobView.svelte` (navigable parent/child nodes + dependency state badges)
- [ ] Support adding flow jobs (`addParentJob-6.lua`)

### M4: Multi-Version Driver Registry
- [ ] Detect BullMQ schema/version heuristics per queue (`QueueDetails::version`) and select the matching `BullmqDriver` from `DriverRegistry`
- [ ] Document driver contract and add compatibility tests against BullMQ v4/v5 Redis fixtures
