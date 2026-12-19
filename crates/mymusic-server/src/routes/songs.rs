use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use mymusic_core::{ArtistBasic, Song};
use serde::Deserialize;
use sqlx::{Row, SqlitePool};
use std::collections::HashSet;

use crate::auth::{ApiError, AuthUser, OptionalUser};
use crate::storage::LocalStorage;
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct SongListQuery {
    pub genre: Option<String>,
    pub artist_id: Option<i64>,
    pub album_id: Option<i64>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/songs", get(list_songs))
        .route("/api/v1/songs/{song_id}", get(get_song))
        .route("/api/v1/songs/{song_id}/stream", get(stream_song))
        .route("/api/v1/songs/{song_id}/download", get(download_song))
}

pub async fn get_user_favorite_ids(pool: &SqlitePool, user_id: Option<i64>) -> HashSet<i64> {
    let Some(uid) = user_id else {
        return HashSet::new();
    };
    sqlx::query_scalar::<_, i64>("SELECT song_id FROM favorites WHERE user_id = ?")
        .bind(uid)
        .fetch_all(pool)
        .await
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

pub fn map_song_row(row: &sqlx::sqlite::SqliteRow, fav_ids: &HashSet<i64>) -> Song {
    let song_id: i64 = row.get("id");
    let artist_id: Option<i64> = row.get("artist_id");
    let artist_name: Option<String> = row.get("artist_name");
    let artist_img: Option<String> = row.get("artist_image_url");

    let artist = artist_id.map(|aid| ArtistBasic {
        id: aid,
        name: artist_name.unwrap_or_else(|| "Unknown Artist".to_string()),
        image_url: artist_img,
    });

    let song_cover: Option<String> = row.get("cover_url");
    let album_cover: Option<String> = row.get("album_cover_url");

    Song {
        id: song_id,
        title: row.get("title"),
        description: row.get("description"),
        duration: row.get("duration"),
        track_number: row.get("track_number"),
        disc_number: row.get("disc_number"),
        audio_key: row.get("audio_key"),
        cover_url: song_cover.or(album_cover),
        genre: row.get("genre"),
        release_date: row.get("release_date"),
        download_allowed: row.get::<i64, _>("download_allowed") != 0,
        stream_url: Some(format!("/api/v1/songs/{}/stream", song_id)),
        peer_origin: None,
        artist,
        album_id: row.get("album_id"),
        album_title: row.get("album_title"),
        is_favorite: fav_ids.contains(&song_id),
        codec: row.get("codec"),
        bitrate: row.get("bitrate"),
    }
}

pub const SONG_SELECT_SQL: &str = r#"
    SELECT s.id, s.artist_id, s.album_id, s.title, s.description, s.duration,
           s.track_number, s.disc_number, s.audio_key, s.cover_url, s.genre,
           s.release_date, s.download_allowed, s.codec, s.bitrate,
           a.name AS artist_name, a.image_url AS artist_image_url,
           al.title AS album_title, al.cover_url AS album_cover_url
    FROM songs s
    LEFT JOIN artists a ON a.id = s.artist_id
    LEFT JOIN albums al ON al.id = s.album_id
"#;

pub async fn fetch_song_by_id(
    pool: &SqlitePool,
    song_id: i64,
    user_id: Option<i64>,
) -> Result<Option<Song>, ApiError> {
    let sql = format!("{} WHERE s.id = ? LIMIT 1", SONG_SELECT_SQL);
    let row = sqlx::query(&sql)
        .bind(song_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let fav_ids = get_user_favorite_ids(pool, user_id).await;
    Ok(row.map(|r| map_song_row(&r, &fav_ids)))
}

pub async fn list_songs(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Query(q): Query<SongListQuery>,
) -> Result<Json<Vec<Song>>, ApiError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    let mut sql = format!("{} WHERE 1=1", SONG_SELECT_SQL);
    if q.genre.is_some() {
        sql.push_str(" AND LOWER(s.genre) LIKE ?");
    }
    if q.artist_id.is_some() {
        sql.push_str(" AND s.artist_id = ?");
    }
    if q.album_id.is_some() {
        sql.push_str(" AND s.album_id = ?");
    }
    sql.push_str(" ORDER BY s.id ASC LIMIT ? OFFSET ?");

    let mut query = sqlx::query(&sql);
    if let Some(g) = &q.genre {
        query = query.bind(format!("%{}%", g.to_lowercase()));
    }
    if let Some(aid) = q.artist_id {
        query = query.bind(aid);
    }
    if let Some(alid) = q.album_id {
        query = query.bind(alid);
    }
    query = query.bind(limit).bind(offset);

    let rows = query
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let fav_ids = get_user_favorite_ids(&state.db, user.map(|u| u.id)).await;
    let songs = rows.iter().map(|r| map_song_row(r, &fav_ids)).collect();
    Ok(Json(songs))
}

pub async fn get_song(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<Json<Song>, ApiError> {
    let song = fetch_song_by_id(&state.db, song_id, user.map(|u| u.id))
        .await?
        .ok_or_else(|| ApiError::not_found("Song not found"))?;
    Ok(Json(song))
}

pub fn build_range_audio_response(
    storage: &LocalStorage,
    audio_key: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiError> {
    if !storage.exists(audio_key) {
        return Err(ApiError::not_found("Audio file not found in storage"));
    }

    let total_size = storage.file_size(audio_key).map_err(ApiError::internal)?;
    let mime = storage.mime_for(audio_key);

    let range_header = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());

    let Some(range_val) = range_header else {
        let data = storage
            .read_slice(audio_key, 0, total_size)
            .map_err(ApiError::internal)?;
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, total_size.to_string())
            .header(header::CONTENT_TYPE, mime)
            .body(Body::from(data))
            .map_err(|e| ApiError::internal(e.to_string()));
    };

    let Some(spec) = range_val.strip_prefix("bytes=") else {
        return Err(ApiError::new(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "Invalid Range header",
        ));
    };

    let mut parts = spec.trim().splitn(2, '-');
    let start_str = parts.next().unwrap_or("");
    let end_str = parts.next().unwrap_or("");

    let start: u64 = start_str.parse().map_err(|_| {
        ApiError::new(StatusCode::RANGE_NOT_SATISFIABLE, "Invalid Range header start")
    })?;
    let mut end: u64 = if end_str.is_empty() {
        total_size.saturating_sub(1)
    } else {
        end_str.parse().map_err(|_| {
            ApiError::new(StatusCode::RANGE_NOT_SATISFIABLE, "Invalid Range header end")
        })?
    };

    if total_size == 0 || start >= total_size || start > end {
        return Err(ApiError::new(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "Range not satisfiable",
        ));
    }

    end = end.min(total_size - 1);
    let content_length = end - start + 1;
    let slice = storage
        .read_slice(audio_key, start, content_length)
        .map_err(ApiError::internal)?;

    Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{}", start, end, total_size),
        )
        .header(header::CONTENT_LENGTH, content_length.to_string())
        .header(header::CONTENT_TYPE, mime)
        .body(Body::from(slice))
        .map_err(|e| ApiError::internal(e.to_string()))
}

pub async fn stream_song(
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let audio_key: Option<String> = sqlx::query_scalar("SELECT audio_key FROM songs WHERE id = ?")
        .bind(song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let key = audio_key.ok_or_else(|| ApiError::not_found("Song not found"))?;
    build_range_audio_response(&state.storage, &key, &headers)
}

pub async fn download_song(
    AuthUser(_user): AuthUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<Response, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT s.title, s.audio_key, s.download_allowed, a.name AS artist_name
        FROM songs s
        LEFT JOIN artists a ON a.id = s.artist_id
        WHERE s.id = ?
        "#,
    )
    .bind(song_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let r = row.ok_or_else(|| ApiError::not_found("Song not found"))?;
    let allowed = r.get::<i64, _>("download_allowed") != 0;
    if !allowed {
        return Err(ApiError::forbidden(
            "The artist has disabled downloads for this track.",
        ));
    }

    let audio_key: String = r.get("audio_key");
    if !state.storage.exists(&audio_key) {
        return Err(ApiError::not_found("Audio file not found in storage"));
    }

    let title: String = r.get("title");
    let artist: Option<String> = r.get("artist_name");
    let ext = std::path::Path::new(&audio_key)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("mp3");
    let raw_name = match artist {
        Some(a) => format!("{} - {}.{}", a, title, ext),
        None => format!("{}.{}", title, ext),
    };
    let clean_name: String = raw_name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .collect::<String>()
        .trim()
        .to_string();

    let total_size = state
        .storage
        .file_size(&audio_key)
        .map_err(ApiError::internal)?;
    let data = state
        .storage
        .read_slice(&audio_key, 0, total_size)
        .map_err(ApiError::internal)?;

    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", clean_name),
        )
        .header(header::CONTENT_LENGTH, total_size.to_string())
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from(data))
        .map_err(|e| ApiError::internal(e.to_string()))
}
