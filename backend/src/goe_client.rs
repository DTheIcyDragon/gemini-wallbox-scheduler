use std::collections::HashMap;
use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use crate::error::AppError;
use crate::models::WallboxStatus;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WallboxPatch {
    pub amp: Option<u8>,
    pub psm: Option<u8>,
    pub frc: Option<u8>,
    pub dwo: Option<Option<f64>>,
}

impl WallboxPatch {
    pub fn is_empty(&self) -> bool {
        self.amp.is_none() && self.psm.is_none() && self.frc.is_none() && self.dwo.is_none()
    }
}

pub fn normalize_base_url(host: &str) -> Result<String, AppError> {
    let trimmed = host.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AppError::BadRequest(
            "Keine Wallbox-IP bzw. kein Hostname konfiguriert".to_string(),
        ));
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("http://{trimmed}"))
    }
}

pub fn build_http_client() -> Result<Client, AppError> {
    Client::builder()
        .timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| AppError::Internal(format!("HTTP-Client konnte nicht erstellt werden: {e}")))
}

pub fn car_state_label(car: u8) -> &'static str {
    match car {
        1 => "Bereit (kein Fahrzeug)",
        2 => "Lädt",
        3 => "Wartet auf Fahrzeug",
        4 => "Ladevorgang abgeschlossen",
        5 => "Fehler",
        _ => "Unbekannt",
    }
}

pub async fn fetch_status(client: &Client, host: &str) -> Result<WallboxStatus, AppError> {
    let base = normalize_base_url(host)?;
    let url = format!(
        "{base}/api/status?filter=amp,ama,psm,frc,dwo,car,alw,wh,eto,nrg,pha,tma,err,sse,fwv,typ"
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::Wallbox(format!("Verbindung zur Wallbox fehlgeschlagen: {e}")))?;

    if !resp.status().is_success() {
        return Err(AppError::Wallbox(format!(
            "Wallbox antwortete mit HTTP-Status {}",
            resp.status()
        )));
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Wallbox(format!("Ungültige JSON-Antwort der Wallbox: {e}")))?;

    parse_status_json(&json)
}

pub fn parse_status_json(json: &Value) -> Result<WallboxStatus, AppError> {
    let obj = json
        .as_object()
        .ok_or_else(|| AppError::Wallbox("Status-Antwort ist kein JSON-Objekt".to_string()))?;

    let car = obj
        .get("car")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(255) as u8;
    let alw = obj.get("alw").and_then(|v| v.as_bool()).unwrap_or(false);
    let amp = obj
        .get("amp")
        .and_then(|v| v.as_u64())
        .unwrap_or(6)
        .clamp(0, 255) as u8;
    let ama = obj
        .get("ama")
        .and_then(|v| v.as_u64())
        .unwrap_or(32)
        .clamp(6, 32) as u8;
    let psm = obj
        .get("psm")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(255) as u8;
    let frc = obj
        .get("frc")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(255) as u8;

    let dwo_wh = obj
        .get("dwo")
        .and_then(|v| if v.is_null() { None } else { v.as_f64() })
        .filter(|w| w.is_finite() && *w > 0.0);
    let dwo_kwh = dwo_wh.map(|w| (w / 1000.0 * 1000.0).round() / 1000.0);

    let session_wh = obj
        .get("wh")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);
    let session_kwh = (session_wh / 1000.0 * 1000.0).round() / 1000.0;

    let total_wh = obj
        .get("eto")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);
    let total_kwh = (total_wh / 1000.0 * 100.0).round() / 100.0;

    let nrg = obj
        .get("nrg")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let nrg_at = |idx: usize| -> f64 {
        nrg.get(idx)
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
    };

    let voltages = [nrg_at(0), nrg_at(1), nrg_at(2)];
    let currents = [nrg_at(4), nrg_at(5), nrg_at(6)];
    let power_w = nrg_at(11);

    let active_phases = obj
        .get("pha")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .skip(3)
                .take(3)
                .filter(|b| b.as_bool().unwrap_or(false))
                .count() as u8
        })
        .unwrap_or(0);

    let temperatures = obj
        .get("tma")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_f64())
                .filter(|v| v.is_finite())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let err = obj
        .get("err")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(255) as u8;

    let serial = obj.get("sse").and_then(|v| {
        if let Some(s) = v.as_str() {
            Some(s.to_string())
        } else {
            v.as_u64().map(|n| n.to_string())
        }
    });
    let firmware = obj
        .get("fwv")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let model = obj
        .get("typ")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Ok(WallboxStatus {
        car,
        car_label: car_state_label(car).to_string(),
        alw,
        amp,
        ama,
        psm,
        frc,
        dwo_wh,
        dwo_kwh,
        session_wh,
        session_kwh,
        total_wh,
        total_kwh,
        power_w,
        active_phases,
        voltages,
        currents,
        temperatures,
        err,
        serial,
        firmware,
        model,
    })
}

pub async fn apply_params(
    client: &Client,
    host: &str,
    patch: &WallboxPatch,
) -> Result<(), AppError> {
    if patch.is_empty() {
        return Ok(());
    }

    let base = normalize_base_url(host)?;
    let mut query_parts: Vec<(&str, String)> = Vec::new();

    if let Some(amp) = patch.amp {
        query_parts.push(("amp", amp.to_string()));
    }
    if let Some(psm) = patch.psm {
        query_parts.push(("psm", psm.to_string()));
    }
    if let Some(frc) = patch.frc {
        query_parts.push(("frc", frc.to_string()));
    }
    if let Some(dwo_opt) = patch.dwo {
        match dwo_opt {
            None => query_parts.push(("dwo", "null".to_string())),
            Some(wh) => query_parts.push(("dwo", format!("{}", wh.round() as i64))),
        }
    }

    let query_string = query_parts
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    let url = format!("{base}/api/set?{query_string}");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::Wallbox(format!("Senden an Wallbox fehlgeschlagen: {e}")))?;

    if !resp.status().is_success() {
        return Err(AppError::Wallbox(format!(
            "Wallbox lehnte /api/set ab (HTTP {})",
            resp.status()
        )));
    }

    let body: HashMap<String, Value> = resp.json().await.map_err(|e| {
        AppError::Wallbox(format!(
            "Ungültige Antwort der Wallbox auf /api/set: {e}"
        ))
    })?;

    let mut errors = Vec::new();
    for (key, _) in &query_parts {
        match body.get(*key) {
            Some(Value::Bool(true)) => {}
            Some(other) => errors.push(format!("{key}: {other}")),
            None => errors.push(format!("{key}: fehlende Bestätigung")),
        }
    }

    if !errors.is_empty() {
        return Err(AppError::Wallbox(format!(
            "Wallbox konnte Parameter nicht übernehmen ({})",
            errors.join(", ")
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::Query;
    use axum::routing::get;
    use axum::{Json, Router};
    use serde_json::json;
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;

    async fn spawn_mock_wallbox(
        set_response: Value,
    ) -> (String, Arc<Mutex<Vec<HashMap<String, String>>>>) {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let recorded_clone = recorded.clone();
        let set_resp = Arc::new(set_response);

        let app = Router::new()
            .route(
                "/api/status",
                get(|| async {
                    Json(json!({
                        "car": 2,
                        "alw": true,
                        "amp": 11,
                        "ama": 16,
                        "psm": 2,
                        "frc": 0,
                        "dwo": 15000.0,
                        "wh": 4250.0,
                        "eto": 1234500.0,
                        "nrg": [230.1, 231.0, 229.5, 0.0, 10.9, 11.0, 10.8, 0.0, 0.0, 0.0, 0.0, 7560.0],
                        "pha": [false, false, false, true, true, true],
                        "tma": [28.5, 31.2],
                        "err": 0,
                        "sse": "123456",
                        "fwv": "060.2",
                        "typ": "go-eCharger Gemini"
                    }))
                }),
            )
            .route(
                "/api/set",
                get(move |Query(params): Query<HashMap<String, String>>| {
                    let rec = recorded_clone.clone();
                    let resp = set_resp.clone();
                    async move {
                        rec.lock().unwrap().push(params);
                        Json((*resp).clone())
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        (format!("http://{addr}"), recorded)
    }

    #[tokio::test]
    async fn parses_status_including_energy_and_phases() {
        let (base, _) = spawn_mock_wallbox(json!({})).await;
        let client = build_http_client().unwrap();
        let status = fetch_status(&client, &base).await.unwrap();

        assert_eq!(status.car, 2);
        assert_eq!(status.car_label, "Lädt");
        assert!(status.alw);
        assert_eq!(status.amp, 11);
        assert_eq!(status.ama, 16);
        assert_eq!(status.psm, 2);
        assert_eq!(status.frc, 0);
        assert_eq!(status.dwo_wh, Some(15000.0));
        assert_eq!(status.dwo_kwh, Some(15.0));
        assert_eq!(status.session_wh, 4250.0);
        assert_eq!(status.session_kwh, 4.25);
        assert_eq!(status.total_kwh, 1234.5);
        assert_eq!(status.power_w, 7560.0);
        assert_eq!(status.active_phases, 3);
        assert_eq!(status.serial.as_deref(), Some("123456"));
    }

    #[tokio::test]
    async fn parses_null_dwo_as_unlimited() {
        let status = parse_status_json(&json!({
            "car": 1,
            "alw": false,
            "amp": 16,
            "ama": 16,
            "psm": 0,
            "frc": 0,
            "dwo": null,
            "wh": 0,
            "eto": 1000,
            "nrg": [230, 230, 230, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            "pha": [false, false, false, false, false, false]
        }))
        .unwrap();

        assert_eq!(status.dwo_wh, None);
        assert_eq!(status.dwo_kwh, None);
        assert_eq!(status.active_phases, 0);
    }

    #[tokio::test]
    async fn apply_params_sends_only_set_fields_and_checks_ack() {
        let (base, recorded) =
            spawn_mock_wallbox(json!({"amp": true, "dwo": true})).await;
        let client = build_http_client().unwrap();

        let patch = WallboxPatch {
            amp: Some(10),
            psm: None,
            frc: None,
            dwo: Some(None),
        };
        apply_params(&client, &base, &patch).await.unwrap();

        let calls = recorded.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].get("amp").map(String::as_str), Some("10"));
        assert_eq!(calls[0].get("dwo").map(String::as_str), Some("null"));
        assert!(!calls[0].contains_key("psm"));
        assert!(!calls[0].contains_key("frc"));
    }

    #[tokio::test]
    async fn apply_params_returns_error_when_wallbox_rejects_key() {
        let (base, _) =
            spawn_mock_wallbox(json!({"amp": "out of range"})).await;
        let client = build_http_client().unwrap();

        let patch = WallboxPatch {
            amp: Some(32),
            ..Default::default()
        };
        let err = apply_params(&client, &base, &patch).await.unwrap_err();
        assert!(err.to_string().contains("out of range"));
    }
}
