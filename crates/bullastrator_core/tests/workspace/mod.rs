use bullastrator_storage::models::{
    CreateWorkspace, CreateWorkspaceMember, UpdateWorkspace, UpdateWorkspaceMember, WorkspaceRole,
};

use crate::common::setup;

#[tokio::test]
async fn workspace_creator_receives_admin_and_owner_role_is_rejected() {
    let ctx = setup().await;

    let creator = ctx
        .users
        .register("Creator", "creator@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &creator.id,
            CreateWorkspace {
                name: "Creator Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(ws.role, "ADMIN");
    assert!(WorkspaceRole::from_string("OWNER").is_err());
    assert_eq!(
        WorkspaceRole::from_string("ADMIN").unwrap(),
        WorkspaceRole::ADMIN
    );
}

#[tokio::test]
async fn workspace_admin_manages_workspace_and_members_while_editor_cannot() {
    let ctx = setup().await;

    let ws_admin = ctx
        .users
        .register("Workspace Admin", "ws-admin@example.com", "hash")
        .await
        .unwrap();
    let editor = ctx
        .users
        .register("Workspace Editor", "ws-editor@example.com", "hash")
        .await
        .unwrap();
    let target = ctx
        .users
        .register("Target User", "target@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &ws_admin.id,
            CreateWorkspace {
                name: "Org Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

    ctx.workspaces
        .add_member(
            &ws.id,
            &ws_admin.id,
            CreateWorkspaceMember {
                user_id: editor.id.clone(),
                workspace_id: ws.id.clone(),
                role: WorkspaceRole::EDITOR,
            },
        )
        .await
        .unwrap();

    // Workspace EDITOR cannot update/delete workspace or manage workspace members.
    assert!(
        ctx.workspaces
            .update(
                &ws.id,
                &editor.id,
                UpdateWorkspace {
                    name: Some("Editor Rename".into()),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );
    assert!(ctx.workspaces.delete(&ws.id, &editor.id).await.is_err());
    assert!(
        ctx.workspaces
            .list_members(&ws.id, &editor.id)
            .await
            .is_err()
    );
    assert!(
        ctx.workspaces
            .add_member(
                &ws.id,
                &editor.id,
                CreateWorkspaceMember {
                    user_id: target.id.clone(),
                    workspace_id: ws.id.clone(),
                    role: WorkspaceRole::VIEWER,
                },
            )
            .await
            .is_err()
    );
    assert!(
        ctx.workspaces
            .update_member(
                &editor.id,
                &ws_admin.id,
                &ws.id,
                UpdateWorkspaceMember {
                    role: Some("VIEWER".into()),
                },
            )
            .await
            .is_err()
    );
    assert!(
        ctx.workspaces
            .remove_member(&editor.id, &ws_admin.id, &ws.id)
            .await
            .is_err()
    );

    // Workspace ADMIN can manage members, update, and delete the workspace.
    ctx.workspaces
        .add_member(
            &ws.id,
            &ws_admin.id,
            CreateWorkspaceMember {
                user_id: target.id.clone(),
                workspace_id: ws.id.clone(),
                role: WorkspaceRole::VIEWER,
            },
        )
        .await
        .unwrap();
    let updated_member = ctx
        .workspaces
        .update_member(
            &ws_admin.id,
            &target.id,
            &ws.id,
            UpdateWorkspaceMember {
                role: Some("EDITOR".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_member.role, "EDITOR");

    ctx.workspaces
        .remove_member(&ws_admin.id, &target.id, &ws.id)
        .await
        .unwrap();

    let updated_ws = ctx
        .workspaces
        .update(
            &ws.id,
            &ws_admin.id,
            UpdateWorkspace {
                name: Some("Renamed Org Workspace".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_ws.name, "Renamed Org Workspace");

    let deleted = ctx.workspaces.delete(&ws.id, &ws_admin.id).await.unwrap();
    assert_eq!(deleted, 1);
}
