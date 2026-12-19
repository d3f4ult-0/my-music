use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{Duration, Utc};
use mymusic_core::{ListeningHistoryCreateRequest, ListeningHistoryItem};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{ApiError, AuthUser};
use crate::routes::songs::{get_user_favorite_ids, map_song_row, SONG_SELECT_SQL};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/history",
        get(get_history).post(record_listening_event),
    )
}

pub async fn get_history(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<Vec<ListeningHistoryItem>>, ApiError> {
    let limit = q.limit.unwrap_or(30).clamp(1, 100);
    let sql = format!(
        r#"
        SELECT h.id AS history_id, h.played_at, h.progress_seconds, h.completed,
               s.id, s.artist_id, s.album_id, s.title, s.description, s.duration,
               s.track_number, s.disc_number, s.audio_key, s.cover_url, s.genre,
               s.release_date, s.download_allowed, s.codec, s.bitrate,
               a.name AS artist_name, a.image_url AS artist_image_url,
               al.title AS album_title, al.cover_url AS album_cover_url
        FROM listening_history h
        JOIN songs s ON s.id = h.song_id
        LEFT JOIN artists a ON a.id = s.artist_id
        LEFT JOIN albums al ON al.id = s.album_id
        WHERE h.user_id = ?
        ORDER BY h.played_at DESC
        LIMIT ?
        "#,
    );
    let _ = SONG_SELECT_SQL;

    let rows = sqlx::query(&sql)
        .bind(user.id)
        .bind(limit)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let fav_ids = get_user_favorite_ids(&state.db, Some(user.id)).await;
    let items = rows
        .iter()
        .map(|r| ListeningHistoryItem {
            id: r.get("history_id"),
            song: map_song_row(r, &fav_ids),
            played_at: r.get("played_at"),
            progress_seconds: r.get("progress_seconds"),
            completed: r.get::<i64, _>("completed") != 0,
        })
        .collect();

    Ok(Json(items))
}

pub async fn record_listening_event(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Json(req): Json<ListeningHistoryCreateRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let song_duration: Option<f64> = sqlx::query_scalar("SELECT duration FROM songs WHERE id = ?")
        .bind(req.song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let Some(s_dur) = song_duration else {
        return Err(ApiError::not_found("Song not found"));
    };

    let effective_dur = if req.duration > 0.0 {
        req.duration
    } else if s_dur > 0.0 {
        s_dur
    } else {
        1.0
    };
    let ratio = req.progress_seconds / effective_dur.max(1.0);
    let is_meaningful = req.completed
        || req.progress_seconds >= state.config.history_threshold_seconds
        || ratio >= state.config.history_threshold_percentage;

    if !is_meaningful {
        return Ok(Json(serde_json::json!({
            "status": "ignored_sub_threshold",
            "recorded": false
        })));
    }

    let now = Utc::now();
    let cutoff = (now - Duration::minutes(2)).to_rfc3339();
    let now_str = now.to_rfc3339();

    let recent = sqlx::query(
        r#"
        SELECT id, progress_seconds, completed
        FROM listening_history
        WHERE user_id = ? AND song_id = ? AND played_at >= ?
        ORDER BY played_at DESC
        LIMIT 1
        "#,
    )
    .bind(user.id)
    .bind(req.song_id)
    .bind(&cutoff)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    if let Some(r) = recent {
        let hid: i64 = r.get("id");
        let prev_prog: f64 = r.get("progress_seconds");
        let prev_comp: bool = r.get::<i64, _>("completed") != 0;
        sqlx::query(
            "UPDATE listening_history SET progress_seconds = ?, completed = ?, played_at = ? WHERE id = ?",
        )
        .bind(prev_prog.max(req.progress_seconds))
        .bind(if prev_comp || req.completed { 1 } else { 0 })
        .bind(&now_str)
        .bind(hid)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    } else {
        sqlx::query(
            "INSERT INTO listening_history (user_id, song_id, played_at, progress_seconds, completed) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(user.id)
        .bind(req.song_id)
        .bind(&now_str)
        .bind(req.progress_seconds)
        .bind(if req.completed { 1 } else { 0 })
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    }

    Ok(Json(serde_json::json!({
        "status": "recorded",
        "recorded": true
    })))
}
