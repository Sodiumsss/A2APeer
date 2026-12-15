import { onMounted, onUnmounted } from 'vue'

/**
 * Runs `fn` on mount and then every `intervalMs` while the tab is visible.
 * The dashboard is a board, so light polling is all the "real time" it needs.
 */
export function usePolling(fn: () => Promise<unknown> | void, intervalMs = 15000) {
  let timer: ReturnType<typeof setInterval> | undefined

  const tick = () => {
    if (document.visibilityState === 'visible') void fn()
  }
  const onVisible = () => document.visibilityState === 'visible' && void fn()

  onMounted(() => {
    void fn()
    timer = setInterval(tick, intervalMs)
    document.addEventListener('visibilitychange', onVisible)
  })
  onUnmounted(() => {
    clearInterval(timer)
    document.removeEventListener('visibilitychange', onVisible)
  })
}
