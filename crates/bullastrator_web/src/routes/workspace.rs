use crate::{controller, middleware::global_admin_middleware};
use axum::{
    Router, middleware,
    routing::{get, post},
};
use bullastrator_core::state::AppState;

pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route(
            "/workspaces",
            get(controller::workspace::list_for_user).merge(
                post(controller::workspace::create).layer(middleware::from_fn_with_state(
                    state,
                    global_admin_middleware,
                )),
            ),
        )
        .route("/workspaces/active", get(controller::workspace::active))
        .route(
            "/workspaces/{workspace_id}",
            get(controller::workspace::get)
                .patch(controller::workspace::update)
                .delete(controller::workspace::delete),
        )
        .route(
            "/workspaces/{workspace_id}/select",
            post(controller::workspace::select),
        )
        .route(
            "/connections/{connection_id}/members",
            get(controller::workspace::list_members).post(controller::workspace::add_member),
        )
        .route(
            "/connections/{connection_id}/members/{user_id}",
            axum::routing::patch(controller::workspace::update_member)
                .delete(controller::workspace::remove_member),
        )
}
