use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json};
use uuid::Uuid;

use super::{actor::ActorKind, attachment::AttachmentView, user::UserBrief};

/// Lifecycle of a task (需求): 待分配 → 进行中 → 已完成.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum TaskStatus {
    /// 待分配 — nobody owns it yet; project members may claim it.
    Pending,
    /// 进行中 — owned by an assignee.
    InProgress,
    /// 已完成.
    Done,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }
}

/// Outcome of a lifecycle transition rule check.
pub type TransitionResult = Result<TaskStatus, &'static str>;

/// Giving the task to someone (assign / claim / reassign).
pub fn transition_assign(current: TaskStatus) -> TransitionResult {
    match current {
        TaskStatus::Pending | TaskStatus::InProgress => Ok(TaskStatus::InProgress),
        TaskStatus::Done => Err("task is already done; reopen it before reassigning"),
    }
}

/// Taking the assignee away, sending the task back to the pool.
pub fn transition_unassign(current: TaskStatus) -> TransitionResult {
    match current {
        TaskStatus::InProgress => Ok(TaskStatus::Pending),
        TaskStatus::Pending => Err("task is not assigned to anyone"),
        TaskStatus::Done => Err("task is already done; reopen it first"),
    }
}

/// Explicit status change requested by a user (complete / reopen).
pub fn transition_set_status(current: TaskStatus, target: TaskStatus) -> TransitionResult {
    use TaskStatus::*;
    match (current, target) {
        (InProgress, Done) => Ok(Done),
        (Done, InProgress) => Ok(InProgress),
        (_, Pending) => Err("to put a task back into the pool, unassign it instead"),
        (Pending, _) => Err("task has no assignee yet; claim or assign it first"),
        (InProgress, InProgress) => Err("task is already in progress"),
        (Done, Done) => Err("task is already done"),
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct Task {
    pub id: Uuid,
    pub project_id: Uuid,
    pub number: i32,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub assignee_id: Option<Uuid>,
    pub creator_id: Uuid,
}

/// Task as returned to callers. `key` is the human/agent friendly reference, e.g. `PAY-12`.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct TaskView {
    pub id: Uuid,
    pub key: String,
    pub number: i32,
    pub project_id: Uuid,
    pub project_key: String,
    pub project_name: String,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub assignee: Option<Json<UserBrief>>,
    pub creator: Option<Json<UserBrief>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct TaskEventView {
    pub id: Uuid,
    pub actor: Option<Json<UserBrief>>,
    pub actor_kind: ActorKind,
    pub event: String,
    pub detail: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskDetail {
    #[serde(flatten)]
    pub task: TaskView,
    pub attachments: Vec<AttachmentView>,
    pub events: Vec<TaskEventView>,
    pub permissions: TaskPermissions,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct TaskPermissions {
    pub edit: bool,
    pub assign: bool,
    pub claim: bool,
    pub change_status: bool,
}

/// Parses a task reference of the form `KEY-123`.
pub fn parse_task_key(reference: &str) -> Option<(String, i32)> {
    let (key, number) = reference.trim().rsplit_once('-')?;
    let number: i32 = number.parse().ok()?;
    if key.is_empty() || number <= 0 {
        return None;
    }
    Some((key.to_ascii_uppercase(), number))
}

#[cfg(test)]
mod tests {
    use super::TaskStatus::*;
    use super::*;

    #[test]
    fn assign_moves_pending_to_in_progress() {
        assert_eq!(transition_assign(Pending), Ok(InProgress));
        assert_eq!(transition_assign(InProgress), Ok(InProgress));
        assert!(transition_assign(Done).is_err());
    }

    #[test]
    fn unassign_returns_to_pool() {
        assert_eq!(transition_unassign(InProgress), Ok(Pending));
        assert!(transition_unassign(Pending).is_err());
        assert!(transition_unassign(Done).is_err());
    }

    #[test]
    fn complete_and_reopen() {
        assert_eq!(transition_set_status(InProgress, Done), Ok(Done));
        assert_eq!(transition_set_status(Done, InProgress), Ok(InProgress));
        assert!(transition_set_status(Pending, Done).is_err());
        assert!(transition_set_status(InProgress, Pending).is_err());
        assert!(transition_set_status(Done, Done).is_err());
    }

    #[test]
    fn task_keys() {
        assert_eq!(parse_task_key("PAY-12"), Some(("PAY".into(), 12)));
        assert_eq!(parse_task_key("pay-3"), Some(("PAY".into(), 3)));
        assert_eq!(parse_task_key("PAY"), None);
        assert_eq!(parse_task_key("PAY-0"), None);
        assert_eq!(parse_task_key("PAY-x"), None);
    }
}
