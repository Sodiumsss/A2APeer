-- A2APeer initial schema.
-- Enumerations are stored as TEXT guarded by CHECK constraints so that adding a
-- value later is a one-line migration.

CREATE TABLE users (
    id            UUID PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,
    display_name  TEXT NOT NULL,
    email         TEXT,
    role          TEXT NOT NULL CHECK (role IN ('admin', 'manager', 'engineer')),
    password_hash TEXT NOT NULL,
    is_active     BOOLEAN NOT NULL DEFAULT TRUE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Both web sessions and agent (MCP) access tokens. Only a SHA-256 of the token
-- is stored; the plaintext is shown exactly once on creation.
CREATE TABLE api_tokens (
    id           UUID PRIMARY KEY,
    user_id      UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind         TEXT NOT NULL CHECK (kind IN ('session', 'agent')),
    name         TEXT NOT NULL,
    token_prefix TEXT NOT NULL,
    token_hash   TEXT NOT NULL UNIQUE,
    created_by   UUID REFERENCES users (id) ON DELETE SET NULL,
    last_used_at TIMESTAMPTZ,
    expires_at   TIMESTAMPTZ,
    revoked_at   TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX api_tokens_user_kind_idx ON api_tokens (user_id, kind);

CREATE TABLE projects (
    id          UUID PRIMARY KEY,
    key         TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    owner_id    UUID NOT NULL REFERENCES users (id),
    created_by  UUID NOT NULL REFERENCES users (id),
    task_seq    INTEGER NOT NULL DEFAULT 0,
    archived_at TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE project_members (
    project_id UUID NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    added_by   UUID REFERENCES users (id) ON DELETE SET NULL,
    added_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (project_id, user_id)
);
CREATE INDEX project_members_user_idx ON project_members (user_id);

-- A task (需求). Lifecycle: pending (待分配) -> in_progress (进行中) -> done (已完成).
-- "pending" is exactly "nobody owns it yet".
CREATE TABLE tasks (
    id           UUID PRIMARY KEY,
    project_id   UUID NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    number       INTEGER NOT NULL,
    title        TEXT NOT NULL,
    description  TEXT NOT NULL,
    status       TEXT NOT NULL CHECK (status IN ('pending', 'in_progress', 'done')),
    assignee_id  UUID REFERENCES users (id),
    creator_id   UUID NOT NULL REFERENCES users (id),
    started_at   TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, number),
    CONSTRAINT tasks_pending_iff_unassigned CHECK ((status = 'pending') = (assignee_id IS NULL))
);
CREATE INDEX tasks_project_status_idx ON tasks (project_id, status);
CREATE INDEX tasks_assignee_status_idx ON tasks (assignee_id, status);

CREATE TABLE task_events (
    id         UUID PRIMARY KEY,
    task_id    UUID NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    actor_id   UUID NOT NULL REFERENCES users (id),
    actor_kind TEXT NOT NULL CHECK (actor_kind IN ('human', 'agent')),
    event      TEXT NOT NULL,
    detail     JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX task_events_task_idx ON task_events (task_id, created_at);

CREATE TABLE attachments (
    id           UUID PRIMARY KEY,
    uploader_id  UUID NOT NULL REFERENCES users (id),
    project_id   UUID REFERENCES projects (id) ON DELETE CASCADE,
    task_id      UUID REFERENCES tasks (id) ON DELETE SET NULL,
    filename     TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size_bytes   BIGINT NOT NULL,
    storage_key  TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX attachments_task_idx ON attachments (task_id);

-- Collaboration: a thread is a conversation scoped to a project and optionally a
-- task. Every message is spoken by an *actor* = (user, kind) where kind is the
-- human themself or their agent, and may be addressed to another actor.
CREATE TABLE threads (
    id              UUID PRIMARY KEY,
    project_id      UUID NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    task_id         UUID REFERENCES tasks (id) ON DELETE CASCADE,
    title           TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
    created_by      UUID NOT NULL REFERENCES users (id),
    created_by_kind TEXT NOT NULL CHECK (created_by_kind IN ('human', 'agent')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX threads_project_idx ON threads (project_id, updated_at DESC);
CREATE INDEX threads_task_idx ON threads (task_id);

CREATE TABLE messages (
    id             UUID PRIMARY KEY,
    thread_id      UUID NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
    sender_id      UUID NOT NULL REFERENCES users (id),
    sender_kind    TEXT NOT NULL CHECK (sender_kind IN ('human', 'agent')),
    recipient_id   UUID REFERENCES users (id),
    recipient_kind TEXT CHECK (recipient_kind IN ('human', 'agent')),
    kind           TEXT NOT NULL CHECK (kind IN ('message', 'handoff', 'decision')),
    body           TEXT NOT NULL,
    reply_to       UUID REFERENCES messages (id) ON DELETE SET NULL,
    read_at        TIMESTAMPTZ,
    resolved_at    TIMESTAMPTZ,
    resolved_by    UUID REFERENCES users (id),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT messages_recipient_pair CHECK ((recipient_id IS NULL) = (recipient_kind IS NULL)),
    CONSTRAINT messages_handoff_targets_human CHECK (kind <> 'handoff' OR recipient_kind = 'human')
);
CREATE INDEX messages_thread_idx ON messages (thread_id, created_at);
CREATE INDEX messages_inbox_idx ON messages (recipient_id, recipient_kind, read_at);

-- Compact JSON view of a user, used when composing API responses.
CREATE FUNCTION user_brief(uid UUID) RETURNS JSONB
LANGUAGE sql STABLE AS $$
    SELECT jsonb_build_object(
        'id', u.id,
        'username', u.username,
        'display_name', u.display_name,
        'role', u.role
    )
    FROM users u
    WHERE u.id = uid
$$;
