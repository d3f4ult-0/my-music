use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use mymusic_core::{AlbumBasic, ArtistBasic, PlaylistBasic, SearchResult};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{ApiError, OptionalUser};
use crate::routes::songs::{get_user_favorite_ids, map_song_row, SONG_SELECT_SQL};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub limit: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/search", get(search_catalog))
}

pub async fn search_catalog(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchResult>, ApiError> {
    let trimmed = query.q.trim();
    if trimmed.is_empty() {
        return Err(ApiError::bad_request("Query 'q' must not be empty"));
    }

    let limit = query.limit.unwrap_or(10).clamp(1, 50);
    let pattern = format!("%{}%", trimmed.to_lowercase());
    let uid = user.as_ref().map(|u| u.id);

    let song_sql = format!(
        "{} WHERE LOWER(s.title) LIKE ? OR LOWER(COALESCE(s.genre, '')) LIKE ? OR LOWER(COALESCE(a.name, '')) LIKE ? LIMIT ?",
        SONG_SELECT_SQL
    );
    let song_rows = sqlx::query(&song_sql)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let album_rows = sqlx::query(
        r#"
        SELECT al.id, al.title, al.cover_url, al.release_date, al.year, al.artist_id,
               ar.name AS artist_name, COUNT(s.id) AS track_count
        FROM albums al
        LEFT JOIN artists ar ON ar.id = al.artist_id
        LEFT JOIN songs s ON s.album_id = al.id
        WHERE LOWER(al.title) LIKE ?
        GROUP BY al.id
        LIMIT ?
        "#,
    )
    .bind(&pattern)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let artist_rows = sqlx::query(
        "SELECT id, name, image_url FROM artists WHERE LOWER(name) LIKE ? LIMIT ?",
    )
    .bind(&pattern)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let playlist_rows = if let Some(u_id) = uid {
        sqlx::query(
            r#"
            SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
                   COALESCE(u.display_name, u.username) AS owner_name, COUNT(ps.id) AS track_count
            FROM playlists p
            LEFT JOIN users u ON u.id = p.user_id
            LEFT JOIN playlist_songs ps ON ps.playlist_id = p.id
            WHERE (p.is_public = 1 OR p.user_id = ?) AND LOWER(p.name) LIKE ?
            GROUP BY p.id
            LIMIT ?
            "#,
        )
        .bind(u_id)
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    } else {
        sqlx::query(
            r#"
            SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
                   COALESCE(u.display_name, u.username) AS owner_name, COUNT(ps.id) AS track_count
            FROM playlists p
            LEFT JOIN users u ON u.id = p.user_id
            LEFT JOIN playlist_songs ps ON ps.playlist_id = p.id
            WHERE p.is_public = 1 AND LOWER(p.name) LIKE ?
            GROUP BY p.id
            LIMIT ?
            "#,
        )
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    };

    let fav_ids = get_user_favorite_ids(&state.db, uid).await;

    Ok(Json(SearchResult {
        songs: song_rows.iter().map(|r| map_song_row(r, &fav_ids)).collect(),
        albums: album_rows
            .iter()
            .map(|r| AlbumBasic {
                id: r.get("id"),
                title: r.get("title"),
                cover_url: r.get("cover_url"),
                release_date: r.get("release_date"),
                year: r.get("year"),
                artist_id: r.get("artist_id"),
                artist_name: r.get("artist_name"),
                track_count: Some(r.get("track_count")),
            })
            .collect(),
        artists: artist_rows
            .iter()
            .map(|r| ArtistBasic {
                id: r.get("id"),
                name: r.get("name"),
                image_url: r.get("image_url"),
            })
            .collect(),
        playlists: playlist_rows
            .iter()
            .map(|r| PlaylistBasic {
                id: r.get("id"),
                name: r.get("name"),
                description: r.get("description"),
                cover_url: r.get("cover_url"),
                is_public: r.get::<i64, _>("is_public") != 0,
                user_id: r.get("user_id"),
                owner_name: r.get("owner_name"),
                track_count: r.get("track_count"),
                created_at: r.get("created_at"),
            })
            .collect(),
    }))
}
