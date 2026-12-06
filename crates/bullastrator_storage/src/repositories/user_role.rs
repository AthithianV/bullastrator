use anyhow::{Context, Result, bail};
use sqlx::SqlitePool;

use crate::models::{CreateUserRole, Paginated, RoleEntityOption, UpdateUserRole, UserRole};

#[derive(Clone)]
pub struct UserRoleRepository {
    pool: SqlitePool,
}

impl UserRoleRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    fn validate_type(entity_type: &str) -> Result<()> {
        if matches!(entity_type, "WORKSPACE" | "CONNECTION") {
            Ok(())
        } else {
            bail!("Unsupported role entity type: {entity_type}")
        }
    }

    fn normalize_role(entity_type: &str, role: &str) -> Result<String> {
        let normalized = role.trim().to_ascii_uppercase();
        match (entity_type, normalized.as_str()) {
            ("WORKSPACE", "VIEWER" | "EDITOR" | "ADMIN") => Ok(normalized),
            ("CONNECTION", "VIEWER" | "EDITOR") => Ok(normalized),
            ("CONNECTION", "ADMIN") => {
                bail!(
                    "Connection-level ADMIN role is not supported; assign ADMIN at the workspace level"
                )
            }
            _ => bail!("Unsupported {entity_type} role: {role}"),
        }
    }

    fn parse_id(id: &str) -> Result<(&str, &str, &str)> {
        let mut parts = id.splitn(3, ':');
        let entity_type = parts.next().unwrap_or_default();
        let user_id = parts.next().unwrap_or_default();
        let entity_id = parts.next().unwrap_or_default();
        Self::validate_type(entity_type)?;
        if user_id.is_empty() || entity_id.is_empty() {
            bail!("Invalid role id")
        }
        Ok((entity_type, user_id, entity_id))
    }

    pub async fn list(
        &self,
        user_id: Option<&str>,
        entity_type: Option<&str>,
        search: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<Paginated<UserRole>> {
        let limit = limit.clamp(1, 100);
        let fetch_limit = limit + 1;
        let entity_type = entity_type.unwrap_or("ALL");
        let query = match entity_type {
            "WORKSPACE" => {
                r#"
                SELECT
                    'WORKSPACE:' || wm.user_id || ':' || wm.workspace_id AS id,
                    wm.user_id,
                    'WORKSPACE' AS entity_type,
                    wm.workspace_id AS entity_id,
                    w.name AS entity_name,
                    wm.role,
                    wm.created_at,
                    NULL AS updated_at,
                    wm.workspace_id,
                    w.name AS workspace_name
                FROM workspace_members wm
                JOIN workspaces w ON w.id = wm.workspace_id
                WHERE wm.user_id = ?
                  AND (? IS NULL OR lower(w.name) LIKE '%' || lower(?) || '%')
                ORDER BY entity_name
                LIMIT ? OFFSET ?
                "#
            }
            "CONNECTION" => {
                r#"
                SELECT
                    'CONNECTION:' || r.user_id || ':' || r.connection_id AS id,
                    r.user_id,
                    'CONNECTION' AS entity_type,
                    r.connection_id AS entity_id,
                    c.name AS entity_name,
                    r.role,
                    NULL AS created_at,
                    NULL AS updated_at,
                    c.workspace_id,
                    w.name AS workspace_name
                FROM user_connection_roles r
                JOIN connections c ON c.id = r.connection_id
                JOIN workspaces w ON w.id = c.workspace_id
                WHERE r.user_id = ?
                  AND (? IS NULL OR lower(c.name) LIKE '%' || lower(?) || '%')
                ORDER BY entity_name
                LIMIT ? OFFSET ?
                "#
            }
            "ALL" => {
                r#"
                SELECT * FROM (
                    SELECT
                        'WORKSPACE:' || wm.user_id || ':' || wm.workspace_id AS id,
                        wm.user_id,
                        'WORKSPACE' AS entity_type,
                        wm.workspace_id AS entity_id,
                        w.name AS entity_name,
                        wm.role,
                        wm.created_at,
                        NULL AS updated_at,
                        wm.workspace_id,
                        w.name AS workspace_name
                    FROM workspace_members wm
                    JOIN workspaces w ON w.id = wm.workspace_id
                    UNION ALL
                    SELECT
                        'CONNECTION:' || r.user_id || ':' || r.connection_id AS id,
                        r.user_id,
                        'CONNECTION' AS entity_type,
                        r.connection_id AS entity_id,
                        c.name AS entity_name,
                        r.role,
                        NULL AS created_at,
                        NULL AS updated_at,
                        c.workspace_id,
                        w.name AS workspace_name
                    FROM user_connection_roles r
                    JOIN connections c ON c.id = r.connection_id
                    JOIN workspaces w ON w.id = c.workspace_id
                ) roles
                WHERE (? IS NULL OR user_id = ?)
                  AND (? IS NULL OR lower(entity_name) LIKE '%' || lower(?) || '%')
                ORDER BY entity_type, entity_name
                LIMIT ? OFFSET ?
                "#
            }
            _ => bail!("Unsupported role entity type: {entity_type}"),
        };

        let mut request = sqlx::query_as::<_, UserRole>(query);
        if entity_type == "ALL" {
            request = request
                .bind(user_id)
                .bind(user_id)
                .bind(search)
                .bind(search)
                .bind(fetch_limit as i64)
                .bind(offset as i64);
        } else {
            request = request
                .bind(user_id.unwrap_or_default())
                .bind(search)
                .bind(search)
                .bind(fetch_limit as i64)
                .bind(offset as i64);
        }
        let mut items = request.fetch_all(&self.pool).await?;
        let has_more = items.len() > limit;
        if has_more {
            items.pop();
        }
        Ok(Paginated {
            next_offset: has_more.then_some(offset + limit),
            has_more,
            items,
        })
    }

    pub async fn create(&self, data: CreateUserRole) -> Result<UserRole> {
        Self::validate_type(&data.entity_type)?;
        let role = Self::normalize_role(&data.entity_type, &data.role)?;

        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = ?)")
            .bind(&data.user_id)
            .fetch_one(&self.pool)
            .await?;
        if !exists {
            bail!("User was not found");
        }

        match data.entity_type.as_str() {
            "WORKSPACE" => {
                let workspace_exists: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id = ?)")
                        .bind(&data.entity_id)
                        .fetch_one(&self.pool)
                        .await?;
                if !workspace_exists {
                    bail!("Workspace was not found");
                }

                sqlx::query(
                    "INSERT OR REPLACE INTO workspace_members (workspace_id, user_id, role) VALUES (?, ?, ?)",
                )
                .bind(&data.entity_id)
                .bind(&data.user_id)
                .bind(&role)
                .execute(&self.pool)
                .await?;
            }
            "CONNECTION" => {
                let workspace_id: Option<String> =
                    sqlx::query_scalar("SELECT workspace_id FROM connections WHERE id = ?")
                        .bind(&data.entity_id)
                        .fetch_optional(&self.pool)
                        .await?;
                let workspace_id = workspace_id.context("Connection was not found")?;

                let is_workspace_member: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM workspace_members WHERE workspace_id = ? AND user_id = ?)",
                )
                .bind(&workspace_id)
                .bind(&data.user_id)
                .fetch_one(&self.pool)
                .await?;
                if !is_workspace_member {
                    bail!(
                        "User must be a member of the workspace before assigning connection roles"
                    );
                }

                sqlx::query(
                    "INSERT OR REPLACE INTO user_connection_roles (user_id, connection_id, role) VALUES (?, ?, ?)",
                )
                .bind(&data.user_id)
                .bind(&data.entity_id)
                .bind(&role)
                .execute(&self.pool)
                .await?;
            }
            _ => unreachable!(),
        }

        self.get(&format!(
            "{}:{}:{}",
            data.entity_type, data.user_id, data.entity_id
        ))
        .await
    }

    pub async fn get(&self, id: &str) -> Result<UserRole> {
        let (entity_type, user_id, _) = Self::parse_id(id)?;
        self.list(Some(user_id), Some(entity_type), None, 0, 100)
            .await?
            .items
            .into_iter()
            .find(|role| role.id == id)
            .ok_or_else(|| anyhow::anyhow!("Role was not found"))
    }

    pub async fn update(&self, id: &str, data: UpdateUserRole) -> Result<UserRole> {
        let (entity_type, user_id, entity_id) = Self::parse_id(id)?;
        let role = Self::normalize_role(entity_type, &data.role)?;

        self.create(CreateUserRole {
            user_id: user_id.into(),
            entity_type: entity_type.into(),
            entity_id: entity_id.into(),
            role,
        })
        .await
    }

    pub async fn delete(&self, id: &str) -> Result<u64> {
        let (entity_type, user_id, entity_id) = Self::parse_id(id)?;
        let rows_affected = match entity_type {
            "WORKSPACE" => {
                let mut tx = self.pool.begin().await?;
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
                .bind(entity_id)
                .execute(&mut *tx)
                .await?;

                let result = sqlx::query(
                    "DELETE FROM workspace_members WHERE user_id = ? AND workspace_id = ?",
                )
                .bind(user_id)
                .bind(entity_id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                result.rows_affected()
            }
            "CONNECTION" => sqlx::query(
                "DELETE FROM user_connection_roles WHERE user_id = ? AND connection_id = ?",
            )
            .bind(user_id)
            .bind(entity_id)
            .execute(&self.pool)
            .await?
            .rows_affected(),
            _ => unreachable!(),
        };
        Ok(rows_affected)
    }

    pub async fn options(
        &self,
        entity_type: &str,
        user_id: &str,
        search: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<Paginated<RoleEntityOption>> {
        let limit = limit.clamp(1, 100);
        let fetch_limit = limit + 1;
        Self::validate_type(entity_type)?;
        let query = match entity_type {
            "WORKSPACE" => {
                r#"
                SELECT
                    id,
                    name,
                    NULL AS workspace_id,
                    NULL AS workspace_name
                FROM workspaces
                WHERE (? IS NULL OR lower(name) LIKE '%' || lower(?) || '%')
                ORDER BY name COLLATE NOCASE
                LIMIT ? OFFSET ?
                "#
            }
            "CONNECTION" => {
                r#"
                SELECT
                    c.id,
                    c.name,
                    c.workspace_id,
                    w.name AS workspace_name
                FROM connections c
                JOIN workspaces w ON w.id = c.workspace_id
                WHERE (? IS NULL OR lower(c.name) LIKE '%' || lower(?) || '%' OR lower(w.name) LIKE '%' || lower(?) || '%')
                  AND EXISTS (
                    SELECT 1
                    FROM workspace_members wm
                    WHERE wm.workspace_id = c.workspace_id
                      AND wm.user_id = ?
                )
                ORDER BY c.name COLLATE NOCASE
                LIMIT ? OFFSET ?
                "#
            }
            _ => unreachable!(),
        };
        let mut request = sqlx::query_as::<_, RoleEntityOption>(query);
        match entity_type {
            "CONNECTION" => {
                request = request.bind(search).bind(search).bind(search).bind(user_id);
            }
            "WORKSPACE" => {
                request = request.bind(search).bind(search);
            }
            _ => unreachable!(),
        }
        let request = request.bind(fetch_limit as i64).bind(offset as i64);
        let mut items = request.fetch_all(&self.pool).await?;
        let has_more = items.len() > limit;
        if has_more {
            items.pop();
        }
        Ok(Paginated {
            next_offset: has_more.then_some(offset + limit),
            has_more,
            items,
        })
    }
}
