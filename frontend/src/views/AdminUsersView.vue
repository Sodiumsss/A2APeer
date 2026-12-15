<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { KeyRound, Plus } from 'lucide-vue-next'
import { usersApi, type NewUserInput } from '@/api'
import type { Role, User } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import AppModal from '@/components/common/AppModal.vue'
import { formatDateTime } from '@/utils/format'

const { t } = useI18n()
const auth = useAuthStore()
const toast = useToastStore()
const roles: Role[] = ['admin', 'manager', 'engineer']

const users = ref<User[]>([])
const includeInactive = ref(false)
async function load() {
  users.value = await usersApi.list(includeInactive.value)
}
onMounted(load)
watch(includeInactive, load)

async function update(u: User, patch: Partial<Pick<User, 'role' | 'is_active'>>) {
  try {
    const updated = await usersApi.update(u.id, patch)
    Object.assign(u, updated)
  } catch (e) {
    toast.error(e)
    await load()
  }
}

// --- create
const showCreate = ref(false)
const form = ref<NewUserInput>({ username: '', display_name: '', email: '', role: 'engineer', password: '' })
async function create() {
  try {
    await usersApi.create({ ...form.value, email: form.value.email || null })
    showCreate.value = false
    form.value = { username: '', display_name: '', email: '', role: 'engineer', password: '' }
    await load()
  } catch (e) {
    toast.error(e)
  }
}

// --- reset password
const resetFor = ref<User | null>(null)
const showReset = ref(false)
const newPassword = ref('')
function openReset(u: User) {
  resetFor.value = u
  newPassword.value = ''
  showReset.value = true
}
async function reset() {
  if (!resetFor.value) return
  try {
    await usersApi.resetPassword(resetFor.value.id, newPassword.value)
    showReset.value = false
    toast.success(t('common.saved'))
  } catch (e) {
    toast.error(e)
  }
}
</script>

<template>
  <div class="flex flex-col gap-5">
    <div class="flex flex-wrap items-center gap-3">
      <h1 class="text-2xl font-bold">{{ t('admin.users') }}</h1>
      <label class="label text-sm ml-auto">
        <input v-model="includeInactive" type="checkbox" class="toggle toggle-sm" />{{ t('admin.includeInactive') }}
      </label>
      <button class="btn btn-primary btn-sm" @click="showCreate = true"><Plus class="size-4" />{{ t('admin.newUser') }}</button>
    </div>

    <div class="overflow-x-auto bg-base-100 border border-base-300 rounded-box">
      <table class="table">
        <thead>
          <tr>
            <th>{{ t('auth.username') }}</th>
            <th>{{ t('admin.displayName') }}</th>
            <th>{{ t('admin.role') }}</th>
            <th>{{ t('admin.status') }}</th>
            <th>{{ t('tasks.createdAt') }}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr v-for="u in users" :key="u.id" :class="{ 'opacity-50': !u.is_active }">
            <td class="font-mono">@{{ u.username }}</td>
            <td>
              <div>{{ u.display_name }}</div>
              <div v-if="u.email" class="text-xs opacity-60">{{ u.email }}</div>
            </td>
            <td>
              <select
                class="select select-sm w-32"
                :value="u.role"
                :disabled="u.id === auth.user?.id"
                @change="update(u, { role: ($event.target as HTMLSelectElement).value as Role })"
              >
                <option v-for="r in roles" :key="r" :value="r">{{ t(`roles.${r}`) }}</option>
              </select>
            </td>
            <td>
              <input
                type="checkbox"
                class="toggle toggle-sm toggle-success"
                :checked="u.is_active"
                :disabled="u.id === auth.user?.id"
                @change="update(u, { is_active: ($event.target as HTMLInputElement).checked })"
              />
            </td>
            <td class="text-xs">{{ formatDateTime(u.created_at) }}</td>
            <td class="text-right whitespace-nowrap">
              <button class="btn btn-ghost btn-xs" @click="openReset(u)">{{ t('admin.resetPassword') }}</button>
              <RouterLink v-if="u.is_active" :to="{ name: 'agent', query: { user: u.id } }" class="btn btn-ghost btn-xs">
                <KeyRound class="size-3.5" />{{ t('admin.issueToken') }}
              </RouterLink>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <AppModal v-model:open="showCreate" :title="t('admin.newUser')">
      <form id="user-form" class="flex flex-col gap-3" @submit.prevent="create">
        <input v-model="form.username" class="input w-full" :placeholder="t('auth.username')" required />
        <input v-model="form.display_name" class="input w-full" :placeholder="t('admin.displayName')" required />
        <input v-model="form.email" type="email" class="input w-full" :placeholder="`${t('admin.email')} (${t('common.optional')})`" />
        <select v-model="form.role" class="select w-full">
          <option v-for="r in roles" :key="r" :value="r">{{ t(`roles.${r}`) }}</option>
        </select>
        <input v-model="form.password" type="password" class="input w-full" :placeholder="t('admin.newPassword')" minlength="8" required />
      </form>
      <template #actions>
        <button class="btn btn-ghost" @click="showCreate = false">{{ t('common.cancel') }}</button>
        <button class="btn btn-primary" form="user-form">{{ t('common.create') }}</button>
      </template>
    </AppModal>

    <AppModal v-model:open="showReset" :title="`${t('admin.resetPassword')} · @${resetFor?.username ?? ''}`">
      <form id="reset-form" @submit.prevent="reset">
        <input v-model="newPassword" type="password" class="input w-full" :placeholder="t('admin.newPassword')" minlength="8" required />
      </form>
      <template #actions>
        <button class="btn btn-ghost" @click="showReset = false">{{ t('common.cancel') }}</button>
        <button class="btn btn-primary" form="reset-form">{{ t('common.save') }}</button>
      </template>
    </AppModal>
  </div>
</template>
