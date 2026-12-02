<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { Calendar, Edit3, Layers, Plus, Repeat, Trash2 } from 'lucide-vue-next'
import { api, ApiError } from '../api'
import type {
  DwoSetting,
  FallbackProfile,
  OneOffSchedule,
  OneOffScheduleInput,
  WeeklySchedule,
  WeeklyScheduleInput,
} from '../types'
import {
  formatDateTime,
  formatDaysMask,
  formatDwo,
  formatFrc,
  formatPsm,
  minutesToTime,
} from '../utils/format'
import RuleFormModal, { type ModalTarget } from './RuleFormModal.vue'
import WeeklyTimeline from './WeeklyTimeline.vue'

const props = defineProps<{
  maxAmpere: number
  timezone: string
}>()

const fallback = ref<FallbackProfile>({
  amp: null,
  psm: null,
  frc: null,
  dwo: { mode: 'inherit' },
  updated_at: '',
})
const weekly = ref<WeeklySchedule[]>([])
const oneOff = ref<OneOffSchedule[]>([])
const loading = ref(true)
const error = ref('')

const modalTarget = ref<ModalTarget | null>(null)
const modalSaving = ref(false)
const modalError = ref('')

async function loadAll() {
  loading.value = true
  error.value = ''
  try {
    const [fb, w, o] = await Promise.all([
      api.getFallback(),
      api.listWeekly(),
      api.listOneOff(),
    ])
    fallback.value = fb
    weekly.value = w
    oneOff.value = o
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Zeitpläne konnten nicht geladen werden'
  } finally {
    loading.value = false
  }
}

onMounted(loadAll)

function oneOffStatus(rule: OneOffSchedule): { label: string; cls: string } {
  const now = Date.now()
  const start = new Date(rule.start_at).getTime()
  const end = new Date(rule.end_at).getTime()
  if (!rule.enabled) {
    return {
      label: 'Deaktiviert',
      cls: 'bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400',
    }
  }
  if (now >= start && now < end) {
    return {
      label: 'Aktiv',
      cls: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300',
    }
  }
  if (now < start) {
    return {
      label: 'Geplant',
      cls: 'bg-blue-500/15 text-blue-700 dark:text-blue-300',
    }
  }
  return {
    label: 'Vergangen',
    cls: 'bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400',
  }
}

async function handleSaveFallback(payload: {
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
}) {
  modalSaving.value = true
  modalError.value = ''
  try {
    fallback.value = await api.updateFallback(payload)
    modalTarget.value = null
  } catch (err) {
    modalError.value = err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen'
  } finally {
    modalSaving.value = false
  }
}

async function handleSaveWeekly(id: number | null, payload: WeeklyScheduleInput) {
  modalSaving.value = true
  modalError.value = ''
  try {
    if (id === null) {
      await api.createWeekly(payload)
    } else {
      await api.updateWeekly(id, payload)
    }
    weekly.value = await api.listWeekly()
    modalTarget.value = null
  } catch (err) {
    modalError.value = err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen'
  } finally {
    modalSaving.value = false
  }
}

async function handleSaveOneOff(id: number | null, payload: OneOffScheduleInput) {
  modalSaving.value = true
  modalError.value = ''
  try {
    if (id === null) {
      await api.createOneOff(payload)
    } else {
      await api.updateOneOff(id, payload)
    }
    oneOff.value = await api.listOneOff()
    modalTarget.value = null
  } catch (err) {
    modalError.value = err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen'
  } finally {
    modalSaving.value = false
  }
}

async function toggleWeeklyEnabled(rule: WeeklySchedule) {
  try {
    await api.updateWeekly(rule.id, {
      name: rule.name,
      enabled: !rule.enabled,
      priority: rule.priority,
      color: rule.color,
      days_mask: rule.days_mask,
      start_minute: rule.start_minute,
      end_minute: rule.end_minute,
      amp: rule.amp,
      psm: rule.psm,
      frc: rule.frc,
      dwo: rule.dwo,
    })
    weekly.value = await api.listWeekly()
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Umschalten fehlgeschlagen'
  }
}

async function removeWeekly(rule: WeeklySchedule) {
  try {
    await api.deleteWeekly(rule.id)
    weekly.value = weekly.value.filter((w) => w.id !== rule.id)
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Löschen fehlgeschlagen'
  }
}

async function toggleOneOffEnabled(rule: OneOffSchedule) {
  try {
    await api.updateOneOff(rule.id, {
      name: rule.name,
      enabled: !rule.enabled,
      priority: rule.priority,
      color: rule.color,
      start_at: rule.start_at,
      end_at: rule.end_at,
      amp: rule.amp,
      psm: rule.psm,
      frc: rule.frc,
      dwo: rule.dwo,
    })
    oneOff.value = await api.listOneOff()
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Umschalten fehlgeschlagen'
  }
}

async function removeOneOff(rule: OneOffSchedule) {
  try {
    await api.deleteOneOff(rule.id)
    oneOff.value = oneOff.value.filter((o) => o.id !== rule.id)
  } catch (err) {
    error.value = err instanceof ApiError ? err.message : 'Löschen fehlgeschlagen'
  }
}
</script>

<template>
  <div class="space-y-6">
    <p
      v-if="error"
      class="rounded-xl border border-rose-300 bg-rose-50 px-4 py-2.5 text-xs text-rose-800 dark:border-rose-800 dark:bg-rose-950/50 dark:text-rose-200"
    >
      {{ error }}
    </p>

    <!-- Visuelle Timeline -->
    <WeeklyTimeline
      :schedules="weekly"
      :timezone="timezone"
      @edit-weekly="(r) => (modalTarget = { kind: 'weekly', data: r })"
    />

    <!-- Standard-/Fallback-Profil -->
    <section
      class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <Layers class="h-5 w-5 text-slate-600 dark:text-slate-300" />
          <div>
            <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
              Standardprofil (Basis / Fallback)
            </h2>
            <p class="text-xs text-slate-500 dark:text-slate-400">
              Gilt immer dann, wenn kein aktiver Wochenplan oder Einmal-Termin den Parameter überschreibt.
            </p>
          </div>
        </div>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-xl border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
          @click="modalTarget = { kind: 'fallback', data: fallback }"
        >
          <Edit3 class="h-3.5 w-3.5" />
          Bearbeiten
        </button>
      </div>

      <div class="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div class="rounded-xl bg-slate-50 p-3 dark:bg-slate-950/60">
          <span class="text-[11px] text-slate-500">Ladestrom</span>
          <div class="mt-0.5 text-sm font-semibold">
            {{ fallback.amp != null ? `${fallback.amp} A` : 'Unverändert' }}
          </div>
        </div>
        <div class="rounded-xl bg-slate-50 p-3 dark:bg-slate-950/60">
          <span class="text-[11px] text-slate-500">Phasenmodus</span>
          <div class="mt-0.5 text-sm font-semibold">{{ formatPsm(fallback.psm) }}</div>
        </div>
        <div class="rounded-xl bg-slate-50 p-3 dark:bg-slate-950/60">
          <span class="text-[11px] text-slate-500">Freigabe</span>
          <div class="mt-0.5 text-sm font-semibold">{{ formatFrc(fallback.frc) }}</div>
        </div>
        <div class="rounded-xl bg-slate-50 p-3 dark:bg-slate-950/60">
          <span class="text-[11px] text-slate-500">kWh-Limit (dwo)</span>
          <div class="mt-0.5 text-sm font-semibold">{{ formatDwo(fallback.dwo) }}</div>
        </div>
      </div>
    </section>

    <!-- Wochenpläne -->
    <section
      class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <Repeat class="h-5 w-5 text-blue-600 dark:text-blue-400" />
          <div>
            <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
              Wöchentliche Zeitfenster
            </h2>
            <p class="text-xs text-slate-500 dark:text-slate-400">
              Bei Überlappung gewinnt die höhere Priorität je definiertem Parameter.
            </p>
          </div>
        </div>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600 px-3.5 py-2 text-xs font-medium text-white hover:bg-emerald-500"
          @click="modalTarget = { kind: 'weekly', data: null }"
        >
          <Plus class="h-4 w-4" />
          Wochenplan hinzufügen
        </button>
      </div>

      <div v-if="loading" class="mt-4 text-xs text-slate-500">Wird geladen…</div>
      <div
        v-else-if="weekly.length === 0"
        class="mt-4 rounded-xl border border-dashed border-slate-300 p-6 text-center text-xs text-slate-500 dark:border-slate-700"
      >
        Noch keine Wochenpläne angelegt.
      </div>
      <div v-else class="mt-4 space-y-2.5">
        <div
          v-for="rule in weekly"
          :key="rule.id"
          class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200/80 p-3.5 transition dark:border-slate-800"
          :class="{ 'opacity-55': !rule.enabled }"
        >
          <div class="min-w-0 space-y-1">
            <div class="flex flex-wrap items-center gap-2">
              <span
                class="h-2.5 w-2.5 shrink-0 rounded-full"
                :style="{ backgroundColor: rule.color }"
              />
              <span class="font-semibold text-slate-900 dark:text-slate-100">{{ rule.name }}</span>
              <span
                class="rounded-md bg-slate-100 px-1.5 py-0.5 text-[11px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300"
              >
                Prio {{ rule.priority }}
              </span>
              <span class="text-xs text-slate-500 dark:text-slate-400">
                {{ formatDaysMask(rule.days_mask) }} · {{ minutesToTime(rule.start_minute) }}–{{
                  minutesToTime(rule.end_minute)
                }}
              </span>
            </div>

            <div class="flex flex-wrap gap-1.5 text-[11px]">
              <span
                v-if="rule.amp != null"
                class="rounded-md bg-emerald-500/10 px-2 py-0.5 font-medium text-emerald-700 dark:text-emerald-300"
              >
                {{ rule.amp }} A
              </span>
              <span
                v-if="rule.psm != null"
                class="rounded-md bg-blue-500/10 px-2 py-0.5 font-medium text-blue-700 dark:text-blue-300"
              >
                {{ formatPsm(rule.psm) }}
              </span>
              <span
                v-if="rule.frc != null"
                class="rounded-md bg-violet-500/10 px-2 py-0.5 font-medium text-violet-700 dark:text-violet-300"
              >
                {{ formatFrc(rule.frc) }}
              </span>
              <span
                v-if="rule.dwo.mode !== 'inherit'"
                class="rounded-md bg-amber-500/10 px-2 py-0.5 font-medium text-amber-700 dark:text-amber-300"
              >
                Limit: {{ formatDwo(rule.dwo) }}
              </span>
            </div>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="rounded-lg border border-slate-300 px-2.5 py-1 text-xs font-medium transition hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
              @click="toggleWeeklyEnabled(rule)"
            >
              {{ rule.enabled ? 'Aktiv' : 'Inaktiv' }}
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100"
              title="Bearbeiten"
              @click="modalTarget = { kind: 'weekly', data: rule }"
            >
              <Edit3 class="h-4 w-4" />
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-rose-50 hover:text-rose-600 dark:hover:bg-rose-950/50 dark:hover:text-rose-400"
              title="Löschen"
              @click="removeWeekly(rule)"
            >
              <Trash2 class="h-4 w-4" />
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- Einmal-Termine -->
    <section
      class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
    >
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <Calendar class="h-5 w-5 text-amber-600 dark:text-amber-400" />
          <div>
            <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
              Einmal-Termine (Sonderregeln)
            </h2>
            <p class="text-xs text-slate-500 dark:text-slate-400">
              Überschreiben Standardprofil und Wochenpläne im gewählten Zeitraum.
            </p>
          </div>
        </div>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-xl bg-amber-600 px-3.5 py-2 text-xs font-medium text-white hover:bg-amber-500"
          @click="modalTarget = { kind: 'one_off', data: null }"
        >
          <Plus class="h-4 w-4" />
          Einmal-Termin hinzufügen
        </button>
      </div>

      <div
        v-if="!loading && oneOff.length === 0"
        class="mt-4 rounded-xl border border-dashed border-slate-300 p-6 text-center text-xs text-slate-500 dark:border-slate-700"
      >
        Noch keine Einmal-Termine angelegt.
      </div>
      <div v-else-if="oneOff.length > 0" class="mt-4 space-y-2.5">
        <div
          v-for="rule in oneOff"
          :key="rule.id"
          class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200/80 p-3.5 dark:border-slate-800"
          :class="{ 'opacity-60': !rule.enabled }"
        >
          <div class="min-w-0 space-y-1">
            <div class="flex flex-wrap items-center gap-2">
              <span
                class="h-2.5 w-2.5 shrink-0 rounded-full"
                :style="{ backgroundColor: rule.color }"
              />
              <span class="font-semibold text-slate-900 dark:text-slate-100">{{ rule.name }}</span>
              <span
                class="rounded-full px-2 py-0.5 text-[11px] font-medium"
                :class="oneOffStatus(rule).cls"
              >
                {{ oneOffStatus(rule).label }}
              </span>
              <span class="text-xs text-slate-500 dark:text-slate-400">
                {{ formatDateTime(rule.start_at, timezone) }} →
                {{ formatDateTime(rule.end_at, timezone) }}
              </span>
            </div>

            <div class="flex flex-wrap gap-1.5 text-[11px]">
              <span
                v-if="rule.amp != null"
                class="rounded-md bg-emerald-500/10 px-2 py-0.5 font-medium text-emerald-700 dark:text-emerald-300"
              >
                {{ rule.amp }} A
              </span>
              <span
                v-if="rule.psm != null"
                class="rounded-md bg-blue-500/10 px-2 py-0.5 font-medium text-blue-700 dark:text-blue-300"
              >
                {{ formatPsm(rule.psm) }}
              </span>
              <span
                v-if="rule.frc != null"
                class="rounded-md bg-violet-500/10 px-2 py-0.5 font-medium text-violet-700 dark:text-violet-300"
              >
                {{ formatFrc(rule.frc) }}
              </span>
              <span
                v-if="rule.dwo.mode !== 'inherit'"
                class="rounded-md bg-amber-500/10 px-2 py-0.5 font-medium text-amber-700 dark:text-amber-300"
              >
                Limit: {{ formatDwo(rule.dwo) }}
              </span>
            </div>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="rounded-lg border border-slate-300 px-2.5 py-1 text-xs font-medium hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800"
              @click="toggleOneOffEnabled(rule)"
            >
              {{ rule.enabled ? 'Aktiv' : 'Inaktiv' }}
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100"
              @click="modalTarget = { kind: 'one_off', data: rule }"
            >
              <Edit3 class="h-4 w-4" />
            </button>
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 hover:bg-rose-50 hover:text-rose-600 dark:hover:bg-rose-950/50 dark:hover:text-rose-400"
              @click="removeOneOff(rule)"
            >
              <Trash2 class="h-4 w-4" />
            </button>
          </div>
        </div>
      </div>
    </section>

    <RuleFormModal
      :target="modalTarget"
      :max-ampere="maxAmpere"
      :saving="modalSaving"
      :error-msg="modalError"
      @close="modalTarget = null"
      @save-fallback="handleSaveFallback"
      @save-weekly="handleSaveWeekly"
      @save-one-off="handleSaveOneOff"
    />
  </div>
</template>
