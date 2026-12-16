use crate::state::AppState;
use crate::ws::ws_handler;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::CorsLayer;

async fn health_handler() -> Json<Value> {
    Json(json!({ "status": "ok", "service": "orator-server" }))
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/ws", get(ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
