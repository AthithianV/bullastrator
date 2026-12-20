pub(crate) mod audit_log;
pub(crate) mod connection;
pub(crate) mod folder;
pub(crate) mod job;
pub(crate) mod queue;
pub(crate) mod tab;
pub(crate) mod user;
pub(crate) mod workspace;

use axum::{
    Router,
    middleware::{self},
    routing::get,
};
use bullastrator_core::state::AppState;

use crate::{
    controller,
    middleware::{auth_middleware, global_admin_middleware},
};

pub fn router(state: AppState) -> Router {
    let public_routes = Router::new()
        .route("/health", get(controller::health))
        .merge(user::routes());

    let resource_routes = Router::new()
        .merge(connection::routes())
        .merge(folder::routes())
        .merge(queue::routes())
        .merge(tab::routes())
        .merge(job::routes())
        .merge(audit_log::routes());

    let protected_routes = Router::new()
        .merge(workspace::routes(state.clone()))
        .merge(resource_routes)
        .merge(
            user::global_admin_user_routes().layer(middleware::from_fn_with_state(
                state.clone(),
                global_admin_middleware,
            )),
        )
        .route("/auth/session", get(controller::user::session))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    public_routes.merge(protected_routes).with_state(state)
}
