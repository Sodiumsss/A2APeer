use schemars::JsonSchema;
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppError, AppResult,
    auth::password,
    config::Config,
    domain::{
        Actor, Role, User,
        user::{validate_password, validate_username},
    },
};

/// Creates the first administrator on an empty database.
pub async fn bootstrap_admin(db: &PgPool, config: &Config) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(db)
        .await?;
    if count > 0 {
        return Ok(());
    }
    let hash = password::hash_password(&config.admin_password)?;
    sqlx::query(
        "INSERT INTO users (id, username, display_name, role, password_hash) VALUES ($1, $2, $3, 'admin', $4)",
    )
    .bind(Uuid::new_v4())
    .bind(&config.admin_username)
    .bind("Administrator")
    .bind(hash)
    .execute(db)
    .await?;
    tracing::warn!(
        username = %config.admin_username,
        "created initial admin account — change its password after first login"
    );
    Ok(())
}

pub async fn get(db: &PgPool, id: Uuid) -> AppResult<User> {
    sqlx::query_as("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found("user not found"))
}

/// Resolves a user by UUID or username (agents address people by username).
pub async fn resolve(db: &PgPool, reference: &str) -> AppResult<User> {
    let reference = reference.trim().trim_start_matches('@');
    let user: Option<User> = match Uuid::parse_str(reference) {
        Ok(id) => {
            sqlx::query_as("SELECT * FROM users WHERE id = $1")
                .bind(id)
                .fetch_optional(db)
                .await?
        }
        Err(_) => {
            sqlx::query_as("SELECT * FROM users WHERE lower(username) = lower($1)")
                .bind(reference)
                .fetch_optional(db)
                .await?
        }
    };
    match user {
        Some(u) if u.is_active => Ok(u),
        Some(_) => Err(AppError::bad_request(format!(
            "user '{reference}' is deactivated"
        ))),
        None => Err(AppError::not_found(format!(
            "user '{reference}' not found — use list_users to see who is available"
        ))),
    }
}

pub async fn list(db: &PgPool, include_inactive: bool) -> AppResult<Vec<User>> {
    Ok(
        sqlx::query_as("SELECT * FROM users WHERE ($1 OR is_active) ORDER BY role, username")
            .bind(include_inactive)
            .fetch_all(db)
            .await?,
    )
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewUser {
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub role: Role,
    pub password: String,
}

pub async fn create(db: &PgPool, actor: &Actor, input: NewUser) -> AppResult<User> {
    require_admin(actor)?;
    let username = input.username.trim().to_string();
    validate_username(&username).map_err(AppError::bad_request)?;
    validate_password(&input.password).map_err(AppError::bad_request)?;
    let display_name = super::required_text("display_name", &input.display_name, 64)?;
    let hash = password::hash_password(&input.password)?;
    Ok(sqlx::query_as(
        "INSERT INTO users (id, username, display_name, email, role, password_hash)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(username)
    .bind(display_name)
    .bind(clean_optional(input.email))
    .bind(input.role)
    .bind(hash)
    .fetch_one(db)
    .await?)
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct UpdateUser {
    pub display_name: Option<String>,
    pub email: Option<String>,
    /// Admin only.
    pub role: Option<Role>,
    /// Admin only.
    pub is_active: Option<bool>,
}

pub async fn update(db: &PgPool, actor: &Actor, id: Uuid, input: UpdateUser) -> AppResult<User> {
    let is_self = actor.id() == id;
    if !actor.is_admin() {
        if !is_self {
            return Err(AppError::forbidden("only admins can edit other users"));
        }
        if input.role.is_some() || input.is_active.is_some() {
            return Err(AppError::forbidden(
                "only admins can change roles or deactivate accounts",
            ));
        }
    }
    let demotes_self = actor.is_admin() && input.role.is_some_and(|r| r != Role::Admin);
    if is_self && (input.is_active == Some(false) || demotes_self) {
        return Err(AppError::bad_request(
            "you cannot deactivate or demote yourself; ask another admin",
        ));
    }
    let current = get(db, id).await?;
    let display_name = match input.display_name {
        Some(name) => super::required_text("display_name", &name, 64)?,
        None => current.display_name,
    };
    let email = match input.email {
        Some(email) => clean_optional(Some(email)),
        None => current.email,
    };
    let user: User = sqlx::query_as(
        "UPDATE users SET display_name = $2, email = $3, role = $4, is_active = $5, updated_at = now()
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(display_name)
    .bind(email)
    .bind(input.role.unwrap_or(current.role))
    .bind(input.is_active.unwrap_or(current.is_active))
    .fetch_one(db)
    .await?;
    if !user.is_active {
        // A deactivated account loses every session and agent token at once.
        sqlx::query("UPDATE api_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
            .bind(id)
            .execute(db)
            .await?;
    }
    Ok(user)
}

/// Self-service change (requires the current password) or admin reset.
pub async fn set_password(
    db: &PgPool,
    actor: &Actor,
    id: Uuid,
    new_password: &str,
    current_password: Option<&str>,
) -> AppResult<()> {
    validate_password(new_password).map_err(AppError::bad_request)?;
    let target = get(db, id).await?;
    if actor.id() == id {
        let ok = current_password.is_some_and(|p| password::verify_password(p, &target.password_hash));
        if !ok {
            return Err(AppError::bad_request("current password is incorrect"));
        }
    } else {
        require_admin(actor)?;
        // Force re-login everywhere after an admin reset.
        sqlx::query(
            "UPDATE api_tokens SET revoked_at = now() WHERE user_id = $1 AND kind = 'session' AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(db)
        .await?;
    }
    let hash = password::hash_password(new_password)?;
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(hash)
        .execute(db)
        .await?;
    Ok(())
}

pub fn require_admin(actor: &Actor) -> AppResult<()> {
    if actor.is_admin() {
        Ok(())
    } else {
        Err(AppError::forbidden("admin role required"))
    }
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}
