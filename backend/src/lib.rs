pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod goe_client;
pub mod models;
pub mod notifications;
pub mod resolver;
pub mod routes;
pub mod scheduler;

use axum::http::StatusCode;
use axum::middleware;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::json;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::scheduler::AppState;

pub fn build_router(state: AppState) -> Router {
    let api_router = Router::new()
        .route("/health", get(routes::status::health))
        .route("/auth/status", get(routes::auth::get_auth_status))
        .route("/auth/login", post(routes::auth::login))
        .route("/auth/logout", post(routes::auth::logout))
        .route("/auth/password", put(routes::auth::update_password))
        .route("/status", get(routes::status::get_status))
        .route("/events", get(routes::status::events))
        .route("/control/manual", post(routes::status::manual_control))
        .route(
            "/control/apply-schedule",
            post(routes::status::apply_schedule_now),
        )
        .route("/control/pause", post(routes::status::control_pause))
        .route(
            "/schedules/fallback",
            get(routes::schedules::get_fallback).put(routes::schedules::update_fallback),
        )
        .route(
            "/schedules/weekly",
            get(routes::schedules::list_weekly).post(routes::schedules::create_weekly),
        )
        .route(
            "/schedules/weekly/{id}",
            put(routes::schedules::update_weekly).delete(routes::schedules::delete_weekly),
        )
        .route(
            "/schedules/one-off",
            get(routes::schedules::list_one_off).post(routes::schedules::create_one_off),
        )
        .route(
            "/schedules/one-off/{id}",
            put(routes::schedules::update_one_off).delete(routes::schedules::delete_one_off),
        )
        .route(
            "/logs",
            get(routes::logs::list_logs).delete(routes::logs::delete_logs),
        )
        .route(
            "/settings",
            get(routes::settings::get_settings).put(routes::settings::update_settings),
        )
        .route("/settings/test-wallbox", post(routes::settings::test_wallbox))
        .route(
            "/notifications",
            get(routes::notifications::get_notifications)
                .put(routes::notifications::update_notifications),
        )
        .route(
            "/notifications/test",
            post(routes::notifications::test_notifications),
        )
        .fallback(|| async {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "API-Endpunkt nicht gefunden" })),
            )
        })
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ));

    let index_file = state.config.static_dir.join("index.html");
    let serve_dir =
        ServeDir::new(&state.config.static_dir).not_found_service(ServeFile::new(index_file));

    Router::new()
        .nest("/api", api_router)
        .fallback_service(serve_dir)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::header::{COOKIE, SET_COOKIE};
    use axum::http::Request;
    use http_body_util::BodyExt;
    use std::path::PathBuf;
    use tower::ServiceExt;

    async fn test_state(auth_password_env: Option<String>) -> AppState {
        let cfg = config::AppConfig {
            port: 0,
            data_dir: PathBuf::from("."),
            database_url: "sqlite::memory:".to_string(),
            static_dir: PathBuf::from("."),
            auth_password_env,
        };
        let pool = db::init_pool(&cfg.database_url).await.unwrap();
        let client = goe_client::build_http_client().unwrap();
        AppState::new(cfg, pool, client)
    }

    async fn json_body(resp: axum::response::Response) -> serde_json::Value {
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn crud_schedules_and_audit_logs_integration() {
        let state = test_state(None).await;
        let app = build_router(state);

        // 1. Health
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 2. Fallback PUT/GET
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/schedules/fallback")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "amp": 10,
                            "psm": 1,
                            "frc": 0,
                            "dwo": { "mode": "limit", "kwh": 20.0 }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let fb = json_body(resp).await;
        assert_eq!(fb["amp"], 10);
        assert_eq!(fb["dwo"]["mode"], "limit");

        // 3. Weekly POST/GET/DELETE
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/schedules/weekly")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "name": "Nachtstrom",
                            "enabled": true,
                            "priority": 10,
                            "color": "#3b82f6",
                            "days_mask": 127,
                            "start_minute": 1320,
                            "end_minute": 360,
                            "amp": 16,
                            "psm": 2,
                            "frc": null,
                            "dwo": { "mode": "unlimited" }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let weekly = json_body(resp).await;
        let weekly_id = weekly["id"].as_i64().unwrap();

        // 4. One-off POST
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/schedules/one-off")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "name": "Reise",
                            "enabled": true,
                            "priority": 100,
                            "color": "#f59e0b",
                            "start_at": "2026-12-03T06:00:00Z",
                            "end_at": "2026-12-03T10:00:00Z",
                            "amp": null,
                            "psm": null,
                            "frc": 2,
                            "dwo": { "mode": "limit", "kwh": 45.0 }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);

        // 5. Audit logs should contain our changes
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/logs")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let logs = json_body(resp).await;
        assert!(logs["total"].as_i64().unwrap() >= 3);

        // 6. Delete weekly
        let resp = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/schedules/weekly/{weekly_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn auth_middleware_blocks_unauthenticated_and_allows_after_login() {
        let state = test_state(Some("geheim123".to_string())).await;
        let app = build_router(state);

        // Exempt routes -> 200 even without cookie
        for exempt in ["/api/health", "/api/auth/status"] {
            let resp = app
                .clone()
                .oneshot(Request::builder().uri(exempt).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "expected 200 for {exempt}");
        }

        // Protected route -> 401
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        // Login with wrong password -> 401
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "password": "falsch" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        // Login with right password -> 200 + Set-Cookie
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "password": "geheim123" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let cookie_val = resp
            .headers()
            .get(SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();

        // Protected route with cookie -> 200
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .header(COOKIE, cookie_val)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
