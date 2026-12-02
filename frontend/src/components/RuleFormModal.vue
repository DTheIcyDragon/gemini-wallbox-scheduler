<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { X } from 'lucide-vue-next'
import type {
  DwoSetting,
  FallbackProfile,
  OneOffSchedule,
  OneOffScheduleInput,
  WeeklySchedule,
  WeeklyScheduleInput,
} from '../types'
import {
  RULE_COLORS,
  WEEKDAYS,
  isoToLocalInput,
  localInputToIso,
  minutesToTime,
  timeToMinutes,
} from '../utils/format'

export type ModalTarget =
  | { kind: 'fallback'; data: FallbackProfile }
  | { kind: 'weekly'; data: WeeklySchedule | null }
  | { kind: 'one_off'; data: OneOffSchedule | null }

const props = defineProps<{
  target: ModalTarget | null
  maxAmpere: number
  saving: boolean
  errorMsg: string
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (
    e: 'save-fallback',
    payload: { amp: number | null; psm: number | null; frc: number | null; dwo: DwoSetting },
  ): void
  (e: 'save-weekly', id: number | null, payload: WeeklyScheduleInput): void
  (e: 'save-one-off', id: number | null, payload: OneOffScheduleInput): void
}>()

const dialogEl = ref<HTMLDialogElement | null>(null)
const localError = ref('')

const form = reactive({
  name: '',
  enabled: true,
  priority: 10,
  color: '#3b82f6',
  daysMask: 127,
  startTime: '22:00',
  endTime: '06:00',
  startLocal: '',
  endLocal: '',
  ampOverride: false,
  amp: 16,
  psmChoice: null as number | null,
  frcChoice: null as number | null,
  dwoMode: 'inherit' as 'inherit' | 'unlimited' | 'limit',
  dwoKwh: 15,
})

watch(
  () => props.target,
  (t) => {
    localError.value = ''
    if (!t) {
      dialogEl.value?.close()
      return
    }
    if (t.kind === 'fallback') {
      form.ampOverride = t.data.amp !== null
      form.amp = t.data.amp ?? Math.min(16, props.maxAmpere)
      form.psmChoice = t.data.psm
      form.frcChoice = t.data.frc
      if (t.data.dwo.mode === 'limit') {
        form.dwoMode = 'limit'
        form.dwoKwh = t.data.dwo.kwh
      } else {
        form.dwoMode = t.data.dwo.mode
        form.dwoKwh = 15
      }
    } else if (t.kind === 'weekly') {
      const w = t.data
      form.name = w?.name ?? ''
      form.enabled = w?.enabled ?? true
      form.priority = w?.priority ?? 10
      form.color = w?.color ?? '#3b82f6'
      form.daysMask = w?.days_mask ?? 127
      form.startTime = w ? minutesToTime(w.start_minute) : '22:00'
      form.endTime = w ? minutesToTime(w.end_minute) : '06:00'
      form.ampOverride = w ? w.amp !== null : true
      form.amp = w?.amp ?? Math.min(16, props.maxAmpere)
      form.psmChoice = w?.psm ?? null
      form.frcChoice = w?.frc ?? null
      if (w?.dwo.mode === 'limit') {
        form.dwoMode = 'limit'
        form.dwoKwh = w.dwo.kwh
      } else {
        form.dwoMode = w?.dwo.mode ?? 'inherit'
        form.dwoKwh = 15
      }
    } else if (t.kind === 'one_off') {
      const o = t.data
      const now = new Date()
      const later = new Date(now.getTime() + 4 * 3600 * 1000)
      form.name = o?.name ?? ''
      form.enabled = o?.enabled ?? true
      form.priority = o?.priority ?? 100
      form.color = o?.color ?? '#f59e0b'
      form.startLocal = o ? isoToLocalInput(o.start_at) : isoToLocalInput(now.toISOString())
      form.endLocal = o ? isoToLocalInput(o.end_at) : isoToLocalInput(later.toISOString())
      form.ampOverride = o ? o.amp !== null : false
      form.amp = o?.amp ?? Math.min(16, props.maxAmpere)
      form.psmChoice = o?.psm ?? null
      form.frcChoice = o?.frc ?? null
      if (o?.dwo.mode === 'limit') {
        form.dwoMode = 'limit'
        form.dwoKwh = o.dwo.kwh
      } else {
        form.dwoMode = o?.dwo.mode ?? 'limit'
        form.dwoKwh = 20
      }
    }

    if (dialogEl.value && !dialogEl.value.open) {
      dialogEl.value.showModal()
    }
  },
)

const title = computed(() => {
  if (!props.target) return ''
  if (props.target.kind === 'fallback') return 'Standardprofil bearbeiten'
  if (props.target.kind === 'weekly') {
    return props.target.data ? 'Wochenplan bearbeiten' : 'Neuer Wochenplan'
  }
  return props.target.data ? 'Einmal-Termin bearbeiten' : 'Neuer Einmal-Termin'
})

function toggleDay(bit: number) {
  form.daysMask ^= bit
}

function buildDwo(): DwoSetting {
  if (form.dwoMode === 'limit') {
    return { mode: 'limit', kwh: Number(form.dwoKwh) }
  }
  return { mode: form.dwoMode }
}

function submit() {
  localError.value = ''
  if (!props.target) return

  const dwo = buildDwo()
  if (dwo.mode === 'limit' && (!Number.isFinite(dwo.kwh) || dwo.kwh <= 0 || dwo.kwh > 1000)) {
    localError.value = 'Bitte ein gültiges kWh-Limit zwischen 0,1 und 1000 kWh angeben.'
    return
  }

  const amp = form.ampOverride ? form.amp : null

  if (props.target.kind === 'fallback') {
    emit('save-fallback', {
      amp,
      psm: form.psmChoice,
      frc: form.frcChoice,
      dwo,
    })
    return
  }

  if (!form.name.trim()) {
    localError.value = 'Bitte einen Namen eingeben.'
    return
  }

  if (amp === null && form.psmChoice === null && form.frcChoice === null && dwo.mode === 'inherit') {
    localError.value =
      'Mindestens ein Parameter (Ladestrom, Phasen, Freigabe oder kWh-Limit) muss festgelegt werden.'
    return
  }

  if (props.target.kind === 'weekly') {
    if (form.daysMask <= 0) {
      localError.value = 'Bitte mindestens einen Wochentag auswählen.'
      return
    }
    const startMinute = timeToMinutes(form.startTime)
    const endMinute = form.endTime === '00:00' && startMinute === 0 ? 1440 : timeToMinutes(form.endTime)
    if (startMinute === endMinute) {
      localError.value = 'Startzeit und Endzeit dürfen nicht identisch sein.'
      return
    }
    emit('save-weekly', props.target.data?.id ?? null, {
      name: form.name.trim(),
      enabled: form.enabled,
      priority: Number(form.priority) || 10,
      color: form.color,
      days_mask: form.daysMask,
      start_minute: startMinute,
      end_minute: endMinute,
      amp,
      psm: form.psmChoice,
      frc: form.frcChoice,
      dwo,
    })
    return
  }

  if (props.target.kind === 'one_off') {
    if (!form.startLocal || !form.endLocal) {
      localError.value = 'Bitte Start- und Enddatum angeben.'
      return
    }
    const startIso = localInputToIso(form.startLocal)
    const endIso = localInputToIso(form.endLocal)
    if (new Date(endIso) <= new Date(startIso)) {
      localError.value = 'Der Endzeitpunkt muss nach dem Startzeitpunkt liegen.'
      return
    }
    emit('save-one-off', props.target.data?.id ?? null, {
      name: form.name.trim(),
      enabled: form.enabled,
      priority: Number(form.priority) || 100,
      color: form.color,
      start_at: startIso,
      end_at: endIso,
      amp,
      psm: form.psmChoice,
      frc: form.frcChoice,
      dwo,
    })
  }
}
</script>

<template>
  <dialog
    ref="dialogEl"
    class="m-auto w-[min(94vw,600px)] rounded-2xl border border-slate-200 bg-white p-0 text-slate-900 shadow-2xl dark:border-slate-800 dark:bg-slate-900 dark:text-slate-100"
    @cancel.prevent="emit('close')"
  >
    <div v-if="target" class="flex flex-col">
      <div
        class="flex items-center justify-between border-b border-slate-200 px-5 py-4 dark:border-slate-800"
      >
        <h3 class="text-base font-semibold">{{ title }}</h3>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-400 hover:bg-slate-100 hover:text-slate-700 dark:hover:bg-slate-800 dark:hover:text-slate-200"
          @click="emit('close')"
        >
          <X class="h-5 w-5" />
        </button>
      </div>

      <form class="space-y-4 p-5" @submit.prevent="submit">
        <template v-if="target.kind !== 'fallback'">
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div class="sm:col-span-2">
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Bezeichnung
              </label>
              <input
                v-model="form.name"
                type="text"
                required
                placeholder="z. B. Nachtstrom oder Langstrecke"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Priorität
              </label>
              <input
                v-model.number="form.priority"
                type="number"
                min="1"
                max="999"
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-3">
            <label class="flex items-center gap-2 text-xs font-medium text-slate-700 dark:text-slate-300">
              <input
                v-model="form.enabled"
                type="checkbox"
                class="h-4 w-4 rounded border-slate-300 text-emerald-600"
              />
              Regel aktiv
            </label>

            <div class="flex items-center gap-1.5">
              <span class="mr-1 text-xs text-slate-500">Farbe:</span>
              <button
                v-for="c in RULE_COLORS"
                :key="c"
                type="button"
                class="h-5 w-5 rounded-full border-2 transition"
                :class="form.color === c ? 'scale-110 border-slate-900 dark:border-white' : 'border-transparent'"
                :style="{ backgroundColor: c }"
                @click="form.color = c"
              />
            </div>
          </div>
        </template>

        <!-- Wochenplan Zeitfelder -->
        <template v-if="target.kind === 'weekly'">
          <div>
            <span class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
              Wochentage
            </span>
            <div class="flex flex-wrap gap-1.5">
              <button
                v-for="d in WEEKDAYS"
                :key="d.short"
                type="button"
                class="rounded-lg border px-2.5 py-1.5 text-xs font-medium transition"
                :class="
                  (form.daysMask & d.bit) !== 0
                    ? 'border-emerald-600 bg-emerald-600 text-white'
                    : 'border-slate-300 bg-white text-slate-700 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-300'
                "
                @click="toggleDay(d.bit)"
              >
                {{ d.short }}
              </button>
              <button
                type="button"
                class="ml-auto rounded-lg px-2 py-1 text-xs text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
                @click="form.daysMask = 31"
              >
                Mo–Fr
              </button>
              <button
                type="button"
                class="rounded-lg px-2 py-1 text-xs text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
                @click="form.daysMask = 127"
              >
                Alle
              </button>
            </div>
          </div>

          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Von (Uhrzeit)
              </label>
              <input
                v-model="form.startTime"
                type="time"
                required
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Bis (Uhrzeit)
              </label>
              <input
                v-model="form.endTime"
                type="time"
                required
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
          </div>
          <p class="text-[11px] text-slate-500 dark:text-slate-400">
            Hinweis: Liegt „Bis“ vor „Von“ (z. B. 22:00 bis 06:00), gilt das Fenster automatisch über
            Mitternacht bis zum Folgetag.
          </p>
        </template>

        <!-- Einmal-Termin Zeitfelder -->
        <template v-if="target.kind === 'one_off'">
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Start (Datum &amp; Uhrzeit)
              </label>
              <input
                v-model="form.startLocal"
                type="datetime-local"
                required
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
            <div>
              <label class="mb-1 block text-xs font-medium text-slate-700 dark:text-slate-300">
                Ende (Datum &amp; Uhrzeit)
              </label>
              <input
                v-model="form.endLocal"
                type="datetime-local"
                required
                class="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
            </div>
          </div>
        </template>

        <!-- Parameter-Sektion -->
        <div class="space-y-3 rounded-xl border border-slate-200 p-3.5 dark:border-slate-800">
          <p class="text-xs font-semibold text-slate-700 dark:text-slate-300">
            Parameter festlegen (nicht gewählte Werte werden aus darunterliegenden Ebenen vererbt)
          </p>

          <!-- Ladestrom -->
          <div>
            <div class="flex items-center justify-between">
              <label class="flex items-center gap-2 text-xs font-medium">
                <input
                  v-model="form.ampOverride"
                  type="checkbox"
                  class="h-4 w-4 rounded border-slate-300 text-emerald-600"
                />
                Ladestrom (Ampere)
              </label>
              <span v-if="form.ampOverride" class="text-xs font-semibold text-emerald-600 dark:text-emerald-400">
                {{ form.amp }} A
              </span>
              <span v-else class="text-xs text-slate-400">Nicht überschreiben</span>
            </div>
            <input
              v-if="form.ampOverride"
              v-model.number="form.amp"
              type="range"
              min="6"
              :max="maxAmpere"
              step="1"
              class="mt-2 h-2 w-full cursor-pointer accent-emerald-600"
            />
          </div>

          <!-- Phasenmodus -->
          <div>
            <span class="mb-1 block text-xs font-medium">Phasenmodus</span>
            <div class="grid grid-cols-4 gap-1 rounded-lg bg-slate-100 p-1 dark:bg-slate-950">
              <button
                v-for="opt in [
                  { val: null, label: 'Vererben' },
                  { val: 0, label: 'Auto' },
                  { val: 1, label: '1-phasig' },
                  { val: 2, label: '3-phasig' },
                ]"
                :key="String(opt.val)"
                type="button"
                class="rounded-md px-2 py-1 text-xs font-medium transition"
                :class="
                  form.psmChoice === opt.val
                    ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100'
                    : 'text-slate-500 hover:text-slate-900 dark:text-slate-400'
                "
                @click="form.psmChoice = opt.val"
              >
                {{ opt.label }}
              </button>
            </div>
          </div>

          <!-- Freigabe -->
          <div>
            <span class="mb-1 block text-xs font-medium">Ladefreigabe</span>
            <div class="grid grid-cols-4 gap-1 rounded-lg bg-slate-100 p-1 dark:bg-slate-950">
              <button
                v-for="opt in [
                  { val: null, label: 'Vererben' },
                  { val: 0, label: 'Neutral' },
                  { val: 1, label: 'Sperren' },
                  { val: 2, label: 'Erzwingen' },
                ]"
                :key="String(opt.val)"
                type="button"
                class="rounded-md px-2 py-1 text-xs font-medium transition"
                :class="
                  form.frcChoice === opt.val
                    ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100'
                    : 'text-slate-500 hover:text-slate-900 dark:text-slate-400'
                "
                @click="form.frcChoice = opt.val"
              >
                {{ opt.label }}
              </button>
            </div>
          </div>

          <!-- kWh Limit -->
          <div>
            <span class="mb-1 block text-xs font-medium">kWh-Ladelimit (dwo)</span>
            <div class="grid grid-cols-3 gap-1 rounded-lg bg-slate-100 p-1 dark:bg-slate-950">
              <button
                v-for="opt in [
                  { val: 'inherit', label: 'Vererben' },
                  { val: 'unlimited', label: 'Unbegrenzt' },
                  { val: 'limit', label: 'Limit (kWh)' },
                ] as const"
                :key="opt.val"
                type="button"
                class="rounded-md px-2 py-1 text-xs font-medium transition"
                :class="
                  form.dwoMode === opt.val
                    ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100'
                    : 'text-slate-500 hover:text-slate-900 dark:text-slate-400'
                "
                @click="form.dwoMode = opt.val"
              >
                {{ opt.label }}
              </button>
            </div>
            <div v-if="form.dwoMode === 'limit'" class="mt-2 flex items-center gap-2">
              <input
                v-model.number="form.dwoKwh"
                type="number"
                min="0.5"
                max="1000"
                step="0.5"
                class="w-32 rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-sm outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950"
              />
              <span class="text-xs text-slate-500 dark:text-slate-400">kWh pro Ladevorgang</span>
            </div>
          </div>
        </div>

        <p
          v-if="localError || errorMsg"
          class="rounded-xl bg-rose-50 px-3 py-2 text-xs text-rose-700 dark:bg-rose-950/60 dark:text-rose-300"
        >
          {{ localError || errorMsg }}
        </p>

        <div class="flex justify-end gap-2 pt-1">
          <button
            type="button"
            class="rounded-xl border border-slate-300 px-4 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
            @click="emit('close')"
          >
            Abbrechen
          </button>
          <button
            type="submit"
            :disabled="saving"
            class="rounded-xl bg-emerald-600 px-4 py-2 text-xs font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
          >
            {{ saving ? 'Speichern…' : 'Speichern' }}
          </button>
        </div>
      </form>
    </div>
  </dialog>
</template>
