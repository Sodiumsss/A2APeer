<script setup lang="ts">
import { ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { locales, setLocale, type Locale } from '@/i18n'

const auth = useAuthStore()
const toast = useToastStore()
const route = useRoute()
const router = useRouter()

const username = ref('')
const password = ref('')
const busy = ref(false)

async function submit() {
  busy.value = true
  try {
    await auth.login(username.value, password.value)
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/'
    await router.replace(redirect)
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="min-h-screen flex items-center justify-center bg-base-200 p-4">
    <div class="card bg-base-100 w-full max-w-sm shadow-xl">
      <form class="card-body gap-4" @submit.prevent="submit">
        <div class="flex items-center gap-3">
          <img src="/favicon.svg" class="size-10" alt="" />
          <div>
            <h1 class="text-xl font-bold">{{ $t('auth.title') }}</h1>
            <p class="text-xs opacity-60">{{ $t('auth.subtitle') }}</p>
          </div>
        </div>
        <label class="floating-label">
          <span>{{ $t('auth.username') }}</span>
          <input v-model="username" class="input w-full" :placeholder="$t('auth.username')" autocomplete="username" required />
        </label>
        <label class="floating-label">
          <span>{{ $t('auth.password') }}</span>
          <input
            v-model="password"
            type="password"
            class="input w-full"
            :placeholder="$t('auth.password')"
            autocomplete="current-password"
            required
          />
        </label>
        <button class="btn btn-primary" :disabled="busy">
          <span v-if="busy" class="loading loading-spinner loading-sm" />
          {{ $t('auth.login') }}
        </button>
        <div class="flex justify-between items-center text-xs opacity-60">
          <span>{{ $t('common.selfHosted') }}</span>
        </div>
        <div class="flex gap-2 justify-center">
          <button
            v-for="l in locales"
            :key="l.code"
            type="button"
            class="btn btn-ghost btn-xs"
            @click="setLocale(l.code as Locale)"
          >
            {{ l.label }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>
