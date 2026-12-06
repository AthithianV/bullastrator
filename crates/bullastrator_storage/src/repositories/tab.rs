use anyhow::{Context, Result, bail};
use sqlx::SqlitePool;

use crate::models::{CreateTab, Tab, UpdateTab};

#[derive(Clone)]
pub struct TabRepository {
    pool: SqlitePool,
}

impl TabRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, workspace_id: &str, user_id: &str, data: CreateTab) -> Result<Tab> {
        if let Some(existing) = self.get_by_id(&data.id, user_id).await? {
            self.set_active_tab(&existing.workspace_id, user_id, Some(existing.id.clone()))
                .await?;

            return self
                .get_by_id(&existing.id, user_id)
                .await?
                .context("Tab not found");
        }

        let rank: i32 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(MAX(rank), -1) + 1
            FROM tabs
            WHERE workspace_id = ?
              AND user_id = ?
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO tabs (
                id,
                workspace_id,
                connection_id,
                user_id,
                title,
                params,
                rank
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&data.id)
        .bind(workspace_id)
        .bind(data.connection_id)
        .bind(user_id)
        .bind(data.title)
        .bind(data.params)
        .bind(rank)
        .execute(&self.pool)
        .await
        .context("Failed to create tab")?;

        self.set_active_tab(workspace_id, user_id, Some(data.id.clone()))
            .await?;

        self.get_by_id(&data.id, user_id)
            .await?
            .context("Created tab was not found")
    }

    pub async fn get_all(&self, workspace_id: &str, user_id: &str) -> Result<Vec<Tab>> {
        let rows = sqlx::query_as::<_, Tab>(
            r#"
                SELECT
                    t.id AS id,
                    t.workspace_id AS workspace_id,
                    t.connection_id AS connection_id,
                    t.user_id AS user_id,
                    t.title AS title,
                    t.params AS params,
                    t.is_active AS is_active,
                    t.is_dirty AS is_dirty,
                    t.is_pinned AS is_pinned,
                    t.is_preview AS is_preview,
                    t.rank AS rank,
                    c.color AS connection_color,
                    c.label AS connection_label
                FROM
                    tabs t
                LEFT JOIN connections c ON c.id = t.connection_id
                WHERE t.workspace_id = ?
                  AND t.user_id = ?
                ORDER BY t.rank
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_by_id(&self, id: &str, user_id: &str) -> Result<Option<Tab>> {
        let row = sqlx::query_as::<_, Tab>(
            r#"
                SELECT
                    t.id AS id,
                    t.workspace_id AS workspace_id,
                    t.connection_id AS connection_id,
                    t.user_id AS user_id,
                    t.title AS title,
                    t.params AS params,
                    t.is_active AS is_active,
                    t.is_dirty AS is_dirty,
                    t.is_pinned AS is_pinned,
                    t.is_preview AS is_preview,
                    t.rank AS rank,
                    c.color AS connection_color,
                    c.label AS connection_label
                FROM
                    tabs t
                LEFT JOIN
                    connections c
                ON
                    c.id = t.connection_id
                WHERE
                    t.id = ?
                    AND t.user_id = ?
            "#,
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub async fn update(&self, id: &str, user_id: &str, data: UpdateTab) -> Result<Tab> {
        let result = sqlx::query(
            r#"
            UPDATE tabs
            SET
                title = COALESCE(?, title),
                params = COALESCE(?, params),
                rank = COALESCE(?, rank),
                is_active = COALESCE(?, is_active),
                is_dirty = COALESCE(?, is_dirty),
                is_pinned = COALESCE(?, is_pinned),
                is_preview = COALESCE(?, is_preview),
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
              AND user_id = ?
            "#,
        )
        .bind(data.title)
        .bind(data.params)
        .bind(data.rank)
        .bind(data.is_active)
        .bind(data.is_dirty)
        .bind(data.is_pinned)
        .bind(data.is_preview)
        .bind(id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            bail!("Tab with ID {id} not found");
        }

        let tab = self
            .get_by_id(id, user_id)
            .await?
            .context("Updated tab was not found")?;

        self.set_active_tab(&tab.workspace_id, user_id, Some(id.to_string()))
            .await?;

        self.get_by_id(id, user_id)
            .await?
            .context("Updated tab was not found")
    }

    pub async fn update_title_for_id(&self, id: &str, title: &str) -> Result<u64> {
        let result = sqlx::query(
            r#"
            UPDATE tabs
            SET
                title = ?,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(title)
        .bind(id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }

    pub async fn delete(&self, id: &str, user_id: &str) -> Result<u64> {
        let result = sqlx::query(
            r#"
            DELETE FROM tabs
            WHERE id = ?
              AND user_id = ?
            "#,
        )
        .bind(id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            bail!("Tab with ID {id} not found");
        }

        Ok(result.rows_affected())
    }

    pub async fn update_order(
        &self,
        workspace_id: &str,
        user_id: &str,
        ordered_ids: &[String],
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;

        for (index, id) in ordered_ids.iter().enumerate() {
            sqlx::query(
                r#"
                UPDATE tabs
                SET rank = ?
                WHERE id = ?
                  AND workspace_id = ?
                  AND user_id = ?
                "#,
            )
            .bind(index as i32)
            .bind(id)
            .bind(workspace_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await.context("Failed to commit tab reorder")
    }

    pub async fn set_active_tab(
        &self,
        workspace_id: &str,
        user_id: &str,
        tab_id: Option<String>,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            UPDATE tabs
            SET is_active = 0
            WHERE workspace_id = ?
              AND user_id = ?
              AND is_active != 0
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        if let Some(tab_id) = tab_id {
            let result = sqlx::query(
                r#"
                UPDATE tabs
                SET is_active = 1
                WHERE id = ?
                  AND workspace_id = ?
                  AND user_id = ?
                "#,
            )
            .bind(&tab_id)
            .bind(workspace_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;

            if result.rows_affected() == 0 {
                bail!("Tab with ID {tab_id} not found");
            }
        }

        tx.commit().await.context("Failed to update active tab")
    }

    pub async fn get_active_tab(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            r#"
                SELECT id
                FROM tabs
                WHERE workspace_id = ?
                  AND user_id = ?
                  AND is_active = 1
                LIMIT 1
                "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?)
    }
}
