//! Shared SELECT fragments that produce the API view types.

pub const PROJECT_SUMMARY_SELECT: &str = r#"
SELECT p.id, p.key, p.name, p.description,
       user_brief(p.owner_id) AS owner,
       (SELECT count(*) FROM project_members m WHERE m.project_id = p.id) AS member_count,
       (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.status = 'pending') AS pending_count,
       (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.status = 'in_progress') AS in_progress_count,
       (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.status = 'done') AS done_count,
       EXISTS (SELECT 1 FROM project_members m WHERE m.project_id = p.id AND m.user_id = $1) AS is_member,
       p.archived_at, p.created_at, p.updated_at
FROM projects p
"#;

pub const TASK_VIEW_SELECT: &str = r#"
SELECT t.id, (p.key || '-' || t.number) AS key, t.number,
       t.project_id, p.key AS project_key, p.name AS project_name,
       t.title, t.description, t.status,
       user_brief(t.assignee_id) AS assignee,
       user_brief(t.creator_id) AS creator,
       t.started_at, t.completed_at, t.created_at, t.updated_at
FROM tasks t
JOIN projects p ON p.id = t.project_id
"#;

pub const THREAD_SUMMARY_SELECT: &str = r#"
SELECT th.id, th.project_id, p.key AS project_key, th.task_id,
       CASE WHEN t.id IS NULL THEN NULL ELSE p.key || '-' || t.number END AS task_key,
       th.title, th.status,
       user_brief(th.created_by) AS created_by, th.created_by_kind,
       (SELECT count(*) FROM messages m WHERE m.thread_id = th.id) AS message_count,
       (SELECT count(*) FROM messages m
         WHERE m.thread_id = th.id AND m.kind = 'handoff' AND m.resolved_at IS NULL) AS open_handoffs,
       th.created_at, th.updated_at
FROM threads th
JOIN projects p ON p.id = th.project_id
LEFT JOIN tasks t ON t.id = th.task_id
"#;

pub const MESSAGE_VIEW_COLUMNS: &str = r#"
       m.id, m.thread_id,
       user_brief(m.sender_id) AS sender, m.sender_kind,
       user_brief(m.recipient_id) AS recipient, m.recipient_kind,
       m.kind, m.body, m.reply_to, m.read_at, m.resolved_at,
       user_brief(m.resolved_by) AS resolved_by, m.created_at
"#;

pub const INBOX_SELECT: &str = r#"
SELECT
       m.id, m.thread_id,
       user_brief(m.sender_id) AS sender, m.sender_kind,
       user_brief(m.recipient_id) AS recipient, m.recipient_kind,
       m.kind, m.body, m.reply_to, m.read_at, m.resolved_at,
       user_brief(m.resolved_by) AS resolved_by, m.created_at,
       th.title AS thread_title, p.key AS project_key,
       CASE WHEN t.id IS NULL THEN NULL ELSE p.key || '-' || t.number END AS task_key
FROM messages m
JOIN threads th ON th.id = m.thread_id
JOIN projects p ON p.id = th.project_id
LEFT JOIN tasks t ON t.id = th.task_id
"#;
