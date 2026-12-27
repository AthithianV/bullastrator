use anyhow::{Context, Result, bail};
use semver::Version;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::timeout;

use bullastrator_storage::{
    models::{
        AccessScope, Connection, ConnectionAccess, ConnectionDetails, ConnectionRole,
        ConnectionWithQueues, CreateConnection, UpdateConnection, WorkspacePermissionError,
        WorkspaceRole, connection::InsecureConnectionCredentials,
    },
    repositories::ConnectionRepository,
};

pub fn resolve_folder_role(
    access: ConnectionAccess,
    explicit_folder_role: Option<ConnectionRole>,
) -> Option<ConnectionRole> {
    if let Some(role) = explicit_folder_role {
        return Some(role);
    }
    if access.folder_scope == AccessScope::ALL {
        return Some(access.role);
    }
    None
}

pub fn resolve_queue_role(
    access: ConnectionAccess,
    explicit_queue_role: Option<ConnectionRole>,
    containing_folder_roles: &[ConnectionRole],
    in_any_custom_folder: bool,
) -> Option<ConnectionRole> {
    if let Some(role) = explicit_queue_role {
        return Some(role);
    }
    if let Some(max_folder_role) = containing_folder_roles
        .iter()
        .copied()
        .max_by_key(|role| role.level())
    {
        return Some(max_folder_role);
    }
    if access.queue_scope == AccessScope::ALL
        || (access.folder_scope == AccessScope::ALL && in_any_custom_folder)
    {
        return Some(access.role);
    }
    None
}

#[derive(Debug, Clone)]
pub struct EffectiveConnectionAccess {
    pub is_admin: bool,
    pub access: Option<ConnectionAccess>,
    pub folder_roles: HashMap<String, ConnectionRole>,
    pub queue_roles: HashMap<String, ConnectionRole>,
    pub queue_folders: HashMap<String, Vec<String>>,
}

impl EffectiveConnectionAccess {
    pub fn folder_role(&self, folder_id: &str, connection_id: &str) -> Option<ConnectionRole> {
        if self.is_admin {
            return Some(ConnectionRole::EDITOR);
        }
        let access = self.access?;
        if folder_id == connection_id {
            return Some(ConnectionRole::VIEWER);
        }
        resolve_folder_role(access, self.folder_roles.get(folder_id).copied())
    }

    pub fn folder_role_label(&self, folder_id: &str, connection_id: &str) -> Option<String> {
        if self.is_admin {
            return Some("ADMIN".to_string());
        }
        self.folder_role(folder_id, connection_id)
            .map(|r| r.to_string())
    }

    pub fn queue_role(&self, queue_id: &str) -> Option<ConnectionRole> {
        if self.is_admin {
            return Some(ConnectionRole::EDITOR);
        }
        let access = self.access?;
        let explicit_queue = self.queue_roles.get(queue_id).copied();
        let containing = self
            .queue_folders
            .get(queue_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let containing_roles: Vec<ConnectionRole> = containing
            .iter()
            .filter_map(|folder_id| self.folder_roles.get(folder_id).copied())
            .collect();
        resolve_queue_role(
            access,
            explicit_queue,
            &containing_roles,
            !containing.is_empty(),
        )
    }

    pub fn queue_role_label(&self, queue_id: &str) -> Option<String> {
        if self.is_admin {
            return Some("ADMIN".to_string());
        }
        self.queue_role(queue_id).map(|r| r.to_string())
    }

    pub fn can_manage_folders(&self) -> bool {
        self.is_admin
            || matches!(
                self.access,
                Some(access)
                    if access.role == ConnectionRole::EDITOR
                        && access.folder_scope == AccessScope::ALL
            )
    }
}

use crate::{
    error::BullastratorError, services::workspace::WorkspaceService,
    utils::crypto::encrypt_password,
};

pub struct SyncLockGuard {
    syncing_connections: Arc<Mutex<HashSet<String>>>,
    connection_id: String,
}

impl Drop for SyncLockGuard {
    fn drop(&mut self) {
        if let Ok(mut syncing) = self.syncing_connections.lock() {
            syncing.remove(&self.connection_id);
        }
    }
}

#[derive(Clone)]
pub struct ConnectionService {
    repository: ConnectionRepository,
    workspaces: WorkspaceService,
    syncing_connections: Arc<Mutex<HashSet<String>>>,
}

impl ConnectionService {
    pub fn new(repository: ConnectionRepository, workspaces: WorkspaceService) -> Self {
        Self {
            repository,
            workspaces,
            syncing_connections: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    fn is_connection_syncing(&self, connection_id: &str) -> bool {
        self.syncing_connections
            .lock()
            .map(|syncing| syncing.contains(connection_id))
            .unwrap_or(false)
    }

    fn syncing_snapshot(&self) -> HashSet<String> {
        self.syncing_connections
            .lock()
            .map(|syncing| syncing.clone())
            .unwrap_or_default()
    }

    pub fn acquire_sync_lock(&self, connection_id: &str) -> Result<SyncLockGuard> {
        let acquired = self
            .syncing_connections
            .lock()
            .map_err(|_| anyhow::anyhow!("Sync lock state was poisoned"))?
            .insert(connection_id.to_string());
        if !acquired {
            bail!("Connection is already syncing");
        }
        Ok(SyncLockGuard {
            syncing_connections: Arc::clone(&self.syncing_connections),
            connection_id: connection_id.to_string(),
        })
    }

    async fn active_workspace(&self, user_id: &str) -> Result<String> {
        self.workspaces.active_id(user_id).await
    }

    async fn connection_in_active_workspace(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<(String, Connection)> {
        let workspace_id = self.active_workspace(user_id).await?;
        let mut connection = self
            .repository
            .get_by_id(connection_id)
            .await?
            .context("Connection not found")?;
        if connection.workspace_id != workspace_id {
            return Err(WorkspacePermissionError::Denied(
                "Connection does not belong to the active workspace".into(),
            )
            .into());
        }
        connection.is_syncing = self.is_connection_syncing(&connection.id);
        Ok((workspace_id, connection))
    }

    /// Workspace-admin check that is not tied to an existing connection. Used by the
    /// endpoints that probe an arbitrary Redis host, so that reaching them needs the same
    /// role as creating a connection does.
    pub async fn authorize_workspace_admin(&self, user_id: &str) -> Result<String> {
        let workspace_id = self.active_workspace(user_id).await?;
        self.workspaces
            .check_permission(&workspace_id, user_id, WorkspaceRole::ADMIN)
            .await?;
        Ok(workspace_id)
    }

    pub async fn authorize_admin(&self, connection_id: &str, user_id: &str) -> Result<Connection> {
        let (workspace_id, connection) = self
            .connection_in_active_workspace(connection_id, user_id)
            .await?;
        self.workspaces
            .check_permission(&workspace_id, user_id, WorkspaceRole::ADMIN)
            .await?;
        Ok(connection)
    }

    pub async fn authorize(
        &self,
        connection_id: &str,
        user_id: &str,
        required_role: ConnectionRole,
    ) -> Result<Connection> {
        let (workspace_id, connection) = self
            .connection_in_active_workspace(connection_id, user_id)
            .await?;

        if self.workspaces.is_global_admin(user_id).await? {
            return Ok(connection);
        }

        let workspace_role = self
            .workspaces
            .get_user_role(&workspace_id, user_id)
            .await?
            .ok_or(WorkspacePermissionError::NotMember)?;

        if workspace_role == WorkspaceRole::ADMIN {
            return Ok(connection);
        }

        let connection_role = self
            .repository
            .get_user_role(connection_id, user_id)
            .await?
            .ok_or(WorkspacePermissionError::NoConnectionAccess)?;

        if connection_role.level() < required_role.level() {
            return Err(WorkspacePermissionError::InsufficientRole {
                required: required_role.to_string(),
                actual: connection_role.to_string(),
            }
            .into());
        }

        Ok(connection)
    }

    pub async fn load_effective_access(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<EffectiveConnectionAccess> {
        let (workspace_id, _) = self
            .connection_in_active_workspace(connection_id, user_id)
            .await?;

        if self.workspaces.is_global_admin(user_id).await? {
            return Ok(EffectiveConnectionAccess {
                is_admin: true,
                access: None,
                folder_roles: HashMap::new(),
                queue_roles: HashMap::new(),
                queue_folders: HashMap::new(),
            });
        }

        let workspace_role = self
            .workspaces
            .get_user_role(&workspace_id, user_id)
            .await?
            .ok_or(WorkspacePermissionError::NotMember)?;

        if workspace_role == WorkspaceRole::ADMIN {
            return Ok(EffectiveConnectionAccess {
                is_admin: true,
                access: None,
                folder_roles: HashMap::new(),
                queue_roles: HashMap::new(),
                queue_folders: HashMap::new(),
            });
        }

        let access = self
            .repository
            .get_user_access(connection_id, user_id)
            .await?
            .ok_or(WorkspacePermissionError::NoConnectionAccess)?;

        let folder_roles = self
            .repository
            .get_user_folder_roles(connection_id, user_id)
            .await?;
        let queue_roles = self
            .repository
            .get_user_queue_roles(connection_id, user_id)
            .await?;
        let memberships = self
            .repository
            .get_folder_queue_memberships(connection_id)
            .await?;
        let mut queue_folders: HashMap<String, Vec<String>> = HashMap::new();
        for (folder_id, queue_id) in memberships {
            queue_folders.entry(queue_id).or_default().push(folder_id);
        }

        Ok(EffectiveConnectionAccess {
            is_admin: false,
            access: Some(access),
            folder_roles,
            queue_roles,
            queue_folders,
        })
    }

    pub async fn authorize_folder(
        &self,
        folder_id: &str,
        connection_id: &str,
        user_id: &str,
        required_role: ConnectionRole,
    ) -> Result<String> {
        let effective = self.load_effective_access(connection_id, user_id).await?;
        if effective.is_admin {
            return Ok("ADMIN".to_string());
        }
        let actual = effective
            .folder_role(folder_id, connection_id)
            .ok_or(WorkspacePermissionError::NoFolderAccess)?;
        if actual.level() < required_role.level() {
            return Err(WorkspacePermissionError::InsufficientRole {
                required: required_role.to_string(),
                actual: actual.to_string(),
            }
            .into());
        }
        Ok(actual.to_string())
    }

    pub async fn authorize_folder_management(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<()> {
        let effective = self.load_effective_access(connection_id, user_id).await?;
        if effective.can_manage_folders() {
            return Ok(());
        }
        let actual = effective
            .access
            .map(|a| a.role.to_string())
            .unwrap_or_else(|| "NONE".to_string());
        Err(WorkspacePermissionError::InsufficientRole {
            required: "EDITOR (with ALL folders scope)".to_string(),
            actual,
        }
        .into())
    }

    pub async fn authorize_queue(
        &self,
        connection_id: &str,
        queue_name: &str,
        user_id: &str,
        required_role: ConnectionRole,
    ) -> Result<String> {
        let effective = self.load_effective_access(connection_id, user_id).await?;
        if effective.is_admin {
            return Ok("ADMIN".to_string());
        }
        let access = effective
            .access
            .ok_or(WorkspacePermissionError::NoConnectionAccess)?;
        let queue_id = self
            .repository
            .get_queue_id_by_name(connection_id, queue_name)
            .await?;
        let actual = match queue_id {
            Some(id) => effective
                .queue_role(&id)
                .ok_or(WorkspacePermissionError::NoQueueAccess)?,
            None => {
                if access.queue_scope == AccessScope::ALL {
                    access.role
                } else {
                    return Err(WorkspacePermissionError::NoQueueAccess.into());
                }
            }
        };
        if actual.level() < required_role.level() {
            return Err(WorkspacePermissionError::InsufficientRole {
                required: required_role.to_string(),
                actual: actual.to_string(),
            }
            .into());
        }
        Ok(actual.to_string())
    }

    pub async fn create(&self, user_id: &str, request: CreateConnection) -> Result<Connection> {
        let workspace_id = self.active_workspace(user_id).await?;
        self.workspaces
            .check_permission(&workspace_id, user_id, WorkspaceRole::ADMIN)
            .await?;

        if self
            .repository
            .get_by_name(&workspace_id, &request.name)
            .await?
            .is_some()
        {
            bail!(
                "A connection named '{}' already exists in this workspace",
                request.name
            );
        }

        let mut request = request;
        request.password = encrypt_password(request.password)?;
        self.repository
            .create(&workspace_id, user_id, request)
            .await
    }

    #[tracing::instrument(skip(self), fields(connection_id = %connection_id), err)]
    pub async fn get_credential_insecure(
        &self,
        connection_id: &str,
    ) -> crate::error::Result<InsecureConnectionCredentials> {
        let connection = self
            .repository
            .get_credential_insecure(connection_id)
            .await?;

        let Some(mut connection) = connection else {
            return Err(BullastratorError::NotFound(
                "connection not found".to_string(),
            ));
        };
        let stored_password = connection.password.take();
        let was_encrypted = stored_password
            .as_deref()
            .is_some_and(crate::utils::crypto::is_encrypted);
        let encrypted_password = crate::utils::crypto::ensure_encryption(stored_password)?;
        if !was_encrypted {
            self.repository
                .update_password(connection_id, encrypted_password.clone())
                .await?;
        }
        connection.password = crate::utils::crypto::decrypt_password(encrypted_password)?;

        Ok(connection)
    }

    async fn has_all_connections_access(&self, workspace_id: &str, user_id: &str) -> Result<bool> {
        if self.workspaces.is_global_admin(user_id).await? {
            return Ok(true);
        }
        let role = self
            .workspaces
            .get_user_role(workspace_id, user_id)
            .await?
            .ok_or(WorkspacePermissionError::NotMember)?;
        Ok(role == WorkspaceRole::ADMIN)
    }

    pub async fn list(&self, user_id: &str) -> Result<Vec<Connection>> {
        let workspace_id = self.active_workspace(user_id).await?;
        let mut connections = if self
            .has_all_connections_access(&workspace_id, user_id)
            .await?
        {
            self.repository.get_all(&workspace_id).await?
        } else {
            self.repository
                .get_all_for_user(&workspace_id, user_id)
                .await?
        };
        let syncing = self.syncing_snapshot();
        for connection in &mut connections {
            connection.is_syncing = syncing.contains(&connection.id);
        }
        Ok(connections)
    }

    pub async fn list_queues(&self, user_id: &str) -> Result<Vec<ConnectionWithQueues>> {
        let workspace_id = self.active_workspace(user_id).await?;
        let is_admin = self
            .has_all_connections_access(&workspace_id, user_id)
            .await?;
        let mut connections = if is_admin {
            self.repository.get_all_queues(&workspace_id).await?
        } else {
            self.repository
                .get_all_queues_for_user(&workspace_id, user_id)
                .await?
        };
        let syncing = self.syncing_snapshot();
        for connection in &mut connections {
            connection.is_syncing = syncing.contains(&connection.id);
            if is_admin {
                for queue in &mut connection.queues {
                    queue.role = Some("ADMIN".to_string());
                }
            } else {
                let effective = self.load_effective_access(&connection.id, user_id).await?;
                connection.queues.retain_mut(|queue| {
                    if let Some(role) = effective.queue_role(&queue.id) {
                        queue.role = Some(role.to_string());
                        true
                    } else {
                        false
                    }
                });
            }
        }
        Ok(connections)
    }

    pub async fn get(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<Option<ConnectionDetails>> {
        match self
            .authorize(connection_id, user_id, ConnectionRole::VIEWER)
            .await
        {
            Ok(_) => {
                let mut details = self.repository.get_details_by_id(connection_id).await?;
                if let Some(details) = &mut details {
                    details.is_syncing = self.is_connection_syncing(&details.id);
                }
                Ok(details)
            }
            Err(error) if error.to_string() == "Connection not found" => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub async fn update(
        &self,
        connection_id: &str,
        user_id: &str,
        request: UpdateConnection,
    ) -> Result<Connection> {
        self.authorize_admin(connection_id, user_id).await?;

        let current = self
            .repository
            .get_details_by_id(connection_id)
            .await?
            .context("Connection not found")?;
        let retargets_credential = request
            .host
            .as_deref()
            .is_some_and(|host| host != current.host)
            || request.port.is_some_and(|port| port != current.port)
            || request
                .is_tls_enabled
                .is_some_and(|enabled| enabled != current.is_tls_enabled);
        let supplies_password = request
            .password
            .as_deref()
            .is_some_and(|password| !password.is_empty());
        if retargets_credential
            && !supplies_password
            && self.repository.has_password(connection_id).await?
        {
            bail!(
                "Re-enter the Redis password to change the host, port, or TLS setting of this connection"
            );
        }

        let mut request = request;
        if request.password.is_some() {
            request.password = encrypt_password(request.password)?;
        }
        let mut updated = self.repository.update(connection_id, request).await?;
        updated.is_syncing = self.is_connection_syncing(&updated.id);
        Ok(updated)
    }

    pub async fn delete(&self, connection_id: &str, user_id: &str) -> Result<u64> {
        self.authorize_admin(connection_id, user_id).await?;
        let deleted = self.repository.delete(connection_id).await?;
        if let Ok(mut syncing) = self.syncing_connections.lock() {
            syncing.remove(connection_id);
        }
        Ok(deleted)
    }
}

#[tracing::instrument(skip(pool), err)]
pub async fn start_health_check_service(pool: &deadpool_redis::Pool) -> Result<bool> {
    tracing::debug!("checking Redis health");
    let mut connection = match timeout(Duration::from_secs(1), pool.get()).await {
        Ok(Ok(connection)) => connection,
        _ => {
            tracing::warn!("Redis health check could not acquire a connection");
            return Ok(false);
        }
    };
    Ok(matches!(
        timeout(
            Duration::from_secs(1),
            redis::cmd("PING").query_async::<String>(&mut *connection)
        )
        .await,
        Ok(Ok(_))
    ))
}

#[tracing::instrument(skip(data), err)]
pub async fn test_redis_connection_service(data: &CreateConnection) -> crate::error::Result<bool> {
    tracing::debug!("testing Redis connection");

    let url = create_redis_url(
        &data.host,
        data.port,
        data.username.as_deref(),
        data.password.as_deref(),
        data.db.unwrap_or(0),
        data.is_tls_enabled,
    )?;

    let client = redis::Client::open(url).map_err(BullastratorError::Redis)?;

    let mut connection = timeout(
        Duration::from_secs(5),
        client.get_multiplexed_async_connection(),
    )
    .await
    .map_err(|_| BullastratorError::Validation("Redis connection timed out".into()))??;

    let response: String = timeout(
        Duration::from_secs(5),
        redis::cmd("PING").query_async(&mut connection),
    )
    .await
    .map_err(|_| BullastratorError::Validation("Redis PING timed out".into()))??;

    Ok(response == "PONG")
}

/// The lowest Redis version BullMQ, and therefore this app, works against.
pub const MINIMUM_REDIS_VERSION: &str = "6.2.0";

/// True when `version` is new enough to be usable.
pub fn is_supported_redis_version(version: &str) -> Result<bool> {
    Ok(Version::parse(version)? >= Version::parse(MINIMUM_REDIS_VERSION)?)
}

/// Connects to a Redis server and reports the version it advertises.
///
/// Every error here describes the caller-supplied endpoint — refused connection, timeout,
/// wrong password — so callers that accept an arbitrary host must not pass these messages
/// back to the client.
#[tracing::instrument(skip(data), fields(host = %data.host, port = data.port), err)]
pub async fn probe_redis_version(data: &CreateConnection) -> Result<String> {
    tracing::debug!("probing Redis server version");
    let url = create_redis_url(
        &data.host,
        data.port,
        data.username.as_deref(),
        data.password.as_deref(),
        data.db.unwrap_or(0),
        data.is_tls_enabled,
    )?;
    let client = redis::Client::open(url).context("Failed to create Redis client")?;
    let info: String = timeout(Duration::from_secs(5), async {
        let mut connection = client.get_multiplexed_async_connection().await?;
        redis::cmd("INFO")
            .arg("server")
            .query_async(&mut connection)
            .await
    })
    .await
    .map_err(|_| anyhow::anyhow!("Connection timed out after 5 seconds"))??;
    let version = info
        .lines()
        .find_map(|line| line.strip_prefix("redis_version:"))
        .context("Could not find redis_version in INFO output")?
        .trim();
    Ok(version.to_string())
}

#[tracing::instrument(skip(data), fields(host = %data.host, port = data.port), err)]
pub async fn check_redis_version(data: &CreateConnection) -> Result<()> {
    let version = probe_redis_version(data).await?;
    if !is_supported_redis_version(&version)? {
        bail!("Redis version {version} is unsupported. Please use Redis 6.2 or higher.");
    }
    Ok(())
}

pub fn create_redis_url(
    host: &str,
    port: i32,
    username: Option<&str>,
    password: Option<&str>,
    db: i32,
    tls: bool,
) -> Result<String> {
    let scheme = if tls { "rediss" } else { "redis" };
    let mut url = url::Url::parse(&format!("{scheme}://{host}:{port}/{db}"))?;
    if let Some(username) = username {
        url.set_username(username)
            .map_err(|_| anyhow::anyhow!("Invalid Redis username"))?;
    }
    if let Some(password) = password {
        url.set_password(Some(password))
            .map_err(|_| anyhow::anyhow!("Invalid Redis password"))?;
    }
    Ok(url.to_string())
}
