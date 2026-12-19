use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use mymusic_core::{AlbumBasic, AlbumDetail, ArtistBasic};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{ApiError, OptionalUser};
use crate::routes::songs::{get_user_favorite_ids, map_song_row, SONG_SELECT_SQL};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct AlbumListQuery {
    pub artist_id: Option<i64>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/albums", get(list_albums))
        .route("/api/v1/albums/{album_id}", get(get_album))
}

pub async fn list_albums(
    State(state): State<AppState>,
    Query(q): Query<AlbumListQuery>,
) -> Result<Json<Vec<AlbumBasic>>, ApiError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    let mut sql = r#"
        SELECT al.id, al.title, al.cover_url, al.release_date, al.year, al.artist_id,
               ar.name AS artist_name, COUNT(s.id) AS track_count
        FROM albums al
        LEFT JOIN artists ar ON ar.id = al.artist_id
        LEFT JOIN songs s ON s.album_id = al.id
        WHERE 1=1
    "#
    .to_string();

    if q.artist_id.is_some() {
        sql.push_str(" AND al.artist_id = ?");
    }
    sql.push_str(" GROUP BY al.id ORDER BY al.release_date DESC, al.id DESC LIMIT ? OFFSET ?");

    let mut query = sqlx::query(&sql);
    if let Some(aid) = q.artist_id {
        query = query.bind(aid);
    }
    query = query.bind(limit).bind(offset);

    let rows = query
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let albums = rows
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
        .collect();

    Ok(Json(albums))
}

pub async fn get_album(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Path(album_id): Path<i64>,
) -> Result<Json<AlbumDetail>, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT al.id, al.title, al.description, al.cover_url, al.release_date, al.year,
               ar.id AS artist_id, ar.name AS artist_name, ar.image_url AS artist_image_url
        FROM albums al
        JOIN artists ar ON ar.id = al.artist_id
        WHERE al.id = ?
        LIMIT 1
        "#,
    )
    .bind(album_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let r = row.ok_or_else(|| ApiError::not_found("Album not found"))?;

    let tracks_sql = format!(
        "{} WHERE s.album_id = ? ORDER BY COALESCE(s.disc_number, 1) ASC, COALESCE(s.track_number, 0) ASC, s.id ASC",
        SONG_SELECT_SQL
    );
    let track_rows = sqlx::query(&tracks_sql)
        .bind(album_id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let fav_ids = get_user_favorite_ids(&state.db, user.map(|u| u.id)).await;
    let tracks = track_rows.iter().map(|tr| map_song_row(tr, &fav_ids)).collect();

    Ok(Json(AlbumDetail {
        id: r.get("id"),
        title: r.get("title"),
        description: r.get("description"),
        cover_url: r.get("cover_url"),
        release_date: r.get("release_date"),
        year: r.get("year"),
        artist: ArtistBasic {
            id: r.get("artist_id"),
            name: r.get("artist_name"),
            image_url: r.get("artist_image_url"),
        },
        tracks,
    }))
}
