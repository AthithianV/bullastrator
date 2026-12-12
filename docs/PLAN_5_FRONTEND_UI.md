# Plan 5: Frontend UI (Svelte 5 & Dual-Mode Transport)

Status: **✅ done** (living baseline in `src/`)

Unified Svelte 5 + SvelteKit + TypeScript + Tailwind CSS v4 frontend running
identically inside the Tauri desktop shell and as an embedded web app.

## Architecture & Boundaries

- **Runtime detection (`src/lib/shared/runtime.ts`)**: `runtime.isDesktop` /
  `runtime.isWeb` via `@tauri-apps/api/core` `isTauri()` (no build-time split),
  plus `window.__BULLASTRATOR_CONFIG__` for web theme defaults.
- **Transport seam (`src/lib/shared/apiServices/`)**: Every feature module calls
  typed `apiServices/*` helpers that route to Tauri `invoke` on desktop or HTTP
  `fetch` on web.
- **Feature-sliced UI (`src/lib/features/`)**: `connection`, `explorer`, `folder`,
  `queue`, `job`, `search`, `settings`, `sidebar`, `tabs`, `user`, `workspace`.

## Feature Milestones

### M1: App Shell, Workspaces & Auth Flows
- [x] Desktop `TitleBar.svelte` (window controls, update popover, `AppInfoButton`, shared `QueueSearch`) and `WebTitlebar.svelte` (auth/user controls, logout)
- [x] Login (`/login`) and registration (`/register`) routes + `ProtectedRoute.svelte`
- [x] `WorkspaceSelector.svelte`, `WorkspaceForm.svelte`, and `EmptyWorkspace.svelte` (including unassigned non-admin state)
- [x] `UserManagementPanel.svelte` and `RoleManagement.svelte` for `GLOBAL_ADMIN` users (Workspaces & Connections tabs with search + infinite scroll)

### M2: Sidebar, Explorer, Folders & Tabs
- [x] `AppSideBar.svelte`, `MiniSideBar.svelte`, and `Explorer.svelte` tree view with connection sync state (`isSyncing`)
- [x] `ConnectionForm.svelte` with test-connection and TLS options
- [x] Non-editable per-connection default folder showing all queues + custom `CreateEditFolder.svelte`
- [x] `FolderTab.svelte`, `FolderList.svelte`, `FolderToolbar.svelte` (queue cards, worker counts, drag-and-drop ordering via `svelte-dnd-action`)
- [x] Multi-tab `TabContainer.svelte` with `Ctrl + K` `QueueSearch.svelte` command palette and keyboard shortcuts

### M3: Queue Inspection & Job Operations
- [x] `QueueTab.svelte`, `QueueToolbar.svelte`, `QueueStatusbar.svelte` across all BullMQ job states
- [x] Virtualized `JobList.svelte` (`@tanstack/svelte-virtual`) and TanStack Query caching (`@tanstack/svelte-query`)
- [x] `JobView.svelte`, `JobData.svelte`, `JobError.svelte`, `JobTimeline.svelte`, `JobExportData.svelte` with debounced detail/log fetching and skeleton loading
- [x] CodeMirror 6 JSON editor (`Editor.svelte`) and Shiki syntax highlighting (`TextViewer.svelte`)
- [x] Single and bulk operations (add, edit payload, retry, promote, delete) gated by `ConfirmActionDialog.svelte`

### M4: Role-Aware UI & Accessibility
- [x] Read-only `VIEWER` enforcement across `Explorer`, `FolderList`, `FolderTab`, `QueueToolbar`, `JobView`, `JobData`, `Editor` (`readOnly`), `WorkspaceSelector`
- [x] Mutating folder/queue shortcuts disabled for `VIEWER` users and while editing inputs/dialogs
- [x] Dark/light theme support (`mode-watcher`), `ColorPicker`, and desktop zoom (`Zoom.svelte`)

## Verification

```bash
npm run check
npm run build
```
