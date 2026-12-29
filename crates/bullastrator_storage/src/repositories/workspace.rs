use anyhow::{Context, Result, bail};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::models::{
    CreateWorkspace, CreateWorkspaceMember, UpdateWorkspace, UpdateWorkspaceMember, Workspace,
    WorkspaceMember, workspace::WorkspacePermissionError, workspace_members::WorkspaceRole,
};

#[derive(Clone)]
pub struct WorkspaceRepository {
    pool: SqlitePool,
}

impl WorkspaceRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn is_global_admin(&self, user_id: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id = ? AND role = 'GLOBAL_ADMIN')",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn get_user_role(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Option<WorkspaceRole>, WorkspacePermissionError> {
        let actual_role: Option<String> = sqlx::query_scalar(
            r#"
                SELECT wm.role
                FROM workspace_members wm
                WHERE wm.workspace_id = ?
                  AND wm.user_id = ?
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| WorkspacePermissionError::InvalidRole(e.to_string()))?;

        actual_role
            .map(|role| WorkspaceRole::from_string(&role))
            .transpose()
    }

    pub async fn check_permission(
        &self,
        workspace_id: &str,
        user_id: &str,
        required_role: &WorkspaceRole,
    ) -> Result<(), WorkspacePermissionError> {
        if self
            .is_global_admin(user_id)
            .await
            .map_err(|e| WorkspacePermissionError::InvalidRole(e.to_string()))?
        {
            return Ok(());
        }

        let Some(actual_role) = self.get_user_role(workspace_id, user_id).await? else {
            return Err(WorkspacePermissionError::NotMember);
        };

        if actual_role.level() < required_role.level() {
            return Err(WorkspacePermissionError::InsufficientRole {
                required: required_role.to_string(),
                actual: actual_role.to_string(),
            });
        }

        Ok(())
    }

    pub async fn check_if_workspace_already_exists(&self, name: &str) -> Result<()> {
        let exists: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM workspaces
                WHERE LOWER(name) = LOWER(?)
            )
            "#,
        )
        .bind(name)
        .fetch_one(&self.pool)
        .await?;

        if exists {
            anyhow::bail!("A workspace with this name already exists");
        }
        Ok(())
    }

    pub async fn create(&self, user_id: &str, data: CreateWorkspace) -> Result<Workspace> {
        self.check_if_workspace_already_exists(&data.name).await?;

        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
                INSERT INTO
                    workspaces (
                        id,
                        user_id,
                        name,
                        color,
                        icon
                    ) VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(data.name)
        .bind(data.color)
        .bind(data.icon)
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
                INSERT INTO
                    workspace_members (
                        workspace_id,
                        user_id,
                        role
                    ) VALUES (?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(WorkspaceRole::ADMIN.to_string())
        .execute(&self.pool)
        .await?;

        self.get_by_id(&id, user_id)
            .await?
            .context("Created workspace was not found")
    }

    pub async fn get_by_user_id(&self, user_id: &str) -> Result<Vec<Workspace>> {
        if self.is_global_admin(user_id).await? {
            return Ok(sqlx::query_as::<_, Workspace>(
                r#"
                    SELECT
                        w.id,
                        w.user_id as owner_id,
                        w.name,
                        w.color,
                        w.active_tab_id,
                        w.icon,
                        w.last_accessed_at,
                        COALESCE(wm.role, 'ADMIN') as role
                    FROM workspaces w
                    LEFT JOIN workspace_members wm
                        ON wm.workspace_id = w.id
                       AND wm.user_id = ?
                    ORDER BY w.last_accessed_at
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?);
        }

        Ok(sqlx::query_as::<_, Workspace>(
            r#"
                SELECT
                    w.id,
                    w.user_id as owner_id,
                    w.name,
                    w.color,
                    w.active_tab_id,
                    w.icon,
                    w.last_accessed_at,
                    wm.role
                FROM
                    workspaces w
                INNER JOIN
                    workspace_members wm
                ON
                    wm.workspace_id = w.id
                WHERE
                    wm.user_id = ?
                ORDER BY last_accessed_at
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_active_workspace(&self, user_id: &str) -> Result<Workspace> {
        self.get_active_workspace_optional(user_id)
            .await?
            .context("Active workspace was not found or is inaccessible")
    }

    pub async fn get_active_workspace_optional(&self, user_id: &str) -> Result<Option<Workspace>> {
        // 1. Get the user's currently selected workspace.
        let active_workspace_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT active_workspace_id
            FROM users
            WHERE id = ?
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?
        .flatten();

        let Some(workspace_id) = active_workspace_id else {
            return Ok(None);
        };

        self.get_by_id(&workspace_id, user_id).await
    }

    pub async fn set_active_workspace(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Workspace> {
        sqlx::query(
            r#"
            UPDATE users
            SET active_workspace_id = ?,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            UPDATE workspaces
            SET last_accessed_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(workspace_id)
        .execute(&self.pool)
        .await?;

        self.get_by_id(workspace_id, user_id)
            .await?
            .context("Workspace was not found")
    }

    pub async fn get_by_id(&self, workspace_id: &str, user_id: &str) -> Result<Option<Workspace>> {
        if self.is_global_admin(user_id).await? {
            return Ok(sqlx::query_as::<_, Workspace>(
                r#"
                    SELECT
                        w.id,
                        w.user_id as owner_id,
                        w.name,
                        w.color,
                        w.active_tab_id,
                        w.icon,
                        w.last_accessed_at,
                        COALESCE(wm.role, 'ADMIN') as role
                    FROM workspaces w
                    LEFT JOIN workspace_members wm
                        ON wm.workspace_id = w.id
                       AND wm.user_id = ?
                    WHERE w.id = ?
                    ORDER BY w.last_accessed_at DESC
                    LIMIT 1
                "#,
            )
            .bind(user_id)
            .bind(workspace_id)
            .fetch_optional(&self.pool)
            .await?);
        }

        Ok(sqlx::query_as::<_, Workspace>(
            r#"
                SELECT
                    w.id,
                    w.user_id as owner_id,
                    w.name,
                    w.color,
                    w.active_tab_id,
                    w.icon,
                    w.last_accessed_at,
                    wm.role
                FROM workspaces w
                INNER JOIN workspace_members wm
                    ON wm.workspace_id = w.id
                WHERE w.id = ? AND wm.user_id = ?
                ORDER BY w.last_accessed_at DESC
                LIMIT 1
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn update(
        &self,
        workspace_id: &str,
        user_id: &str,
        data: UpdateWorkspace,
    ) -> Result<Workspace> {
        if let Some(name) = data.name.as_deref() {
            self.check_if_workspace_already_exists(name).await?;
        }

        let result = sqlx::query(
            r#"
                UPDATE
                    workspaces
                SET
                    name = COALESCE(?, name),
                    icon = COALESCE(?, icon),
                    color = COALESCE(?, color)
                WHERE id = ?
            "#,
        )
        .bind(data.name)
        .bind(data.icon)
        .bind(data.color)
        .bind(workspace_id)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            bail!("Workspace ID {workspace_id} not found")
        }

        self.get_by_id(workspace_id, user_id)
            .await?
            .context("Updated workspace was not found")
    }

    pub async fn delete(&self, id: &str) -> Result<u64> {
        let mut tx = self.pool.begin().await?;

        let affected_users: Vec<(String, String)> =
            sqlx::query_as("SELECT id, role FROM users WHERE active_workspace_id = ?")
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;

        let result = sqlx::query("DELETE FROM workspaces WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if result.rows_affected() == 0 {
            bail!("Workspace ID {id} not found")
        }

        for (user_id, role) in affected_users {
            let next_workspace_id: Option<String> = if role == "GLOBAL_ADMIN" {
                sqlx::query_scalar(
                    "SELECT id FROM workspaces ORDER BY last_accessed_at DESC, rowid ASC LIMIT 1",
                )
                .fetch_optional(&mut *tx)
                .await?
            } else {
                sqlx::query_scalar(
                    r#"
                    SELECT w.id
                    FROM workspaces w
                    INNER JOIN workspace_members wm
                        ON wm.workspace_id = w.id
                    WHERE wm.user_id = ?
                    ORDER BY w.last_accessed_at DESC, w.rowid ASC
                    LIMIT 1
                    "#,
                )
                .bind(&user_id)
                .fetch_optional(&mut *tx)
                .await?
            };

            if let Some(next_id) = next_workspace_id {
                sqlx::query(
                    r#"
                    UPDATE users
                    SET active_workspace_id = ?,
                        updated_at = CURRENT_TIMESTAMP
                    WHERE id = ?
                    "#,
                )
                .bind(next_id)
                .bind(&user_id)
                .execute(&mut *tx)
                .await?;
            }
        }

        tx.commit().await?;
        Ok(result.rows_affected())
    }

    pub async fn get_members(&self, workspace_id: &str) -> Result<Vec<WorkspaceMember>> {
        Ok(sqlx::query_as::<_, WorkspaceMember>(
            r#"
                SELECT
                    wm.user_id,
                    wm.workspace_id,
                    wm.role,
                    u.name,
                    u.email
                FROM workspace_members wm
                INNER JOIN users u
                    ON u.id = wm.user_id
                WHERE wm.workspace_id = ?
                ORDER BY wm.created_at
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_member(
        &self,
        user_id: &str,
        workspace_id: &str,
    ) -> Result<Option<WorkspaceMember>> {
        Ok(sqlx::query_as::<_, WorkspaceMember>(
            r#"
                SELECT
                    wm.user_id,
                    wm.workspace_id,
                    wm.role,
                    u.name,
                    u.email
                FROM workspace_members wm
                INNER JOIN users u
                    ON u.id = wm.user_id
                WHERE wm.user_id = ?
                  AND wm.workspace_id = ?
            "#,
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn add_member(&self, data: CreateWorkspaceMember) -> Result<WorkspaceMember> {
        sqlx::query(
            "
            INSERT INTO
                workspace_members
                    (user_id, workspace_id, role)
                VALUES
                    (?, ?, ?)",
        )
        .bind(&data.user_id)
        .bind(&data.workspace_id)
        .bind(data.role.to_string())
        .execute(&self.pool)
        .await?;

        sqlx::query(
            "UPDATE
                users
            SET
                active_workspace_id = ?
            WHERE
                id = ?
            AND
                active_workspace_id is NULL",
        )
        .bind(&data.workspace_id)
        .bind(&data.user_id)
        .execute(&self.pool)
        .await?;

        self.get_member(&data.user_id, &data.workspace_id)
            .await?
            .context("Added workspace member was not found")
    }

    pub async fn update_member(
        &self,
        user_id: &str,
        workspace_id: &str,
        data: UpdateWorkspaceMember,
    ) -> Result<WorkspaceMember> {
        let role = data
            .role
            .as_deref()
            .map(WorkspaceRole::from_string)
            .transpose()?
            .map(|r| r.to_string());
        let result = sqlx::query(
            "UPDATE workspace_members SET role = COALESCE(?, role) WHERE user_id = ? AND workspace_id = ?",
        )
        .bind(role)
        .bind(user_id)
        .bind(workspace_id)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            bail!("Workspace member was not found")
        }
        self.get_member(user_id, workspace_id)
            .await?
            .context("Updated workspace member was not found")
    }

    pub async fn remove_member(&self, user_id: &str, workspace_id: &str) -> Result<u64> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            r#"
            DELETE FROM user_folder_roles
            WHERE user_id = ?
              AND folder_id IN (
                SELECT f.id FROM folders f
                JOIN connections c ON c.id = f.connection_id
                WHERE c.workspace_id = ?
              )
            "#,
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            DELETE FROM user_queue_roles
            WHERE user_id = ?
              AND queue_id IN (
                SELECT q.id FROM queues q
                JOIN connections c ON c.id = q.connection_id
                WHERE c.workspace_id = ?
              )
            "#,
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            DELETE FROM user_connection_roles
            WHERE user_id = ?
              AND connection_id IN (
                SELECT id FROM connections WHERE workspace_id = ?
              )
            "#,
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;

        let result =
            sqlx::query("DELETE FROM workspace_members WHERE user_id = ? AND workspace_id = ?")
                .bind(user_id)
                .bind(workspace_id)
                .execute(&mut *tx)
                .await?;
        tx.commit().await?;
        if result.rows_affected() == 0 {
            bail!("Workspace member was not found")
        }
        Ok(result.rows_affected())
    }
}
