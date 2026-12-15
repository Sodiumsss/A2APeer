<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { Bot, CircleHelp, Hourglass, Inbox, KeyRound, ListTodo, Sparkles } from 'lucide-vue-next'
import { tokensApi } from '@/api'
import type { ActivityItem, TaskStatus } from '@/api/types'
import { useAttentionStore } from '@/stores/attention'
import { useI18n } from 'vue-i18n'
import ActorChip from '@/components/common/ActorChip.vue'
import EmptyState from '@/components/common/EmptyState.vue'
import TaskCard from '@/components/task/TaskCard.vue'
import { timeAgo } from '@/utils/format'

const { t } = useI18n()
const attention = useAttentionStore()
const ov = computed(() => attention.overview)
const hasAgentToken = ref(true)

onMounted(async () => {
  void attention.refresh()
  const tokens = await tokensApi.list().catch(() => [])
  hasAgentToken.value = tokens.some((tk) => !tk.revoked_at)
})

const stats = computed(() => [
  { label: 'dashboard.myTasks', value: ov.value?.my_tasks.length ?? 0, icon: ListTodo },
  { label: 'dashboard.handoffsForMe', value: ov.value?.handoffs_for_me.length ?? 0, icon: CircleHelp, accent: true },
  { label: 'dashboard.unreadHuman', value: ov.value?.unread_for_human ?? 0, icon: Inbox },
  { label: 'dashboard.unreadAgent', value: ov.value?.unread_for_agent ?? 0, icon: Bot },
])

function activityText(a: ActivityItem): string {
  const d = a.detail as Record<string, string | string[]>
  if (a.event === 'assigned') return t('tasks.events.assigned', { to: `@${d.to}` })
  if (a.event === 'status_changed')
    return t('tasks.events.status_changed', {
      from: t(`status.${d.from as TaskStatus}`),
      to: t(`status.${d.to as TaskStatus}`),
    })
  if (a.event === 'updated') return t('tasks.events.updated', { fields: ([] as string[]).concat(d.fields ?? []).join(', ') })
  return t(`tasks.events.${a.event}`)
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <h1 class="text-2xl font-bold">{{ t('dashboard.title') }}</h1>

    <div v-if="!hasAgentToken" class="alert alert-info alert-soft">
      <Sparkles class="size-5" />
      <div>
        <div class="font-semibold">{{ t('dashboard.connectAgentTitle') }}</div>
        <div class="text-sm">{{ t('dashboard.connectAgentBody') }}</div>
      </div>
      <RouterLink :to="{ name: 'agent' }" class="btn btn-sm btn-primary"><KeyRound class="size-4" />{{ t('dashboard.connectAgentAction') }}</RouterLink>
    </div>

    <div class="stats stats-vertical sm:stats-horizontal bg-base-100 border border-base-300 shadow-sm">
      <div v-for="s in stats" :key="s.label" class="stat">
        <div class="stat-figure" :class="s.accent && s.value ? 'text-warning' : 'opacity-40'"><component :is="s.icon" class="size-6" /></div>
        <div class="stat-title">{{ t(s.label) }}</div>
        <div class="stat-value text-2xl" :class="s.accent && s.value ? 'text-warning' : ''">{{ s.value }}</div>
      </div>
    </div>

    <div v-if="!ov" class="flex justify-center py-10"><span class="loading loading-dots" /></div>
    <div v-else class="grid gap-6 lg:grid-cols-3">
      <div class="lg:col-span-2 flex flex-col gap-6">
        <section v-if="ov.handoffs_for_me.length" class="card bg-base-100 border border-warning/40">
          <div class="card-body">
            <h2 class="card-title text-base"><CircleHelp class="size-5 text-warning" />{{ t('dashboard.handoffsForMe') }}</h2>
            <ul class="flex flex-col divide-y divide-base-200">
              <li v-for="h in ov.handoffs_for_me" :key="h.id" class="py-2">
                <RouterLink :to="{ name: 'thread', params: { id: h.thread_id } }" class="hover:text-primary">
                  <div class="text-xs opacity-60 flex items-center gap-1">
                    <span class="font-mono">{{ h.task_key ?? h.project_key }}</span> · {{ h.thread_title }} ·
                    <ActorChip :user="h.sender" :kind="h.sender_kind" compact /> · {{ timeAgo(h.created_at) }}
                  </div>
                  <div class="line-clamp-2 text-sm mt-0.5">{{ h.body }}</div>
                </RouterLink>
              </li>
            </ul>
          </div>
        </section>

        <section>
          <h2 class="font-semibold mb-2">{{ t('dashboard.myTasks') }}</h2>
          <div v-if="ov.my_tasks.length" class="grid gap-2 sm:grid-cols-2">
            <TaskCard v-for="task in ov.my_tasks" :key="task.id" :task="task" show-project />
          </div>
          <EmptyState v-else :text="t('dashboard.noTasks')" />
        </section>

        <section>
          <h2 class="font-semibold mb-2">{{ t('dashboard.claimable') }}</h2>
          <div v-if="ov.claimable_tasks.length" class="grid gap-2 sm:grid-cols-2">
            <TaskCard v-for="task in ov.claimable_tasks" :key="task.id" :task="task" show-project />
          </div>
          <EmptyState v-else :text="t('dashboard.noTasks')" />
        </section>
      </div>

      <div class="flex flex-col gap-6">
        <section class="card bg-base-100 border border-base-300">
          <div class="card-body">
            <h2 class="card-title text-base"><Hourglass class="size-4" />{{ t('dashboard.awaitingOthers') }}</h2>
            <ul v-if="ov.awaiting_others.length" class="flex flex-col gap-2 text-sm">
              <li v-for="h in ov.awaiting_others" :key="h.id">
                <RouterLink :to="{ name: 'thread', params: { id: h.thread_id } }" class="hover:text-primary">
                  <ActorChip :user="h.recipient" kind="human" compact />
                  <div class="line-clamp-1 opacity-70">{{ h.body }}</div>
                </RouterLink>
              </li>
            </ul>
            <EmptyState v-else :text="t('dashboard.noHandoffs')" />
          </div>
        </section>

        <section class="card bg-base-100 border border-base-300">
          <div class="card-body">
            <h2 class="card-title text-base">{{ t('dashboard.recentActivity') }}</h2>
            <ul v-if="ov.recent_activity.length" class="flex flex-col gap-3 text-sm">
              <li v-for="a in ov.recent_activity" :key="a.id">
                <div>
                  <ActorChip :user="a.actor" :kind="a.actor_kind" compact />
                  <span class="ml-1">{{ activityText(a) }}</span>
                </div>
                <RouterLink :to="{ name: 'task', params: { taskKey: a.task_key } }" class="text-xs opacity-60 hover:text-primary">
                  <span class="font-mono">{{ a.task_key }}</span> {{ a.task_title }} · {{ timeAgo(a.created_at) }}
                </RouterLink>
              </li>
            </ul>
            <EmptyState v-else :text="t('dashboard.noActivity')" />
          </div>
        </section>
      </div>
    </div>
  </div>
</template>
