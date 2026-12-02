<script setup lang="ts">
import { computed, ref } from 'vue'
import { AlertTriangle, CalendarClock, PauseCircle, PlayCircle, RefreshCw } from 'lucide-vue-next'
import type { LiveSnapshot } from '../types'
import { formatDateTime, formatDwo, formatFrc, formatPsm, formatTimeOnly } from '../utils/format'

const props = defineProps<{
  snapshot: LiveSnapshot
  busy: boolean
}>()

const emit = defineEmits<{
  (e: 'apply-schedule'): void
  (e: 'pause', mode: 'resume' | 'next_change' | 'duration' | 'indefinite', minutes?: number): void
}>()

const customPauseMenu = ref(false)

const target = computed(() => props.snapshot.effective_target)

const pauseBadge = computed(() => {
  const p = props.snapshot.pause_state
  if (!p.is_paused) return null
  if (p.mode === 'next_change') return 'Pausiert bis zum nächsten Zeitplanwechsel'
  if (p.mode === 'indefinite') return 'Unbefristet pausiert'
  if (p.mode === 'duration' && p.paused_until) {
    return `Pausiert bis ${formatDateTime(p.paused_until, props.snapshot.timezone)}`
  }
  return 'Pausiert'
})

function sourceBadgeClass(kind: string | undefined) {
  if (kind === 'one_off') {
    return 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
  }
  if (kind === 'weekly') {
    return 'bg-blue-500/15 text-blue-700 dark:text-blue-300'
  }
  return 'bg-slate-200/80 text-slate-700 dark:bg-slate-800 dark:text-slate-300'
}
</script>

<template>
  <section
    class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
  >
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <div class="flex items-center gap-2">
          <CalendarClock class="h-5 w-5 text-blue-600 dark:text-blue-400" />
          <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
            Aktiver Zeitplan &amp; Sollwerte
          </h2>
        </div>
        <p class="mt-1 text-xs text-slate-500 dark:text-slate-400">
          Nächster Schaltzeitpunkt:
          <span class="font-medium text-slate-700 dark:text-slate-200">
            {{
              snapshot.next_transition_at
                ? formatTimeOnly(snapshot.next_transition_at, snapshot.timezone)
                : 'Keiner geplant'
            }}
          </span>
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <button
          v-if="snapshot.pause_state.is_paused"
          type="button"
          :disabled="busy"
          class="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-emerald-500 disabled:opacity-50"
          @click="emit('pause', 'resume')"
        >
          <PlayCircle class="h-3.5 w-3.5" />
          Automatik fortsetzen
        </button>

        <div v-else class="relative">
          <button
            type="button"
            :disabled="busy"
            class="inline-flex items-center gap-1.5 rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            @click="customPauseMenu = !customPauseMenu"
          >
            <PauseCircle class="h-3.5 w-3.5" />
            Pausieren
          </button>

          <div
            v-if="customPauseMenu"
            class="absolute right-0 z-20 mt-1.5 w-56 rounded-xl border border-slate-200 bg-white p-1.5 shadow-lg dark:border-slate-700 dark:bg-slate-800"
          >
            <button
              type="button"
              class="w-full rounded-lg px-3 py-2 text-left text-xs text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-700"
              @click="customPauseMenu = false; emit('pause', 'next_change')"
            >
              Bis zum nächsten Wechsel
            </button>
            <button
              type="button"
              class="w-full rounded-lg px-3 py-2 text-left text-xs text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-700"
              @click="customPauseMenu = false; emit('pause', 'duration', 120)"
            >
              Für 2 Stunden
            </button>
            <button
              type="button"
              class="w-full rounded-lg px-3 py-2 text-left text-xs text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-700"
              @click="customPauseMenu = false; emit('pause', 'duration', 480)"
            >
              Für 8 Stunden
            </button>
            <button
              type="button"
              class="w-full rounded-lg px-3 py-2 text-left text-xs text-rose-600 hover:bg-rose-50 dark:text-rose-400 dark:hover:bg-rose-950/50"
              @click="customPauseMenu = false; emit('pause', 'indefinite')"
            >
              Unbefristet pausieren
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Pause-Hinweis -->
    <div
      v-if="pauseBadge"
      class="mt-4 flex items-center gap-2 rounded-xl border border-amber-300/70 bg-amber-50 px-3.5 py-2.5 text-xs font-medium text-amber-800 dark:border-amber-700/60 dark:bg-amber-950/40 dark:text-amber-200"
    >
      <PauseCircle class="h-4 w-4 shrink-0" />
      <span>{{ pauseBadge }} – automatische Zeitplan-Schaltungen sind ausgesetzt.</span>
    </div>

    <!-- Aktive Regeln -->
    <div class="mt-4 flex flex-wrap items-center gap-1.5">
      <span class="text-xs text-slate-500 dark:text-slate-400">Aktive Regeln:</span>
      <span
        v-if="target.active_rules.length === 0"
        class="inline-flex items-center rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-700 dark:bg-slate-800 dark:text-slate-300"
      >
        Nur Standardprofil
      </span>
      <span
        v-for="rule in target.active_rules"
        :key="`${rule.kind}-${rule.id}`"
        class="inline-flex items-center gap-1.5 rounded-full border border-slate-200 bg-slate-50 px-2.5 py-0.5 text-xs font-medium text-slate-800 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
      >
        <span class="h-2 w-2 rounded-full" :style="{ backgroundColor: rule.color }" />
        {{ rule.name }}
      </span>
    </div>

    <!-- 4 Parameter-Karten -->
    <div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
      <div class="rounded-xl border border-slate-200/80 bg-slate-50/70 p-3 dark:border-slate-800 dark:bg-slate-950/50">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-slate-500 dark:text-slate-400">Ladestrom</span>
          <span
            v-if="target.amp_source"
            class="truncate rounded-md px-1.5 py-0.5 text-[11px] font-medium"
            :class="sourceBadgeClass(target.amp_source.kind)"
          >
            {{ target.amp_source.name }}
          </span>
        </div>
        <div class="mt-1 text-lg font-semibold text-slate-900 dark:text-slate-100">
          {{ target.amp != null ? `${target.amp} A` : 'Unverändert' }}
        </div>
      </div>

      <div class="rounded-xl border border-slate-200/80 bg-slate-50/70 p-3 dark:border-slate-800 dark:bg-slate-950/50">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-slate-500 dark:text-slate-400">Phasenmodus</span>
          <span
            v-if="target.psm_source"
            class="truncate rounded-md px-1.5 py-0.5 text-[11px] font-medium"
            :class="sourceBadgeClass(target.psm_source.kind)"
          >
            {{ target.psm_source.name }}
          </span>
        </div>
        <div class="mt-1 text-lg font-semibold text-slate-900 dark:text-slate-100">
          {{ formatPsm(target.psm) }}
        </div>
      </div>

      <div class="rounded-xl border border-slate-200/80 bg-slate-50/70 p-3 dark:border-slate-800 dark:bg-slate-950/50">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-slate-500 dark:text-slate-400">Ladefreigabe</span>
          <span
            v-if="target.frc_source"
            class="truncate rounded-md px-1.5 py-0.5 text-[11px] font-medium"
            :class="sourceBadgeClass(target.frc_source.kind)"
          >
            {{ target.frc_source.name }}
          </span>
        </div>
        <div class="mt-1 text-lg font-semibold text-slate-900 dark:text-slate-100">
          {{ formatFrc(target.frc) }}
        </div>
      </div>

      <div class="rounded-xl border border-slate-200/80 bg-slate-50/70 p-3 dark:border-slate-800 dark:bg-slate-950/50">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs text-slate-500 dark:text-slate-400">kWh-Limit (dwo)</span>
          <span
            v-if="target.dwo_source"
            class="truncate rounded-md px-1.5 py-0.5 text-[11px] font-medium"
            :class="sourceBadgeClass(target.dwo_source.kind)"
          >
            {{ target.dwo_source.name }}
          </span>
        </div>
        <div class="mt-1 text-lg font-semibold text-slate-900 dark:text-slate-100">
          {{ formatDwo(target.dwo) }}
        </div>
      </div>
    </div>

    <!-- Abweichungserkennung (Smart Sync) -->
    <div
      v-if="snapshot.deviations.length > 0"
      class="mt-4 rounded-xl border border-amber-300 bg-amber-50 p-3.5 dark:border-amber-700/70 dark:bg-amber-950/40"
    >
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="flex items-start gap-2.5">
          <AlertTriangle class="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
          <div class="text-xs">
            <p class="font-semibold text-amber-900 dark:text-amber-200">
              Abweichung vom Zeitplan (manuell geändert)
            </p>
            <ul class="mt-1 space-y-0.5 text-amber-800 dark:text-amber-300">
              <li v-for="dev in snapshot.deviations" :key="dev.field">
                {{ dev.label }}: Soll <strong>{{ dev.expected }}</strong> · Ist
                <strong>{{ dev.actual }}</strong>
              </li>
            </ul>
          </div>
        </div>
        <button
          type="button"
          :disabled="busy || !snapshot.wallbox_online"
          class="inline-flex items-center gap-1.5 rounded-xl bg-amber-600 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-amber-500 disabled:opacity-50"
          @click="emit('apply-schedule')"
        >
          <RefreshCw class="h-3.5 w-3.5" />
          Zeitplan jetzt anwenden
        </button>
      </div>
    </div>
  </section>
</template>
