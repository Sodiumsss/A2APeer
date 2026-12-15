use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Ctx, ToolDef, parse, to_value, tool, truncate_field};
use crate::{
    AppResult,
    services::projects::{self, NewProject, UpdateProject},
};

#[derive(Debug, Deserialize, JsonSchema)]
struct ListArgs {
    /// Include archived projects.
    #[serde(default)]
    include_archived: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ProjectArgs {
    /// Project key (e.g. `PAY`) or id.
    project: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct UpdateArgs {
    /// Project key or id.
    project: String,
    #[serde(flatten)]
    changes: UpdateProject,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct MemberArgs {
    /// Project key or id.
    project: String,
    /// Username or user id.
    user: String,
}

pub fn definitions() -> Vec<ToolDef> {
    vec![
        tool::<ListArgs>(
            "list_projects",
            "List projects",
            "Projects visible to me with owner and task counts per stage (pending / in_progress / done).",
            true,
        ),
        tool::<ProjectArgs>(
            "get_project",
            "Get project",
            "Project details: description, owner (负责人), members and what I am allowed to do there.",
            true,
        ),
        tool::<NewProject>(
            "create_project",
            "Create project",
            "Create a project (managers and admins only). The key prefixes task references, e.g. PAY → PAY-1.",
            false,
        ),
        tool::<UpdateArgs>(
            "update_project",
            "Update project",
            "Rename, re-describe, transfer ownership or archive a project (owner, project managers, admins).",
            false,
        ),
        tool::<MemberArgs>(
            "add_project_member",
            "Add project member",
            "Add a person to a project so they and their agent can see and work on it.",
            false,
        ),
        tool::<MemberArgs>(
            "remove_project_member",
            "Remove project member",
            "Remove a person from a project (they must not own in-progress tasks there).",
            false,
        ),
    ]
}

pub async fn call(ctx: &Ctx<'_>, name: &str, args: &Value) -> Option<AppResult<Value>> {
    let result = match name {
        "list_projects" => list(ctx, args).await,
        "get_project" => get(ctx, args).await,
        "create_project" => create(ctx, args).await,
        "update_project" => update(ctx, args).await,
        "add_project_member" => add_member(ctx, args).await,
        "remove_project_member" => remove_member(ctx, args).await,
        _ => return None,
    };
    Some(result)
}

async fn list(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: ListArgs = parse(args)?;
    let mut v = to_value(projects::list(&ctx.state.db, ctx.actor, a.include_archived).await?)?;
    truncate_field(&mut v, "description", 300);
    Ok(v)
}

async fn get(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: ProjectArgs = parse(args)?;
    to_value(projects::get(&ctx.state.db, ctx.actor, &a.project).await?)
}

async fn create(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let input: NewProject = parse(args)?;
    to_value(projects::create(&ctx.state.db, ctx.actor, input).await?)
}

async fn update(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: UpdateArgs = parse(args)?;
    to_value(projects::update(&ctx.state.db, ctx.actor, &a.project, a.changes).await?)
}

async fn add_member(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: MemberArgs = parse(args)?;
    to_value(projects::add_member(&ctx.state.db, ctx.actor, &a.project, &a.user).await?)
}

async fn remove_member(ctx: &Ctx<'_>, args: &Value) -> AppResult<Value> {
    let a: MemberArgs = parse(args)?;
    to_value(projects::remove_member(&ctx.state.db, ctx.actor, &a.project, &a.user).await?)
}
