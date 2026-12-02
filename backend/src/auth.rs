use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::COOKIE;
use axum::http::{HeaderMap, Request};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::db::{self, SettingsRow};
use crate::error::AppError;
use crate::scheduler::AppState;

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE_NAME: &str = "wallbox_session";
const SESSION_DURATION_SECS: i64 = 30 * 24 * 3600;

pub fn is_auth_active(env_password: &Option<String>, settings: &SettingsRow) -> bool {
    env_password.is_some() || (settings.auth_enabled != 0 && settings.auth_password_hash.is_some())
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    if password.trim().len() < 4 {
        return Err(AppError::BadRequest(
            "Passwort muss mindestens 4 Zeichen lang sein".to_string(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(format!("Passwort-Hashing fehlgeschlagen: {e}")))?
        .to_string();
    Ok(hash)
}

pub fn verify_password(
    password: &str,
    env_password: &Option<String>,
    settings: &SettingsRow,
) -> bool {
    if let Some(expected) = env_password {
        return password.as_bytes().ct_eq(expected.as_bytes()).into();
    }
    let Some(hash) = settings.auth_password_hash.as_deref() else {
        return false;
    };
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn create_session_token(secret: &str) -> Result<String, AppError> {
    let exp = Utc::now().timestamp() + SESSION_DURATION_SECS;
    let payload = exp.to_string();
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("HMAC-Initialisierung fehlgeschlagen: {e}")))?;
    mac.update(payload.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    Ok(format!("{payload}.{sig}"))
}

pub fn verify_session_token(token: &str, secret: &str) -> bool {
    let Some((exp_str, sig_hex)) = token.split_once('.') else {
        return false;
    };
    let Ok(exp) = exp_str.parse::<i64>() else {
        return false;
    };
    if exp <= Utc::now().timestamp() {
        return false;
    }
    let Ok(sig_bytes) = hex::decode(sig_hex) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(exp_str.as_bytes());
    mac.verify_slice(&sig_bytes).is_ok()
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie_header = headers.get(COOKIE)?.to_str().ok()?;
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

pub fn build_set_cookie_header(token: &str) -> String {
    format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_DURATION_SECS}"
    )
}

pub fn build_clear_cookie_header() -> String {
    format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let api_path = path.strip_prefix("/api").unwrap_or(path);
    if api_path == "/health"
        || api_path == "/auth/status"
        || api_path == "/auth/login"
        || api_path == "/auth/logout"
    {
        return next.run(req).await;
    }

    let settings = match db::get_settings(&state.pool).await {
        Ok(s) => s,
        Err(e) => return e.into_response(),
    };

    if !is_auth_active(&state.config.auth_password_env, &settings) {
        return next.run(req).await;
    }

    let valid = extract_cookie(req.headers(), SESSION_COOKIE_NAME)
        .is_some_and(|tok| verify_session_token(&tok, &settings.session_secret));

    if !valid {
        return AppError::Unauthorized("Anmeldung erforderlich".to_string()).into_response();
    }

    next.run(req).await
}
