<script setup lang="ts">
import type { Task } from '@/api/types'
import ActorChip from '@/components/common/ActorChip.vue'
import { timeAgo } from '@/utils/format'

defineProps<{ task: Task; showProject?: boolean }>()
</script>

<template>
  <RouterLink
    :to="{ name: 'task', params: { taskKey: task.key } }"
    class="card card-sm bg-base-100 border border-base-300 hover:border-primary/50 hover:shadow-sm transition"
  >
    <div class="card-body gap-1.5">
      <div class="flex items-center gap-2 text-xs opacity-60">
        <span class="font-mono">{{ task.key }}</span>
        <span v-if="showProject" class="truncate">· {{ task.project_name }}</span>
        <span class="ml-auto whitespace-nowrap">{{ timeAgo(task.updated_at) }}</span>
      </div>
      <div class="font-medium leading-snug line-clamp-2">{{ task.title }}</div>
      <div class="text-xs">
        <ActorChip v-if="task.assignee" :user="task.assignee" kind="human" />
        <span v-else class="opacity-50">{{ $t('tasks.unassigned') }}</span>
      </div>
    </div>
  </RouterLink>
</template>
