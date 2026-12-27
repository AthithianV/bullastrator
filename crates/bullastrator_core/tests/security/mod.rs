//! Regression tests for the three vulnerabilities found in the 23 Dec 2026 security
//! review of commit 27b2284.
//!
//! 1. Credential exposure — a connection's host/port/TLS could be repointed while the
//!    stored Redis password was kept and then replayed to the new target.
//! 2. Authorization bypass — `toggle_queue` only checked the caller's role on the folder,
//!    so folder edit access could be turned into queue edit access.
//! 3. Missing authorization — the Redis probe endpoints took any logged-in account.

use bullastrator_core::models::user::{CreateUserRequest, LoginRequest, RegisterRequest};
use bullastrator_storage::models::{
    ConnectionRole, CreateConnection, CreateFolder, CreateUserRole, CreateWorkspace,
    UpdateConnection,
};

use crate::common::setup;

fn connection_with_password(name: &str) -> CreateConnection {
    CreateConnection {
        name: name.to_string(),
        host: "redis.internal".to_string(),
        port: 6379,
        username: None,
        password: Some("super-secret".to_string()),
        db: Some(0),
        bullmq_prefix: Some("bull".to_string()),
        color: None,
        label: None,
        is_tls_enabled: true,
    }
}

async fn stored_password(pool: &sqlx::SqlitePool, connection_id: &str) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>("SELECT password FROM connections WHERE id = ?")
        .bind(connection_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Vuln 1: retargeting a connection must not silently carry the saved password along.
#[tokio::test]
async fn repointing_a_connection_requires_the_password_to_be_supplied_again() {
    let ctx = setup().await;

    let admin = ctx
        .users
        .register("Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let ws = ctx
        .workspaces
        .create(
            &admin.id,
            CreateWorkspace {
                name: "Secrets WS".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();
    let conn = ctx
        .connections
        .create(&admin.id, connection_with_password("redis-prod"))
        .await
        .unwrap();

    let original = stored_password(&ctx.pool, &conn.id).await;
    assert!(original.is_some(), "the password should have been stored");

    // Changing the host without re-supplying the password is rejected.
    let error = ctx
        .connections
        .update(
            &conn.id,
            &admin.id,
            UpdateConnection {
                host: Some("attacker.example.com".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("Re-enter the Redis password"),
        "unexpected error: {error}"
    );

    // Same for the port and for turning TLS off.
    assert!(
        ctx.connections
            .update(
                &conn.id,
                &admin.id,
                UpdateConnection {
                    port: Some(16379),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );
    assert!(
        ctx.connections
            .update(
                &conn.id,
                &admin.id,
                UpdateConnection {
                    is_tls_enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .is_err()
    );

    // None of the rejected attempts changed anything.
    assert_eq!(stored_password(&ctx.pool, &conn.id).await, original);
    let details = ctx
        .connections
        .get(&conn.id, &admin.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(details.host, "redis.internal");
    assert_eq!(details.port, 6379);
    assert!(details.is_tls_enabled);

    // Edits that leave the endpoint alone still work without a password.
    ctx.connections
        .update(
            &conn.id,
            &admin.id,
            UpdateConnection {
                name: Some("redis-prod-renamed".into()),
                host: Some("redis.internal".into()),
                port: Some(6379),
                is_tls_enabled: Some(true),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(stored_password(&ctx.pool, &conn.id).await, original);

    // Supplying a new password alongside the new host is allowed, and the stored secret
    // is the new one rather than the old one.
    ctx.connections
        .update(
            &conn.id,
            &admin.id,
            UpdateConnection {
                host: Some("redis-staging.internal".into()),
                password: Some("a-different-secret".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let rotated = stored_password(&ctx.pool, &conn.id).await;
    assert!(rotated.is_some());
    assert_ne!(rotated, original);
}

/// Vuln 1, defence in depth: even if a caller reaches the repository directly, a
/// retargeted connection must not keep a password it was not given.
#[tokio::test]
async fn repository_clears_the_password_when_the_endpoint_moves_without_one() {
    let ctx = setup().await;

    let admin = ctx
        .users
        .register("Admin", "admin@example.com", "hash")
        .await
        .unwrap();
    let ws = ctx
        .workspaces
        .create(
            &admin.id,
            CreateWorkspace {
                name: "Secrets WS".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();
    let conn = ctx
        .connections
        .create(&admin.id, connection_with_password("redis-prod"))
        .await
        .unwrap();
    assert!(stored_password(&ctx.pool, &conn.id).await.is_some());

    let repository =
        bullastrator_storage::repositories::ConnectionRepository::new(ctx.pool.clone());
    repository
        .update(
            &conn.id,
            UpdateConnection {
                host: Some("attacker.example.com".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(
        stored_password(&ctx.pool, &conn.id).await,
        None,
        "the saved password must not follow the connection to a new host"
    );
}

/// Vuln 2: folder edit access must not be convertible into queue edit access.
#[tokio::test]
async fn folder_editor_cannot_grant_itself_queue_access_by_toggling_membership() {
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
                name: "Folders WS".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();
    let conn = ctx
        .connections
        .create(&admin.id, connection_with_password("redis-folders"))
        .await
        .unwrap();
    let other_conn = ctx
        .connections
        .create(&admin.id, connection_with_password("redis-other"))
        .await
        .unwrap();

    let billing = ctx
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

    for (id, connection_id, name) in [
        ("q-bill-1", &conn.id, "billing-invoices"),
        ("q-payouts", &conn.id, "payouts"),
        ("q-foreign", &other_conn.id, "foreign-queue"),
    ] {
        sqlx::query("INSERT INTO queues (id, connection_id, queue_name) VALUES (?, ?, ?)")
            .bind(id)
            .bind(connection_id)
            .bind(name)
            .execute(&ctx.pool)
            .await
            .unwrap();
    }
    ctx.folders
        .toggle_queue(&billing.id, "q-bill-1", &admin.id)
        .await
        .unwrap();

    // The member sees the whole connection but only edits the Billing folder.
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
    ctx.roles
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
    ctx.roles
        .create(CreateUserRole {
            user_id: member.id.clone(),
            entity_type: "FOLDER".into(),
            entity_id: billing.id.clone(),
            role: "EDITOR".into(),
            folder_scope: None,
            queue_scope: None,
        })
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &member.id).await.unwrap();

    // Sanity: the member edits the folder and the queue already inside it.
    ctx.connections
        .authorize_folder(&billing.id, &conn.id, &member.id, ConnectionRole::EDITOR)
        .await
        .unwrap();
    ctx.connections
        .authorize_queue(
            &conn.id,
            "billing-invoices",
            &member.id,
            ConnectionRole::EDITOR,
        )
        .await
        .unwrap();

    // The escalation: pulling a queue the member cannot edit into the folder they can.
    let error = ctx
        .folders
        .toggle_queue(&billing.id, "q-payouts", &member.id)
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("queue"),
        "unexpected error: {error}"
    );
    assert!(
        ctx.connections
            .authorize_queue(&conn.id, "payouts", &member.id, ConnectionRole::EDITOR)
            .await
            .is_err(),
        "the member must still not be able to edit the payouts queue"
    );

    // A queue from another connection cannot be pulled in either.
    assert!(
        ctx.folders
            .toggle_queue(&billing.id, "q-foreign", &member.id)
            .await
            .is_err()
    );

    // Revoked access must not be restorable: once the admin removes the queue the member
    // loses it, and the member cannot put it back.
    ctx.folders
        .toggle_queue(&billing.id, "q-bill-1", &admin.id)
        .await
        .unwrap();
    assert!(
        ctx.folders
            .toggle_queue(&billing.id, "q-bill-1", &member.id)
            .await
            .is_err()
    );

    // Workspace admins are unaffected.
    ctx.folders
        .toggle_queue(&billing.id, "q-payouts", &admin.id)
        .await
        .unwrap();
}

/// Vuln 3: probing an arbitrary Redis host needs workspace admin, like creating a
/// connection does, rather than merely a registered account.
#[tokio::test]
async fn probing_an_arbitrary_redis_host_requires_workspace_admin() {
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
    let outsider = ctx
        .users
        .register("Outsider", "outsider@example.com", "hash")
        .await
        .unwrap();

    let ws = ctx
        .workspaces
        .create(
            &admin.id,
            CreateWorkspace {
                name: "Probe WS".into(),
                color: None,
                icon: None,
            },
        )
        .await
        .unwrap();
    ctx.workspaces.select(&ws.id, &admin.id).await.unwrap();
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
    ctx.workspaces.select(&ws.id, &member.id).await.unwrap();

    ctx.connections
        .authorize_workspace_admin(&admin.id)
        .await
        .unwrap();
    assert!(
        ctx.connections
            .authorize_workspace_admin(&member.id)
            .await
            .is_err(),
        "a workspace member must not be able to probe arbitrary hosts"
    );
    assert!(
        ctx.connections
            .authorize_workspace_admin(&outsider.id)
            .await
            .is_err(),
        "an account with no workspace must not be able to probe arbitrary hosts"
    );
}

/// Open registration (review blocker): anyone who could reach the server could create an
/// account. Registration now only serves to bootstrap the very first account, and every
/// later account is created by a global admin, who hands over a single-use setup link.
#[tokio::test]
async fn registration_closes_after_the_first_account_and_admins_create_the_rest() {
    let ctx = setup().await;

    // The first account bootstraps itself and becomes global admin.
    let bootstrap = ctx
        .user_service
        .register(RegisterRequest {
            name: "First Admin".into(),
            email: "admin@example.com".into(),
            password: "bootstrap-password".into(),
        })
        .await
        .unwrap();
    assert_eq!(bootstrap.user.role, "GLOBAL_ADMIN");
    assert!(
        !ctx.user_service.registration_is_open().await.unwrap(),
        "registration must close once an account exists"
    );

    // Everyone after that is turned away.
    let error = ctx
        .user_service
        .register(RegisterRequest {
            name: "Walk In".into(),
            email: "walkin@example.com".into(),
            password: "let-me-in-please".into(),
        })
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("Registration is closed"),
        "unexpected error: {error}"
    );
    assert!(
        ctx.users
            .find_by_email("walkin@example.com")
            .await
            .unwrap()
            .is_none(),
        "a rejected registration must not create an account"
    );

    // A non-admin cannot create accounts either.
    let plain_user = ctx
        .users
        .register("Plain User", "plain@example.com", "hash")
        .await
        .unwrap();
    assert_eq!(plain_user.role, "USER");
    assert!(
        ctx.user_service
            .create_user(
                &plain_user.id,
                CreateUserRequest {
                    name: "Smuggled".into(),
                    email: "smuggled@example.com".into(),
                    role: None,
                },
            )
            .await
            .is_err()
    );

    // The global admin creates an account. It has no password yet, so it cannot sign in.
    let grant = ctx
        .user_service
        .create_user(
            &bootstrap.user.id,
            CreateUserRequest {
                name: "New Teammate".into(),
                email: "Teammate@Example.com ".into(),
                role: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(grant.user.email, "teammate@example.com");
    assert_eq!(grant.user.role, "USER");
    assert!(grant.user.password_hash.is_none());
    assert!(
        ctx.user_service
            .login(LoginRequest {
                email: "teammate@example.com".into(),
                password: "anything".into(),
            })
            .await
            .is_err(),
        "an account with no password must not be able to sign in"
    );

    // Redeeming the setup link sets the password and signs them in.
    assert!(
        ctx.user_service
            .set_password_with_token(&grant.setup_token, "short")
            .await
            .is_err(),
        "the password policy still applies when redeeming a setup link"
    );
    let session = ctx
        .user_service
        .set_password_with_token(&grant.setup_token, "a-proper-password")
        .await
        .unwrap();
    assert_eq!(session.user.id, grant.user.id);
    ctx.user_service
        .login(LoginRequest {
            email: "teammate@example.com".into(),
            password: "a-proper-password".into(),
        })
        .await
        .unwrap();

    // The token is single use.
    assert!(
        ctx.user_service
            .set_password_with_token(&grant.setup_token, "another-password")
            .await
            .is_err(),
        "a setup token must not be redeemable twice"
    );

    // An unknown token is refused.
    assert!(
        ctx.user_service
            .set_password_with_token("not-a-real-token", "another-password")
            .await
            .is_err()
    );
}

/// Reissuing a setup link must invalidate the previous one, so a leaked or lost link
/// cannot be redeemed later.
#[tokio::test]
async fn reissuing_a_setup_link_invalidates_the_previous_one() {
    let ctx = setup().await;

    let admin = ctx
        .user_service
        .register(RegisterRequest {
            name: "First Admin".into(),
            email: "admin@example.com".into(),
            password: "bootstrap-password".into(),
        })
        .await
        .unwrap();

    let first = ctx
        .user_service
        .create_user(
            &admin.user.id,
            CreateUserRequest {
                name: "Teammate".into(),
                email: "teammate@example.com".into(),
                role: Some("GLOBAL_ADMIN".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(first.user.role, "GLOBAL_ADMIN");

    let second = ctx
        .user_service
        .reissue_password_setup_token(&admin.user.id, &first.user.id)
        .await
        .unwrap();
    assert_ne!(first.setup_token, second.setup_token);

    assert!(
        ctx.user_service
            .set_password_with_token(&first.setup_token, "a-proper-password")
            .await
            .is_err(),
        "the superseded link must stop working"
    );
    ctx.user_service
        .set_password_with_token(&second.setup_token, "a-proper-password")
        .await
        .unwrap();

    // Only global admins can reissue.
    let plain_user = ctx
        .users
        .register("Plain User", "plain@example.com", "hash")
        .await
        .unwrap();
    assert!(
        ctx.user_service
            .reissue_password_setup_token(&plain_user.id, &first.user.id)
            .await
            .is_err()
    );
}
