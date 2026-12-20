use bullastrator_storage::{
    models::{CreateFolder, CreateTab, CreateUserRole, CreateWorkspace, UpdateFolder},
    repositories::{TabRepository, UserRepository, WorkspaceRepository},
    run_migrations,
};
use sqlx::sqlite::SqlitePoolOptions;

use crate::common::{sample_connection, setup};

#[tokio::test]
async fn multiple_users_can_open_same_folder_tab_with_independent_active_tabs() {
    let ctx = setup().await;

    let admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let viewer = ctx
        .users
        .register("Viewer User", "viewer@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &admin.id,
            CreateWorkspace {
                name: "Shared Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();

    let conn = ctx
        .connections
        .create(&admin.id, sample_connection("redis-main"))
        .await
        .unwrap();

    // Creating a folder opens a folder tab for the creator (id == folder.id).
    let folder = ctx
        .folders
        .create(
            &admin.id,
            CreateFolder {
                connection_id: conn.id.clone(),
                user_id: None,
                title: Some("Orders".into()),
            },
        )
        .await
        .unwrap();

    // Grant viewer WORKSPACE MEMBER + CONNECTION VIEWER access.
    ctx.roles
        .create(CreateUserRole {
            user_id: viewer.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "MEMBER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    ctx.roles
        .create(CreateUserRole {
            user_id: viewer.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn.id.clone(),
            role: "VIEWER".into(),
            folder_scope: Some("ALL".into()),
            queue_scope: Some("ALL".into()),
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &viewer.id).await.unwrap();

    // Viewer can open the exact same folder tab (id == folder.id) without colliding with admin's tab.
    let viewer_folder_tab = ctx
        .tabs
        .create(
            &viewer.id,
            CreateTab {
                id: folder.id.clone(),
                connection_id: Some(conn.id.clone()),
                user_id: None,
                title: folder.title.clone(),
                params: serde_json::json!({
                    "connectionId": conn.id,
                    "folderName": folder.title,
                    "type": "FOLDER",
                    "folderId": folder.id,
                })
                .to_string(),
            },
        )
        .await
        .unwrap();
    assert_eq!(viewer_folder_tab.id, folder.id);
    assert_eq!(
        viewer_folder_tab.user_id.as_deref(),
        Some(viewer.id.as_str())
    );
    assert_eq!(ctx.tabs.list(&viewer.id).await.unwrap().len(), 1);
    assert_eq!(
        ctx.tabs.active(&viewer.id).await.unwrap(),
        Some(folder.id.clone())
    );
    assert_eq!(
        ctx.tabs.active(&admin.id).await.unwrap(),
        Some(folder.id.clone())
    );

    // Admin opens a second tab and makes it active; viewer's active tab stays untouched.
    let admin_queue_tab = ctx
        .tabs
        .create(
            &admin.id,
            CreateTab {
                id: "queue-emails".into(),
                connection_id: Some(conn.id.clone()),
                user_id: None,
                title: "emails".into(),
                params: serde_json::json!({
                    "connectionId": conn.id,
                    "queueName": "emails",
                    "type": "QUEUE",
                })
                .to_string(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        ctx.tabs.active(&admin.id).await.unwrap(),
        Some(admin_queue_tab.id.clone())
    );
    assert_eq!(
        ctx.tabs.active(&viewer.id).await.unwrap(),
        Some(folder.id.clone())
    );
    assert_eq!(ctx.tabs.list(&viewer.id).await.unwrap().len(), 1);
    assert_eq!(ctx.tabs.list(&admin.id).await.unwrap().len(), 2);

    // Renaming the folder updates the tab title for all users without changing active tabs.
    ctx.folders
        .update(
            &folder.id,
            &admin.id,
            UpdateFolder {
                title: "Renamed Orders".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        ctx.tabs
            .get(&folder.id, &admin.id)
            .await
            .unwrap()
            .unwrap()
            .title,
        "Renamed Orders"
    );
    assert_eq!(
        ctx.tabs
            .get(&folder.id, &viewer.id)
            .await
            .unwrap()
            .unwrap()
            .title,
        "Renamed Orders"
    );
    assert_eq!(
        ctx.tabs.active(&admin.id).await.unwrap(),
        Some(admin_queue_tab.id)
    );
    assert_eq!(
        ctx.tabs.active(&viewer.id).await.unwrap(),
        Some(folder.id.clone())
    );

    // Closing the folder tab for viewer removes only viewer's row.
    ctx.tabs.delete(&folder.id, &viewer.id).await.unwrap();
    assert!(ctx.tabs.list(&viewer.id).await.unwrap().is_empty());
    assert_eq!(ctx.tabs.active(&viewer.id).await.unwrap(), None);
    assert!(ctx.tabs.get(&folder.id, &admin.id).await.unwrap().is_some());
}

#[tokio::test]
async fn migration_preserves_legacy_active_tab_and_enables_per_user_tabs() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();

    sqlx::raw_sql(include_str!(
        "../../../bullastrator_storage/src/migration/m2026_10_20_01_migration_table.sql"
    ))
    .execute(&pool)
    .await
    .unwrap();
    for (version, sql) in [
        (
            "m2026_10_04_01_init",
            include_str!("../../../bullastrator_storage/src/migration/m2026_10_04_01_init.sql"),
        ),
        (
            "m2026_10_20_02_add_sort_order",
            include_str!(
                "../../../bullastrator_storage/src/migration/m2026_10_20_02_add_sort_order.sql"
            ),
        ),
        (
            "m2026_11_08_01_add_user_roles",
            include_str!(
                "../../../bullastrator_storage/src/migration/m2026_11_08_01_add_user_roles.sql"
            ),
        ),
        (
            "m2026_11_16_01_add_connection_resource_scopes",
            include_str!(
                "../../../bullastrator_storage/src/migration/m2026_11_16_01_add_connection_resource_scopes.sql"
            ),
        ),
        (
            "m2026_12_06_01_simplify_roles",
            include_str!(
                "../../../bullastrator_storage/src/migration/m2026_12_06_01_simplify_roles.sql"
            ),
        ),
        (
            "m2026_12_06_02_workspace_member_admin_roles",
            include_str!(
                "../../../bullastrator_storage/src/migration/m2026_12_06_02_workspace_member_admin_roles.sql"
            ),
        ),
        (
            "m2026_12_06_03_backfill_global_admin",
            include_str!(
                "../../../bullastrator_storage/src/migration/m2026_12_06_03_backfill_global_admin.sql"
            ),
        ),
    ] {
        sqlx::raw_sql(sql).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO schema_migrations (version) VALUES (?)")
            .bind(version)
            .execute(&pool)
            .await
            .unwrap();
    }

    let users = UserRepository::new(pool.clone());
    let admin = users
        .register("Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let viewer = users
        .register("Viewer", "viewer@example.com", "hash")
        .await
        .unwrap();
    let workspaces = WorkspaceRepository::new(pool.clone());
    let ws = workspaces
        .create(
            &admin.id,
            bullastrator_storage::models::CreateWorkspace {
                name: "Legacy Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO tabs (id, workspace_id, user_id, title, params, rank) VALUES ('folder-1', ?, ?, 'All Queues', '{\"type\":\"FOLDER\"}', 0)",
    )
    .bind(&ws.id)
    .bind(&admin.id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE workspaces SET active_tab_id = 'folder-1' WHERE id = ?")
        .bind(&ws.id)
        .execute(&pool)
        .await
        .unwrap();

    run_migrations(&pool).await.unwrap();

    let tabs = TabRepository::new(pool);
    assert_eq!(
        tabs.get_active_tab(&ws.id, &admin.id).await.unwrap(),
        Some("folder-1".to_string())
    );
    assert_eq!(tabs.get_active_tab(&ws.id, &viewer.id).await.unwrap(), None);

    let viewer_tab = tabs
        .create(
            &ws.id,
            &viewer.id,
            CreateTab {
                id: "folder-1".into(),
                connection_id: None,
                user_id: Some(viewer.id.clone()),
                title: "All Queues".into(),
                params: "{\"type\":\"FOLDER\"}".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(viewer_tab.id, "folder-1");
    assert_eq!(
        tabs.get_active_tab(&ws.id, &viewer.id).await.unwrap(),
        Some("folder-1".to_string())
    );
}
