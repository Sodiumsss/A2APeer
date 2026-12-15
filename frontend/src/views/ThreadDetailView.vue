<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { collabApi, projectsApi } from '@/api'
import type { Message, ProjectDetail, ThreadDetail } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useAttentionStore } from '@/stores/attention'
import { useToastStore } from '@/stores/toast'
import { usePolling } from '@/composables/usePolling'
import MessageItem from '@/components/collab/MessageItem.vue'
import MessageComposer from '@/components/collab/MessageComposer.vue'

const props = defineProps<{ id: string }>()
const { t } = useI18n()
const auth = useAuthStore()
const attention = useAttentionStore()
const toast = useToastStore()

const thread = ref<ThreadDetail | null>(null)
const project = ref<ProjectDetail | null>(null)
const replyTo = ref<Message | null>(null)
const error = ref('')
const bottom = ref<HTMLElement>()

async function load(scroll = false) {
  try {
    const before = thread.value?.messages.length ?? 0
    const th = await collabApi.thread(props.id)
    thread.value = th
    if (project.value?.key !== th.project_key) project.value = await projectsApi.get(th.project_key)
    error.value = ''
    if (scroll || th.messages.length > before) {
      await nextTick()
      bottom.value?.scrollIntoView({ behavior: 'smooth' })
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}
usePolling(() => load(), 10000)
watch(() => props.id, () => load(true))

const members = computed(() => project.value?.members.map((m) => m.user) ?? [])

async function onSent() {
  replyTo.value = null
  await load(true)
  void attention.refresh()
}

async function toggleStatus() {
  if (!thread.value) return
  try {
    thread.value = await collabApi.setStatus(props.id, thread.value.status === 'open' ? 'closed' : 'open')
  } catch (e) {
    toast.error(e)
  }
}
</script>

<template>
  <div v-if="error" class="alert alert-error alert-soft">{{ error }}</div>
  <div v-else-if="!thread" class="flex justify-center py-10"><span class="loading loading-dots" /></div>
  <div v-else class="flex flex-col gap-4 max-w-4xl">
    <div class="breadcrumbs text-sm p-0">
      <ul>
        <li><RouterLink :to="{ name: 'project', params: { projectKey: thread.project_key } }">{{ thread.project_key }}</RouterLink></li>
        <li v-if="thread.task_key">
          <RouterLink :to="{ name: 'task', params: { taskKey: thread.task_key } }">{{ thread.task_key }}</RouterLink>
        </li>
        <li>{{ t('threads.title') }}</li>
      </ul>
    </div>
    <div class="flex flex-wrap items-center gap-3">
      <h1 class="text-xl font-bold">{{ thread.title }}</h1>
      <span class="badge badge-sm" :class="thread.status === 'open' ? 'badge-info badge-soft' : 'badge-ghost'">
        {{ t(`threads.${thread.status}`) }}
      </span>
      <button class="btn btn-ghost btn-sm ml-auto" @click="toggleStatus">
        {{ thread.status === 'open' ? t('threads.close') : t('threads.reopen') }}
      </button>
    </div>

    <div class="card bg-base-100 border border-base-300">
      <div class="card-body gap-1">
        <MessageItem
          v-for="m in thread.messages"
          :key="m.id"
          :message="m"
          :me-id="auth.user?.id ?? ''"
          @reply="replyTo = $event"
          @changed="onSent"
        />
        <div ref="bottom" />
      </div>
    </div>

    <div class="card bg-base-100 border border-base-300">
      <div class="card-body">
        <MessageComposer :thread-id="thread.id" :users="members" :reply-to="replyTo" @sent="onSent" @cancel-reply="replyTo = null" />
      </div>
    </div>
  </div>
</template>
