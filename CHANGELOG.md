CHANGELOG.md

### [0.2.6] - 14-12-2026

#### Added
- **Tab State Persistence**:
  - Persisted per-status selected job, active job details tab, and `JobView` pane size inside `QueueTab` state (`statusStates`) with optimistic tab updates in `useUpdateTab`.

#### Changed
- **Tab & Query Performance**:
  - Updated `TabContainer` to render only the active tab and gated folder, job detail, job log, and job count queries on active-tab visibility for snappier tab switching.

#### Fixed
- **Default Connection Folders**:
  - Added migration `m2026_12_12_01_ensure_default_folders.sql` to ensure every Redis connection has its default folder.

### [0.2.5] - 06-12-2026

#### Added
- **Connection Password Encryption**:
  - Added AES-256-GCM encryption (`enc:v1:`) for stored Redis connection passwords using OS keychain storage (`keyring`) or `BULLASTRATOR_ENCRYPTION_KEY`, with automatic encryption-on-read for legacy plaintext passwords.
- **About & Release Notes Modal**:
  - Added an info button (`AppInfoButton`) in the titlebar showing the app name, desktop version, GitHub star link, and the latest desktop changelog.

#### Changed
- **Desktop Updater**:
  - Moved the desktop auto-update experience from `UpdateToaster` to an `UpdateButton` popover in `TitleBar`.
- **Confirmation Dialogs**:
  - Unified action confirmations on `ConfirmActionDialog` with optional typed-text confirmation (`requiredText`).
- **Runtime Detection**:
  - Replaced `PUBLIC_IS_WEB` build-time environment checks with dynamic Tauri runtime detection (`runtime.isDesktop` / `runtime.isWeb`).
- **UI & Branding**:
  - Redesigned `EmptyWorkspace` as a full-page wrapper.
  - Moved `QueueSearch` into a shared header slot in `TitleBar`, refined `DialogWrapper`, `ColorPicker`, and `JobView` styling, and updated desktop/mobile application icons.

#### Fixed
- Prevented concurrent queue syncs on the same connection using a backend sync lock and surfaced active `isSyncing` state in `Explorer`.
- Invalidated cached Redis and queue clients in `AppState` when a connection is updated so credential or option changes apply immediately.
- Returned `null` instead of an error when no active workspace is set (`active_optional`).
- Fixed `TabContainer` behavior when closing the last open tab and prevented redundant active-tab mutations.

### [0.2.4] - 03-11-2026
- Added workspace management with case-insensitive duplicate-name validation across the user's workspaces.
- Prevented submitting empty, duplicate, or unchanged workspace names, and preserved form values when workspace operations fail.
- Opened job details with a single click and fixed the first opened job remaining in a loading state.
- Fixed Job View loading behavior during job refetches and added a message when a job is no longer found.
- Closed Job View after promoting, deleting, or retrying a job.

### [0.2.3] - 24-10-2026
- Added a skeleton loading state for Job View, keeping the selected job header visible while details load.
- Added job summary data from the job list for faster Job View header rendering.
- Debounced job detail and log requests to reduce API calls while navigating jobs with the keyboard.
- Updated refresh shortcuts to `Ctrl/Cmd + Shift + R` to avoid conflicting with browser refresh.
- Prevented queue shortcuts from triggering while editing job data or using dialogs.
- Improved Job View and job data editor presentation.

### [0.2.2] - 19-10-2026
- Every Connection will have default folder that will have all queues in the connection. This is not editable.
- Added Short cut support for both folder and Queue Views.
- Search Queue inside Folder View
- Improve UI for Search Command

### [0.2.1] - 17-10-2026
- Show Workers in Folder View.
- Changes Card color for Queues inside Folder View.

## [0.2.0] - 2026-09-16

### Added

- Redis connection management
- BullMQ queue browser
- Queue search
- Job inspection
- Job retry
- Job deletion
- Delayed job promotion
- Queue folders
- Multiple queue tabs
- Bulk job operations
- Folders
