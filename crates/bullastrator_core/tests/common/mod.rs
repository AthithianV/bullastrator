use bullastrator_core::services::{
    audit_log::AuditLogService, connection::ConnectionService, folder::FolderService,
    tab::TabService, user::UserService, workspace::WorkspaceService,
};
use bullastrator_storage::{
    models::CreateConnection,
    repositories::{
        AuditLogRepository, ConnectionRepository, FolderRepository, TabRepository, UserRepository,
        UserRoleRepository, WorkspaceRepository,
    },
    run_migrations,
};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

pub struct TestContext {
    pub pool: SqlitePool,
    pub users: UserRepository,
    /// The service layer over `users`, for the flows that enforce policy (registration
    /// being closed, admin-created accounts, password setup tokens).
    pub user_service: UserService,
    pub roles: UserRoleRepository,
    pub workspaces: WorkspaceService,
    pub connections: ConnectionService,
    pub folders: FolderService,
    pub tabs: TabService,
    pub audit_logs: AuditLogService,
}

/// Pin a deterministic encryption key so that tests which store a connection password do
/// not reach for the OS keychain.
fn use_test_encryption_key() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::env::set_var(
            "BULLASTRATOR_ENCRYPTION_KEY",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        );
    });
}

#[allow(clippy::expect_used)]
pub async fn setup() -> TestContext {
    use_test_encryption_key();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("in-memory sqlite");
    run_migrations(&pool).await.expect("migrations");

    let users = UserRepository::new(pool.clone());
    let user_service = UserService::new(users.clone());
    let roles = UserRoleRepository::new(pool.clone());
    let workspaces = WorkspaceService::new(WorkspaceRepository::new(pool.clone()));
    let user_repo = users.clone();
    let connection_repo = ConnectionRepository::new(pool.clone());
    let connections = ConnectionService::new(connection_repo.clone(), workspaces.clone());
    let tabs = TabService::new(TabRepository::new(pool.clone()), workspaces.clone());
    let audit_logs = AuditLogService::new(
        AuditLogRepository::new(pool.clone()),
        user_repo,
        connection_repo,
        workspaces.clone(),
    );
    let folders = FolderService::new(
        FolderRepository::new(pool.clone()),
        connections.clone(),
        tabs.clone(),
    );

    TestContext {
        pool,
        users,
        user_service,
        roles,
        workspaces,
        connections,
        folders,
        tabs,
        audit_logs,
    }
}

pub fn sample_connection(name: &str) -> CreateConnection {
    CreateConnection {
        name: name.to_string(),
        host: "127.0.0.1".to_string(),
        port: 6379,
        username: None,
        password: None,
        db: Some(0),
        bullmq_prefix: Some("bull".to_string()),
        color: None,
        label: None,
        is_tls_enabled: false,
    }
}
