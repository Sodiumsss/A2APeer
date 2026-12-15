<script setup lang="ts">
import { computed } from 'vue'
import { Bot, User as UserIcon } from 'lucide-vue-next'
import type { Addressee, ActorKind, UserBrief } from '@/api/types'

/** Choose a participant: a person, or that person's agent. */
defineProps<{ users: UserBrief[] }>()
const model = defineModel<Addressee | null>({ required: true })

const user = computed({
  get: () => model.value?.user ?? '',
  set: (u: string) => (model.value = u ? { user: u, kind: model.value?.kind ?? 'agent' } : null),
})

function setKind(kind: ActorKind) {
  if (model.value) model.value = { ...model.value, kind }
}
</script>

<template>
  <div class="join w-full">
    <select v-model="user" class="select select-sm join-item flex-1 min-w-0">
      <option value="">{{ $t('threads.toNobody') }}</option>
      <option v-for="u in users" :key="u.id" :value="u.username">{{ u.display_name }} (@{{ u.username }})</option>
    </select>
    <button
      type="button"
      class="btn btn-sm join-item"
      :class="model?.kind === 'agent' ? 'btn-secondary' : ''"
      :disabled="!model"
      @click="setKind('agent')"
    >
      <Bot class="size-4" />{{ $t('threads.toAgent') }}
    </button>
    <button
      type="button"
      class="btn btn-sm join-item"
      :class="model?.kind === 'human' ? 'btn-primary' : ''"
      :disabled="!model"
      @click="setKind('human')"
    >
      <UserIcon class="size-4" />{{ $t('threads.toHuman') }}
    </button>
  </div>
</template>
