//! Model Context Protocol server (Streamable HTTP transport, stateless, JSON responses).
//!
//! Agents connect to `POST /mcp` with `Authorization: Bearer a2a_…` (an agent
//! token issued from the dashboard). Every tool call runs as `Actor::agent(user)`
//! through the same services as the REST API.

mod instructions;
mod protocol;
mod tools;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};

use crate::{
    AppError, AppState,
    domain::{Actor, token::TokenKind},
    services,
};
use protocol::{RpcError, error_response, success_response};

/// Maximum request size; bounds base64 uploads through `upload_attachment`.
pub const MAX_MCP_BODY_BYTES: usize = 64 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/mcp",
        post(handle)
            .get(no_stream)
            .delete(no_session)
            .layer(DefaultBodyLimit::max(MAX_MCP_BODY_BYTES)),
    )
}

/// This server does not push server-initiated messages, so there is no SSE stream.
async fn no_stream() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

/// Stateless server: there is no session to terminate.
async fn no_session() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

async fn handle(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let actor = match authenticate(&state, &headers).await {
        Ok(actor) => actor,
        Err(err) => return unauthorized(err),
    };
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            return Json(error_response(Value::Null, RpcError::parse_error(e.to_string()))).into_response();
        }
    };
    let ctx = tools::Ctx {
        state: &state,
        actor: &actor,
    };
    match payload {
        Value::Array(batch) => {
            let mut responses = Vec::new();
            for msg in batch {
                if let Some(r) = dispatch(&ctx, msg).await {
                    responses.push(r);
                }
            }
            if responses.is_empty() {
                StatusCode::ACCEPTED.into_response()
            } else {
                Json(Value::Array(responses)).into_response()
            }
        }
        msg => match dispatch(&ctx, msg).await {
            Some(r) => Json(r).into_response(),
            None => StatusCode::ACCEPTED.into_response(),
        },
    }
}

/// Handles one JSON-RPC message. Returns `None` for notifications and client responses.
async fn dispatch(ctx: &tools::Ctx<'_>, msg: Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        // A response to a server request (we never send any) or garbage.
        return match id {
            Some(id) if msg.get("result").is_none() && msg.get("error").is_none() => {
                Some(error_response(id, RpcError::invalid_request("missing method")))
            }
            _ => None,
        };
    };
    let params = msg.get("params").cloned().unwrap_or(Value::Null);

    let outcome: Result<Value, RpcError> = match method {
        "initialize" => Ok(initialize(ctx.actor, &params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::definitions() })),
        "tools/call" => tools::call(ctx, &params).await,
        m if m.starts_with("notifications/") => return None,
        other => Err(RpcError::method_not_found(other)),
    };
    let id = id?; // notifications never get a response
    Some(match outcome {
        Ok(result) => success_response(id, result),
        Err(err) => error_response(id, err),
    })
}

fn initialize(actor: &Actor, params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    json!({
        "protocolVersion": protocol::negotiate_version(requested),
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": {
            "name": "a2apeer",
            "title": "A2APeer",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": instructions::for_actor(actor),
    })
}

async fn authenticate(state: &AppState, headers: &HeaderMap) -> Result<Actor, AppError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or(AppError::Unauthorized)?;
    let user = services::tokens::authenticate(&state.db, token, TokenKind::Agent).await?;
    Ok(Actor::agent(user))
}

fn unauthorized(err: AppError) -> Response {
    let mut res = (
        StatusCode::UNAUTHORIZED,
        Json(json!({
            "error": {
                "code": err.code(),
                "message": "A valid agent token is required: send `Authorization: Bearer a2a_…`. \
                            Create one in the A2APeer dashboard under “Agent access”.",
            }
        })),
    )
        .into_response();
    res.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static("Bearer realm=\"a2apeer\""),
    );
    res
}
