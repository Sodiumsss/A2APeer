use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::user::{Role, User};

/// Who is speaking on behalf of a user: the person themself, or their agent.
///
/// This is the heart of the `Human1 — Agent1 — Agent2 — Human2` topology: every
/// action and every message is attributed to a `(user, kind)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ActorKind {
    Human,
    Agent,
}

impl ActorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Agent => "agent",
        }
    }
}

/// The authenticated caller of a use-case.
#[derive(Debug, Clone)]
pub struct Actor {
    pub user: User,
    pub kind: ActorKind,
}

impl Actor {
    pub fn human(user: User) -> Self {
        Self {
            user,
            kind: ActorKind::Human,
        }
    }

    pub fn agent(user: User) -> Self {
        Self {
            user,
            kind: ActorKind::Agent,
        }
    }

    pub fn id(&self) -> Uuid {
        self.user.id
    }

    pub fn role(&self) -> Role {
        self.user.role
    }

    pub fn is_admin(&self) -> bool {
        self.user.role == Role::Admin
    }

    /// Same user, speaking as a different kind (e.g. an agent relaying its human verbatim).
    pub fn as_kind(&self, kind: ActorKind) -> Self {
        Self {
            user: self.user.clone(),
            kind,
        }
    }
}
