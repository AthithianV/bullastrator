use anyhow::{Context, Result, bail};
use semver::Version;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::timeout;

use bullastrator_storage::{
    models::{
        Connection, ConnectionDetails, ConnectionRole, ConnectionWithQueues, CreateConnection,
        UpdateConnection, WorkspacePermissionError, WorkspaceRole,
        connection::InsecureConnectionCredentials,
    },
    repositories::ConnectionRepository,
};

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
            bail!("Connection does not belong to the active workspace");
        }
        connection.is_syncing = self.is_connection_syncing(&connection.id);
        Ok((workspace_id, connection))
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

        if connection.is_none() {
            return Err(BullastratorError::NotFound(
                "connection not found".to_string(),
            ));
        }
        let mut connection = connection.unwrap();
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
        let mut connections = if self
            .has_all_connections_access(&workspace_id, user_id)
            .await?
        {
            self.repository.get_all_queues(&workspace_id).await?
        } else {
            self.repository
                .get_all_queues_for_user(&workspace_id, user_id)
                .await?
        };
        let syncing = self.syncing_snapshot();
        for connection in &mut connections {
            connection.is_syncing = syncing.contains(&connection.id);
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

    let client = redis::Client::open(url).map_err(|e| BullastratorError::Redis(e))?;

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

#[tracing::instrument(skip(data), fields(host = %data.host, port = data.port), err)]
pub async fn check_redis_version(data: &CreateConnection) -> Result<()> {
    tracing::debug!("checking Redis server version");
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
    if Version::parse(version)? < Version::parse("6.2.0")? {
        bail!(
            "Redis version {} is unsupported. Please use Redis 6.2 or higher.",
            version
        );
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
