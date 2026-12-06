# Health:

### Health Check
- **Endpoint:** `GET /health`
- **Auth:** Public
- **Params:** None
- **Returns:** `Json<serde_json::Value>` (`{"status": "ok"}`)
- **Description:** Returns the health status of the web API server.

# Auth & User:

### Register
- **Endpoint:** `POST /auth/register`
- **Auth:** Public
- **Body:** `RegisterRequest`
- **Returns:** `AuthResponse` (sets `session` HTTP-only cookie)
- **Description:** Registers a new user account (the first user receives `GLOBAL_ADMIN`) and starts a session.

### Login
- **Endpoint:** `POST /auth/login`
- **Auth:** Public
- **Body:** `LoginRequest`
- **Returns:** `AuthResponse` (sets `session` HTTP-only cookie)
- **Description:** Authenticates an existing user and starts a session.

### Logout
- **Endpoint:** `POST /auth/logout`
- **Auth:** Public (reads `session` cookie)
- **Params:** None
- **Returns:** `{"revoked": bool}` (clears `session` cookie)
- **Description:** Revokes the current session token and clears the session cookie.

### Get Session
- **Endpoint:** `GET /auth/session`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `AuthenticatedUser`
- **Description:** Validates the current session cookie and returns the authenticated user ID and global role (`USER` or `GLOBAL_ADMIN`).

### List Users
- **Endpoint:** `GET /users`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Params:** None
- **Returns:** `Vec<User>`
- **Description:** Lists all registered users in the application.

### List User Roles
- **Endpoint:** `GET /roles`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Query:** `userId?: string`, `entityType?: string`, `search?: string`, `offset?: usize`, `limit?: usize`
- **Returns:** `Paginated<UserRole>`
- **Description:** Lists paginated role assignments filtered by user, entity type, and search query.

### Create User Role
- **Endpoint:** `POST /roles`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Body:** `CreateUserRole`
- **Returns:** `UserRole`
- **Description:** Assigns or replaces a scoped role for a user on a workspace (`MEMBER`, `ADMIN`) or connection (`VIEWER`, `EDITOR`).

### Get Role Options
- **Endpoint:** `GET /roles/options`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Query:** `entityType?: string`, `userId?: string`, `search?: string`, `offset?: usize`, `limit?: usize`
- **Returns:** `Paginated<RoleEntityOption>`
- **Description:** Lists assignable entities (workspaces or connections) for a user.

### Get User Role
- **Endpoint:** `GET /roles/{role_id}`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Path:** `role_id: String`
- **Returns:** `UserRole`
- **Description:** Fetches a single role assignment by composite role ID.

### Update User Role
- **Endpoint:** `PATCH /roles/{role_id}`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Path:** `role_id: String`
- **Body:** `UpdateUserRole`
- **Returns:** `UserRole`
- **Description:** Updates an existing workspace or connection role assignment.

### Delete User Role
- **Endpoint:** `DELETE /roles/{role_id}`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Path:** `role_id: String`
- **Returns:** `u64`
- **Description:** Removes a scoped role assignment.

# Workspace:

### Create Workspace
- **Endpoint:** `POST /workspaces`
- **Auth:** Global Admin (`auth_middleware` + `global_admin_middleware`)
- **Body:** `CreateWorkspace`
- **Returns:** `Workspace`
- **Description:** Creates a new workspace and assigns the creator as `ADMIN`.

### List Workspaces
- **Endpoint:** `GET /workspaces`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `Vec<Workspace>`
- **Description:** Lists all workspaces where the authenticated user is a member (or all workspaces for `GLOBAL_ADMIN`).

### Get Active Workspace
- **Endpoint:** `GET /workspaces/active`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `Option<Workspace>`
- **Description:** Returns the user's currently selected workspace, if any.

### Get Workspace
- **Endpoint:** `GET /workspaces/{workspace_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `workspace_id: String`
- **Returns:** `Option<Workspace>`
- **Description:** Fetches a single workspace by ID.

### Update Workspace
- **Endpoint:** `PATCH /workspaces/{workspace_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `workspace_id: String`
- **Body:** `UpdateWorkspace`
- **Returns:** `Workspace`
- **Description:** Updates workspace metadata (name, icon, color).

### Delete Workspace
- **Endpoint:** `DELETE /workspaces/{workspace_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `workspace_id: String`
- **Returns:** `u64`
- **Description:** Deletes a workspace by ID.

### Select Workspace
- **Endpoint:** `POST /workspaces/{workspace_id}/select`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `workspace_id: String`
- **Returns:** `Workspace`
- **Description:** Sets the specified workspace as the user's active workspace.

### List Workspace Members
- **Endpoint:** `GET /connections/{connection_id}/members`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String` (handled as `workspace_id`)
- **Returns:** `Vec<WorkspaceMember>`
- **Description:** Lists members of a workspace.

### Add Workspace Member
- **Endpoint:** `POST /connections/{connection_id}/members`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String` (handled as `workspace_id`)
- **Body:** `AddMemberRequest`
- **Returns:** `WorkspaceMember`
- **Description:** Adds a user to a workspace with a specified role.

### Update Workspace Member
- **Endpoint:** `PATCH /connections/{connection_id}/members/{user_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String` (handled as `workspace_id`), `user_id: String`
- **Body:** `UpdateWorkspaceMember`
- **Returns:** `WorkspaceMember`
- **Description:** Updates a member's role in a workspace.

### Remove Workspace Member
- **Endpoint:** `DELETE /connections/{connection_id}/members/{user_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String` (handled as `workspace_id`), `user_id: String`
- **Returns:** `u64`
- **Description:** Removes a member from a workspace.

# Connection:

### List Connections
- **Endpoint:** `GET /connections`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `Vec<Connection>`
- **Description:** Lists all connections in the active workspace.

### Create Connection
- **Endpoint:** `POST /connections`
- **Auth:** Authenticated (`auth_middleware`)
- **Body:** `CreateConnection`
- **Returns:** `Connection`
- **Description:** Creates a new Redis connection in the active workspace with encrypted credentials.

### List Connection Queues
- **Endpoint:** `GET /connections/queues/list`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `Vec<ConnectionWithQueues>`
- **Description:** Lists all connections and their queues within the active workspace.

### Get Connection
- **Endpoint:** `GET /connections/{connection_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Returns:** `Option<ConnectionDetails>`
- **Description:** Fetches full connection details by ID.

### Update Connection
- **Endpoint:** `PATCH /connections/{connection_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Body:** `UpdateConnection`
- **Returns:** `Connection`
- **Description:** Updates an existing connection and invalidates its cached Redis/queue client.

### Delete Connection
- **Endpoint:** `DELETE /connections/{connection_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Returns:** `u64`
- **Description:** Deletes a connection by ID.

### Test Redis Connection
- **Endpoint:** `POST /connections/redis/test`
- **Auth:** Authenticated (`auth_middleware`)
- **Body:** `RedisVersionRequest`
- **Returns:** `bool`
- **Description:** Tests connectivity (`PING`) to a Redis server before saving a connection.

### Check Redis Health
- **Endpoint:** `GET /connections/{connection_id}/redis/health`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Returns:** `bool`
- **Description:** Verifies Redis connectivity for an existing connection.

### Check Redis Version
- **Endpoint:** `POST /connections/redis/version`
- **Auth:** Authenticated (`auth_middleware`)
- **Body:** `RedisVersionRequest`
- **Returns:** `{"supported": true}`
- **Description:** Validates that the target Redis server meets the minimum version requirement (6.2+).

# Folder:

### Create Folder
- **Endpoint:** `POST /folders`
- **Auth:** Authenticated (`auth_middleware`)
- **Body:** `CreateFolder`
- **Returns:** `Folder`
- **Description:** Creates a new queue folder and opens a corresponding tab.

### List Folders
- **Endpoint:** `GET /folders/connection/{connection_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Returns:** `Vec<FolderWithQueues>`
- **Description:** Lists all folders and their assigned queues for a connection.

### Get Folder
- **Endpoint:** `GET /folders/{folder_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `folder_id: String`
- **Returns:** `Option<Folder>`
- **Description:** Fetches a single folder by ID.

### Update Folder
- **Endpoint:** `PATCH /folders/{folder_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `folder_id: String`
- **Body:** `UpdateFolder`
- **Returns:** `Folder`
- **Description:** Renames a folder and its associated tab if open.

### Delete Folder
- **Endpoint:** `DELETE /folders/{folder_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `folder_id: String`
- **Returns:** `u64`
- **Description:** Deletes a folder by ID.

### Get Queues For Folder
- **Endpoint:** `GET /folders/{folder_id}/queues`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `folder_id: String`
- **Returns:** `Vec<ReadQueueWithCounts>`
- **Description:** Fetches queues in a folder along with their live Redis job counts.

### Reorder Folder Queues
- **Endpoint:** `POST /folders/{folder_id}/queues/reorder`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `folder_id: String`
- **Body:** `ReorderFolderQueuesRequest`
- **Returns:** `()`
- **Description:** Updates the sort order of queues within a folder.

### Reorder Folders
- **Endpoint:** `POST /folders/connection/{connection_id}/reorder`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Body:** `ReorderFoldersRequest`
- **Returns:** `()`
- **Description:** Updates the sort order of custom folders for a connection.

### Toggle Queue In Folder
- **Endpoint:** `POST /folders/{folder_id}/queues/{queue_id}/toggle`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `folder_id: String`, `queue_id: String`
- **Returns:** `bool`
- **Description:** Adds or removes a queue from a folder and returns whether it is now included.

# Queue:

### Sync Queues
- **Endpoint:** `GET /queues/sync/{connection_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`
- **Returns:** `Vec<String>`
- **Description:** Scans Redis for BullMQ queues under the connection prefix and syncs them to local storage.

### Get Queue Details
- **Endpoint:** `GET /queues/{connection_id}/{queue_name}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Returns:** `QueueDetails`
- **Description:** Fetches queue metadata (paused state, BullMQ version, prefix, active worker count).

### Pause Or Resume Queue
- **Endpoint:** `POST /queues/{connection_id}/{queue_name}/pause`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `PauseRequest`
- **Returns:** `String`
- **Description:** Pauses or resumes a BullMQ queue in Redis.

# Tabs:

### List Tabs
- **Endpoint:** `GET /tabs`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `Vec<Tab>`
- **Description:** Lists all tabs in the active workspace for the authenticated user.

### Create Tab
- **Endpoint:** `POST /tabs`
- **Auth:** Authenticated (`auth_middleware`)
- **Body:** `CreateTab`
- **Returns:** `Tab`
- **Description:** Creates a new workspace tab.

### Get Active Tab
- **Endpoint:** `GET /tabs/active`
- **Auth:** Authenticated (`auth_middleware`)
- **Params:** None
- **Returns:** `Option<String>`
- **Description:** Returns the active tab ID in the active workspace.

### Reorder Tabs
- **Endpoint:** `POST /tabs/reorder`
- **Auth:** Authenticated (`auth_middleware`)
- **Body:** `ReorderTabsRequest`
- **Returns:** `()`
- **Description:** Updates the display order of tabs in the active workspace.

### Get Tab
- **Endpoint:** `GET /tabs/{tab_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `tab_id: String`
- **Returns:** `Option<Tab>`
- **Description:** Fetches a single tab by ID.

### Update Tab
- **Endpoint:** `PATCH /tabs/{tab_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `tab_id: String`
- **Body:** `UpdateTab`
- **Returns:** `Tab`
- **Description:** Updates an existing tab's properties.

### Delete Tab
- **Endpoint:** `DELETE /tabs/{tab_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `tab_id: String`
- **Returns:** `u64`
- **Description:** Deletes a tab by ID.

### Select Tab
- **Endpoint:** `POST /tabs/{tab_id}/select`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `tab_id: String`
- **Returns:** `()`
- **Description:** Marks the specified tab as active.

# Job:

### List Jobs
- **Endpoint:** `GET /connections/{connection_id}/queues/{queue_name}/jobs`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Query:** `JobSearchRequest` (`status`, `filters`, `cursor`, `limit`)
- **Returns:** `JobSearchResult`
- **Description:** Lists or searches jobs in a queue by status with cursor pagination and filters.

### Add Jobs
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `Vec<AddJobModel>`
- **Returns:** `Vec<String>`
- **Description:** Enqueues one or more new jobs into a queue.

### Get Job Data
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/data`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `JobDataRequest`
- **Returns:** `Vec<serde_json::Value>`
- **Description:** Fetches raw JSON job payloads for specific job IDs or an index range.

### Get Job Counts
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/counts`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `JobCountsRequest`
- **Returns:** `Vec<QueueJobCounts>`
- **Description:** Returns job counts across all BullMQ states for the specified queues.

### Update Job
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/update`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `UpdateJobRequest`
- **Returns:** `String`
- **Description:** Updates the JSON payload of an existing job.

### Retry Jobs
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/retry`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `RetryJobsRequest`
- **Returns:** `Vec<String>`
- **Description:** Retries or reprocesses selected failed or completed jobs.

### Promote Jobs
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/promote`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `JobIdsRequest`
- **Returns:** `Vec<String>`
- **Description:** Promotes selected delayed jobs to waiting.

### Delete Jobs
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/delete`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `DeleteJobsRequest`
- **Returns:** `Vec<String>`
- **Description:** Removes selected jobs from a queue.

### Get Job
- **Endpoint:** `GET /connections/{connection_id}/queues/{queue_name}/jobs/{job_id}`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`, `job_id: String`
- **Query:** `JobStatusQuery` (`status`)
- **Returns:** `Option<JobDetails>`
- **Description:** Fetches detailed job information by job ID and expected status.

### Get Job Logs
- **Endpoint:** `GET /connections/{connection_id}/queues/{queue_name}/jobs/{job_id}/logs`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`, `job_id: String`
- **Returns:** `Vec<String>`
- **Description:** Retrieves execution log lines for a job.

### Retry All Jobs
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/retry-all`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `RetryAllRequest`
- **Returns:** `String`
- **Description:** Retries or reprocesses all jobs in the failed or completed state.

### Promote All Jobs
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/promote-all`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Returns:** `String`
- **Description:** Promotes all delayed jobs in a queue to waiting.

### Delete Jobs In State
- **Endpoint:** `POST /connections/{connection_id}/queues/{queue_name}/jobs/delete-state`
- **Auth:** Authenticated (`auth_middleware`)
- **Path:** `connection_id: String`, `queue_name: String`
- **Body:** `DeleteStateRequest`
- **Returns:** `String`
- **Description:** Removes all jobs in a given status from a queue.
