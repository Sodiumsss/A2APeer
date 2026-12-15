<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { useClipboard } from '@vueuse/core'
import { Copy, KeyRound, Plus } from 'lucide-vue-next'
import { tokensApi, usersApi } from '@/api'
import type { ApiToken, IssuedToken, User } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import ActorChip from '@/components/common/ActorChip.vue'
import EmptyState from '@/components/common/EmptyState.vue'
import { formatDateTime, timeAgo } from '@/utils/format'

const { t } = useI18n()
const auth = useAuthStore()
const toast = useToastStore()
const route = useRoute()
const { copy, copied } = useClipboard({ legacy: true })

const tokens = ref<ApiToken[]>([])
const users = ref<User[]>([])
const name = ref('')
const forUser = ref<string>('')
const issued = ref<IssuedToken | null>(null)
const busy = ref(false)

const mcpUrl = `${window.location.origin}/mcp`

async function load() {
  tokens.value = await tokensApi.list()
}
onMounted(async () => {
  await load()
  if (auth.isAdmin) {
    users.value = await usersApi.list()
    if (typeof route.query.user === 'string') forUser.value = route.query.user
  }
})

async function issue() {
  busy.value = true
  try {
    issued.value = await tokensApi.issue(name.value, forUser.value || undefined)
    name.value = ''
    await load()
  } catch (e) {
    toast.error(e)
  } finally {
    busy.value = false
  }
}

async function revoke(tk: ApiToken) {
  try {
    await tokensApi.revoke(tk.id)
    await load()
  } catch (e) {
    toast.error(e)
  }
}

const tokenText = computed(() => issued.value?.token ?? t('agent.placeholder'))
const snippets = computed(() => [
  {
    title: t('agent.claudeCode'),
    code: `claude mcp add --transport http a2apeer ${mcpUrl} \\\n  --header "Authorization: Bearer ${tokenText.value}"`,
  },
  {
    title: t('agent.jsonConfig'),
    code: JSON.stringify(
      { mcpServers: { a2apeer: { type: 'http', url: mcpUrl, headers: { Authorization: `Bearer ${tokenText.value}` } } } },
      null,
      2,
    ),
  },
  {
    title: t('agent.stdioBridge'),
    code: JSON.stringify(
      {
        mcpServers: {
          a2apeer: {
            command: 'npx',
            args: ['-y', 'mcp-remote', mcpUrl, '--header', 'Authorization:${A2A_AUTH}'],
            env: { A2A_AUTH: `Bearer ${tokenText.value}` },
          },
        },
      },
      null,
      2,
    ),
  },
])
</script>

<template>
  <div class="flex flex-col gap-6 max-w-5xl">
    <div>
      <h1 class="text-2xl font-bold flex items-center gap-2"><KeyRound class="size-6" />{{ t('agent.title') }}</h1>
      <p class="text-sm opacity-70 mt-1 max-w-3xl">{{ t('agent.intro') }}</p>
    </div>

    <form class="card bg-base-100 border border-base-300" @submit.prevent="issue">
      <div class="card-body gap-3">
        <div class="flex flex-wrap gap-2 items-end">
          <label class="flex flex-col gap-1 flex-1 min-w-64">
            <span class="text-sm font-medium">{{ t('agent.tokenName') }}</span>
            <input v-model="name" class="input w-full" maxlength="64" required />
          </label>
          <label v-if="auth.isAdmin" class="flex flex-col gap-1 min-w-56">
            <span class="text-sm font-medium">{{ t('agent.forUser') }}</span>
            <select v-model="forUser" class="select w-full">
              <option value="">{{ t('common.me') }}</option>
              <option v-for="u in users.filter((x) => x.id !== auth.user?.id)" :key="u.id" :value="u.id">
                {{ u.display_name }} (@{{ u.username }})
              </option>
            </select>
          </label>
          <button class="btn btn-primary" :disabled="busy"><Plus class="size-4" />{{ t('agent.newToken') }}</button>
        </div>
        <div v-if="issued" class="alert alert-success alert-soft flex-col items-start">
          <span class="text-sm">{{ t('agent.tokenOnce') }}</span>
          <div class="flex w-full gap-2 items-center">
            <code class="flex-1 font-mono text-sm break-all bg-base-100 rounded px-2 py-1">{{ issued.token }}</code>
            <button type="button" class="btn btn-sm" @click="copy(issued.token)">
              <Copy class="size-4" />{{ copied ? t('common.copied') : t('common.copy') }}
            </button>
          </div>
        </div>
      </div>
    </form>

    <section class="flex flex-col gap-3">
      <h2 class="font-semibold">{{ t('agent.setup') }}</h2>
      <div v-for="s in snippets" :key="s.title" class="card bg-base-100 border border-base-300">
        <div class="card-body gap-2">
          <div class="flex items-center">
            <span class="text-sm font-medium">{{ s.title }}</span>
            <button class="btn btn-ghost btn-xs ml-auto" @click="copy(s.code)"><Copy class="size-3.5" />{{ t('common.copy') }}</button>
          </div>
          <pre class="bg-base-200 rounded-box p-3 text-xs overflow-x-auto"><code>{{ s.code }}</code></pre>
        </div>
      </div>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="font-semibold">{{ auth.isAdmin ? t('agent.allTokens') : t('agent.tokens') }}</h2>
      <EmptyState v-if="!tokens.length" :text="t('tasks.empty')" />
      <div v-else class="overflow-x-auto bg-base-100 border border-base-300 rounded-box">
        <table class="table table-sm">
          <thead>
            <tr>
              <th>{{ t('agent.tokenName').split('（')[0].split(' (')[0] }}</th>
              <th>Prefix</th>
              <th v-if="auth.isAdmin">{{ t('agent.owner') }}</th>
              <th>{{ t('tasks.createdAt') }}</th>
              <th>{{ t('agent.lastUsed') }}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            <tr v-for="tk in tokens" :key="tk.id" :class="{ 'opacity-50': tk.revoked_at }">
              <td class="font-medium">{{ tk.name }}</td>
              <td class="font-mono text-xs">{{ tk.token_prefix }}…</td>
              <td v-if="auth.isAdmin"><ActorChip :user="tk.user ?? null" kind="agent" compact /></td>
              <td :title="formatDateTime(tk.created_at)">{{ timeAgo(tk.created_at) }}</td>
              <td>{{ tk.last_used_at ? timeAgo(tk.last_used_at) : t('agent.never') }}</td>
              <td class="text-right">
                <span v-if="tk.revoked_at" class="badge badge-ghost badge-sm">{{ t('agent.revoked') }}</span>
                <button v-else class="btn btn-ghost btn-xs text-error" @click="revoke(tk)">{{ t('agent.revoke') }}</button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>
