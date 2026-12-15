<script setup lang="ts">
import { computed, ref } from 'vue'
import { ArrowRight, CheckCircle2, CircleHelp, Reply } from 'lucide-vue-next'
import { collabApi } from '@/api'
import type { Message } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import ActorChip from '@/components/common/ActorChip.vue'
import MarkdownView from '@/components/common/MarkdownView.vue'
import { formatDateTime, timeAgo } from '@/utils/format'

const props = defineProps<{ message: Message; meId: string }>()
const emit = defineEmits<{ reply: [message: Message]; changed: [] }>()
const toast = useToastStore()

const mine = computed(() => props.message.sender?.id === props.meId)
const canResolve = computed(
  () => props.message.kind === 'handoff' && !props.message.resolved_at && props.message.recipient?.id === props.meId,
)
const bubbleClass = computed(() => {
  switch (props.message.kind) {
    case 'handoff':
      return 'chat-bubble-warning'
    case 'decision':
      return 'chat-bubble-success'
    default:
      return props.message.sender_kind === 'agent' ? 'bg-secondary/10 text-base-content' : mine.value ? 'chat-bubble-primary' : ''
  }
})

const decision = ref('')
const busy = ref(false)
async function resolve() {
  busy.value = true
  try {
    await collabApi.resolve(props.message.id, decision.value)
    decision.value = ''
    emit('changed')
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="chat" :class="mine ? 'chat-end' : 'chat-start'">
    <div class="chat-header flex flex-wrap items-center gap-1 text-xs mb-1">
      <ActorChip :user="message.sender" :kind="message.sender_kind" />
      <template v-if="message.recipient">
        <ArrowRight class="size-3 opacity-50" />
        <ActorChip :user="message.recipient" :kind="message.recipient_kind" />
      </template>
      <time class="opacity-50 ml-1" :title="formatDateTime(message.created_at)">{{ timeAgo(message.created_at) }}</time>
    </div>
    <div class="chat-bubble max-w-[85%]" :class="bubbleClass">
      <div v-if="message.kind === 'handoff'" class="flex items-center gap-1 text-xs font-semibold mb-1">
        <CircleHelp class="size-3.5" />
        {{ message.resolved_at ? $t('threads.resolved') : $t('threads.waitingDecision') }}
      </div>
      <div v-else-if="message.kind === 'decision'" class="flex items-center gap-1 text-xs font-semibold mb-1">
        <CheckCircle2 class="size-3.5" />{{ $t('threads.resolved') }}
      </div>
      <MarkdownView :source="message.body" />
      <form v-if="canResolve" class="mt-2 flex flex-col gap-2" @submit.prevent="resolve">
        <textarea
          v-model="decision"
          class="textarea textarea-sm w-full text-base-content"
          rows="2"
          :placeholder="$t('threads.decisionPlaceholder')"
          required
        />
        <button class="btn btn-sm self-end" :disabled="busy">{{ $t('threads.resolve') }}</button>
      </form>
    </div>
    <div class="chat-footer">
      <button v-if="!mine" class="btn btn-ghost btn-xs opacity-60" @click="emit('reply', message)">
        <Reply class="size-3" />{{ $t('threads.reply') }}
      </button>
    </div>
  </div>
</template>
