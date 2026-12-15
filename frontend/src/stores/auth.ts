import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { authApi } from '@/api'
import { session } from '@/api/http'
import type { User } from '@/api/types'

export const useAuthStore = defineStore('auth', () => {
  const user = ref<User | null>(null)
  const token = ref<string | null>(session.get())

  const isAuthenticated = computed(() => !!token.value)
  const isAdmin = computed(() => user.value?.role === 'admin')
  const canCreateProjects = computed(() => user.value?.role === 'admin' || user.value?.role === 'manager')

  async function login(username: string, password: string) {
    const res = await authApi.login(username, password)
    session.set(res.token)
    token.value = res.token
    user.value = res.user
  }

  /** Restores the current user from a stored session; clears it when invalid. */
  async function restore() {
    if (!token.value || user.value) return
    try {
      user.value = await authApi.me()
    } catch {
      clear()
    }
  }

  async function logout() {
    try {
      await authApi.logout()
    } finally {
      clear()
    }
  }

  function clear() {
    session.clear()
    token.value = null
    user.value = null
  }

  return { user, token, isAuthenticated, isAdmin, canCreateProjects, login, restore, logout, clear }
})
