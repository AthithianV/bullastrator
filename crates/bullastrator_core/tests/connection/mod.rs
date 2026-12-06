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

    // Viewer User: Workspace MEMBER + Connection VIEWER on conn_granted only.
    ctx.roles
        .create(CreateUserRole {
            user_id: viewer.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "MEMBER".into(),
        })
        .await
        .unwrap();
    ctx.roles
        .create(CreateUserRole {
            user_id: viewer.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn_granted.id.clone(),
            role: "VIEWER".into(),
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

    // Editor User: Workspace MEMBER + Connection EDITOR -> can edit folders, but not admin the connection.
    ctx.roles
        .create(CreateUserRole {
            user_id: editor.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "MEMBER".into(),
        })
        .await
        .unwrap();
    ctx.roles
        .create(CreateUserRole {
            user_id: editor.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn_granted.id.clone(),
            role: "EDITOR".into(),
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
