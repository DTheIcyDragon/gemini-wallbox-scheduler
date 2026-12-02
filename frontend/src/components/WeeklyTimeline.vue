<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { WeeklySchedule } from '../types'
import { WEEKDAYS, formatDwo, formatPsm, minutesToTime } from '../utils/format'

const props = defineProps<{
  schedules: WeeklySchedule[]
  timezone: string
}>()

const emit = defineEmits<{
  (e: 'edit-weekly', rule: WeeklySchedule): void
}>()

interface TimelineSegment {
  key: string
  rule: WeeklySchedule
  dayIndex: number // 0=Mo .. 6=So
  startMin: number
  endMin: number
  lane: number
  laneCount: number
}

const nowTick = ref(new Date())
let timer: number | undefined

onMounted(() => {
  timer = window.setInterval(() => {
    nowTick.value = new Date()
  }, 60_000)
})

onUnmounted(() => {
  if (timer) clearInterval(timer)
})

const currentClock = computed(() => {
  try {
    const parts = new Intl.DateTimeFormat('en-GB', {
      timeZone: props.timezone || 'Europe/Berlin',
      weekday: 'short',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).formatToParts(nowTick.value)

    const wdStr = parts.find((p) => p.type === 'weekday')?.value ?? 'Mon'
    const hour = Number(parts.find((p) => p.type === 'hour')?.value ?? 0)
    const minute = Number(parts.find((p) => p.type === 'minute')?.value ?? 0)
    const wdMap: Record<string, number> = {
      Mon: 0,
      Tue: 1,
      Wed: 2,
      Thu: 3,
      Fri: 4,
      Sat: 5,
      Sun: 6,
    }
    return {
      dayIndex: wdMap[wdStr] ?? 0,
      minuteOfDay: (hour % 24) * 60 + minute,
    }
  } catch {
    const d = nowTick.value
    const dayIndex = (d.getDay() + 6) % 7
    return { dayIndex, minuteOfDay: d.getHours() * 60 + d.getMinutes() }
  }
})

const segmentsByDay = computed(() => {
  const byDay: TimelineSegment[][] = [[], [], [], [], [], [], []]

  for (const rule of props.schedules) {
    if (!rule.enabled || rule.start_minute === rule.end_minute) continue

    for (let day = 0; day < 7; day++) {
      if ((rule.days_mask & (1 << day)) === 0) continue

      if (rule.start_minute < rule.end_minute) {
        byDay[day].push({
          key: `${rule.id}-d${day}`,
          rule,
          dayIndex: day,
          startMin: rule.start_minute,
          endMin: rule.end_minute,
          lane: 0,
          laneCount: 1,
        })
      } else {
        // Über-Mitternacht-Fenster auf zwei Tage aufteilen
        byDay[day].push({
          key: `${rule.id}-d${day}-a`,
          rule,
          dayIndex: day,
          startMin: rule.start_minute,
          endMin: 1440,
          lane: 0,
          laneCount: 1,
        })
        const nextDay = (day + 1) % 7
        byDay[nextDay].push({
          key: `${rule.id}-d${day}-b`,
          rule,
          dayIndex: nextDay,
          startMin: 0,
          endMin: rule.end_minute,
          lane: 0,
          laneCount: 1,
        })
      }
    }
  }

  // Einfache Überlappungs-Spalten pro Tag berechnen
  for (const segs of byDay) {
    segs.sort((a, b) => a.startMin - b.startMin || a.rule.priority - b.rule.priority)
    const laneEnds: number[] = []
    for (const seg of segs) {
      let placed = -1
      for (let i = 0; i < laneEnds.length; i++) {
        if (laneEnds[i] <= seg.startMin) {
          placed = i
          laneEnds[i] = seg.endMin
          break
        }
      }
      if (placed === -1) {
        placed = laneEnds.length
        laneEnds.push(seg.endMin)
      }
      seg.lane = placed
    }
    const count = Math.max(1, laneEnds.length)
    for (const seg of segs) {
      seg.laneCount = count
    }
  }

  return byDay
})

const hourLabels = [0, 3, 6, 9, 12, 15, 18, 21, 24]

function segmentSummary(rule: WeeklySchedule): string {
  const parts: string[] = []
  if (rule.amp != null) parts.push(`${rule.amp} A`)
  if (rule.psm != null) parts.push(formatPsm(rule.psm))
  if (rule.dwo.mode !== 'inherit') parts.push(formatDwo(rule.dwo))
  return parts.join(' · ')
}
</script>

<template>
  <section
    class="rounded-2xl border border-slate-200 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900"
  >
    <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 class="text-base font-semibold text-slate-900 dark:text-slate-100">
          Visuelle Wochenplan-Übersicht
        </h2>
        <p class="text-xs text-slate-500 dark:text-slate-400">
          Aktive Wochenfenster Mo–So (Klick auf ein Zeitfenster zum Bearbeiten)
        </p>
      </div>
      <div class="flex items-center gap-2 text-xs text-slate-500 dark:text-slate-400">
        <span class="inline-block h-2.5 w-2.5 rounded-full bg-rose-500" />
        Aktuelle Uhrzeit
      </div>
    </div>

    <div class="thin-scrollbar overflow-x-auto pb-2">
      <div class="min-w-[700px]">
        <!-- Stunden-Skala -->
        <div class="mb-1.5 flex items-center pl-14">
          <div class="relative h-4 flex-1 text-[11px] text-slate-400">
            <span
              v-for="h in hourLabels"
              :key="h"
              class="absolute -translate-x-1/2"
              :style="{ left: `${(h / 24) * 100}%` }"
            >
              {{ String(h).padStart(2, '0') }}:00
            </span>
          </div>
        </div>

        <!-- 7 Tageszeilen -->
        <div class="space-y-1.5">
          <div
            v-for="(day, dayIdx) in WEEKDAYS"
            :key="day.short"
            class="flex items-center gap-2"
          >
            <div
              class="w-12 shrink-0 text-right text-xs font-semibold"
              :class="
                currentClock.dayIndex === dayIdx
                  ? 'text-emerald-600 dark:text-emerald-400'
                  : 'text-slate-600 dark:text-slate-400'
              "
            >
              {{ day.short }}
            </div>

            <div
              class="relative h-12 flex-1 overflow-hidden rounded-xl border border-slate-200/80 bg-slate-50 dark:border-slate-800 dark:bg-slate-950/60"
            >
              <!-- Vertikale Hilfslinien -->
              <div
                v-for="h in [3, 6, 9, 12, 15, 18, 21]"
                :key="h"
                class="pointer-events-none absolute inset-y-0 border-l border-slate-200/70 dark:border-slate-800/80"
                :style="{ left: `${(h / 24) * 100}%` }"
              />

              <!-- Zeitfenster-Blöcke -->
              <button
                v-for="seg in segmentsByDay[dayIdx]"
                :key="seg.key"
                type="button"
                class="group absolute overflow-hidden rounded-md px-1.5 text-left text-[11px] font-medium text-white shadow-xs transition hover:brightness-110 focus:ring-2 focus:ring-white/80 focus:outline-none"
                :style="{
                  left: `${(seg.startMin / 1440) * 100}%`,
                  width: `${Math.max(1.2, ((seg.endMin - seg.startMin) / 1440) * 100)}%`,
                  top: `${(seg.lane / seg.laneCount) * 100}%`,
                  height: `${100 / seg.laneCount}%`,
                  backgroundColor: seg.rule.color,
                }"
                :title="`${seg.rule.name} (${minutesToTime(seg.rule.start_minute)}–${minutesToTime(seg.rule.end_minute)}) · ${segmentSummary(seg.rule)}`"
                @click="emit('edit-weekly', seg.rule)"
              >
                <div class="truncate leading-tight">
                  {{ seg.rule.name }}
                </div>
                <div v-if="seg.laneCount === 1" class="truncate text-[10px] opacity-85">
                  {{ segmentSummary(seg.rule) }}
                </div>
              </button>

              <!-- Aktuelle Uhrzeit-Linie auf dem heutigen Tag -->
              <div
                v-if="currentClock.dayIndex === dayIdx"
                class="pointer-events-none absolute inset-y-0 z-10 w-0.5 bg-rose-500"
                :style="{ left: `${(currentClock.minuteOfDay / 1440) * 100}%` }"
              >
                <span class="absolute -top-0.5 -left-1 h-2 w-2 rounded-full bg-rose-500" />
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>
