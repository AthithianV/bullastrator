use bullastrator_storage::models::{
    CreateUserRole, CreateWorkspace, CreateWorkspaceMember, UpdateWorkspace, UpdateWorkspaceMember,
    WorkspaceRole,
};

use crate::common::setup;

#[tokio::test]
async fn only_global_admin_can_create_workspace_and_legacy_roles_are_rejected() {
    let ctx = setup().await;

    let creator = ctx
        .users
        .register("Creator", "creator@example.com", "hash")
        .await
        .unwrap();
    let regular_user = ctx
        .users
        .register("Regular User", "regular@example.com", "hash")
        .await
        .unwrap();

    assert!(
        ctx.workspaces
            .create(
                &regular_user.id,
                CreateWorkspace {
                    name: "Denied Workspace".into(),
                    color: None,
                    icon: None,
                },
            )
            .await
            .is_err()
    );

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
    assert!(WorkspaceRole::from_string("VIEWER").is_err());
    assert!(WorkspaceRole::from_string("EDITOR").is_err());
    assert_eq!(
        WorkspaceRole::from_string("ADMIN").unwrap(),
        WorkspaceRole::ADMIN
    );
    assert_eq!(
        WorkspaceRole::from_string("MEMBER").unwrap(),
        WorkspaceRole::MEMBER
    );
}

#[tokio::test]
async fn workspace_admin_manages_workspace_and_members_while_member_cannot() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "global-admin@example.com", "hash")
        .await
        .unwrap();
    let ws_admin = ctx
        .users
        .register("Workspace Admin", "ws-admin@example.com", "hash")
        .await
        .unwrap();
    let member = ctx
        .users
        .register("Workspace Member", "ws-member@example.com", "hash")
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
            &global_admin.id,
            CreateWorkspace {
                name: "Org Workspace".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

    ctx.roles
        .create(CreateUserRole {
            user_id: ws_admin.id.clone(),
            entity_type: "WORKSPACE".into(),
            entity_id: ws.id.clone(),
            role: "ADMIN".into(),
        })
        .await
        .unwrap();

    ctx.workspaces
        .add_member(
            &ws.id,
            &ws_admin.id,
            CreateWorkspaceMember {
                user_id: member.id.clone(),
                workspace_id: ws.id.clone(),
                role: WorkspaceRole::MEMBER,
            },
        )
        .await
        .unwrap();

    // Workspace MEMBER can select/view the workspace, but cannot update/delete or manage members.
    ctx.workspaces.select(&ws.id, &member.id).await.unwrap();
    assert!(
        ctx.workspaces
            .update(
                &ws.id,
                &member.id,
                UpdateWorkspace {
                    name: Some("Member Rename".into()),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );
    assert!(ctx.workspaces.delete(&ws.id, &member.id).await.is_err());
    assert!(
        ctx.workspaces
            .list_members(&ws.id, &member.id)
            .await
            .is_err()
    );
    assert!(
        ctx.workspaces
            .add_member(
                &ws.id,
                &member.id,
                CreateWorkspaceMember {
                    user_id: target.id.clone(),
                    workspace_id: ws.id.clone(),
                    role: WorkspaceRole::MEMBER,
                },
            )
            .await
            .is_err()
    );
    assert!(
        ctx.workspaces
            .update_member(
                &member.id,
                &ws_admin.id,
                &ws.id,
                UpdateWorkspaceMember {
                    role: Some("MEMBER".into()),
                },
            )
            .await
            .is_err()
    );
    assert!(
        ctx.workspaces
            .remove_member(&member.id, &ws_admin.id, &ws.id)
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
                role: WorkspaceRole::MEMBER,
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
                role: Some("ADMIN".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(updated_member.role, "ADMIN");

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
