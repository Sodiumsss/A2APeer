use schemars::JsonSchema;
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    access::{self, ProjectAccess},
    sql::PROJECT_SUMMARY_SELECT,
    users,
};
use crate::{
    AppError, AppResult,
    domain::{
        Actor,
        project::{ProjectDetail, ProjectMember, ProjectPermissions, ProjectSummary, normalize_project_key},
    },
};

/// Resolves a project by UUID or key (e.g. `PAY`).
pub async fn resolve_id(db: &PgPool, reference: &str) -> AppResult<Uuid> {
    let reference = reference.trim();
    let id: Option<Uuid> = match Uuid::parse_str(reference) {
        Ok(id) => {
            sqlx::query_scalar("SELECT id FROM projects WHERE id = $1")
                .bind(id)
                .fetch_optional(db)
                .await?
        }
        Err(_) => {
            sqlx::query_scalar("SELECT id FROM projects WHERE key = upper($1)")
                .bind(reference)
                .fetch_optional(db)
                .await?
        }
    };
    id.ok_or_else(|| AppError::not_found(format!("project '{reference}' not found — use list_projects")))
}

pub async fn list(db: &PgPool, actor: &Actor, include_archived: bool) -> AppResult<Vec<ProjectSummary>> {
    Ok(sqlx::query_as(&format!(
        "{PROJECT_SUMMARY_SELECT}
         WHERE ($2 OR EXISTS (SELECT 1 FROM project_members m WHERE m.project_id = p.id AND m.user_id = $1))
           AND ($3 OR p.archived_at IS NULL)
         ORDER BY p.archived_at IS NOT NULL, p.updated_at DESC"
    ))
    .bind(actor.id())
    .bind(actor.role().sees_all_projects())
    .bind(include_archived)
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, actor: &Actor, reference: &str) -> AppResult<ProjectDetail> {
    let id = resolve_id(db, reference).await?;
    let access = access::load_project(db, actor, id).await?;
    detail(db, actor, &access).await
}

async fn detail(db: &PgPool, actor: &Actor, access: &ProjectAccess) -> AppResult<ProjectDetail> {
    let summary: ProjectSummary = sqlx::query_as(&format!("{PROJECT_SUMMARY_SELECT} WHERE p.id = $2"))
        .bind(actor.id())
        .bind(access.project.id)
        .fetch_one(db)
        .await?;
    let members: Vec<ProjectMember> = sqlx::query_as(
        "SELECT user_brief(m.user_id) AS user, m.added_at, (m.user_id = p.owner_id) AS is_owner
         FROM project_members m JOIN projects p ON p.id = m.project_id
         JOIN users u ON u.id = m.user_id
         WHERE m.project_id = $1
         ORDER BY (m.user_id = p.owner_id) DESC, u.username",
    )
    .bind(access.project.id)
    .fetch_all(db)
    .await?;
    Ok(ProjectDetail {
        summary,
        members,
        permissions: ProjectPermissions {
            manage: access.membership.can_manage(),
            create_tasks: access.membership.can_create_tasks(),
        },
    })
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewProject {
    /// Short uppercase key used in task references, e.g. `PAY` → `PAY-12`.
    pub key: String,
    pub name: String,
    /// What the project is about and why it exists.
    #[serde(default)]
    pub description: String,
    /// Project owner (负责人), username or id. Defaults to the creator.
    pub owner: Option<String>,
    /// Initial members (usernames or ids). Owner and creator are always added.
    #[serde(default)]
    pub members: Vec<String>,
}

pub async fn create(db: &PgPool, actor: &Actor, input: NewProject) -> AppResult<ProjectDetail> {
    if !actor.role().can_create_projects() {
        return Err(AppError::forbidden(
            "only managers and admins can create projects",
        ));
    }
    let key = normalize_project_key(&input.key).map_err(AppError::bad_request)?;
    let name = super::required_text("name", &input.name, 120)?;
    let owner_id = match &input.owner {
        Some(r) => users::resolve(db, r).await?.id,
        None => actor.id(),
    };
    let mut member_ids = vec![owner_id, actor.id()];
    for r in &input.members {
        member_ids.push(users::resolve(db, r).await?.id);
    }

    let id = Uuid::new_v4();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO projects (id, key, name, description, owner_id, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(&key)
    .bind(name)
    .bind(input.description.trim())
    .bind(owner_id)
    .bind(actor.id())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO project_members (project_id, user_id, added_by)
         SELECT $1, uid, $3 FROM unnest($2::uuid[]) AS uid ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(&member_ids)
    .bind(actor.id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    get(db, actor, &key).await
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct UpdateProject {
    pub name: Option<String>,
    pub description: Option<String>,
    /// New owner (负责人), username or id. They are added as a member automatically.
    pub owner: Option<String>,
    /// Archive (true) or restore (false) the project.
    pub archived: Option<bool>,
}

pub async fn update(
    db: &PgPool,
    actor: &Actor,
    reference: &str,
    input: UpdateProject,
) -> AppResult<ProjectDetail> {
    let access = load_managed(db, actor, reference).await?;
    let p = &access.project;
    let name = match &input.name {
        Some(n) => super::required_text("name", n, 120)?,
        None => p.name.clone(),
    };
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or(&p.description)
        .to_string();
    let owner_id = match &input.owner {
        Some(r) => users::resolve(db, r).await?.id,
        None => p.owner_id,
    };
    let archived = input.archived.unwrap_or(p.archived_at.is_some());

    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE projects SET name = $2, description = $3, owner_id = $4,
                archived_at = CASE WHEN $5 THEN coalesce(archived_at, now()) ELSE NULL END,
                updated_at = now()
         WHERE id = $1",
    )
    .bind(p.id)
    .bind(name)
    .bind(description)
    .bind(owner_id)
    .bind(archived)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO project_members (project_id, user_id, added_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(p.id)
        .bind(owner_id)
        .bind(actor.id())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let access = access::load_project(db, actor, p.id).await?;
    detail(db, actor, &access).await
}

pub async fn add_member(
    db: &PgPool,
    actor: &Actor,
    reference: &str,
    user_ref: &str,
) -> AppResult<ProjectDetail> {
    let access = load_managed(db, actor, reference).await?;
    let user = users::resolve(db, user_ref).await?;
    sqlx::query("INSERT INTO project_members (project_id, user_id, added_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(access.project.id)
        .bind(user.id)
        .bind(actor.id())
        .execute(db)
        .await?;
    detail(db, actor, &access).await
}

pub async fn remove_member(
    db: &PgPool,
    actor: &Actor,
    reference: &str,
    user_ref: &str,
) -> AppResult<ProjectDetail> {
    let access = load_managed(db, actor, reference).await?;
    let user = users::resolve(db, user_ref).await?;
    if user.id == access.project.owner_id {
        return Err(AppError::bad_request(
            "cannot remove the project owner; transfer ownership first",
        ));
    }
    let open_tasks: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM tasks WHERE project_id = $1 AND assignee_id = $2 AND status = 'in_progress'",
    )
    .bind(access.project.id)
    .bind(user.id)
    .fetch_one(db)
    .await?;
    if open_tasks > 0 {
        return Err(AppError::conflict(format!(
            "{} still has {open_tasks} task(s) in progress here; reassign or unassign them first",
            user.username
        )));
    }
    sqlx::query("DELETE FROM project_members WHERE project_id = $1 AND user_id = $2")
        .bind(access.project.id)
        .bind(user.id)
        .execute(db)
        .await?;
    detail(db, actor, &access).await
}

async fn load_managed(db: &PgPool, actor: &Actor, reference: &str) -> AppResult<ProjectAccess> {
    let id = resolve_id(db, reference).await?;
    let access = access::load_project(db, actor, id).await?;
    if !access.membership.can_manage() {
        return Err(AppError::forbidden(format!(
            "only the owner of {}, its managers or an admin can do this",
            access.project.key
        )));
    }
    Ok(access)
}
