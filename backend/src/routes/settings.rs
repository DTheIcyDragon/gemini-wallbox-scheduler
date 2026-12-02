use axum::extract::State;
use axum::Json;
use chrono_tz::Tz;
use serde_json::json;

use crate::db;
use crate::error::AppError;
use crate::goe_client;
use crate::models::{SettingsDto, TestWallboxRequest, UpdateSettingsRequest, WallboxStatus};
use crate::scheduler::AppState;

pub async fn get_settings(State(state): State<AppState>) -> Result<Json<SettingsDto>, AppError> {
    let row = db::get_settings(&state.pool).await?;
    Ok(Json(row.into_dto(state.config.auth_password_env.is_some())))
}

pub async fn update_settings(
    State(state): State<AppState>,
    Json(req): Json<UpdateSettingsRequest>,
) -> Result<Json<SettingsDto>, AppError> {
    if req.wallbox_name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Wallbox-Name darf nicht leer sein".to_string(),
        ));
    }
    if !(6..=32).contains(&req.max_ampere) {
        return Err(AppError::BadRequest(
            "Max. Ladestrom muss zwischen 6 und 32 A liegen".to_string(),
        ));
    }
    if !(5..=120).contains(&req.poll_interval_secs) {
        return Err(AppError::BadRequest(
            "Abfrage-Intervall muss zwischen 5 und 120 Sekunden liegen".to_string(),
        ));
    }
    if req.timezone.trim().parse::<Tz>().is_err() {
        return Err(AppError::BadRequest(format!(
            "Unbekannte Zeitzone: {}",
            req.timezone
        )));
    }

    if !req.wallbox_host.trim().is_empty() {
        goe_client::normalize_base_url(&req.wallbox_host)?;
    }

    let updated = db::update_settings(&state.pool, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        "Einstellungen gespeichert",
        Some(json!({
            "wallbox_host": updated.wallbox_host,
            "wallbox_name": updated.wallbox_name,
            "max_ampere": updated.max_ampere,
            "poll_interval_secs": updated.poll_interval_secs,
            "timezone": updated.timezone,
        })),
    )
    .await;

    {
        let mut rt = state.runtime.lock().await;
        rt.applied_sync_key = None;
    }
    state.trigger_reconcile();

    Ok(Json(updated.into_dto(state.config.auth_password_env.is_some())))
}

pub async fn test_wallbox(
    State(state): State<AppState>,
    Json(req): Json<TestWallboxRequest>,
) -> Result<Json<WallboxStatus>, AppError> {
    let host = match req.wallbox_host.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(h) => h.to_string(),
        None => db::get_settings(&state.pool).await?.wallbox_host,
    };

    let status = goe_client::fetch_status(&state.http_client, &host).await?;
    Ok(Json(status))
}
