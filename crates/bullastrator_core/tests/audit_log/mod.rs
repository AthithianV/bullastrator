use bullastrator_core::services::audit_log::AuditEvent;
use bullastrator_storage::models::{
    AuditLogQuery, CreateWorkspace, CreateWorkspaceMember, WorkspaceRole,
};

use crate::common::setup;

#[tokio::test]
async fn audit_logs_enforce_admin_access_filter_paginate_and_clear() {
    let ctx = setup().await;

    let global_admin = ctx
        .users
        .register("Global Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let ws_admin = ctx
        .users
        .register("Workspace Admin", "ws-admin@example.com", "hash")
        .await
        .unwrap();
    let member = ctx
        .users
        .register("Member", "member@example.com", "hash")
        .await
        .unwrap();

    let ws1 = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Workspace 1".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    let ws2 = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Workspace 2".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();

    ctx.workspaces
        .add_member(
            &ws1.id,
            &global_admin.id,
            CreateWorkspaceMember {
                user_id: ws_admin.id.clone(),
                workspace_id: ws1.id.clone(),
                role: WorkspaceRole::ADMIN,
            },
        )
        .await
        .unwrap();
    ctx.workspaces
        .add_member(
            &ws1.id,
            &global_admin.id,
            CreateWorkspaceMember {
                user_id: member.id.clone(),
                workspace_id: ws1.id.clone(),
                role: WorkspaceRole::MEMBER,
            },
        )
        .await
        .unwrap();

    ctx.audit_logs
        .record(AuditEvent {
            user_id: &ws_admin.id,
            user_email: None,
            workspace_id: Some(&ws1.id),
            connection_id: Some("conn-1"),
            connection_name: Some("Prod Redis"),
            queue_name: Some("emails"),
            action: "job.retry_filtered",
            resource_type: "job",
            resource_id: None,
            summary: "Retried 12 failed jobs in emails".into(),
            metadata: Some(serde_json::json!({ "count": 12 })),
            source: "web",
        })
        .await;
    ctx.audit_logs
        .record(AuditEvent {
            user_id: &global_admin.id,
            user_email: None,
            workspace_id: Some(&ws2.id),
            connection_id: Some("conn-2"),
            connection_name: Some("Staging Redis"),
            queue_name: Some("payments"),
            action: "queue.pause",
            resource_type: "queue",
            resource_id: Some("payments"),
            summary: "Paused queue payments".into(),
            metadata: Some(serde_json::json!({ "paused": true })),
            source: "desktop",
        })
        .await;

    // Regular MEMBER cannot list or clear audit logs.
    assert!(
        ctx.audit_logs
            .list(
                &member.id,
                AuditLogQuery {
                    workspace_id: Some(ws1.id.clone()),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );
    assert!(
        ctx.audit_logs
            .clear(&member.id, Some(ws1.id.clone()))
            .await
            .is_err()
    );

    // Workspace ADMIN can read ws1, not ws2.
    let ws1_page = ctx
        .audit_logs
        .list(
            &ws_admin.id,
            AuditLogQuery {
                workspace_id: Some(ws1.id.clone()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(ws1_page.total, 1);
    assert_eq!(ws1_page.items[0].user_email, "ws-admin@example.com");
    assert_eq!(
        ws1_page.items[0].connection_name.as_deref(),
        Some("Prod Redis")
    );
    assert!(
        ctx.audit_logs
            .list(
                &ws_admin.id,
                AuditLogQuery {
                    workspace_id: Some(ws2.id.clone()),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );

    // GLOBAL_ADMIN can see both workspaces and filter by source/queue.
    let all_page = ctx
        .audit_logs
        .list(&global_admin.id, AuditLogQuery::default())
        .await
        .unwrap();
    assert_eq!(all_page.total, 2);

    let filtered = ctx
        .audit_logs
        .list(
            &global_admin.id,
            AuditLogQuery {
                queue_name: Some("pay".into()),
                source: Some("desktop".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].action, "queue.pause");

    // Pagination check.
    let paged = ctx
        .audit_logs
        .list(
            &global_admin.id,
            AuditLogQuery {
                limit: Some(1),
                offset: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(paged.total, 2);
    assert_eq!(paged.items.len(), 1);

    // Workspace ADMIN clearing ws1 leaves ws2 intact.
    let deleted_ws1 = ctx
        .audit_logs
        .clear(&ws_admin.id, Some(ws1.id.clone()))
        .await
        .unwrap();
    assert_eq!(deleted_ws1, 1);

    let remaining = ctx
        .audit_logs
        .list(&global_admin.id, AuditLogQuery::default())
        .await
        .unwrap();
    assert_eq!(remaining.total, 1);
    assert_eq!(
        remaining.items[0].workspace_id.as_deref(),
        Some(ws2.id.as_str())
    );
}
