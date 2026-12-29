use bullastrator_storage::{
    models::{ConnectionRole, CreateUserRole, CreateWorkspace, UpdateConnection},
    run_migrations,
};
use sqlx::sqlite::SqlitePoolOptions;

use crate::common::{sample_connection, setup};

#[tokio::test]
async fn global_admin_has_access_to_everything() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let member = ctx
        .users
        .register("Member User", "member@example.com", "hash")
        .await
        .unwrap();

    assert_eq!(global_admin.role, "GLOBAL_ADMIN");
    assert_eq!(member.role, "USER");

    let member_ws = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Member Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

    // Transfer workspace membership to `member` as Workspace ADMIN and remove global_admin's membership.
    ctx.roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: member_ws.id.clone(),
            role: "ADMIN".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    ctx.roles
        .delete(&format!("WORKSPACE:{}:{}", global_admin.id, member_ws.id))
        .await
        .unwrap();

    ctx.workspaces
        .select(&member_ws.id, &member.id)
        .await
        .unwrap();
    let conn = ctx
        .connections
        .create(&member.id, sample_connection("redis-member"))
        .await
        .unwrap();

    // Global admin is not in workspace_members for member_ws, yet can list/select/manage it.
    let visible_workspaces = ctx
        .workspaces
        .list_for_user(&global_admin.id)
        .await
        .unwrap();
    assert_eq!(visible_workspaces.len(), 1);
    assert_eq!(visible_workspaces[0].id, member_ws.id);

    ctx.workspaces
        .select(&member_ws.id, &global_admin.id)
        .await
        .unwrap();
    ctx.connections
        .authorize(&conn.id, &global_admin.id, ConnectionRole::EDITOR)
        .await
        .unwrap();
    ctx.connections
        .authorize_admin(&conn.id, &global_admin.id)
        .await
        .unwrap();
    ctx.connections
        .update(
            &conn.id,
            &global_admin.id,
            UpdateConnection {
                name: Some("redis-updated".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    ctx.connections
        .delete(&conn.id, &global_admin.id)
        .await
        .unwrap();
}

#[tokio::test]
async fn migration_backfills_earliest_user_as_global_admin_when_none_exists() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    run_migrations(&pool).await.unwrap();

    sqlx::query(
        r#"
        INSERT INTO users (id, name, email, role, created_at, updated_at)
        VALUES
            ('u1', 'First', 'first@example.com', 'USER', '2026-01-01 00:00:00', '2026-01-01 00:00:00'),
            ('u2', 'Second', 'second@example.com', 'USER', '2026-01-02 00:00:00', '2026-01-02 00:00:00')
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "DELETE FROM schema_migrations WHERE version = 'm2026_12_06_03_backfill_global_admin'",
    )
    .execute(&pool)
    .await
    .unwrap();

    run_migrations(&pool).await.unwrap();

    let first_role: String = sqlx::query_scalar("SELECT role FROM users WHERE id = 'u1'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let second_role: String = sqlx::query_scalar("SELECT role FROM users WHERE id = 'u2'")
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(first_role, "GLOBAL_ADMIN");
    assert_eq!(second_role, "USER");
}

#[tokio::test]
async fn role_repository_enforces_workspace_and_connection_constraints() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let user = ctx
        .users
        .register("Regular User", "user@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Scoped Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces
        .select(&ws.id, &global_admin.id)
        .await
        .unwrap();
    let conn = ctx
        .connections
        .create(&global_admin.id, sample_connection("redis-scoped"))
        .await
        .unwrap();

    // Standalone connection role without workspace membership, FOLDER/QUEUE without connection role,
    // and legacy workspace roles (VIEWER/EDITOR/OWNER) are rejected.
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "CONNECTION".into(),
                entity_id: conn.id.clone(),
                role: "VIEWER".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "WORKSPACE".into(),
                entity_id: ws.id.clone(),
                role: "VIEWER".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "WORKSPACE".into(),
                entity_id: ws.id.clone(),
                role: "EDITOR".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "WORKSPACE".into(),
                entity_id: ws.id.clone(),
                role: "OWNER".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );
    // Assigning folder/queue role without connection access is rejected.
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "FOLDER".into(),
                entity_id: conn.id.clone(),
                role: "VIEWER".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "QUEUE".into(),
                entity_id: "missing-queue".into(),
                role: "VIEWER".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );

    // Grant workspace MEMBER, then confirm connection ADMIN is rejected.
    let ws_role = ctx
        .roles
        .create(CreateUserRole {
            user_id: user.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "MEMBER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "CONNECTION".into(),
                entity_id: conn.id.clone(),
                role: "ADMIN".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );

    let conn_role = ctx
        .roles
        .create(CreateUserRole {
            user_id: user.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn.id.clone(),
            role: "VIEWER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    assert_eq!(conn_role.folder_scope.as_deref(), Some("SELECTED"));
    assert_eq!(conn_role.queue_scope.as_deref(), Some("SELECTED"));

    // Built-in All Queues folder cannot receive direct folder role grants.
    assert!(
        ctx.roles
            .create(CreateUserRole {
                user_id: user.id.clone(),
                entity_type: "FOLDER".into(),
                entity_id: conn.id.clone(),
                role: "VIEWER".into(),
                folder_scope: None,
                queue_scope: None,
            })
            .await
            .is_err()
    );

    // Removing the workspace role cascades and removes connection overrides in that workspace.
    ctx.roles.delete(&ws_role.id).await.unwrap();
    let remaining = ctx
        .roles
        .list(Some(&user.id), Some("ALL"), None, 0, 50)
        .await
        .unwrap();
    assert!(remaining.items.is_empty());
}

#[tokio::test]
async fn migration_preserves_existing_connection_grants_with_all_scopes() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    run_migrations(&pool).await.unwrap();

    // Simulate pre-migration table without folder_scope / queue_scope columns.
    sqlx::query("DROP TABLE user_folder_roles")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP TABLE user_queue_roles")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP TABLE user_connection_roles")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        r#"
        CREATE TABLE user_connection_roles (
            user_id TEXT NOT NULL,
            connection_id TEXT NOT NULL,
            role TEXT NOT NULL CHECK (role IN ('VIEWER', 'EDITOR')),
            PRIMARY KEY (user_id, connection_id)
        )
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO users (id, name, email, role, created_at, updated_at) VALUES ('u1', 'U', 'u@example.com', 'USER', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO workspaces (id, name, user_id, created_at, last_accessed_at) VALUES ('w1', 'WS', 'u1', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO connections (id, workspace_id, name, host, port, is_tls_enabled, created_at) VALUES ('c1', 'w1', 'Conn', '127.0.0.1', 6379, 0, '2026-01-01 00:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_connection_roles (user_id, connection_id, role) VALUES ('u1', 'c1', 'VIEWER')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "DELETE FROM schema_migrations WHERE version = 'm2026_12_20_02_add_folder_queue_roles'",
    )
    .execute(&pool)
    .await
    .unwrap();

    run_migrations(&pool).await.unwrap();

    let (folder_scope, queue_scope): (String, String) = sqlx::query_as(
        "SELECT folder_scope, queue_scope FROM user_connection_roles WHERE user_id = 'u1' AND connection_id = 'c1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(folder_scope, "ALL");
    assert_eq!(queue_scope, "ALL");
}

#[tokio::test]
async fn global_admin_can_promote_and_demote_users_but_cannot_remove_last_admin() {
    let ctx = setup().await;
    let user_service = bullastrator_core::services::user::UserService::new(ctx.users.clone());

    let admin = ctx
        .users
        .register("Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let member = ctx
        .users
        .register("Member", "member@example.com", "hash")
        .await
        .unwrap();

    // Non-global-admin cannot change global roles.
    assert!(
        user_service
            .update_global_role(&member.id, &member.id, "GLOBAL_ADMIN")
            .await
            .is_err()
    );
    // Cannot demote the only global admin.
    assert!(
        user_service
            .update_global_role(&admin.id, &admin.id, "USER")
            .await
            .is_err()
    );
    // Invalid role is rejected.
    assert!(
        user_service
            .update_global_role(&admin.id, &member.id, "SUPERUSER")
            .await
            .is_err()
    );

    // Promote member to GLOBAL_ADMIN.
    let promoted = user_service
        .update_global_role(&admin.id, &member.id, "GLOBAL_ADMIN")
        .await
        .unwrap();
    assert_eq!(promoted.role, "GLOBAL_ADMIN");
    assert!(admin.is_first_user);
    assert!(!promoted.is_first_user);

    // Even with a second GLOBAL_ADMIN, the first user cannot be demoted.
    assert!(
        user_service
            .update_global_role(&promoted.id, &admin.id, "USER")
            .await
            .is_err()
    );
    assert!(
        user_service
            .update_global_role(&admin.id, &admin.id, "USER")
            .await
            .is_err()
    );

    // Demoting the second (non-first) global admin succeeds.
    let demoted = user_service
        .update_global_role(&admin.id, &member.id, "USER")
        .await
        .unwrap();
    assert_eq!(demoted.role, "USER");
}
