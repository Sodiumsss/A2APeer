use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, request::Parts},
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppError, AppResult, AppState,
    auth::extractor::bearer_token,
    domain::{Actor, User},
    services::{tokens, users},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/password", put(change_password))
}

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

async fn login(State(state): State<AppState>, Json(req): Json<LoginRequest>) -> AppResult<Json<Value>> {
    let (token, user) = tokens::login(
        &state.db,
        &req.username,
        &req.password,
        state.config.session_ttl_hours,
    )
    .await?;
    Ok(Json(json!({ "token": token, "user": user })))
}

async fn logout(State(state): State<AppState>, parts: Parts) -> AppResult<StatusCode> {
    let token = bearer_token(&parts).ok_or(AppError::Unauthorized)?;
    tokens::logout(&state.db, token).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(actor: Actor) -> Json<User> {
    Json(actor.user)
}

#[derive(Deserialize)]
struct ChangePassword {
    current_password: String,
    new_password: String,
}

async fn change_password(
    State(state): State<AppState>,
    actor: Actor,
    Json(req): Json<ChangePassword>,
) -> AppResult<StatusCode> {
    users::set_password(
        &state.db,
        &actor,
        actor.id(),
        &req.new_password,
        Some(&req.current_password),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
