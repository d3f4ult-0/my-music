use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, patch};
use axum::{Json, Router};
use chrono::Utc;
use mymusic_core::{ReportCreateRequest, ReportItem, ReportStatus};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{AdminUser, ApiError, AuthUser};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct ReportListQuery {
    pub status_filter: Option<ReportStatus>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ResolveQuery {
    pub action: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/reports", get(list_reports).post(create_report))
        .route("/api/v1/reports/{report_id}/resolve", patch(resolve_report))
}

pub async fn create_report(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Json(req): Json<ReportCreateRequest>,
) -> Result<(StatusCode, Json<ReportItem>), ApiError> {
    let song_title: Option<String> = sqlx::query_scalar("SELECT title FROM songs WHERE id = ?")
        .bind(req.song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let Some(stitle) = song_title else {
        return Err(ApiError::not_found("Song not found"));
    };

    let now_str = Utc::now().to_rfc3339();
    let reason_str = req.reason.as_str().to_string();

    let report_id: i64 = sqlx::query_scalar(
        "INSERT INTO reports (reporter_id, song_id, reason, description, status, created_at) VALUES (?, ?, ?, ?, 'PENDING', ?) RETURNING id",
    )
    .bind(user.id)
    .bind(req.song_id)
    .bind(&reason_str)
    .bind(&req.description)
    .bind(&now_str)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok((
        StatusCode::CREATED,
        Json(ReportItem {
            id: report_id,
            song_id: req.song_id,
            song_title: stitle,
            reporter_id: user.id,
            reporter_username: user.username,
            reason: reason_str,
            description: req.description,
            status: ReportStatus::PENDING,
            created_at: now_str,
            resolved_at: None,
        }),
    ))
}

pub async fn list_reports(
    AdminUser(_admin): AdminUser,
    State(state): State<AppState>,
    Query(q): Query<ReportListQuery>,
) -> Result<Json<Vec<ReportItem>>, ApiError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let mut sql = r#"
        SELECT r.id, r.song_id, COALESCE(s.title, 'Deleted Track') AS song_title,
               r.reporter_id, COALESCE(u.username, 'Unknown') AS reporter_username,
               r.reason, r.description, r.status, r.created_at, r.resolved_at
        FROM reports r
        LEFT JOIN songs s ON s.id = r.song_id
        LEFT JOIN users u ON u.id = r.reporter_id
    "#
    .to_string();

    if q.status_filter.is_some() {
        sql.push_str(" WHERE r.status = ?");
    }
    sql.push_str(" ORDER BY r.created_at DESC LIMIT ?");

    let mut query = sqlx::query(&sql);
    if let Some(st) = &q.status_filter {
        query = query.bind(st.as_str());
    }
    query = query.bind(limit);

    let rows = query
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let items = rows
        .iter()
        .map(|r| ReportItem {
            id: r.get("id"),
            song_id: r.get("song_id"),
            song_title: r.get("song_title"),
            reporter_id: r.get("reporter_id"),
            reporter_username: r.get("reporter_username"),
            reason: r.get("reason"),
            description: r.get("description"),
            status: ReportStatus::from_str_lossy(r.get::<&str, _>("status")),
            created_at: r.get("created_at"),
            resolved_at: r.get("resolved_at"),
        })
        .collect();

    Ok(Json(items))
}

pub async fn resolve_report(
    AdminUser(_admin): AdminUser,
    State(state): State<AppState>,
    Path(report_id): Path<i64>,
    Query(q): Query<ResolveQuery>,
) -> Result<Json<ReportItem>, ApiError> {
    let new_status = match q.action.as_str() {
        "resolve" => ReportStatus::RESOLVED,
        "dismiss" => ReportStatus::DISMISSED,
        _ => return Err(ApiError::bad_request("action must be 'resolve' or 'dismiss'")),
    };

    let existing: Option<i64> = sqlx::query_scalar("SELECT id FROM reports WHERE id = ?")
        .bind(report_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if existing.is_none() {
        return Err(ApiError::not_found("Report not found"));
    }

    let now_str = Utc::now().to_rfc3339();
    sqlx::query("UPDATE reports SET status = ?, resolved_at = ? WHERE id = ?")
        .bind(new_status.as_str())
        .bind(&now_str)
        .bind(report_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let r = sqlx::query(
        r#"
        SELECT r.id, r.song_id, COALESCE(s.title, 'Deleted Track') AS song_title,
               r.reporter_id, COALESCE(u.username, 'Unknown') AS reporter_username,
               r.reason, r.description, r.status, r.created_at, r.resolved_at
        FROM reports r
        LEFT JOIN songs s ON s.id = r.song_id
        LEFT JOIN users u ON u.id = r.reporter_id
        WHERE r.id = ?
        "#,
    )
    .bind(report_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(ReportItem {
        id: r.get("id"),
        song_id: r.get("song_id"),
        song_title: r.get("song_title"),
        reporter_id: r.get("reporter_id"),
        reporter_username: r.get("reporter_username"),
        reason: r.get("reason"),
        description: r.get("description"),
        status: ReportStatus::from_str_lossy(r.get::<&str, _>("status")),
        created_at: r.get("created_at"),
        resolved_at: r.get("resolved_at"),
    }))
}
