use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch};
use axum::{Json, Router};
use mymusic_core::{SystemStats, UserProfile, UserRole};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{AdminUser, ApiError};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct AdminUsersQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UserStatusQuery {
    pub is_active: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/stats", get(get_stats))
        .route("/api/v1/admin/users", get(list_users))
        .route("/api/v1/admin/users/{user_id}/status", patch(toggle_user_status))
        .route("/api/v1/admin/songs/{song_id}", delete(admin_delete_song))
}

pub async fn get_stats(
    AdminUser(_admin): AdminUser,
    State(state): State<AppState>,
) -> Result<Json<SystemStats>, ApiError> {
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let artists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM artists")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let albums: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM albums")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let songs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM songs")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let pending_reports: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM reports WHERE status = 'PENDING'")
            .fetch_one(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(SystemStats {
        users,
        artists,
        albums,
        songs,
        pending_reports,
    }))
}

pub async fn list_users(
    AdminUser(_admin): AdminUser,
    State(state): State<AppState>,
    Query(q): Query<AdminUsersQuery>,
) -> Result<Json<Vec<UserProfile>>, ApiError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    let rows = sqlx::query(
        r#"
        SELECT u.id, u.username, u.email, u.display_name, u.avatar_url, u.role, u.is_active, u.created_at,
               a.id AS artist_id, a.name AS artist_name
        FROM users u
        LEFT JOIN artists a ON a.user_id = u.id
        ORDER BY u.id ASC
        LIMIT ? OFFSET ?
        "#,
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let users = rows
        .iter()
        .map(|r| UserProfile {
            id: r.get("id"),
            username: r.get("username"),
            email: r.get("email"),
            display_name: r.get("display_name"),
            avatar_url: r.get("avatar_url"),
            role: UserRole::from_str_lossy(r.get::<&str, _>("role")),
            is_active: r.get::<i64, _>("is_active") != 0,
            created_at: r.get("created_at"),
            artist_id: r.get("artist_id"),
            artist_name: r.get("artist_name"),
        })
        .collect();

    Ok(Json(users))
}

pub async fn toggle_user_status(
    AdminUser(admin): AdminUser,
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Query(q): Query<UserStatusQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if user_id == admin.id {
        return Err(ApiError::bad_request(
            "Cannot deactivate your own admin account",
        ));
    }

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if exists.is_none() {
        return Err(ApiError::not_found("User not found"));
    }

    sqlx::query("UPDATE users SET is_active = ? WHERE id = ?")
        .bind(if q.is_active { 1 } else { 0 })
        .bind(user_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({
        "user_id": user_id,
        "is_active": q.is_active
    })))
}

pub async fn admin_delete_song(
    AdminUser(_admin): AdminUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let audio_key: Option<String> = sqlx::query_scalar("SELECT audio_key FROM songs WHERE id = ?")
        .bind(song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let key = audio_key.ok_or_else(|| ApiError::not_found("Song not found"))?;
    if state.storage.exists(&key) {
        let _ = state.storage.delete(&key);
    }

    sqlx::query("DELETE FROM songs WHERE id = ?")
        .bind(song_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}
