use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Ctx, ToolDef, parse, to_value, tool, truncate_field};
use crate::{
    AppResult,
    domain::task::TaskStatus,
    services::{
        collab::{self, ThreadFilter},
        tasks::{self, NewTask, TaskFilter, UpdateTask},
    },
};

#[derive(Debug, Deserialize, JsonSchema)]
struct TaskArgs {
    /// Task key (e.g. `PAY-12`) or id.
    task: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct UpdateArgs {
    /// Task key or id.
    task: String,
    #[serde(flatten)]
    changes: UpdateTask,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AssignArgs {
    /// Task key or id.
    task: String,
    /// Username or user id of the new assignee. They join the project automatically.
    assignee: String,
}

pub fn definitions() -> Vec<ToolDef> {
    vec![
        tool::<TaskFilter>(
            "list_tasks",
            "List tasks",
            "Find tasks by project, status (pending = unassigned, in_progress, done), assignee (`me`, `none`, username) or text. \
             Descriptions are truncated; use get_task for the full context.",
            true,
        ),
        tool::<TaskArgs>(
            "get_task",
            "Get task context",
            "Full context for one task: why it exists (description), attachments with URLs, lifecycle history, \
             my permissions, and its discussion threads.",
            true,
        ),
        tool::<NewTask>(
            "create_task",
            "Create task",
            "Create a task (需求) in a project. The description MUST explain why this task exists in the project: \
             background, goal and expected outcome. Without an assignee it starts as pending (待分配).",
            false,
        ),
        tool::<UpdateArgs>(
            "update_task",
            "Update task",
            "Change the title or replace the description (creator, assignee or project manager).",
            false,
        ),
        tool::<AssignArgs>(
            "assign_task",
            "Assign task",
            "Give a task to someone (project owner, project managers, admins). Moves it to in_progress.",
            false,
        ),
        tool::<TaskArgs>(
            "unassign_task",
            "Unassign task",
            "Put an in-progress task back into the pool (pending). The assignee may release their own task.",
            false,
        ),
        tool::<TaskArgs>(
            "claim_task",
            "Claim task",
            "Take an unassigned (pending) task in one of my projects for myself. Moves it to in_progress.",
            false,
        ),
        tool::<TaskArgs>(
            "complete_task",
            "Complete task",
            "Mark an in-progress task as done (assignee or project manager).",
            false,
        ),
        tool::<TaskArgs>(
            "reopen_task",
            "Reopen task",
            "Move a done task back to in_progress (assignee or project manager).",
            false,
        ),
    ]
}

pub async fn call(ctx: &Ctx<'_>, name: &str, args: &Value) -> Option<AppResult<Value>> {
    let result = match name {
        "list_tasks" => list(ctx, args).await,
        "get_task" => get(ctx, args).await,
        "create_task" => create(ctx, args).await,
        "update_task" => update(ctx, args).await,
        "assign_task" => assign(ctx, args).await,
        "unassign_task" => unassign(ctx, args).await,
        "claim_task" => claim(ctx, args).await,
        "complete_task" => set_status(ctx, args, TaskStatus::Done).await,
        "reopen_task" => set_status(ctx, args, TaskStatus::InProgress).await,
        _ => return None,
    };
    Some(result)
}

fn public_url<'a>(ctx: &'a Ctx<'_>) -> &'a str {
    &ctx.state.config.public_url
}

async fn list(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let filter: TaskFilter = parse(args)?;
    let mut v = to_value(tasks::list(&ctx.state.db, ctx.actor, filter).await?)?;
    truncate_field(&mut v, "description", 300);
    Ok(v)
}

async fn get(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: TaskArgs = parse(args)?;
    let db = &ctx.state.db;
    let detail = tasks::get(db, public_url(ctx), ctx.actor, &a.task).await?;
    let threads = collab::list_threads(
        db,
        ctx.actor,
        ThreadFilter {
            task: Some(detail.task.id.to_string()),
            ..Default::default()
        },
    )
    .await?;
    let mut v = to_value(detail)?;
    v["threads"] = to_value(threads)?;
    Ok(v)
}

async fn create(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let input: NewTask = parse(args)?;
    to_value(tasks::create(&ctx.state.db, public_url(ctx), ctx.actor, input).await?)
}

async fn update(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: UpdateArgs = parse(args)?;
    to_value(tasks::update(&ctx.state.db, public_url(ctx), ctx.actor, &a.task, a.changes).await?)
}

async fn assign(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: AssignArgs = parse(args)?;
    to_value(
        tasks::assign(
            &ctx.state.db,
            public_url(ctx),
            ctx.actor,
            &a.task,
            Some(&a.assignee),
        )
        .await?,
    )
}

async fn unassign(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: TaskArgs = parse(args)?;
    to_value(tasks::assign(&ctx.state.db, public_url(ctx), ctx.actor, &a.task, None).await?)
}

async fn claim(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: TaskArgs = parse(args)?;
    to_value(tasks::claim(&ctx.state.db, public_url(ctx), ctx.actor, &a.task).await?)
}

async fn set_status(ctx: &Ctx<'_>, args: &Value, target: TaskStatus) -> AppResult<Value> {
    let a: TaskArgs = parse(args)?;
    to_value(tasks::set_status(&ctx.state.db, public_url(ctx), ctx.actor, &a.task, target).await?)
}
