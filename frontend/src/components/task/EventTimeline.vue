<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { TaskEvent, TaskStatus } from '@/api/types'
import ActorChip from '@/components/common/ActorChip.vue'
import { formatDateTime, timeAgo } from '@/utils/format'

defineProps<{ events: TaskEvent[] }>()
const { t } = useI18n()

function describe(e: TaskEvent): string {
  const d = e.detail as Record<string, string | string[]>
  switch (e.event) {
    case 'assigned':
      return t('tasks.events.assigned', { to: `@${d.to}` })
    case 'status_changed':
      return t('tasks.events.status_changed', {
        from: t(`status.${d.from as TaskStatus}`),
        to: t(`status.${d.to as TaskStatus}`),
      })
    case 'updated':
      return t('tasks.events.updated', { fields: ([] as string[]).concat(d.fields ?? []).join(', ') })
    case 'created':
    case 'claimed':
    case 'unassigned':
      return t(`tasks.events.${e.event}`)
    default:
      return e.event
  }
}
</script>

<template>
  <ul class="timeline timeline-vertical timeline-compact timeline-snap-icon">
    <li v-for="(e, i) in events" :key="e.id">
      <hr v-if="i > 0" />
      <div class="timeline-middle"><span class="block size-2 rounded-full bg-primary" /></div>
      <div class="timeline-end mb-3 text-sm">
        <ActorChip :user="e.actor" :kind="e.actor_kind" compact />
        <span class="ml-1">{{ describe(e) }}</span>
        <div class="text-xs opacity-50" :title="formatDateTime(e.created_at)">{{ timeAgo(e.created_at) }}</div>
      </div>
      <hr v-if="i < events.length - 1" />
    </li>
  </ul>
</template>
