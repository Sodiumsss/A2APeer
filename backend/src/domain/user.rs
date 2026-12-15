use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Global role of a user inside this A2APeer instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Role {
    /// Manages accounts and tokens; can do everything.
    Admin,
    /// Creates projects, appoints project owners and assigns tasks.
    Manager,
    /// Works on tasks; can create tasks and claim unassigned ones in their projects.
    Engineer,
}

impl Role {
    pub fn can_create_projects(self) -> bool {
        matches!(self, Self::Admin | Self::Manager)
    }

    /// Admins and managers can see every project (cross-team visibility);
    /// engineers only see projects they are members of.
    pub fn sees_all_projects(self) -> bool {
        matches!(self, Self::Admin | Self::Manager)
    }
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub role: Role,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Compact representation embedded in other resources (built by the SQL
/// function `user_brief`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserBrief {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub role: Role,
}

impl From<&User> for UserBrief {
    fn from(u: &User) -> Self {
        Self {
            id: u.id,
            username: u.username.clone(),
            display_name: u.display_name.clone(),
            role: u.role,
        }
    }
}

/// Usernames are used by agents to address each other, so keep them simple.
pub fn validate_username(username: &str) -> Result<(), &'static str> {
    let len = username.chars().count();
    if !(2..=32).contains(&len) {
        return Err("username must be 2-32 characters");
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err("username may only contain letters, digits, '_', '-' and '.'");
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), &'static str> {
    if password.chars().count() < 8 {
        return Err("password must be at least 8 characters");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames() {
        assert!(validate_username("alice").is_ok());
        assert!(validate_username("bob.li-2").is_ok());
        assert!(validate_username("a").is_err());
        assert!(validate_username("has space").is_err());
        assert!(validate_username("中文").is_err());
    }

    #[test]
    fn role_capabilities() {
        assert!(Role::Admin.can_create_projects());
        assert!(Role::Manager.can_create_projects());
        assert!(!Role::Engineer.can_create_projects());
        assert!(!Role::Engineer.sees_all_projects());
    }
}
