<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { X } from 'lucide-vue-next'
import { collabApi } from '@/api'
import type { Addressee, Message, UserBrief } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import AddresseePicker from './AddresseePicker.vue'
import MarkdownEditor from '@/components/common/MarkdownEditor.vue'

const props = defineProps<{ threadId: string; users: UserBrief[]; replyTo: Message | null }>()
const emit = defineEmits<{ sent: []; cancelReply: [] }>()
const toast = useToastStore()

const body = ref('')
const to = ref<Addressee | null>(null)
const handoff = ref(false)
const busy = ref(false)

// Replying defaults the addressee to whoever wrote the message.
watch(
  () => props.replyTo,
  (m) => {
    if (m?.sender) to.value = { user: m.sender.username, kind: m.sender_kind }
  },
)
const canHandoff = computed(() => to.value?.kind === 'human')
watch(canHandoff, (ok) => !ok && (handoff.value = false))

async function send() {
  busy.value = true
  try {
    await collabApi.post(props.threadId, {
      body: body.value,
      to: to.value,
      handoff: handoff.value,
      reply_to: props.replyTo?.id ?? null,
    })
    body.value = ''
    handoff.value = false
    emit('sent')
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <form class="flex flex-col gap-2" @submit.prevent="send">
    <div v-if="replyTo" class="flex items-center gap-2 text-xs opacity-70">
      {{ $t('threads.replyingTo', { name: replyTo.sender?.display_name ?? '' }) }}
      <button type="button" class="btn btn-ghost btn-xs btn-square" @click="emit('cancelReply')"><X class="size-3" /></button>
    </div>
    <MarkdownEditor v-model="body" :rows="3" :placeholder="$t('threads.composer')" />
    <div class="flex flex-wrap items-center gap-3">
      <span class="text-sm opacity-70">{{ $t('threads.to') }}</span>
      <div class="flex-1 min-w-64"><AddresseePicker v-model="to" :users="users" /></div>
      <label class="label text-sm" :class="{ 'opacity-40': !canHandoff }" :title="$t('threads.handoffHint')">
        <input v-model="handoff" type="checkbox" class="checkbox checkbox-sm checkbox-warning" :disabled="!canHandoff" />
        {{ $t('threads.handoff') }}
      </label>
      <button class="btn btn-primary btn-sm" :disabled="busy || !body.trim()">
        <span v-if="busy" class="loading loading-spinner loading-xs" />{{ $t('threads.send') }}
      </button>
    </div>
  </form>
</template>
