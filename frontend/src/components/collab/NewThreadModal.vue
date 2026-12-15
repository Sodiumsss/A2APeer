<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { collabApi } from '@/api'
import type { Addressee, UserBrief } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import AppModal from '@/components/common/AppModal.vue'
import MarkdownEditor from '@/components/common/MarkdownEditor.vue'
import AddresseePicker from './AddresseePicker.vue'

const props = defineProps<{ project: string; task?: string; users: UserBrief[] }>()
const open = defineModel<boolean>('open', { required: true })

const { t } = useI18n()
const router = useRouter()
const toast = useToastStore()

const title = ref('')
const body = ref('')
const to = ref<Addressee | null>(null)
const handoff = ref(false)
const busy = ref(false)
const canHandoff = computed(() => to.value?.kind === 'human')
watch(canHandoff, (ok) => !ok && (handoff.value = false))

async function submit() {
  busy.value = true
  try {
    const thread = await collabApi.createThread({
      project: props.task ? undefined : props.project,
      task: props.task,
      title: title.value,
      body: body.value,
      to: to.value,
      handoff: handoff.value,
    })
    open.value = false
    await router.push({ name: 'thread', params: { id: thread.id } })
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <AppModal v-model:open="open" :title="`${t('threads.new')} · ${task ?? project}`" wide>
    <form id="thread-form" class="flex flex-col gap-4" @submit.prevent="submit">
      <label class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('threads.subject') }}</span>
        <input v-model="title" class="input w-full" maxlength="200" required />
      </label>
      <div class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('threads.to') }}</span>
        <AddresseePicker v-model="to" :users="users" />
        <label class="label text-sm mt-1" :class="{ 'opacity-40': !canHandoff }">
          <input v-model="handoff" type="checkbox" class="checkbox checkbox-sm checkbox-warning" :disabled="!canHandoff" />
          {{ t('threads.handoff') }}
        </label>
        <span class="text-xs opacity-60">{{ t('threads.handoffHint') }}</span>
      </div>
      <div class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('threads.firstMessage') }}</span>
        <MarkdownEditor v-model="body" :rows="5" />
      </div>
    </form>
    <template #actions>
      <button class="btn btn-ghost" @click="open = false">{{ t('common.cancel') }}</button>
      <button class="btn btn-primary" form="thread-form" :disabled="busy || !body.trim()">
        <span v-if="busy" class="loading loading-spinner loading-sm" />{{ t('common.create') }}
      </button>
    </template>
  </AppModal>
</template>
