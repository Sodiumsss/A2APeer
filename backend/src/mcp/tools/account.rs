use serde_json::{Value, json};

use super::{Ctx, NoArgs, ToolDef, parse, to_value, tool};
use crate::{
    AppResult,
    domain::{Role, UserBrief},
    services::{dashboard, users},
};

pub fn definitions() -> Vec<ToolDef> {
    vec![
        tool::<NoArgs>(
            "whoami",
            "Who am I",
            "Shows which person this agent works for, their role and what that role may do.",
            true,
        ),
        tool::<NoArgs>(
            "get_overview",
            "What needs attention",
            "One-call briefing: my in-progress tasks, unassigned tasks I could claim, unread counts, \
             handoffs waiting for my human's decision, questions I raised that others still owe, and recent activity.",
            true,
        ),
        tool::<NoArgs>(
            "list_users",
            "List people",
            "Directory of active people (username, display name, role). Use usernames to address them or their agents.",
            true,
        ),
    ]
}

pub async fn call(ctx: &Ctx<'_>, name: &str, args: &Value) -> Option<AppResult<Value>> {
    let result = match name {
        "whoami" => whoami(ctx),
        "get_overview" => overview(ctx, args).await,
        "list_users" => list_users(ctx).await,
        _ => return None,
    };
    Some(result)
}

fn whoami(ctx: &Ctx<'_>) -> AppResult<Value> {
    let u = &ctx.actor.user;
    let capabilities = match u.role {
        Role::Admin => "everything, including account and token management (web dashboard only)",
        Role::Manager => {
            "create projects, appoint project owners, assign tasks in projects you belong to, plus everything engineers can do"
        }
        Role::Engineer => {
            "create tasks and claim unassigned ones in your projects, work on and complete your tasks, collaborate in threads"
        }
    };
    Ok(json!({
        "user": UserBrief::from(u),
        "acting_as": "agent",
        "role_capabilities": capabilities,
        "note": "Project owners (负责人) can additionally manage their project and assign its tasks.",
    }))
}

async fn overview(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let _: NoArgs = parse(args)?;
    to_value(dashboard::overview(&ctx.state.db, ctx.actor).await?)
}

async fn list_users(ctx: &Ctx<'_>) -> AppResult<Value> {
    let list = users::list(&ctx.state.db, false).await?;
    to_value(list.iter().map(UserBrief::from).collect::<Vec<_>>())
}
