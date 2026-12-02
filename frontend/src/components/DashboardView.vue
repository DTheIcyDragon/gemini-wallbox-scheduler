<script setup lang="ts">
import { computed, ref } from 'vue'
import { Activity, BatteryCharging, Car, Settings, Thermometer, WifiOff, Zap } from 'lucide-vue-next'
import { api, ApiError } from '../api'
import type { DwoSetting, LiveSnapshot } from '../types'
import { formatDateTime, formatFrc, formatKwh, formatPowerKw, formatPsm } from '../utils/format'
import EffectiveTargetCard from './EffectiveTargetCard.vue'
import ManualControlCard from './ManualControlCard.vue'

const props = defineProps<{
  snapshot: LiveSnapshot
}>()

const emit = defineEmits<{
  (e: 'navigate', tab: 'settings'): void
  (e: 'snapshot-updated', snap: LiveSnapshot): void
}>()

const busy = ref(false)
const feedback = ref<{ type: 'ok' | 'err'; text: string } | null>(null)

const wb = computed(() => props.snapshot.wallbox)

const dwoProgressPct = computed(() => {
  if (!wb.value || !wb.value.dwo_kwh || wb.value.dwo_kwh <= 0) return null
  return Math.min(100, Math.round((wb.value.session_kwh / wb.value.dwo_kwh) * 100))
})

const maxTemp = computed(() => {
  if (!wb.value || wb.value.temperatures.length === 0) return null
  return Math.max(...wb.value.temperatures)
})

function showFeedback(type: 'ok' | 'err', text: string) {
  feedback.value = { type, text }
  setTimeout(() => {
    if (feedback.value?.text === text) feedback.value = null
  }, 4500)
}

async function handleManualSubmit(payload: {
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
}) {
  busy.value = true
  try {
    const snap = await api.applyManual(payload)
    emit('snapshot-updated', snap)
    showFeedback('ok', 'Manuelle Werte wurden auf die Wallbox übertragen.')
  } catch (err) {
    showFeedback('err', err instanceof ApiError ? err.message : 'Steuerbefehl fehlgeschlagen')
  } finally {
    busy.value = false
  }
}

async function handleApplySchedule() {
  busy.value = true
  try {
    const snap = await api.applyScheduleNow()
    emit('snapshot-updated', snap)
    showFeedback('ok', 'Zeitplan-Sollwerte wurden erneut angewendet.')
  } catch (err) {
    showFeedback('err', err instanceof ApiError ? err.message : 'Anwenden fehlgeschlagen')
  } finally {
    busy.value = false
  }
}

async function handlePause(
  mode: 'resume' | 'next_change' | 'duration' | 'indefinite',
  minutes?: number,
) {
  busy.value = true
  try {
    const snap = await api.setPause(mode, minutes)
    emit('snapshot-updated', snap)
    showFeedback(
      'ok',
      mode === 'resume' ? 'Zeitplan-Automatik fortgesetzt.' : 'Zeitplan-Automatik pausiert.',
    )
  } catch (err) {
    showFeedback('err', err instanceof ApiError ? err.message : 'Pause-Status konnte nicht geändert werden')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="space-y-5">
    <!-- Einrichtungs-Banner wenn noch keine Wallbox-IP konfiguriert -->
    <div
      v-if="!snapshot.wallbox_configured"
      class="flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-blue-200 bg-blue-50 p-5 dark:border-blue-800/70 dark:bg-blue-950/40"
    >
      <div class="space-y-1">
        <h2 class="text-sm font-semibold text-blue-950 dark:text-blue-100">
          Wallbox noch nicht eingerichtet
        </h2>
        <p class="text-xs text-blue-800 dark:text-blue-300">
          Bitte hinterlege die lokale IP-Adresse deiner go-eCharger Gemini in den Einstellungen und
          stelle sicher, dass in der go-e App unter <strong>Internet → Erweitert</strong> die
          <strong>Lokale HTTP API v2</strong> aktiviert ist.
        </p>
      </div>
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-xl bg-blue-600 px-4 py-2 text-xs font-medium text-white transition hover:bg-blue-500"
        @click="emit('navigate', 'settings')"
      >
        <Settings class="h-4 w-4" />
        Zu den Einstellungen
      </button>
    </div>

    <!-- Offline-Hinweis -->
    <div
      v-else-if="!snapshot.wallbox_online"
      class="flex items-start gap-3 rounded-2xl border border-rose-200 bg-rose-50 p-4 dark:border-rose-800/70 dark:bg-rose-950/40"
    >
      <WifiOff class="mt-0.5 h-5 w-5 shrink-0 text-rose-600 dark:text-rose-400" />
      <div class="text-xs">
        <p class="font-semibold text-rose-900 dark:text-rose-200">
          Wallbox derzeit nicht erreichbar
        </p>
        <p class="mt-0.5 text-rose-700 dark:text-rose-300">
          {{ snapshot.last_error || 'Keine Antwort über die lokale HTTP API v2.' }}
        </p>
      </div>
    </div>

    <!-- Toast-Feedback -->
    <div
      v-if="feedback"
      class="rounded-xl border px-4 py-2.5 text-xs font-medium"
      :class="
        feedback.type === 'ok'
          ? 'border-emerald-300 bg-emerald-50 text-emerald-800 dark:border-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200'
          : 'border-rose-300 bg-rose-50 text-rose-800 dark:border-rose-800 dark:bg-rose-950/50 dark:text-rose-200'
      "
    >
      {{ feedback.text }}
    </div>

    <!-- 4 Live-Status-Karten -->
    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <!-- Fahrzeugstatus -->
      <div
        class="rounded-2xl border border-slate-200 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-slate-500 dark:text-slate-400">Fahrzeugstatus</span>
          <Car class="h-4 w-4 text-slate-400" />
        </div>
        <div class="mt-2 flex items-center gap-2">
          <span
            v-if="wb?.car === 2"
            class="h-2.5 w-2.5 animate-pulse rounded-full bg-emerald-500"
          />
          <span class="text-lg font-semibold text-slate-900 dark:text-slate-100">
            {{ wb ? wb.car_label : 'Keine Daten' }}
          </span>
        </div>
        <div class="mt-2 flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400">
          <span
            v-if="wb"
            class="rounded-md px-1.5 py-0.5 font-medium"
            :class="
              wb.alw
                ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                : 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300'
            "
          >
            {{ wb.alw ? 'Laden freigegeben' : 'Laden gesperrt' }}
          </span>
          <span v-if="wb">Freigabe: {{ formatFrc(wb.frc) }}</span>
        </div>
      </div>

      <!-- Aktuelle Leistung -->
      <div
        class="rounded-2xl border border-slate-200 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-slate-500 dark:text-slate-400">Ladeleistung</span>
          <Zap class="h-4 w-4 text-amber-500" />
        </div>
        <div class="mt-2 text-2xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
          {{ wb ? formatPowerKw(wb.power_w) : '–' }}
        </div>
        <p class="mt-2 text-xs text-slate-500 dark:text-slate-400">
          <template v-if="wb">
            {{ wb.amp }} A · {{ formatPsm(wb.psm) }} ({{ wb.active_phases }} Phasen aktiv)
          </template>
          <template v-else>Wallbox offline</template>
        </p>
      </div>

      <!-- Sitzungs-Energie & dwo Fortschritt -->
      <div
        class="rounded-2xl border border-slate-200 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-slate-500 dark:text-slate-400">
            Sitzungs-Energie
          </span>
          <BatteryCharging class="h-4 w-4 text-emerald-500" />
        </div>
        <div class="mt-2 flex items-baseline gap-1.5">
          <span class="text-2xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
            {{ wb ? formatKwh(wb.session_kwh) : '–' }}
          </span>
          <span v-if="wb?.dwo_kwh" class="text-xs text-slate-500 dark:text-slate-400">
            / {{ formatKwh(wb.dwo_kwh) }}
          </span>
        </div>
        <div v-if="dwoProgressPct !== null" class="mt-2">
          <div class="h-1.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
            <div
              class="h-full rounded-full bg-emerald-500 transition-all"
              :style="{ width: `${dwoProgressPct}%` }"
            />
          </div>
          <p class="mt-1 text-[11px] text-slate-500 dark:text-slate-400">
            Limit-Fortschritt: {{ dwoProgressPct }} %
          </p>
        </div>
        <p v-else class="mt-2 text-xs text-slate-500 dark:text-slate-400">
          {{ wb ? 'Kein kWh-Limit (unbegrenzt)' : '–' }}
        </p>
      </div>

      <!-- Hardware & Gesamtenergie -->
      <div
        class="rounded-2xl border border-slate-200 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900"
      >
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-slate-500 dark:text-slate-400">
            Zähler &amp; System
          </span>
          <Thermometer class="h-4 w-4 text-slate-400" />
        </div>
        <div class="mt-2 text-2xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
          {{ wb ? formatKwh(wb.total_kwh, 1) : '–' }}
        </div>
        <div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-slate-500 dark:text-slate-400">
          <span v-if="maxTemp !== null">Temp: {{ maxTemp.toFixed(1) }} °C</span>
          <span v-if="wb?.firmware">FW {{ wb.firmware }}</span>
          <span v-if="snapshot.last_poll_at">
            Stand: {{ formatDateTime(snapshot.last_poll_at, snapshot.timezone) }}
          </span>
        </div>
      </div>
    </div>

    <!-- Phasen-Details (wenn verbunden) -->
    <div
      v-if="wb"
      class="flex flex-wrap items-center gap-x-6 gap-y-2 rounded-2xl border border-slate-200 bg-white px-4 py-3 text-xs text-slate-600 dark:border-slate-800 dark:bg-slate-900 dark:text-slate-300"
    >
      <div class="flex items-center gap-1.5 font-medium text-slate-800 dark:text-slate-200">
        <Activity class="h-4 w-4 text-blue-500" />
        Phasenwerte:
      </div>
      <span v-for="idx in [0, 1, 2]" :key="idx">
        L{{ idx + 1 }}:
        <strong>{{ wb.voltages[idx].toFixed(0) }} V</strong> /
        <strong>{{ wb.currents[idx].toFixed(1) }} A</strong>
      </span>
      <span class="ml-auto text-slate-400">
        Hardware-Limit: {{ wb.ama }} A · App-Limit: {{ snapshot.max_ampere }} A
      </span>
    </div>

    <!-- Aktiver Zeitplan + Manuelle Steuerung -->
    <div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
      <EffectiveTargetCard
        :snapshot="snapshot"
        :busy="busy"
        @apply-schedule="handleApplySchedule"
        @pause="handlePause"
      />
      <ManualControlCard :snapshot="snapshot" :busy="busy" @submit-manual="handleManualSubmit" />
    </div>
  </div>
</template>
