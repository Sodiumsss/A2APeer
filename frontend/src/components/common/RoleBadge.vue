<script setup lang="ts">
import type { Role } from '@/api/types'

defineProps<{ role: Role }>()
const cls: Record<Role, string> = {
  admin: 'badge-error',
  manager: 'badge-secondary',
  engineer: 'badge-ghost',
}
</script>

<template>
  <span class="badge badge-sm badge-soft whitespace-nowrap" :class="cls[role]">{{ $t(`roles.${role}`) }}</span>
</template>
