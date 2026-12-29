use std::path::{Path, PathBuf};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::migration::MIGRATION_TABLE;

mod migration;

pub mod models;
pub mod repositories;

pub fn default_database_path(is_web: bool) -> PathBuf {
    if is_web {
        dirs_next::data_dir()
            .unwrap_or_else(|| Path::new(".").to_path_buf())
            .join("bullastrator/bullastrator_web.db")
    } else {
        dirs_next::data_dir()
            .unwrap_or_else(|| Path::new(".").to_path_buf())
            .join("bullastrator/bullastrator.db")
    }
}

pub async fn run_migrations(pool: &SqlitePool) -> anyhow::Result<()> {
    // The migration runner needs this table before it can check whether the
    // first migration has already been applied.
    sqlx::raw_sql(MIGRATION_TABLE.sql).execute(pool).await?;

    for migration in migration::MIGRATIONS {
        let already_applied: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?)")
                .bind(migration.version)
                .fetch_one(pool)
                .await?;

        if already_applied {
            continue;
        }

        let mut transaction = pool.begin().await?;
        sqlx::raw_sql(migration.sql)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("INSERT INTO schema_migrations (version) VALUES (?)")
            .bind(migration.version)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
    }

    Ok(())
}

pub async fn initialize_database(is_web: bool) -> anyhow::Result<SqlitePool> {
    initialize_database_at(&default_database_path(is_web)).await
}

pub async fn initialize_database_at(data_path: &Path) -> anyhow::Result<SqlitePool> {
    if let Some(parent) = data_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let options = SqliteConnectOptions::new()
        .filename(data_path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new().connect_with(options).await?;

    run_migrations(&pool).await?;

    Ok(pool)
}
