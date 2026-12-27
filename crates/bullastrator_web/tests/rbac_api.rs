//! The negative RBAC matrix at the HTTP layer.
//!
//! `crates/bullastrator_core/tests/rbac/mod.rs` covers the service layer, where the
//! permission model lives. This file covers the wiring above it, which the 23 Dec 2026
//! review singled out as untested: that the routes are mounted behind the middleware
//! they are supposed to be behind, that an anonymous caller is turned away before any
//! handler runs, and that a signed-in account cannot reach another workspace's
//! resources by asking for them by id.
//!
//! Note on status codes: no session is 401 (auth middleware), and a refusal is 403 —
//! either from the global-admin middleware or from `ApiError`, which answers 403 when
//! a `WorkspacePermissionError` appears anywhere in the error chain and 400 otherwise.
//! `refusals_are_forbidden_and_bad_input_is_not` pins that distinction.

mod common;

use axum::Router;
use axum::http::StatusCode;

use common::{Reply, send, test_app};

/// Every refusal the permission model is allowed to answer with. A denial carrying any
/// other message means the request failed for an unrelated reason.
///
/// All of these are `WorkspacePermissionError`, which is what earns them a 403. "Active
/// workspace was not found or is inaccessible" is deliberately absent: it is a plain
/// `anyhow` context and stays a 400, because a fresh account that has not been added to
/// a workspace yet hits it too, and that is a precondition, not a refusal.
const REFUSALS: &[&str] = &[
    "You are not a member of this workspace",
    "You do not have access to this connection",
    "You do not have access to this folder",
    "You do not have access to this queue",
    "Insufficient permissions:",
    "Connection does not belong to the active workspace",
    "Global Admin role required",
];

#[track_caller]
fn refused(label: &str, reply: &Reply) {
    assert_eq!(
        reply.status,
        StatusCode::FORBIDDEN,
        "{label}: expected a 403 refusal, got {} with {:?}",
        reply.status,
        reply.body
    );
    let message = reply.error();
    assert!(
        REFUSALS.iter().any(|refusal| message.contains(refusal)),
        "{label}: refused, but not by the permission model: {message:?}"
    );
}

struct Actors {
    app: Router,
    _db: common::TempDb,
    /// Global admin, active workspace `ws_a`.
    admin: String,
    /// Workspace ADMIN of `ws_b` and of nothing in `ws_a`.
    other_admin: String,
    /// Workspace MEMBER of `ws_a` with no connection roles.
    member: String,
    ws_a: String,
    ws_b: String,
    conn_a: String,
    conn_b: String,
}

fn connection_body(name: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "host": "127.0.0.1",
        "port": 6379,
        "db": 0,
        "bullmqPrefix": "bull",
        "isTlsEnabled": false,
    })
}

/// Create an account through the admin API and redeem its setup link, returning the
/// new account's id and session cookie.
async fn provision(app: &Router, admin: &str, name: &str, email: &str) -> (String, String) {
    let created = send(
        app,
        "POST",
        "/users",
        Some(serde_json::json!({ "name": name, "email": email })),
        Some(admin),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK, "{:?}", created.body);
    let user_id = created.body["user"]["id"]
        .as_str()
        .expect("the grant should carry the new user")
        .to_owned();
    let token = created.body["setupToken"]
        .as_str()
        .expect("the grant should carry a setup token")
        .to_owned();

    let redeemed = send(
        app,
        "POST",
        "/auth/set-password",
        Some(serde_json::json!({ "token": token, "password": "a-proper-password" })),
        None,
    )
    .await;
    assert_eq!(redeemed.status, StatusCode::OK, "{:?}", redeemed.body);
    let session = redeemed
        .session
        .expect("redeeming a setup link should sign the user in");
    (user_id, session)
}

async fn actors() -> Actors {
    let (app, _db) = test_app("rbac_api").await;

    let bootstrap = send(
        &app,
        "POST",
        "/auth/register",
        Some(serde_json::json!({
            "name": "Global Admin",
            "email": "ga@example.com",
            "password": "bootstrap-password",
        })),
        None,
    )
    .await;
    assert_eq!(bootstrap.status, StatusCode::OK, "{:?}", bootstrap.body);
    let admin = bootstrap.session.expect("register should set a session");

    let mut workspaces = Vec::new();
    for name in ["Primary", "Secondary"] {
        let created = send(
            &app,
            "POST",
            "/workspaces",
            Some(serde_json::json!({ "name": name })),
            Some(&admin),
        )
        .await;
        assert_eq!(created.status, StatusCode::OK, "{:?}", created.body);
        workspaces.push(created.body["id"].as_str().unwrap().to_owned());
    }
    let (ws_a, ws_b) = (workspaces[0].clone(), workspaces[1].clone());

    let (other_admin_id, other_admin) =
        provision(&app, &admin, "Other Admin", "other@example.com").await;
    let (member_id, member) = provision(&app, &admin, "Plain Member", "member@example.com").await;

    // Workspace membership. The member-management routes sit under /connections/{id},
    // but the id is a workspace id — the path is named for the UI, not the resource.
    for (workspace, user, role) in [
        (&ws_b, &other_admin_id, "ADMIN"),
        (&ws_a, &member_id, "MEMBER"),
    ] {
        let added = send(
            &app,
            "POST",
            &format!("/connections/{workspace}/members"),
            Some(serde_json::json!({ "userId": user, "role": role })),
            Some(&admin),
        )
        .await;
        assert_eq!(added.status, StatusCode::OK, "{:?}", added.body);
    }

    // Active workspaces.
    for (session, workspace) in [(&admin, &ws_a), (&other_admin, &ws_b), (&member, &ws_a)] {
        let selected = send(
            &app,
            "POST",
            &format!("/workspaces/{workspace}/select"),
            None,
            Some(session),
        )
        .await;
        assert_eq!(selected.status, StatusCode::OK, "{:?}", selected.body);
    }

    // One connection in each workspace.
    let created_a = send(
        &app,
        "POST",
        "/connections",
        Some(connection_body("primary-redis")),
        Some(&admin),
    )
    .await;
    assert_eq!(created_a.status, StatusCode::OK, "{:?}", created_a.body);
    let created_b = send(
        &app,
        "POST",
        "/connections",
        Some(connection_body("secondary-redis")),
        Some(&other_admin),
    )
    .await;
    assert_eq!(created_b.status, StatusCode::OK, "{:?}", created_b.body);

    Actors {
        app,
        _db,
        admin,
        other_admin,
        member,
        ws_a,
        ws_b,
        conn_a: created_a.body["id"].as_str().unwrap().to_owned(),
        conn_b: created_b.body["id"].as_str().unwrap().to_owned(),
    }
}

/// Nothing behind the auth middleware answers without a session, whatever it is asked.
#[tokio::test]
async fn anonymous_callers_reach_no_protected_route() {
    let a = actors().await;

    let protected: &[(&str, String)] = &[
        ("GET", "/auth/session".into()),
        ("GET", "/workspaces".into()),
        ("POST", "/workspaces".into()),
        ("GET", "/workspaces/active".into()),
        ("GET", format!("/workspaces/{}", a.ws_a)),
        ("PATCH", format!("/workspaces/{}", a.ws_a)),
        ("DELETE", format!("/workspaces/{}", a.ws_a)),
        ("POST", format!("/workspaces/{}/select", a.ws_a)),
        ("GET", format!("/connections/{}/members", a.ws_a)),
        ("POST", format!("/connections/{}/members", a.ws_a)),
        ("GET", "/connections".into()),
        ("POST", "/connections".into()),
        ("GET", "/connections/queues/list".into()),
        ("GET", format!("/connections/{}", a.conn_a)),
        ("PATCH", format!("/connections/{}", a.conn_a)),
        ("DELETE", format!("/connections/{}", a.conn_a)),
        ("POST", "/connections/redis/test".into()),
        ("POST", "/connections/redis/version".into()),
        ("GET", format!("/connections/{}/redis/health", a.conn_a)),
        ("POST", "/folders".into()),
        ("GET", format!("/folders/connection/{}", a.conn_a)),
        ("GET", format!("/queues/sync/{}", a.conn_a)),
        ("GET", format!("/queues/{}/orders", a.conn_a)),
        ("POST", format!("/queues/{}/orders/pause", a.conn_a)),
        (
            "GET",
            format!("/connections/{}/queues/orders/jobs?status=failed", a.conn_a),
        ),
        (
            "POST",
            format!("/connections/{}/queues/orders/jobs/counts", a.conn_a),
        ),
        (
            "POST",
            format!("/connections/{}/queues/orders/jobs/delete-state", a.conn_a),
        ),
        ("GET", "/audit-logs".into()),
        ("DELETE", "/audit-logs".into()),
        ("GET", "/users".into()),
        ("POST", "/users".into()),
    ];

    for (method, path) in protected {
        let reply = send(&a.app, method, path, Some(serde_json::json!({})), None).await;
        assert_eq!(
            reply.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path} answered an anonymous caller with {} {:?}",
            reply.status,
            reply.body
        );
    }

    // The public surface is exactly the health check and the auth endpoints.
    let health = send(&a.app, "GET", "/health", None, None).await;
    assert_eq!(health.status, StatusCode::OK);
}

/// The global-admin middleware guards workspace creation and user administration, and
/// a workspace admin is not a global admin.
#[tokio::test]
async fn global_admin_routes_turn_away_everyone_else() {
    let a = actors().await;

    let admin_only: &[(&str, String, serde_json::Value)] = &[
        (
            "POST",
            "/workspaces".into(),
            serde_json::json!({ "name": "Smuggled" }),
        ),
        ("GET", "/users".into(), serde_json::Value::Null),
        (
            "POST",
            "/users".into(),
            serde_json::json!({ "name": "Smuggled", "email": "smuggled@example.com" }),
        ),
    ];

    for (who, session) in [
        ("workspace admin of another workspace", &a.other_admin),
        ("plain workspace member", &a.member),
    ] {
        for (method, path, body) in admin_only {
            let reply = send(&a.app, method, path, Some(body.clone()), Some(session)).await;
            assert_eq!(
                reply.status,
                StatusCode::FORBIDDEN,
                "{who} reached {method} {path}: {} {:?}",
                reply.status,
                reply.body
            );
        }
    }

    // The global admin still gets through.
    let listed = send(&a.app, "GET", "/users", None, Some(&a.admin)).await;
    assert_eq!(listed.status, StatusCode::OK);
}

/// Asking for another workspace's resources by id gets a refusal, not the resource.
#[tokio::test]
async fn one_workspace_cannot_be_reached_from_another() {
    let a = actors().await;
    let who = &a.other_admin; // ADMIN of ws_b, nothing in ws_a

    let cross: &[(&str, String, serde_json::Value)] = &[
        (
            "GET",
            format!("/connections/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "PATCH",
            format!("/connections/{}", a.conn_a),
            serde_json::json!({ "name": "hijacked" }),
        ),
        (
            "DELETE",
            format!("/connections/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "GET",
            format!("/connections/{}/redis/health", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "GET",
            format!("/folders/connection/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "POST",
            "/folders".into(),
            serde_json::json!({ "connectionId": a.conn_a, "title": "Wedge" }),
        ),
        (
            "GET",
            format!("/queues/sync/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "GET",
            format!("/queues/{}/orders", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "GET",
            format!("/queues/{}/orders/workers", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "GET",
            format!("/queues/{}/orders/metrics", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "POST",
            format!("/queues/{}/orders/pause", a.conn_a),
            serde_json::json!({ "paused": true }),
        ),
        (
            "GET",
            format!("/connections/{}/queues/orders/jobs?status=failed", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "POST",
            format!("/connections/{}/queues/orders/jobs/counts", a.conn_a),
            serde_json::json!({ "queueNames": ["orders"] }),
        ),
        (
            "POST",
            format!("/connections/{}/queues/orders/jobs/delete-state", a.conn_a),
            serde_json::json!({ "state": "failed", "removeChildren": false }),
        ),
        (
            "GET",
            format!("/workspaces/{}", a.ws_a),
            serde_json::Value::Null,
        ),
        (
            "PATCH",
            format!("/workspaces/{}", a.ws_a),
            serde_json::json!({ "name": "Renamed" }),
        ),
        (
            "DELETE",
            format!("/workspaces/{}", a.ws_a),
            serde_json::Value::Null,
        ),
        (
            "POST",
            format!("/workspaces/{}/select", a.ws_a),
            serde_json::Value::Null,
        ),
        (
            "GET",
            format!("/connections/{}/members", a.ws_a),
            serde_json::Value::Null,
        ),
    ];

    for (method, path, body) in cross {
        let reply = send(&a.app, method, path, Some(body.clone()), Some(who)).await;
        refused(&format!("{method} {path} from the other workspace"), &reply);
    }

    // And the listings stay inside the caller's own workspace.
    let connections = send(&a.app, "GET", "/connections", None, Some(who)).await;
    assert_eq!(connections.status, StatusCode::OK);
    let ids: Vec<&str> = connections.body.as_array().map_or_else(Vec::new, |items| {
        items
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect()
    });
    assert_eq!(ids, vec![a.conn_b.as_str()]);

    let workspaces = send(&a.app, "GET", "/workspaces", None, Some(who)).await;
    assert_eq!(workspaces.status, StatusCode::OK);
    let visible: Vec<&str> = workspaces.body.as_array().map_or_else(Vec::new, |items| {
        items
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect()
    });
    assert_eq!(visible, vec![a.ws_b.as_str()]);
}

/// A workspace member without connection access, and without workspace admin, is
/// refused the connection it can name and every admin-only view.
#[tokio::test]
async fn a_plain_member_is_refused_connections_and_admin_views() {
    let a = actors().await;
    let who = &a.member; // MEMBER of ws_a, no connection roles

    for (label, method, path, body) in [
        (
            "read a connection in its own workspace",
            "GET",
            format!("/connections/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "edit a connection",
            "PATCH",
            format!("/connections/{}", a.conn_a),
            serde_json::json!({ "name": "renamed" }),
        ),
        (
            "delete a connection",
            "DELETE",
            format!("/connections/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "create a connection",
            "POST",
            "/connections".into(),
            connection_body("members-own"),
        ),
        (
            "probe an arbitrary Redis host",
            "POST",
            "/connections/redis/test".into(),
            connection_body("probe"),
        ),
        (
            "read an arbitrary Redis version",
            "POST",
            "/connections/redis/version".into(),
            connection_body("probe"),
        ),
        (
            "list the workspace members",
            "GET",
            format!("/connections/{}/members", a.ws_a),
            serde_json::Value::Null,
        ),
        (
            "add a workspace member",
            "POST",
            format!("/connections/{}/members", a.ws_a),
            serde_json::json!({ "userId": "someone", "role": "ADMIN" }),
        ),
        (
            "rename the workspace",
            "PATCH",
            format!("/workspaces/{}", a.ws_a),
            serde_json::json!({ "name": "Renamed" }),
        ),
        (
            "delete the workspace",
            "DELETE",
            format!("/workspaces/{}", a.ws_a),
            serde_json::Value::Null,
        ),
        (
            "read the audit log",
            "GET",
            "/audit-logs".into(),
            serde_json::Value::Null,
        ),
        (
            "clear the audit log",
            "DELETE",
            "/audit-logs".into(),
            serde_json::Value::Null,
        ),
    ] {
        let reply = send(&a.app, method, &path, Some(body), Some(who)).await;
        refused(&format!("plain member tries to {label}"), &reply);
    }

    // It can see the workspace it belongs to, and no connections inside it.
    let connections = send(&a.app, "GET", "/connections", None, Some(who)).await;
    assert_eq!(connections.status, StatusCode::OK);
    assert_eq!(
        connections.body.as_array().map(Vec::len),
        Some(0),
        "a member with no connection roles must see no connections: {:?}",
        connections.body
    );

    let with_queues = send(&a.app, "GET", "/connections/queues/list", None, Some(who)).await;
    assert_eq!(with_queues.status, StatusCode::OK);
    assert_eq!(with_queues.body.as_array().map(Vec::len), Some(0));
}

/// A refusal is a 403 and a bad request is a 400, and the two do not blur into each
/// other. Without this, the whole file could keep passing if `ApiError` started
/// answering 403 for everything.
#[tokio::test]
async fn refusals_are_forbidden_and_bad_input_is_not() {
    let a = actors().await;

    // Refusals, from `ApiError` rather than from a middleware layer.
    for (label, session, method, path, body) in [
        (
            "a member reading a connection it has no role on",
            &a.member,
            "GET",
            format!("/connections/{}", a.conn_a),
            serde_json::Value::Null,
        ),
        (
            "a member probing an arbitrary Redis host",
            &a.member,
            "POST",
            "/connections/redis/test".into(),
            connection_body("probe"),
        ),
        (
            "an outsider naming another workspace's connection",
            &a.other_admin,
            "GET",
            format!("/connections/{}", a.conn_a),
            serde_json::Value::Null,
        ),
    ] {
        let reply = send(&a.app, method, &path, Some(body), Some(session)).await;
        assert_eq!(
            reply.status,
            StatusCode::FORBIDDEN,
            "{label}: expected 403, got {} with {:?}",
            reply.status,
            reply.body
        );
    }

    // Bad input from a caller who is perfectly entitled to make the request.
    for (label, method, path, body, expected) in [
        (
            "a duplicate connection name",
            "POST",
            "/connections",
            connection_body("primary-redis"),
            "already exists",
        ),
        (
            "an email that is not an email",
            "POST",
            "/users",
            serde_json::json!({ "name": "No Email", "email": "not-an-email" }),
            "A valid email is required",
        ),
        (
            "an empty name",
            "POST",
            "/users",
            serde_json::json!({ "name": "   ", "email": "blank@example.com" }),
            "Name cannot be empty",
        ),
    ] {
        let reply = send(&a.app, method, path, Some(body), Some(&a.admin)).await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{label}: expected 400, got {} with {:?}",
            reply.status,
            reply.body
        );
        assert!(
            reply.error().contains(expected),
            "{label}: unexpected message {:?}",
            reply.body
        );
    }

    // And the public routes keep answering 400 for a bad request, not 403.
    let closed = send(
        &a.app,
        "POST",
        "/auth/register",
        Some(serde_json::json!({
            "name": "Walk In",
            "email": "walkin@example.com",
            "password": "let-me-in-please",
        })),
        None,
    )
    .await;
    assert_eq!(closed.status, StatusCode::BAD_REQUEST);
    assert!(closed.error().contains("Registration is closed"));
}
