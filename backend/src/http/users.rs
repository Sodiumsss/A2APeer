use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch, put},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppResult, AppState,
    domain::{Actor, User},
    services::users::{self, NewUser, UpdateUser},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(list).post(create))
        .route("/users/{id}", patch(update))
        .route("/users/{id}/password", put(reset_password))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    include_inactive: bool,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<User>>> {
    // Inactive accounts are only interesting to admins.
    let include_inactive = q.include_inactive && actor.is_admin();
    Ok(Json(users::list(&state.db, include_inactive).await?))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    Json(input): Json<NewUser>,
) -> AppResult<(StatusCode, Json<User>)> {
    let user = users::create(&state.db, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

async fn update(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateUser>,
) -> AppResult<Json<User>> {
    Ok(Json(users::update(&state.db, &actor, id, input).await?))
}

#[derive(Deserialize)]
struct ResetPassword {
    new_password: String,
}

async fn reset_password(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    Json(req): Json<ResetPassword>,
) -> AppResult<StatusCode> {
    users::set_password(&state.db, &actor, id, &req.new_password, None).await?;
    Ok(StatusCode::NO_CONTENT)
}
