use anyhow::{Context, Result, bail};
use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::models::{Session, User};

#[derive(Clone)]
pub struct UserRepository {
    pool: SqlitePool,
}

impl UserRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn register(&self, name: &str, email: &str, password_hash: &str) -> Result<User> {
        let now = Utc::now().naive_utc();
        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
            INSERT INTO
                users (
                    id,
                    name,
                    email,
                    role,
                    password_hash,
                    created_at,
                    updated_at
                ) VALUES (
                    ?,?,?,
                    CASE
                        WHEN EXISTS (SELECT 1 FROM users) THEN 'USER'
                        ELSE 'GLOBAL_ADMIN'
                    END,
                    ?,?,?
                )"#,
        )
        .bind(&id)
        .bind(name)
        .bind(email)
        .bind(password_hash)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;
        self.find_by_email(email)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Registered user was not found"))
    }

    pub async fn create_default_user(&self, name: &str, email: &str) -> Result<User> {
        let now = Utc::now().naive_utc();
        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
            INSERT INTO users (id, name, email, role, password_hash, created_at, updated_at)
            VALUES (
                ?, ?, ?,
                CASE
                    WHEN EXISTS (SELECT 1 FROM users) THEN 'USER'
                    ELSE 'GLOBAL_ADMIN'
                END,
                NULL, ?, ?
            )
            "#,
        )
        .bind(&id)
        .bind(name)
        .bind(email)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;

        self.find_by_email(email)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Default user was not found after creation"))
    }

    pub async fn find_by_email(&self, email: &str) -> Result<Option<User>> {
        Ok(sqlx::query_as::<_, User>(
            r#"
                    SELECT
                        id, name, email, role, password_hash, image, created_at, updated_at,
                        (id = (SELECT id FROM users ORDER BY created_at ASC, rowid ASC LIMIT 1)) AS is_first_user
                    FROM
                        users
                    WHERE
                        email = ?
                "#,
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn find_by_id(&self, id: &str) -> Result<Option<User>> {
        Ok(sqlx::query_as::<_, User>(
            r#"
                    SELECT
                        id, name, email, role, password_hash, image, created_at, updated_at,
                        (id = (SELECT id FROM users ORDER BY created_at ASC, rowid ASC LIMIT 1)) AS is_first_user
                    FROM
                        users
                    WHERE
                        id = ?
                "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn list_all(&self) -> Result<Vec<User>> {
        Ok(sqlx::query_as::<_, User>(
            r#"
                SELECT
                    id, name, email, role, password_hash, image, created_at, updated_at,
                    (id = (SELECT id FROM users ORDER BY created_at ASC, rowid ASC LIMIT 1)) AS is_first_user
                FROM users
                ORDER BY name COLLATE NOCASE, email COLLATE NOCASE
            "#,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn is_global_admin(&self, user_id: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id = ? AND role = 'GLOBAL_ADMIN')",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn update_role(&self, user_id: &str, role: &str) -> Result<User> {
        let normalized = role.trim().to_ascii_uppercase();
        if !matches!(normalized.as_str(), "USER" | "GLOBAL_ADMIN") {
            bail!("Unsupported global user role: {role}");
        }

        let mut tx = self.pool.begin().await?;
        let current_role: Option<String> =
            sqlx::query_scalar("SELECT role FROM users WHERE id = ?")
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await?;
        let current_role = current_role.context("User was not found")?;

        if current_role == "GLOBAL_ADMIN" && normalized == "USER" {
            let first_user_id: Option<String> = sqlx::query_scalar(
                "SELECT id FROM users ORDER BY created_at ASC, rowid ASC LIMIT 1",
            )
            .fetch_optional(&mut *tx)
            .await?;
            if first_user_id.as_deref() == Some(user_id) {
                bail!("Cannot remove Global Admin access from the first user");
            }

            let admin_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'GLOBAL_ADMIN'")
                    .fetch_one(&mut *tx)
                    .await?;
            if admin_count <= 1 {
                bail!("Cannot remove the last Global Admin");
            }
        }

        sqlx::query("UPDATE users SET role = ?, updated_at = ? WHERE id = ?")
            .bind(&normalized)
            .bind(Utc::now().naive_utc())
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        self.find_by_id(user_id)
            .await?
            .context("Updated user was not found")
    }

    pub async fn create_session(&self, session: &Session) -> Result<()> {
        sqlx::query(
            r#"
                INSERT INTO
                sessions (id, user_id, token_hash, expires_at, revoked_at, created_at)
                VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&session.id)
        .bind(&session.user_id)
        .bind(&session.token_hash)
        .bind(session.expires_at)
        .bind(session.revoked_at)
        .bind(session.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn revoke_session(&self, token_hash: &str) -> Result<bool> {
        let result = sqlx::query(
            r#"
                UPDATE
                    sessions
                SET
                    revoked_at = ?
                WHERE
                    token_hash = ? AND revoked_at IS NULL
            "#,
        )
        .bind(Utc::now().naive_utc())
        .bind(token_hash)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn get_user_id(&self, token_hash: &str) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            r#"
            SELECT user_id
            FROM sessions
            WHERE token_hash = ?
              AND revoked_at IS NULL
              AND expires_at > CURRENT_TIMESTAMP
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?)
    }
}
