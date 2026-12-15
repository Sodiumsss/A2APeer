<script setup lang="ts">
import type { TaskStatus } from '@/api/types'

defineProps<{ status: TaskStatus; size?: 'sm' | 'md' }>()
const cls: Record<TaskStatus, string> = {
  pending: 'badge-warning',
  in_progress: 'badge-info',
  done: 'badge-success',
}
</script>

<template>
  <span class="badge badge-soft whitespace-nowrap" :class="[cls[status], size === 'sm' ? 'badge-sm' : '']">
    {{ $t(`status.${status}`) }}
  </span>
</template>
