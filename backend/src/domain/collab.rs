use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json};
use uuid::Uuid;

use super::{actor::ActorKind, user::UserBrief};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ThreadStatus {
    Open,
    Closed,
}

/// What a message is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum MessageKind {
    /// Regular conversation (agent ↔ agent, agent ↔ human, human ↔ human).
    Message,
    /// An agent hands a question/decision to a human; stays open until resolved.
    Handoff,
    /// A human's answer to a handoff; routed back to whoever asked.
    Decision,
}

/// An addressable participant: a user's human self or their agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipient {
    pub user_id: Uuid,
    pub kind: ActorKind,
}

#[derive(Debug, Clone, FromRow)]
pub struct Thread {
    pub id: Uuid,
    pub project_id: Uuid,
    pub task_id: Option<Uuid>,
    pub title: String,
    pub status: ThreadStatus,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ThreadSummary {
    pub id: Uuid,
    pub project_id: Uuid,
    pub project_key: String,
    pub task_id: Option<Uuid>,
    pub task_key: Option<String>,
    pub title: String,
    pub status: ThreadStatus,
    pub created_by: Option<Json<UserBrief>>,
    pub created_by_kind: ActorKind,
    pub message_count: i64,
    pub open_handoffs: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct MessageView {
    pub id: Uuid,
    pub thread_id: Uuid,
    pub sender: Option<Json<UserBrief>>,
    pub sender_kind: ActorKind,
    pub recipient: Option<Json<UserBrief>>,
    pub recipient_kind: Option<ActorKind>,
    pub kind: MessageKind,
    pub body: String,
    pub reply_to: Option<Uuid>,
    pub read_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolved_by: Option<Json<UserBrief>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThreadDetail {
    #[serde(flatten)]
    pub summary: ThreadSummary,
    pub messages: Vec<MessageView>,
}

/// A message waiting for someone, with enough context to act on it.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct InboxItem {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub message: MessageView,
    pub thread_title: String,
    pub project_key: String,
    pub task_key: Option<String>,
}

/// Validates that a message of `kind` may be addressed to `recipient`.
pub fn validate_addressing(kind: MessageKind, recipient: Option<Recipient>) -> Result<(), &'static str> {
    match (kind, recipient) {
        (MessageKind::Handoff, None) => Err("a handoff must be addressed to a person"),
        (MessageKind::Handoff, Some(r)) if r.kind != ActorKind::Human => {
            Err("a handoff must be addressed to a human, not an agent")
        }
        (MessageKind::Decision, _) => Err("decisions are created by resolving a handoff"),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(kind: ActorKind) -> Option<Recipient> {
        Some(Recipient {
            user_id: Uuid::nil(),
            kind,
        })
    }

    #[test]
    fn addressing_rules() {
        assert!(validate_addressing(MessageKind::Message, None).is_ok());
        assert!(validate_addressing(MessageKind::Message, r(ActorKind::Agent)).is_ok());
        assert!(validate_addressing(MessageKind::Handoff, r(ActorKind::Human)).is_ok());
        assert!(validate_addressing(MessageKind::Handoff, r(ActorKind::Agent)).is_err());
        assert!(validate_addressing(MessageKind::Handoff, None).is_err());
        assert!(validate_addressing(MessageKind::Decision, r(ActorKind::Human)).is_err());
    }
}
