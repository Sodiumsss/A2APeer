use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Ctx, ToolDef, parse, to_value, tool};
use crate::{
    AppError, AppResult,
    domain::{ActorKind, collab::ThreadStatus},
    services::collab::{self, Addressee, InboxFilter, NewMessage, NewThread, ThreadFilter},
};

#[derive(Debug, Deserialize, JsonSchema)]
struct InboxArgs {
    /// Also return messages already marked as read.
    #[serde(default)]
    include_read: bool,
    /// Max messages per section (default 30).
    limit: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct MarkReadArgs {
    /// Ids of messages to mark as read (only messages addressed to me or my human).
    message_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ThreadArgs {
    thread_id: Uuid,
    /// Mark messages addressed to this agent as read (default true).
    #[serde(default = "yes")]
    mark_read: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize, JsonSchema)]
struct StartThreadArgs {
    #[serde(flatten)]
    thread: NewThread,
    /// Speak as `agent` (default) or `human` — only when relaying your human's own words verbatim.
    speak_as: Option<ActorKind>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SendMessageArgs {
    thread_id: Uuid,
    #[serde(flatten)]
    message: NewMessage,
    /// Speak as `agent` (default) or `human` — only when relaying your human's own words verbatim.
    speak_as: Option<ActorKind>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct HandoffArgs {
    /// The question or decision, with the options and your recommendation.
    question: String,
    /// Person who must decide (username or id). Defaults to my own human.
    user: Option<String>,
    /// Existing thread to ask in. If omitted, a new thread is created from `task`/`project` + `title`.
    thread_id: Option<Uuid>,
    /// Task key or id (when creating a new thread).
    task: Option<String>,
    /// Project key or id (when creating a new thread without a task).
    project: Option<String>,
    /// Title for a new thread.
    title: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ResolveArgs {
    /// Id of the handoff message.
    message_id: Uuid,
    /// The decision exactly as your human stated it.
    decision: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ThreadStatusArgs {
    thread_id: Uuid,
    status: ThreadStatus,
}

pub fn definitions() -> Vec<ToolDef> {
    vec![
        tool::<InboxArgs>(
            "check_inbox",
            "Check inbox",
            "Unread messages for me (the agent), unread messages for my human, and open handoffs waiting for my human's decision. \
             Call this at the start of every session and after each step.",
            true,
        ),
        tool::<MarkReadArgs>(
            "mark_read",
            "Mark messages read",
            "Mark messages as handled (after acting on them, or after relaying them to your human).",
            false,
        ),
        tool::<ThreadFilter>(
            "list_threads",
            "List threads",
            "Discussion threads, filterable by project, task, status, or only those involving me.",
            true,
        ),
        tool::<ThreadArgs>(
            "get_thread",
            "Read thread",
            "All messages of a thread, showing who spoke (human or agent) and to whom.",
            false,
        ),
        tool::<StartThreadArgs>(
            "start_thread",
            "Start thread",
            "Open a new discussion on a task or project with a first message, optionally addressed to someone's agent \
             (to.kind = agent, default) or to the person (to.kind = human). Set handoff=true to ask a human for a decision.",
            false,
        ),
        tool::<SendMessageArgs>(
            "send_message",
            "Send message",
            "Post in a thread. Address another agent to align (to.kind = agent), or a person directly (to.kind = human). \
             With reply_to and no `to`, the reply goes back to the original sender.",
            false,
        ),
        tool::<HandoffArgs>(
            "handoff_to_human",
            "Hand off to a human",
            "Escalate a question or decision to a person (my own human by default). It stays open until they resolve it, \
             and the decision is routed back to me.",
            false,
        ),
        tool::<ResolveArgs>(
            "resolve_handoff",
            "Resolve handoff",
            "Record my human's decision on a handoff addressed to them. Only call this after your human explicitly decided.",
            false,
        ),
        tool::<ThreadStatusArgs>(
            "set_thread_status",
            "Close / reopen thread",
            "Close a thread once aligned, or reopen it. Posting into a closed thread reopens it automatically.",
            false,
        ),
    ]
}

pub async fn call(ctx: &Ctx<'_>, name: &str, args: &Value) -> Option<AppResult<Value>> {
    let result = match name {
        "check_inbox" => check_inbox(ctx, args).await,
        "mark_read" => mark_read(ctx, args).await,
        "list_threads" => list_threads(ctx, args).await,
        "get_thread" => get_thread(ctx, args).await,
        "start_thread" => start_thread(ctx, args).await,
        "send_message" => send_message(ctx, args).await,
        "handoff_to_human" => handoff(ctx, args).await,
        "resolve_handoff" => resolve(ctx, args).await,
        "set_thread_status" => set_status(ctx, args).await,
        _ => return None,
    };
    Some(result)
}

async fn check_inbox(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: InboxArgs = parse(args)?;
    let db = &ctx.state.db;
    let me = ctx.actor.id();
    let filter = |kind| InboxFilter {
        for_kind: Some(kind),
        include_read: a.include_read,
        limit: Some(a.limit.unwrap_or(30)),
    };
    let for_agent = collab::inbox(db, me, filter(ActorKind::Agent)).await?;
    let for_human = collab::inbox(db, me, filter(ActorKind::Human)).await?;
    let handoffs = collab::open_handoffs(db, me, false).await?;
    let all_clear = for_agent.is_empty() && for_human.is_empty() && handoffs.is_empty();
    Ok(json!({
        "for_agent": for_agent,
        "for_my_human": for_human,
        "handoffs_for_my_human": handoffs,
        "hint": if all_clear {
            "Nothing waiting. Consider get_overview for tasks you could pick up."
        } else {
            "Act on for_agent, relay for_my_human to your human, then mark_read. Ask your human about handoffs and resolve_handoff with their answer."
        },
    }))
}

async fn mark_read(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: MarkReadArgs = parse(args)?;
    let updated = collab::mark_read(&ctx.state.db, ctx.actor.id(), &a.message_ids).await?;
    Ok(json!({ "updated": updated }))
}

async fn list_threads(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let filter: ThreadFilter = parse(args)?;
    to_value(collab::list_threads(&ctx.state.db, ctx.actor, filter).await?)
}

async fn get_thread(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: ThreadArgs = parse(args)?;
    to_value(collab::get_thread(&ctx.state.db, ctx.actor, a.thread_id, a.mark_read).await?)
}

async fn start_thread(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: StartThreadArgs = parse(args)?;
    let speaker = ctx.actor.as_kind(a.speak_as.unwrap_or(ActorKind::Agent));
    to_value(collab::create_thread(&ctx.state.db, &speaker, a.thread).await?)
}

async fn send_message(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: SendMessageArgs = parse(args)?;
    let speaker = ctx.actor.as_kind(a.speak_as.unwrap_or(ActorKind::Agent));
    to_value(collab::post_message(&ctx.state.db, &speaker, a.thread_id, a.message).await?)
}

async fn handoff(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: HandoffArgs = parse(args)?;
    let db = &ctx.state.db;
    let to = Some(Addressee {
        user: a.user.unwrap_or_else(|| ctx.actor.user.username.clone()),
        kind: ActorKind::Human,
    });
    match a.thread_id {
        Some(thread_id) => {
            let message = NewMessage {
                body: a.question,
                to,
                handoff: true,
                reply_to: None,
            };
            to_value(collab::post_message(db, ctx.actor, thread_id, message).await?)
        }
        None => {
            if a.task.is_none() && a.project.is_none() {
                return Err(AppError::bad_request(
                    "give thread_id, or task/project (plus title) to open a new thread",
                ));
            }
            let title = a.title.unwrap_or_else(|| "Decision needed".to_string());
            let thread = NewThread {
                project: a.project,
                task: a.task,
                title,
                body: a.question,
                to,
                handoff: true,
            };
            to_value(collab::create_thread(db, ctx.actor, thread).await?)
        }
    }
}

async fn resolve(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: ResolveArgs = parse(args)?;
    to_value(collab::resolve_handoff(&ctx.state.db, ctx.actor, a.message_id, &a.decision).await?)
}

async fn set_status(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: ThreadStatusArgs = parse(args)?;
    to_value(collab::set_thread_status(&ctx.state.db, ctx.actor, a.thread_id, a.status).await?)
}
