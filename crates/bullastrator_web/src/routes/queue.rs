use crate::controller;
use axum::{
    Router,
    routing::{get, post},
};
use bullastrator_core::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/queues/sync/{connection_id}",
            get(controller::queue::sync_queues),
        )
        .route(
            "/queues/{connection_id}/{queue_name}",
            get(controller::queue::queue_details),
        )
        .route(
            "/queues/{connection_id}/{queue_name}/workers",
            get(controller::queue::queue_workers),
        )
        .route(
            "/queues/{connection_id}/{queue_name}/metrics",
            get(controller::queue::queue_metrics),
        )
        .route(
            "/queues/{connection_id}/{queue_name}/pause",
            post(controller::queue::pause_queue),
        )
        .route(
            "/queues/{connection_id}/{queue_name}/obliterate",
            post(controller::queue::obliterate_queue),
        )
}
