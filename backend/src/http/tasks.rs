use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;

use crate::{
    AppResult, AppState,
    domain::{
        Actor,
        task::{TaskDetail, TaskStatus, TaskView},
    },
    services::tasks::{self, NewTask, TaskFilter, UpdateTask},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tasks", get(list).post(create))
        .route("/tasks/{task}", get(show).patch(update))
        .route("/tasks/{task}/assign", post(assign))
        .route("/tasks/{task}/claim", post(claim))
        .route("/tasks/{task}/status", post(set_status))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(filter): Query<TaskFilter>,
) -> AppResult<Json<Vec<TaskView>>> {
    Ok(Json(tasks::list(&state.db, &actor, filter).await?))
}

async fn create(
    State(state): State<AppState>,
    actor: Actor,
    Json(input): Json<NewTask>,
) -> AppResult<(StatusCode, Json<TaskDetail>)> {
    let task = tasks::create(&state.db, &state.config.public_url, &actor, input).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

async fn show(
    State(state): State<AppState>,
    actor: Actor,
    Path(task): Path<String>,
) -> AppResult<Json<TaskDetail>> {
    Ok(Json(
        tasks::get(&state.db, &state.config.public_url, &actor, &task).await?,
    ))
}

async fn update(
    State(state): State<AppState>,
    actor: Actor,
    Path(task): Path<String>,
    Json(input): Json<UpdateTask>,
) -> AppResult<Json<TaskDetail>> {
    Ok(Json(
        tasks::update(&state.db, &state.config.public_url, &actor, &task, input).await?,
    ))
}

#[derive(Deserialize)]
struct AssignRequest {
    /// `null` unassigns the task.
    assignee: Option<String>,
}

async fn assign(
    State(state): State<AppState>,
    actor: Actor,
    Path(task): Path<String>,
    Json(req): Json<AssignRequest>,
) -> AppResult<Json<TaskDetail>> {
    let detail = tasks::assign(
        &state.db,
        &state.config.public_url,
        &actor,
        &task,
        req.assignee.as_deref(),
    )
    .await?;
    Ok(Json(detail))
}

async fn claim(
    State(state): State<AppState>,
    actor: Actor,
    Path(task): Path<String>,
) -> AppResult<Json<TaskDetail>> {
    Ok(Json(
        tasks::claim(&state.db, &state.config.public_url, &actor, &task).await?,
    ))
}

#[derive(Deserialize)]
struct StatusRequest {
    status: TaskStatus,
}

async fn set_status(
    State(state): State<AppState>,
    actor: Actor,
    Path(task): Path<String>,
    Json(req): Json<StatusRequest>,
) -> AppResult<Json<TaskDetail>> {
    Ok(Json(
        tasks::set_status(&state.db, &state.config.public_url, &actor, &task, req.status).await?,
    ))
}
