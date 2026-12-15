<script setup lang="ts">
import { useToastStore } from '@/stores/toast'

const store = useToastStore()
const alertClass = { success: 'alert-success', error: 'alert-error', info: 'alert-info' } as const
</script>

<template>
  <div class="toast toast-end toast-bottom z-50">
    <div v-for="t in store.toasts" :key="t.id" class="alert shadow-lg max-w-md" :class="alertClass[t.kind]">
      <span class="text-sm">{{ t.text }}</span>
    </div>
  </div>
</template>
