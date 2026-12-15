use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppResult, AppState,
    domain::{Actor, token::IssuedToken},
    services::tokens::{self, TokenListItem},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tokens", get(list).post(issue))
        .route("/tokens/{id}", delete(revoke))
}

#[derive(Deserialize)]
struct ListQuery {
    user_id: Option<Uuid>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<TokenListItem>>> {
    Ok(Json(
        tokens::list_agent_tokens(&state.db, &actor, q.user_id).await?,
    ))
}

#[derive(Deserialize)]
struct IssueRequest {
    name: String,
    /// Admin only: issue on behalf of another user.
    user_id: Option<Uuid>,
}

async fn issue(
    State(state): State<AppState>,
    actor: Actor,
    Json(req): Json<IssueRequest>,
) -> AppResult<(StatusCode, Json<IssuedToken>)> {
    let issued = tokens::issue_agent_token(&state.db, &actor, req.user_id, &req.name).await?;
    Ok((StatusCode::CREATED, Json(issued)))
}

async fn revoke(State(state): State<AppState>, actor: Actor, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    tokens::revoke(&state.db, &actor, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
