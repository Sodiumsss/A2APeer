import { defineStore } from 'pinia'
import { ref } from 'vue'
import { ApiError } from '@/api/http'

export interface Toast {
  id: number
  kind: 'success' | 'error' | 'info'
  text: string
}

let seq = 0

export const useToastStore = defineStore('toast', () => {
  const toasts = ref<Toast[]>([])

  function push(kind: Toast['kind'], text: string) {
    const id = ++seq
    toasts.value.push({ id, kind, text })
    setTimeout(() => (toasts.value = toasts.value.filter((t) => t.id !== id)), kind === 'error' ? 6000 : 3000)
  }

  return {
    toasts,
    success: (text: string) => push('success', text),
    info: (text: string) => push('info', text),
    error: (err: unknown) => push('error', err instanceof ApiError || err instanceof Error ? err.message : String(err)),
  }
})
