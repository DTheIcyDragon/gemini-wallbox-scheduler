<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Sliders, Send } from 'lucide-vue-next'
import type { DwoSetting, LiveSnapshot } from '../types'

const props = defineProps<{
  snapshot: LiveSnapshot
  busy: boolean
}>()

const emit = defineEmits<{
  (
    e: 'submit-manual',
    payload: { amp: number | null; psm: number | null; frc: number | null; dwo: DwoSetting },
  ): void
}>()

const maxAmp = computed(() => {
  const wbMax = props.snapshot.wallbox?.ama ?? 32
  return Math.max(6, Math.min(props.snapshot.max_ampere || 16, wbMax))
})

const ampEnabled = ref(true)
const ampValue = ref(16)
const psmChoice = ref<number | null>(null)
const frcChoice = ref<number | null>(null)
const dwoMode = ref<'inherit' | 'unlimited' | 'limit'>('inherit')
const dwoKwh = ref(15)
const initializedFromWallbox = ref(false)

watch(
  () => props.snapshot.wallbox,
  (wb) => {
    if (wb && !initializedFromWallbox.value) {
      ampValue.value = Math.max(6, Math.min(maxAmp.value, wb.amp))
      psmChoice.value = wb.psm
      frcChoice.value = wb.frc
      if (wb.dwo_kwh != null) {
        dwoMode.value = 'limit'
        dwoKwh.value = wb.dwo_kwh
      } else {
        dwoMode.value = 'unlimited'
      }
      initializedFromWallbox.value = true
    }
  },
  { immediate: true },
)

function loadCurrentFromWallbox() {
  const wb = props.snapshot.wallbox
  if (!wb) return
  ampEnabled.value = true
  ampValue.value = Math.max(6, Math.min(maxAmp.value, wb.amp))
  psmChoice.value = wb.psm
  frcChoice.value = wb.frc
  if (wb.dwo_kwh != null) {
    dwoMode.value = 'limit'
    dwoKwh.value = wb.dwo_kwh
  } else {
    dwoMode.value = 'unlimited'
  }
}

const hasAnyField = computed(() => {
  return (
    ampEnabled.value ||
    psmChoice.value !== null ||
    frcChoice.value !== null ||
    dwoMode.value !== 'inherit'
  )
})

function submit() {
  if (!hasAnyField.value) return
  const dwo: DwoSetting =
    dwoMode.value === 'limit'
      ? { mode: 'limit', kwh: Math.max(0.5, Number(dwoKwh.value) || 1) }
      : { mode: dwoMode.value }

  emit('submit-manual', {
    amp: ampEnabled.value ? ampValue.value : null,
    psm: psmChoice.value,
    frc: frcChoice.value,
    dwo,
  })
}
</script>

<template>
  <section
    class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
  >
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-2">
        <Sliders class="h-5 w-5 text-emerald-600 dark:text-emerald-400" />
        <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
          Manuelle Sofort-Steuerung
        </h2>
      </div>

      <button
        v-if="snapshot.wallbox"
        type="button"
        class="text-xs font-medium text-emerald-600 hover:underline dark:text-emerald-400"
        @click="loadCurrentFromWallbox"
      >
        Ist-Werte laden
      </button>
    </div>
    <p class="mt-1 text-xs text-slate-500 dark:text-slate-400">
      Manuelle Änderungen bleiben dank Smart Sync bis zum nächsten Zeitplanwechsel aktiv.
    </p>

    <form class="mt-4 space-y-4" @submit.prevent="submit">
      <!-- Ladestrom -->
      <div class="rounded-xl border border-slate-200/80 p-3 dark:border-slate-800">
        <div class="flex items-center justify-between gap-2">
          <label class="flex items-center gap-2 text-xs font-medium text-slate-700 dark:text-slate-300">
            <input
              v-model="ampEnabled"
              type="checkbox"
              class="h-4 w-4 rounded border-slate-300 text-emerald-600 focus:ring-emerald-500"
            />
            Ladestrom (Ampere)
          </label>
          <span
            v-if="ampEnabled"
            class="text-sm font-semibold text-emerald-600 dark:text-emerald-400"
          >
            {{ ampValue }} A
          </span>
          <span v-else class="text-xs text-slate-400">Nicht ändern</span>
        </div>
        <div v-if="ampEnabled" class="mt-2.5 flex items-center gap-3">
          <button
            type="button"
            class="h-8 w-8 rounded-lg border border-slate-300 text-sm font-semibold hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
            @click="ampValue = Math.max(6, ampValue - 1)"
          >
            -
          </button>
          <input
            v-model.number="ampValue"
            type="range"
            min="6"
            :max="maxAmp"
            step="1"
            class="h-2 flex-1 cursor-pointer accent-emerald-600"
          />
          <button
            type="button"
            class="h-8 w-8 rounded-lg border border-slate-300 text-sm font-semibold hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
            @click="ampValue = Math.min(maxAmp, ampValue + 1)"
          >
            +
          </button>
        </div>
      </div>

      <!-- Phasenmodus -->
      <div>
        <span class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
          Phasenmodus
        </span>
        <div class="grid grid-cols-4 gap-1.5 rounded-xl bg-slate-100 p-1 dark:bg-slate-950">
          <button
            v-for="opt in [
              { val: null, label: 'Unverändert' },
              { val: 0, label: 'Auto' },
              { val: 1, label: '1-phasig' },
              { val: 2, label: '3-phasig' },
            ]"
            :key="String(opt.val)"
            type="button"
            class="rounded-lg px-2 py-1.5 text-xs font-medium transition"
            :class="
              psmChoice === opt.val
                ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100'
                : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-200'
            "
            @click="psmChoice = opt.val"
          >
            {{ opt.label }}
          </button>
        </div>
      </div>

      <!-- Ladefreigabe -->
      <div>
        <span class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
          Ladefreigabe (frc)
        </span>
        <div class="grid grid-cols-4 gap-1.5 rounded-xl bg-slate-100 p-1 dark:bg-slate-950">
          <button
            v-for="opt in [
              { val: null, label: 'Unverändert' },
              { val: 0, label: 'Neutral' },
              { val: 1, label: 'Sperren' },
              { val: 2, label: 'Erzwingen' },
            ]"
            :key="String(opt.val)"
            type="button"
            class="rounded-lg px-2 py-1.5 text-xs font-medium transition"
            :class="
              frcChoice === opt.val
                ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100'
                : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-200'
            "
            @click="frcChoice = opt.val"
          >
            {{ opt.label }}
          </button>
        </div>
      </div>

      <!-- kWh Limit -->
      <div>
        <span class="mb-1.5 block text-xs font-medium text-slate-700 dark:text-slate-300">
          kWh-Ladelimit (dwo)
        </span>
        <div class="grid grid-cols-3 gap-1.5 rounded-xl bg-slate-100 p-1 dark:bg-slate-950">
          <button
            v-for="opt in [
              { val: 'inherit', label: 'Unverändert' },
              { val: 'unlimited', label: 'Unbegrenzt' },
              { val: 'limit', label: 'Limit (kWh)' },
            ] as const"
            :key="opt.val"
            type="button"
            class="rounded-lg px-2 py-1.5 text-xs font-medium transition"
            :class="
              dwoMode === opt.val
                ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100'
                : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-200'
            "
            @click="dwoMode = opt.val"
          >
            {{ opt.label }}
          </button>
        </div>
        <div v-if="dwoMode === 'limit'" class="mt-2 flex items-center gap-2">
          <input
            v-model.number="dwoKwh"
            type="number"
            min="0.5"
            max="500"
            step="0.5"
            class="w-32 rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-sm text-slate-900 outline-none focus:border-emerald-500 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100"
          />
          <span class="text-xs text-slate-500 dark:text-slate-400">kWh für den Ladevorgang</span>
        </div>
      </div>

      <button
        type="submit"
        :disabled="busy || !snapshot.wallbox_online || !hasAnyField"
        class="inline-flex w-full items-center justify-center gap-2 rounded-xl bg-emerald-600 px-4 py-2.5 text-sm font-medium text-white transition hover:bg-emerald-500 disabled:opacity-50"
      >
        <Send class="h-4 w-4" />
        Auf Wallbox anwenden
      </button>
    </form>
  </section>
</template>
