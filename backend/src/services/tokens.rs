use chrono::{Duration, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use crate::{
    AppError, AppResult,
    auth::{password, secret},
    domain::{
        Actor, User, UserBrief,
        token::{ApiToken, IssuedToken, TokenKind},
    },
};

const TOKEN_COLUMNS: &str =
    "id, user_id, kind, name, token_prefix, created_by, last_used_at, expires_at, revoked_at, created_at";

/// Exchanges username + password for a web session token.
pub async fn login(
    db: &PgPool,
    username: &str,
    password_plain: &str,
    ttl_hours: i64,
) -> AppResult<(String, User)> {
    let user: Option<User> = sqlx::query_as("SELECT * FROM users WHERE lower(username) = lower($1)")
        .bind(username.trim())
        .fetch_optional(db)
        .await?;
    let user = match user {
        Some(u) if u.is_active && password::verify_password(password_plain, &u.password_hash) => u,
        _ => return Err(AppError::bad_request("invalid username or password")),
    };
    let s = secret::generate(TokenKind::Session);
    sqlx::query(
        "INSERT INTO api_tokens (id, user_id, kind, name, token_prefix, token_hash, created_by, expires_at)
         VALUES ($1, $2, 'session', 'web session', $3, $4, $2, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(user.id)
    .bind(&s.display_prefix)
    .bind(&s.hash)
    .bind(Utc::now() + Duration::hours(ttl_hours))
    .execute(db)
    .await?;
    // Opportunistic cleanup keeps the table small without a background job.
    sqlx::query(
        "DELETE FROM api_tokens WHERE kind = 'session' AND (expires_at < now() OR revoked_at IS NOT NULL)",
    )
    .execute(db)
    .await?;
    Ok((s.plaintext, user))
}

pub async fn logout(db: &PgPool, token: &str) -> AppResult<()> {
    sqlx::query("UPDATE api_tokens SET revoked_at = now() WHERE token_hash = $1 AND kind = 'session'")
        .bind(secret::hash_token(token))
        .execute(db)
        .await?;
    Ok(())
}

/// Validates a bearer token of the expected kind and returns its (active) owner.
pub async fn authenticate(db: &PgPool, token: &str, kind: TokenKind) -> AppResult<User> {
    if !token.starts_with(kind.prefix()) {
        return Err(AppError::Unauthorized);
    }
    let user: Option<User> = sqlx::query_as(
        "UPDATE api_tokens t SET last_used_at = now()
         FROM users u
         WHERE t.token_hash = $1 AND t.kind = $2 AND t.revoked_at IS NULL
           AND (t.expires_at IS NULL OR t.expires_at > now())
           AND u.id = t.user_id AND u.is_active
         RETURNING u.*",
    )
    .bind(secret::hash_token(token))
    .bind(kind)
    .fetch_optional(db)
    .await?;
    user.ok_or(AppError::Unauthorized)
}

/// Issues an MCP access token. Admins may issue for anyone (onboarding a
/// colleague's agent); everyone else only for themselves.
pub async fn issue_agent_token(
    db: &PgPool,
    actor: &Actor,
    user_id: Option<Uuid>,
    name: &str,
) -> AppResult<IssuedToken> {
    let target = user_id.unwrap_or(actor.id());
    if target != actor.id() && !actor.is_admin() {
        return Err(AppError::forbidden(
            "only admins can issue tokens for other users",
        ));
    }
    let owner = super::users::get(db, target).await?;
    if !owner.is_active {
        return Err(AppError::bad_request(
            "cannot issue a token for a deactivated user",
        ));
    }
    let name = super::required_text("name", name, 64)?;
    let s = secret::generate(TokenKind::Agent);
    let info: ApiToken = sqlx::query_as(&format!(
        "INSERT INTO api_tokens (id, user_id, kind, name, token_prefix, token_hash, created_by)
         VALUES ($1, $2, 'agent', $3, $4, $5, $6) RETURNING {TOKEN_COLUMNS}"
    ))
    .bind(Uuid::new_v4())
    .bind(target)
    .bind(name)
    .bind(&s.display_prefix)
    .bind(&s.hash)
    .bind(actor.id())
    .fetch_one(db)
    .await?;
    Ok(IssuedToken {
        info,
        token: s.plaintext,
    })
}

#[derive(Debug, Serialize, FromRow)]
pub struct TokenListItem {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub token: ApiToken,
    pub user: Option<Json<UserBrief>>,
}

/// Lists agent tokens. Admins see everyone's (optionally filtered), others only their own.
pub async fn list_agent_tokens(
    db: &PgPool,
    actor: &Actor,
    user_id: Option<Uuid>,
) -> AppResult<Vec<TokenListItem>> {
    let filter = if actor.is_admin() {
        user_id
    } else {
        Some(actor.id())
    };
    Ok(sqlx::query_as(&format!(
        "SELECT {TOKEN_COLUMNS}, user_brief(user_id) AS user FROM api_tokens
         WHERE kind = 'agent' AND ($1::uuid IS NULL OR user_id = $1)
         ORDER BY revoked_at IS NOT NULL, created_at DESC"
    ))
    .bind(filter)
    .fetch_all(db)
    .await?)
}

pub async fn revoke(db: &PgPool, actor: &Actor, token_id: Uuid) -> AppResult<()> {
    let owner: Option<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM api_tokens WHERE id = $1 AND kind = 'agent'")
            .bind(token_id)
            .fetch_optional(db)
            .await?;
    let owner = owner.ok_or_else(|| AppError::not_found("token not found"))?;
    if owner != actor.id() && !actor.is_admin() {
        return Err(AppError::forbidden("you can only revoke your own tokens"));
    }
    sqlx::query("UPDATE api_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(token_id)
        .execute(db)
        .await?;
    Ok(())
}
