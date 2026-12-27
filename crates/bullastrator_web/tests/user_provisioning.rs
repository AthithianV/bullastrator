//! HTTP-level cover for closing open registration (23 Dec 2026 security review).
//!
//! Self-service registration now only bootstraps the first account. Every later account
//! is created by a global admin, who hands over a single-use password setup link.

mod common;

use axum::http::StatusCode;

use common::{send, test_app};

#[tokio::test]
async fn registration_bootstraps_one_admin_and_then_only_admins_create_accounts() {
    let (app, _temp_db) = test_app("user_provisioning").await;

    // Before anything exists, the sign-in screen is told registration is available.
    let status = send(&app, "GET", "/auth/register", None, None).await;
    assert_eq!(status.status, StatusCode::OK);
    assert_eq!(status.body["open"], serde_json::json!(true));

    // The first registration succeeds and becomes global admin.
    let bootstrap = send(
        &app,
        "POST",
        "/auth/register",
        Some(serde_json::json!({
            "name": "First Admin",
            "email": "admin@example.com",
            "password": "bootstrap-password",
        })),
        None,
    )
    .await;
    assert_eq!(bootstrap.status, StatusCode::OK);
    assert_eq!(bootstrap.body["user"]["role"], "GLOBAL_ADMIN");
    let admin_session = bootstrap.session.expect("register should set a session");

    // Registration is now closed to everyone else.
    let status = send(&app, "GET", "/auth/register", None, None).await;
    assert_eq!(status.body["open"], serde_json::json!(false));
    let rejected = send(
        &app,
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
    assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
    assert!(
        rejected.body["error"]
            .as_str()
            .unwrap_or_default()
            .contains("Registration is closed"),
        "unexpected error: {:?}",
        rejected.body
    );

    // Creating accounts needs a signed-in global admin.
    let anonymous = send(
        &app,
        "POST",
        "/users",
        Some(serde_json::json!({ "name": "Nope", "email": "nope@example.com" })),
        None,
    )
    .await;
    assert_eq!(
        anonymous.status,
        StatusCode::UNAUTHORIZED,
        "an anonymous caller must not reach the create-user route"
    );

    let created = send(
        &app,
        "POST",
        "/users",
        Some(serde_json::json!({
            "name": "New Teammate",
            "email": "teammate@example.com",
        })),
        Some(&admin_session),
    )
    .await;
    assert_eq!(created.status, StatusCode::OK);
    assert_eq!(created.body["user"]["role"], "USER");
    let setup_token = created.body["setupToken"]
        .as_str()
        .expect("the grant should carry a setup token")
        .to_owned();

    // The new account cannot sign in until the link is redeemed.
    let too_early = send(
        &app,
        "POST",
        "/auth/login",
        Some(serde_json::json!({
            "email": "teammate@example.com",
            "password": "bootstrap-password",
        })),
        None,
    )
    .await;
    assert_eq!(too_early.status, StatusCode::BAD_REQUEST);

    // Redeeming the link sets the password and signs them in.
    let redeemed = send(
        &app,
        "POST",
        "/auth/set-password",
        Some(serde_json::json!({
            "token": setup_token,
            "password": "a-proper-password",
        })),
        None,
    )
    .await;
    assert_eq!(redeemed.status, StatusCode::OK);
    assert_eq!(redeemed.body["user"]["email"], "teammate@example.com");
    let member_session = redeemed
        .session
        .expect("setting a password should sign the user in");
    assert!(member_session.starts_with("session="));

    let signed_in = send(
        &app,
        "POST",
        "/auth/login",
        Some(serde_json::json!({
            "email": "teammate@example.com",
            "password": "a-proper-password",
        })),
        None,
    )
    .await;
    assert_eq!(signed_in.status, StatusCode::OK);

    // The token is spent.
    let replayed = send(
        &app,
        "POST",
        "/auth/set-password",
        Some(serde_json::json!({
            "token": setup_token,
            "password": "another-password",
        })),
        None,
    )
    .await;
    assert_eq!(replayed.status, StatusCode::BAD_REQUEST);

    // A plain member cannot create accounts, even though they are signed in.
    let escalation = send(
        &app,
        "POST",
        "/users",
        Some(serde_json::json!({ "name": "Nope", "email": "nope@example.com" })),
        Some(&member_session),
    )
    .await;
    assert_ne!(
        escalation.status,
        StatusCode::OK,
        "a non-admin must not be able to create accounts"
    );
}
