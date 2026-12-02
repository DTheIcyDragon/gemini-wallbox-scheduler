use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;

use crate::db;
use crate::error::AppError;
use crate::models::AuditLogsPageDto;
use crate::scheduler::AppState;

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    pub category: Option<String>,
    pub level: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn list_logs(
    State(state): State<AppState>,
    Query(q): Query<LogsQuery>,
) -> Result<Json<AuditLogsPageDto>, AppError> {
    let page = db::query_audit_logs(
        &state.pool,
        q.category.as_deref(),
        q.level.as_deref(),
        q.limit.unwrap_or(50),
        q.offset.unwrap_or(0),
    )
    .await?;
    Ok(Json(page))
}

pub async fn delete_logs(State(state): State<AppState>) -> Result<StatusCode, AppError> {
    db::clear_audit_logs(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}
