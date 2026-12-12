# Plan 3: Desktop Shell (Tauri v2)

Status: **✅ done** (living baseline in `crates/bullastrator_desktop/`)

Native desktop wrapper around `bullastrator_core` and the SvelteKit frontend.
Exposes domain operations over Tauri IPC without running an HTTP server.

## Architecture & Boundaries

- **Single-process native runtime (`src/lib.rs`)**: Initializes the encryption
  key, SQLite database, `AppState`, and passwordless default user
  (`desktop@bullastrator.local` + default `"Bullastrator"` workspace), then binds
  `AppState` via `.manage(...)`.
- **Thin IPC layer (`src/commands/*.rs`)**: Translates Tauri `#[tauri::command]`
  calls directly into `AppState` service calls for the default desktop user.
- **Reference spec**: Full command signatures live in
  [`crates/docs/desktop.md`](../crates/docs/desktop.md).

## Feature Milestones

### M1: Window Chrome & OS Integration
- [x] Minimum window size (`900x600`) and maximized startup
- [x] macOS overlay titlebar (`TitleBarStyle::Overlay`, hidden title, inset traffic lights)
- [x] Windows/Linux frameless custom titlebar (`decorations(false)`) wired to `TitleBar.svelte`
- [x] Window focus event emission (`resume-focus`) for UI state refresh
- [x] App zoom (`set_app_zoom`) and deferred window reveal (`show_main_window`)

### M2: Desktop Bootstrap & Plugins
- [x] Passwordless default user (`desktop@bullastrator.local`) and `"Bullastrator"` workspace auto-creation
- [x] Single-instance lock (`tauri_plugin_single_instance`) focusing main window
- [x] Deep-link handling (`bullastrator://` via `tauri_plugin_deep_link`)
- [x] Built-in desktop auto-updater (`tauri_plugin_updater`) surfaced in `UpdateButton.svelte`
- [x] Native OS/dialog/opener/process/HTTP/log plugins configured

### M3: Native Command Surface
- [x] Connection commands (`connection_command.rs`): CRUD, health check, test Redis
- [x] Workspace commands (`workspace_command.rs`): CRUD, active workspace get/set
- [x] Queue commands (`queue_command.rs`): sync, list by connection/workspace, pause/resume, details
- [x] Tab commands (`tab_command.rs`): CRUD, reorder, active tab get/set
- [x] Job commands (`job_command.rs`): list, get by ID/data/logs, counts, add, update, retry/retry-all, promote/promote-all, delete/delete-all
- [x] Folder commands (`folder_command.rs`): CRUD, toggle queue, reorder folders/queues, list queues for folder
- [x] Settings commands (`settings_command.rs`): zoom, show main window

## Open Follow-ups (tracked in `PLAN_9`)

- [ ] End-to-end desktop release verification across Linux, macOS, and Windows artifacts

## Verification

```bash
npm run tauri dev
```
