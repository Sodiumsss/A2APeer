use axum::{Json, Router, extract::State, routing::get};
use serde_json::{Value, json};

use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/meta", get(meta))
        .route("/healthz", get(health))
}

/// Public information the dashboard needs before login (and for the MCP setup page).
async fn meta(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "name": "A2APeer",
        "version": env!("CARGO_PKG_VERSION"),
        "public_url": state.config.public_url,
        "mcp_url": format!("{}/mcp", state.config.public_url),
        "max_upload_bytes": state.config.max_upload_bytes,
    }))
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    let db_ok = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    Json(json!({ "status": if db_ok { "ok" } else { "degraded" }, "database": db_ok }))
}
