# Connection:

### Create Connection
- **Command:** `create_connection`
- **Params:** `data: CreateConnection`
- **Returns:** `Result<Connection, String>`
- **Description:** Checks the Redis server version (6.2+) and creates a new Redis connection in the active workspace.

### Update Connection
- **Command:** `update_connection`
- **Params:** `id: String`, `data: UpdateConnection`
- **Returns:** `Result<Connection, String>`
- **Description:** Updates an existing connection and invalidates its cached Redis/queue client.

### Delete Connection
- **Command:** `delete_connection`
- **Params:** `id: String`
- **Returns:** `Result<String, String>`
- **Description:** Deletes a connection by ID.

### Get Connection
- **Command:** `get_connection`
- **Params:** `id: String`
- **Returns:** `Result<Option<ConnectionDetails>, String>`
- **Description:** Fetches full connection details by ID.

### Get All Connections
- **Command:** `get_all_connections`
- **Params:** None
- **Returns:** `Result<Vec<Connection>, String>`
- **Description:** Lists all connections in the active workspace.

### Start Health Check
- **Command:** `start_health_check`
- **Params:** `connection_id: String`
- **Returns:** `Result<bool, String>`
- **Description:** Verifies Redis connectivity (`PING`) for an existing connection.

### Test Redis Connection
- **Command:** `test_redis_connection`
- **Params:** `host: String`, `port: i32`, `username: Option<String>`, `password: Option<String>`, `db: i32`, `is_tls_enabled: bool`
- **Returns:** `Result<bool, String>`
- **Description:** Tests connectivity to a Redis server before saving a connection.

# Workspace:

### Create Workspace
- **Command:** `create_workspace`
- **Params:** `data: CreateWorkspace`
- **Returns:** `Result<Workspace, String>`
- **Description:** Creates a new workspace for the default desktop user.

### Get All Workspaces
- **Command:** `get_all_workspaces`
- **Params:** None
- **Returns:** `Result<Vec<Workspace>, String>`
- **Description:** Lists all workspaces accessible to the default desktop user.

### Get Workspace By ID
- **Command:** `get_workspace_by_id`
- **Params:** `id: String`
- **Returns:** `Result<Option<Workspace>, String>`
- **Description:** Fetches a single workspace by ID.

### Get Active Workspace
- **Command:** `get_active_workspace`
- **Params:** None
- **Returns:** `Result<Option<Workspace>, String>`
- **Description:** Returns the user's currently active workspace, if set.

### Set Active Workspace
- **Command:** `set_active_workspace`
- **Params:** `workspace_id: String`
- **Returns:** `Result<Workspace, String>`
- **Description:** Sets the active workspace for the default desktop user.

### Update Workspace
- **Command:** `update_workspace`
- **Params:** `id: String`, `data: UpdateWorkspace`
- **Returns:** `Result<Workspace, String>`
- **Description:** Updates workspace metadata (name, icon, color).

### Delete Workspace
- **Command:** `delete_workspace`
- **Params:** `id: String`
- **Returns:** `Result<u64, String>`
- **Description:** Deletes a workspace by ID.

# Queue:

### Sync All Queue Names
- **Command:** `sync_all_queue_names`
- **Params:** `connection_id: String`
- **Returns:** `Result<(), String>`
- **Description:** Scans Redis for BullMQ queues under the connection prefix and syncs them to local storage.

### Get All Queues By Connection
- **Command:** `get_all_queues_by_connection`
- **Params:** `connection_id: String`
- **Returns:** `Result<Vec<Queue>, String>`
- **Description:** Lists all stored queues for a specific connection.

### Get All Queues By Workspace
- **Command:** `get_all_queues_by_workspace`
- **Params:** None
- **Returns:** `Result<Vec<ConnectionWithQueues>, String>`
- **Description:** Lists all connections and their queues within the active workspace.

### Pause Queue
- **Command:** `pause_queue`
- **Params:** `connection_id: String`, `queue_name: String`, `should_pause: bool`
- **Returns:** `Result<String, String>`
- **Description:** Pauses or resumes a BullMQ queue in Redis.

### Get Queue Details
- **Command:** `get_queue_details`
- **Params:** `connection_id: String`, `queue_name: String`
- **Returns:** `Result<QueueDetails, String>`
- **Description:** Fetches queue metadata (paused state, BullMQ version, prefix, active worker count).

# Tabs:

### Create Tab
- **Command:** `create_tab`
- **Params:** `data: CreateTab`
- **Returns:** `Result<Tab, String>`
- **Description:** Creates a new workspace tab.

### Update Tab
- **Command:** `update_tab`
- **Params:** `id: String`, `data: UpdateTab`
- **Returns:** `Result<Tab, String>`
- **Description:** Updates an existing tab's properties.

### Delete Tab
- **Command:** `delete_tab`
- **Params:** `id: String`
- **Returns:** `Result<String, String>`
- **Description:** Deletes a tab by ID.

### Get Tab
- **Command:** `get_tab`
- **Params:** `id: String`
- **Returns:** `Result<Option<Tab>, String>`
- **Description:** Fetches a single tab by ID.

### Get All Tabs
- **Command:** `get_all_tabs`
- **Params:** None
- **Returns:** `Result<Vec<Tab>, String>`
- **Description:** Lists all tabs in the active workspace for the user.

### Reorder Tabs
- **Command:** `reorder_tabs`
- **Params:** `ordered_ids: Vec<String>`
- **Returns:** `Result<(), String>`
- **Description:** Updates the display order of tabs in the active workspace.

### Set Active Tab
- **Command:** `set_active_tab`
- **Params:** `tab_id: Option<String>`
- **Returns:** `Result<(), String>`
- **Description:** Marks the specified tab as active.

### Get Active Tab
- **Command:** `get_active_tab`
- **Params:** None
- **Returns:** `Result<Option<String>, String>`
- **Description:** Returns the active tab ID in the active workspace.

# Job:

### Get Jobs In Queue
- **Command:** `get_jobs_in_queue`
- **Params:** `connection_id: String`, `queue_name: String`, `status: JobStatus`, `filters: Vec<JobFilterType>`, `cursor: usize`, `limit: usize`
- **Returns:** `Result<JobSearchResult, String>`
- **Description:** Lists or searches jobs in a queue by status with cursor pagination and filters.

### Get Jobs By ID
- **Command:** `get_jobs_by_id`
- **Params:** `connection_id: String`, `queue_name: String`, `job_id: String`, `status: JobStatus`
- **Returns:** `Result<Option<JobDetails>, String>`
- **Description:** Fetches detailed job information by job ID and expected status.

### Get Jobs Data
- **Command:** `get_jobs_data`
- **Params:** `connection_id: String`, `queue_name: String`, `job_ids: Vec<String>`, `status: JobStatus`, `start: Option<i32>`, `end: Option<i32>`
- **Returns:** `Result<Vec<Value>, String>`
- **Description:** Fetches raw JSON job payloads for specific job IDs or an index range.

### Get Job Logs
- **Command:** `get_job_logs`
- **Params:** `connection_id: String`, `queue_name: String`, `job_id: String`
- **Returns:** `Result<Vec<String>, String>`
- **Description:** Retrieves execution log lines for a job.

### Get Job Count In Queue
- **Command:** `get_job_count_in_queue`
- **Params:** `connection_id: String`, `queue_name: String`
- **Returns:** `Result<Vec<QueueJobCounts>, String>`
- **Description:** Returns job counts across all BullMQ states for a queue.

### Add Job To Queue
- **Command:** `add_job_to_queue`
- **Params:** `connection_id: String`, `queue_name: String`, `jobs: Vec<AddJobModel>`
- **Returns:** `Result<Vec<String>, String>`
- **Description:** Enqueues one or more new jobs into a queue.

### Update Job Data
- **Command:** `update_job_data`
- **Params:** `queue_name: String`, `connection_id: String`, `job_id: String`, `job_data: Value`
- **Returns:** `Result<String, String>`
- **Description:** Updates the JSON payload of an existing job.

### Retry Failed Jobs
- **Command:** `retry_failed_jobs`
- **Params:** `queue_name: String`, `connection_id: String`, `job_ids: Vec<String>`, `strategy: RetryStrategy`, `retry_job_status: RetryJobStatus`
- **Returns:** `Result<Vec<String>, String>`
- **Description:** Retries or reprocesses selected failed or completed jobs.

### Retry All Failed Jobs
- **Command:** `retry_all_failed_jobs`
- **Params:** `queue_name: String`, `connection_id: String`, `strategy: RetryStrategy`, `retry_job_status: RetryJobStatus`
- **Returns:** `Result<String, String>`
- **Description:** Retries or reprocesses all jobs in the failed or completed state.

### Promote Jobs
- **Command:** `promote_jobs`
- **Params:** `queue_name: String`, `connection_id: String`, `job_ids: Vec<String>`
- **Returns:** `Result<Vec<String>, String>`
- **Description:** Promotes selected delayed jobs to waiting.

### Promote All Jobs
- **Command:** `promote_all_jobs`
- **Params:** `queue_name: String`, `connection_id: String`
- **Returns:** `Result<String, String>`
- **Description:** Promotes all delayed jobs in a queue to waiting.

### Delete Jobs
- **Command:** `delete_jobs`
- **Params:** `queue_name: String`, `connection_id: String`, `job_ids: Vec<String>`
- **Returns:** `Result<Vec<String>, String>`
- **Description:** Removes selected jobs from a queue.

### Delete All Jobs
- **Command:** `delete_all_jobs`
- **Params:** `queue_name: String`, `status: JobStatus`, `connection_id: String`
- **Returns:** `Result<String, String>`
- **Description:** Removes all jobs in a given status from a queue.

# Folder:

### Create Folder
- **Command:** `create_folder`
- **Params:** `data: CreateFolder`
- **Returns:** `Result<Folder, String>`
- **Description:** Creates a new queue folder and opens a corresponding tab.

### Get All Folders
- **Command:** `get_all_folders`
- **Params:** `connection_id: String`
- **Returns:** `Result<Vec<FolderWithQueues>, String>`
- **Description:** Lists all folders and their assigned queues for a connection.

### Get Folder By ID
- **Command:** `get_folder_by_id`
- **Params:** `id: String`
- **Returns:** `Result<Option<Folder>, String>`
- **Description:** Fetches a single folder by ID.

### Update Folder
- **Command:** `update_folder`
- **Params:** `id: String`, `title: String`
- **Returns:** `Result<Folder, String>`
- **Description:** Renames a folder and its associated tab if open.

### Delete Folder
- **Command:** `delete_folder`
- **Params:** `id: String`
- **Returns:** `Result<String, String>`
- **Description:** Deletes a folder by ID.

### Toggle Queue In Folder
- **Command:** `toggle_queue_in_folder`
- **Params:** `folder_id: String`, `queue_id: String`
- **Returns:** `Result<bool, String>`
- **Description:** Adds or removes a queue from a folder and returns whether it is now included.

### Reorder Folder Queues
- **Command:** `reorder_folder_queues`
- **Params:** `folder_id: String`, `ordered_queue_ids: Vec<String>`
- **Returns:** `Result<(), String>`
- **Description:** Updates the sort order of queues within a folder.

### Reorder Folders
- **Command:** `reorder_folders`
- **Params:** `connection_id: String`, `ordered_folder_ids: Vec<String>`
- **Returns:** `Result<(), String>`
- **Description:** Updates the sort order of custom folders for a connection.

### Get Queues For Folder
- **Command:** `get_queues_for_folder`
- **Params:** `folder_id: String`
- **Returns:** `Result<Vec<ReadQueueWithCounts>, String>`
- **Description:** Fetches queues in a folder along with their live Redis job counts.

# Settings:

### Set App Zoom
- **Command:** `set_app_zoom`
- **Params:** `scale: f64`
- **Returns:** `()`
- **Description:** Sets the Tauri webview zoom scale.

### Show Main Window
- **Command:** `show_main_window`
- **Params:** None
- **Returns:** `()`
- **Description:** Shows and focuses the main desktop window.
