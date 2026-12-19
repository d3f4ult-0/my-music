use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use mymusic_core::{AlbumBasic, ArtistBasic, ArtistDetail};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{ApiError, AuthUser, OptionalUser};
use crate::routes::songs::{get_user_favorite_ids, map_song_row, SONG_SELECT_SQL};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct PaginationQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/artists", get(list_artists))
        .route("/api/v1/artists/{artist_id}", get(get_artist))
        .route(
            "/api/v1/artists/{artist_id}/follow",
            post(follow_artist).delete(unfollow_artist),
        )
}

pub async fn list_artists(
    State(state): State<AppState>,
    Query(q): Query<PaginationQuery>,
) -> Result<Json<Vec<ArtistBasic>>, ApiError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    let rows = sqlx::query(
        "SELECT id, name, image_url FROM artists ORDER BY name ASC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let artists = rows
        .iter()
        .map(|r| ArtistBasic {
            id: r.get("id"),
            name: r.get("name"),
            image_url: r.get("image_url"),
        })
        .collect();

    Ok(Json(artists))
}

pub async fn get_artist(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Path(artist_id): Path<i64>,
) -> Result<Json<ArtistDetail>, ApiError> {
    let row = sqlx::query("SELECT id, name, bio, image_url FROM artists WHERE id = ? LIMIT 1")
        .bind(artist_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let r = row.ok_or_else(|| ApiError::not_found("Artist not found"))?;
    let artist_name: String = r.get("name");

    let follower_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM follows WHERE artist_id = ?")
        .bind(artist_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let uid = user.map(|u| u.id);
    let is_following = if let Some(u_id) = uid {
        sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM follows WHERE user_id = ? AND artist_id = ? LIMIT 1",
        )
        .bind(u_id)
        .bind(artist_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .is_some()
    } else {
        false
    };

    let album_rows = sqlx::query(
        r#"
        SELECT al.id, al.title, al.cover_url, al.release_date, al.year, COUNT(s.id) AS track_count
        FROM albums al
        LEFT JOIN songs s ON s.album_id = al.id
        WHERE al.artist_id = ?
        GROUP BY al.id
        ORDER BY al.year DESC, al.id DESC
        "#,
    )
    .bind(artist_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let albums = album_rows
        .iter()
        .map(|ar| AlbumBasic {
            id: ar.get("id"),
            title: ar.get("title"),
            cover_url: ar.get("cover_url"),
            release_date: ar.get("release_date"),
            year: ar.get("year"),
            artist_id,
            artist_name: Some(artist_name.clone()),
            track_count: Some(ar.get("track_count")),
        })
        .collect();

    let songs_sql = format!("{} WHERE s.artist_id = ? ORDER BY s.id ASC LIMIT 10", SONG_SELECT_SQL);
    let song_rows = sqlx::query(&songs_sql)
        .bind(artist_id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let fav_ids = get_user_favorite_ids(&state.db, uid).await;
    let popular_songs = song_rows.iter().map(|sr| map_song_row(sr, &fav_ids)).collect();

    Ok(Json(ArtistDetail {
        id: artist_id,
        name: artist_name,
        bio: r.get("bio"),
        image_url: r.get("image_url"),
        follower_count,
        is_following,
        albums,
        popular_songs,
    }))
}

pub async fn follow_artist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(artist_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM artists WHERE id = ?")
        .bind(artist_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if exists.is_none() {
        return Err(ApiError::not_found("Artist not found"));
    }

    let now_str = Utc::now().to_rfc3339();
    sqlx::query("INSERT OR IGNORE INTO follows (user_id, artist_id, created_at) VALUES (?, ?, ?)")
        .bind(user.id)
        .bind(artist_id)
        .bind(&now_str)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({ "status": "following", "artist_id": artist_id })))
}

pub async fn unfollow_artist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(artist_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    sqlx::query("DELETE FROM follows WHERE user_id = ? AND artist_id = ?")
        .bind(user.id)
        .bind(artist_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({ "status": "unfollowed", "artist_id": artist_id })))
}
