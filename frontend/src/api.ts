import type {
  AuditLogsPageDto,
  AuthStatusDto,
  ChannelTestResult,
  DwoSetting,
  FallbackProfile,
  LiveSnapshot,
  NotificationConfigDto,
  OneOffSchedule,
  OneOffScheduleInput,
  SettingsDto,
  WallboxStatus,
  WeeklySchedule,
  WeeklyScheduleInput,
} from './types'

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

let onUnauthorized: (() => void) | null = null

export function setUnauthorizedHandler(cb: () => void) {
  onUnauthorized = cb
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers: Record<string, string> = {
    ...(init?.headers as Record<string, string> | undefined),
  }
  if (init?.body && !headers['Content-Type']) {
    headers['Content-Type'] = 'application/json'
  }

  const resp = await fetch(`/api${path}`, {
    ...init,
    headers,
    credentials: 'same-origin',
  })

  if (resp.status === 401) {
    onUnauthorized?.()
  }

  if (resp.status === 204) {
    return undefined as T
  }

  const text = await resp.text()
  let parsed: unknown = null
  if (text) {
    try {
      parsed = JSON.parse(text)
    } catch {
      parsed = null
    }
  }

  if (!resp.ok) {
    const msg =
      (parsed && typeof parsed === 'object' && 'error' in parsed && typeof (parsed as { error: unknown }).error === 'string'
        ? (parsed as { error: string }).error
        : null) || `Anfrage fehlgeschlagen (HTTP ${resp.status})`
    throw new ApiError(resp.status, msg)
  }

  return parsed as T
}

export const api = {
  getAuthStatus: () => request<AuthStatusDto>('/auth/status'),
  login: (password: string) =>
    request<{ ok: boolean }>('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ password }),
    }),
  logout: () =>
    request<{ ok: boolean }>('/auth/logout', {
      method: 'POST',
    }),
  updatePassword: (enabled: boolean, password?: string) =>
    request<AuthStatusDto>('/auth/password', {
      method: 'PUT',
      body: JSON.stringify({ enabled, password: password || null }),
    }),

  getStatus: () => request<LiveSnapshot>('/status'),

  applyManual: (payload: {
    amp: number | null
    psm: number | null
    frc: number | null
    dwo: DwoSetting
  }) =>
    request<LiveSnapshot>('/control/manual', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  applyScheduleNow: () =>
    request<LiveSnapshot>('/control/apply-schedule', {
      method: 'POST',
    }),

  setPause: (mode: 'resume' | 'next_change' | 'duration' | 'indefinite', minutes?: number) =>
    request<LiveSnapshot>('/control/pause', {
      method: 'POST',
      body: JSON.stringify({ mode, minutes: minutes ?? null }),
    }),

  getFallback: () => request<FallbackProfile>('/schedules/fallback'),
  updateFallback: (payload: {
    amp: number | null
    psm: number | null
    frc: number | null
    dwo: DwoSetting
  }) =>
    request<FallbackProfile>('/schedules/fallback', {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),

  listWeekly: () => request<WeeklySchedule[]>('/schedules/weekly'),
  createWeekly: (input: WeeklyScheduleInput) =>
    request<WeeklySchedule>('/schedules/weekly', {
      method: 'POST',
      body: JSON.stringify(input),
    }),
  updateWeekly: (id: number, input: WeeklyScheduleInput) =>
    request<WeeklySchedule>(`/schedules/weekly/${id}`, {
      method: 'PUT',
      body: JSON.stringify(input),
    }),
  deleteWeekly: (id: number) =>
    request<void>(`/schedules/weekly/${id}`, {
      method: 'DELETE',
    }),

  listOneOff: () => request<OneOffSchedule[]>('/schedules/one-off'),
  createOneOff: (input: OneOffScheduleInput) =>
    request<OneOffSchedule>('/schedules/one-off', {
      method: 'POST',
      body: JSON.stringify(input),
    }),
  updateOneOff: (id: number, input: OneOffScheduleInput) =>
    request<OneOffSchedule>(`/schedules/one-off/${id}`, {
      method: 'PUT',
      body: JSON.stringify(input),
    }),
  deleteOneOff: (id: number) =>
    request<void>(`/schedules/one-off/${id}`, {
      method: 'DELETE',
    }),

  listLogs: (params: { category?: string; level?: string; limit?: number; offset?: number }) => {
    const q = new URLSearchParams()
    if (params.category) q.set('category', params.category)
    if (params.level) q.set('level', params.level)
    if (params.limit != null) q.set('limit', String(params.limit))
    if (params.offset != null) q.set('offset', String(params.offset))
    const qs = q.toString()
    return request<AuditLogsPageDto>(`/logs${qs ? `?${qs}` : ''}`)
  },
  clearLogs: () =>
    request<void>('/logs', {
      method: 'DELETE',
    }),

  getSettings: () => request<SettingsDto>('/settings'),
  updateSettings: (payload: {
    wallbox_host: string
    wallbox_name: string
    max_ampere: number
    poll_interval_secs: number
    timezone: string
  }) =>
    request<SettingsDto>('/settings', {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  testWallbox: (wallbox_host?: string) =>
    request<WallboxStatus>('/settings/test-wallbox', {
      method: 'POST',
      body: JSON.stringify({ wallbox_host: wallbox_host?.trim() || null }),
    }),

  getNotifications: () => request<NotificationConfigDto>('/notifications'),
  updateNotifications: (payload: {
    notify_on_error: boolean
    notify_on_recovery: boolean
    notify_on_switch: boolean
    webhook_enabled: boolean
    webhook_url: string
    webhook_format: string
    webhook_secret: string | null
    clear_webhook_secret: boolean
    ntfy_enabled: boolean
    ntfy_url: string
    ntfy_topic: string
    ntfy_token: string | null
    clear_ntfy_token: boolean
    telegram_enabled: boolean
    telegram_bot_token: string | null
    clear_telegram_bot_token: boolean
    telegram_chat_id: string
  }) =>
    request<NotificationConfigDto>('/notifications', {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),
  testNotifications: (channel?: 'webhook' | 'ntfy' | 'telegram') =>
    request<ChannelTestResult[]>('/notifications/test', {
      method: 'POST',
      body: JSON.stringify({ channel: channel ?? null }),
    }),
}
