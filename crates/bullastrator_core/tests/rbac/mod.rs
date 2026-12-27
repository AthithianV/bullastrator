//! Negative RBAC matrix: every role tried against the resources it must not reach.
//!
//! The 23 Dec 2026 security review noted that the role model is rich — global role,
//! workspace role, connection role with folder/queue scopes, and explicit folder and
//! queue roles — but that the tests only ever walked the happy path. A permission check
//! that is quietly dropped in a refactor therefore breaks nothing.
//!
//! These tests sit on the service layer because that is where authorization lives: the
//! HTTP controllers are thin, and the job and queue endpoints all funnel into
//! `ConnectionService::authorize*`. Each case asserts not merely that a call failed, but
//! that it failed *as a refusal* — `denied` rejects an error that came from anywhere
//! other than the permission model, so a test cannot pass because a fixture broke.

use bullastrator_core::models::user::CreateUserRequest;
use bullastrator_core::services::RedisConnection;
use bullastrator_core::services::queue::QueueService;
use bullastrator_storage::models::{
    ConnectionRole, CreateFolder, CreateTab, CreateUserRole, CreateWorkspace,
    CreateWorkspaceMember, UpdateConnection, UpdateFolder, UpdateTab, UpdateWorkspace,
    UpdateWorkspaceMember, WorkspaceRole,
};
use bullastrator_storage::repositories::QueueRepository;

use crate::common::{TestContext, sample_connection, setup};

/// Every message the permission model is allowed to refuse with. Anything else means the
/// call fell over for an unrelated reason and the test proves nothing.
const REFUSALS: &[&str] = &[
    // WorkspacePermissionError
    "You are not a member of this workspace",
    "You do not have access to this connection",
    "You do not have access to this folder",
    "You do not have access to this queue",
    "Insufficient permissions:",
    // Cross-workspace and no-workspace guards
    "Connection does not belong to the active workspace",
    "Active workspace was not found or is inaccessible",
    // Folder and queue guards
    "Queue does not belong to this folder's connection",
    "Editor access to this queue is required",
    // Tabs are scoped to their owner, so someone else's tab simply does not exist
    "Tab not found",
    // Global-admin-only user administration
    "Global Admin role required",
];

#[track_caller]
fn denied<T>(label: &str, result: anyhow::Result<T>) {
    match result {
        Ok(_) => panic!("{label}: expected this to be refused, but it succeeded"),
        Err(error) => {
            let message = error.to_string();
            assert!(
                REFUSALS.iter().any(|refusal| message.contains(refusal)),
                "{label}: refused, but not by the permission model: {message}"
            );
        }
    }
}

#[track_caller]
fn allowed<T>(label: &str, result: anyhow::Result<T>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{label}: expected this to be allowed, but it failed: {error}"),
    }
}

/// A workspace, its connections, folders and queues, and one account per role.
struct Rbac {
    ctx: TestContext,
    /// The workspace everything below lives in.
    ws: String,
    /// A second workspace, so that cross-workspace reach can be tested.
    other_ws: String,

    /// GLOBAL_ADMIN. Active workspace: `ws`.
    global_admin: String,
    /// Workspace ADMIN of `ws`.
    ws_admin: String,
    /// Workspace MEMBER of `ws`; connection EDITOR on `conn` with ALL folder and queue
    /// scopes — the most privileged non-admin there is.
    editor_all: String,
    /// Workspace MEMBER of `ws`; connection VIEWER on `conn` with SELECTED scopes, plus
    /// an explicit VIEWER role on `public_folder` and on `q_public`.
    viewer_scoped: String,
    /// Workspace MEMBER of `ws` with no connection role at all.
    bare_member: String,
    /// Workspace ADMIN of `other_ws` only. Active workspace: `other_ws`.
    outsider: String,
    /// Was a member of `ws` and was removed, but `active_workspace_id` still points at it.
    removed: String,
    /// A registered account that belongs to no workspace.
    stranger: String,

    /// Connection in `ws` that the roles above are granted against.
    conn: String,
    /// A second connection in `ws` that nobody but the admins can reach.
    spare_conn: String,
    /// A connection in `other_ws`.
    other_conn: String,

    public_folder: String,
    secret_folder: String,
    /// Queue ids.
    q_public: String,
    q_secret: String,
}

async fn grant(ctx: &TestContext, user_id: &str, entity_type: &str, entity_id: &str, role: &str) {
    ctx.roles
        .create(CreateUserRole {
            user_id: user_id.to_owned(),
            entity_type: entity_type.to_owned(),
            entity_id: entity_id.to_owned(),
            role: role.to_owned(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
}

async fn grant_connection(
    ctx: &TestContext,
    user_id: &str,
    connection_id: &str,
    role: &str,
    folder_scope: &str,
    queue_scope: &str,
) {
    ctx.roles
        .create(CreateUserRole {
            user_id: user_id.to_owned(),
            entity_type: "CONNECTION".into(),
            entity_id: connection_id.to_owned(),
            role: role.to_owned(),
            folder_scope: Some(folder_scope.to_owned()),
            queue_scope: Some(queue_scope.to_owned()),
        })
        .await
        .unwrap();
}

async fn add_queue(ctx: &TestContext, id: &str, connection_id: &str, name: &str) -> String {
    sqlx::query("INSERT INTO queues (id, connection_id, queue_name) VALUES (?, ?, ?)")
        .bind(id)
        .bind(connection_id)
        .bind(name)
        .execute(&ctx.pool)
        .await
        .unwrap();
    id.to_owned()
}

#[allow(clippy::too_many_lines)]
async fn fixture() -> Rbac {
    let ctx = setup().await;

    // The first account to register bootstraps the instance and is the global admin.
    let global_admin = ctx
        .users
        .register("Global Admin", "ga@example.com", "hash")
        .await
        .unwrap();
    assert_eq!(global_admin.role, "GLOBAL_ADMIN");

    let ws = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Primary".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    let other_ws = ctx
        .workspaces
        .create(
            &global_admin.id,
            CreateWorkspace {
                name: "Secondary".into(),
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

    let mut ids = Vec::new();
    for (name, email) in [
        ("WS Admin", "wsadmin@example.com"),
        ("Editor All", "editor@example.com"),
        ("Viewer Scoped", "viewer@example.com"),
        ("Bare Member", "bare@example.com"),
        ("Outsider", "outsider@example.com"),
        ("Removed", "removed@example.com"),
        ("Stranger", "stranger@example.com"),
    ] {
        let user = ctx.users.register(name, email, "hash").await.unwrap();
        assert_eq!(user.role, "USER", "{email} must not be a global admin");
        ids.push(user.id);
    }
    let (ws_admin, editor_all, viewer_scoped, bare_member, outsider, removed, stranger) = (
        ids[0].clone(),
        ids[1].clone(),
        ids[2].clone(),
        ids[3].clone(),
        ids[4].clone(),
        ids[5].clone(),
        ids[6].clone(),
    );

    grant(&ctx, &ws_admin, "WORKSPACE", &ws.id, "ADMIN").await;
    for member in [&editor_all, &viewer_scoped, &bare_member, &removed] {
        grant(&ctx, member, "WORKSPACE", &ws.id, "MEMBER").await;
    }
    grant(&ctx, &outsider, "WORKSPACE", &other_ws.id, "ADMIN").await;

    for (user, workspace) in [
        (&ws_admin, &ws.id),
        (&editor_all, &ws.id),
        (&viewer_scoped, &ws.id),
        (&bare_member, &ws.id),
        (&removed, &ws.id),
        (&outsider, &other_ws.id),
    ] {
        ctx.workspaces.select(workspace, user).await.unwrap();
    }

    // Connections. The workspace admin owns the two in `ws`; the outsider owns theirs.
    let conn = ctx
        .connections
        .create(&ws_admin, sample_connection("primary-redis"))
        .await
        .unwrap();
    let spare_conn = ctx
        .connections
        .create(&ws_admin, sample_connection("spare-redis"))
        .await
        .unwrap();
    let other_conn = ctx
        .connections
        .create(&outsider, sample_connection("secondary-redis"))
        .await
        .unwrap();

    let public_folder = ctx
        .folders
        .create(
            &ws_admin,
            CreateFolder {
                connection_id: conn.id.clone(),
                user_id: None,
                title: Some("Public".into()),
            },
        )
        .await
        .unwrap();
    let secret_folder = ctx
        .folders
        .create(
            &ws_admin,
            CreateFolder {
                connection_id: conn.id.clone(),
                user_id: None,
                title: Some("Secret".into()),
            },
        )
        .await
        .unwrap();

    let q_public = add_queue(&ctx, "q-public", &conn.id, "public-queue").await;
    let q_secret = add_queue(&ctx, "q-secret", &conn.id, "secret-queue").await;
    ctx.folders
        .toggle_queue(&public_folder.id, &q_public, &ws_admin)
        .await
        .unwrap();
    ctx.folders
        .toggle_queue(&secret_folder.id, &q_secret, &ws_admin)
        .await
        .unwrap();

    // Connection-level grants.
    grant_connection(&ctx, &editor_all, &conn.id, "EDITOR", "ALL", "ALL").await;
    grant_connection(
        &ctx,
        &viewer_scoped,
        &conn.id,
        "VIEWER",
        "SELECTED",
        "SELECTED",
    )
    .await;
    grant(&ctx, &viewer_scoped, "FOLDER", &public_folder.id, "VIEWER").await;
    grant(&ctx, &viewer_scoped, "QUEUE", &q_public, "VIEWER").await;

    // `removed` keeps `ws` as its active workspace but loses its membership.
    ctx.workspaces
        .remove_member(&ws_admin, &removed, &ws.id)
        .await
        .unwrap();

    Rbac {
        ctx,
        ws: ws.id,
        other_ws: other_ws.id,
        global_admin: global_admin.id,
        ws_admin,
        editor_all,
        viewer_scoped,
        bare_member,
        outsider,
        removed,
        stranger,
        conn: conn.id,
        spare_conn: spare_conn.id,
        other_conn: other_conn.id,
        public_folder: public_folder.id,
        secret_folder: secret_folder.id,
        q_public,
        q_secret,
    }
}

/// Nobody outside a workspace may touch anything inside it, whatever their role is
/// elsewhere — including an account whose membership was revoked but whose stored
/// active workspace still points at it.
#[tokio::test]
async fn the_workspace_boundary_holds_against_outsiders() {
    let f = fixture().await;
    let c = &f.ctx.connections;

    for (who, user) in [
        ("admin of another workspace", &f.outsider),
        ("removed member", &f.removed),
        ("account with no workspace", &f.stranger),
    ] {
        denied(
            &format!("{who} reads the connection"),
            c.get(&f.conn, user).await,
        );
        denied(
            &format!("{who} edits the connection"),
            c.update(
                &f.conn,
                user,
                UpdateConnection {
                    name: Some("hijacked".into()),
                    ..Default::default()
                },
            )
            .await,
        );
        denied(
            &format!("{who} deletes the connection"),
            c.delete(&f.conn, user).await,
        );
        denied(
            &format!("{who} authorizes as viewer"),
            c.authorize(&f.conn, user, ConnectionRole::VIEWER).await,
        );
        denied(
            &format!("{who} authorizes as connection admin"),
            c.authorize_admin(&f.conn, user).await,
        );
        denied(
            &format!("{who} loads effective access"),
            c.load_effective_access(&f.conn, user).await,
        );
        denied(
            &format!("{who} reads a folder"),
            f.ctx.folders.get(&f.public_folder, user).await,
        );
        denied(
            &format!("{who} lists folders"),
            f.ctx.folders.list(&f.conn, user).await,
        );
        denied(
            &format!("{who} reads the workspace"),
            f.ctx.workspaces.get(&f.ws, user).await,
        );
        denied(
            &format!("{who} selects the workspace"),
            f.ctx.workspaces.select(&f.ws, user).await,
        );
        denied(
            &format!("{who} lists workspace members"),
            f.ctx.workspaces.list_members(&f.ws, user).await,
        );
        denied(
            &format!("{who} reads the audit log"),
            f.ctx
                .audit_logs
                .list(
                    user,
                    bullastrator_storage::models::AuditLogQuery {
                        workspace_id: Some(f.ws.clone()),
                        ..Default::default()
                    },
                )
                .await,
        );

        // Nor may they see it listed.
        let visible = f.ctx.workspaces.list_for_user(user).await.unwrap();
        assert!(
            !visible.iter().any(|w| w.id == f.ws),
            "{who} must not see the workspace in their own list"
        );
    }

    // The outsider's connection list is their own workspace's, not ours.
    let listed = f.ctx.connections.list(&f.outsider).await.unwrap();
    assert!(listed.iter().all(|item| item.id != f.conn));
    assert!(listed.iter().any(|item| item.id == f.other_conn));

    // And the reverse direction: our workspace admin cannot reach theirs.
    denied(
        "workspace admin reaches into the other workspace's connection",
        f.ctx.connections.get(&f.other_conn, &f.ws_admin).await,
    );
    denied(
        "workspace admin edits the other workspace",
        f.ctx
            .workspaces
            .update(&f.other_ws, &f.ws_admin, UpdateWorkspace::default())
            .await,
    );
}

/// A workspace member with no connection role sees nothing of that connection.
#[tokio::test]
async fn a_member_without_a_connection_role_cannot_reach_the_connection() {
    let f = fixture().await;
    let who = &f.bare_member;
    let c = &f.ctx.connections;

    denied("bare member reads", c.get(&f.conn, who).await);
    denied(
        "bare member authorizes as viewer",
        c.authorize(&f.conn, who, ConnectionRole::VIEWER).await,
    );
    denied(
        "bare member loads effective access",
        c.load_effective_access(&f.conn, who).await,
    );
    denied(
        "bare member lists folders",
        f.ctx.folders.list(&f.conn, who).await,
    );
    denied(
        "bare member reads a folder",
        f.ctx.folders.get(&f.public_folder, who).await,
    );
    denied(
        "bare member authorizes a queue",
        c.authorize_queue(&f.conn, "public-queue", who, ConnectionRole::VIEWER)
            .await,
    );
    denied(
        "bare member creates a connection",
        c.create(who, sample_connection("mine")).await,
    );

    let listed = c.list(who).await.unwrap();
    assert!(
        listed.is_empty(),
        "a member with no connection roles must see no connections, saw {listed:?}",
    );
}

/// A connection VIEWER may read, and nothing more.
#[tokio::test]
async fn a_connection_viewer_cannot_write() {
    let f = fixture().await;
    let who = &f.viewer_scoped;
    let c = &f.ctx.connections;

    // Reading is the whole of it.
    allowed("viewer reads the connection", c.get(&f.conn, who).await);
    allowed(
        "viewer authorizes as viewer",
        c.authorize(&f.conn, who, ConnectionRole::VIEWER).await,
    );

    denied(
        "viewer authorizes as editor",
        c.authorize(&f.conn, who, ConnectionRole::EDITOR).await,
    );
    denied(
        "viewer authorizes as connection admin",
        c.authorize_admin(&f.conn, who).await,
    );
    denied(
        "viewer probes an arbitrary Redis host",
        c.authorize_workspace_admin(who).await,
    );
    denied(
        "viewer edits the connection",
        c.update(
            &f.conn,
            who,
            UpdateConnection {
                name: Some("renamed".into()),
                ..Default::default()
            },
        )
        .await,
    );
    denied(
        "viewer deletes the connection",
        c.delete(&f.conn, who).await,
    );
    denied(
        "viewer creates a folder",
        f.ctx
            .folders
            .create(
                who,
                CreateFolder {
                    connection_id: f.conn.clone(),
                    user_id: None,
                    title: Some("Mine".into()),
                },
            )
            .await,
    );
    denied(
        "viewer renames a folder it can see",
        f.ctx
            .folders
            .update(
                &f.public_folder,
                who,
                UpdateFolder {
                    title: "Renamed".into(),
                },
            )
            .await,
    );
    denied(
        "viewer deletes a folder it can see",
        f.ctx.folders.delete(&f.public_folder, who).await,
    );
    denied(
        "viewer reorders folders",
        f.ctx
            .folders
            .reorder_folders(&f.conn, vec![f.public_folder.clone()], who)
            .await,
    );
    denied(
        "viewer reorders queues in a folder it can see",
        f.ctx
            .folders
            .reorder(&f.public_folder, vec![f.q_public.clone()], who)
            .await,
    );
    denied(
        "viewer moves a queue between folders",
        f.ctx
            .folders
            .toggle_queue(&f.public_folder, &f.q_public, who)
            .await,
    );
    denied(
        "viewer edits a queue it can read",
        c.authorize_queue(&f.conn, "public-queue", who, ConnectionRole::EDITOR)
            .await,
    );

    // The second connection in the same workspace was never granted at all.
    denied(
        "viewer reads a connection it was not granted",
        c.get(&f.spare_conn, who).await,
    );
    let listed = c.list(who).await.unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec![f.conn.as_str()],
        "the viewer must see only the connection they were granted"
    );
}

/// SELECTED scopes mean exactly that: folders and queues outside the grant stay
/// invisible, and the built-in "All Queues" folder must not become a way around it.
#[tokio::test]
async fn selected_scope_does_not_leak_folders_or_queues() {
    let f = fixture().await;
    let who = &f.viewer_scoped;
    let c = &f.ctx.connections;

    allowed(
        "viewer reads the folder it was granted",
        c.authorize_folder(&f.public_folder, &f.conn, who, ConnectionRole::VIEWER)
            .await,
    );
    allowed(
        "viewer reads the queue it was granted",
        c.authorize_queue(&f.conn, "public-queue", who, ConnectionRole::VIEWER)
            .await,
    );

    denied(
        "viewer reaches a folder outside its scope",
        c.authorize_folder(&f.secret_folder, &f.conn, who, ConnectionRole::VIEWER)
            .await,
    );
    denied(
        "viewer reads a folder outside its scope",
        f.ctx.folders.get(&f.secret_folder, who).await,
    );
    denied(
        "viewer reaches a queue outside its scope",
        c.authorize_queue(&f.conn, "secret-queue", who, ConnectionRole::VIEWER)
            .await,
    );
    denied(
        "viewer reaches a queue that is not synced yet",
        c.authorize_queue(&f.conn, "not-synced-yet", who, ConnectionRole::VIEWER)
            .await,
    );
    denied(
        "viewer manages folders",
        c.authorize_folder_management(&f.conn, who).await,
    );

    // The listing is filtered, not merely the direct lookups.
    let folders = f.ctx.folders.list(&f.conn, who).await.unwrap();
    assert!(
        !folders.iter().any(|item| item.folder.id == f.secret_folder),
        "the secret folder must not appear in the viewer's folder list"
    );
    for item in &folders {
        assert!(
            !item.queues.iter().any(|queue| queue.id == f.q_secret),
            "the secret queue must not appear inside folder {} ({})",
            item.folder.title,
            item.folder.id,
        );
    }
    // The All Queues pseudo-folder is visible to anyone with the connection, so it is the
    // most likely place for a scoped queue to leak.
    let all_queues = folders
        .iter()
        .find(|item| item.folder.id == f.conn)
        .expect("the All Queues folder should be visible to a connection viewer");
    assert_eq!(
        all_queues
            .queues
            .iter()
            .map(|queue| queue.id.as_str())
            .collect::<Vec<_>>(),
        vec![f.q_public.as_str()],
        "All Queues must list only the queues the viewer may actually reach"
    );
}

/// A connection EDITOR with ALL scopes is the most privileged non-admin. It may do
/// everything inside the connection and nothing above it.
#[tokio::test]
async fn a_connection_editor_is_not_a_workspace_admin() {
    let f = fixture().await;
    let who = &f.editor_all;
    let c = &f.ctx.connections;

    // Inside the connection, it is unrestricted.
    allowed(
        "editor manages folders",
        c.authorize_folder_management(&f.conn, who).await,
    );
    allowed(
        "editor edits the secret queue",
        c.authorize_queue(&f.conn, "secret-queue", who, ConnectionRole::EDITOR)
            .await,
    );

    // Above it, nothing.
    denied(
        "editor edits the connection record",
        c.update(
            &f.conn,
            who,
            UpdateConnection {
                host: Some("attacker.example.com".into()),
                ..Default::default()
            },
        )
        .await,
    );
    denied(
        "editor deletes the connection",
        c.delete(&f.conn, who).await,
    );
    denied(
        "editor authorizes as connection admin",
        c.authorize_admin(&f.conn, who).await,
    );
    denied(
        "editor probes an arbitrary Redis host",
        c.authorize_workspace_admin(who).await,
    );
    denied(
        "editor creates a connection",
        c.create(who, sample_connection("editors-own")).await,
    );
    denied(
        "editor reaches the connection it was not granted",
        c.get(&f.spare_conn, who).await,
    );
    denied(
        "editor creates a folder on a connection it was not granted",
        f.ctx
            .folders
            .create(
                who,
                CreateFolder {
                    connection_id: f.spare_conn.clone(),
                    user_id: None,
                    title: Some("Wedge".into()),
                },
            )
            .await,
    );
}

/// Workspace administration is closed to members, and workspace creation to everyone
/// but a global admin.
#[tokio::test]
async fn workspace_administration_is_closed_to_members() {
    let f = fixture().await;

    for (who, user) in [
        ("bare member", &f.bare_member),
        ("connection viewer", &f.viewer_scoped),
        ("connection editor", &f.editor_all),
    ] {
        denied(
            &format!("{who} renames the workspace"),
            f.ctx
                .workspaces
                .update(
                    &f.ws,
                    user,
                    UpdateWorkspace {
                        name: Some("Renamed".into()),
                        ..Default::default()
                    },
                )
                .await,
        );
        denied(
            &format!("{who} deletes the workspace"),
            f.ctx.workspaces.delete(&f.ws, user).await,
        );
        denied(
            &format!("{who} lists the members"),
            f.ctx.workspaces.list_members(&f.ws, user).await,
        );
        denied(
            &format!("{who} adds a member"),
            f.ctx
                .workspaces
                .add_member(
                    &f.ws,
                    user,
                    CreateWorkspaceMember {
                        user_id: f.stranger.clone(),
                        workspace_id: f.ws.clone(),
                        role: WorkspaceRole::ADMIN,
                    },
                )
                .await,
        );
        denied(
            &format!("{who} promotes itself to admin"),
            f.ctx
                .workspaces
                .update_member(
                    user,
                    user,
                    &f.ws,
                    UpdateWorkspaceMember {
                        role: Some("ADMIN".into()),
                    },
                )
                .await,
        );
        denied(
            &format!("{who} removes the workspace admin"),
            f.ctx
                .workspaces
                .remove_member(user, &f.ws_admin, &f.ws)
                .await,
        );
        denied(
            &format!("{who} creates a workspace"),
            f.ctx
                .workspaces
                .create(
                    user,
                    CreateWorkspace {
                        name: format!("{who}'s workspace"),
                        color: None,
                        icon: None,
                    },
                )
                .await,
        );
    }

    // Workspace admin is not global admin: it still cannot create a workspace.
    denied(
        "workspace admin creates a workspace",
        f.ctx
            .workspaces
            .create(
                &f.ws_admin,
                CreateWorkspace {
                    name: "Third".into(),
                    color: None,
                    icon: None,
                },
            )
            .await,
    );
}

/// The audit log is a workspace-admin view, and only of that admin's own workspace.
#[tokio::test]
async fn the_audit_log_is_scoped_to_workspace_admins() {
    let f = fixture().await;

    let query = |workspace_id: Option<&str>| bullastrator_storage::models::AuditLogQuery {
        workspace_id: workspace_id.map(str::to_owned),
        ..Default::default()
    };

    for (who, user) in [
        ("bare member", &f.bare_member),
        ("connection viewer", &f.viewer_scoped),
        ("connection editor", &f.editor_all),
    ] {
        denied(
            &format!("{who} reads the audit log"),
            f.ctx.audit_logs.list(user, query(None)).await,
        );
        denied(
            &format!("{who} clears the audit log"),
            f.ctx.audit_logs.clear(user, None).await,
        );
    }

    allowed(
        "workspace admin reads its own audit log",
        f.ctx.audit_logs.list(&f.ws_admin, query(Some(&f.ws))).await,
    );
    denied(
        "workspace admin reads another workspace's audit log",
        f.ctx
            .audit_logs
            .list(&f.ws_admin, query(Some(&f.other_ws)))
            .await,
    );
    denied(
        "workspace admin clears another workspace's audit log",
        f.ctx
            .audit_logs
            .clear(&f.ws_admin, Some(f.other_ws.clone()))
            .await,
    );
    allowed(
        "global admin reads any workspace's audit log",
        f.ctx
            .audit_logs
            .list(&f.global_admin, query(Some(&f.other_ws)))
            .await,
    );
}

/// User administration is global-admin only, workspace admins included.
#[tokio::test]
async fn user_administration_is_global_admin_only() {
    let f = fixture().await;

    for (who, user) in [
        ("workspace admin", &f.ws_admin),
        ("connection editor", &f.editor_all),
        ("bare member", &f.bare_member),
    ] {
        denied(
            &format!("{who} creates an account"),
            f.ctx
                .user_service
                .create_user(
                    user,
                    CreateUserRequest {
                        name: "Smuggled".into(),
                        email: format!("smuggled-{who}@example.com").replace(' ', "-"),
                        role: Some("GLOBAL_ADMIN".into()),
                    },
                )
                .await,
        );
        denied(
            &format!("{who} reissues someone else's setup link"),
            f.ctx
                .user_service
                .reissue_password_setup_token(user, &f.stranger)
                .await,
        );
        denied(
            &format!("{who} promotes itself to global admin"),
            f.ctx
                .user_service
                .update_global_role(user, user, "GLOBAL_ADMIN")
                .await,
        );
    }
}

/// Tabs belong to the account that opened them; nobody else can read or change one.
#[tokio::test]
async fn tabs_are_private_to_the_account_that_opened_them() {
    let f = fixture().await;

    let tab = f
        .ctx
        .tabs
        .create(
            &f.editor_all,
            CreateTab {
                id: "tab-editor".into(),
                connection_id: Some(f.conn.clone()),
                user_id: None,
                title: "Editor's tab".into(),
                params: "{}".into(),
            },
        )
        .await
        .unwrap();

    for (who, user) in [
        ("bare member", &f.bare_member),
        ("workspace admin", &f.ws_admin),
        ("global admin", &f.global_admin),
        ("outsider", &f.outsider),
    ] {
        assert!(
            f.ctx.tabs.get(&tab.id, user).await.unwrap().is_none(),
            "{who} must not be able to read another account's tab"
        );
        denied(
            &format!("{who} renames another account's tab"),
            f.ctx
                .tabs
                .update(
                    &tab.id,
                    user,
                    UpdateTab {
                        title: Some("Hijacked".into()),
                        ..Default::default()
                    },
                )
                .await,
        );
        denied(
            &format!("{who} closes another account's tab"),
            f.ctx.tabs.delete(&tab.id, user).await,
        );
        denied(
            &format!("{who} focuses another account's tab"),
            f.ctx.tabs.set_active(&tab.id, user).await,
        );
        denied(
            &format!("{who} reorders another account's tab"),
            f.ctx.tabs.reorder(user, vec![tab.id.clone()]).await,
        );
        assert!(
            !f.ctx
                .tabs
                .list(user)
                .await
                .unwrap_or_default()
                .iter()
                .any(|item| item.id == tab.id),
            "{who} must not see another account's tab in their list"
        );
    }

    // An account with no workspace has nowhere to open a tab at all.
    denied("stranger lists tabs", f.ctx.tabs.list(&f.stranger).await);
    denied(
        "stranger opens a tab",
        f.ctx
            .tabs
            .create(
                &f.stranger,
                CreateTab {
                    id: "tab-stranger".into(),
                    connection_id: None,
                    user_id: None,
                    title: "Nowhere".into(),
                    params: "{}".into(),
                },
            )
            .await,
    );
}

/// The queue endpoints authorize before they reach Redis. The service here points at a
/// port with nothing behind it: any call that gets as far as Redis would fail with a
/// connection error, which `denied` rejects, so these cases prove the check runs first.
#[tokio::test]
async fn queue_operations_refuse_before_they_reach_redis() {
    let f = fixture().await;

    let pool = deadpool_redis::Config::from_url("redis://127.0.0.1:1/")
        .create_pool(Some(deadpool_redis::Runtime::Tokio1))
        .expect("a lazy pool pointing at a closed port");
    let redis = RedisConnection::new(pool, f.conn.clone(), "bull");
    let queues = QueueService::new(
        redis,
        QueueRepository::new(f.ctx.pool.clone()),
        f.ctx.connections.clone(),
    );

    // Syncing queues rewrites the connection's queue list, so it needs workspace admin.
    for (who, user) in [
        ("bare member", &f.bare_member),
        ("connection viewer", &f.viewer_scoped),
        ("connection editor", &f.editor_all),
        ("outsider", &f.outsider),
        ("stranger", &f.stranger),
    ] {
        denied(
            &format!("{who} syncs queues"),
            queues.sync_queues(user).await,
        );
    }

    // Pausing a queue needs EDITOR on that queue.
    denied(
        "connection viewer pauses the queue it can read",
        queues
            .pause_queue_service("public-queue", true, &f.viewer_scoped)
            .await,
    );
    denied(
        "connection viewer pauses a queue outside its scope",
        queues
            .pause_queue_service("secret-queue", true, &f.viewer_scoped)
            .await,
    );
    denied(
        "bare member pauses a queue",
        queues
            .pause_queue_service("public-queue", true, &f.bare_member)
            .await,
    );
    denied(
        "outsider pauses a queue",
        queues
            .pause_queue_service("public-queue", true, &f.outsider)
            .await,
    );

    // Reading queue details and metrics needs VIEWER on that queue.
    denied(
        "connection viewer reads details of a queue outside its scope",
        queues
            .get_queue_details_service("secret-queue", &f.viewer_scoped)
            .await,
    );
    denied(
        "connection viewer reads metrics of a queue outside its scope",
        queues
            .get_queue_metrics_service("secret-queue", 60, &f.viewer_scoped)
            .await,
    );
    denied(
        "connection viewer reads workers of a queue outside its scope",
        queues
            .get_queue_workers_service("secret-queue", &f.viewer_scoped)
            .await,
    );

    // The queue listing is filtered to what the caller may reach.
    let listed = queues.list_queues(&f.viewer_scoped).await.unwrap();
    assert_eq!(
        listed.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(),
        vec![f.q_public.as_str()],
        "the scoped viewer must see only the queue they were granted"
    );
    denied(
        "bare member lists queues",
        queues.list_queues(&f.bare_member).await,
    );
    denied(
        "outsider lists queues",
        queues.list_queues(&f.outsider).await,
    );
}
