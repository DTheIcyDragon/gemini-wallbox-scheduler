<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  CalendarClock,
  LayoutDashboard,
  LogOut,
  Monitor,
  Moon,
  ScrollText,
  Settings,
  Sun,
  Zap,
} from 'lucide-vue-next'
import { api, setUnauthorizedHandler } from './api'
import { useTheme } from './composables/useTheme'
import type { AuthStatusDto, LiveSnapshot } from './types'
import { formatPowerKw } from './utils/format'
import DashboardView from './components/DashboardView.vue'
import LoginView from './components/LoginView.vue'
import LogsView from './components/LogsView.vue'
import SchedulesView from './components/SchedulesView.vue'
import SettingsView from './components/SettingsView.vue'

type TabId = 'dashboard' | 'schedules' | 'logs' | 'settings'

const activeTab = ref<TabId>('dashboard')
const { theme, cycleTheme } = useTheme()

const authStatus = ref<AuthStatusDto>({
  auth_required: false,
  authenticated: true,
  enforced_by_env: false,
})
const authChecked = ref(false)

const snapshot = ref<LiveSnapshot>({
  wallbox_online: false,
  wallbox_configured: false,
  last_poll_at: null,
  last_error: null,
  wallbox: null,
  effective_target: {
    amp: null,
    amp_source: null,
    psm: null,
    psm_source: null,
    frc: null,
    frc_source: null,
    dwo: { mode: 'inherit' },
    dwo_source: null,
    active_rules: [],
    sync_key: '',
  },
  deviations: [],
  pause_state: {
    is_paused: false,
    mode: 'active',
    paused_until: null,
    pause_until_next_change: false,
  },
  next_transition_at: null,
  wallbox_name: 'Gemini Wallbox',
  max_ampere: 16,
  timezone: 'Europe/Berlin',
})

const sseConnected = ref(false)
let eventSource: EventSource | null = null

const navItems: { id: TabId; label: string; icon: typeof LayoutDashboard }[] = [
  { id: 'dashboard', label: 'Dashboard', icon: LayoutDashboard },
  { id: 'schedules', label: 'Zeitpläne', icon: CalendarClock },
  { id: 'logs', label: 'Protokoll', icon: ScrollText },
  { id: 'settings', label: 'Einstellungen', icon: Settings },
]

const themeLabel = computed(() => {
  if (theme.value === 'light') return 'Hell'
  if (theme.value === 'dark') return 'Dunkel'
  return 'System'
})

function closeSse() {
  if (eventSource) {
    eventSource.close()
    eventSource = null
  }
  sseConnected.value = false
}

function startSse() {
  closeSse()
  const es = new EventSource('/api/events')
  es.addEventListener('snapshot', (ev) => {
    try {
      snapshot.value = JSON.parse((ev as MessageEvent).data) as LiveSnapshot
      sseConnected.value = true
    } catch {
      // ignorieren
    }
  })
  es.onopen = () => {
    sseConnected.value = true
  }
  es.onerror = () => {
    sseConnected.value = false
  }
  eventSource = es
}

async function initSession() {
  try {
    authStatus.value = await api.getAuthStatus()
  } catch {
    // Fallback
  } finally {
    authChecked.value = true
  }

  if (!authStatus.value.auth_required || authStatus.value.authenticated) {
    try {
      snapshot.value = await api.getStatus()
    } catch {
      // SSE übernimmt
    }
    startSse()
  } else {
    closeSse()
  }
}

async function handleAuthenticated() {
  await initSession()
}

async function logout() {
  await api.logout()
  closeSse()
  authStatus.value.authenticated = false
}

onMounted(() => {
  setUnauthorizedHandler(() => {
    closeSse()
    authStatus.value.auth_required = true
    authStatus.value.authenticated = false
  })
  initSession()
})

onUnmounted(() => {
  closeSse()
})
</script>

<template>
  <div v-if="!authChecked" class="flex min-h-screen items-center justify-center text-sm text-slate-500">
    Wird geladen…
  </div>

  <LoginView
    v-else-if="authStatus.auth_required && !authStatus.authenticated"
    @authenticated="handleAuthenticated"
  />

  <div v-else class="min-h-screen bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
    <!-- Desktop Sidebar -->
    <aside
      class="fixed inset-y-0 left-0 z-30 hidden w-60 flex-col border-r border-slate-200 bg-white p-4 md:flex dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="mb-6 flex items-center gap-3 px-2">
        <div
          class="flex h-10 w-10 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
        >
          <Zap class="h-5 w-5" />
        </div>
        <div class="min-w-0">
          <p class="truncate text-sm font-semibold">{{ snapshot.wallbox_name }}</p>
          <p class="text-[11px] text-slate-500 dark:text-slate-400">go-e Gemini API v2</p>
        </div>
      </div>

      <nav class="flex-1 space-y-1">
        <button
          v-for="item in navItems"
          :key="item.id"
          type="button"
          class="flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-sm font-medium transition"
          :class="
            activeTab === item.id
              ? 'bg-emerald-500/12 text-emerald-700 dark:text-emerald-300'
              : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100'
          "
          @click="activeTab = item.id"
        >
          <component :is="item.icon" class="h-4 w-4" />
          {{ item.label }}
        </button>
      </nav>

      <div class="space-y-2 border-t border-slate-200 pt-3 dark:border-slate-800">
        <button
          type="button"
          class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
          @click="cycleTheme"
        >
          <span class="flex items-center gap-2">
            <Sun v-if="theme === 'light'" class="h-4 w-4" />
            <Moon v-else-if="theme === 'dark'" class="h-4 w-4" />
            <Monitor v-else class="h-4 w-4" />
            Design: {{ themeLabel }}
          </span>
        </button>

        <button
          v-if="authStatus.auth_required"
          type="button"
          class="flex w-full items-center gap-2 rounded-xl px-3 py-2 text-xs font-medium text-rose-600 hover:bg-rose-50 dark:text-rose-400 dark:hover:bg-rose-950/40"
          @click="logout"
        >
          <LogOut class="h-4 w-4" />
          Abmelden
        </button>
      </div>
    </aside>

    <!-- Hauptbereich -->
    <div class="pb-20 md:pb-8 md:pl-60">
      <!-- Top Header -->
      <header
        class="sticky top-0 z-20 flex items-center justify-between border-b border-slate-200 bg-white/85 px-4 py-3 backdrop-blur-md md:px-6 dark:border-slate-800 dark:bg-slate-900/85"
      >
        <div class="flex items-center gap-2.5">
          <Zap class="h-5 w-5 text-emerald-600 md:hidden dark:text-emerald-400" />
          <h1 class="text-base font-semibold">
            {{ navItems.find((i) => i.id === activeTab)?.label }}
          </h1>
        </div>

        <div class="flex items-center gap-2">
          <!-- Status-Pille -->
          <div
            class="inline-flex items-center gap-2 rounded-full border px-3 py-1 text-xs font-medium"
            :class="
              snapshot.wallbox_online
                ? 'border-emerald-200 bg-emerald-50 text-emerald-800 dark:border-emerald-800/70 dark:bg-emerald-950/50 dark:text-emerald-200'
                : 'border-slate-200 bg-slate-100 text-slate-600 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300'
            "
          >
            <span
              class="h-2 w-2 rounded-full"
              :class="snapshot.wallbox_online ? 'bg-emerald-500' : 'bg-slate-400'"
            />
            <span v-if="snapshot.wallbox_online && snapshot.wallbox">
              Online · {{ formatPowerKw(snapshot.wallbox.power_w) }}
            </span>
            <span v-else-if="snapshot.wallbox_configured">Offline</span>
            <span v-else>Nicht eingerichtet</span>
          </div>

          <!-- Mobile Theme & Logout -->
          <button
            type="button"
            class="rounded-xl p-2 text-slate-600 hover:bg-slate-100 md:hidden dark:text-slate-300 dark:hover:bg-slate-800"
            :title="`Design: ${themeLabel}`"
            @click="cycleTheme"
          >
            <Sun v-if="theme === 'light'" class="h-4 w-4" />
            <Moon v-else-if="theme === 'dark'" class="h-4 w-4" />
            <Monitor v-else class="h-4 w-4" />
          </button>

          <button
            v-if="authStatus.auth_required"
            type="button"
            class="rounded-xl p-2 text-rose-600 hover:bg-rose-50 md:hidden dark:text-rose-400"
            title="Abmelden"
            @click="logout"
          >
            <LogOut class="h-4 w-4" />
          </button>
        </div>
      </header>

      <main class="mx-auto max-w-6xl p-4 md:p-6">
        <DashboardView
          v-if="activeTab === 'dashboard'"
          :snapshot="snapshot"
          @navigate="(t) => (activeTab = t)"
          @snapshot-updated="(s) => (snapshot = s)"
        />
        <SchedulesView
          v-else-if="activeTab === 'schedules'"
          :max-ampere="snapshot.max_ampere"
          :timezone="snapshot.timezone"
        />
        <LogsView v-else-if="activeTab === 'logs'" :timezone="snapshot.timezone" />
        <SettingsView
          v-else-if="activeTab === 'settings'"
          @auth-changed="initSession"
          @settings-saved="initSession"
        />
      </main>
    </div>

    <!-- Mobile Bottom Navigation -->
    <nav
      class="fixed inset-x-0 bottom-0 z-30 grid grid-cols-4 border-t border-slate-200 bg-white/95 backdrop-blur-md md:hidden dark:border-slate-800 dark:bg-slate-900/95"
    >
      <button
        v-for="item in navItems"
        :key="item.id"
        type="button"
        class="flex flex-col items-center gap-0.5 py-2 text-[11px] font-medium"
        :class="
          activeTab === item.id
            ? 'text-emerald-600 dark:text-emerald-400'
            : 'text-slate-500 dark:text-slate-400'
        "
        @click="activeTab = item.id"
      >
        <component :is="item.icon" class="h-5 w-5" />
        {{ item.label }}
      </button>
    </nav>
  </div>
</template>
