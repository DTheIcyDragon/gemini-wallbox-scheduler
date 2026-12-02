use std::convert::Infallible;
use std::time::Duration;

use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, HeaderName};
use axum::http::HeaderValue;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::stream::Stream;
use serde_json::json;
use tokio_stream::wrappers::errors::BroadcastStreamRecvError;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

use crate::error::AppError;
use crate::models::{LiveSnapshot, ManualControlRequest, PauseControlRequest};
use crate::scheduler::{self, AppState};

pub async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub async fn get_status(State(state): State<AppState>) -> Json<LiveSnapshot> {
    let snap = state.snapshot.read().await.clone();
    Json(snap)
}

pub async fn events(State(state): State<AppState>) -> Response {
    let initial = state.snapshot.read().await.clone();
    let rx = state.events_tx.subscribe();
    let state_clone = state.clone();

    let stream = async_stream::stream! {
        if let Ok(json_str) = serde_json::to_string(&initial) {
            yield Ok::<Event, Infallible>(Event::default().event("snapshot").data(json_str));
        }

        let mut bstream = BroadcastStream::new(rx);
        while let Some(item) = bstream.next().await {
            match item {
                Ok(snap) => {
                    if let Ok(json_str) = serde_json::to_string(&snap) {
                        yield Ok(Event::default().event("snapshot").data(json_str));
                    }
                }
                Err(BroadcastStreamRecvError::Lagged(_)) => {
                    let latest = state_clone.snapshot.read().await.clone();
                    if let Ok(json_str) = serde_json::to_string(&latest) {
                        yield Ok(Event::default().event("snapshot").data(json_str));
                    }
                }
            }
        }
    };

    let sse = Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    );

    let mut resp = sse.into_response();
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    resp
}

pub async fn manual_control(
    State(state): State<AppState>,
    Json(req): Json<ManualControlRequest>,
) -> Result<Json<LiveSnapshot>, AppError> {
    let snap = scheduler::apply_manual_control(&state, req).await?;
    Ok(Json(snap))
}

pub async fn apply_schedule_now(
    State(state): State<AppState>,
) -> Result<Json<LiveSnapshot>, AppError> {
    let snap = scheduler::force_apply_schedule(&state).await?;
    Ok(Json(snap))
}

pub async fn control_pause(
    State(state): State<AppState>,
    Json(req): Json<PauseControlRequest>,
) -> Result<Json<LiveSnapshot>, AppError> {
    let snap = scheduler::set_pause_mode(&state, req).await?;
    Ok(Json(snap))
}

// Hilfsfunktion um sicherzustellen, dass Stream-Typ verwendet wird
#[allow(dead_code)]
fn _assert_stream<S: Stream<Item = Result<Event, Infallible>>>(_s: S) {}
