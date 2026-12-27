use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::models::{
    AccessScope, Connection, ConnectionAccess, ConnectionDetails, ConnectionRole,
    ConnectionWithQueues, CreateConnection, Queue, UpdateConnection, WorkspacePermissionError,
    connection::{ConnectionCredentials, InsecureConnectionCredentials},
};

#[derive(sqlx::FromRow)]
struct ConnectionQueueRow {
    connection_id: String,
    workspace_id: String,
    connection_name: String,
    role: String,
    folder_scope: Option<String>,
    queue_scope: Option<String>,
    color: Option<String>,
    label: Option<String>,
    queue_id: Option<String>,
    queue_connection_id: Option<String>,
    queue_name: Option<String>,
}

fn collect_connection_queues(rows: Vec<ConnectionQueueRow>) -> Vec<ConnectionWithQueues> {
    let mut result: Vec<ConnectionWithQueues> = Vec::new();
    for row in rows {
        let connection_index =
            if let Some(index) = result.iter().position(|item| item.id == row.connection_id) {
                index
            } else {
                result.push(ConnectionWithQueues {
                    id: row.connection_id.clone(),
                    workspace_id: row.workspace_id,
                    name: row.connection_name,
                    is_syncing: false,
                    role: row.role,
                    folder_scope: row.folder_scope,
                    queue_scope: row.queue_scope,
                    color: row.color,
                    label: row.label,
                    queues: Vec::new(),
                });
                result.len() - 1
            };

        if let (Some(id), Some(connection_id), Some(queue_name)) =
            (row.queue_id, row.queue_connection_id, row.queue_name)
        {
            result[connection_index].queues.push(Queue {
                id,
                connection_id,
                queue_name,
                role: None,
            });
        }
    }
    result
}

#[derive(Clone)]
pub struct ConnectionRepository {
    pool: SqlitePool,
}

impl ConnectionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn get_user_role(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<Option<ConnectionRole>, WorkspacePermissionError> {
        Ok(self
            .get_user_access(connection_id, user_id)
            .await?
            .map(|access| access.role))
    }

    pub async fn get_user_access(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<Option<ConnectionAccess>, WorkspacePermissionError> {
        let row: Option<(String, String, String)> = sqlx::query_as(
            r#"
            SELECT role, folder_scope, queue_scope
            FROM user_connection_roles
            WHERE connection_id = ?
              AND user_id = ?
            "#,
        )
        .bind(connection_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| WorkspacePermissionError::InvalidRole(e.to_string()))?;

        row.map(|(role, folder_scope, queue_scope)| {
            Ok(ConnectionAccess {
                role: ConnectionRole::from_string(&role)?,
                folder_scope: AccessScope::from_string(&folder_scope)?,
                queue_scope: AccessScope::from_string(&queue_scope)?,
            })
        })
        .transpose()
    }

    pub async fn get_user_folder_roles(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<HashMap<String, ConnectionRole>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            r#"
            SELECT ufr.folder_id, ufr.role
            FROM user_folder_roles ufr
            JOIN folders f ON f.id = ufr.folder_id
            WHERE f.connection_id = ?
              AND f.id <> f.connection_id
              AND ufr.user_id = ?
            "#,
        )
        .bind(connection_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        let mut map = HashMap::with_capacity(rows.len());
        for (folder_id, role) in rows {
            map.insert(folder_id, ConnectionRole::from_string(&role)?);
        }
        Ok(map)
    }

    pub async fn get_user_queue_roles(
        &self,
        connection_id: &str,
        user_id: &str,
    ) -> Result<HashMap<String, ConnectionRole>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            r#"
            SELECT uqr.queue_id, uqr.role
            FROM user_queue_roles uqr
            JOIN queues q ON q.id = uqr.queue_id
            WHERE q.connection_id = ?
              AND uqr.user_id = ?
            "#,
        )
        .bind(connection_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        let mut map = HashMap::with_capacity(rows.len());
        for (queue_id, role) in rows {
            map.insert(queue_id, ConnectionRole::from_string(&role)?);
        }
        Ok(map)
    }

    pub async fn get_folder_queue_memberships(
        &self,
        connection_id: &str,
    ) -> Result<Vec<(String, String)>> {
        Ok(sqlx::query_as(
            r#"
            SELECT fq.folder_id, fq.queue_id
            FROM folder_queues fq
            JOIN folders f ON f.id = fq.folder_id
            WHERE f.connection_id = ?
              AND f.id <> f.connection_id
            "#,
        )
        .bind(connection_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_queue_id_by_name(
        &self,
        connection_id: &str,
        queue_name: &str,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM queues WHERE connection_id = ? AND queue_name = ? LIMIT 1",
        )
        .bind(connection_id)
        .bind(queue_name)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn create(
        &self,
        workspace_id: &str,
        user_id: &str,
        data: CreateConnection,
    ) -> Result<Connection> {
        let id = Uuid::new_v4().to_string();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            r#"
                INSERT INTO
                    connections
                (
                    id,
                    workspace_id,
                    name,
                    host,
                    port,
                    password,
                    username,
                    db,
                    bullmq_prefix,
                    is_tls_enabled,
                    color, label
                )
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .bind(&data.name)
        .bind(&data.host)
        .bind(data.port)
        .bind(data.password)
        .bind(data.username)
        .bind(data.db.unwrap_or(0))
        .bind(data.bullmq_prefix.unwrap_or_else(|| "bull".into()))
        .bind(data.is_tls_enabled)
        .bind(data.color)
        .bind(data.label)
        .execute(&mut *tx)
        .await
        .context("Failed to create connection")?;

        // Every connection gets a built-in folder representing all queues.
        // It intentionally has no folder_queues rows; its ID matches the
        // connection so the folder service can resolve it dynamically.
        sqlx::query("INSERT INTO folders (id, connection_id, user_id, title) VALUES (?, ?, ?, ?)")
            .bind(&id)
            .bind(&id)
            .bind(user_id)
            .bind("All Queues")
            .execute(&mut *tx)
            .await
            .context("Failed to create default all-queues folder")?;

        tx.commit().await.context("Failed to commit connection")?;
        self.get_by_id(&id)
            .await?
            .context("Created connection was not found")
    }

    pub async fn get_all(&self, workspace_id: &str) -> Result<Vec<Connection>> {
        Ok(sqlx::query_as::<_, Connection>(
            r#"
            SELECT
                id,
                workspace_id,
                name,
                last_synced_at,
                color,
                label
            FROM
                connections
            WHERE
                workspace_id = ?
            ORDER BY
                name"#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_all_for_user(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Vec<Connection>> {
        Ok(sqlx::query_as::<_, Connection>(
            r#"
            SELECT
                c.id,
                c.workspace_id,
                c.name,
                c.last_synced_at,
                c.color,
                c.label
            FROM connections c
            INNER JOIN user_connection_roles ucr
                ON ucr.connection_id = c.id
               AND ucr.user_id = ?
            WHERE c.workspace_id = ?
            ORDER BY c.name
            "#,
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_by_name(&self, workspace_id: &str, name: &str) -> Result<Option<Connection>> {
        Ok(sqlx::query_as::<_, Connection>(
            r#"
            SELECT
                id,
                workspace_id,
                name,
                last_synced_at,
                color,
                label
            FROM connections
            WHERE workspace_id = ? AND name = ?
            LIMIT 1
            "#,
        )
        .bind(workspace_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn get_all_queues(&self, workspace_id: &str) -> Result<Vec<ConnectionWithQueues>> {
        let rows = sqlx::query_as::<_, ConnectionQueueRow>(
            r#"
                SELECT
                    c.id AS connection_id,
                    c.workspace_id,
                    c.name AS connection_name,
                    'ADMIN' AS role,
                    'ALL' AS folder_scope,
                    'ALL' AS queue_scope,
                    c.color,
                    c.label,
                    q.id AS queue_id,
                    q.connection_id AS queue_connection_id,
                    q.queue_name
                FROM connections c
                LEFT JOIN queues q ON q.connection_id = c.id
                WHERE c.workspace_id = ?
                ORDER BY c.name, q.queue_name
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(collect_connection_queues(rows))
    }

    pub async fn get_all_queues_for_user(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Vec<ConnectionWithQueues>> {
        let rows = sqlx::query_as::<_, ConnectionQueueRow>(
            r#"
                SELECT
                    c.id AS connection_id,
                    c.workspace_id,
                    c.name AS connection_name,
                    ucr.role AS role,
                    ucr.folder_scope AS folder_scope,
                    ucr.queue_scope AS queue_scope,
                    c.color,
                    c.label,
                    q.id AS queue_id,
                    q.connection_id AS queue_connection_id,
                    q.queue_name
                FROM connections c
                INNER JOIN user_connection_roles ucr
                    ON ucr.connection_id = c.id
                   AND ucr.user_id = ?
                LEFT JOIN queues q ON q.connection_id = c.id
                WHERE c.workspace_id = ?
                ORDER BY c.name, q.queue_name
            "#,
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(collect_connection_queues(rows))
    }

    pub async fn get_by_id(&self, id: &str) -> Result<Option<Connection>> {
        Ok(sqlx::query_as::<_, Connection>(
            r#"
                    SELECT
                        id,
                        workspace_id,
                        name,
                        last_synced_at,
                        color,
                        label
                    FROM
                        connections
                    WHERE
                        id = ?
                    "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn get_details_by_id(&self, id: &str) -> Result<Option<ConnectionDetails>> {
        Ok(sqlx::query_as::<_, ConnectionDetails>(
            r#"
                    SELECT
                        id,
                        workspace_id,
                        name,
                        host,
                        port,
                        username,
                        db,
                        is_tls_enabled,
                        bullmq_prefix,
                        color,
                        label
                    FROM connections
                    WHERE id = ?
                    "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn get_credential_secure(&self, id: &str) -> Result<Option<ConnectionCredentials>> {
        Ok(sqlx::query_as::<_, ConnectionCredentials>(
            r#"
                    SELECT
                        id,
                        host,
                        port,
                        username,
                        db,
                        bullmq_prefix,
                        is_tls_enabled
                    FROM
                        connections
                    WHERE
                        id = ?
                    "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn get_credential_insecure(
        &self,
        id: &str,
    ) -> Result<Option<InsecureConnectionCredentials>> {
        Ok(sqlx::query_as::<_, InsecureConnectionCredentials>(
            r#"
                    SELECT
                        id,
                        host,
                        port,
                        password,
                        username,
                        db,
                        bullmq_prefix,
                        is_tls_enabled
                    FROM
                        connections
                    WHERE
                        id = ?
                    "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn update_password(&self, id: &str, password: Option<String>) -> Result<()> {
        sqlx::query("UPDATE connections SET password = NULLIF(?, '') WHERE id = ?")
            .bind(password)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// True when the connection has a stored (non-empty) Redis password.
    pub async fn has_password(&self, id: &str) -> Result<bool> {
        let stored: Option<Option<String>> =
            sqlx::query_scalar("SELECT password FROM connections WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        Ok(stored
            .flatten()
            .is_some_and(|password| !password.is_empty()))
    }

    pub async fn update(&self, id: &str, data: UpdateConnection) -> Result<Connection> {
        let should_update_username = data.username.is_some();
        let should_update_password = data.password.is_some();
        // Defence in depth for the service-level guard: if the credential is being
        // pointed at a different endpoint (host, port or TLS) and no new password came
        // with the request, drop the stored password rather than replay it to the new
        // target. In a SQLite UPDATE the right-hand side of SET still sees the old row,
        // so these comparisons are against the pre-update values.
        let host_for_compare = data.host.clone();
        let port_for_compare = data.port;
        let tls_for_compare = data.is_tls_enabled;
        let result = sqlx::query(
            r#"
            UPDATE
                connections
            SET
                name = COALESCE(?, name),
                host = COALESCE(?, host),
                port = COALESCE(?, port),
                username = CASE WHEN ? THEN NULLIF(?, '') ELSE username END,
                password = CASE
                    WHEN ? THEN NULLIF(?, '')
                    WHEN (? IS NOT NULL AND ? <> host)
                      OR (? IS NOT NULL AND ? <> port)
                      OR (? IS NOT NULL AND ? <> is_tls_enabled)
                    THEN NULL
                    ELSE password
                END,
                db = COALESCE(?, db),
                bullmq_prefix = COALESCE(?, bullmq_prefix),
                is_tls_enabled = COALESCE(?, is_tls_enabled),
                color = COALESCE(?, color),
                label = COALESCE(?, label)
            WHERE id = ?
            "#,
        )
        .bind(data.name)
        .bind(data.host)
        .bind(data.port)
        .bind(should_update_username)
        .bind(data.username)
        .bind(should_update_password)
        .bind(data.password)
        .bind(host_for_compare.clone())
        .bind(host_for_compare)
        .bind(port_for_compare)
        .bind(port_for_compare)
        .bind(tls_for_compare)
        .bind(tls_for_compare)
        .bind(data.db)
        .bind(data.bullmq_prefix)
        .bind(data.is_tls_enabled)
        .bind(data.color)
        .bind(data.label)
        .bind(id)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            bail!("Connection with ID {id} not found")
        }
        self.get_by_id(id)
            .await?
            .context("Updated connection was not found")
    }

    pub async fn delete(&self, id: &str) -> Result<u64> {
        let result = sqlx::query("DELETE FROM connections WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            bail!("Connection with ID {id} not found")
        }
        Ok(result.rows_affected())
    }
}
