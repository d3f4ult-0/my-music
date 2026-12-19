use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use mymusic_core::Song;
use std::collections::HashSet;

use crate::auth::{ApiError, AuthUser};
use crate::routes::songs::{map_song_row, SONG_SELECT_SQL};
use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/favorites", get(get_favorites))
        .route(
            "/api/v1/favorites/{song_id}",
            post(add_favorite).delete(remove_favorite),
        )
        .route("/api/v1/favorites/{song_id}/check", get(check_favorite))
}

pub async fn get_favorites(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Song>>, ApiError> {
    let sql = format!(
        "{} JOIN favorites f ON f.song_id = s.id WHERE f.user_id = ? ORDER BY f.created_at DESC",
        SONG_SELECT_SQL
    );
    let rows = sqlx::query(&sql)
        .bind(user.id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let mut fav_ids = HashSet::new();
    for r in &rows {
        fav_ids.insert(sqlx::Row::get::<i64, _>(r, "id"));
    }

    let songs = rows.iter().map(|r| map_song_row(r, &fav_ids)).collect();
    Ok(Json(songs))
}

pub async fn add_favorite(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM songs WHERE id = ?")
        .bind(song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if exists.is_none() {
        return Err(ApiError::not_found("Song not found"));
    }

    sqlx::query("INSERT OR IGNORE INTO favorites (user_id, song_id, created_at) VALUES (?, ?, ?)")
        .bind(user.id)
        .bind(song_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({ "status": "favorited", "song_id": song_id })))
}

pub async fn remove_favorite(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    sqlx::query("DELETE FROM favorites WHERE user_id = ? AND song_id = ?")
        .bind(user.id)
        .bind(song_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({ "status": "unfavorited", "song_id": song_id })))
}

pub async fn check_favorite(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM favorites WHERE user_id = ? AND song_id = ? LIMIT 1")
            .bind(user.id)
            .bind(song_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({
        "song_id": song_id,
        "is_favorite": found.is_some()
    })))
}
