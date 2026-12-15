use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, types::Json};
use uuid::Uuid;

use super::user::UserBrief;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Project {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub description: String,
    pub owner_id: Uuid,
    pub created_by: Uuid,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Project as listed on dashboards, with task counts per lifecycle stage.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ProjectSummary {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub description: String,
    pub owner: Option<Json<UserBrief>>,
    pub member_count: i64,
    pub pending_count: i64,
    pub in_progress_count: i64,
    pub done_count: i64,
    pub is_member: bool,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ProjectMember {
    pub user: Json<UserBrief>,
    pub added_at: DateTime<Utc>,
    pub is_owner: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectDetail {
    #[serde(flatten)]
    pub summary: ProjectSummary,
    pub members: Vec<ProjectMember>,
    /// What the caller is allowed to do here — lets UIs and agents avoid guessing.
    pub permissions: ProjectPermissions,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ProjectPermissions {
    pub manage: bool,
    pub create_tasks: bool,
}

/// Project keys prefix task references (`PAY-12`), so they must be short and stable.
pub fn normalize_project_key(raw: &str) -> Result<String, &'static str> {
    let key = raw.trim().to_ascii_uppercase();
    let len = key.len();
    if !(2..=10).contains(&len) {
        return Err("project key must be 2-10 characters");
    }
    let mut chars = key.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_uppercase()) {
        return Err("project key must start with a letter");
    }
    if !chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return Err("project key may only contain letters and digits");
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_keys() {
        assert_eq!(normalize_project_key(" pay ").unwrap(), "PAY");
        assert_eq!(normalize_project_key("Web2").unwrap(), "WEB2");
        assert!(normalize_project_key("P").is_err());
        assert!(normalize_project_key("2FA").is_err());
        assert!(normalize_project_key("PAY-X").is_err());
        assert!(normalize_project_key("ABCDEFGHIJK").is_err());
    }
}
