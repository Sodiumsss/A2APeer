use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post},
};
use serde::Deserialize;

use crate::{
    AppResult, AppState,
    domain::{
        Actor,
        project::{ProjectDetail, ProjectSummary},
    },
    services::projects::{self, NewProject, UpdateProject},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/projects", get(list).post(create))
        .route("/projects/{project}", get(show).patch(update))
        .route("/projects/{project}/members", post(add_member))
        .route("/projects/{project}/members/{user}", delete(remove_member))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    include_archived: bool,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<ProjectSummary>>> {
    Ok(Json(projects::list(&state.db, &actor, q.include_archived).await?))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    Json(input): Json<NewProject>,
) -> AppResult<(StatusCode, Json<ProjectDetail>)> {
    let project = projects::create(&state.db, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(project)))
}

async fn show(
    State(state): State<AppState>,
    actor: Actor,
    Path(project): Path<String>,
) -> AppResult<Json<ProjectDetail>> {
    Ok(Json(projects::get(&state.db, &actor, &project).await?))
}

async fn update(
    State(state): State<AppState>,
    actor: Actor,
    Path(project): Path<String>,
    Json(input): Json<UpdateProject>,
) -> AppResult<Json<ProjectDetail>> {
    Ok(Json(projects::update(&state.db, &actor, &project, input).await?))
}

#[derive(Deserialize)]
struct MemberRequest {
    user: String,
}

async fn add_member(
    State(state): State<AppState>,
    actor: Actor,
    Path(project): Path<String>,
    Json(req): Json<MemberRequest>,
) -> AppResult<Json<ProjectDetail>> {
    Ok(Json(
        projects::add_member(&state.db, &actor, &project, &req.user).await?,
    ))
}

async fn remove_member(
    State(state): State<AppState>,
    actor: Actor,
    Path((project, user)): Path<(String, String)>,
) -> AppResult<Json<ProjectDetail>> {
    Ok(Json(
        projects::remove_member(&state.db, &actor, &project, &user).await?,
    ))
}
