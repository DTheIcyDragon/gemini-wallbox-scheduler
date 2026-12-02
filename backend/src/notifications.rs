use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::Serialize;
use serde_json::json;
use sha2::Sha256;
use sqlx::SqlitePool;
use tracing::warn;

use crate::db::{self, NotificationConfigRow};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy)]
pub enum NotificationEvent {
    Error,
    Recovery,
    Switch,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelTestResult {
    pub channel: String,
    pub ok: bool,
    pub message: String,
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub async fn send_event_notifications(
    client: &Client,
    pool: &SqlitePool,
    event: NotificationEvent,
    title: &str,
    body: &str,
) {
    let Ok(cfg) = db::get_notification_config(pool).await else {
        return;
    };

    let should_send = match event {
        NotificationEvent::Error => cfg.notify_on_error != 0,
        NotificationEvent::Recovery => cfg.notify_on_recovery != 0,
        NotificationEvent::Switch => cfg.notify_on_switch != 0,
    };
    if !should_send {
        return;
    }

    let priority = match event {
        NotificationEvent::Error => "high",
        NotificationEvent::Recovery | NotificationEvent::Switch => "default",
    };
    let tag = match event {
        NotificationEvent::Error => "warning",
        NotificationEvent::Recovery => "white_check_mark",
        NotificationEvent::Switch => "zap",
    };

    if cfg.webhook_enabled != 0 && !cfg.webhook_url.trim().is_empty() {
        if let Err(err) = send_webhook(client, &cfg, title, body).await {
            warn!("Webhook-Benachrichtigung fehlgeschlagen: {err}");
            let _ = db::insert_audit_log(
                pool,
                "notification",
                "error",
                "Webhook-Benachrichtigung fehlgeschlagen",
                Some(json!({ "error": err })),
            )
            .await;
        }
    }

    if cfg.ntfy_enabled != 0 && !cfg.ntfy_topic.trim().is_empty() {
        if let Err(err) = send_ntfy(client, &cfg, title, body, priority, tag).await {
            warn!("ntfy-Benachrichtigung fehlgeschlagen: {err}");
            let _ = db::insert_audit_log(
                pool,
                "notification",
                "error",
                "ntfy-Benachrichtigung fehlgeschlagen",
                Some(json!({ "error": err })),
            )
            .await;
        }
    }

    if cfg.telegram_enabled != 0
        && !cfg.telegram_bot_token.trim().is_empty()
        && !cfg.telegram_chat_id.trim().is_empty()
    {
        if let Err(err) = send_telegram(client, &cfg, title, body).await {
            warn!("Telegram-Benachrichtigung fehlgeschlagen: {err}");
            let _ = db::insert_audit_log(
                pool,
                "notification",
                "error",
                "Telegram-Benachrichtigung fehlgeschlagen",
                Some(json!({ "error": err })),
            )
            .await;
        }
    }
}

pub async fn send_test_notifications(
    client: &Client,
    cfg: &NotificationConfigRow,
    channel: Option<&str>,
) -> Vec<ChannelTestResult> {
    let title = "Wallbox Zeitplan – Testbenachrichtigung";
    let body = "Dies ist eine Testmeldung deiner go-eCharger Gemini Zeitplan-Steuerung.";
    let mut results = Vec::new();

    let want_webhook = channel == Some("webhook") || (channel.is_none() && cfg.webhook_enabled != 0);
    let want_ntfy = channel == Some("ntfy") || (channel.is_none() && cfg.ntfy_enabled != 0);
    let want_telegram =
        channel == Some("telegram") || (channel.is_none() && cfg.telegram_enabled != 0);

    if want_webhook {
        let res = if cfg.webhook_url.trim().is_empty() {
            Err("Keine Webhook-URL eingetragen".to_string())
        } else {
            send_webhook(client, cfg, title, body).await
        };
        results.push(match res {
            Ok(()) => ChannelTestResult {
                channel: "webhook".to_string(),
                ok: true,
                message: "Webhook erfolgreich gesendet".to_string(),
            },
            Err(e) => ChannelTestResult {
                channel: "webhook".to_string(),
                ok: false,
                message: e,
            },
        });
    }

    if want_ntfy {
        let res = if cfg.ntfy_topic.trim().is_empty() {
            Err("Kein ntfy-Topic eingetragen".to_string())
        } else {
            send_ntfy(client, cfg, title, body, "default", "zap").await
        };
        results.push(match res {
            Ok(()) => ChannelTestResult {
                channel: "ntfy".to_string(),
                ok: true,
                message: "ntfy-Nachricht erfolgreich gesendet".to_string(),
            },
            Err(e) => ChannelTestResult {
                channel: "ntfy".to_string(),
                ok: false,
                message: e,
            },
        });
    }

    if want_telegram {
        let res = if cfg.telegram_bot_token.trim().is_empty() || cfg.telegram_chat_id.trim().is_empty() {
            Err("Telegram Bot-Token oder Chat-ID fehlt".to_string())
        } else {
            send_telegram(client, cfg, title, body).await
        };
        results.push(match res {
            Ok(()) => ChannelTestResult {
                channel: "telegram".to_string(),
                ok: true,
                message: "Telegram-Nachricht erfolgreich gesendet".to_string(),
            },
            Err(e) => ChannelTestResult {
                channel: "telegram".to_string(),
                ok: false,
                message: e,
            },
        });
    }

    if results.is_empty() {
        results.push(ChannelTestResult {
            channel: "none".to_string(),
            ok: false,
            message: "Kein Benachrichtigungskanal aktiviert".to_string(),
        });
    }

    results
}

async fn send_webhook(
    client: &Client,
    cfg: &NotificationConfigRow,
    title: &str,
    body: &str,
) -> Result<(), String> {
    let payload = match cfg.webhook_format.as_str() {
        "discord" => json!({
            "content": format!("**{title}**\n{body}")
        }),
        "slack" => json!({
            "text": format!("*{title}*\n{body}")
        }),
        _ => json!({
            "title": title,
            "message": body,
            "timestamp": db::now_iso(),
        }),
    };

    let payload_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let mut req = client
        .post(cfg.webhook_url.trim())
        .header("Content-Type", "application/json");

    if !cfg.webhook_secret.is_empty() {
        req = req.header("X-Webhook-Secret", cfg.webhook_secret.as_str());
        if let Ok(mut mac) = HmacSha256::new_from_slice(cfg.webhook_secret.as_bytes()) {
            mac.update(&payload_bytes);
            let sig = hex::encode(mac.finalize().into_bytes());
            req = req.header("X-Signature-256", format!("sha256={sig}"));
        }
    }

    let resp = req
        .body(payload_bytes)
        .send()
        .await
        .map_err(|e| format!("HTTP-Fehler: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Server antwortete mit HTTP {}", resp.status()));
    }
    Ok(())
}

async fn send_ntfy(
    client: &Client,
    cfg: &NotificationConfigRow,
    title: &str,
    body: &str,
    priority: &str,
    tag: &str,
) -> Result<(), String> {
    let base = cfg.ntfy_url.trim().trim_end_matches('/');
    let base = if base.is_empty() { "https://ntfy.sh" } else { base };
    let topic = cfg.ntfy_topic.trim().trim_start_matches('/');
    let url = format!("{base}/{topic}");

    let mut req = client
        .post(&url)
        .header("Title", title)
        .header("Priority", priority)
        .header("Tags", tag)
        .body(body.to_string());

    if !cfg.ntfy_token.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", cfg.ntfy_token.trim()));
    }

    let resp = req.send().await.map_err(|e| format!("HTTP-Fehler: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("ntfy antwortete mit HTTP {}", resp.status()));
    }
    Ok(())
}

async fn send_telegram(
    client: &Client,
    cfg: &NotificationConfigRow,
    title: &str,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "https://api.telegram.org/bot{}/sendMessage",
        cfg.telegram_bot_token.trim()
    );
    let text = format!("<b>{}</b>\n{}", escape_html(title), escape_html(body));

    let resp = client
        .post(&url)
        .json(&json!({
            "chat_id": cfg.telegram_chat_id.trim(),
            "text": text,
            "parse_mode": "HTML",
        }))
        .send()
        .await
        .map_err(|e| format!("HTTP-Fehler: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(format!("Telegram antwortete mit HTTP {status}: {err_body}"));
    }
    Ok(())
}
