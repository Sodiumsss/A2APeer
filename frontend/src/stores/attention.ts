import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { collabApi } from '@/api'
import type { Overview } from '@/api/types'

/** The caller's overview, shared by the sidebar badges and the dashboard page. */
export const useAttentionStore = defineStore('attention', () => {
  const overview = ref<Overview | null>(null)

  const inboxCount = computed(() =>
    overview.value ? overview.value.unread_for_human + overview.value.handoffs_for_me.length : 0,
  )

  async function refresh() {
    overview.value = await collabApi.overview()
  }

  return { overview, inboxCount, refresh }
})
