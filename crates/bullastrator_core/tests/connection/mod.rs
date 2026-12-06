use bullastrator_storage::models::{
    CreateFolder, CreateUserRole, CreateWorkspace, UpdateConnection, UpdateFolder, UpdateUserRole,
    WorkspaceRole,
};

use crate::common::{sample_connection, setup};

#[tokio::test]
async fn workspace_admin_can_manage_connections_while_editor_cannot() {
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

    // Grant dev EDITOR at workspace level.
    let ws_role = ctx
        .roles
        .create(CreateUserRole {
            user_id: dev.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "EDITOR".into(),
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &dev.id).await.unwrap();

    // Editor can view and edit operational resources (folders/queues/jobs),
    // but cannot create, update, sync (ADMIN), or delete connections.
    ctx.connections
        .authorize(&conn.id, &dev.id, WorkspaceRole::VIEWER)
        .await
        .unwrap();
    ctx.connections
        .authorize(&conn.id, &dev.id, WorkspaceRole::EDITOR)
        .await
        .unwrap();
    assert!(
        ctx.connections
            .authorize(&conn.id, &dev.id, WorkspaceRole::ADMIN)
            .await
            .is_err()
    );
    assert!(
        ctx.connections
            .create(&dev.id, sample_connection("redis-editor"))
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

    // Promote dev to Workspace ADMIN -> now can add, update, sync, and delete connections.
    ctx.roles
        .update(
            &ws_role.id,
            UpdateUserRole {
                role: "ADMIN".into(),
            },
        )
        .await
        .unwrap();

    ctx.connections
        .authorize(&conn.id, &dev.id, WorkspaceRole::ADMIN)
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
async fn connection_roles_override_workspace_role_and_folders_inherit_connection_role() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let user_a = ctx
        .users
        .register("User A", "a@example.com", "hash")
        .await
        .unwrap();
    let user_b = ctx
        .users
        .register("User B", "b@example.com", "hash")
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
    let conn = ctx
        .connections
        .create(&global_admin.id, sample_connection("redis-prod"))
        .await
        .unwrap();
    let folder = ctx
        .folders
        .create(
            &global_admin.id,
            CreateFolder {
                connection_id: conn.id.clone(),
                user_id: None,
                title: Some("Initial Folder".into()),
            },
        )
        .await
        .unwrap();

    // User A: Workspace EDITOR, Connection VIEWER -> downgraded to VIEWER on this connection & its folders.
    ctx.roles
        .create(CreateUserRole {
            user_id: user_a.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "EDITOR".into(),
        })
        .await
        .unwrap();
    ctx.roles
        .create(CreateUserRole {
            user_id: user_a.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn.id.clone(),
            role: "VIEWER".into(),
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &user_a.id).await.unwrap();

    ctx.connections
        .authorize(&conn.id, &user_a.id, WorkspaceRole::VIEWER)
        .await
        .unwrap();
    assert!(
        ctx.connections
            .authorize(&conn.id, &user_a.id, WorkspaceRole::EDITOR)
            .await
            .is_err()
    );
    assert!(
        !ctx.folders
            .list(&conn.id, &user_a.id)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        ctx.folders
            .update(
                &folder.id,
                &user_a.id,
                UpdateFolder {
                    title: "Denied Rename".into(),
                },
            )
            .await
            .is_err()
    );

    // User B: Workspace VIEWER, Connection EDITOR -> elevated to EDITOR on this connection & its folders (not ADMIN).
    ctx.roles
        .create(CreateUserRole {
            user_id: user_b.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "VIEWER".into(),
        })
        .await
        .unwrap();
    ctx.roles
        .create(CreateUserRole {
            user_id: user_b.id.clone(),
            entity_type: "CONNECTION".into(),
            entity_id: conn.id.clone(),
            role: "EDITOR".into(),
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &user_b.id).await.unwrap();

    ctx.connections
        .authorize(&conn.id, &user_b.id, WorkspaceRole::EDITOR)
        .await
        .unwrap();
    assert!(
        ctx.connections
            .authorize(&conn.id, &user_b.id, WorkspaceRole::ADMIN)
            .await
            .is_err()
    );
    let renamed = ctx
        .folders
        .update(
            &folder.id,
            &user_b.id,
            UpdateFolder {
                title: "Renamed by Connection Editor".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(renamed.title, "Renamed by Connection Editor");
}
