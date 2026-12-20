use anyhow::Result;
use bullastrator_storage::{
    models::{AuditLogPage, AuditLogQuery, CreateAuditLog, WorkspaceRole},
    repositories::{AuditLogRepository, ConnectionRepository, UserRepository},
};
use serde_json::Value;

use super::workspace::WorkspaceService;

pub struct AuditEvent<'a> {
    pub user_id: &'a str,
    pub user_email: Option<&'a str>,
    pub workspace_id: Option<&'a str>,
    pub connection_id: Option<&'a str>,
    pub connection_name: Option<&'a str>,
    pub queue_name: Option<&'a str>,
    pub action: &'a str,
    pub resource_type: &'a str,
    pub resource_id: Option<&'a str>,
    pub summary: String,
    pub metadata: Option<Value>,
    pub source: &'a str,
}

#[derive(Clone)]
pub struct AuditLogService {
    repository: AuditLogRepository,
    users: UserRepository,
    connections: ConnectionRepository,
    workspaces: WorkspaceService,
}

impl AuditLogService {
    pub fn new(
        repository: AuditLogRepository,
        users: UserRepository,
        connections: ConnectionRepository,
        workspaces: WorkspaceService,
    ) -> Self {
        Self {
            repository,
            users,
            connections,
            workspaces,
        }
    }

    /// Best-effort audit write: logs a warning on failure and never fails the caller's action.
    pub async fn record(&self, event: AuditEvent<'_>) {
        let user_email = match event.user_email {
            Some(email) => email.to_string(),
            None => match self.users.find_by_id(event.user_id).await {
                Ok(Some(user)) => user.email,
                _ => event.user_id.to_string(),
            },
        };

        let mut workspace_id = event.workspace_id.map(str::to_string);
        let mut connection_name = event.connection_name.map(str::to_string);

        if let Some(conn_id) = event.connection_id {
            if connection_name.is_none() || workspace_id.is_none() {
                if let Ok(Some(conn)) = self.connections.get_by_id(conn_id).await {
                    if connection_name.is_none() {
                        connection_name = Some(conn.name);
                    }
                    if workspace_id.is_none() {
                        workspace_id = Some(conn.workspace_id);
                    }
                }
            }
        }

        if workspace_id.is_none() {
            if let Ok(active_ws) = self.workspaces.active(event.user_id).await {
                workspace_id = Some(active_ws.id);
            }
        }

        let metadata = event
            .metadata
            .and_then(|value| serde_json::to_string(&value).ok());

        let entry = CreateAuditLog {
            workspace_id,
            user_id: Some(event.user_id.to_string()),
            user_email,
            connection_id: event.connection_id.map(str::to_string),
            connection_name,
            queue_name: event.queue_name.map(str::to_string),
            action: event.action.to_string(),
            resource_type: event.resource_type.to_string(),
            resource_id: event.resource_id.map(str::to_string),
            summary: event.summary,
            metadata,
            source: event.source.to_string(),
        };

        if let Err(error) = self.repository.insert(entry).await {
            tracing::warn!(?error, action = event.action, "failed to record audit log");
        }
    }

    async fn resolve_admin_workspace_scope(
        &self,
        user_id: &str,
        requested_workspace_id: Option<String>,
    ) -> Result<Option<String>> {
        if self.workspaces.is_global_admin(user_id).await? {
            return Ok(requested_workspace_id.filter(|v| !v.is_empty()));
        }

        let workspace_id = match requested_workspace_id.filter(|v| !v.is_empty()) {
            Some(ws_id) => ws_id,
            None => self.workspaces.active(user_id).await?.id,
        };

        self.workspaces
            .check_permission(&workspace_id, user_id, WorkspaceRole::ADMIN)
            .await?;

        Ok(Some(workspace_id))
    }

    pub async fn list(&self, user_id: &str, mut query: AuditLogQuery) -> Result<AuditLogPage> {
        query.workspace_id = self
            .resolve_admin_workspace_scope(user_id, query.workspace_id)
            .await?;
        self.repository.list(&query).await
    }

    pub async fn clear(&self, user_id: &str, workspace_id: Option<String>) -> Result<u64> {
        let scope = self
            .resolve_admin_workspace_scope(user_id, workspace_id)
            .await?;
        self.repository.clear(scope.as_deref()).await
    }
}
