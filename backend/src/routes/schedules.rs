use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::DateTime;
use serde_json::json;

use crate::db;
use crate::error::AppError;
use crate::models::{
    DwoSetting, FallbackProfileDto, OneOffScheduleDto, OneOffScheduleInput, UpdateFallbackRequest,
    WeeklyScheduleDto, WeeklyScheduleInput,
};
use crate::scheduler::AppState;

fn validate_common_fields(
    amp: Option<u8>,
    psm: Option<u8>,
    frc: Option<u8>,
    dwo: &DwoSetting,
) -> Result<(), AppError> {
    if let Some(a) = amp {
        if !(6..=32).contains(&a) {
            return Err(AppError::BadRequest(
                "Ladestrom muss zwischen 6 und 32 A liegen".to_string(),
            ));
        }
    }
    if let Some(p) = psm {
        if p > 2 {
            return Err(AppError::BadRequest(
                "Phasenmodus muss 0 (Auto), 1 (1-phasig) oder 2 (3-phasig) sein".to_string(),
            ));
        }
    }
    if let Some(f) = frc {
        if f > 2 {
            return Err(AppError::BadRequest(
                "Freigabe-Status muss 0 (Neutral), 1 (Sperren) oder 2 (Erzwingen) sein"
                    .to_string(),
            ));
        }
    }
    dwo.validate().map_err(AppError::BadRequest)?;
    Ok(())
}

fn validate_weekly_input(input: &WeeklyScheduleInput) -> Result<(), AppError> {
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Bitte einen Namen für den Wochenplan eingeben".to_string(),
        ));
    }
    if input.days_mask < 1 || input.days_mask > 127 {
        return Err(AppError::BadRequest(
            "Mindestens einen Wochentag auswählen".to_string(),
        ));
    }
    if !(0..=1439).contains(&input.start_minute) || !(1..=1440).contains(&input.end_minute) {
        return Err(AppError::BadRequest(
            "Ungültige Start- oder Endzeit".to_string(),
        ));
    }
    if input.start_minute == input.end_minute {
        return Err(AppError::BadRequest(
            "Startzeit und Endzeit dürfen nicht identisch sein".to_string(),
        ));
    }
    validate_common_fields(input.amp, input.psm, input.frc, &input.dwo)?;
    if input.amp.is_none()
        && input.psm.is_none()
        && input.frc.is_none()
        && input.dwo == DwoSetting::Inherit
    {
        return Err(AppError::BadRequest(
            "Mindestens ein Parameter (Strom, Phasen, Freigabe oder kWh-Limit) muss festgelegt werden"
                .to_string(),
        ));
    }
    Ok(())
}

fn validate_one_off_input(input: &OneOffScheduleInput) -> Result<(), AppError> {
    if input.name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Bitte einen Namen für den Einmal-Termin eingeben".to_string(),
        ));
    }
    let start = DateTime::parse_from_rfc3339(input.start_at.trim()).map_err(|_| {
        AppError::BadRequest("Ungültiges Start-Datum (RFC3339 erwartet)".to_string())
    })?;
    let end = DateTime::parse_from_rfc3339(input.end_at.trim()).map_err(|_| {
        AppError::BadRequest("Ungültiges End-Datum (RFC3339 erwartet)".to_string())
    })?;
    if end <= start {
        return Err(AppError::BadRequest(
            "Endzeitpunkt muss nach dem Startzeitpunkt liegen".to_string(),
        ));
    }
    validate_common_fields(input.amp, input.psm, input.frc, &input.dwo)?;
    if input.amp.is_none()
        && input.psm.is_none()
        && input.frc.is_none()
        && input.dwo == DwoSetting::Inherit
    {
        return Err(AppError::BadRequest(
            "Mindestens ein Parameter (Strom, Phasen, Freigabe oder kWh-Limit) muss festgelegt werden"
                .to_string(),
        ));
    }
    Ok(())
}

pub async fn get_fallback(State(state): State<AppState>) -> Result<Json<FallbackProfileDto>, AppError> {
    let dto = db::get_fallback(&state.pool).await?;
    Ok(Json(dto))
}

pub async fn update_fallback(
    State(state): State<AppState>,
    Json(req): Json<UpdateFallbackRequest>,
) -> Result<Json<FallbackProfileDto>, AppError> {
    validate_common_fields(req.amp, req.psm, req.frc, &req.dwo)?;
    let dto = db::update_fallback(&state.pool, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        "Standardprofil aktualisiert",
        Some(json!({ "amp": dto.amp, "psm": dto.psm, "frc": dto.frc, "dwo": dto.dwo })),
    )
    .await;
    state.trigger_reconcile();
    Ok(Json(dto))
}

pub async fn list_weekly(
    State(state): State<AppState>,
) -> Result<Json<Vec<WeeklyScheduleDto>>, AppError> {
    let items = db::list_weekly_schedules(&state.pool).await?;
    Ok(Json(items))
}

pub async fn create_weekly(
    State(state): State<AppState>,
    Json(req): Json<WeeklyScheduleInput>,
) -> Result<(StatusCode, Json<WeeklyScheduleDto>), AppError> {
    validate_weekly_input(&req)?;
    let created = db::create_weekly_schedule(&state.pool, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        &format!("Wochenplan „{}“ angelegt", created.name),
        Some(json!({ "id": created.id })),
    )
    .await;
    state.trigger_reconcile();
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_weekly(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<WeeklyScheduleInput>,
) -> Result<Json<WeeklyScheduleDto>, AppError> {
    validate_weekly_input(&req)?;
    let updated = db::update_weekly_schedule(&state.pool, id, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        &format!("Wochenplan „{}“ aktualisiert", updated.name),
        Some(json!({ "id": updated.id })),
    )
    .await;
    state.trigger_reconcile();
    Ok(Json(updated))
}

pub async fn delete_weekly(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    db::delete_weekly_schedule(&state.pool, id).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        &format!("Wochenplan #{id} gelöscht"),
        None,
    )
    .await;
    state.trigger_reconcile();
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_one_off(
    State(state): State<AppState>,
) -> Result<Json<Vec<OneOffScheduleDto>>, AppError> {
    let items = db::list_one_off_schedules(&state.pool).await?;
    Ok(Json(items))
}

pub async fn create_one_off(
    State(state): State<AppState>,
    Json(req): Json<OneOffScheduleInput>,
) -> Result<(StatusCode, Json<OneOffScheduleDto>), AppError> {
    validate_one_off_input(&req)?;
    let created = db::create_one_off_schedule(&state.pool, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        &format!("Einmal-Termin „{}“ angelegt", created.name),
        Some(json!({ "id": created.id })),
    )
    .await;
    state.trigger_reconcile();
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_one_off(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<OneOffScheduleInput>,
) -> Result<Json<OneOffScheduleDto>, AppError> {
    validate_one_off_input(&req)?;
    let updated = db::update_one_off_schedule(&state.pool, id, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        &format!("Einmal-Termin „{}“ aktualisiert", updated.name),
        Some(json!({ "id": updated.id })),
    )
    .await;
    state.trigger_reconcile();
    Ok(Json(updated))
}

pub async fn delete_one_off(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    db::delete_one_off_schedule(&state.pool, id).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        &format!("Einmal-Termin #{id} gelöscht"),
        None,
    )
    .await;
    state.trigger_reconcile();
    Ok(StatusCode::NO_CONTENT)
}
