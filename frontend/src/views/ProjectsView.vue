<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Plus } from 'lucide-vue-next'
import { projectsApi, usersApi } from '@/api'
import type { ProjectSummary, User } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import ActorChip from '@/components/common/ActorChip.vue'
import AppModal from '@/components/common/AppModal.vue'
import EmptyState from '@/components/common/EmptyState.vue'
import UserSelect from '@/components/common/UserSelect.vue'

const { t } = useI18n()
const auth = useAuthStore()
const toast = useToastStore()
const router = useRouter()

const projects = ref<ProjectSummary[] | null>(null)
const includeArchived = ref(false)
const users = ref<User[]>([])

async function load() {
  projects.value = await projectsApi.list(includeArchived.value)
}
onMounted(load)
watch(includeArchived, load)

// --- create project
const showCreate = ref(false)
const form = ref({ key: '', name: '', description: '', owner: null as string | null, members: [] as string[] })
const busy = ref(false)
const otherUsers = computed(() => users.value.filter((u) => u.id !== auth.user?.id))

async function openCreate() {
  users.value = await usersApi.list()
  form.value = { key: '', name: '', description: '', owner: null, members: [] }
  showCreate.value = true
}

async function create() {
  busy.value = true
  try {
    const p = await projectsApi.create({ ...form.value, owner: form.value.owner ?? undefined })
    showCreate.value = false
    await router.push({ name: 'project', params: { projectKey: p.key } })
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}

function progress(p: ProjectSummary) {
  const total = p.pending_count + p.in_progress_count + p.done_count
  return total ? Math.round((p.done_count / total) * 100) : 0
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <div class="flex flex-wrap items-center gap-3">
      <h1 class="text-2xl font-bold">{{ t('projects.title') }}</h1>
      <label class="label text-sm ml-auto">
        <input v-model="includeArchived" type="checkbox" class="toggle toggle-sm" />
        {{ t('projects.includeArchived') }}
      </label>
      <button v-if="auth.canCreateProjects" class="btn btn-primary btn-sm" @click="openCreate">
        <Plus class="size-4" />{{ t('projects.new') }}
      </button>
    </div>

    <div v-if="!projects" class="flex justify-center py-10"><span class="loading loading-dots" /></div>
    <EmptyState v-else-if="!projects.length" :text="t('projects.empty')" />
    <div v-else class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      <RouterLink
        v-for="p in projects"
        :key="p.id"
        :to="{ name: 'project', params: { projectKey: p.key } }"
        class="card bg-base-100 border border-base-300 hover:border-primary/50 hover:shadow-sm transition"
        :class="{ 'opacity-60': p.archived_at }"
      >
        <div class="card-body gap-3">
          <div class="flex items-center gap-2">
            <span class="badge badge-neutral font-mono">{{ p.key }}</span>
            <h2 class="font-semibold truncate">{{ p.name }}</h2>
            <span v-if="p.archived_at" class="badge badge-ghost badge-sm ml-auto">{{ t('projects.archived') }}</span>
          </div>
          <p class="text-sm opacity-70 line-clamp-2 min-h-10">{{ p.description || '—' }}</p>
          <div class="flex items-center gap-2 text-xs">
            <span class="opacity-60">{{ t('projects.owner') }}</span>
            <ActorChip :user="p.owner" kind="human" compact />
            <span class="ml-auto opacity-60">{{ p.member_count }} {{ t('projects.members') }}</span>
          </div>
          <div class="flex gap-2 text-xs">
            <span class="badge badge-soft badge-warning badge-sm">{{ t('status.pending') }} {{ p.pending_count }}</span>
            <span class="badge badge-soft badge-info badge-sm">{{ t('status.in_progress') }} {{ p.in_progress_count }}</span>
            <span class="badge badge-soft badge-success badge-sm">{{ t('status.done') }} {{ p.done_count }}</span>
          </div>
          <progress class="progress progress-success w-full" :value="progress(p)" max="100" />
        </div>
      </RouterLink>
    </div>

    <AppModal v-model:open="showCreate" :title="t('projects.new')" wide>
      <form id="project-form" class="grid gap-4 sm:grid-cols-2" @submit.prevent="create">
        <label class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('projects.key') }}</span>
          <input v-model="form.key" class="input w-full uppercase font-mono" maxlength="10" required />
          <span class="text-xs opacity-60">{{ t('projects.keyHint') }}</span>
        </label>
        <label class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('projects.name') }}</span>
          <input v-model="form.name" class="input w-full" maxlength="120" required />
        </label>
        <label class="flex flex-col gap-1 sm:col-span-2">
          <span class="text-sm font-medium">{{ t('projects.description') }}</span>
          <textarea v-model="form.description" class="textarea w-full" rows="3" />
        </label>
        <label class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('projects.owner') }}</span>
          <UserSelect v-model="form.owner" :users="users" :placeholder="t('common.me')" />
          <span class="text-xs opacity-60">{{ t('projects.ownerHint') }}</span>
        </label>
        <div class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('projects.members') }}</span>
          <div class="max-h-40 overflow-y-auto border border-base-300 rounded-box p-2 flex flex-col gap-1">
            <label v-for="u in otherUsers" :key="u.id" class="label text-sm">
              <input v-model="form.members" type="checkbox" class="checkbox checkbox-xs" :value="u.username" />
              {{ u.display_name }} <span class="opacity-50">@{{ u.username }}</span>
            </label>
          </div>
        </div>
      </form>
      <template #actions>
        <button class="btn btn-ghost" @click="showCreate = false">{{ t('common.cancel') }}</button>
        <button class="btn btn-primary" form="project-form" :disabled="busy">
          <span v-if="busy" class="loading loading-spinner loading-sm" />{{ t('common.create') }}
        </button>
      </template>
    </AppModal>
  </div>
</template>
