use bullastrator_storage::models::{
    ConnectionRole, CreateFolder, CreateUserRole, CreateWorkspace, UpdateConnection, UpdateFolder,
    UpdateUserRole,
};

use crate::common::{sample_connection, setup};

#[tokio::test]
async fn workspace_admin_can_manage_connections_while_member_cannot() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let dev = ctx
        .users
        .register("Dev User", "dev@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Main Workspace".into(),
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
        .create(&global_admin.id, sample_connection("redis-main"))
        .await
        .unwrap();

    // Grant dev MEMBER at workspace level (no explicit connection role yet).
    let ws_role = ctx
        .roles
        .create(CreateUserRole {
            user_id: dev.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "MEMBER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &dev.id).await.unwrap();

    // Workspace MEMBER has no default access to connections and cannot manage them.
    assert!(ctx.connections.list(&dev.id).await.unwrap().is_empty());
    assert!(
        ctx.connections
            .list_queues(&dev.id)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        ctx.connections
            .authorize(&conn.id, &dev.id, ConnectionRole::VIEWER)
            .await
            .is_err()
    );
    assert!(
        ctx.connections
            .authorize_admin(&conn.id, &dev.id)
            .await
            .is_err()
    );
    assert!(
        ctx.connections
            .create(&dev.id, sample_connection("redis-member"))
            .await
            .is_err()
    );
    assert!(
        ctx.connections
            .update(
                &conn.id,
                &dev.id,
                UpdateConnection {
                    name: Some("renamed".into()),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );
    assert!(ctx.connections.delete(&conn.id, &dev.id).await.is_err());

    // Promote dev to Workspace ADMIN -> sees all connections and can add, update, sync, and delete.
    ctx.roles
        .update(
            &ws_role.id,
            UpdateUserRole {
                role: "ADMIN".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(ctx.connections.list(&dev.id).await.unwrap().len(), 1);
    ctx.connections
        .authorize(&conn.id, &dev.id, ConnectionRole::EDITOR)
        .await
        .unwrap();
    ctx.connections
        .authorize_admin(&conn.id, &dev.id)
        .await
        .unwrap();
    let conn2 = ctx
        .connections
        .create(&dev.id, sample_connection("redis-by-ws-admin"))
        .await
        .unwrap();
    ctx.connections
        .update(
            &conn2.id,
            &dev.id,
            UpdateConnection {
                name: Some("redis-by-ws-admin-updated".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    ctx.connections.delete(&conn2.id, &dev.id).await.unwrap();
}

#[tokio::test]
async fn workspace_member_requires_explicit_connection_role_and_folders_inherit_it() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let viewer = ctx
        .users
        .register("Viewer User", "viewer@example.com", "hash")
        .await
        .unwrap();
    let editor = ctx
        .users
        .register("Editor User", "editor@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Team Workspace".into(),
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
    let conn_granted = ctx
        .connections
        .create(&global_admin.id, sample_connection("redis-prod"))
        .await
        .unwrap();
    let conn_ungranted = ctx
        .connections
        .create(&global_admin.id, sample_connection("redis-hidden"))
        .await
        .unwrap();
    let folder = ctx
        .folders
        .create(
            &global_admin.id,
            CreateFolder {
                connection_id: conn_granted.id.clone(),
                user_id: None,
                title: Some("Initial Folder".into()),
            },
        )
        .await
        .unwrap();

    // Viewer User: Workspace MEMBER + Connection VIEWER (ALL scopes) on conn_granted only.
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
            entity_id: conn_granted.id.clone(),
            role: "VIEWER".into(),
            folder_scope: Some("ALL".into()),
            queue_scope: Some("ALL".into()),
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &viewer.id).await.unwrap();

    let viewer_connections = ctx.connections.list(&viewer.id).await.unwrap();
    assert_eq!(viewer_connections.len(), 1);
    assert_eq!(viewer_connections[0].id, conn_granted.id);
    let viewer_queues = ctx.connections.list_queues(&viewer.id).await.unwrap();
    assert_eq!(viewer_queues.len(), 1);
    assert_eq!(viewer_queues[0].role, "VIEWER");
    assert!(!viewer_queues[0].is_syncing);

    assert!(
        ctx.connections
            .authorize(&conn_ungranted.id, &viewer.id, ConnectionRole::VIEWER)
            .await
            .is_err()
    );
    ctx.connections
        .authorize(&conn_granted.id, &viewer.id, ConnectionRole::VIEWER)
        .await
        .unwrap();
    assert!(
        ctx.connections
            .authorize(&conn_granted.id, &viewer.id, ConnectionRole::EDITOR)
            .await
            .is_err()
    );
    assert!(
        !ctx.folders
            .list(&conn_granted.id, &viewer.id)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        ctx.folders
            .update(
                &folder.id,
                &viewer.id,
                UpdateFolder {
                    title: "Denied Rename".into(),
                },
            )
            .await
            .is_err()
    );

    // Editor User: Workspace MEMBER + Connection EDITOR (ALL scopes) -> can edit folders, but not admin the connection.
    ctx.roles
        .create(CreateUserRole {
            user_id: editor.id.clone(),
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
            user_id: editor.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn_granted.id.clone(),
            role: "EDITOR".into(),
            folder_scope: Some("ALL".into()),
            queue_scope: Some("ALL".into()),
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &editor.id).await.unwrap();

    let editor_queues = ctx.connections.list_queues(&editor.id).await.unwrap();
    assert_eq!(editor_queues.len(), 1);
    assert_eq!(editor_queues[0].role, "EDITOR");

    let admin_queues = ctx.connections.list_queues(&global_admin.id).await.unwrap();
    assert_eq!(admin_queues.len(), 2);
    assert!(admin_queues.iter().all(|q| q.role == "ADMIN"));

    ctx.connections
        .authorize(&conn_granted.id, &editor.id, ConnectionRole::EDITOR)
        .await
        .unwrap();
    assert!(
        ctx.connections
            .authorize_admin(&conn_granted.id, &editor.id)
            .await
            .is_err()
    );
    let renamed = ctx
        .folders
        .update(
            &folder.id,
            &editor.id,
            UpdateFolder {
                title: "Renamed by Connection Editor".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(renamed.title, "Renamed by Connection Editor");
}

#[tokio::test]
async fn connection_sync_lock_blocks_concurrent_acquire_until_released() {
    let ctx = setup().await;

    let admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let ws = ctx
        .workspaces
        .create(
            &admin.id,
            CreateWorkspace {
                name: "Sync Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();
    let conn = ctx
        .connections
        .create(&admin.id, sample_connection("redis-sync"))
        .await
        .unwrap();
    assert!(!conn.is_syncing);

    let cloned = ctx.connections.clone();
    let guard = ctx.connections.acquire_sync_lock(&conn.id).unwrap();
    assert!(cloned.acquire_sync_lock(&conn.id).is_err());

    let details = ctx
        .connections
        .get(&conn.id, &admin.id)
        .await
        .unwrap()
        .unwrap();
    assert!(details.is_syncing);
    let list = ctx.connections.list(&admin.id).await.unwrap();
    assert!(list[0].is_syncing);
    let queues = ctx.connections.list_queues(&admin.id).await.unwrap();
    assert!(queues[0].is_syncing);

    drop(guard);
    let guard2 = cloned.acquire_sync_lock(&conn.id).unwrap();
    drop(guard2);

    let details_after = ctx
        .connections
        .get(&conn.id, &admin.id)
        .await
        .unwrap()
        .unwrap();
    assert!(!details_after.is_syncing);
}

#[tokio::test]
async fn granular_folder_and_queue_roles_enforce_least_privilege_and_precedence() {
    let ctx = setup().await;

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

    let ws = ctx
        .workspaces
        .create(
            &admin.id,
            CreateWorkspace {
                name: "Granular WS".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();
    let conn = ctx
        .connections
        .create(&admin.id, sample_connection("redis-granular"))
        .await
        .unwrap();

    let folder_a = ctx
        .folders
        .create(
            &admin.id,
            CreateFolder {
                connection_id: conn.id.clone(),
                user_id: None,
                title: Some("Billing".into()),
            },
        )
        .await
        .unwrap();
    let folder_b = ctx
        .folders
        .create(
            &admin.id,
            CreateFolder {
                connection_id: conn.id.clone(),
                user_id: None,
                title: Some("Emails".into()),
            },
        )
        .await
        .unwrap();

    // Seed three queues directly in SQLite (no Redis required).
    for (id, name) in [
        ("q-bill-1", "billing-invoices"),
        ("q-bill-2", "billing-refunds"),
        ("q-email-1", "email-send"),
        ("q-orphan", "orphan-queue"),
    ] {
        sqlx::query("INSERT INTO queues (id, connection_id, queue_name) VALUES (?, ?, ?)")
            .bind(id)
            .bind(&conn.id)
            .bind(name)
            .execute(&ctx.pool)
            .await
            .unwrap();
    }
    ctx.folders
        .toggle_queue(&folder_a.id, "q-bill-1", &admin.id)
        .await
        .unwrap();
    ctx.folders
        .toggle_queue(&folder_a.id, "q-bill-2", &admin.id)
        .await
        .unwrap();
    ctx.folders
        .toggle_queue(&folder_b.id, "q-email-1", &admin.id)
        .await
        .unwrap();

    // Grant member WORKSPACE MEMBER + CONNECTION VIEWER (defaults to SELECTED scopes).
    ctx.roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "MEMBER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    let conn_role = ctx
        .roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn.id.clone(),
            role: "VIEWER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &member.id).await.unwrap();

    // Least privilege: nothing inside the connection is visible yet.
    let initial_folders = ctx.folders.list(&conn.id, &member.id).await.unwrap();
    assert_eq!(initial_folders.len(), 1); // Only built-in All Queues folder
    assert_eq!(initial_folders[0].folder.id, conn.id);
    assert!(initial_folders[0].queues.is_empty());
    assert!(
        ctx.connections
            .authorize_queue(
                &conn.id,
                "billing-invoices",
                &member.id,
                ConnectionRole::VIEWER
            )
            .await
            .is_err()
    );
    assert!(
        ctx.connections
            .authorize_folder(&folder_a.id, &conn.id, &member.id, ConnectionRole::VIEWER)
            .await
            .is_err()
    );

    // Options endpoint excludes built-in All Queues folder and filters by connection.
    let folder_opts = ctx
        .roles
        .options("FOLDER", &member.id, None, Some(&conn.id), 0, 50)
        .await
        .unwrap();
    assert_eq!(folder_opts.items.len(), 2);
    let queue_opts = ctx
        .roles
        .options("QUEUE", &member.id, None, Some(&conn.id), 0, 50)
        .await
        .unwrap();
    assert_eq!(queue_opts.items.len(), 4);

    // Grant Billing folder as EDITOR -> inherits EDITOR on billing-invoices & billing-refunds.
    ctx.roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "FOLDER".into(),
            entity_id: folder_a.id.clone(),
            role: "EDITOR".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    // Explicitly restrict billing-refunds to VIEWER (explicit queue role overrides folder role).
    ctx.roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "QUEUE".into(),
            entity_id: "q-bill-2".into(),
            role: "VIEWER".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    // Explicitly grant orphan-queue as EDITOR (even though it's not in any folder).
    ctx.roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "QUEUE".into(),
            entity_id: "q-orphan".into(),
            role: "EDITOR".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();

    // Folders list contains All Queues + Billing only (not Emails).
    let member_folders = ctx.folders.list(&conn.id, &member.id).await.unwrap();
    assert_eq!(member_folders.len(), 2);
    let billing_folder = member_folders
        .iter()
        .find(|f| f.folder.id == folder_a.id)
        .unwrap();
    assert_eq!(billing_folder.folder.role.as_deref(), Some("EDITOR"));
    assert_eq!(billing_folder.queues.len(), 2);

    // All Queues shows only the 3 accessible queues (not email-send).
    let all_queues_folder = member_folders
        .iter()
        .find(|f| f.folder.id == conn.id)
        .unwrap();
    let all_names: Vec<&str> = all_queues_folder
        .queues
        .iter()
        .map(|q| q.queue_name.as_str())
        .collect();
    assert_eq!(all_names.len(), 3);
    assert!(all_names.contains(&"billing-invoices"));
    assert!(all_names.contains(&"billing-refunds"));
    assert!(all_names.contains(&"orphan-queue"));
    assert!(!all_names.contains(&"email-send"));

    // Verify effective permissions.
    assert_eq!(
        ctx.connections
            .authorize_queue(
                &conn.id,
                "billing-invoices",
                &member.id,
                ConnectionRole::EDITOR
            )
            .await
            .unwrap(),
        "EDITOR"
    );
    assert!(
        ctx.connections
            .authorize_queue(
                &conn.id,
                "billing-refunds",
                &member.id,
                ConnectionRole::EDITOR
            )
            .await
            .is_err()
    );
    assert_eq!(
        ctx.connections
            .authorize_queue(
                &conn.id,
                "billing-refunds",
                &member.id,
                ConnectionRole::VIEWER
            )
            .await
            .unwrap(),
        "VIEWER"
    );
    assert_eq!(
        ctx.connections
            .authorize_queue(&conn.id, "orphan-queue", &member.id, ConnectionRole::EDITOR)
            .await
            .unwrap(),
        "EDITOR"
    );
    assert!(
        ctx.connections
            .authorize_queue(&conn.id, "email-send", &member.id, ConnectionRole::VIEWER)
            .await
            .is_err()
    );

    // Deleting the connection role cascades to folder and queue role grants.
    ctx.roles.delete(&conn_role.id).await.unwrap();
    let remaining_folders = ctx
        .roles
        .list(Some(&member.id), Some("FOLDER"), None, 0, 50)
        .await
        .unwrap();
    let remaining_queues = ctx
        .roles
        .list(Some(&member.id), Some("QUEUE"), None, 0, 50)
        .await
        .unwrap();
    assert!(remaining_folders.items.is_empty());
    assert!(remaining_queues.items.is_empty());
}
