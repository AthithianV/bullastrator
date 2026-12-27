# Plan 13: In-App AI Panel

> Status: **📅 planned** · Built on top of [Plan 12 (MCP)](PLAN_12_MCP.md) (`bullastrator_core`, `bullastrator_web`, `bullastrator_desktop`, `src/`)

Debugging a failing BullMQ queue usually means bouncing between tabs: read the
stacktrace, inspect the job payload, check if the queue is paused, scan ten
other failures to see if it's the same root cause, and copy-paste into an
external chat window.

Plan 13 brings a **context-aware AI panel directly into Bullastrator** —
grounded in the exact queue/job you're looking at and powered by the **same
tool layer as [Plan 12 (MCP)](PLAN_12_MCP.md)** so permissions, redaction,
bounded reads, and audit logs are never duplicated or bypassed.

---

## Design Principles

1. **Zero lock-in (BYOK + local models).**
   - Users/admins configure their own provider: OpenAI, Anthropic, Gemini, or any
     OpenAI-compatible endpoint (including local **Ollama** / **LM Studio** /
     **vLLM** for air-gapped or privacy-sensitive teams).
   - API keys are stored encrypted at rest via `enc:v1:` AES-256-GCM (same as
     Redis passwords) — never shipped in frontend code or logs.
2. **Privacy & redaction by default.**
   - Before sending any job payload or stacktrace to an external LLM provider,
     apply the same sensitive-field redaction as MCP (`password`, `token`,
     `secret`, `authorization`, `apiKey`, plus user-defined keys).
   - Show a clear indicator of what context is attached to the message (e.g.,
     queue stats, current job ID, redacted payload preview) and let users
     toggle payload attachment off.
3. **Human-in-the-loop for every write action.**
   - The AI panel can **propose** actions (e.g., retry 3 failed jobs, pause a
     queue, promote a delayed job), rendered as structured action cards with
     explicit **Approve / Reject** buttons.
   - No mutation ever executes silently from a model tool call — every write
     goes through the normal RBAC-checked service call and writes to
     `audit_logs`.
4. **Optional & off by default.**
   - Teams that don't configure an LLM provider see no clutter, zero outbound
     requests, and zero extra runtime cost.
5. **One UI for Desktop and Web.**
   - Works across `bullastrator_desktop` (IPC / streaming events) and
     `bullastrator_web` (SSE streaming), matching the shared `src/` runtime
     adapter pattern.

---

## 1. Core Architecture (`bullastrator_core`)

- **Provider adapter (`services/ai.rs`):**
  - Thin streaming client supporting tool calling across configured providers
    (OpenAI-compatible `/v1/chat/completions`, Anthropic Messages, Gemini).
  - Provider config stored per workspace (Web) or locally (Desktop), encrypted
    with `enc:v1:`.
- **Tool reuse with [Plan 12](PLAN_12_MCP.md):**
  - Invoke the exact same read tools (`list_queues`, `list_jobs`, `get_job`,
    `search_jobs`, `list_schedulers`, `get_job_flow`, `list_alert_events`)
    under the active user's identity and RBAC permissions.
  - Write tool calls return a **pending action proposal** to the UI instead of
    executing immediately.
- **Guardrails:**
  - Max tool calls per turn (prevents runaway loops and cost spikes).
  - Token/byte truncation on stacktraces and job payloads.
  - Rate limit per user on Web deployments (optional workspace setting).

---

## 2. Persistence (`bullastrator_storage`)

Keep storage lightweight and optional:
- `ai_provider_configs`: `(id, workspace_id, provider, base_url, model, api_key_encrypted, redaction_keys_json, enabled, created_at, updated_at)`
- Optional `ai_conversations` / `ai_messages` scoped to `(user_id, workspace_id)`
  so users can revisit recent triage threads (with a clear button and optional
  auto-prune retention).

---

## 3. High-Value Built-In Workflows

- **Explain failure:** one-click button inside `JobView.svelte` that summarizes
  the stacktrace, highlights likely causes, and flags whether similar failures
  exist in the queue.
- **Group recent failures:** scan a bounded window of failed jobs and cluster
  them by error signature / root cause.
- **Draft job payload edits / new jobs:** generate or validate a JSON fix and
  load it into the existing CodeMirror editor for review before submitting.
- **Generate cron expressions & alert rules:** turn plain English (e.g.,
  *"every weekday at 9am IST"*) into a validated schedule ([Plan 10](PLAN_10_FLOWS_AND_SCHEDULED_JOBS.md))
  or alert rule ([Plan 11](PLAN_11_ALERTS.md)).
- **Queue health summary:** summarize backlog growth, paused queues, and recent
  audit activity in one view.

---

## 4. Frontend UI (`src/`)

- Collapsible right-hand **AI Panel** drawer (toggle via toolbar button or
  keyboard shortcut / command palette).
- Context chips above the composer showing attached connection/queue/job (with
  one-click remove or "stacktrace only" toggle).
- Streaming markdown responses with:
  - Collapsible tool-call trace (shows exactly what Bullastrator read).
  - Action proposal cards with **Approve** / **Cancel** buttons.
  - Copyable JSON/code blocks and jump links to referenced jobs/queues.
- **AI Settings** section (Admin on Web, local on Desktop): provider preset,
  base URL, model name, encrypted API key, custom redaction keys, enable toggle,
  and connection test button.

---

## What Remains to Build

- Add optional `ai_provider_configs` (and conversation history) migration and
  encrypted key storage.
- Implement the streaming multi-provider AI client with tool calling, redaction,
  and step/size caps in `bullastrator_core`, reusing the tool layer from Plan 12.
- Add SSE streaming endpoint in `bullastrator_web` and streaming IPC events in
  `bullastrator_desktop`, plus an explicit **Approve action** execution path.
- Build the collapsible AI Panel, context chips, action proposal cards, and
  AI Settings UI in `src/`.
- Add tests covering payload redaction, RBAC enforcement on tool calls, pending
  write-action gating (never auto-executed), and encrypted API key handling.
