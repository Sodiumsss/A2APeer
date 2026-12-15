<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { CheckCircle2, FileIcon, Hand, MessageSquarePlus, Pencil, RotateCcw, Undo2 } from 'lucide-vue-next'
import { collabApi, projectsApi, tasksApi } from '@/api'
import type { ProjectDetail, TaskDetail, ThreadSummary } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { usePolling } from '@/composables/usePolling'
import ActorChip from '@/components/common/ActorChip.vue'
import MarkdownEditor from '@/components/common/MarkdownEditor.vue'
import MarkdownView from '@/components/common/MarkdownView.vue'
import StatusBadge from '@/components/common/StatusBadge.vue'
import UserSelect from '@/components/common/UserSelect.vue'
import EventTimeline from '@/components/task/EventTimeline.vue'
import ThreadList from '@/components/collab/ThreadList.vue'
import NewThreadModal from '@/components/collab/NewThreadModal.vue'
import { formatBytes, formatDateTime } from '@/utils/format'

const props = defineProps<{ taskKey: string }>()
const { t } = useI18n()
const toast = useToastStore()

const task = ref<TaskDetail | null>(null)
const project = ref<ProjectDetail | null>(null)
const threads = ref<ThreadSummary[]>([])
const error = ref('')
const editing = ref(false)

async function load() {
  if (editing.value) return
  try {
    const detail = await tasksApi.get(props.taskKey)
    task.value = detail
    const [p, ths] = await Promise.all([
      project.value?.key === detail.project_key ? Promise.resolve(project.value) : projectsApi.get(detail.project_key),
      collabApi.threads({ task: detail.id }),
    ])
    project.value = p
    threads.value = ths
    error.value = ''
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}
usePolling(load, 15000)
watch(() => props.taskKey, load)

const members = computed(() => project.value?.members.map((m) => m.user) ?? [])

async function act(fn: () => Promise<TaskDetail>) {
  try {
    task.value = await fn()
  } catch (e) {
    toast.error(e)
  }
}
const assignTo = ref<string | null>(null)
watch(assignTo, (u) => {
  if (u) void act(() => tasksApi.assign(props.taskKey, u)).then(() => (assignTo.value = null))
})

// --- editing
const draft = ref({ title: '', description: '' })
function startEdit() {
  if (!task.value) return
  draft.value = { title: task.value.title, description: task.value.description }
  editing.value = true
}
async function saveEdit() {
  try {
    task.value = await tasksApi.update(props.taskKey, draft.value)
    editing.value = false
  } catch (e) {
    toast.error(e)
  }
}

const showThreadForm = ref(false)
</script>

<template>
  <div v-if="error" class="alert alert-error alert-soft">{{ error }}</div>
  <div v-else-if="!task" class="flex justify-center py-10"><span class="loading loading-dots" /></div>
  <div v-else class="flex flex-col gap-5">
    <div class="breadcrumbs text-sm p-0">
      <ul>
        <li><RouterLink :to="{ name: 'projects' }">{{ t('projects.title') }}</RouterLink></li>
        <li><RouterLink :to="{ name: 'project', params: { projectKey: task.project_key } }">{{ task.project_name }}</RouterLink></li>
        <li class="font-mono">{{ task.key }}</li>
      </ul>
    </div>

    <div class="grid gap-6 lg:grid-cols-3">
      <div class="lg:col-span-2 flex flex-col gap-6">
        <div class="card bg-base-100 border border-base-300">
          <div class="card-body gap-4">
            <div v-if="!editing" class="flex items-start gap-3">
              <div class="flex-1">
                <div class="flex items-center gap-2 mb-1">
                  <span class="font-mono text-sm opacity-60">{{ task.key }}</span>
                  <StatusBadge :status="task.status" size="sm" />
                </div>
                <h1 class="text-xl font-bold">{{ task.title }}</h1>
              </div>
              <button v-if="task.permissions.edit" class="btn btn-ghost btn-sm" @click="startEdit">
                <Pencil class="size-4" />{{ t('common.edit') }}
              </button>
            </div>
            <template v-if="editing">
              <input v-model="draft.title" class="input w-full text-lg font-semibold" maxlength="200" />
              <span class="text-xs opacity-60">{{ t('tasks.descriptionHint') }}</span>
              <MarkdownEditor v-model="draft.description" :rows="14" :task="task.key" />
              <div class="flex gap-2 justify-end">
                <button class="btn btn-ghost btn-sm" @click="editing = false">{{ t('common.cancel') }}</button>
                <button class="btn btn-primary btn-sm" @click="saveEdit">{{ t('common.save') }}</button>
              </div>
            </template>
            <MarkdownView v-else :source="task.description" />
          </div>
        </div>

        <section v-if="task.attachments.length">
          <h2 class="font-semibold mb-2">{{ t('tasks.attachments') }}</h2>
          <ul class="flex flex-wrap gap-2">
            <li v-for="a in task.attachments" :key="a.id">
              <a :href="a.path" target="_blank" class="btn btn-sm btn-ghost border border-base-300 font-normal">
                <FileIcon class="size-4" />{{ a.filename }} <span class="opacity-50 text-xs">{{ formatBytes(a.size_bytes) }}</span>
              </a>
            </li>
          </ul>
        </section>

        <section>
          <div class="flex items-center mb-2">
            <h2 class="font-semibold">{{ t('tasks.discussion') }}</h2>
            <button class="btn btn-sm ml-auto" @click="showThreadForm = true">
              <MessageSquarePlus class="size-4" />{{ t('threads.new') }}
            </button>
          </div>
          <ThreadList :threads="threads" />
        </section>
      </div>

      <aside class="flex flex-col gap-4">
        <div class="card bg-base-100 border border-base-300">
          <div class="card-body gap-3 text-sm">
            <div class="flex justify-between items-center">
              <span class="opacity-60">{{ t('tasks.assignee') }}</span>
              <ActorChip v-if="task.assignee" :user="task.assignee" kind="human" />
              <span v-else class="opacity-50">{{ t('tasks.unassigned') }}</span>
            </div>
            <div class="flex justify-between items-center">
              <span class="opacity-60">{{ t('tasks.creator') }}</span>
              <ActorChip :user="task.creator" kind="human" />
            </div>
            <div class="flex justify-between items-center">
              <span class="opacity-60">{{ t('tasks.createdAt') }}</span>
              <span>{{ formatDateTime(task.created_at) }}</span>
            </div>
            <div class="divider my-0" />
            <div class="flex flex-col gap-2">
              <button v-if="task.permissions.claim" class="btn btn-primary btn-sm" @click="act(() => tasksApi.claim(taskKey))">
                <Hand class="size-4" />{{ t('tasks.claim') }}
              </button>
              <UserSelect
                v-if="task.permissions.assign && task.status !== 'done'"
                v-model="assignTo"
                :users="members"
                :placeholder="t('tasks.assignTo')"
                size="sm"
              />
              <button
                v-if="task.permissions.change_status && task.status === 'in_progress'"
                class="btn btn-success btn-sm"
                @click="act(() => tasksApi.setStatus(taskKey, 'done'))"
              >
                <CheckCircle2 class="size-4" />{{ t('tasks.complete') }}
              </button>
              <button
                v-if="task.permissions.change_status && task.status === 'in_progress'"
                class="btn btn-ghost btn-sm"
                @click="act(() => tasksApi.assign(taskKey, null))"
              >
                <Undo2 class="size-4" />{{ t('tasks.unassign') }}
              </button>
              <button
                v-if="task.permissions.change_status && task.status === 'done'"
                class="btn btn-sm"
                @click="act(() => tasksApi.setStatus(taskKey, 'in_progress'))"
              >
                <RotateCcw class="size-4" />{{ t('tasks.reopen') }}
              </button>
            </div>
          </div>
        </div>
        <div class="card bg-base-100 border border-base-300">
          <div class="card-body">
            <h2 class="font-semibold text-sm">{{ t('tasks.history') }}</h2>
            <EventTimeline :events="task.events" />
          </div>
        </div>
      </aside>
    </div>

    <NewThreadModal v-model:open="showThreadForm" :project="task.project_key" :task="task.key" :users="members" />
  </div>
</template>
