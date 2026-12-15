<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { authApi, usersApi } from '@/api'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { locales, setLocale, type Locale } from '@/i18n'
import RoleBadge from '@/components/common/RoleBadge.vue'

const { t, locale } = useI18n()
const auth = useAuthStore()
const toast = useToastStore()

const displayName = ref(auth.user?.display_name ?? '')
const email = ref(auth.user?.email ?? '')
const current = ref('')
const next = ref('')

async function saveProfile() {
  if (!auth.user) return
  try {
    auth.user = await usersApi.update(auth.user.id, { display_name: displayName.value, email: email.value })
    toast.success(t('common.saved'))
  } catch (e) {
    toast.error(e)
  }
}

async function changePassword() {
  try {
    await authApi.changePassword(current.value, next.value)
    current.value = ''
    next.value = ''
    toast.success(t('common.saved'))
  } catch (e) {
    toast.error(e)
  }
}
</script>

<template>
  <div class="flex flex-col gap-6 max-w-xl">
    <h1 class="text-2xl font-bold">{{ t('profile.title') }}</h1>

    <form class="card bg-base-100 border border-base-300" @submit.prevent="saveProfile">
      <div class="card-body gap-3">
        <div class="flex items-center gap-2">
          <span class="font-mono">@{{ auth.user?.username }}</span>
          <RoleBadge v-if="auth.user" :role="auth.user.role" />
        </div>
        <label class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('admin.displayName') }}</span>
          <input v-model="displayName" class="input w-full" required />
        </label>
        <label class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('admin.email') }}</span>
          <input v-model="email" type="email" class="input w-full" />
        </label>
        <label class="flex flex-col gap-1">
          <span class="text-sm font-medium">{{ t('profile.language') }}</span>
          <select class="select w-full" :value="locale" @change="setLocale(($event.target as HTMLSelectElement).value as Locale)">
            <option v-for="l in locales" :key="l.code" :value="l.code">{{ l.label }}</option>
          </select>
        </label>
        <button class="btn btn-primary self-start">{{ t('common.save') }}</button>
      </div>
    </form>

    <form class="card bg-base-100 border border-base-300" @submit.prevent="changePassword">
      <div class="card-body gap-3">
        <h2 class="font-semibold">{{ t('profile.changePassword') }}</h2>
        <input v-model="current" type="password" class="input w-full" :placeholder="t('profile.currentPassword')" autocomplete="current-password" required />
        <input v-model="next" type="password" class="input w-full" :placeholder="t('profile.newPassword')" minlength="8" autocomplete="new-password" required />
        <button class="btn self-start">{{ t('common.save') }}</button>
      </div>
    </form>
  </div>
</template>
