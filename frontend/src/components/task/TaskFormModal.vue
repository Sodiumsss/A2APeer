<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { tasksApi } from '@/api'
import type { ProjectDetail, TaskDetail } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import AppModal from '@/components/common/AppModal.vue'
import MarkdownEditor from '@/components/common/MarkdownEditor.vue'
import UserSelect from '@/components/common/UserSelect.vue'

const props = defineProps<{ project: ProjectDetail }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ created: [task: TaskDetail] }>()

const { t } = useI18n()
const auth = useAuthStore()
const toast = useToastStore()

const title = ref('')
const description = ref(t('tasks.descriptionPlaceholder'))
const assignee = ref<string | null>(null)
const busy = ref(false)

async function submit() {
  busy.value = true
  try {
    const task = await tasksApi.create({
      project: props.project.key,
      title: title.value,
      description: description.value,
      assignee: assignee.value,
    })
    toast.success(`${task.key} ✓`)
    emit('created', task)
    open.value = false
    title.value = ''
    description.value = t('tasks.descriptionPlaceholder')
    assignee.value = null
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <AppModal v-model:open="open" :title="`${t('tasks.new')} · ${project.key}`" wide>
    <form id="task-form" class="flex flex-col gap-4" @submit.prevent="submit">
      <label class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('tasks.title') }}</span>
        <input v-model="title" class="input w-full" maxlength="200" required />
      </label>
      <div class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('tasks.description') }}</span>
        <span class="text-xs opacity-60">{{ t('tasks.descriptionHint') }}</span>
        <MarkdownEditor v-model="description" :rows="10" />
      </div>
      <label class="flex flex-col gap-1">
        <span class="text-sm font-medium">{{ t('tasks.assignee') }} <span class="opacity-50">({{ t('common.optional') }})</span></span>
        <UserSelect
          v-if="project.permissions.manage"
          v-model="assignee"
          :users="project.members.map((m) => m.user)"
          :placeholder="t('tasks.unassigned')"
        />
        <select v-else v-model="assignee" class="select w-full">
          <option :value="null">{{ t('tasks.unassigned') }}</option>
          <option :value="auth.user?.username">{{ t('common.me') }}</option>
        </select>
      </label>
    </form>
    <template #actions>
      <button class="btn btn-ghost" @click="open = false">{{ t('common.cancel') }}</button>
      <button class="btn btn-primary" form="task-form" :disabled="busy">
        <span v-if="busy" class="loading loading-spinner loading-sm" />{{ t('common.create') }}
      </button>
    </template>
  </AppModal>
</template>
