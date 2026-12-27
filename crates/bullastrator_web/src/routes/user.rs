use crate::controller;
use axum::{
    Router,
    routing::{get, patch, post},
};
use bullastrator_core::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/auth/register",
            get(controller::user::registration_status).post(controller::user::register),
        )
        .route("/auth/login", post(controller::user::login))
        .route("/auth/logout", post(controller::user::logout))
        .route("/auth/set-password", post(controller::user::set_password))
}

pub fn global_admin_user_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/users",
            get(controller::user::list_users).post(controller::user::create_user),
        )
        .route(
            "/users/{user_id}/setup-token",
            post(controller::user::reissue_password_setup_token),
        )
        .route(
            "/users/{user_id}/role",
            patch(controller::user::update_user_global_role),
        )
        .route(
            "/roles",
            get(controller::user::list_roles).post(controller::user::create_role),
        )
        .route("/roles/options", get(controller::user::role_options))
        .route(
            "/roles/{role_id}",
            get(controller::user::get_role)
                .patch(controller::user::update_role)
                .delete(controller::user::delete_role),
        )
}
