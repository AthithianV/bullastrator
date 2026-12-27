# Plan 12: Model Context Protocol (MCP) Server

> Status: **📅 planned** · AI & automation interface (`bullastrator_core`, `bullastrator_web`, `bullastrator_cli`)

When a job fails at 2 AM or a backlog builds up, developers increasingly reach
for coding agents and AI assistants (Claude Desktop, Cursor, IDE agents,
internal incident bots) to investigate. Without a structured interface, people
either paste raw Redis payloads into chat or run ad-hoc `redis-cli` commands
with zero RBAC or audit trail.

Plan 12 exposes Bullastrator through a **read-first Model Context Protocol (MCP)
server** built directly on top of `bullastrator_core` — so every tool call
reuses Bullastrator's existing encryption, connection pool, RBAC (`PLAN_7`),
and `audit_logs`.

---

## Design Principles

1. **Read-first, explicit opt-in for writes.**
   - By default, MCP exposes **read-only inspection tools**.
   - Mutating tools (retry, promote, pause, remove) are disabled unless an
     operator or token explicitly enables write scope — and destructive bulk
     actions (`drain`, `obliterate`) are **never** enabled by default.
2. **Scoped API tokens, never raw Redis creds or user cookies.**
   - Agents authenticate with revocable, hashed **personal/scoped API tokens**
     (same SHA-256 pattern as `sessions` and `password_setup_tokens`).
   - Every token is bound to a `user_id`, an explicit scope (`read` vs.
     `read_write`), optional connection/queue allowlist, and an expiration date.
   - Effective access is the **intersection** of the token's scope and the
     owning user's live RBAC permissions — revoking a user ([Plan 9](PLAN_9_OIDC_AND_SESSION_REVOCATION.md))
     or changing their role immediately restricts the token.
3. **Payload safety & bounded output.**
   - Job lists and payloads enforce strict page/byte caps so an agent can't
     pull 50 MB of Redis data into a context window or stall Redis.
   - Support optional redaction rules for sensitive field names (`password`,
     `token`, `secret`, `authorization`, `apiKey`) before returning job data.
4. **Full audit trail.**
   - Every tool invocation (especially writes) logs into `audit_logs` with
     `source = "mcp"` and the token ID/name so admins can always see what an
     agent inspected or changed.
5. **Two transports from one tool registry.**
   - **Streamable HTTP / SSE** mounted in `bullastrator_web` (e.g. `/mcp`) for
     shared team servers using bearer API tokens.
   - **stdio** subcommand in `bullastrator_cli` (`bullastrator mcp`) for local
     desktop/editor agents talking directly to the local DB & config.

---

## 1. API Tokens (`bullastrator_storage` & `bullastrator_core`)

Add migration for `api_tokens`:
- `(id, user_id, name, token_hash UNIQUE, prefix, scope, allowed_connection_ids_json, expires_at, last_used_at, revoked_at, created_at)`
- `scope`: `READ` | `READ_WRITE` (never bypasses the user's RBAC role).
- Token shown **once** on creation; only SHA-256 digest stored.
- Revocation takes effect immediately on the next request.

---

## 2. Initial MCP Tool Surface

### Read tools (default)
- `list_workspaces` / `list_connections` — scoped to the token's user and
  allowlist (never returns Redis passwords/credentials).
- `list_queues` — synced queues with live state counts (`waiting`, `active`,
  `delayed`, `failed`, `completed`, `paused`).
- `list_jobs` — bounded paginated listing by queue & state.
- `get_job` — job details, payload (with optional redaction), options, attempts,
  and stacktrace.
- `search_jobs` — bounded search within a single queue/state.
- `list_schedulers` / `get_job_flow` — once [Plan 10](PLAN_10_FLOWS_AND_SCHEDULED_JOBS.md) lands.
- `list_alert_events` — once [Plan 11](PLAN_11_ALERTS.md) lands.
- `list_audit_logs` — recent activity scoped to the user's permissions.

### Write tools (opt-in `READ_WRITE` token + `EDITOR` RBAC)
- `retry_job` / `promote_job`
- `pause_queue` / `resume_queue`
- `add_job` (optional separate toggle)
- `remove_job` (single job only; no bulk `drain` / `obliterate` via MCP by default)

### Resources & Prompts (optional follow-up)
- Resource URIs for quick context attachment (e.g. `bullastrator://connection/{id}/queue/{name}`).
- Built-in prompt templates such as *"Triage failed jobs in queue X"* and
  *"Compare stacktraces across recent failures"*.

---

## 3. UI & Management (`src/`)

- Add an **API Tokens** section in User Settings / User Management:
  - Create token (name, scope `Read-only` / `Read + Write`, optional expiry,
    optional connection scope).
  - One-time copy dialog with ready-to-paste MCP client config snippets.
  - Token list showing prefix, scope, last used timestamp, and **Revoke** button.

---

## What Remains to Build

- Add `api_tokens` SQLite migration, hashed token service, and immediate
  revocation support.
- Define the shared MCP tool registry inside `bullastrator_core` (or a thin
  `bullastrator_mcp` crate) with bounded output caps, optional key redaction,
  and `source = "mcp"` audit logging.
- Mount Streamable HTTP `/mcp` in `bullastrator_web` and add `bullastrator mcp`
  (`stdio`) in `bullastrator_cli`.
- Add the API Tokens management UI and tests proving scope intersection,
  read-only enforcement, secret redaction, and immediate revocation.
