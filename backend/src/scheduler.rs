use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::json;
use sqlx::SqlitePool;
use tokio::sync::{broadcast, Mutex, Notify, RwLock};
use tracing::{error, info};

use crate::config::AppConfig;
use crate::db;
use crate::error::AppError;
use crate::goe_client::{self, WallboxPatch};
use crate::models::{
    DwoSetting, EffectiveTarget, FieldDeviation, LiveSnapshot, ManualControlRequest,
    PauseControlRequest, PauseStateDto, WallboxStatus,
};
use crate::notifications::{self, NotificationEvent};
use crate::resolver;

#[derive(Debug, Default)]
pub struct SchedulerRuntime {
    pub applied_sync_key: Option<String>,
    pub was_online: Option<bool>,
    pub last_error_msg: Option<String>,
    pub last_deviation_sig: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub pool: SqlitePool,
    pub http_client: reqwest::Client,
    pub snapshot: Arc<RwLock<LiveSnapshot>>,
    pub events_tx: broadcast::Sender<LiveSnapshot>,
    pub wake_notify: Arc<Notify>,
    pub runtime: Arc<Mutex<SchedulerRuntime>>,
    pub reconcile_lock: Arc<Mutex<()>>,
}

impl AppState {
    pub fn new(config: AppConfig, pool: SqlitePool, http_client: reqwest::Client) -> Self {
        let (events_tx, _) = broadcast::channel(64);
        Self {
            config,
            pool,
            http_client,
            snapshot: Arc::new(RwLock::new(LiveSnapshot::default())),
            events_tx,
            wake_notify: Arc::new(Notify::new()),
            runtime: Arc::new(Mutex::new(SchedulerRuntime::default())),
            reconcile_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn trigger_reconcile(&self) {
        self.wake_notify.notify_one();
    }
}

pub fn spawn_scheduler(state: AppState) {
    tokio::spawn(async move {
        info!("Wallbox-Scheduler gestartet");
        loop {
            if let Err(err) = reconcile_once(&state, false).await {
                error!("Fehler im Scheduler-Zyklus: {err}");
            }

            let poll_secs = db::get_settings(&state.pool)
                .await
                .map(|s| s.poll_interval_secs.clamp(5, 120) as u64)
                .unwrap_or(10);

            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(poll_secs)) => {}
                _ = state.wake_notify.notified() => {}
            }
        }
    });
}

fn clamp_amp_for_wallbox(amp: u8, max_ampere: u8, wallbox_ama: u8) -> u8 {
    let upper = max_ampere.min(wallbox_ama).max(6);
    amp.clamp(6, upper)
}

fn dwo_matches(actual_wh: Option<f64>, target: &DwoSetting) -> Option<bool> {
    match target {
        DwoSetting::Inherit => None,
        DwoSetting::Unlimited => Some(actual_wh.is_none()),
        DwoSetting::Limit { kwh } => {
            let expected_wh = (*kwh * 1000.0).round();
            Some(match actual_wh {
                Some(actual) => (actual - expected_wh).abs() < 1.0,
                None => false,
            })
        }
    }
}

fn compute_patch(
    status: &WallboxStatus,
    target: &EffectiveTarget,
    max_ampere: u8,
) -> WallboxPatch {
    let mut patch = WallboxPatch::default();

    if let Some(desired_amp) = target.amp {
        let clamped = clamp_amp_for_wallbox(desired_amp, max_ampere, status.ama);
        if status.amp != clamped {
            patch.amp = Some(clamped);
        }
    }

    if let Some(desired_psm) = target.psm {
        if status.psm != desired_psm {
            patch.psm = Some(desired_psm);
        }
    }

    if let Some(desired_frc) = target.frc {
        if status.frc != desired_frc {
            patch.frc = Some(desired_frc);
        }
    }

    if let Some(matches) = dwo_matches(status.dwo_wh, &target.dwo) {
        if !matches {
            patch.dwo = target.dwo.target_wh();
        }
    }

    patch
}

fn psm_label(psm: u8) -> &'static str {
    match psm {
        0 => "Auto",
        1 => "1-phasig",
        2 => "3-phasig",
        _ => "Unbekannt",
    }
}

fn frc_label(frc: u8) -> &'static str {
    match frc {
        0 => "Neutral",
        1 => "Gesperrt (Aus)",
        2 => "Erzwungen (Ein)",
        _ => "Unbekannt",
    }
}

pub fn compute_deviations(
    status: &WallboxStatus,
    target: &EffectiveTarget,
    max_ampere: u8,
) -> Vec<FieldDeviation> {
    let mut list = Vec::new();

    if let Some(desired_amp) = target.amp {
        let clamped = clamp_amp_for_wallbox(desired_amp, max_ampere, status.ama);
        if status.amp != clamped {
            list.push(FieldDeviation {
                field: "amp".to_string(),
                label: "Ladestrom".to_string(),
                expected: format!("{clamped} A"),
                actual: format!("{} A", status.amp),
            });
        }
    }

    if let Some(desired_psm) = target.psm {
        if status.psm != desired_psm {
            list.push(FieldDeviation {
                field: "psm".to_string(),
                label: "Phasenmodus".to_string(),
                expected: psm_label(desired_psm).to_string(),
                actual: psm_label(status.psm).to_string(),
            });
        }
    }

    if let Some(desired_frc) = target.frc {
        if status.frc != desired_frc {
            list.push(FieldDeviation {
                field: "frc".to_string(),
                label: "Freigabe".to_string(),
                expected: frc_label(desired_frc).to_string(),
                actual: frc_label(status.frc).to_string(),
            });
        }
    }

    if let Some(matches) = dwo_matches(status.dwo_wh, &target.dwo) {
        if !matches {
            let actual_str = match status.dwo_kwh {
                Some(k) => format!("{k:.2} kWh"),
                None => "Unbegrenzt".to_string(),
            };
            list.push(FieldDeviation {
                field: "dwo".to_string(),
                label: "kWh-Limit".to_string(),
                expected: target.dwo.format_label(),
                actual: actual_str,
            });
        }
    }

    list
}

async fn resolve_pause_state(
    pool: &SqlitePool,
    now_utc: DateTime<Utc>,
    current_sync_key: &str,
) -> Result<PauseStateDto, AppError> {
    let row = db::get_scheduler_state(pool).await?;

    if row.paused_indefinitely != 0 {
        return Ok(PauseStateDto {
            is_paused: true,
            mode: "indefinite".to_string(),
            paused_until: None,
            pause_until_next_change: false,
        });
    }

    if let Some(until_str) = row.paused_until.as_deref() {
        if let Ok(until_dt) = DateTime::parse_from_rfc3339(until_str) {
            if until_dt.with_timezone(&Utc) > now_utc {
                return Ok(PauseStateDto {
                    is_paused: true,
                    mode: "duration".to_string(),
                    paused_until: Some(until_str.to_string()),
                    pause_until_next_change: false,
                });
            } else {
                db::update_scheduler_state(pool, false, None, false, None).await?;
                let _ = db::insert_audit_log(
                    pool,
                    "schedule",
                    "info",
                    "Zeitplan-Pause automatisch beendet (Zeit abgelaufen)",
                    None,
                )
                .await;
            }
        }
    }

    if row.pause_until_next_change != 0 {
        if row.pause_baseline_sync_key.as_deref() == Some(current_sync_key) {
            return Ok(PauseStateDto {
                is_paused: true,
                mode: "next_change".to_string(),
                paused_until: None,
                pause_until_next_change: true,
            });
        } else {
            db::update_scheduler_state(pool, false, None, false, None).await?;
            let _ = db::insert_audit_log(
                pool,
                "schedule",
                "info",
                "Zeitplan-Pause durch Zeitplanwechsel automatisch beendet",
                None,
            )
            .await;
        }
    }

    Ok(PauseStateDto {
        is_paused: false,
        mode: "active".to_string(),
        paused_until: None,
        pause_until_next_change: false,
    })
}

async fn publish_snapshot(state: &AppState, snap: LiveSnapshot) {
    {
        let mut guard = state.snapshot.write().await;
        *guard = snap.clone();
    }
    let _ = state.events_tx.send(snap);
}

pub async fn reconcile_once(state: &AppState, force_sync: bool) -> Result<LiveSnapshot, AppError> {
    let _cycle_guard = state.reconcile_lock.lock().await;

    let settings = db::get_settings(&state.pool).await?;
    let fallback = db::get_fallback(&state.pool).await?;
    let weekly = db::list_weekly_schedules(&state.pool).await?;
    let one_off = db::list_one_off_schedules(&state.pool).await?;

    let now_utc = Utc::now();
    let tz = resolver::parse_timezone(&settings.timezone);
    let max_ampere = settings.max_ampere.clamp(6, 32) as u8;

    let effective = resolver::resolve_effective_target(now_utc, tz, &fallback, &weekly, &one_off);
    let next_transition_at = resolver::compute_next_transition(now_utc, tz, &weekly, &one_off)
        .map(|dt| dt.to_rfc3339_opts(SecondsFormat::Secs, true));

    let pause_state = resolve_pause_state(&state.pool, now_utc, &effective.sync_key).await?;

    let host = settings.wallbox_host.trim().to_string();
    if host.is_empty() {
        let snap = LiveSnapshot {
            wallbox_online: false,
            wallbox_configured: false,
            last_poll_at: None,
            last_error: None,
            wallbox: None,
            effective_target: effective,
            deviations: Vec::new(),
            pause_state,
            next_transition_at,
            wallbox_name: settings.wallbox_name,
            max_ampere,
            timezone: settings.timezone,
        };
        publish_snapshot(state, snap.clone()).await;
        return Ok(snap);
    }

    match goe_client::fetch_status(&state.http_client, &host).await {
        Err(err) => {
            let err_str = err.to_string();
            let should_notify = {
                let mut rt = state.runtime.lock().await;
                let changed = rt.was_online != Some(false)
                    || rt.last_error_msg.as_deref() != Some(err_str.as_str());
                rt.was_online = Some(false);
                rt.last_error_msg = Some(err_str.clone());
                rt.applied_sync_key = None;
                changed
            };

            if should_notify {
                let _ = db::insert_audit_log(
                    &state.pool,
                    "error",
                    "error",
                    "Wallbox nicht erreichbar",
                    Some(json!({ "host": host, "error": err_str })),
                )
                .await;
                notifications::send_event_notifications(
                    &state.http_client,
                    &state.pool,
                    NotificationEvent::Error,
                    "Wallbox nicht erreichbar",
                    &err_str,
                )
                .await;
            }

            let prev_poll = state.snapshot.read().await.last_poll_at.clone();
            let snap = LiveSnapshot {
                wallbox_online: false,
                wallbox_configured: true,
                last_poll_at: prev_poll,
                last_error: Some(err_str),
                wallbox: None,
                effective_target: effective,
                deviations: Vec::new(),
                pause_state,
                next_transition_at,
                wallbox_name: settings.wallbox_name,
                max_ampere,
                timezone: settings.timezone,
            };
            publish_snapshot(state, snap.clone()).await;
            Ok(snap)
        }
        Ok(mut status) => {
            let recovered = {
                let mut rt = state.runtime.lock().await;
                let was_offline = rt.was_online == Some(false);
                rt.was_online = Some(true);
                rt.last_error_msg = None;
                was_offline
            };

            if recovered {
                let _ = db::insert_audit_log(
                    &state.pool,
                    "system",
                    "info",
                    "Wallbox wieder erreichbar",
                    Some(json!({ "host": host })),
                )
                .await;
                notifications::send_event_notifications(
                    &state.http_client,
                    &state.pool,
                    NotificationEvent::Recovery,
                    "Wallbox wieder erreichbar",
                    &format!("Verbindung zu {} ({}) wiederhergestellt.", settings.wallbox_name, host),
                )
                .await;
            }

            let needs_sync = {
                let rt = state.runtime.lock().await;
                !pause_state.is_paused
                    && (force_sync || rt.applied_sync_key.as_deref() != Some(&effective.sync_key))
            };

            let mut sync_error: Option<String> = None;

            if needs_sync {
                let patch = compute_patch(&status, &effective, max_ampere);
                if patch.is_empty() {
                    let mut rt = state.runtime.lock().await;
                    rt.applied_sync_key = Some(effective.sync_key.clone());
                    rt.last_deviation_sig = None;
                } else {
                    match goe_client::apply_params(&state.http_client, &host, &patch).await {
                        Ok(()) => {
                            if let Ok(updated) = goe_client::fetch_status(&state.http_client, &host).await {
                                status = updated;
                            }
                            {
                                let mut rt = state.runtime.lock().await;
                                rt.applied_sync_key = Some(effective.sync_key.clone());
                                rt.last_deviation_sig = None;
                            }
                            let rules_names: Vec<String> = effective
                                .active_rules
                                .iter()
                                .map(|r| r.name.clone())
                                .collect();
                            let details = json!({
                                "applied": {
                                    "amp": patch.amp,
                                    "psm": patch.psm,
                                    "frc": patch.frc,
                                    "dwo_wh": patch.dwo,
                                },
                                "active_rules": rules_names,
                            });
                            let _ = db::insert_audit_log(
                                &state.pool,
                                "schedule",
                                "info",
                                "Zeitplan-Sollwerte auf Wallbox angewendet",
                                Some(details),
                            )
                            .await;
                            let summary = format!(
                                "Aktive Regeln: {} | Strom: {} | Phasen: {} | Freigabe: {} | Limit: {}",
                                if rules_names.is_empty() {
                                    "Standardprofil".to_string()
                                } else {
                                    rules_names.join(", ")
                                },
                                effective.amp.map(|a| format!("{a} A")).unwrap_or_else(|| "–".into()),
                                effective.psm.map(psm_label).unwrap_or("–"),
                                effective.frc.map(frc_label).unwrap_or("–"),
                                effective.dwo.format_label(),
                            );
                            notifications::send_event_notifications(
                                &state.http_client,
                                &state.pool,
                                NotificationEvent::Switch,
                                "Wallbox-Zeitplan geschaltet",
                                &summary,
                            )
                            .await;
                        }
                        Err(err) => {
                            let err_str = err.to_string();
                            sync_error = Some(err_str.clone());
                            let should_log = {
                                let mut rt = state.runtime.lock().await;
                                let changed = rt.last_error_msg.as_deref() != Some(err_str.as_str());
                                rt.last_error_msg = Some(err_str.clone());
                                changed
                            };
                            if should_log {
                                let _ = db::insert_audit_log(
                                    &state.pool,
                                    "error",
                                    "error",
                                    "Zeitplan-Werte konnten nicht gesendet werden",
                                    Some(json!({ "error": err_str })),
                                )
                                .await;
                                notifications::send_event_notifications(
                                    &state.http_client,
                                    &state.pool,
                                    NotificationEvent::Error,
                                    "Fehler beim Schalten der Wallbox",
                                    &err_str,
                                )
                                .await;
                            }
                        }
                    }
                }
            }

            let deviations = compute_deviations(&status, &effective, max_ampere);
            if !deviations.is_empty() && !pause_state.is_paused {
                let is_synced = {
                    let rt = state.runtime.lock().await;
                    rt.applied_sync_key.as_deref() == Some(&effective.sync_key)
                };
                if is_synced {
                    let sig = serde_json::to_string(&deviations).unwrap_or_default();
                    let log_dev = {
                        let mut rt = state.runtime.lock().await;
                        if rt.last_deviation_sig.as_deref() != Some(sig.as_str()) {
                            rt.last_deviation_sig = Some(sig);
                            true
                        } else {
                            false
                        }
                    };
                    if log_dev {
                        let _ = db::insert_audit_log(
                            &state.pool,
                            "deviation",
                            "warn",
                            "Abweichung zwischen Wallbox und aktivem Zeitplan erkannt",
                            Some(json!({ "deviations": deviations })),
                        )
                        .await;
                    }
                }
            } else if deviations.is_empty() {
                let mut rt = state.runtime.lock().await;
                rt.last_deviation_sig = None;
            }

            let snap = LiveSnapshot {
                wallbox_online: true,
                wallbox_configured: true,
                last_poll_at: Some(db::now_iso()),
                last_error: sync_error,
                wallbox: Some(status),
                effective_target: effective,
                deviations,
                pause_state,
                next_transition_at,
                wallbox_name: settings.wallbox_name,
                max_ampere,
                timezone: settings.timezone,
            };
            publish_snapshot(state, snap.clone()).await;
            Ok(snap)
        }
    }
}

pub async fn apply_manual_control(
    state: &AppState,
    req: ManualControlRequest,
) -> Result<LiveSnapshot, AppError> {
    req.dwo.validate().map_err(AppError::BadRequest)?;
    let settings = db::get_settings(&state.pool).await?;
    let max_ampere = settings.max_ampere.clamp(6, 32) as u8;

    if let Some(amp) = req.amp {
        if !(6..=max_ampere).contains(&amp) {
            return Err(AppError::BadRequest(format!(
                "Ladestrom muss zwischen 6 und {max_ampere} A liegen"
            )));
        }
    }
    if let Some(psm) = req.psm {
        if psm > 2 {
            return Err(AppError::BadRequest("Ungültiger Phasenmodus (0..2)".to_string()));
        }
    }
    if let Some(frc) = req.frc {
        if frc > 2 {
            return Err(AppError::BadRequest("Ungültiger Freigabe-Status (0..2)".to_string()));
        }
    }

    let patch = WallboxPatch {
        amp: req.amp,
        psm: req.psm,
        frc: req.frc,
        dwo: req.dwo.target_wh(),
    };
    if patch.is_empty() {
        return Err(AppError::BadRequest(
            "Mindestens ein Parameter muss angegeben werden".to_string(),
        ));
    }

    let host = settings.wallbox_host.trim().to_string();
    if host.is_empty() {
        return Err(AppError::BadRequest(
            "Bitte zuerst die Wallbox-IP in den Einstellungen hinterlegen".to_string(),
        ));
    }

    {
        let _guard = state.reconcile_lock.lock().await;
        goe_client::apply_params(&state.http_client, &host, &patch).await?;

        let _ = db::insert_audit_log(
            &state.pool,
            "manual",
            "info",
            "Manuelle Werte an Wallbox gesendet",
            Some(json!({
                "amp": patch.amp,
                "psm": patch.psm,
                "frc": patch.frc,
                "dwo": req.dwo,
            })),
        )
        .await;
    }

    // Snapshot sofort aktualisieren (ohne applied_sync_key zu löschen, damit manuelle Änderungen bis zum nächsten Wechsel erhalten bleiben)
    reconcile_once(state, false).await
}

pub async fn force_apply_schedule(state: &AppState) -> Result<LiveSnapshot, AppError> {
    db::update_scheduler_state(&state.pool, false, None, false, None).await?;
    {
        let mut rt = state.runtime.lock().await;
        rt.applied_sync_key = None;
        rt.last_deviation_sig = None;
    }
    reconcile_once(state, true).await
}

pub async fn set_pause_mode(
    state: &AppState,
    req: PauseControlRequest,
) -> Result<LiveSnapshot, AppError> {
    let settings = db::get_settings(&state.pool).await?;
    let fallback = db::get_fallback(&state.pool).await?;
    let weekly = db::list_weekly_schedules(&state.pool).await?;
    let one_off = db::list_one_off_schedules(&state.pool).await?;
    let tz = resolver::parse_timezone(&settings.timezone);
    let current = resolver::resolve_effective_target(Utc::now(), tz, &fallback, &weekly, &one_off);

    match req.mode.as_str() {
        "resume" => {
            db::update_scheduler_state(&state.pool, false, None, false, None).await?;
            let _ = db::insert_audit_log(
                &state.pool,
                "schedule",
                "info",
                "Zeitplan-Automatik fortgesetzt",
                None,
            )
            .await;
        }
        "next_change" => {
            db::update_scheduler_state(
                &state.pool,
                false,
                None,
                true,
                Some(current.sync_key.clone()),
            )
            .await?;
            let _ = db::insert_audit_log(
                &state.pool,
                "schedule",
                "info",
                "Zeitplan-Automatik bis zum nächsten Wechsel pausiert",
                None,
            )
            .await;
        }
        "duration" => {
            let minutes = req.minutes.unwrap_or(60).clamp(5, 10080);
            let until = (Utc::now() + chrono::Duration::minutes(minutes))
                .to_rfc3339_opts(SecondsFormat::Secs, true);
            db::update_scheduler_state(&state.pool, false, Some(until.clone()), false, None).await?;
            let _ = db::insert_audit_log(
                &state.pool,
                "schedule",
                "info",
                &format!("Zeitplan-Automatik für {minutes} Minuten pausiert"),
                Some(json!({ "paused_until": until })),
            )
            .await;
        }
        "indefinite" => {
            db::update_scheduler_state(&state.pool, true, None, false, None).await?;
            let _ = db::insert_audit_log(
                &state.pool,
                "schedule",
                "info",
                "Zeitplan-Automatik unbefristet pausiert",
                None,
            )
            .await;
        }
        other => {
            return Err(AppError::BadRequest(format!(
                "Unbekannter Pause-Modus: {other}"
            )));
        }
    }

    reconcile_once(state, false).await
}
