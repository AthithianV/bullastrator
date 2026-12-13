# Plan 5: One Svelte 5 Frontend for Both Desktop and Web

> Status: **✅ done** · Living architecture notes for `src/`

Supporting both a native Tauri desktop app and a multi-user web dashboard can
easily turn into maintaining two frontends — or one messy codebase full of
compile-time `#ifdef`-style build flags. Our goal with `src/` was **one static
Svelte 5 bundle** that adapts smoothly at runtime.

---

## Runtime Transport Detection Instead of Build Flavors

Originally, the frontend used compile-time `PUBLIC_IS_WEB` flags to decide how
to talk to the backend. That meant Desktop and Web needed separate build
pipelines and subtle UI differences slipped through unnoticed.

Switching to runtime detection (`src/lib/shared/runtime.ts` calling
`@tauri-apps/api/core`'s `isTauri()`) collapsed everything into a single
`adapter-static` build:

- **One transport seam (`src/lib/shared/apiServices/`):** Feature modules like
  `job`, `queue`, `folder`, and `connection` call typed service functions and
  never care whether the call crosses Tauri `invoke` or HTTP `fetch`.
- **Shell adaptation where environments genuinely differ:** Desktop renders
  `TitleBar` (window controls, zoom, native auto-updater) while Web renders
  `WebTitlebar` (login/register guards, logout, user & role management panels).

The trade-off is discipline: any desktop-only API (like native zoom or window
controls) must stay behind `runtime.isDesktop`, or the browser build will trip
over missing Tauri globals.

---

## Keeping Large Queues Snappy Without Live Push

BullMQ queues in production routinely hold tens of thousands of jobs, sometimes
with multi-kilobyte JSON payloads and long stacktraces. Rendering all of that in
a plain HTML table freezes a WebView quickly.

To keep navigation fast (especially keyboard navigation through job lists):
1. **Virtualization:** `JobList.svelte` renders visible rows with
   `@tanstack/svelte-virtual`.
2. **Two-stage loading:** List requests pull lightweight job summaries first so
   headers render immediately, while full JSON payloads (rendered in CodeMirror
   6 / Shiki) and job logs load on demand with **debouncing** as you arrow
   through jobs.
3. **TanStack Query caching & focus refresh:** Cached queries avoid redundant
   backend hits while refreshing cleanly when actions mutate state or the desktop
   window regains focus (`resume-focus`).

We intentionally held off on a live Redis Pub/Sub / WebSocket stream for now.
Push streams add connection state and backpressure complexity on high-throughput
queues; pull-based caching with manual/focus refresh keeps both Tauri IPC and
the Axum server predictable.

---

## Mirroring RBAC in the UI Without Trusting the UI

When a web user only has `VIEWER` access on a connection, letting them click
"Retry All", edit a JSON payload, or hit a delete shortcut just to show a `403`
error toast feels broken. So the frontend disables mutating toolbars, sets
CodeMirror `Editor.svelte` to `readOnly`, and suppresses mutating shortcuts for
`VIEWER` users — while `bullastrator_core` still enforces every check on the
server as the real security boundary. Destructive operations (`delete`,
bulk actions) always route through `ConfirmActionDialog` so a stray keypress
never wipes a queue.
