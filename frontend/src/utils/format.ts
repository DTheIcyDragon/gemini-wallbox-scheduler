import type { DwoSetting } from '../types'

export const WEEKDAYS = [
  { bit: 1 << 0, short: 'Mo', label: 'Montag' },
  { bit: 1 << 1, short: 'Di', label: 'Dienstag' },
  { bit: 1 << 2, short: 'Mi', label: 'Mittwoch' },
  { bit: 1 << 3, short: 'Do', label: 'Donnerstag' },
  { bit: 1 << 4, short: 'Fr', label: 'Freitag' },
  { bit: 1 << 5, short: 'Sa', label: 'Samstag' },
  { bit: 1 << 6, short: 'So', label: 'Sonntag' },
] as const

export const RULE_COLORS = [
  '#3b82f6',
  '#10b981',
  '#f59e0b',
  '#8b5cf6',
  '#ec4899',
  '#06b6d4',
  '#ef4444',
]

export function minutesToTime(minutes: number): string {
  const clamped = Math.max(0, Math.min(1440, minutes))
  if (clamped === 1440) return '24:00'
  const h = Math.floor(clamped / 60)
  const m = clamped % 60
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
}

export function timeToMinutes(timeStr: string): number {
  const [hStr, mStr] = timeStr.split(':')
  const h = Number(hStr ?? 0)
  const m = Number(mStr ?? 0)
  if (h === 24 && m === 0) return 1440
  return Math.max(0, Math.min(1439, h * 60 + m))
}

export function formatDaysMask(mask: number): string {
  if (mask === 127) return 'Täglich'
  if (mask === 31) return 'Mo–Fr'
  if (mask === 96) return 'Sa–So'
  return WEEKDAYS.filter((d) => (mask & d.bit) !== 0)
    .map((d) => d.short)
    .join(', ')
}

export function formatPsm(psm: number | null | undefined): string {
  if (psm === 0) return 'Auto'
  if (psm === 1) return '1-phasig'
  if (psm === 2) return '3-phasig'
  return 'Unverändert'
}

export function formatFrc(frc: number | null | undefined): string {
  if (frc === 0) return 'Neutral'
  if (frc === 1) return 'Gesperrt (Aus)'
  if (frc === 2) return 'Erzwungen (Ein)'
  return 'Unverändert'
}

export function formatDwo(dwo: DwoSetting | null | undefined): string {
  if (!dwo || dwo.mode === 'inherit') return 'Unverändert'
  if (dwo.mode === 'unlimited') return 'Unbegrenzt'
  return `${dwo.kwh.toLocaleString('de-DE', { maximumFractionDigits: 2 })} kWh`
}

export function formatPowerKw(powerW: number): string {
  const kw = powerW / 1000
  return `${kw.toLocaleString('de-DE', { minimumFractionDigits: 2, maximumFractionDigits: 2 })} kW`
}

export function formatKwh(kwh: number, digits = 2): string {
  return `${kwh.toLocaleString('de-DE', {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  })} kWh`
}

export function formatDateTime(iso: string | null | undefined, tz?: string): string {
  if (!iso) return '–'
  const dt = new Date(iso)
  if (Number.isNaN(dt.getTime())) return iso
  try {
    return new Intl.DateTimeFormat('de-DE', {
      dateStyle: 'short',
      timeStyle: 'short',
      timeZone: tz || undefined,
    }).format(dt)
  } catch {
    return dt.toLocaleString('de-DE')
  }
}

export function formatTimeOnly(iso: string | null | undefined, tz?: string): string {
  if (!iso) return '–'
  const dt = new Date(iso)
  if (Number.isNaN(dt.getTime())) return iso
  try {
    return new Intl.DateTimeFormat('de-DE', {
      weekday: 'short',
      hour: '2-digit',
      minute: '2-digit',
      timeZone: tz || undefined,
    }).format(dt)
  } catch {
    return dt.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' })
  }
}

export function isoToLocalInput(iso: string): string {
  const dt = new Date(iso)
  if (Number.isNaN(dt.getTime())) return ''
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${dt.getFullYear()}-${pad(dt.getMonth() + 1)}-${pad(dt.getDate())}T${pad(dt.getHours())}:${pad(dt.getMinutes())}`
}

export function localInputToIso(localStr: string): string {
  const dt = new Date(localStr)
  return dt.toISOString()
}
