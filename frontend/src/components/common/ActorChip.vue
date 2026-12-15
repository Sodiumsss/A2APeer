<script setup lang="ts">
import { Bot, User as UserIcon } from 'lucide-vue-next'
import type { ActorKind, UserBrief } from '@/api/types'

/** A participant: a person, or that person's agent. */
defineProps<{ user: UserBrief | null; kind?: ActorKind | null; compact?: boolean }>()
</script>

<template>
  <span class="inline-flex items-center gap-1 align-middle" :title="user ? `@${user.username}` : ''">
    <span
      class="inline-flex items-center justify-center rounded-full size-5 shrink-0"
      :class="kind === 'agent' ? 'bg-secondary/15 text-secondary' : 'bg-primary/15 text-primary'"
    >
      <Bot v-if="kind === 'agent'" class="size-3" />
      <UserIcon v-else class="size-3" />
    </span>
    <span class="font-medium">{{ user?.display_name ?? '—' }}</span>
    <span v-if="kind === 'agent' && !compact" class="text-xs opacity-60">· {{ $t('kind.agent') }}</span>
  </span>
</template>
