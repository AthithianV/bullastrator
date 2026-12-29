use anyhow::{Context, Result};
use chrono::Utc;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use uuid::Uuid;

use crate::models::{AuditLog, AuditLogPage, AuditLogQuery, CreateAuditLog};

#[derive(Clone)]
pub struct AuditLogRepository {
    pool: SqlitePool,
}

impl AuditLogRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(&self, entry: CreateAuditLog) -> Result<AuditLog> {
        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().timestamp_millis();

        sqlx::query(
            r#"
            INSERT INTO audit_logs (
                id,
                workspace_id,
                user_id,
                user_email,
                connection_id,
                connection_name,
                queue_name,
                action,
                resource_type,
                resource_id,
                summary,
                metadata,
                source,
                created_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(&entry.workspace_id)
        .bind(&entry.user_id)
        .bind(&entry.user_email)
        .bind(&entry.connection_id)
        .bind(&entry.connection_name)
        .bind(&entry.queue_name)
        .bind(&entry.action)
        .bind(&entry.resource_type)
        .bind(&entry.resource_id)
        .bind(&entry.summary)
        .bind(&entry.metadata)
        .bind(&entry.source)
        .bind(created_at)
        .execute(&self.pool)
        .await
        .context("Failed to insert audit log")?;

        Ok(AuditLog {
            id,
            workspace_id: entry.workspace_id,
            user_id: entry.user_id,
            user_email: entry.user_email,
            connection_id: entry.connection_id,
            connection_name: entry.connection_name,
            queue_name: entry.queue_name,
            action: entry.action,
            resource_type: entry.resource_type,
            resource_id: entry.resource_id,
            summary: entry.summary,
            metadata: entry.metadata,
            source: entry.source,
            created_at,
        })
    }

    fn apply_filters<'a>(qb: &mut QueryBuilder<'a, Sqlite>, query: &'a AuditLogQuery) {
        if let Some(workspace_id) = query.workspace_id.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND workspace_id = ").push_bind(workspace_id);
        }
        if let Some(connection_id) = query.connection_id.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND connection_id = ").push_bind(connection_id);
        }
        if let Some(queue_name) = query.queue_name.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND queue_name LIKE ")
                .push_bind(format!("%{queue_name}%"));
        }
        if let Some(user_id) = query.user_id.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND user_id = ").push_bind(user_id);
        }
        if let Some(action) = query.action.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND action = ").push_bind(action);
        }
        if let Some(resource_type) = query.resource_type.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND resource_type = ").push_bind(resource_type);
        }
        if let Some(source) = query.source.as_deref().filter(|v| !v.is_empty()) {
            qb.push(" AND source = ").push_bind(source);
        }
        if let Some(search) = query.search.as_deref().filter(|v| !v.trim().is_empty()) {
            let pattern = format!("%{}%", search.trim());
            qb.push(" AND (summary LIKE ")
                .push_bind(pattern.clone())
                .push(" OR user_email LIKE ")
                .push_bind(pattern.clone())
                .push(" OR COALESCE(queue_name, '') LIKE ")
                .push_bind(pattern.clone())
                .push(" OR COALESCE(connection_name, '') LIKE ")
                .push_bind(pattern.clone())
                .push(" OR action LIKE ")
                .push_bind(pattern)
                .push(")");
        }
    }

    pub async fn list(&self, query: &AuditLogQuery) -> Result<AuditLogPage> {
        let limit = query.limit.unwrap_or(50).clamp(1, 200);
        let offset = query.offset.unwrap_or(0).max(0);

        let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM audit_logs WHERE 1=1");
        Self::apply_filters(&mut count_qb, query);
        let total: i64 = count_qb
            .build_query_scalar()
            .fetch_one(&self.pool)
            .await
            .context("Failed to count audit logs")?;

        let mut items_qb = QueryBuilder::<Sqlite>::new(
            r#"
            SELECT
                id,
                workspace_id,
                user_id,
                user_email,
                connection_id,
                connection_name,
                queue_name,
                action,
                resource_type,
                resource_id,
                summary,
                metadata,
                source,
                created_at
            FROM audit_logs
            WHERE 1=1
            "#,
        );
        Self::apply_filters(&mut items_qb, query);
        items_qb
            .push(" ORDER BY created_at DESC, id DESC LIMIT ")
            .push_bind(limit)
            .push(" OFFSET ")
            .push_bind(offset);

        let items: Vec<AuditLog> = items_qb
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .context("Failed to fetch audit logs")?;

        Ok(AuditLogPage {
            items,
            total,
            limit,
            offset,
        })
    }

    pub async fn clear(&self, workspace_id: Option<&str>) -> Result<u64> {
        let result = match workspace_id {
            Some(ws_id) => {
                sqlx::query("DELETE FROM audit_logs WHERE workspace_id = ?")
                    .bind(ws_id)
                    .execute(&self.pool)
                    .await
            }
            None => {
                sqlx::query("DELETE FROM audit_logs")
                    .execute(&self.pool)
                    .await
            }
        }
        .context("Failed to clear audit logs")?;

        Ok(result.rows_affected())
    }
}
