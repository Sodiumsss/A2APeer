//! REST API used by the web dashboard. Handlers only translate HTTP <-> services.

mod auth;
mod collab;
mod files;
mod meta;
mod projects;
mod tasks;
mod tokens;
mod users;

use std::path::Path;

use axum::Router;
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::{AppError, AppState};

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .merge(meta::routes())
        .merge(auth::routes())
        .merge(users::routes())
        .merge(tokens::routes())
        .merge(projects::routes())
        .merge(collab::routes())
        .merge(tasks::routes())
        .merge(files::routes(state.config.max_upload_bytes))
        .fallback(api_not_found);

    let mut app = Router::new().nest("/api", api).merge(crate::mcp::routes());

    if let Some(dir) = state.config.static_dir.clone() {
        app = app.fallback_service(spa_service(&dir));
    }

    app.layer(TraceLayer::new_for_http()).with_state(state)
}

/// Unknown API paths must not fall through to the dashboard's `index.html`.
async fn api_not_found() -> AppError {
    AppError::not_found("no such API endpoint")
}

/// Serves the built dashboard; unknown paths fall back to `index.html` for client-side routing.
fn spa_service(dir: &Path) -> ServeDir<ServeFile> {
    ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")))
}
