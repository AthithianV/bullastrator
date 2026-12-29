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

    /// True when the database holds at least one account. Registration is only open
    /// while this is false, so the very first account can bootstrap itself as global admin.
    pub async fn has_any_user(&self) -> Result<bool> {
        Ok(
            sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users)")
                .fetch_one(&self.pool)
                .await?,
        )
    }

    /// Create an account with no password. The user cannot sign in until they redeem a
    /// setup token, because `login` rejects a NULL `password_hash`.
    pub async fn create_without_password(
        &self,
        name: &str,
        email: &str,
        role: &str,
    ) -> Result<User> {
        let normalized_role = role.trim().to_ascii_uppercase();
        if !matches!(normalized_role.as_str(), "USER" | "GLOBAL_ADMIN") {
            bail!("Unsupported global user role: {role}");
        }
        let now = Utc::now().naive_utc();
        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
            INSERT INTO users (id, name, email, role, password_hash, created_at, updated_at)
            VALUES (?, ?, ?, ?, NULL, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(name)
        .bind(email)
        .bind(&normalized_role)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;

        self.find_by_id(&id)
            .await?
            .context("Created user was not found")
    }

    /// Store a new setup token for a user, invalidating any earlier unused one so that
    /// only the most recently issued link works.
    pub async fn create_password_setup_token(
        &self,
        user_id: &str,
        token_hash: &str,
        expires_at: chrono::NaiveDateTime,
        created_by: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().naive_utc();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "UPDATE password_setup_tokens SET used_at = ? WHERE user_id = ? AND used_at IS NULL",
        )
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            r#"
            INSERT INTO password_setup_tokens
                (id, user_id, token_hash, expires_at, used_at, created_by, created_at)
            VALUES (?, ?, ?, ?, NULL, ?, ?)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(user_id)
        .bind(token_hash)
        .bind(expires_at)
        .bind(created_by)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Redeem a setup token: set the user's password and mark the token used, in one
    /// transaction so a token can never be spent twice.
    pub async fn consume_password_setup_token(
        &self,
        token_hash: &str,
        password_hash: &str,
    ) -> Result<User> {
        let now = Utc::now().naive_utc();
        let mut tx = self.pool.begin().await?;

        let user_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT user_id
            FROM password_setup_tokens
            WHERE token_hash = ?
              AND used_at IS NULL
              AND expires_at > ?
            "#,
        )
        .bind(token_hash)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await?;
        let user_id = user_id.context("This setup link is invalid or has expired")?;

        sqlx::query("UPDATE users SET password_hash = ?, updated_at = ? WHERE id = ?")
            .bind(password_hash)
            .bind(now)
            .bind(&user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE password_setup_tokens SET used_at = ? WHERE token_hash = ?")
            .bind(now)
            .bind(token_hash)
            .execute(&mut *tx)
            .await?;

        // Any session opened with the old credential is no longer trustworthy.
        sqlx::query("UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL")
            .bind(now)
            .bind(&user_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        self.find_by_id(&user_id)
            .await?
            .context("User was not found after setting the password")
    }

    pub async fn get_user_id(&self, token_hash: &str) -> Result<Option<String>> {
        Ok(self.get_session_user(token_hash).await?.map(|(id, _)| id))
    }

    pub async fn get_session_user(&self, token_hash: &str) -> Result<Option<(String, String)>> {
        Ok(sqlx::query_as(
            r#"
            SELECT s.user_id, u.role
            FROM sessions s
            INNER JOIN users u ON u.id = s.user_id
            WHERE s.token_hash = ?
              AND s.revoked_at IS NULL
              AND s.expires_at > CURRENT_TIMESTAMP
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?)
    }
}
