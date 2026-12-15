//! Agent ↔ agent ↔ human collaboration: threads, addressed messages, handoffs and inboxes.

use schemars::JsonSchema;
use serde::Deserialize;
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use super::{
    access, projects,
    sql::{INBOX_SELECT, MESSAGE_VIEW_COLUMNS, THREAD_SUMMARY_SELECT},
    tasks, users,
};
use crate::{
    AppError, AppResult,
    domain::{
        Actor, ActorKind,
        collab::{
            InboxItem, MessageKind, MessageView, Recipient, Thread, ThreadDetail, ThreadStatus,
            ThreadSummary, validate_addressing,
        },
    },
};

const MAX_BODY_CHARS: usize = 20_000;

/// Who a message is for.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct Addressee {
    /// Username or user id.
    pub user: String,
    /// `agent` (default) talks to that person's agent; `human` talks to the person directly.
    #[serde(default = "default_kind")]
    pub kind: ActorKind,
}

fn default_kind() -> ActorKind {
    ActorKind::Agent
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewThread {
    /// Project key or id. Optional when `task` is given.
    pub project: Option<String>,
    /// Task key (e.g. `PAY-12`) or id to discuss.
    pub task: Option<String>,
    pub title: String,
    /// First message (Markdown).
    pub body: String,
    /// Optional addressee of the first message.
    pub to: Option<Addressee>,
    /// `true` turns the first message into a handoff: a question/decision a human must answer.
    #[serde(default)]
    pub handoff: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewMessage {
    /// Markdown body.
    pub body: String,
    /// Addressee. When omitted on a reply, the message goes back to whoever wrote `reply_to`.
    pub to: Option<Addressee>,
    /// `true` makes this a handoff to a human (requires `to.kind = human`).
    #[serde(default)]
    pub handoff: bool,
    /// Id of the message being answered.
    pub reply_to: Option<Uuid>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ThreadFilter {
    /// Project key or id.
    pub project: Option<String>,
    /// Task key or id.
    pub task: Option<String>,
    pub status: Option<ThreadStatus>,
    /// Only threads I (or my agent) have written in or been addressed in.
    #[serde(default)]
    pub involving_me: bool,
    /// Max results (default 50, max 200).
    pub limit: Option<i64>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InboxFilter {
    /// Only messages addressed to my `human` self or to my `agent`. Default: both.
    pub for_kind: Option<ActorKind>,
    /// Include messages already marked as read.
    #[serde(default)]
    pub include_read: bool,
    /// Max results (default 50, max 200).
    pub limit: Option<i64>,
}

pub async fn create_thread(db: &PgPool, actor: &Actor, input: NewThread) -> AppResult<ThreadDetail> {
    let (project_id, task_id) = match (&input.task, &input.project) {
        (Some(task_ref), _) => {
            let task = tasks::resolve(db, task_ref).await?;
            (task.project_id, Some(task.id))
        }
        (None, Some(project_ref)) => (projects::resolve_id(db, project_ref).await?, None),
        (None, None) => return Err(AppError::bad_request("give either a project or a task")),
    };
    let access = access::load_project(db, actor, project_id).await?;
    let title = super::required_text("title", &input.title, 200)?;
    let body = super::required_text("body", &input.body, MAX_BODY_CHARS)?;
    let kind = if input.handoff {
        MessageKind::Handoff
    } else {
        MessageKind::Message
    };
    let recipient = match &input.to {
        Some(a) => Some(resolve_recipient(db, actor, project_id, a).await?),
        None => None,
    };
    validate_addressing(kind, recipient).map_err(AppError::bad_request)?;

    let thread_id = Uuid::new_v4();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO threads (id, project_id, task_id, title, created_by, created_by_kind) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(thread_id)
    .bind(access.project.id)
    .bind(task_id)
    .bind(title)
    .bind(actor.id())
    .bind(actor.kind)
    .execute(&mut *tx)
    .await?;
    insert_message(&mut *tx, thread_id, actor, recipient, kind, &body, None).await?;
    tx.commit().await?;

    get_thread(db, actor, thread_id, false).await
}

pub async fn list_threads(db: &PgPool, actor: &Actor, filter: ThreadFilter) -> AppResult<Vec<ThreadSummary>> {
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(THREAD_SUMMARY_SELECT);
    qb.push(" WHERE TRUE");
    if !actor.role().sees_all_projects() {
        qb.push(" AND EXISTS (SELECT 1 FROM project_members pm WHERE pm.project_id = th.project_id AND pm.user_id = ")
            .push_bind(actor.id())
            .push(")");
    }
    if let Some(r) = &filter.project {
        qb.push(" AND th.project_id = ")
            .push_bind(projects::resolve_id(db, r).await?);
    }
    if let Some(r) = &filter.task {
        qb.push(" AND th.task_id = ")
            .push_bind(tasks::resolve(db, r).await?.id);
    }
    if let Some(status) = filter.status {
        qb.push(" AND th.status = ").push_bind(status);
    }
    if filter.involving_me {
        qb.push(" AND EXISTS (SELECT 1 FROM messages mm WHERE mm.thread_id = th.id AND (mm.sender_id = ")
            .push_bind(actor.id())
            .push(" OR mm.recipient_id = ")
            .push_bind(actor.id())
            .push("))");
    }
    qb.push(" ORDER BY th.updated_at DESC LIMIT ")
        .push_bind(filter.limit.unwrap_or(50).clamp(1, 200));
    Ok(qb.build_query_as().fetch_all(db).await?)
}

/// Loads a thread with all messages. With `mark_read`, messages addressed to
/// the caller (as their current kind) are marked as read.
pub async fn get_thread(
    db: &PgPool,
    actor: &Actor,
    thread_id: Uuid,
    mark_read: bool,
) -> AppResult<ThreadDetail> {
    let thread = load_thread(db, thread_id).await?;
    access::load_project(db, actor, thread.project_id).await?;
    if mark_read {
        sqlx::query(
            "UPDATE messages SET read_at = now()
             WHERE thread_id = $1 AND recipient_id = $2 AND recipient_kind = $3 AND read_at IS NULL",
        )
        .bind(thread_id)
        .bind(actor.id())
        .bind(actor.kind)
        .execute(db)
        .await?;
    }
    let summary: ThreadSummary = sqlx::query_as(&format!("{THREAD_SUMMARY_SELECT} WHERE th.id = $1"))
        .bind(thread_id)
        .fetch_one(db)
        .await?;
    let messages: Vec<MessageView> = sqlx::query_as(&format!(
        "SELECT {MESSAGE_VIEW_COLUMNS} FROM messages m WHERE m.thread_id = $1 ORDER BY m.created_at"
    ))
    .bind(thread_id)
    .fetch_all(db)
    .await?;
    Ok(ThreadDetail { summary, messages })
}

pub async fn post_message(
    db: &PgPool,
    actor: &Actor,
    thread_id: Uuid,
    input: NewMessage,
) -> AppResult<MessageView> {
    let thread = load_thread(db, thread_id).await?;
    access::load_project(db, actor, thread.project_id).await?;
    let body = super::required_text("body", &input.body, MAX_BODY_CHARS)?;
    let kind = if input.handoff {
        MessageKind::Handoff
    } else {
        MessageKind::Message
    };

    let replied: Option<(Uuid, ActorKind)> = match input.reply_to {
        Some(id) => Some(
            sqlx::query_as("SELECT sender_id, sender_kind FROM messages WHERE id = $1 AND thread_id = $2")
                .bind(id)
                .bind(thread_id)
                .fetch_optional(db)
                .await?
                .ok_or_else(|| AppError::bad_request("reply_to must be a message of the same thread"))?,
        ),
        None => None,
    };
    let recipient = match (&input.to, replied) {
        (Some(a), _) => Some(resolve_recipient(db, actor, thread.project_id, a).await?),
        (None, Some((user_id, kind))) if !(user_id == actor.id() && kind == actor.kind) => {
            Some(Recipient { user_id, kind })
        }
        _ => None,
    };
    validate_addressing(kind, recipient).map_err(AppError::bad_request)?;

    let mut tx = db.begin().await?;
    let id = insert_message(&mut *tx, thread_id, actor, recipient, kind, &body, input.reply_to).await?;
    if thread.status == ThreadStatus::Closed {
        sqlx::query("UPDATE threads SET status = 'open' WHERE id = $1")
            .bind(thread_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    load_message(db, id).await
}

/// A human answers a handoff. The decision is routed back to whoever asked.
pub async fn resolve_handoff(
    db: &PgPool,
    actor: &Actor,
    message_id: Uuid,
    decision: &str,
) -> AppResult<MessageView> {
    #[derive(sqlx::FromRow)]
    struct Handoff {
        thread_id: Uuid,
        sender_id: Uuid,
        sender_kind: ActorKind,
        recipient_id: Option<Uuid>,
        kind: MessageKind,
        resolved_at: Option<chrono::DateTime<chrono::Utc>>,
    }
    let h: Handoff = sqlx::query_as(
        "SELECT thread_id, sender_id, sender_kind, recipient_id, kind, resolved_at FROM messages WHERE id = $1",
    )
    .bind(message_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::not_found("message not found"))?;
    if h.kind != MessageKind::Handoff {
        return Err(AppError::bad_request("this message is not a handoff"));
    }
    if h.resolved_at.is_some() {
        return Err(AppError::conflict("this handoff has already been resolved"));
    }
    if h.recipient_id != Some(actor.id()) {
        return Err(AppError::forbidden(
            "only the person this handoff is addressed to can resolve it",
        ));
    }
    let body = super::required_text("decision", decision, MAX_BODY_CHARS)?;
    let human = actor.as_kind(ActorKind::Human);
    let back_to = Recipient {
        user_id: h.sender_id,
        kind: h.sender_kind,
    };

    let mut tx = db.begin().await?;
    let id = insert_message(
        &mut *tx,
        h.thread_id,
        &human,
        Some(back_to),
        MessageKind::Decision,
        &body,
        Some(message_id),
    )
    .await?;
    sqlx::query(
        "UPDATE messages SET resolved_at = now(), resolved_by = $2, read_at = coalesce(read_at, now()) WHERE id = $1",
    )
    .bind(message_id)
    .bind(actor.id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    load_message(db, id).await
}

pub async fn set_thread_status(
    db: &PgPool,
    actor: &Actor,
    thread_id: Uuid,
    status: ThreadStatus,
) -> AppResult<ThreadDetail> {
    let thread = load_thread(db, thread_id).await?;
    access::load_project(db, actor, thread.project_id).await?;
    sqlx::query("UPDATE threads SET status = $2, updated_at = now() WHERE id = $1")
        .bind(thread_id)
        .bind(status)
        .execute(db)
        .await?;
    get_thread(db, actor, thread_id, false).await
}

/// Messages waiting for `user_id` (as a human, as an agent, or both).
pub async fn inbox(db: &PgPool, user_id: Uuid, filter: InboxFilter) -> AppResult<Vec<InboxItem>> {
    Ok(sqlx::query_as(&format!(
        "{INBOX_SELECT}
         WHERE m.recipient_id = $1
           AND ($2::text IS NULL OR m.recipient_kind = $2)
           AND ($3 OR m.read_at IS NULL)
         ORDER BY m.created_at DESC LIMIT $4"
    ))
    .bind(user_id)
    .bind(filter.for_kind)
    .bind(filter.include_read)
    .bind(filter.limit.unwrap_or(50).clamp(1, 200))
    .fetch_all(db)
    .await?)
}

/// Open handoffs. `asked_by_me = false`: questions waiting for *my* decision.
/// `asked_by_me = true`: questions I (or my agent) raised that others still owe an answer to.
pub async fn open_handoffs(db: &PgPool, user_id: Uuid, asked_by_me: bool) -> AppResult<Vec<InboxItem>> {
    let column = if asked_by_me {
        "m.sender_id"
    } else {
        "m.recipient_id"
    };
    Ok(sqlx::query_as(&format!(
        "{INBOX_SELECT}
         WHERE {column} = $1 AND m.kind = 'handoff' AND m.resolved_at IS NULL
         ORDER BY m.created_at"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

pub async fn unread_counts(db: &PgPool, user_id: Uuid) -> AppResult<(i64, i64)> {
    Ok(sqlx::query_as(
        "SELECT count(*) FILTER (WHERE recipient_kind = 'human'), count(*) FILTER (WHERE recipient_kind = 'agent')
         FROM messages WHERE recipient_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?)
}

/// Marks messages addressed to `user_id` as read. Returns how many changed.
pub async fn mark_read(db: &PgPool, user_id: Uuid, ids: &[Uuid]) -> AppResult<u64> {
    Ok(sqlx::query(
        "UPDATE messages SET read_at = now() WHERE id = ANY($2) AND recipient_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .bind(ids)
    .execute(db)
    .await?
    .rows_affected())
}

async fn resolve_recipient(
    db: &PgPool,
    actor: &Actor,
    project_id: Uuid,
    a: &Addressee,
) -> AppResult<Recipient> {
    let user = users::resolve(db, &a.user).await?;
    if user.id == actor.id() && a.kind == actor.kind {
        return Err(AppError::bad_request(
            "you cannot address yourself; to reach your own human/agent use the other kind",
        ));
    }
    let project = access::load_project(db, actor, project_id).await?.project;
    if !access::membership_of(db, user.id, user.role, &project)
        .await?
        .can_view()
    {
        return Err(AppError::bad_request(format!(
            "{} cannot see project {}; ask its owner to add them first",
            user.username, project.key
        )));
    }
    Ok(Recipient {
        user_id: user.id,
        kind: a.kind,
    })
}

async fn insert_message(
    conn: &mut PgConnection,
    thread_id: Uuid,
    sender: &Actor,
    recipient: Option<Recipient>,
    kind: MessageKind,
    body: &str,
    reply_to: Option<Uuid>,
) -> AppResult<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO messages (id, thread_id, sender_id, sender_kind, recipient_id, recipient_kind, kind, body, reply_to)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(thread_id)
    .bind(sender.id())
    .bind(sender.kind)
    .bind(recipient.map(|r| r.user_id))
    .bind(recipient.map(|r| r.kind))
    .bind(kind)
    .bind(body)
    .bind(reply_to)
    .execute(&mut *conn)
    .await?;
    sqlx::query("UPDATE threads SET updated_at = now() WHERE id = $1")
        .bind(thread_id)
        .execute(&mut *conn)
        .await?;
    Ok(id)
}

async fn load_thread(db: &PgPool, id: Uuid) -> AppResult<Thread> {
    sqlx::query_as("SELECT id, project_id, task_id, title, status FROM threads WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found("thread not found"))
}

async fn load_message(db: &PgPool, id: Uuid) -> AppResult<MessageView> {
    Ok(sqlx::query_as(&format!(
        "SELECT {MESSAGE_VIEW_COLUMNS} FROM messages m WHERE m.id = $1"
    ))
    .bind(id)
    .fetch_one(db)
    .await?)
}
