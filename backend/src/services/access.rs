//! Project-scoped authorization.

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppError, AppResult,
    domain::{Actor, Role, project::Project, task::TaskStatus},
};

/// A user's standing in one project. All permission rules are pure functions of it.
#[derive(Debug, Clone, Copy)]
pub struct Membership {
    pub role: Role,
    pub is_member: bool,
    pub is_owner: bool,
}

impl Membership {
    pub fn can_view(&self) -> bool {
        self.is_member || self.role.sees_all_projects()
    }

    /// Edit project, manage members, assign tasks: admins, the project owner
    /// (负责人) and managers who are part of the project.
    pub fn can_manage(&self) -> bool {
        self.role == Role::Admin || self.is_owner || (self.role == Role::Manager && self.is_member)
    }

    pub fn can_create_tasks(&self) -> bool {
        self.is_member || self.can_manage()
    }

    /// Engineers in the project may pick up unassigned work themselves.
    pub fn can_claim(&self, status: TaskStatus) -> bool {
        self.is_member && status == TaskStatus::Pending
    }

    pub fn can_edit_task(&self, user_id: Uuid, creator: Uuid, assignee: Option<Uuid>) -> bool {
        self.can_manage() || creator == user_id || assignee == Some(user_id)
    }

    /// Complete / reopen / release a task.
    pub fn can_change_status(&self, user_id: Uuid, assignee: Option<Uuid>) -> bool {
        self.can_manage() || assignee == Some(user_id)
    }
}

/// A project together with the caller's membership in it.
pub struct ProjectAccess {
    pub project: Project,
    pub membership: Membership,
}

/// Loads a project and checks that `actor` may see it.
pub async fn load_project(db: &PgPool, actor: &Actor, project_id: Uuid) -> AppResult<ProjectAccess> {
    let project: Project = sqlx::query_as(
        "SELECT id, key, name, description, owner_id, created_by, archived_at, created_at, updated_at
         FROM projects WHERE id = $1",
    )
    .bind(project_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::not_found("project not found"))?;
    let membership = membership_of(db, actor.id(), actor.role(), &project).await?;
    if !membership.can_view() {
        return Err(AppError::forbidden(format!(
            "you are not a member of project {}; ask its owner to add you",
            project.key
        )));
    }
    Ok(ProjectAccess { project, membership })
}

pub async fn membership_of(
    db: &PgPool,
    user_id: Uuid,
    role: Role,
    project: &Project,
) -> AppResult<Membership> {
    let is_member: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM project_members WHERE project_id = $1 AND user_id = $2)",
    )
    .bind(project.id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    Ok(Membership {
        role,
        is_member,
        is_owner: project.owner_id == user_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(role: Role, is_member: bool, is_owner: bool) -> Membership {
        Membership {
            role,
            is_member,
            is_owner,
        }
    }

    #[test]
    fn engineers_need_membership() {
        let outsider = m(Role::Engineer, false, false);
        assert!(!outsider.can_view());
        assert!(!outsider.can_create_tasks());
        assert!(!outsider.can_claim(TaskStatus::Pending));

        let member = m(Role::Engineer, true, false);
        assert!(member.can_view());
        assert!(member.can_create_tasks());
        assert!(member.can_claim(TaskStatus::Pending));
        assert!(!member.can_claim(TaskStatus::InProgress));
        assert!(!member.can_manage());
    }

    #[test]
    fn owner_manages_even_as_engineer() {
        assert!(m(Role::Engineer, true, true).can_manage());
    }

    #[test]
    fn managers_see_all_but_manage_only_their_projects() {
        let outside = m(Role::Manager, false, false);
        assert!(outside.can_view());
        assert!(!outside.can_manage());
        assert!(m(Role::Manager, true, false).can_manage());
        assert!(m(Role::Admin, false, false).can_manage());
    }

    #[test]
    fn assignee_controls_own_task() {
        let me = Uuid::new_v4();
        let other = Uuid::new_v4();
        let member = m(Role::Engineer, true, false);
        assert!(member.can_change_status(me, Some(me)));
        assert!(!member.can_change_status(me, Some(other)));
        assert!(member.can_edit_task(me, me, None));
        assert!(!member.can_edit_task(me, other, Some(other)));
    }
}
