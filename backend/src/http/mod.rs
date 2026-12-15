//! REST API used by the web dashboard. Handlers only translate HTTP <-> services.

mod auth;
mod meta;
mod tokens;
mod users;

use std::path::Path;

use axum::Router;
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::AppState;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .merge(meta::routes())
        .merge(auth::routes())
        .merge(users::routes())
        .merge(tokens::routes());

    let mut app = Router::new().nest("/api", api);

    if let Some(dir) = state.config.static_dir.clone() {
        app = app.fallback_service(spa_service(&dir));
    }

    app.layer(TraceLayer::new_for_http()).with_state(state)
}

/// Serves the built dashboard; unknown paths fall back to `index.html` for client-side routing.
fn spa_service(dir: &Path) -> ServeDir<ServeFile> {
    ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")))
}
