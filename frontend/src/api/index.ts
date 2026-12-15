import { http } from './http'
import type {
  ActorKind,
  Addressee,
  ApiToken,
  Attachment,
  InboxItem,
  IssuedToken,
  Message,
  Meta,
  Overview,
  ProjectDetail,
  ProjectSummary,
  Role,
  Task,
  TaskDetail,
  TaskStatus,
  ThreadDetail,
  ThreadStatus,
  ThreadSummary,
  User,
} from './types'

const enc = encodeURIComponent

export const metaApi = {
  get: () => http.get<Meta>('/meta'),
}

export const authApi = {
  login: (username: string, password: string) =>
    http.post<{ token: string; user: User }>('/auth/login', { username, password }),
  logout: () => http.post<void>('/auth/logout'),
  me: () => http.get<User>('/auth/me'),
  changePassword: (current_password: string, new_password: string) =>
    http.put<void>('/auth/password', { current_password, new_password }),
}

export interface NewUserInput {
  username: string
  display_name: string
  email?: string | null
  role: Role
  password: string
}

export const usersApi = {
  list: (includeInactive = false) => http.get<User[]>('/users', { include_inactive: includeInactive }),
  create: (input: NewUserInput) => http.post<User>('/users', input),
  update: (id: string, input: Partial<Pick<User, 'display_name' | 'email' | 'role' | 'is_active'>>) =>
    http.patch<User>(`/users/${id}`, input),
  resetPassword: (id: string, new_password: string) => http.put<void>(`/users/${id}/password`, { new_password }),
}

export const tokensApi = {
  list: (userId?: string) => http.get<ApiToken[]>('/tokens', { user_id: userId }),
  issue: (name: string, userId?: string) => http.post<IssuedToken>('/tokens', { name, user_id: userId }),
  revoke: (id: string) => http.delete<void>(`/tokens/${id}`),
}

export interface ProjectInput {
  key: string
  name: string
  description?: string
  owner?: string | null
  members?: string[]
}

export const projectsApi = {
  list: (includeArchived = false) => http.get<ProjectSummary[]>('/projects', { include_archived: includeArchived }),
  get: (ref: string) => http.get<ProjectDetail>(`/projects/${enc(ref)}`),
  create: (input: ProjectInput) => http.post<ProjectDetail>('/projects', input),
  update: (ref: string, input: { name?: string; description?: string; owner?: string; archived?: boolean }) =>
    http.patch<ProjectDetail>(`/projects/${enc(ref)}`, input),
  addMember: (ref: string, user: string) => http.post<ProjectDetail>(`/projects/${enc(ref)}/members`, { user }),
  removeMember: (ref: string, user: string) =>
    http.delete<ProjectDetail>(`/projects/${enc(ref)}/members/${enc(user)}`),
}

export interface TaskQuery {
  project?: string
  status?: TaskStatus
  assignee?: string
  query?: string
  limit?: number
}

export const tasksApi = {
  list: (q: TaskQuery = {}) => http.get<Task[]>('/tasks', { ...q }),
  get: (ref: string) => http.get<TaskDetail>(`/tasks/${enc(ref)}`),
  create: (input: { project: string; title: string; description: string; assignee?: string | null }) =>
    http.post<TaskDetail>('/tasks', input),
  update: (ref: string, input: { title?: string; description?: string }) =>
    http.patch<TaskDetail>(`/tasks/${enc(ref)}`, input),
  assign: (ref: string, assignee: string | null) => http.post<TaskDetail>(`/tasks/${enc(ref)}/assign`, { assignee }),
  claim: (ref: string) => http.post<TaskDetail>(`/tasks/${enc(ref)}/claim`),
  setStatus: (ref: string, status: TaskStatus) => http.post<TaskDetail>(`/tasks/${enc(ref)}/status`, { status }),
}

export const filesApi = {
  upload: (file: File, task?: string) => {
    const form = new FormData()
    if (task) form.append('task', task)
    form.append('file', file)
    return http.post<Attachment>('/files', form)
  },
}

export interface ThreadQuery {
  project?: string
  task?: string
  status?: ThreadStatus
  involving_me?: boolean
  limit?: number
}

export interface NewThreadInput {
  project?: string
  task?: string
  title: string
  body: string
  to?: Addressee | null
  handoff?: boolean
}

export interface NewMessageInput {
  body: string
  to?: Addressee | null
  handoff?: boolean
  reply_to?: string | null
}

export const collabApi = {
  threads: (q: ThreadQuery = {}) => http.get<ThreadSummary[]>('/threads', { ...q }),
  thread: (id: string) => http.get<ThreadDetail>(`/threads/${id}`),
  createThread: (input: NewThreadInput) => http.post<ThreadDetail>('/threads', input),
  post: (threadId: string, input: NewMessageInput) => http.post<Message>(`/threads/${threadId}/messages`, input),
  setStatus: (threadId: string, status: ThreadStatus) =>
    http.post<ThreadDetail>(`/threads/${threadId}/status`, { status }),
  resolve: (messageId: string, decision: string) => http.post<Message>(`/messages/${messageId}/resolve`, { decision }),
  inbox: (q: { for_kind?: ActorKind; include_read?: boolean; limit?: number } = {}) =>
    http.get<InboxItem[]>('/inbox', { ...q }),
  markRead: (ids: string[]) => http.post<{ updated: number }>('/inbox/read', { ids }),
  overview: () => http.get<Overview>('/dashboard'),
}
