use std::str::FromStr;
use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use rand::RngCore;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{FromRow, QueryBuilder, Sqlite, SqlitePool};

use crate::error::AppError;
use crate::models::{
    AuditLogDto, AuditLogsPageDto, DwoSetting, FallbackProfileDto, NotificationConfigDto,
    OneOffScheduleDto, OneOffScheduleInput, SettingsDto, UpdateFallbackRequest,
    UpdateNotificationConfigRequest, UpdateSettingsRequest, WeeklyScheduleDto, WeeklyScheduleInput,
};

pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub async fn init_pool(database_url: &str) -> Result<SqlitePool, AppError> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5))
        .foreign_keys(true);

    let max_conns = if database_url.contains(":memory:") { 1 } else { 5 };
    let pool = SqlitePoolOptions::new()
        .max_connections(max_conns)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await.map_err(|e| {
        AppError::Internal(format!("Datenbank-Migration fehlgeschlagen: {e}"))
    })?;

    ensure_session_secret(&pool).await?;

    Ok(pool)
}

async fn ensure_session_secret(pool: &SqlitePool) -> Result<(), AppError> {
    let row: (String,) = sqlx::query_as("SELECT session_secret FROM settings WHERE id = 1")
        .fetch_one(pool)
        .await?;

    if row.0.trim().is_empty() {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let secret = hex::encode(bytes);
        sqlx::query("UPDATE settings SET session_secret = ? WHERE id = 1")
            .bind(secret)
            .execute(pool)
            .await?;
    }

    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct SettingsRow {
    pub wallbox_host: String,
    pub wallbox_name: String,
    pub max_ampere: i64,
    pub poll_interval_secs: i64,
    pub timezone: String,
    pub auth_enabled: i64,
    pub auth_password_hash: Option<String>,
    pub session_secret: String,
    pub updated_at: String,
}

impl SettingsRow {
    pub fn into_dto(self, auth_enforced_by_env: bool) -> SettingsDto {
        SettingsDto {
            wallbox_host: self.wallbox_host,
            wallbox_name: self.wallbox_name,
            max_ampere: self.max_ampere.clamp(6, 32) as u8,
            poll_interval_secs: self.poll_interval_secs.clamp(5, 120) as u16,
            timezone: self.timezone,
            auth_enabled: auth_enforced_by_env || (self.auth_enabled != 0 && self.auth_password_hash.is_some()),
            auth_enforced_by_env,
            updated_at: self.updated_at,
        }
    }
}

pub async fn get_settings(pool: &SqlitePool) -> Result<SettingsRow, AppError> {
    let row = sqlx::query_as::<_, SettingsRow>(
        "SELECT wallbox_host, wallbox_name, max_ampere, poll_interval_secs, timezone, auth_enabled, auth_password_hash, session_secret, updated_at FROM settings WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(row)
}

pub async fn update_settings(
    pool: &SqlitePool,
    input: &UpdateSettingsRequest,
) -> Result<SettingsRow, AppError> {
    let now = now_iso();
    sqlx::query(
        "UPDATE settings SET wallbox_host = ?, wallbox_name = ?, max_ampere = ?, poll_interval_secs = ?, timezone = ?, updated_at = ? WHERE id = 1",
    )
    .bind(input.wallbox_host.trim())
    .bind(input.wallbox_name.trim())
    .bind(input.max_ampere as i64)
    .bind(input.poll_interval_secs as i64)
    .bind(input.timezone.trim())
    .bind(&now)
    .execute(pool)
    .await?;

    get_settings(pool).await
}

pub async fn update_auth_settings(
    pool: &SqlitePool,
    enabled: bool,
    password_hash: Option<String>,
) -> Result<(), AppError> {
    let now = now_iso();
    sqlx::query(
        "UPDATE settings SET auth_enabled = ?, auth_password_hash = ?, updated_at = ? WHERE id = 1",
    )
    .bind(if enabled { 1 } else { 0 })
    .bind(password_hash)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
struct FallbackRow {
    amp: Option<i64>,
    psm: Option<i64>,
    frc: Option<i64>,
    dwo_mode: String,
    dwo_wh: Option<f64>,
    updated_at: String,
}

impl From<FallbackRow> for FallbackProfileDto {
    fn from(r: FallbackRow) -> Self {
        Self {
            amp: r.amp.map(|v| v.clamp(6, 32) as u8),
            psm: r.psm.map(|v| v.clamp(0, 2) as u8),
            frc: r.frc.map(|v| v.clamp(0, 2) as u8),
            dwo: DwoSetting::from_db(&r.dwo_mode, r.dwo_wh),
            updated_at: r.updated_at,
        }
    }
}

pub async fn get_fallback(pool: &SqlitePool) -> Result<FallbackProfileDto, AppError> {
    let row = sqlx::query_as::<_, FallbackRow>(
        "SELECT amp, psm, frc, dwo_mode, dwo_wh, updated_at FROM fallback_profile WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(row.into())
}

pub async fn update_fallback(
    pool: &SqlitePool,
    input: &UpdateFallbackRequest,
) -> Result<FallbackProfileDto, AppError> {
    let now = now_iso();
    let (dwo_mode, dwo_wh) = input.dwo.to_db();
    sqlx::query(
        "UPDATE fallback_profile SET amp = ?, psm = ?, frc = ?, dwo_mode = ?, dwo_wh = ?, updated_at = ? WHERE id = 1",
    )
    .bind(input.amp.map(|v| v as i64))
    .bind(input.psm.map(|v| v as i64))
    .bind(input.frc.map(|v| v as i64))
    .bind(dwo_mode)
    .bind(dwo_wh)
    .bind(&now)
    .execute(pool)
    .await?;

    get_fallback(pool).await
}

#[derive(Debug, Clone, FromRow)]
struct WeeklyRow {
    id: i64,
    name: String,
    enabled: i64,
    priority: i64,
    color: String,
    days_mask: i64,
    start_minute: i64,
    end_minute: i64,
    amp: Option<i64>,
    psm: Option<i64>,
    frc: Option<i64>,
    dwo_mode: String,
    dwo_wh: Option<f64>,
    created_at: String,
    updated_at: String,
}

impl From<WeeklyRow> for WeeklyScheduleDto {
    fn from(r: WeeklyRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            enabled: r.enabled != 0,
            priority: r.priority as i32,
            color: r.color,
            days_mask: r.days_mask as i32,
            start_minute: r.start_minute as i32,
            end_minute: r.end_minute as i32,
            amp: r.amp.map(|v| v.clamp(6, 32) as u8),
            psm: r.psm.map(|v| v.clamp(0, 2) as u8),
            frc: r.frc.map(|v| v.clamp(0, 2) as u8),
            dwo: DwoSetting::from_db(&r.dwo_mode, r.dwo_wh),
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

pub async fn list_weekly_schedules(pool: &SqlitePool) -> Result<Vec<WeeklyScheduleDto>, AppError> {
    let rows = sqlx::query_as::<_, WeeklyRow>(
        "SELECT id, name, enabled, priority, color, days_mask, start_minute, end_minute, amp, psm, frc, dwo_mode, dwo_wh, created_at, updated_at FROM weekly_schedules ORDER BY priority ASC, id ASC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn create_weekly_schedule(
    pool: &SqlitePool,
    input: &WeeklyScheduleInput,
) -> Result<WeeklyScheduleDto, AppError> {
    let now = now_iso();
    let (dwo_mode, dwo_wh) = input.dwo.to_db();
    let res = sqlx::query(
        "INSERT INTO weekly_schedules (name, enabled, priority, color, days_mask, start_minute, end_minute, amp, psm, frc, dwo_mode, dwo_wh, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(input.name.trim())
    .bind(if input.enabled { 1 } else { 0 })
    .bind(input.priority as i64)
    .bind(input.color.trim())
    .bind(input.days_mask as i64)
    .bind(input.start_minute as i64)
    .bind(input.end_minute as i64)
    .bind(input.amp.map(|v| v as i64))
    .bind(input.psm.map(|v| v as i64))
    .bind(input.frc.map(|v| v as i64))
    .bind(dwo_mode)
    .bind(dwo_wh)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    let id = res.last_insert_rowid();
    get_weekly_schedule(pool, id).await
}

pub async fn get_weekly_schedule(pool: &SqlitePool, id: i64) -> Result<WeeklyScheduleDto, AppError> {
    let row = sqlx::query_as::<_, WeeklyRow>(
        "SELECT id, name, enabled, priority, color, days_mask, start_minute, end_minute, amp, psm, frc, dwo_mode, dwo_wh, created_at, updated_at FROM weekly_schedules WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Wochenplan #{id} nicht gefunden")))?;
    Ok(row.into())
}

pub async fn update_weekly_schedule(
    pool: &SqlitePool,
    id: i64,
    input: &WeeklyScheduleInput,
) -> Result<WeeklyScheduleDto, AppError> {
    let now = now_iso();
    let (dwo_mode, dwo_wh) = input.dwo.to_db();
    let res = sqlx::query(
        "UPDATE weekly_schedules SET name = ?, enabled = ?, priority = ?, color = ?, days_mask = ?, start_minute = ?, end_minute = ?, amp = ?, psm = ?, frc = ?, dwo_mode = ?, dwo_wh = ?, updated_at = ? WHERE id = ?",
    )
    .bind(input.name.trim())
    .bind(if input.enabled { 1 } else { 0 })
    .bind(input.priority as i64)
    .bind(input.color.trim())
    .bind(input.days_mask as i64)
    .bind(input.start_minute as i64)
    .bind(input.end_minute as i64)
    .bind(input.amp.map(|v| v as i64))
    .bind(input.psm.map(|v| v as i64))
    .bind(input.frc.map(|v| v as i64))
    .bind(dwo_mode)
    .bind(dwo_wh)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Wochenplan #{id} nicht gefunden")));
    }

    get_weekly_schedule(pool, id).await
}

pub async fn delete_weekly_schedule(pool: &SqlitePool, id: i64) -> Result<(), AppError> {
    let res = sqlx::query("DELETE FROM weekly_schedules WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Wochenplan #{id} nicht gefunden")));
    }
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
struct OneOffRow {
    id: i64,
    name: String,
    enabled: i64,
    priority: i64,
    color: String,
    start_at: String,
    end_at: String,
    amp: Option<i64>,
    psm: Option<i64>,
    frc: Option<i64>,
    dwo_mode: String,
    dwo_wh: Option<f64>,
    created_at: String,
    updated_at: String,
}

impl From<OneOffRow> for OneOffScheduleDto {
    fn from(r: OneOffRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            enabled: r.enabled != 0,
            priority: r.priority as i32,
            color: r.color,
            start_at: r.start_at,
            end_at: r.end_at,
            amp: r.amp.map(|v| v.clamp(6, 32) as u8),
            psm: r.psm.map(|v| v.clamp(0, 2) as u8),
            frc: r.frc.map(|v| v.clamp(0, 2) as u8),
            dwo: DwoSetting::from_db(&r.dwo_mode, r.dwo_wh),
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

pub async fn list_one_off_schedules(pool: &SqlitePool) -> Result<Vec<OneOffScheduleDto>, AppError> {
    let rows = sqlx::query_as::<_, OneOffRow>(
        "SELECT id, name, enabled, priority, color, start_at, end_at, amp, psm, frc, dwo_mode, dwo_wh, created_at, updated_at FROM one_off_schedules ORDER BY start_at ASC, priority ASC, id ASC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get_one_off_schedule(pool: &SqlitePool, id: i64) -> Result<OneOffScheduleDto, AppError> {
    let row = sqlx::query_as::<_, OneOffRow>(
        "SELECT id, name, enabled, priority, color, start_at, end_at, amp, psm, frc, dwo_mode, dwo_wh, created_at, updated_at FROM one_off_schedules WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Einmal-Termin #{id} nicht gefunden")))?;
    Ok(row.into())
}

pub async fn create_one_off_schedule(
    pool: &SqlitePool,
    input: &OneOffScheduleInput,
) -> Result<OneOffScheduleDto, AppError> {
    let now = now_iso();
    let (dwo_mode, dwo_wh) = input.dwo.to_db();
    let res = sqlx::query(
        "INSERT INTO one_off_schedules (name, enabled, priority, color, start_at, end_at, amp, psm, frc, dwo_mode, dwo_wh, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(input.name.trim())
    .bind(if input.enabled { 1 } else { 0 })
    .bind(input.priority as i64)
    .bind(input.color.trim())
    .bind(input.start_at.trim())
    .bind(input.end_at.trim())
    .bind(input.amp.map(|v| v as i64))
    .bind(input.psm.map(|v| v as i64))
    .bind(input.frc.map(|v| v as i64))
    .bind(dwo_mode)
    .bind(dwo_wh)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    get_one_off_schedule(pool, res.last_insert_rowid()).await
}

pub async fn update_one_off_schedule(
    pool: &SqlitePool,
    id: i64,
    input: &OneOffScheduleInput,
) -> Result<OneOffScheduleDto, AppError> {
    let now = now_iso();
    let (dwo_mode, dwo_wh) = input.dwo.to_db();
    let res = sqlx::query(
        "UPDATE one_off_schedules SET name = ?, enabled = ?, priority = ?, color = ?, start_at = ?, end_at = ?, amp = ?, psm = ?, frc = ?, dwo_mode = ?, dwo_wh = ?, updated_at = ? WHERE id = ?",
    )
    .bind(input.name.trim())
    .bind(if input.enabled { 1 } else { 0 })
    .bind(input.priority as i64)
    .bind(input.color.trim())
    .bind(input.start_at.trim())
    .bind(input.end_at.trim())
    .bind(input.amp.map(|v| v as i64))
    .bind(input.psm.map(|v| v as i64))
    .bind(input.frc.map(|v| v as i64))
    .bind(dwo_mode)
    .bind(dwo_wh)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Einmal-Termin #{id} nicht gefunden")));
    }

    get_one_off_schedule(pool, id).await
}

pub async fn delete_one_off_schedule(pool: &SqlitePool, id: i64) -> Result<(), AppError> {
    let res = sqlx::query("DELETE FROM one_off_schedules WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Einmal-Termin #{id} nicht gefunden")));
    }
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct SchedulerStateRow {
    pub paused_indefinitely: i64,
    pub paused_until: Option<String>,
    pub pause_until_next_change: i64,
    pub pause_baseline_sync_key: Option<String>,
    pub updated_at: String,
}

pub async fn get_scheduler_state(pool: &SqlitePool) -> Result<SchedulerStateRow, AppError> {
    let row = sqlx::query_as::<_, SchedulerStateRow>(
        "SELECT paused_indefinitely, paused_until, pause_until_next_change, pause_baseline_sync_key, updated_at FROM scheduler_state WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(row)
}

pub async fn update_scheduler_state(
    pool: &SqlitePool,
    paused_indefinitely: bool,
    paused_until: Option<String>,
    pause_until_next_change: bool,
    pause_baseline_sync_key: Option<String>,
) -> Result<SchedulerStateRow, AppError> {
    let now = now_iso();
    sqlx::query(
        "UPDATE scheduler_state SET paused_indefinitely = ?, paused_until = ?, pause_until_next_change = ?, pause_baseline_sync_key = ?, updated_at = ? WHERE id = 1",
    )
    .bind(if paused_indefinitely { 1 } else { 0 })
    .bind(paused_until)
    .bind(if pause_until_next_change { 1 } else { 0 })
    .bind(pause_baseline_sync_key)
    .bind(&now)
    .execute(pool)
    .await?;

    get_scheduler_state(pool).await
}

#[derive(Debug, Clone, FromRow)]
pub struct NotificationConfigRow {
    pub notify_on_error: i64,
    pub notify_on_recovery: i64,
    pub notify_on_switch: i64,
    pub webhook_enabled: i64,
    pub webhook_url: String,
    pub webhook_format: String,
    pub webhook_secret: String,
    pub ntfy_enabled: i64,
    pub ntfy_url: String,
    pub ntfy_topic: String,
    pub ntfy_token: String,
    pub telegram_enabled: i64,
    pub telegram_bot_token: String,
    pub telegram_chat_id: String,
    pub updated_at: String,
}

impl From<NotificationConfigRow> for NotificationConfigDto {
    fn from(r: NotificationConfigRow) -> Self {
        Self {
            notify_on_error: r.notify_on_error != 0,
            notify_on_recovery: r.notify_on_recovery != 0,
            notify_on_switch: r.notify_on_switch != 0,
            webhook_enabled: r.webhook_enabled != 0,
            webhook_url: r.webhook_url,
            webhook_format: r.webhook_format,
            has_webhook_secret: !r.webhook_secret.is_empty(),
            ntfy_enabled: r.ntfy_enabled != 0,
            ntfy_url: r.ntfy_url,
            ntfy_topic: r.ntfy_topic,
            has_ntfy_token: !r.ntfy_token.is_empty(),
            telegram_enabled: r.telegram_enabled != 0,
            has_telegram_bot_token: !r.telegram_bot_token.is_empty(),
            telegram_chat_id: r.telegram_chat_id,
            updated_at: r.updated_at,
        }
    }
}

pub async fn get_notification_config(pool: &SqlitePool) -> Result<NotificationConfigRow, AppError> {
    let row = sqlx::query_as::<_, NotificationConfigRow>(
        "SELECT notify_on_error, notify_on_recovery, notify_on_switch, webhook_enabled, webhook_url, webhook_format, webhook_secret, ntfy_enabled, ntfy_url, ntfy_topic, ntfy_token, telegram_enabled, telegram_bot_token, telegram_chat_id, updated_at FROM notification_config WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(row)
}

fn resolve_secret_update(
    existing: &str,
    incoming: &Option<String>,
    clear: bool,
) -> String {
    if clear {
        return String::new();
    }
    if let Some(val) = incoming {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    existing.to_string()
}

pub async fn update_notification_config(
    pool: &SqlitePool,
    input: &UpdateNotificationConfigRequest,
) -> Result<NotificationConfigRow, AppError> {
    let existing = get_notification_config(pool).await?;
    let webhook_secret = resolve_secret_update(
        &existing.webhook_secret,
        &input.webhook_secret,
        input.clear_webhook_secret,
    );
    let ntfy_token = resolve_secret_update(
        &existing.ntfy_token,
        &input.ntfy_token,
        input.clear_ntfy_token,
    );
    let telegram_bot_token = resolve_secret_update(
        &existing.telegram_bot_token,
        &input.telegram_bot_token,
        input.clear_telegram_bot_token,
    );

    let now = now_iso();
    sqlx::query(
        "UPDATE notification_config SET notify_on_error = ?, notify_on_recovery = ?, notify_on_switch = ?, webhook_enabled = ?, webhook_url = ?, webhook_format = ?, webhook_secret = ?, ntfy_enabled = ?, ntfy_url = ?, ntfy_topic = ?, ntfy_token = ?, telegram_enabled = ?, telegram_bot_token = ?, telegram_chat_id = ?, updated_at = ? WHERE id = 1",
    )
    .bind(if input.notify_on_error { 1 } else { 0 })
    .bind(if input.notify_on_recovery { 1 } else { 0 })
    .bind(if input.notify_on_switch { 1 } else { 0 })
    .bind(if input.webhook_enabled { 1 } else { 0 })
    .bind(input.webhook_url.trim())
    .bind(input.webhook_format.trim())
    .bind(webhook_secret)
    .bind(if input.ntfy_enabled { 1 } else { 0 })
    .bind(input.ntfy_url.trim())
    .bind(input.ntfy_topic.trim())
    .bind(ntfy_token)
    .bind(if input.telegram_enabled { 1 } else { 0 })
    .bind(telegram_bot_token)
    .bind(input.telegram_chat_id.trim())
    .bind(&now)
    .execute(pool)
    .await?;

    get_notification_config(pool).await
}

pub async fn insert_audit_log(
    pool: &SqlitePool,
    category: &str,
    level: &str,
    title: &str,
    details: Option<serde_json::Value>,
) -> Result<(), AppError> {
    let now = now_iso();
    let details_json = details.map(|v| v.to_string());
    sqlx::query(
        "INSERT INTO audit_logs (timestamp, category, level, title, details_json) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&now)
    .bind(category)
    .bind(level)
    .bind(title)
    .bind(details_json)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, FromRow)]
struct AuditLogRow {
    id: i64,
    timestamp: String,
    category: String,
    level: String,
    title: String,
    details_json: Option<String>,
}

pub async fn query_audit_logs(
    pool: &SqlitePool,
    category: Option<&str>,
    level: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<AuditLogsPageDto, AppError> {
    let mut count_qb: QueryBuilder<Sqlite> =
        QueryBuilder::new("SELECT COUNT(*) FROM audit_logs WHERE 1=1");
    if let Some(cat) = category.filter(|s| !s.is_empty()) {
        count_qb.push(" AND category = ").push_bind(cat);
    }
    if let Some(lvl) = level.filter(|s| !s.is_empty()) {
        count_qb.push(" AND level = ").push_bind(lvl);
    }
    let total: (i64,) = count_qb.build_query_as().fetch_one(pool).await?;

    let mut list_qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT id, timestamp, category, level, title, details_json FROM audit_logs WHERE 1=1",
    );
    if let Some(cat) = category.filter(|s| !s.is_empty()) {
        list_qb.push(" AND category = ").push_bind(cat);
    }
    if let Some(lvl) = level.filter(|s| !s.is_empty()) {
        list_qb.push(" AND level = ").push_bind(lvl);
    }
    list_qb
        .push(" ORDER BY id DESC LIMIT ")
        .push_bind(limit.clamp(1, 500))
        .push(" OFFSET ")
        .push_bind(offset.max(0));

    let rows: Vec<AuditLogRow> = list_qb.build_query_as().fetch_all(pool).await?;
    let items = rows
        .into_iter()
        .map(|r| AuditLogDto {
            id: r.id,
            timestamp: r.timestamp,
            category: r.category,
            level: r.level,
            title: r.title,
            details: r
                .details_json
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),
        })
        .collect();

    Ok(AuditLogsPageDto {
        items,
        total: total.0,
    })
}

pub async fn clear_audit_logs(pool: &SqlitePool) -> Result<(), AppError> {
    sqlx::query("DELETE FROM audit_logs").execute(pool).await?;
    Ok(())
}
