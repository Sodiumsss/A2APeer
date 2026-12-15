//! "What needs my attention?" — the overview shown on the dashboard and via MCP.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use super::{collab, sql::TASK_VIEW_SELECT};
use crate::{
    AppResult,
    domain::{Actor, ActorKind, UserBrief, collab::InboxItem, task::TaskView},
};

#[derive(Debug, Serialize)]
pub struct Overview {
    /// Tasks I own that are in progress.
    pub my_tasks: Vec<TaskView>,
    /// Unassigned tasks in my projects that I could claim.
    pub claimable_tasks: Vec<TaskView>,
    pub unread_for_human: i64,
    pub unread_for_agent: i64,
    /// Questions waiting for my decision.
    pub handoffs_for_me: Vec<InboxItem>,
    /// Questions I raised that others have not answered yet.
    pub awaiting_others: Vec<InboxItem>,
    pub recent_activity: Vec<ActivityItem>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ActivityItem {
    pub id: Uuid,
    pub actor: Option<Json<UserBrief>>,
    pub actor_kind: ActorKind,
    pub event: String,
    pub detail: serde_json::Value,
    pub task_key: String,
    pub task_title: String,
    pub project_key: String,
    pub created_at: DateTime<Utc>,
}

pub async fn overview(db: &PgPool, actor: &Actor) -> AppResult<Overview> {
    let me = actor.id();
    let my_tasks: Vec<TaskView> = sqlx::query_as(&format!(
        "{TASK_VIEW_SELECT} WHERE t.assignee_id = $1 AND t.status = 'in_progress' ORDER BY t.updated_at DESC"
    ))
    .bind(me)
    .fetch_all(db)
    .await?;
    let claimable_tasks: Vec<TaskView> = sqlx::query_as(&format!(
        "{TASK_VIEW_SELECT}
         WHERE t.status = 'pending' AND p.archived_at IS NULL
           AND EXISTS (SELECT 1 FROM project_members m WHERE m.project_id = t.project_id AND m.user_id = $1)
         ORDER BY t.created_at DESC LIMIT 20"
    ))
    .bind(me)
    .fetch_all(db)
    .await?;
    let (unread_for_human, unread_for_agent) = collab::unread_counts(db, me).await?;
    let recent_activity: Vec<ActivityItem> = sqlx::query_as(
        "SELECT e.id, user_brief(e.actor_id) AS actor, e.actor_kind, e.event, e.detail,
                (p.key || '-' || t.number) AS task_key, t.title AS task_title, p.key AS project_key, e.created_at
         FROM task_events e
         JOIN tasks t ON t.id = e.task_id
         JOIN projects p ON p.id = t.project_id
         WHERE ($2 OR EXISTS (SELECT 1 FROM project_members m WHERE m.project_id = p.id AND m.user_id = $1))
         ORDER BY e.created_at DESC LIMIT 20",
    )
    .bind(me)
    .bind(actor.role().sees_all_projects())
    .fetch_all(db)
    .await?;
    Ok(Overview {
        my_tasks,
        claimable_tasks,
        unread_for_human,
        unread_for_agent,
        handoffs_for_me: collab::open_handoffs(db, me, false).await?,
        awaiting_others: collab::open_handoffs(db, me, true).await?,
        recent_activity,
    })
}
