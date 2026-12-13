# Plan 10: Post-v1.0 — Cross-Queue Search, Metrics, and Audit Logs

> Status: **👉 todo** · Backlog beyond v1.0

Once Desktop + Web parity, granular queue RBAC, and worker orchestration ship
in v1.0, several high-value team features remain intentionally parked here so
they don't compromise production Redis safety or bloat v1.0 scope.

---

## Why Cross-Queue Payload Search and Metrics Wait

Searching for a customer ID across every queue on a Redis host, or plotting
historical throughput and failure-rate charts, are common feature requests.
They are also the easiest ways for a queue dashboard to accidentally hurt a
production Redis instance:

- **Unbounded cross-queue payload scans** (`SCAN` + `HGETALL` across tens of
  thousands of keys) spike Redis CPU and stall active workers. When we build
  multi-queue search, it needs strict cursor budgets, per-scan timeouts, and
  explicit opt-in scope rather than firing blindly across every queue.
- **Historical queue charts** require periodic background sampling
  (`getMetrics-2.lua`) and SQLite retention pruning, adding continuous disk writes
  even when nobody has the dashboard open.

For v1.0, searching within one queue/state at a time and reading live counts on
demand keeps Redis overhead near zero.

---

## Structured Audit Logs Over Grepping Server Output

In single-user desktop mode, you know who retried or deleted a job — you did.
In multi-user web mode, workspace admins eventually need an answer to *"who
drained `orders-queue` ten minutes ago?"* without SSHing into a VM to grep
`tracing` stdout logs.

Post-v1.0, a dedicated `audit_logs` table in SQLite (`actor_user_id`, target,
action, timestamp) will bring that trail straight into the UI, paired with a
configurable pruning window so the database stays compact and shareable
`bullastrator://` / web permalinks so teammates can jump straight to a failing
job.
