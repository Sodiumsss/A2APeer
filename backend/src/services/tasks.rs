use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgExecutor, PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use super::{
    access::{self, ProjectAccess},
    attachments, projects,
    sql::TASK_VIEW_SELECT,
    users,
};
use crate::{
    AppError, AppResult,
    domain::{
        Actor,
        task::{
            Task, TaskDetail, TaskEventView, TaskPermissions, TaskStatus, TaskView, parse_task_key,
            transition_assign, transition_set_status, transition_unassign,
        },
    },
};

const TASK_COLUMNS: &str =
    "t.id, t.project_id, t.number, t.title, t.description, t.status, t.assignee_id, t.creator_id";
const DESCRIPTION_HINT: &str = "description is required: explain WHY this task exists in the project \
     (background, goal, expected outcome). Images and videos can be embedded as Markdown links.";

/// Resolves a task by UUID or by key (`PAY-12`).
pub async fn resolve(db: &PgPool, reference: &str) -> AppResult<Task> {
    let reference = reference.trim().trim_start_matches('#');
    let task: Option<Task> = if let Ok(id) = Uuid::parse_str(reference) {
        sqlx::query_as(&format!("SELECT {TASK_COLUMNS} FROM tasks t WHERE t.id = $1"))
            .bind(id)
            .fetch_optional(db)
            .await?
    } else if let Some((key, number)) = parse_task_key(reference) {
        sqlx::query_as(&format!(
            "SELECT {TASK_COLUMNS} FROM tasks t JOIN projects p ON p.id = t.project_id
             WHERE p.key = $1 AND t.number = $2"
        ))
        .bind(key)
        .bind(number)
        .fetch_optional(db)
        .await?
    } else {
        return Err(AppError::bad_request(format!(
            "'{reference}' is not a task reference; use a key like PAY-12 or a UUID"
        )));
    };
    task.ok_or_else(|| AppError::not_found(format!("task '{reference}' not found")))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TaskFilter {
    /// Project key or id.
    pub project: Option<String>,
    pub status: Option<TaskStatus>,
    /// `me`, `none` (unassigned), or a username / user id.
    pub assignee: Option<String>,
    /// Case-insensitive text search in title and description.
    pub query: Option<String>,
    /// Max results (default 100, max 500).
    pub limit: Option<i64>,
}

pub async fn list(db: &PgPool, actor: &Actor, filter: TaskFilter) -> AppResult<Vec<TaskView>> {
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(TASK_VIEW_SELECT);
    qb.push(" WHERE TRUE");
    if !actor.role().sees_all_projects() {
        qb.push(
            " AND EXISTS (SELECT 1 FROM project_members m WHERE m.project_id = t.project_id AND m.user_id = ",
        )
        .push_bind(actor.id())
        .push(")");
    }
    match &filter.project {
        Some(reference) => {
            let id = projects::resolve_id(db, reference).await?;
            qb.push(" AND t.project_id = ").push_bind(id);
        }
        None => {
            qb.push(" AND p.archived_at IS NULL");
        }
    }
    if let Some(status) = filter.status {
        qb.push(" AND t.status = ").push_bind(status);
    }
    match filter.assignee.as_deref().map(str::trim) {
        None | Some("") => {}
        Some("me") => {
            qb.push(" AND t.assignee_id = ").push_bind(actor.id());
        }
        Some("none") => {
            qb.push(" AND t.assignee_id IS NULL");
        }
        Some(reference) => {
            let user = users::resolve(db, reference).await?;
            qb.push(" AND t.assignee_id = ").push_bind(user.id);
        }
    }
    if let Some(q) = filter.query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let pattern = format!(
            "%{}%",
            q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
        );
        qb.push(" AND (t.title ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR t.description ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
    qb.push(" ORDER BY t.updated_at DESC LIMIT ")
        .push_bind(filter.limit.unwrap_or(100).clamp(1, 500));
    Ok(qb.build_query_as().fetch_all(db).await?)
}

pub async fn get(db: &PgPool, public_url: &str, actor: &Actor, reference: &str) -> AppResult<TaskDetail> {
    let task = resolve(db, reference).await?;
    let access = access::load_project(db, actor, task.project_id).await?;
    detail(db, public_url, actor, &access, task.id).await
}

async fn detail(
    db: &PgPool,
    public_url: &str,
    actor: &Actor,
    access: &ProjectAccess,
    task_id: Uuid,
) -> AppResult<TaskDetail> {
    let view: TaskView = sqlx::query_as(&format!("{TASK_VIEW_SELECT} WHERE t.id = $1"))
        .bind(task_id)
        .fetch_one(db)
        .await?;
    let events: Vec<TaskEventView> = sqlx::query_as(
        "SELECT id, user_brief(actor_id) AS actor, actor_kind, event, detail, created_at
         FROM task_events WHERE task_id = $1 ORDER BY created_at",
    )
    .bind(task_id)
    .fetch_all(db)
    .await?;
    let attachments = attachments::list_for_task(db, public_url, task_id).await?;
    let m = access.membership;
    let assignee = view.assignee.as_ref().map(|a| a.id);
    let creator = view.creator.as_ref().map(|c| c.id).unwrap_or_default();
    let permissions = TaskPermissions {
        edit: m.can_edit_task(actor.id(), creator, assignee),
        assign: m.can_manage(),
        claim: m.can_claim(view.status),
        change_status: m.can_change_status(actor.id(), assignee),
    };
    Ok(TaskDetail {
        task: view,
        attachments,
        events,
        permissions,
    })
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewTask {
    /// Project key or id.
    pub project: String,
    pub title: String,
    /// Markdown. Must explain WHY this task exists in the project. Embed images /
    /// videos with the `markdown` returned by `upload_attachment`.
    pub description: String,
    /// Optional assignee (username or id). Assigning someone else requires
    /// manage rights on the project; anyone may assign themselves.
    pub assignee: Option<String>,
}

pub async fn create(db: &PgPool, public_url: &str, actor: &Actor, input: NewTask) -> AppResult<TaskDetail> {
    let project_id = projects::resolve_id(db, &input.project).await?;
    let access = access::load_project(db, actor, project_id).await?;
    if !access.membership.can_create_tasks() {
        return Err(AppError::forbidden(format!(
            "you must be a member of {} to create tasks there",
            access.project.key
        )));
    }
    if access.project.archived_at.is_some() {
        return Err(AppError::bad_request("project is archived"));
    }
    let title = super::required_text("title", &input.title, 200)?;
    let description = validate_description(&input.description)?;
    let assignee = match &input.assignee {
        Some(r) => {
            let user = users::resolve(db, r).await?;
            if user.id != actor.id() && !access.membership.can_manage() {
                return Err(AppError::forbidden(
                    "only the project owner or a manager can assign tasks to others",
                ));
            }
            Some(user)
        }
        None => None,
    };

    let id = Uuid::new_v4();
    let mut tx = db.begin().await?;
    let number: i32 = sqlx::query_scalar(
        "UPDATE projects SET task_seq = task_seq + 1, updated_at = now() WHERE id = $1 RETURNING task_seq",
    )
    .bind(project_id)
    .fetch_one(&mut *tx)
    .await?;
    let status = if assignee.is_some() {
        TaskStatus::InProgress
    } else {
        TaskStatus::Pending
    };
    sqlx::query(
        "INSERT INTO tasks (id, project_id, number, title, description, status, assignee_id, creator_id, started_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, CASE WHEN $7::uuid IS NULL THEN NULL ELSE now() END)",
    )
    .bind(id)
    .bind(project_id)
    .bind(number)
    .bind(&title)
    .bind(&description)
    .bind(status)
    .bind(assignee.as_ref().map(|u| u.id))
    .bind(actor.id())
    .execute(&mut *tx)
    .await?;
    record_event(&mut *tx, id, actor, "created", json!({ "title": title })).await?;
    if let Some(user) = &assignee {
        ensure_member(&mut *tx, project_id, user.id, actor.id()).await?;
        record_event(&mut *tx, id, actor, "assigned", json!({ "to": user.username })).await?;
    }
    attachments::link_from_markdown(&mut *tx, actor, id, project_id, &description).await?;
    tx.commit().await?;

    detail(db, public_url, actor, &access, id).await
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct UpdateTask {
    pub title: Option<String>,
    /// Replaces the whole description (Markdown).
    pub description: Option<String>,
}

pub async fn update(
    db: &PgPool,
    public_url: &str,
    actor: &Actor,
    reference: &str,
    input: UpdateTask,
) -> AppResult<TaskDetail> {
    let task = resolve(db, reference).await?;
    let access = access::load_project(db, actor, task.project_id).await?;
    if !access
        .membership
        .can_edit_task(actor.id(), task.creator_id, task.assignee_id)
    {
        return Err(AppError::forbidden(
            "only the creator, the assignee or a project manager can edit this task",
        ));
    }
    let title = match &input.title {
        Some(t) => super::required_text("title", t, 200)?,
        None => task.title.clone(),
    };
    let description = match &input.description {
        Some(d) => validate_description(d)?,
        None => task.description.clone(),
    };
    let mut changed = Vec::new();
    if title != task.title {
        changed.push("title");
    }
    if description != task.description {
        changed.push("description");
    }
    if changed.is_empty() {
        return detail(db, public_url, actor, &access, task.id).await;
    }

    let mut tx = db.begin().await?;
    sqlx::query("UPDATE tasks SET title = $2, description = $3, updated_at = now() WHERE id = $1")
        .bind(task.id)
        .bind(&title)
        .bind(&description)
        .execute(&mut *tx)
        .await?;
    record_event(&mut *tx, task.id, actor, "updated", json!({ "fields": changed })).await?;
    attachments::link_from_markdown(&mut *tx, actor, task.id, task.project_id, &description).await?;
    tx.commit().await?;

    detail(db, public_url, actor, &access, task.id).await
}

/// Assigns (`Some`) or unassigns (`None`) a task.
pub async fn assign(
    db: &PgPool,
    public_url: &str,
    actor: &Actor,
    reference: &str,
    assignee: Option<&str>,
) -> AppResult<TaskDetail> {
    let task = resolve(db, reference).await?;
    let access = access::load_project(db, actor, task.project_id).await?;

    let mut tx = db.begin().await?;
    match assignee {
        Some(user_ref) => {
            if !access.membership.can_manage() {
                return Err(AppError::forbidden(format!(
                    "only the owner of {}, its managers or an admin can assign tasks; \
                     members can claim unassigned tasks with claim_task",
                    access.project.key
                )));
            }
            let user = users::resolve(db, user_ref).await?;
            let next = transition_assign(task.status).map_err(AppError::bad_request)?;
            ensure_member(&mut *tx, task.project_id, user.id, actor.id()).await?;
            let changed = sqlx::query(
                "UPDATE tasks SET assignee_id = $2, status = $3, started_at = coalesce(started_at, now()), updated_at = now()
                 WHERE id = $1 AND status = $4",
            )
            .bind(task.id)
            .bind(user.id)
            .bind(next)
            .bind(task.status)
            .execute(&mut *tx)
            .await?
            .rows_affected();
            ensure_changed(changed)?;
            record_event(
                &mut *tx,
                task.id,
                actor,
                "assigned",
                json!({ "to": user.username }),
            )
            .await?;
        }
        None => {
            if !access.membership.can_change_status(actor.id(), task.assignee_id) {
                return Err(AppError::forbidden(
                    "only the assignee or a project manager can unassign this task",
                ));
            }
            let next = transition_unassign(task.status).map_err(AppError::bad_request)?;
            let changed = sqlx::query(
                "UPDATE tasks SET assignee_id = NULL, status = $2, updated_at = now() WHERE id = $1 AND status = $3",
            )
            .bind(task.id)
            .bind(next)
            .bind(task.status)
            .execute(&mut *tx)
            .await?
            .rows_affected();
            ensure_changed(changed)?;
            record_event(&mut *tx, task.id, actor, "unassigned", json!({})).await?;
        }
    }
    tx.commit().await?;
    detail(db, public_url, actor, &access, task.id).await
}

/// A project member takes an unassigned task (待分配 → 进行中).
pub async fn claim(db: &PgPool, public_url: &str, actor: &Actor, reference: &str) -> AppResult<TaskDetail> {
    let task = resolve(db, reference).await?;
    let access = access::load_project(db, actor, task.project_id).await?;
    if !access.membership.is_member {
        return Err(AppError::forbidden(format!(
            "join project {} before claiming its tasks",
            access.project.key
        )));
    }
    if task.status != TaskStatus::Pending {
        return Err(AppError::conflict(
            "task is already assigned; only unassigned tasks can be claimed",
        ));
    }
    let mut tx = db.begin().await?;
    let changed = sqlx::query(
        "UPDATE tasks SET assignee_id = $2, status = 'in_progress', started_at = coalesce(started_at, now()), updated_at = now()
         WHERE id = $1 AND status = 'pending'",
    )
    .bind(task.id)
    .bind(actor.id())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(AppError::conflict("someone claimed this task a moment ago"));
    }
    record_event(&mut *tx, task.id, actor, "claimed", json!({})).await?;
    tx.commit().await?;
    detail(db, public_url, actor, &access, task.id).await
}

/// Completes (`done`) or reopens (`in_progress`) a task.
pub async fn set_status(
    db: &PgPool,
    public_url: &str,
    actor: &Actor,
    reference: &str,
    target: TaskStatus,
) -> AppResult<TaskDetail> {
    let task = resolve(db, reference).await?;
    let access = access::load_project(db, actor, task.project_id).await?;
    if !access.membership.can_change_status(actor.id(), task.assignee_id) {
        return Err(AppError::forbidden(
            "only the assignee or a project manager can change the status",
        ));
    }
    let next = transition_set_status(task.status, target).map_err(AppError::bad_request)?;
    let mut tx = db.begin().await?;
    let changed = sqlx::query(
        "UPDATE tasks SET status = $2,
                completed_at = CASE WHEN $2 = 'done' THEN now() ELSE NULL END,
                updated_at = now()
         WHERE id = $1 AND status = $3",
    )
    .bind(task.id)
    .bind(next)
    .bind(task.status)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    ensure_changed(changed)?;
    record_event(
        &mut *tx,
        task.id,
        actor,
        "status_changed",
        json!({ "from": task.status.as_str(), "to": next.as_str() }),
    )
    .await?;
    tx.commit().await?;
    detail(db, public_url, actor, &access, task.id).await
}

pub async fn record_event<'e>(
    exec: impl PgExecutor<'e>,
    task_id: Uuid,
    actor: &Actor,
    event: &str,
    detail: Value,
) -> AppResult<()> {
    sqlx::query("INSERT INTO task_events (id, task_id, actor_id, actor_kind, event, detail) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(Uuid::new_v4())
        .bind(task_id)
        .bind(actor.id())
        .bind(actor.kind)
        .bind(event)
        .bind(detail)
        .execute(exec)
        .await?;
    Ok(())
}

/// Assigning someone to a task makes them a project member.
async fn ensure_member<'e>(
    exec: impl PgExecutor<'e>,
    project_id: Uuid,
    user_id: Uuid,
    added_by: Uuid,
) -> AppResult<()> {
    sqlx::query("INSERT INTO project_members (project_id, user_id, added_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(project_id)
        .bind(user_id)
        .bind(added_by)
        .execute(exec)
        .await?;
    Ok(())
}

fn ensure_changed(rows: u64) -> AppResult<()> {
    if rows == 0 {
        Err(AppError::conflict(
            "task was changed by someone else; fetch it again and retry",
        ))
    } else {
        Ok(())
    }
}

fn validate_description(raw: &str) -> AppResult<String> {
    let d = raw.trim();
    if d.is_empty() {
        return Err(AppError::bad_request(DESCRIPTION_HINT));
    }
    if d.chars().count() > 50_000 {
        return Err(AppError::bad_request(
            "description must be at most 50000 characters",
        ));
    }
    Ok(d.to_string())
}
