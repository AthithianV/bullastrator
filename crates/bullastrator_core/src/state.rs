use std::collections::HashMap;
use std::sync::Arc;

use crate::error::Result;
use crate::services::{
    RedisConnection, audit_log::AuditLogService, folder::FolderService, queue::QueueService,
    tab::TabService, user::UserService, workspace::WorkspaceService,
};
use crate::utils::redis_connection::create_redis_connection;
use bullastrator_storage::models::CreateWorkspace;
use bullastrator_storage::repositories::{
    AuditLogRepository, ConnectionRepository, FolderRepository, QueueRepository, TabRepository,
    UserRepository, UserRoleRepository, WorkspaceRepository,
};
use sqlx::SqlitePool;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub users: UserService,
    pub roles: UserRoleRepository,
    pub connections: crate::services::connection::ConnectionService,
    pub redis_connections: Arc<RwLock<HashMap<String, RedisConnection>>>,
    pub queue_services: Arc<RwLock<HashMap<String, QueueService>>>,
    pub workspaces: WorkspaceService,
    pub tabs: TabService,
    pub folders: FolderService,
    pub audit_logs: AuditLogService,
    pub settings: ServerSettings,
}

#[derive(Clone)]
pub struct ServerSettings {
    pub theme_color: String,
    pub vpn_restricted: bool,
    pub secure_cookies: bool,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            theme_color: "#00CADB".into(),
            vpn_restricted: false,
            secure_cookies: false,
        }
    }
}

impl AppState {
    pub async fn new(pool: SqlitePool) -> Result<Self> {
        Self::new_with_settings(pool, ServerSettings::default()).await
    }

    pub async fn new_with_settings(pool: SqlitePool, settings: ServerSettings) -> Result<Self> {
        tracing::info!("initializing application state");
        let redis_connections = Arc::new(RwLock::new(HashMap::new()));
        let queue_services = Arc::new(RwLock::new(HashMap::new()));
        let workspaces = WorkspaceService::new(WorkspaceRepository::new(pool.clone()));
        let connections = crate::services::connection::ConnectionService::new(
            ConnectionRepository::new(pool.clone()),
            workspaces.clone(),
        );

        tracing::info!("application state initialized");

        let tabs = TabService::new(TabRepository::new(pool.clone()), workspaces.clone());

        let user_repo = UserRepository::new(pool.clone());
        let connection_repo = ConnectionRepository::new(pool.clone());
        let audit_logs = AuditLogService::new(
            AuditLogRepository::new(pool.clone()),
            user_repo.clone(),
            connection_repo.clone(),
            workspaces.clone(),
        );

        Ok(Self {
            users: UserService::new(user_repo),
            roles: UserRoleRepository::new(pool.clone()),
            connections: connections.clone(),
            workspaces: workspaces.clone(),
            tabs: tabs.clone(),
            folders: FolderService::new(FolderRepository::new(pool.clone()), connections, tabs),
            audit_logs,
            db: pool,
            redis_connections,
            queue_services,
            settings,
        })
    }

    pub async fn initialize_default_desktop_user(&self) -> Result<String> {
        let user = self.users.ensure_default_user().await?;

        if self.workspaces.active(&user.id).await.is_err() {
            let workspace = self
                .workspaces
                .create(
                    &user.id,
                    CreateWorkspace {
                        name: "Bullastrator".into(),
                        color: Some("#00CADB".into()),
                        icon: None,
                    },
                )
                .await?;
            self.workspaces.select(&workspace.id, &user.id).await?;
        }

        Ok(user.id)
    }

    pub async fn get_redis_connection(&self, connection_id: &str) -> Result<RedisConnection> {
        if let Some(redis_connection) = self
            .redis_connections
            .read()
            .await
            .get(connection_id)
            .cloned()
        {
            return Ok(redis_connection);
        }

        let connection = self
            .connections
            .get_credential_insecure(connection_id)
            .await?;

        tracing::debug!(connection_id = %connection_id, host = %connection.host, "initializing Redis connection");
        let redis_connection = create_redis_connection(&connection)?;
        let connection_id = connection_id.to_string();

        let mut redis_connections = self.redis_connections.write().await;

        let connection = redis_connections
            .entry(connection_id.to_string())
            .or_insert(redis_connection);

        Ok(connection.clone())
    }

    pub async fn get_queue_service(&self, connection_id: &str) -> Result<QueueService> {
        if let Some(queue_service) = self.queue_services.read().await.get(connection_id).cloned() {
            return Ok(queue_service);
        }

        let queue_service =
            self.get_redis_connection(connection_id)
                .await
                .map(|redis_connection| {
                    QueueService::new(
                        redis_connection.clone(),
                        QueueRepository::new(self.db.clone()),
                        self.connections.clone(),
                    )
                })?;

        let mut queue_services = self.queue_services.write().await;

        let queue_service_clone = queue_services
            .entry(connection_id.to_string())
            .or_insert(queue_service);

        Ok(queue_service_clone.clone())
    }

    /// Remove cached clients after connection credentials or Redis options change.
    /// Existing in-flight requests may finish with their clone, while future
    /// requests will build clients from the updated database row.
    pub async fn invalidate_connection(&self, connection_id: &str) {
        self.queue_services.write().await.remove(connection_id);
        self.redis_connections.write().await.remove(connection_id);
    }
}
