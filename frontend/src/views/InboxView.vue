<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Bot, CheckCheck, CircleHelp, Inbox, MessagesSquare } from 'lucide-vue-next'
import { collabApi } from '@/api'
import type { InboxItem, ThreadSummary } from '@/api/types'
import { useAttentionStore } from '@/stores/attention'
import { useToastStore } from '@/stores/toast'
import { usePolling } from '@/composables/usePolling'
import ActorChip from '@/components/common/ActorChip.vue'
import EmptyState from '@/components/common/EmptyState.vue'
import MarkdownView from '@/components/common/MarkdownView.vue'
import ThreadList from '@/components/collab/ThreadList.vue'
import { timeAgo } from '@/utils/format'

type Tab = 'handoffs' | 'human' | 'agent' | 'threads'
const { t } = useI18n()
const attention = useAttentionStore()
const toast = useToastStore()

const tab = ref<Tab>('handoffs')
const showRead = ref(false)
const items = ref<InboxItem[]>([])
const threads = ref<ThreadSummary[]>([])
const loading = ref(false)

async function load() {
  loading.value = true
  try {
    if (tab.value === 'handoffs') {
      await attention.refresh()
      items.value = attention.overview?.handoffs_for_me ?? []
    } else if (tab.value === 'threads') {
      threads.value = await collabApi.threads({ involving_me: true })
    } else {
      items.value = await collabApi.inbox({ for_kind: tab.value, include_read: showRead.value })
    }
  } catch (e) {
    toast.error(e)
  } finally {
    loading.value = false
  }
}
usePolling(load, 20000)
watch([tab, showRead], load)

async function markRead(ids: string[]) {
  try {
    await collabApi.markRead(ids)
    await load()
    void attention.refresh()
  } catch (e) {
    toast.error(e)
  }
}

const tabs: { id: Tab; label: string; icon: unknown }[] = [
  { id: 'handoffs', label: 'inbox.handoffs', icon: CircleHelp },
  { id: 'human', label: 'inbox.forMe', icon: Inbox },
  { id: 'agent', label: 'inbox.forMyAgent', icon: Bot },
  { id: 'threads', label: 'inbox.involving', icon: MessagesSquare },
]
</script>

<template>
  <div class="flex flex-col gap-5 max-w-4xl">
    <h1 class="text-2xl font-bold">{{ t('inbox.title') }}</h1>
    <div class="flex flex-wrap items-center gap-3">
      <div role="tablist" class="tabs tabs-box">
        <a v-for="tb in tabs" :key="tb.id" role="tab" class="tab gap-1" :class="{ 'tab-active': tab === tb.id }" @click="tab = tb.id">
          <component :is="tb.icon" class="size-4" />{{ t(tb.label) }}
        </a>
      </div>
      <template v-if="tab === 'human' || tab === 'agent'">
        <label class="label text-sm ml-auto">
          <input v-model="showRead" type="checkbox" class="toggle toggle-sm" />{{ t('inbox.showRead') }}
        </label>
        <button
          class="btn btn-sm"
          :disabled="!items.some((i) => !i.read_at)"
          @click="markRead(items.filter((i) => !i.read_at).map((i) => i.id))"
        >
          <CheckCheck class="size-4" />{{ t('inbox.markRead') }}
        </button>
      </template>
    </div>

    <div v-if="tab === 'agent'" class="alert alert-soft text-sm"><Bot class="size-4" />{{ t('inbox.agentNote') }}</div>

    <ThreadList v-if="tab === 'threads'" :threads="threads" show-context />
    <template v-else>
      <div v-if="loading && !items.length" class="flex justify-center py-10"><span class="loading loading-dots" /></div>
      <EmptyState v-else-if="!items.length" :text="t('inbox.empty')" />
      <ul v-else class="flex flex-col gap-3">
        <li
          v-for="m in items"
          :key="m.id"
          class="card card-sm bg-base-100 border"
          :class="m.kind === 'handoff' ? 'border-warning/50' : m.read_at ? 'border-base-300 opacity-70' : 'border-primary/40'"
        >
          <div class="card-body gap-2">
            <div class="flex flex-wrap items-center gap-2 text-xs">
              <span class="badge badge-neutral badge-sm font-mono">{{ m.task_key ?? m.project_key }}</span>
              <RouterLink :to="{ name: 'thread', params: { id: m.thread_id } }" class="font-semibold hover:text-primary">
                {{ m.thread_title }}
              </RouterLink>
              <span class="opacity-50">·</span>
              <ActorChip :user="m.sender" :kind="m.sender_kind" />
              <span class="opacity-50 ml-auto">{{ timeAgo(m.created_at) }}</span>
            </div>
            <MarkdownView :source="m.body" />
            <div class="flex gap-2 justify-end">
              <RouterLink :to="{ name: 'thread', params: { id: m.thread_id } }" class="btn btn-xs">
                {{ m.kind === 'handoff' ? t('threads.resolve') : t('threads.reply') }}
              </RouterLink>
              <button v-if="!m.read_at && m.kind !== 'handoff'" class="btn btn-xs btn-ghost" @click="markRead([m.id])">
                {{ t('inbox.markRead') }}
              </button>
            </div>
          </div>
        </li>
      </ul>
    </template>
  </div>
</template>
