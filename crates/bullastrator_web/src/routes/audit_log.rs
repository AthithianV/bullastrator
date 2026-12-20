use crate::controller;
use axum::{Router, routing::get};
use bullastrator_core::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/audit-logs",
        get(controller::audit_log::list_audit_logs).delete(controller::audit_log::clear_audit_logs),
    )
}
