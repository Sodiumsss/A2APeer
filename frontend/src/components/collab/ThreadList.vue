<script setup lang="ts">
import { CircleHelp, MessagesSquare } from 'lucide-vue-next'
import type { ThreadSummary } from '@/api/types'
import ActorChip from '@/components/common/ActorChip.vue'
import EmptyState from '@/components/common/EmptyState.vue'
import { timeAgo } from '@/utils/format'

defineProps<{ threads: ThreadSummary[]; showContext?: boolean }>()
</script>

<template>
  <ul v-if="threads.length" class="list bg-base-100 rounded-box border border-base-300">
    <li v-for="th in threads" :key="th.id" class="list-row items-center">
      <MessagesSquare class="size-5 opacity-50" />
      <RouterLink :to="{ name: 'thread', params: { id: th.id } }" class="min-w-0 hover:text-primary">
        <div class="font-medium truncate">{{ th.title }}</div>
        <div class="text-xs opacity-60 flex flex-wrap items-center gap-1">
          <span v-if="showContext" class="font-mono">{{ th.task_key ?? th.project_key }} ·</span>
          <ActorChip :user="th.created_by" :kind="th.created_by_kind" compact />
          <span>· {{ $t('threads.messages', { n: th.message_count }) }} · {{ timeAgo(th.updated_at) }}</span>
        </div>
      </RouterLink>
      <div class="flex items-center gap-2">
        <span v-if="th.open_handoffs" class="badge badge-warning badge-sm gap-1">
          <CircleHelp class="size-3" />{{ th.open_handoffs }}
        </span>
        <span v-if="th.status === 'closed'" class="badge badge-ghost badge-sm">{{ $t('threads.closed') }}</span>
      </div>
    </li>
  </ul>
  <EmptyState v-else :text="$t('threads.empty')" />
</template>
