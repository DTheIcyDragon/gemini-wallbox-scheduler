use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum DwoSetting {
    #[default]
    Inherit,
    Unlimited,
    Limit { kwh: f64 },
}

impl DwoSetting {
    pub fn from_db(mode: &str, dwo_wh: Option<f64>) -> Self {
        match mode {
            "unlimited" => DwoSetting::Unlimited,
            "limit" => match dwo_wh {
                Some(wh) if wh.is_finite() && wh > 0.0 => DwoSetting::Limit {
                    kwh: (wh / 1000.0 * 1000.0).round() / 1000.0,
                },
                _ => DwoSetting::Inherit,
            },
            _ => DwoSetting::Inherit,
        }
    }

    pub fn to_db(&self) -> (&'static str, Option<f64>) {
        match self {
            DwoSetting::Inherit => ("inherit", None),
            DwoSetting::Unlimited => ("unlimited", None),
            DwoSetting::Limit { kwh } => ("limit", Some((*kwh * 1000.0).round())),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if let DwoSetting::Limit { kwh } = self {
            if !kwh.is_finite() || *kwh <= 0.0 || *kwh > 1000.0 {
                return Err("kWh-Limit muss zwischen 0,1 und 1000 kWh liegen".to_string());
            }
        }
        Ok(())
    }

    pub fn format_label(&self) -> String {
        match self {
            DwoSetting::Inherit => "Unverändert".to_string(),
            DwoSetting::Unlimited => "Unbegrenzt".to_string(),
            DwoSetting::Limit { kwh } => format!("{kwh:.2} kWh"),
        }
    }

    pub fn target_wh(&self) -> Option<Option<f64>> {
        match self {
            DwoSetting::Inherit => None,
            DwoSetting::Unlimited => Some(None),
            DwoSetting::Limit { kwh } => Some(Some((*kwh * 1000.0).round())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldSource {
    pub kind: String, // "fallback" | "weekly" | "one_off"
    pub id: Option<i64>,
    pub name: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveRuleRef {
    pub kind: String,
    pub id: Option<i64>,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct EffectiveTarget {
    pub amp: Option<u8>,
    pub amp_source: Option<FieldSource>,
    pub psm: Option<u8>,
    pub psm_source: Option<FieldSource>,
    pub frc: Option<u8>,
    pub frc_source: Option<FieldSource>,
    pub dwo: DwoSetting,
    pub dwo_source: Option<FieldSource>,
    pub active_rules: Vec<ActiveRuleRef>,
    pub sync_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldDeviation {
    pub field: String,
    pub label: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallboxStatus {
    pub car: u8,
    pub car_label: String,
    pub alw: bool,
    pub amp: u8,
    pub ama: u8,
    pub psm: u8,
    pub frc: u8,
    pub dwo_wh: Option<f64>,
    pub dwo_kwh: Option<f64>,
    pub session_wh: f64,
    pub session_kwh: f64,
    pub total_wh: f64,
    pub total_kwh: f64,
    pub power_w: f64,
    pub active_phases: u8,
    pub voltages: [f64; 3],
    pub currents: [f64; 3],
    pub temperatures: Vec<f64>,
    pub err: u8,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PauseStateDto {
    pub is_paused: bool,
    pub mode: String, // "active" | "next_change" | "duration" | "indefinite"
    pub paused_until: Option<String>,
    pub pause_until_next_change: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct LiveSnapshot {
    pub wallbox_online: bool,
    pub wallbox_configured: bool,
    pub last_poll_at: Option<String>,
    pub last_error: Option<String>,
    pub wallbox: Option<WallboxStatus>,
    pub effective_target: EffectiveTarget,
    pub deviations: Vec<FieldDeviation>,
    pub pause_state: PauseStateDto,
    pub next_transition_at: Option<String>,
    pub wallbox_name: String,
    pub max_ampere: u8,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackProfileDto {
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: DwoSetting,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateFallbackRequest {
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: DwoSetting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyScheduleDto {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub priority: i32,
    pub color: String,
    pub days_mask: i32,
    pub start_minute: i32,
    pub end_minute: i32,
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: DwoSetting,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyScheduleInput {
    pub name: String,
    pub enabled: bool,
    pub priority: i32,
    pub color: String,
    pub days_mask: i32,
    pub start_minute: i32,
    pub end_minute: i32,
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: DwoSetting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OneOffScheduleDto {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub priority: i32,
    pub color: String,
    pub start_at: String,
    pub end_at: String,
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: DwoSetting,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OneOffScheduleInput {
    pub name: String,
    pub enabled: bool,
    pub priority: i32,
    pub color: String,
    pub start_at: String,
    pub end_at: String,
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: DwoSetting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualControlRequest {
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    #[serde(default)]
    pub dwo: DwoSetting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PauseControlRequest {
    pub mode: String, // "resume" | "next_change" | "duration" | "indefinite"
    pub minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsDto {
    pub wallbox_host: String,
    pub wallbox_name: String,
    pub max_ampere: u8,
    pub poll_interval_secs: u16,
    pub timezone: String,
    pub auth_enabled: bool,
    pub auth_enforced_by_env: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSettingsRequest {
    pub wallbox_host: String,
    pub wallbox_name: String,
    pub max_ampere: u8,
    pub poll_interval_secs: u16,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestWallboxRequest {
    pub wallbox_host: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationConfigDto {
    pub notify_on_error: bool,
    pub notify_on_recovery: bool,
    pub notify_on_switch: bool,
    pub webhook_enabled: bool,
    pub webhook_url: String,
    pub webhook_format: String,
    pub has_webhook_secret: bool,
    pub ntfy_enabled: bool,
    pub ntfy_url: String,
    pub ntfy_topic: String,
    pub has_ntfy_token: bool,
    pub telegram_enabled: bool,
    pub has_telegram_bot_token: bool,
    pub telegram_chat_id: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateNotificationConfigRequest {
    pub notify_on_error: bool,
    pub notify_on_recovery: bool,
    pub notify_on_switch: bool,
    pub webhook_enabled: bool,
    pub webhook_url: String,
    pub webhook_format: String,
    pub webhook_secret: Option<String>,
    #[serde(default)]
    pub clear_webhook_secret: bool,
    pub ntfy_enabled: bool,
    pub ntfy_url: String,
    pub ntfy_topic: String,
    pub ntfy_token: Option<String>,
    #[serde(default)]
    pub clear_ntfy_token: bool,
    pub telegram_enabled: bool,
    pub telegram_bot_token: Option<String>,
    #[serde(default)]
    pub clear_telegram_bot_token: bool,
    pub telegram_chat_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestNotificationRequest {
    pub channel: Option<String>, // "webhook" | "ntfy" | "telegram" | None (=alle aktivierten)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogDto {
    pub id: i64,
    pub timestamp: String,
    pub category: String,
    pub level: String,
    pub title: String,
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogsPageDto {
    pub items: Vec<AuditLogDto>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatusDto {
    pub auth_required: bool,
    pub authenticated: bool,
    pub enforced_by_env: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePasswordRequest {
    pub enabled: bool,
    pub password: Option<String>,
}
