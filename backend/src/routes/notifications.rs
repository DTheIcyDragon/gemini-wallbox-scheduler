use axum::extract::State;
use axum::Json;

use crate::db;
use crate::error::AppError;
use crate::models::{
    NotificationConfigDto, TestNotificationRequest, UpdateNotificationConfigRequest,
};
use crate::notifications::{self, ChannelTestResult};
use crate::scheduler::AppState;

pub async fn get_notifications(
    State(state): State<AppState>,
) -> Result<Json<NotificationConfigDto>, AppError> {
    let row = db::get_notification_config(&state.pool).await?;
    Ok(Json(row.into()))
}

pub async fn update_notifications(
    State(state): State<AppState>,
    Json(req): Json<UpdateNotificationConfigRequest>,
) -> Result<Json<NotificationConfigDto>, AppError> {
    if !matches!(req.webhook_format.as_str(), "generic" | "discord" | "slack") {
        return Err(AppError::BadRequest(
            "Webhook-Format muss 'generic', 'discord' oder 'slack' sein".to_string(),
        ));
    }
    if req.webhook_enabled && req.webhook_url.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Bitte eine Webhook-URL angeben".to_string(),
        ));
    }
    if req.ntfy_enabled && req.ntfy_topic.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Bitte ein ntfy-Topic angeben".to_string(),
        ));
    }

    let updated = db::update_notification_config(&state.pool, &req).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "notification",
        "info",
        "Benachrichtigungs-Einstellungen gespeichert",
        None,
    )
    .await;

    Ok(Json(updated.into()))
}

pub async fn test_notifications(
    State(state): State<AppState>,
    Json(req): Json<TestNotificationRequest>,
) -> Result<Json<Vec<ChannelTestResult>>, AppError> {
    let cfg = db::get_notification_config(&state.pool).await?;
    let results =
        notifications::send_test_notifications(&state.http_client, &cfg, req.channel.as_deref())
            .await;
    Ok(Json(results))
}
