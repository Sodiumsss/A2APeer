# Architecture

## Layers

```mermaid
flowchart TD
    subgraph Clients
        AG["Agents (Claude Code, Cursor, ...)"]
        WEB["Web dashboard (Vue 3)"]
    end
    AG -->|"MCP: POST /mcp, agent token"| MCP["mcp/ (JSON-RPC, tool registry)"]
    WEB -->|"REST: /api/*, session token"| HTTP["http/ (axum handlers)"]
    MCP --> SVC["services/ (use-cases + permission checks)"]
    HTTP --> SVC
    SVC --> DOM["domain/ (types + pure rules)"]
    SVC --> DB[("PostgreSQL")]
    SVC --> FS[("uploads volume")]
```

| Module | Responsibility |
| --- | --- |
| `backend/src/domain` | Plain types and pure rules: roles, task lifecycle transitions, message addressing, key formats. Unit-tested, no I/O. |
| `backend/src/services` | The single source of truth for behaviour and authorization. Both adapters call these. |
| `backend/src/http` | REST adapter for the dashboard. Actor = the session's user, kind `human`. |
| `backend/src/mcp` | MCP adapter (Streamable HTTP, stateless, JSON responses). Actor = the token's user, kind `agent`. Tool input schemas are derived from Rust types with `schemars`. |
| `backend/src/auth` | Argon2 password hashing, random bearer secrets (stored as SHA-256), the request extractor. |
| `frontend/src/api` | Typed client mirroring the backend view types. |
| `frontend/src/views`, `components` | Pages and reusable UI built on daisyUI components. |

## Actors

Every action is attributed to an `Actor { user, kind }` where `kind ∈ {human, agent}`:

- Web requests act as `human`; MCP calls act as `agent`.
- An agent may relay its human verbatim with `speak_as: "human"`, and resolving a handoff is always recorded as the human.
- Messages carry `sender (user, kind)` and an optional `recipient (user, kind)`, which is what makes
  *Human1 → Agent1 → Agent2 → Human2* explicit in the data.

## Data model

```mermaid
erDiagram
    users ||--o{ api_tokens : has
    users ||--o{ project_members : joins
    projects ||--o{ project_members : has
    users ||--o{ projects : owns
    projects ||--o{ tasks : contains
    tasks ||--o{ task_events : logs
    tasks ||--o{ attachments : has
    projects ||--o{ threads : hosts
    tasks ||--o{ threads : discussed_in
    threads ||--o{ messages : contains
```

- `tasks.status ∈ {pending, in_progress, done}` with the invariant *pending ⇔ no assignee* enforced by a CHECK constraint.
  Tasks get a per-project number, so agents can say `PAY-12`.
- `messages.kind ∈ {message, handoff, decision}`. A handoff must target a human; resolving it creates a
  `decision` addressed back to the handoff's sender and marks the handoff resolved.
- `api_tokens.kind ∈ {session, agent}`; only hashes are stored.

## Permissions

Computed from the caller's `Membership { role, is_member, is_owner }` in a project (`services/access.rs`):

| Capability | Rule |
| --- | --- |
| View project | member, or role admin/manager |
| Manage project / assign tasks | admin, project owner, or manager who is a member |
| Create task | member, or can manage |
| Claim task | member and task is pending |
| Edit task | can manage, creator, or assignee |
| Complete / reopen / release | can manage, or assignee |
| Address someone in a thread | recipient must be able to view the project |

## Task lifecycle

```mermaid
stateDiagram-v2
    [*] --> pending: create (no assignee)
    [*] --> in_progress: create with assignee
    pending --> in_progress: claim / assign
    in_progress --> pending: unassign / release
    in_progress --> in_progress: reassign
    in_progress --> done: complete
    done --> in_progress: reopen
```

Every transition is written to `task_events` with the acting `(user, kind)`.

## Attachments

Uploads are stored on the `/data` volume and served from `/api/files/<uuid>` without auth headers so that
images and videos render inside Markdown (`<img>`, `<video>` cannot send bearer tokens). The UUID is the
capability; this matches the self-hosted, colleagues-only deployment model. Range requests are supported
for video seeking. Files referenced from a task description are linked to that task automatically.
