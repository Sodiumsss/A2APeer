<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { FolderKanban, Inbox, KeyRound, Languages, LayoutDashboard, LogOut, Menu, UserCog, Users } from 'lucide-vue-next'
import { useAuthStore } from '@/stores/auth'
import { useAttentionStore } from '@/stores/attention'
import { usePolling } from '@/composables/usePolling'
import { locales, setLocale, type Locale } from '@/i18n'
import RoleBadge from '@/components/common/RoleBadge.vue'

const auth = useAuthStore()
const attention = useAttentionStore()
const router = useRouter()

usePolling(() => attention.refresh().catch(() => {}), 20000)

const nav = computed(() => [
  { to: { name: 'dashboard' }, label: 'nav.dashboard', icon: LayoutDashboard },
  { to: { name: 'projects' }, label: 'nav.projects', icon: FolderKanban },
  { to: { name: 'inbox' }, label: 'nav.inbox', icon: Inbox, badge: attention.inboxCount },
  { to: { name: 'agent' }, label: 'nav.agentAccess', icon: KeyRound },
  ...(auth.isAdmin ? [{ to: { name: 'admin-users' }, label: 'nav.users', icon: Users }] : []),
])

async function logout() {
  closeMenus()
  await auth.logout()
  await router.push({ name: 'login' })
}

/** daisyUI dropdowns are focus-driven; drop focus so they close after a choice. */
function closeMenus() {
  ;(document.activeElement as HTMLElement | null)?.blur()
}

function chooseLocale(code: Locale) {
  setLocale(code)
  closeMenus()
}
</script>

<template>
  <div class="drawer lg:drawer-open min-h-screen">
    <input id="nav-drawer" type="checkbox" class="drawer-toggle" />
    <div class="drawer-content flex flex-col bg-base-200/40">
      <header class="navbar bg-base-100 border-b border-base-300 sticky top-0 z-30 px-4">
        <div class="flex-none lg:hidden">
          <label for="nav-drawer" class="btn btn-square btn-ghost btn-sm"><Menu class="size-5" /></label>
        </div>
        <div class="flex-1" />
        <div class="flex items-center gap-2">
          <div class="dropdown dropdown-end">
            <div tabindex="0" role="button" class="btn btn-ghost btn-sm"><Languages class="size-4" /></div>
            <ul tabindex="0" class="dropdown-content menu bg-base-100 rounded-box z-40 w-36 p-2 shadow">
              <li v-for="l in locales" :key="l.code">
                <a @click="chooseLocale(l.code as Locale)">{{ l.label }}</a>
              </li>
            </ul>
          </div>
          <div class="dropdown dropdown-end">
            <div tabindex="0" role="button" class="btn btn-ghost btn-sm gap-2">
              <span class="font-medium">{{ auth.user?.display_name }}</span>
              <RoleBadge v-if="auth.user" :role="auth.user.role" />
            </div>
            <ul tabindex="0" class="dropdown-content menu bg-base-100 rounded-box z-40 w-44 p-2 shadow">
              <li>
                <RouterLink :to="{ name: 'profile' }" @click="closeMenus"><UserCog class="size-4" />{{ $t('nav.profile') }}</RouterLink>
              </li>
              <li>
                <a @click="logout"><LogOut class="size-4" />{{ $t('nav.logout') }}</a>
              </li>
            </ul>
          </div>
        </div>
      </header>
      <main class="flex-1 p-4 lg:p-6 max-w-7xl w-full mx-auto">
        <RouterView />
      </main>
      <footer class="text-center text-xs opacity-50 py-3">A2APeer · {{ $t('common.selfHosted') }}</footer>
    </div>
    <div class="drawer-side z-40">
      <label for="nav-drawer" aria-label="close sidebar" class="drawer-overlay" />
      <aside class="bg-base-100 border-r border-base-300 min-h-full w-60 flex flex-col">
        <RouterLink to="/" class="flex items-center gap-2 px-5 h-16 border-b border-base-300">
          <img src="/favicon.svg" class="size-7" alt="" />
          <span class="font-bold text-lg tracking-tight">A2APeer</span>
        </RouterLink>
        <ul class="menu w-full p-3 gap-1">
          <li v-for="item in nav" :key="item.label">
            <RouterLink
              :to="item.to"
              :active-class="item.to.name === 'dashboard' ? '' : 'menu-active'"
              exact-active-class="menu-active"
            >
              <component :is="item.icon" class="size-4" />
              {{ $t(item.label) }}
              <span v-if="item.badge" class="badge badge-sm badge-primary ml-auto">{{ item.badge }}</span>
            </RouterLink>
          </li>
        </ul>
        <div class="mt-auto p-4 text-xs opacity-60 leading-relaxed">{{ $t('auth.subtitle') }}</div>
      </aside>
    </div>
  </div>
</template>
