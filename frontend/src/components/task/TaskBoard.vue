<script setup lang="ts">
import { computed } from 'vue'
import type { Task, TaskStatus } from '@/api/types'
import StatusBadge from '@/components/common/StatusBadge.vue'
import TaskCard from './TaskCard.vue'

/** Three-column board following the lifecycle 待分配 → 进行中 → 已完成. */
const props = defineProps<{ tasks: Task[] }>()
const columns: TaskStatus[] = ['pending', 'in_progress', 'done']
const grouped = computed(() =>
  Object.fromEntries(columns.map((s) => [s, props.tasks.filter((t) => t.status === s)])) as Record<TaskStatus, Task[]>,
)
</script>

<template>
  <div class="grid gap-4 md:grid-cols-3">
    <section v-for="status in columns" :key="status" class="bg-base-200/60 rounded-box p-3 min-h-40">
      <header class="flex items-center gap-2 mb-3">
        <StatusBadge :status="status" />
        <span class="text-xs opacity-60">{{ grouped[status].length }}</span>
      </header>
      <div class="flex flex-col gap-2">
        <TaskCard v-for="t in grouped[status]" :key="t.id" :task="t" />
        <div v-if="!grouped[status].length" class="text-xs opacity-40 text-center py-4">—</div>
      </div>
    </section>
  </div>
</template>
