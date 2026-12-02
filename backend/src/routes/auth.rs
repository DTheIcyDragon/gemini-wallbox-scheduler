use axum::extract::State;
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

use crate::auth::{
    build_clear_cookie_header, build_set_cookie_header, create_session_token, extract_cookie,
    hash_password, is_auth_active, verify_password, verify_session_token, SESSION_COOKIE_NAME,
};
use crate::db;
use crate::error::AppError;
use crate::models::{AuthStatusDto, LoginRequest, UpdatePasswordRequest};
use crate::scheduler::AppState;

pub async fn get_auth_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AuthStatusDto>, AppError> {
    let settings = db::get_settings(&state.pool).await?;
    let auth_required = is_auth_active(&state.config.auth_password_env, &settings);
    let authenticated = if !auth_required {
        true
    } else {
        extract_cookie(&headers, SESSION_COOKIE_NAME)
            .is_some_and(|tok| verify_session_token(&tok, &settings.session_secret))
    };

    Ok(Json(AuthStatusDto {
        auth_required,
        authenticated,
        enforced_by_env: state.config.auth_password_env.is_some(),
    }))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let settings = db::get_settings(&state.pool).await?;
    if !is_auth_active(&state.config.auth_password_env, &settings) {
        return Ok((StatusCode::OK, Json(json!({ "ok": true }))).into_response());
    }

    if !verify_password(&req.password, &state.config.auth_password_env, &settings) {
        return Err(AppError::Unauthorized(
            "Ungültiges Passwort".to_string(),
        ));
    }

    let token = create_session_token(&settings.session_secret)?;
    let cookie = build_set_cookie_header(&token);

    let mut resp = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    resp.headers_mut().insert(
        SET_COOKIE,
        HeaderValue::from_str(&cookie)
            .map_err(|e| AppError::Internal(format!("Cookie-Header-Fehler: {e}")))?,
    );
    Ok(resp)
}

pub async fn logout() -> Result<Response, AppError> {
    let cookie = build_clear_cookie_header();
    let mut resp = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    resp.headers_mut().insert(
        SET_COOKIE,
        HeaderValue::from_str(&cookie)
            .map_err(|e| AppError::Internal(format!("Cookie-Header-Fehler: {e}")))?,
    );
    Ok(resp)
}

pub async fn update_password(
    State(state): State<AppState>,
    Json(req): Json<UpdatePasswordRequest>,
) -> Result<Json<AuthStatusDto>, AppError> {
    if state.config.auth_password_env.is_some() {
        return Err(AppError::BadRequest(
            "Passwortschutz wird über die Umgebungsvariable WALLBOX_AUTH_PASSWORD gesteuert"
                .to_string(),
        ));
    }

    let existing = db::get_settings(&state.pool).await?;
    let new_hash = if req.enabled {
        match req.password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(pw) => Some(hash_password(pw)?),
            None => match existing.auth_password_hash {
                Some(h) => Some(h),
                None => {
                    return Err(AppError::BadRequest(
                        "Bitte ein Passwort mit mindestens 4 Zeichen angeben".to_string(),
                    ))
                }
            },
        }
    } else {
        None
    };

    db::update_auth_settings(&state.pool, req.enabled, new_hash).await?;
    let _ = db::insert_audit_log(
        &state.pool,
        "system",
        "info",
        if req.enabled {
            "Zugriffsschutz aktiviert bzw. Passwort aktualisiert"
        } else {
            "Zugriffsschutz deaktiviert"
        },
        None,
    )
    .await;

    Ok(Json(AuthStatusDto {
        auth_required: req.enabled,
        authenticated: true,
        enforced_by_env: false,
    }))
}
