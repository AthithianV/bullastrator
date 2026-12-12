# Plan 10: Cross-Queue Search, Metrics & Collaboration

Status: **👉 todo** (post-v1.0 / backlog)

High-leverage productivity, observability, and team features listed on the
project roadmap beyond the core v1.0 release bar.

## Feature Milestones

### M1: Cross-Queue & Payload Search
- [ ] Global search across multiple queues/states in a connection or folder (job ID, job name, JSON payload substring/path)
- [ ] Saved search filters and recent query history per workspace

### M2: Queue Metrics & Historical Trends
- [ ] Periodic throughput / failure-rate sampling (`getMetrics-2.lua` + lightweight local rollup)
- [ ] Queue latency, completion rate, and failed-job trend charts in `FolderTab` / `QueueTab`

### M3: Audit Log & Team Collaboration
- [ ] Record mutating job/queue/connection/role actions (`actor_user_id`, target, timestamp, summary) in SQLite
- [ ] Filterable Audit Log view for Workspace `ADMIN` and `GLOBAL_ADMIN`
- [ ] Shareable job/queue deep links (`bullastrator://` on desktop, permalink URLs on web)
