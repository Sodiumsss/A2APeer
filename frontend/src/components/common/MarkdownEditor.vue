<script setup lang="ts">
import { ref } from 'vue'
import { Paperclip } from 'lucide-vue-next'
import { filesApi } from '@/api'
import { useToastStore } from '@/stores/toast'
import MarkdownView from './MarkdownView.vue'

/** Markdown textarea with preview and image/video upload that inserts the returned snippet. */
const props = defineProps<{ placeholder?: string; rows?: number; task?: string }>()
const model = defineModel<string>({ required: true })

const toast = useToastStore()
const tab = ref<'write' | 'preview'>('write')
const uploading = ref(false)
const textarea = ref<HTMLTextAreaElement>()
const fileInput = ref<HTMLInputElement>()

async function onFiles(event: Event) {
  const files = Array.from((event.target as HTMLInputElement).files ?? [])
  if (!files.length) return
  uploading.value = true
  try {
    for (const file of files) {
      const att = await filesApi.upload(file, props.task)
      insert(`\n${att.markdown}\n`)
    }
  } catch (e) {
    toast.error(e)
  } finally {
    uploading.value = false
    if (fileInput.value) fileInput.value.value = ''
  }
}

function insert(snippet: string) {
  const el = textarea.value
  const value = model.value ?? ''
  if (!el) {
    model.value = value + snippet
    return
  }
  const start = el.selectionStart ?? value.length
  const end = el.selectionEnd ?? value.length
  model.value = value.slice(0, start) + snippet + value.slice(end)
}
</script>

<template>
  <div class="border border-base-300 rounded-box">
    <div class="flex items-center justify-between border-b border-base-300 px-2 py-1">
      <div role="tablist" class="tabs tabs-xs tabs-box">
        <button type="button" role="tab" class="tab" :class="{ 'tab-active': tab === 'write' }" @click="tab = 'write'">
          {{ $t('common.write') }}
        </button>
        <button
          type="button"
          role="tab"
          class="tab"
          :class="{ 'tab-active': tab === 'preview' }"
          @click="tab = 'preview'"
        >
          {{ $t('common.preview') }}
        </button>
      </div>
      <button type="button" class="btn btn-ghost btn-xs" :disabled="uploading" @click="fileInput?.click()">
        <span v-if="uploading" class="loading loading-spinner loading-xs" />
        <Paperclip v-else class="size-3.5" />
        {{ uploading ? $t('common.uploading') : $t('common.upload') }}
      </button>
      <input ref="fileInput" type="file" class="hidden" multiple accept="image/*,video/*,*/*" @change="onFiles" />
    </div>
    <textarea
      v-show="tab === 'write'"
      ref="textarea"
      v-model="model"
      class="textarea textarea-ghost w-full font-mono text-sm focus:outline-none border-0"
      :rows="rows ?? 8"
      :placeholder="placeholder"
    />
    <div v-if="tab === 'preview'" class="p-3 min-h-24">
      <MarkdownView :source="model || '—'" />
    </div>
  </div>
</template>
