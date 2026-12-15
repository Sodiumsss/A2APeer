// Mirrors of the backend view types (backend/src/domain).

export type Role = 'admin' | 'manager' | 'engineer'
export type ActorKind = 'human' | 'agent'
export type TaskStatus = 'pending' | 'in_progress' | 'done'
export type ThreadStatus = 'open' | 'closed'
export type MessageKind = 'message' | 'handoff' | 'decision'

export interface User {
  id: string
  username: string
  display_name: string
  email: string | null
  role: Role
  is_active: boolean
  created_at: string
  updated_at: string
}

export interface UserBrief {
  id: string
  username: string
  display_name: string
  role: Role
}

export interface ApiToken {
  id: string
  user_id: string
  kind: 'agent' | 'session'
  name: string
  token_prefix: string
  created_by: string | null
  last_used_at: string | null
  expires_at: string | null
  revoked_at: string | null
  created_at: string
  user?: UserBrief | null
}

export interface IssuedToken extends ApiToken {
  token: string
}

export interface ProjectSummary {
  id: string
  key: string
  name: string
  description: string
  owner: UserBrief | null
  member_count: number
  pending_count: number
  in_progress_count: number
  done_count: number
  is_member: boolean
  archived_at: string | null
  created_at: string
  updated_at: string
}

export interface ProjectMember {
  user: UserBrief
  added_at: string
  is_owner: boolean
}

export interface ProjectDetail extends ProjectSummary {
  members: ProjectMember[]
  permissions: { manage: boolean; create_tasks: boolean }
}

export interface Task {
  id: string
  key: string
  number: number
  project_id: string
  project_key: string
  project_name: string
  title: string
  description: string
  status: TaskStatus
  assignee: UserBrief | null
  creator: UserBrief | null
  started_at: string | null
  completed_at: string | null
  created_at: string
  updated_at: string
}

export interface Attachment {
  id: string
  filename: string
  content_type: string
  size_bytes: number
  task_id: string | null
  path: string
  url: string
  markdown: string
  created_at: string
}

export interface TaskEvent {
  id: string
  actor: UserBrief | null
  actor_kind: ActorKind
  event: string
  detail: Record<string, unknown>
  created_at: string
}

export interface TaskDetail extends Task {
  attachments: Attachment[]
  events: TaskEvent[]
  permissions: { edit: boolean; assign: boolean; claim: boolean; change_status: boolean }
}

export interface ThreadSummary {
  id: string
  project_id: string
  project_key: string
  task_id: string | null
  task_key: string | null
  title: string
  status: ThreadStatus
  created_by: UserBrief | null
  created_by_kind: ActorKind
  message_count: number
  open_handoffs: number
  created_at: string
  updated_at: string
}

export interface Message {
  id: string
  thread_id: string
  sender: UserBrief | null
  sender_kind: ActorKind
  recipient: UserBrief | null
  recipient_kind: ActorKind | null
  kind: MessageKind
  body: string
  reply_to: string | null
  read_at: string | null
  resolved_at: string | null
  resolved_by: UserBrief | null
  created_at: string
}

export interface ThreadDetail extends ThreadSummary {
  messages: Message[]
}

export interface InboxItem extends Message {
  thread_title: string
  project_key: string
  task_key: string | null
}

export interface ActivityItem {
  id: string
  actor: UserBrief | null
  actor_kind: ActorKind
  event: string
  detail: Record<string, unknown>
  task_key: string
  task_title: string
  project_key: string
  created_at: string
}

export interface Overview {
  my_tasks: Task[]
  claimable_tasks: Task[]
  unread_for_human: number
  unread_for_agent: number
  handoffs_for_me: InboxItem[]
  awaiting_others: InboxItem[]
  recent_activity: ActivityItem[]
}

export interface Meta {
  name: string
  version: string
  public_url: string
  mcp_url: string
  max_upload_bytes: number
}

export interface Addressee {
  user: string
  kind: ActorKind
}
