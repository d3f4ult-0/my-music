use axum::extract::{Multipart, Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use mymusic_core::{LyricsCreateRequest, LyricsData};
use serde::Deserialize;

use crate::auth::ApiError;
use crate::metadata::{get_or_fetch_song_lyrics, save_custom_lyrics};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct LyricsQuery {
    #[serde(default)]
    pub force_refresh: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/songs/{song_id}/lyrics", get(get_lyrics).put(put_lyrics))
        .route("/api/v1/songs/{song_id}/lyrics/parsed", get(get_parsed_lyrics))
        .route(
            "/api/v1/songs/{song_id}/lyrics/upload-file",
            post(upload_lyrics_file),
        )
}

pub async fn get_lyrics(
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
    Query(q): Query<LyricsQuery>,
) -> Result<Json<LyricsData>, ApiError> {
    let lyrics = get_or_fetch_song_lyrics(&state.db, &state.http_client, song_id, q.force_refresh)
        .await?
        .ok_or_else(|| {
            ApiError::not_found("Lyrics not found. You can upload custom LRC lyrics for this song.")
        })?;
    Ok(Json(lyrics))
}

pub async fn get_parsed_lyrics(
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<Json<LyricsData>, ApiError> {
    let lyrics = get_or_fetch_song_lyrics(&state.db, &state.http_client, song_id, false)
        .await?
        .ok_or_else(|| ApiError::not_found("Lyrics not found"))?;
    Ok(Json(lyrics))
}

pub async fn put_lyrics(
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
    Json(req): Json<LyricsCreateRequest>,
) -> Result<Json<LyricsData>, ApiError> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM songs WHERE id = ?")
        .bind(song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if exists.is_none() {
        return Err(ApiError::not_found("Song not found"));
    }

    let provider = req.provider.as_deref().unwrap_or("user_uploaded");
    let saved = save_custom_lyrics(&state.db, song_id, &req.lyrics_text, req.synced, provider).await?;
    Ok(Json(saved))
}

pub async fn upload_lyrics_file(
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
    mut multipart: Multipart,
) -> Result<Json<LyricsData>, ApiError> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM songs WHERE id = ?")
        .bind(song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if exists.is_none() {
        return Err(ApiError::not_found("Song not found"));
    }

    let mut content: Option<String> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(format!("Invalid multipart payload: {e}")))?
    {
        if field.name() == Some("file") || content.is_none() {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| ApiError::bad_request(format!("Failed reading upload: {e}")))?;
            content = Some(String::from_utf8_lossy(&bytes).into_owned());
            break;
        }
    }

    let text = content.ok_or_else(|| ApiError::bad_request("No lyrics file uploaded"))?;
    let saved = save_custom_lyrics(&state.db, song_id, &text, None, "user_uploaded").await?;
    Ok(Json(saved))
}
