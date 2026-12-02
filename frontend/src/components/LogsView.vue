<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { ChevronDown, ChevronRight, RefreshCw, ScrollText, Trash2 } from 'lucide-vue-next'
import { api, ApiError } from '../api'
import type { AuditLogDto } from '../types'
import { formatDateTime } from '../utils/format'

const props = defineProps<{
  timezone: string
}>()

const items = ref<AuditLogDto[]>([])
const total = ref(0)
const category = ref('')
const level = ref('')
const offset = ref(0)
const limit = 30
const loading = ref(false)
const error = ref('')
const expanded = ref<Record<number, boolean>>({})
const confirmClear = ref(false)

const categories = [
  { val: '', label: 'Alle Kategorien' },
  { val: 'schedule', label: 'Zeitplan' },
  { val: 'manual', label: 'Manuell' },
  { val: 'deviation', label: 'Abweichung' },
  { val: 'error', label: 'Fehler' },
  { val: 'system', label: 'System' },
  { val: 'notification', label: 'Benachrichtigung' },
]

const levels = [
  { val: '', label: 'Alle Stufen' },
  { val: 'info', label: 'Info' },
  { val: 'warn', label: 'Warnung' },
  { val: 'error', label: 'Fehler' },
]

function categoryLabel(cat: string): string {
  return categories.find((c) => c.val === cat)?.label ?? cat
}

function levelBadge(lvl: string): string {
  if (lvl === 'error') {
    return 'bg-rose-500/15 text-rose-700 dark:text-rose-300'
  }
  if (lvl === 'warn') {
    return 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
  }
  return 'bg-slate-200/80 text-slate-700 dark:bg-slate-800 dark:text-slate-300'
}

async function fetchLogs(reset = false) {
  if (reset) offset.value = 0
  loading.value = true
  error.value = ''
  try {
    const res = await api.listLogs({
      category: category.value || undefined,
      level: level.value || undefined,
      limit,
      offset: offset.value,
    })
    items.value = res.items
    total.value = res.total
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Protokoll konnte nicht geladen werden'
  } finally {
    loading.value = false
  }
}

onMounted(() => fetchLogs(true))

watch([category, level], () => {
  fetchLogs(true)
})

async function clearAll() {
  if (!confirmClear.value) {
    confirmClear.value = true
    setTimeout(() => {
      confirmClear.value = false
    }, 4000)
    return
  }
  confirmClear.value = false
  try {
    await api.clearLogs()
    await fetchLogs(true)
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Löschen fehlgeschlagen'
  }
}
</script>

<template>
  <section
    class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
  >
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2.5">
        <ScrollText class="h-5 w-5 text-slate-600 dark:text-slate-300" />
        <div>
          <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
            Schalt-Protokoll &amp; Verlauf
          </h2>
          <p class="text-xs text-slate-500 dark:text-slate-400">
            {{ total }} Einträge insgesamt
          </p>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <select
          v-model="category"
          class="rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-xs outline-none dark:border-slate-700 dark:bg-slate-950"
        >
          <option v-for="c in categories" :key="c.val" :value="c.val">{{ c.label }}</option>
        </select>

        <select
          v-model="level"
          class="rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-xs outline-none dark:border-slate-700 dark:bg-slate-950"
        >
          <option v-for="l in levels" :key="l.val" :value="l.val">{{ l.label }}</option>
        </select>

        <button
          type="button"
          :disabled="loading"
          class="inline-flex items-center gap-1.5 rounded-xl border border-slate-300 px-3 py-1.5 text-xs font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
          @click="fetchLogs(false)"
        >
          <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': loading }" />
          Aktualisieren
        </button>

        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-medium transition"
          :class="
            confirmClear
              ? 'border-rose-600 bg-rose-600 text-white'
              : 'border-slate-300 text-rose-600 hover:bg-rose-50 dark:border-slate-700 dark:text-rose-400 dark:hover:bg-rose-950/40'
          "
          @click="clearAll"
        >
          <Trash2 class="h-3.5 w-3.5" />
          {{ confirmClear ? 'Wirklich leeren?' : 'Leeren' }}
        </button>
      </div>
    </div>

    <p
      v-if="error"
      class="mt-4 rounded-xl bg-rose-50 px-3 py-2 text-xs text-rose-700 dark:bg-rose-950/60 dark:text-rose-300"
    >
      {{ error }}
    </p>

    <div
      v-if="!loading && items.length === 0"
      class="mt-5 rounded-xl border border-dashed border-slate-300 p-8 text-center text-xs text-slate-500 dark:border-slate-700"
    >
      Keine Protokolleinträge für diesen Filter vorhanden.
    </div>

    <div v-else class="mt-4 divide-y divide-slate-200 dark:divide-slate-800">
      <div v-for="entry in items" :key="entry.id" class="py-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex flex-wrap items-center gap-2">
            <span
              class="rounded-md px-2 py-0.5 text-[11px] font-medium"
              :class="levelBadge(entry.level)"
            >
              {{ categoryLabel(entry.category) }}
            </span>
            <span class="text-sm font-medium text-slate-900 dark:text-slate-100">
              {{ entry.title }}
            </span>
          </div>

          <div class="flex items-center gap-2">
            <span class="text-xs text-slate-500 dark:text-slate-400">
              {{ formatDateTime(entry.timestamp, props.timezone) }}
            </span>
            <button
              v-if="entry.details"
              type="button"
              class="rounded-md p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-700 dark:hover:bg-slate-800"
              @click="expanded[entry.id] = !expanded[entry.id]"
            >
              <ChevronDown v-if="expanded[entry.id]" class="h-4 w-4" />
              <ChevronRight v-else class="h-4 w-4" />
            </button>
          </div>
        </div>

        <pre
          v-if="entry.details && expanded[entry.id]"
          class="mt-2 overflow-x-auto rounded-xl bg-slate-100 p-3 text-[11px] text-slate-700 dark:bg-slate-950 dark:text-slate-300"
        >{{ JSON.stringify(entry.details, null, 2) }}</pre>
      </div>
    </div>

    <!-- Pagination -->
    <div
      v-if="total > limit"
      class="mt-4 flex items-center justify-between border-t border-slate-200 pt-4 text-xs dark:border-slate-800"
    >
      <span class="text-slate-500">
        Zeige {{ offset + 1 }}–{{ Math.min(offset + limit, total) }} von {{ total }}
      </span>
      <div class="flex gap-2">
        <button
          type="button"
          :disabled="offset === 0 || loading"
          class="rounded-lg border border-slate-300 px-3 py-1.5 font-medium disabled:opacity-40 dark:border-slate-700"
          @click="offset = Math.max(0, offset - limit); fetchLogs(false)"
        >
          Zurück
        </button>
        <button
          type="button"
          :disabled="offset + limit >= total || loading"
          class="rounded-lg border border-slate-300 px-3 py-1.5 font-medium disabled:opacity-40 dark:border-slate-700"
          @click="offset += limit; fetchLogs(false)"
        >
          Weiter
        </button>
      </div>
    </div>
  </section>
</template>
