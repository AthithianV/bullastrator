# Plan 10: Alerts & Queue Health Notifications

> Status: **📅 planned** · Proactive monitoring (`bullastrator_storage`, `bullastrator_core`, `bullastrator_web`, `src/`)

Dashboards only help when someone is already staring at them. When a queue
silently stalls, loses its workers, or spikes in failed jobs overnight, teams
need Bullastrator to tell them where they already work — Slack, Discord, PagerDuty,
Teams, email, or a generic webhook.

Plan 10 adds **lightweight, self-hosted alerting** driven directly from
Bullastrator's existing Rust core and SQLite database, with zero external
alertmanager infrastructure required.

---

## Design Principles

1. **Gentle on Redis.** Alert evaluation reads cheap queue metadata
   (`getCounts-1.lua`, rate-limit TTL, active worker count) on a configurable
   interval — never payload scans (`HGETALL` / `SCAN`).
2. **Noise-free by default.** Every rule supports a **sustained duration**
   (`for_seconds`), **cooldown**, and **resolved** notification so a brief
   10-second spike doesn't page anyone.
3. **Scoped to workspaces & RBAC.** Alert rules and channels belong to a
   `workspace_id` and respect connection/queue permissions (`PLAN_7`): only
   Workspace `ADMIN`s (or `GLOBAL_ADMIN`s) can manage channels and rules.
4. **Secrets stay encrypted.** Webhook URLs, Slack tokens, and SMTP credentials
   use the exact same `enc:v1:` AES-256-GCM encryption layer as Redis passwords
   (`bullastrator_core::utils::crypto`).
5. **Works in Web/CLI mode first.** Alert evaluation runs as a background task
   in `bullastrator_web` / `bullastrator_cli` (always-on servers). Desktop mode
   can reuse the UI for remote servers or stay opt-in for local notifications.

---

## 1. Storage Schema (`bullastrator_storage`)

Add tables in a new migration:
- **`alert_channels`**: `(id, workspace_id, name, channel_type, config_encrypted, enabled, created_by, created_at, updated_at)`
  - `channel_type`: `WEBHOOK` | `SLACK` | `DISCORD` | `EMAIL` (SMTP)
- **`alert_rules`**: `(id, workspace_id, connection_id, queue_name, name, metric, operator, threshold, for_seconds, cooldown_seconds, severity, channel_ids_json, notify_on_resolve, enabled, created_by, created_at, updated_at)`
  - `queue_name = NULL` targets all queues on that connection (or exact queue name).
  - Metrics:
    - `failed_count` (failed jobs >= threshold)
    - `waiting_count` (backlog >= threshold)
    - `delayed_count` (delayed jobs >= threshold)
    - `stalled_or_oldest_wait_age` (oldest waiting job older than N seconds)
    - `active_workers` (connected workers == 0 / < threshold)
    - `queue_paused` (queue unexpectedly paused)
    - `connection_unreachable` (Redis ping/connect failure)
- **`alert_events`**: `(id, rule_id, workspace_id, connection_id, queue_name, status, severity, observed_value, threshold, message, delivered_at, delivery_error, created_at)`
  - `status`: `FIRING` | `RESOLVED` | `DELIVERY_FAILED`
  - Includes a configurable retention window so SQLite stays compact.

---

## 2. Core Evaluator & Dispatchers (`bullastrator_core`)

- **`AlertEvaluator` background task:**
  - Runs on a configurable tick (default e.g. `30s`, grouped by `connection_id`
    so each Redis host is queried once per tick, not once per rule).
  - Maintains per-rule firing state (`pending` → `firing` → `resolved`) so
    `for_seconds` and `cooldown_seconds` behave predictably.
  - Skips evaluation gracefully when a connection is deleted or disabled.
- **`AlertDispatcher`:**
  - Formats clean, structured payloads with direct deep-links back to the
    affected queue in Bullastrator (`public_base_url` when configured).
  - Supports retries with exponential backoff and per-channel timeout so a slow
    webhook never stalls rule evaluation.
  - SSRF guardrails for custom webhooks (configurable allow/deny policy for
    private/loopback targets when deployed on shared hosts).
  - Provides a **Send Test** action so admins can verify a channel before
    wiring real rules to it.

---

## 3. Web API (`bullastrator_web`)

- `GET/POST /alerts/channels`, `PATCH/DELETE /alerts/channels/{id}`, `POST /alerts/channels/{id}/test`
- `GET/POST /alerts/rules`, `PATCH/DELETE /alerts/rules/{id}`
- `GET /alerts/events?status=&ruleId=&offset=&limit=` (read: `MEMBER` for events
  on queues they can view; manage rules/channels: Workspace `ADMIN` /
  `GLOBAL_ADMIN`).
- Audit events for channel/rule creation, edits, deletion, and test sends.

---

## 4. Frontend UI (`src/`)

- Add an **Alerts** view in the workspace shell with three tabs:
  1. **Active & History** — firing/resolved alert events with severity badges,
     observed vs. threshold values, and quick jump to the queue.
  2. **Rules** — create/edit rule drawer (connection, queue or all queues,
     metric, operator, threshold, sustained duration, cooldown, severity,
     channels, enable toggle).
  3. **Channels** — configure Webhook / Slack / Discord / SMTP channels with
     masked secrets and a **Send test** button.

---

## What Remains to Build

- Add SQLite migration, encrypted config helpers, and repositories for
  `alert_channels`, `alert_rules`, and `alert_events`.
- Build the grouped `AlertEvaluator` scheduler and pluggable dispatchers
  (Webhook, Slack, Discord, SMTP) in `bullastrator_core`.
- Wire background evaluator lifecycle cleanly into `bullastrator_web` /
  `bullastrator_cli` shutdown signals.
- Add REST endpoints, Workspace `ADMIN` RBAC guards, audit logs, and the
  Alerts UI in `src/`.
- Add tests covering `for_seconds` debounce, cooldown suppression, resolved
  notifications, encryption at rest, and webhook retry/error handling.
