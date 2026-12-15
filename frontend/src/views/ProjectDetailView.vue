<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { MessageSquarePlus, Plus, Search, Trash2 } from 'lucide-vue-next'
import { collabApi, projectsApi, tasksApi, usersApi } from '@/api'
import type { ProjectDetail, Task, ThreadSummary, User } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { usePolling } from '@/composables/usePolling'
import ActorChip from '@/components/common/ActorChip.vue'
import MarkdownView from '@/components/common/MarkdownView.vue'
import RoleBadge from '@/components/common/RoleBadge.vue'
import UserSelect from '@/components/common/UserSelect.vue'
import TaskBoard from '@/components/task/TaskBoard.vue'
import TaskFormModal from '@/components/task/TaskFormModal.vue'
import ThreadList from '@/components/collab/ThreadList.vue'
import NewThreadModal from '@/components/collab/NewThreadModal.vue'

const props = defineProps<{ projectKey: string }>()
const { t } = useI18n()
const toast = useToastStore()

const project = ref<ProjectDetail | null>(null)
const tasks = ref<Task[]>([])
const threads = ref<ThreadSummary[]>([])
const tab = ref<'board' | 'threads' | 'members' | 'settings'>('board')
const query = ref('')
const onlyMine = ref(false)
const error = ref('')

async function load() {
  try {
    const [p, ts, ths] = await Promise.all([
      projectsApi.get(props.projectKey),
      tasksApi.list({ project: props.projectKey, query: query.value, assignee: onlyMine.value ? 'me' : undefined, limit: 500 }),
      collabApi.threads({ project: props.projectKey }),
    ])
    project.value = p
    tasks.value = ts
    threads.value = ths
    error.value = ''
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}
usePolling(load, 20000)
watch(() => props.projectKey, load)
watch(onlyMine, load)

const members = computed(() => project.value?.members.map((m) => m.user) ?? [])
const showTaskForm = ref(false)
const showThreadForm = ref(false)

// --- members
const allUsers = ref<User[]>([])
const newMember = ref<string | null>(null)
const nonMembers = computed(() => allUsers.value.filter((u) => !members.value.some((m) => m.id === u.id)))
watch(tab, async (v) => {
  if ((v === 'members' || v === 'settings') && !allUsers.value.length) allUsers.value = await usersApi.list()
  if (v === 'settings' && project.value) {
    settings.value = { name: project.value.name, description: project.value.description, owner: project.value.owner?.username ?? null }
  }
})
async function addMember() {
  if (!newMember.value) return
  try {
    project.value = await projectsApi.addMember(props.projectKey, newMember.value)
    newMember.value = null
  } catch (e) {
    toast.error(e)
  }
}
async function removeMember(username: string) {
  try {
    project.value = await projectsApi.removeMember(props.projectKey, username)
  } catch (e) {
    toast.error(e)
  }
}

// --- settings
const settings = ref({ name: '', description: '', owner: null as string | null })
async function saveSettings() {
  try {
    project.value = await projectsApi.update(props.projectKey, { ...settings.value, owner: settings.value.owner ?? undefined })
    toast.success(t('common.saved'))
  } catch (e) {
    toast.error(e)
  }
}
async function toggleArchive() {
  if (!project.value) return
  try {
    project.value = await projectsApi.update(props.projectKey, { archived: !project.value.archived_at })
  } catch (e) {
    toast.error(e)
  }
}
</script>

<template>
  <div v-if="error" class="alert alert-error alert-soft">{{ error }}</div>
  <div v-else-if="!project" class="flex justify-center py-10"><span class="loading loading-dots" /></div>
  <div v-else class="flex flex-col gap-5">
    <div class="flex flex-col gap-2">
      <div class="breadcrumbs text-sm p-0">
        <ul>
          <li><RouterLink :to="{ name: 'projects' }">{{ t('projects.title') }}</RouterLink></li>
          <li class="font-mono">{{ project.key }}</li>
        </ul>
      </div>
      <div class="flex flex-wrap items-center gap-3">
        <h1 class="text-2xl font-bold">{{ project.name }}</h1>
        <span v-if="project.archived_at" class="badge badge-ghost">{{ t('projects.archived') }}</span>
        <span class="text-sm opacity-70 flex items-center gap-1">
          {{ t('projects.owner') }} <ActorChip :user="project.owner" kind="human" compact />
        </span>
      </div>
      <MarkdownView v-if="project.description" :source="project.description" class="opacity-80 max-w-3xl" />
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <div role="tablist" class="tabs tabs-border">
        <a role="tab" class="tab" :class="{ 'tab-active': tab === 'board' }" @click="tab = 'board'">{{ t('projects.board') }}</a>
        <a role="tab" class="tab" :class="{ 'tab-active': tab === 'threads' }" @click="tab = 'threads'">
          {{ t('projects.threads') }} <span class="badge badge-sm ml-1">{{ threads.length }}</span>
        </a>
        <a role="tab" class="tab" :class="{ 'tab-active': tab === 'members' }" @click="tab = 'members'">
          {{ t('projects.members') }} <span class="badge badge-sm ml-1">{{ project.members.length }}</span>
        </a>
        <a v-if="project.permissions.manage" role="tab" class="tab" :class="{ 'tab-active': tab === 'settings' }" @click="tab = 'settings'">
          {{ t('projects.settings') }}
        </a>
      </div>
      <div class="ml-auto flex items-center gap-2">
        <button class="btn btn-sm" @click="showThreadForm = true"><MessageSquarePlus class="size-4" />{{ t('threads.new') }}</button>
        <button v-if="project.permissions.create_tasks" class="btn btn-primary btn-sm" @click="showTaskForm = true">
          <Plus class="size-4" />{{ t('tasks.new') }}
        </button>
      </div>
    </div>

    <template v-if="tab === 'board'">
      <div class="flex flex-wrap items-center gap-3">
        <label class="input input-sm w-64">
          <Search class="size-4 opacity-50" />
          <input v-model="query" type="search" :placeholder="t('common.search')" @keyup.enter="load" />
        </label>
        <label class="label text-sm">
          <input v-model="onlyMine" type="checkbox" class="toggle toggle-sm" />{{ t('common.me') }}
        </label>
      </div>
      <TaskBoard :tasks="tasks" />
    </template>

    <ThreadList v-else-if="tab === 'threads'" :threads="threads" show-context />

    <div v-else-if="tab === 'members'" class="flex flex-col gap-4 max-w-2xl">
      <div v-if="project.permissions.manage" class="flex gap-2">
        <UserSelect v-model="newMember" :users="nonMembers" :placeholder="t('projects.addMember')" size="sm" />
        <button class="btn btn-sm btn-primary" :disabled="!newMember" @click="addMember">{{ t('projects.addMember') }}</button>
      </div>
      <ul class="list bg-base-100 rounded-box border border-base-300">
        <li v-for="m in project.members" :key="m.user.id" class="list-row items-center">
          <ActorChip :user="m.user" kind="human" />
          <div class="flex items-center gap-2">
            <span class="text-xs opacity-60">@{{ m.user.username }}</span>
            <RoleBadge :role="m.user.role" />
            <span v-if="m.is_owner" class="badge badge-primary badge-sm">{{ t('projects.owner') }}</span>
          </div>
          <button
            v-if="project.permissions.manage && !m.is_owner"
            class="btn btn-ghost btn-xs text-error"
            @click="removeMember(m.user.username)"
          >
            <Trash2 class="size-3.5" />{{ t('projects.remove') }}
          </button>
        </li>
      </ul>
    </div>

    <form v-else-if="tab === 'settings'" class="flex flex-col gap-4 max-w-2xl" @submit.prevent="saveSettings">
      <label class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('projects.name') }}</span>
        <input v-model="settings.name" class="input w-full" required />
      </label>
      <label class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('projects.description') }}</span>
        <textarea v-model="settings.description" class="textarea w-full" rows="4" />
      </label>
      <label class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('projects.owner') }}</span>
        <UserSelect v-model="settings.owner" :users="allUsers" />
      </label>
      <div class="flex gap-2">
        <button class="btn btn-primary">{{ t('common.save') }}</button>
        <button type="button" class="btn btn-ghost" @click="toggleArchive">
          {{ project.archived_at ? t('projects.unarchive') : t('projects.archive') }}
        </button>
      </div>
    </form>

    <TaskFormModal v-model:open="showTaskForm" :project="project" @created="load" />
    <NewThreadModal v-model:open="showThreadForm" :project="project.key" :users="members" />
  </div>
</template>
