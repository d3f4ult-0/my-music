use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use axum::routing::{patch, post};
use axum::{Json, Router};
use chrono::Utc;
use mymusic_core::{
    AlbumBasic, BatchImportError, BatchImportSummary, DirectoryScanRequest, Song, UserRole,
};
use std::collections::HashSet;
use std::path::PathBuf;
use uuid::Uuid;
use walkdir::WalkDir;

use crate::auth::{ApiError, ArtistUser};
use crate::metadata::{
    get_or_create_artist_for_user, import_single_audio_file, ALLOWED_AUDIO_EXTENSIONS,
};
use crate::routes::songs::fetch_song_by_id;
use crate::AppState;

const ALLOWED_COVER_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp"];
const MAX_COVER_SIZE: usize = 15 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/studio/albums", post(create_album))
        .route("/api/v1/studio/songs/upload", post(upload_song))
        .route("/api/v1/studio/songs/batch-upload", post(batch_upload_songs))
        .route("/api/v1/studio/import-directory", post(import_directory))
        .route(
            "/api/v1/studio/songs/{song_id}",
            patch(update_song).delete(delete_song),
        )
}

pub async fn create_album(
    ArtistUser(user): ArtistUser,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<AlbumBasic>), ApiError> {
    let fallback_name = user.display_name.as_deref().unwrap_or(&user.username);
    let (artist_id, artist_name) =
        get_or_create_artist_for_user(&state.db, user.id, fallback_name).await?;

    let mut title: Option<String> = None;
    let mut description: Option<String> = None;
    let mut year: Option<i32> = None;
    let mut cover_bytes: Option<(Vec<u8>, String, String)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(format!("Invalid multipart payload: {e}")))?
    {
        let field_name = field.name().unwrap_or("").to_string();
        match field_name.as_str() {
            "title" => {
                title = Some(field.text().await.map_err(|e| ApiError::bad_request(e.to_string()))?);
            }
            "description" => {
                let d = field.text().await.map_err(|e| ApiError::bad_request(e.to_string()))?;
                if !d.trim().is_empty() {
                    description = Some(d);
                }
            }
            "year" => {
                if let Ok(txt) = field.text().await {
                    year = txt.trim().parse().ok();
                }
            }
            "cover_file" => {
                let fname = field.file_name().unwrap_or("cover.jpg").to_string();
                let ext = std::path::Path::new(&fname)
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                let bytes = field.bytes().await.map_err(|e| ApiError::bad_request(e.to_string()))?;
                if !bytes.is_empty() {
                    if !ALLOWED_COVER_EXTS.contains(&ext.as_str()) {
                        return Err(ApiError::bad_request("Unsupported cover image format"));
                    }
                    if bytes.len() > MAX_COVER_SIZE {
                        return Err(ApiError::bad_request("Cover image exceeds 15MB limit"));
                    }
                    cover_bytes = Some((bytes.to_vec(), ext, fname));
                }
            }
            _ => {}
        }
    }

    let album_title = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("Album title is required"))?
        .to_string();

    let cover_url = if let Some((bytes, ext, _)) = cover_bytes {
        let cover_key = format!("covers/{}/{}.{}", artist_id, Uuid::new_v4().simple(), ext);
        state
            .storage
            .upload(&cover_key, &bytes)
            .map_err(ApiError::internal)?;
        Some(format!("/api/v1/storage/file?key={}", cover_key))
    } else {
        Some(mymusic_core::generate_album_cover_svg(
            &album_title,
            &artist_name,
            &album_title,
        ))
    };

    let now_str = Utc::now().to_rfc3339();
    let album_id: i64 = sqlx::query_scalar(
        "INSERT INTO albums (artist_id, title, description, cover_url, year, release_date, created_at) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(artist_id)
    .bind(&album_title)
    .bind(&description)
    .bind(&cover_url)
    .bind(year)
    .bind(&now_str)
    .bind(&now_str)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok((
        StatusCode::CREATED,
        Json(AlbumBasic {
            id: album_id,
            title: album_title,
            cover_url,
            release_date: Some(now_str),
            year,
            artist_id,
            artist_name: Some(artist_name),
            track_count: Some(0),
        }),
    ))
}

pub async fn upload_song(
    ArtistUser(user): ArtistUser,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Song>), ApiError> {
    let fallback_name = user.display_name.as_deref().unwrap_or(&user.username);
    let (artist_id, artist_name) =
        get_or_create_artist_for_user(&state.db, user.id, fallback_name).await?;

    let mut file_data: Option<(Vec<u8>, String, Option<String>)> = None;
    let mut title: Option<String> = None;
    let mut album_id: Option<i64> = None;
    let mut genre: Option<String> = None;
    let mut track_number: Option<i32> = None;
    let mut download_allowed = true;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                let fname = field.file_name().unwrap_or("track.mp3").to_string();
                let ctype = field.content_type().map(|s| s.to_string());
                let bytes = field.bytes().await.map_err(|e| ApiError::bad_request(e.to_string()))?;
                file_data = Some((bytes.to_vec(), fname, ctype));
            }
            "title" => title = field.text().await.ok(),
            "album_id" => album_id = field.text().await.ok().and_then(|s| s.trim().parse().ok()),
            "genre" => genre = field.text().await.ok(),
            "track_number" => {
                track_number = field.text().await.ok().and_then(|s| s.trim().parse().ok())
            }
            "download_allowed" => {
                if let Ok(v) = field.text().await {
                    download_allowed = !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no");
                }
            }
            _ => {}
        }
    }

    let (bytes, fname, ctype) =
        file_data.ok_or_else(|| ApiError::bad_request("Audio file is required"))?;

    let song = import_single_audio_file(
        &state.db,
        &state.storage,
        &state.http_client,
        &bytes,
        &fname,
        ctype.as_deref(),
        artist_id,
        &artist_name,
        user.id,
        album_id,
        title.as_deref(),
        genre.as_deref(),
        track_number,
        download_allowed,
        None,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(song)))
}

pub async fn batch_upload_songs(
    ArtistUser(user): ArtistUser,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<BatchImportSummary>), ApiError> {
    let fallback_name = user.display_name.as_deref().unwrap_or(&user.username);
    let (artist_id, artist_name) =
        get_or_create_artist_for_user(&state.db, user.id, fallback_name).await?;

    let mut files: Vec<(Vec<u8>, String, Option<String>)> = Vec::new();
    let mut download_allowed = true;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "download_allowed" {
            if let Ok(v) = field.text().await {
                download_allowed = !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no");
            }
        } else if name == "files" || name == "file" {
            let fname = field.file_name().unwrap_or("unknown.mp3").to_string();
            let ctype = field.content_type().map(|s| s.to_string());
            let bytes = field.bytes().await.map_err(|e| ApiError::bad_request(e.to_string()))?;
            files.push((bytes.to_vec(), fname, ctype));
        }
    }

    let total_processed = files.len();
    let mut imported_songs = Vec::new();
    let mut failed_files = Vec::new();
    let mut album_set = HashSet::new();

    for (bytes, fname, ctype) in files {
        match import_single_audio_file(
            &state.db,
            &state.storage,
            &state.http_client,
            &bytes,
            &fname,
            ctype.as_deref(),
            artist_id,
            &artist_name,
            user.id,
            None,
            None,
            None,
            None,
            download_allowed,
            None,
        )
        .await
        {
            Ok(song) => {
                if let Some(aid) = song.album_id {
                    album_set.insert(aid);
                }
                imported_songs.push(song);
            }
            Err(err) => failed_files.push(BatchImportError {
                file: fname,
                error: err.detail,
            }),
        }
    }

    Ok((
        StatusCode::CREATED,
        Json(BatchImportSummary {
            total_processed,
            imported_songs,
            created_albums: album_set.len(),
            failed_files,
        }),
    ))
}

pub async fn import_directory(
    ArtistUser(user): ArtistUser,
    State(state): State<AppState>,
    Json(req): Json<DirectoryScanRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let cleaned = req.directory_path.trim().trim_matches('"').trim_matches('\'');
    let target = PathBuf::from(cleaned);
    if !target.exists() || !target.is_dir() {
        return Err(ApiError::bad_request(format!(
            "Directory does not exist or is not a folder: {}",
            target.display()
        )));
    }

    let fallback_name = user.display_name.as_deref().unwrap_or(&user.username);
    let (artist_id, artist_name) =
        get_or_create_artist_for_user(&state.db, user.id, fallback_name).await?;

    let audio_paths: Vec<PathBuf> = WalkDir::new(&target)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|s| s.to_str())
                .map(|ext| ALLOWED_AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
        })
        .map(|e| e.into_path())
        .collect();

    if audio_paths.is_empty() {
        return Ok(Json(serde_json::json!({
            "status": "empty",
            "message": "No supported audio files (.mp3, .flac, .m4a, .wav, .ogg) found in this directory.",
            "scanned": 0,
            "imported": 0
        })));
    }

    let mut imported_count = 0usize;
    let mut failed: Vec<BatchImportError> = Vec::new();
    let cover_names = [
        "cover.jpg",
        "folder.jpg",
        "front.jpg",
        "cover.png",
        "folder.png",
        "album.jpg",
    ];

    for path in &audio_paths {
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("track.mp3")
            .to_string();

        let companion = path.parent().and_then(|dir| {
            cover_names.iter().find_map(|cand| {
                let cpath = dir.join(cand);
                if cpath.is_file() {
                    std::fs::read(&cpath).ok().map(|b| {
                        let mime = mime_guess::from_path(&cpath)
                            .first_raw()
                            .unwrap_or("image/jpeg")
                            .to_string();
                        (b, mime)
                    })
                } else {
                    None
                }
            })
        });

        match std::fs::read(path) {
            Ok(bytes) => {
                let ctype = mime_guess::from_path(path)
                    .first_raw()
                    .map(|s| s.to_string());
                let comp_ref = companion.as_ref().map(|(b, m)| (b.as_slice(), m.as_str()));
                match import_single_audio_file(
                    &state.db,
                    &state.storage,
                    &state.http_client,
                    &bytes,
                    &fname,
                    ctype.as_deref(),
                    artist_id,
                    &artist_name,
                    user.id,
                    None,
                    None,
                    None,
                    None,
                    req.download_allowed,
                    comp_ref,
                )
                .await
                {
                    Ok(_) => imported_count += 1,
                    Err(e) => failed.push(BatchImportError {
                        file: fname,
                        error: e.detail,
                    }),
                }
            }
            Err(e) => failed.push(BatchImportError {
                file: fname,
                error: e.to_string(),
            }),
        }
    }

    Ok(Json(serde_json::json!({
        "status": "completed",
        "directory": target.display().to_string(),
        "total_scanned": audio_paths.len(),
        "imported": imported_count,
        "failed_count": failed.len(),
        "failed_files": failed.into_iter().take(10).collect::<Vec<_>>()
    })))
}

pub async fn update_song(
    ArtistUser(user): ArtistUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
    mut multipart: Multipart,
) -> Result<Json<Song>, ApiError> {
    let song = fetch_song_by_id(&state.db, song_id, Some(user.id))
        .await?
        .ok_or_else(|| ApiError::not_found("Song not found"))?;

    let fallback_name = user.display_name.as_deref().unwrap_or(&user.username);
    let (artist_id, _) = get_or_create_artist_for_user(&state.db, user.id, fallback_name).await?;
    if song.artist.as_ref().map(|a| a.id) != Some(artist_id) && user.role != UserRole::ADMIN {
        return Err(ApiError::forbidden("You do not own this track"));
    }

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        if let Ok(val) = field.text().await {
            match name.as_str() {
                "title" if !val.trim().is_empty() => {
                    sqlx::query("UPDATE songs SET title = ? WHERE id = ?")
                        .bind(val.trim())
                        .bind(song_id)
                        .execute(&state.db)
                        .await
                        .map_err(|e| ApiError::internal(e.to_string()))?;
                }
                "genre" => {
                    sqlx::query("UPDATE songs SET genre = ? WHERE id = ?")
                        .bind(val.trim())
                        .bind(song_id)
                        .execute(&state.db)
                        .await
                        .map_err(|e| ApiError::internal(e.to_string()))?;
                }
                "track_number" => {
                    if let Ok(tn) = val.trim().parse::<i32>() {
                        sqlx::query("UPDATE songs SET track_number = ? WHERE id = ?")
                            .bind(tn)
                            .bind(song_id)
                            .execute(&state.db)
                            .await
                            .map_err(|e| ApiError::internal(e.to_string()))?;
                    }
                }
                "download_allowed" => {
                    let allowed = !matches!(val.trim().to_ascii_lowercase().as_str(), "false" | "0");
                    sqlx::query("UPDATE songs SET download_allowed = ? WHERE id = ?")
                        .bind(if allowed { 1 } else { 0 })
                        .bind(song_id)
                        .execute(&state.db)
                        .await
                        .map_err(|e| ApiError::internal(e.to_string()))?;
                }
                _ => {}
            }
        }
    }

    let updated = fetch_song_by_id(&state.db, song_id, Some(user.id))
        .await?
        .ok_or_else(|| ApiError::not_found("Song not found"))?;
    Ok(Json(updated))
}

pub async fn delete_song(
    ArtistUser(user): ArtistUser,
    State(state): State<AppState>,
    Path(song_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let song = fetch_song_by_id(&state.db, song_id, Some(user.id))
        .await?
        .ok_or_else(|| ApiError::not_found("Song not found"))?;

    let fallback_name = user.display_name.as_deref().unwrap_or(&user.username);
    let (artist_id, _) = get_or_create_artist_for_user(&state.db, user.id, fallback_name).await?;
    if song.artist.as_ref().map(|a| a.id) != Some(artist_id) && user.role != UserRole::ADMIN {
        return Err(ApiError::forbidden("You do not own this track"));
    }

    if state.storage.exists(&song.audio_key) {
        let _ = state.storage.delete(&song.audio_key);
    }

    sqlx::query("DELETE FROM songs WHERE id = ?")
        .bind(song_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}
