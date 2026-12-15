use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppResult, AppState,
    domain::{
        Actor,
        collab::{InboxItem, MessageView, ThreadDetail, ThreadStatus, ThreadSummary},
    },
    services::{
        collab::{self, InboxFilter, NewMessage, NewThread, ThreadFilter},
        dashboard::{self, Overview},
    },
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads", get(list_threads).post(create_thread))
        .route("/threads/{id}", get(show_thread))
        .route("/threads/{id}/messages", post(post_message))
        .route("/threads/{id}/status", post(set_status))
        .route("/messages/{id}/resolve", post(resolve_handoff))
        .route("/inbox", get(inbox))
        .route("/inbox/read", post(mark_read))
        .route("/dashboard", get(overview))
}

async fn list_threads(
    State(state): State<AppState>,
    actor: Actor,
    Query(filter): Query<ThreadFilter>,
) -> AppResult<Json<Vec<ThreadSummary>>> {
    Ok(Json(collab::list_threads(&state.db, &actor, filter).await?))
}

async fn create_thread(
    State(state): State<AppState>,
    actor: Actor,
    Json(input): Json<NewThread>,
) -> AppResult<(StatusCode, Json<ThreadDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(collab::create_thread(&state.db, &actor, input).await?),
    ))
}

async fn show_thread(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
) -> AppResult<Json<ThreadDetail>> {
    Ok(Json(collab::get_thread(&state.db, &actor, id, true).await?))
}

async fn post_message(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    Json(input): Json<NewMessage>,
) -> AppResult<(StatusCode, Json<MessageView>)> {
    Ok((
        StatusCode::CREATED,
        Json(collab::post_message(&state.db, &actor, id, input).await?),
    ))
}

#[derive(Deserialize)]
struct StatusRequest {
    status: ThreadStatus,
}

async fn set_status(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> AppResult<Json<ThreadDetail>> {
    Ok(Json(
        collab::set_thread_status(&state.db, &actor, id, req.status).await?,
    ))
}

#[derive(Deserialize)]
struct ResolveRequest {
    decision: String,
}

async fn resolve_handoff(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<Uuid>,
    Json(req): Json<ResolveRequest>,
) -> AppResult<Json<MessageView>> {
    Ok(Json(
        collab::resolve_handoff(&state.db, &actor, id, &req.decision).await?,
    ))
}

async fn inbox(
    State(state): State<AppState>,
    actor: Actor,
    Query(filter): Query<InboxFilter>,
) -> AppResult<Json<Vec<InboxItem>>> {
    Ok(Json(collab::inbox(&state.db, actor.id(), filter).await?))
}

#[derive(Deserialize)]
struct MarkRead {
    ids: Vec<Uuid>,
}

async fn mark_read(
    State(state): State<AppState>,
    actor: Actor,
    Json(req): Json<MarkRead>,
) -> AppResult<Json<Value>> {
    let updated = collab::mark_read(&state.db, actor.id(), &req.ids).await?;
    Ok(Json(json!({ "updated": updated })))
}

async fn overview(State(state): State<AppState>, actor: Actor) -> AppResult<Json<Overview>> {
    Ok(Json(dashboard::overview(&state.db, &actor).await?))
}
