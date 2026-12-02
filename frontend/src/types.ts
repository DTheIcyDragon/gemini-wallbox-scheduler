export type DwoSetting =
  | { mode: 'inherit' }
  | { mode: 'unlimited' }
  | { mode: 'limit'; kwh: number }

export interface FieldSource {
  kind: 'fallback' | 'weekly' | 'one_off' | string
  id: number | null
  name: string
  updated_at: string
}

export interface ActiveRuleRef {
  kind: 'weekly' | 'one_off' | string
  id: number | null
  name: string
  color: string
}

export interface EffectiveTarget {
  amp: number | null
  amp_source: FieldSource | null
  psm: number | null
  psm_source: FieldSource | null
  frc: number | null
  frc_source: FieldSource | null
  dwo: DwoSetting
  dwo_source: FieldSource | null
  active_rules: ActiveRuleRef[]
  sync_key: string
}

export interface FieldDeviation {
  field: string
  label: string
  expected: string
  actual: string
}

export interface WallboxStatus {
  car: number
  car_label: string
  alw: boolean
  amp: number
  ama: number
  psm: number
  frc: number
  dwo_wh: number | null
  dwo_kwh: number | null
  session_wh: number
  session_kwh: number
  total_wh: number
  total_kwh: number
  power_w: number
  active_phases: number
  voltages: [number, number, number]
  currents: [number, number, number]
  temperatures: number[]
  err: number
  serial: string | null
  firmware: string | null
  model: string | null
}

export interface PauseStateDto {
  is_paused: boolean
  mode: 'active' | 'next_change' | 'duration' | 'indefinite' | string
  paused_until: string | null
  pause_until_next_change: boolean
}

export interface LiveSnapshot {
  wallbox_online: boolean
  wallbox_configured: boolean
  last_poll_at: string | null
  last_error: string | null
  wallbox: WallboxStatus | null
  effective_target: EffectiveTarget
  deviations: FieldDeviation[]
  pause_state: PauseStateDto
  next_transition_at: string | null
  wallbox_name: string
  max_ampere: number
  timezone: string
}

export interface FallbackProfile {
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
  updated_at: string
}

export interface WeeklySchedule {
  id: number
  name: string
  enabled: boolean
  priority: number
  color: string
  days_mask: number
  start_minute: number
  end_minute: number
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
  created_at: string
  updated_at: string
}

export interface WeeklyScheduleInput {
  name: string
  enabled: boolean
  priority: number
  color: string
  days_mask: number
  start_minute: number
  end_minute: number
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
}

export interface OneOffSchedule {
  id: number
  name: string
  enabled: boolean
  priority: number
  color: string
  start_at: string
  end_at: string
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
  created_at: string
  updated_at: string
}

export interface OneOffScheduleInput {
  name: string
  enabled: boolean
  priority: number
  color: string
  start_at: string
  end_at: string
  amp: number | null
  psm: number | null
  frc: number | null
  dwo: DwoSetting
}

export interface SettingsDto {
  wallbox_host: string
  wallbox_name: string
  max_ampere: number
  poll_interval_secs: number
  timezone: string
  auth_enabled: boolean
  auth_enforced_by_env: boolean
  updated_at: string
}

export interface NotificationConfigDto {
  notify_on_error: boolean
  notify_on_recovery: boolean
  notify_on_switch: boolean
  webhook_enabled: boolean
  webhook_url: string
  webhook_format: 'generic' | 'discord' | 'slack' | string
  has_webhook_secret: boolean
  ntfy_enabled: boolean
  ntfy_url: string
  ntfy_topic: string
  has_ntfy_token: boolean
  telegram_enabled: boolean
  has_telegram_bot_token: boolean
  telegram_chat_id: string
  updated_at: string
}

export interface ChannelTestResult {
  channel: string
  ok: boolean
  message: string
}

export interface AuditLogDto {
  id: number
  timestamp: string
  category: string
  level: string
  title: string
  details: Record<string, unknown> | null
}

export interface AuditLogsPageDto {
  items: AuditLogDto[]
  total: number
}

export interface AuthStatusDto {
  auth_required: boolean
  authenticated: boolean
  enforced_by_env: boolean
}
