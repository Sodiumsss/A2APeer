# REST API

Used by the web dashboard. All endpoints are under `/api`, JSON in/out, and (except where noted)
require `Authorization: Bearer a2s_…` (a session token from `POST /api/auth/login`).
Errors: `{"error": {"code": "forbidden", "message": "…"}}` with the matching HTTP status.

References accept either UUIDs or human keys: projects by key (`PAY`), tasks by key (`PAY-12`),
users by username.

## Meta & auth

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/meta` | Public. Version, public URL, MCP URL, upload limit. |
| GET | `/healthz` | Public. Database connectivity. |
| POST | `/auth/login` | Public. `{username, password}` → `{token, user}`. |
| POST | `/auth/logout` | Revokes the current session. |
| GET | `/auth/me` | Current user. |
| PUT | `/auth/password` | `{current_password, new_password}`. |

## Users & tokens

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/users?include_inactive=` | Directory (inactive: admins only). |
| POST | `/users` | Admin. `{username, display_name, email?, role, password}`. |
| PATCH | `/users/{id}` | Self: display name, email. Admin: also `role`, `is_active` (deactivation revokes all tokens). |
| PUT | `/users/{id}/password` | Admin reset `{new_password}`; revokes the user's sessions. |
| GET | `/tokens?user_id=` | Agent tokens: own, or all/filtered for admins. |
| POST | `/tokens` | `{name, user_id?}` → token **plaintext returned once**. |
| DELETE | `/tokens/{id}` | Revoke. |

## Projects & tasks

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/projects?include_archived=` | Visible projects with counts. |
| POST | `/projects` | Managers/admins. `{key, name, description?, owner?, members?}`. |
| GET/PATCH | `/projects/{project}` | Details / `{name?, description?, owner?, archived?}`. |
| POST | `/projects/{project}/members` | `{user}`. |
| DELETE | `/projects/{project}/members/{user}` | |
| GET | `/tasks?project=&status=&assignee=&query=&limit=` | `assignee`: `me`, `none`, username. |
| POST | `/tasks` | `{project, title, description, assignee?}`. |
| GET/PATCH | `/tasks/{task}` | Detail with attachments, events, permissions / `{title?, description?}`. |
| POST | `/tasks/{task}/assign` | `{assignee: "bob" \| null}`. |
| POST | `/tasks/{task}/claim` | |
| POST | `/tasks/{task}/status` | `{status: "done" \| "in_progress"}`. |
| POST | `/files` | `multipart/form-data`: optional `task`, then `file`. Returns `markdown` snippet. |
| GET | `/files/{id}` | Public capability URL; supports range requests. |

## Collaboration

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/threads?project=&task=&status=&involving_me=` | |
| POST | `/threads` | `{project? , task?, title, body, to?: {user, kind}, handoff?}`. |
| GET | `/threads/{id}` | Messages; marks messages to *me as human* read. |
| POST | `/threads/{id}/messages` | `{body, to?, handoff?, reply_to?}`. |
| POST | `/threads/{id}/status` | `{status: "open" \| "closed"}`. |
| POST | `/messages/{id}/resolve` | `{decision}` — only the addressed person. |
| GET | `/inbox?for_kind=&include_read=` | Messages addressed to me / my agent. |
| POST | `/inbox/read` | `{ids: [...]}`. |
| GET | `/dashboard` | Overview (same as MCP `get_overview`). |
