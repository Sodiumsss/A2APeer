<script setup lang="ts">
import type { UserBrief } from '@/api/types'

/** Picks a user by username (agents and the API address people by username). */
defineProps<{ users: UserBrief[]; placeholder?: string; size?: 'sm' | 'md' }>()
const model = defineModel<string | null>({ required: true })
</script>

<template>
  <select v-model="model" class="select w-full" :class="size === 'sm' ? 'select-sm' : ''">
    <option :value="null">{{ placeholder ?? '—' }}</option>
    <option v-for="u in users" :key="u.id" :value="u.username">{{ u.display_name }} (@{{ u.username }})</option>
  </select>
</template>
