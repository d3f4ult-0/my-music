use chrono::Utc;
use mymusic_core::{extract_audio_metadata, is_synced_lrc, LyricsData, parse_lrc, Song};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use uuid::Uuid;

use crate::auth::ApiError;
use crate::routes::songs::fetch_song_by_id;
use crate::storage::LocalStorage;

/// Queries public LRCLIB API asynchronously without blocking startup or failing upload if offline.
pub async fn fetch_lyrics_from_lrclib(
    client: &reqwest::Client,
    song_id: i64,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration: Option<f64>,
) -> Option<(String, bool, String)> {
    if title.trim().is_empty() {
        return None;
    }

    let clean_title = title
        .trim()
        .trim_end_matches(|c| c == ' ')
        .to_string();
    let clean_artist = if artist.trim().eq_ignore_ascii_case("Local Artist")
        || artist.trim().eq_ignore_ascii_case("Unknown Artist")
    {
        ""
    } else {
        artist.trim()
    };

    // 1. Exact get query
    if !clean_artist.is_empty() {
        let mut params = vec![
            ("track_name", clean_title.clone()),
            ("artist_name", clean_artist.to_string()),
        ];
        if let Some(al) = album.filter(|s| !s.trim().is_empty()) {
            params.push(("album_name", al.trim().to_string()));
        }
        if let Some(d) = duration.filter(|&v| v > 0.0) {
            params.push(("duration", (d.round() as i64).to_string()));
        }

        if let Ok(resp) = client
            .get("https://lrclib.net/api/get")
            .query(&params)
            .header("User-Agent", "MyMusic-Rust/2.0 (https://github.com/my-music)")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(synced) = json.get("syncedLyrics").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                        return Some((synced.trim().to_string(), true, "lrclib".to_string()));
                    }
                    if let Some(plain) = json.get("plainLyrics").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                        return Some((plain.trim().to_string(), false, "lrclib".to_string()));
                    }
                }
            }
        }
    }

    // 2. Fallback /api/search
    let q = format!("{} {}", clean_title, clean_artist).trim().to_string();
    if let Ok(resp) = client
        .get("https://lrclib.net/api/search")
        .query(&[("q", q)])
        .header("User-Agent", "MyMusic-Rust/2.0 (https://github.com/my-music)")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(arr) = resp.json::<Vec<serde_json::Value>>().await {
                if !arr.is_empty() {
                    let best = arr
                        .iter()
                        .find(|r| r.get("syncedLyrics").and_then(|v| v.as_str()).is_some_and(|s| !s.trim().is_empty()))
                        .unwrap_or(&arr[0]);
                    if let Some(synced) = best.get("syncedLyrics").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                        return Some((synced.trim().to_string(), true, "lrclib".to_string()));
                    }
                    if let Some(plain) = best.get("plainLyrics").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                        return Some((plain.trim().to_string(), false, "lrclib".to_string()));
                    }
                }
            }
        }
    }

    let _ = song_id;
    None
}

pub async fn get_or_fetch_song_lyrics(
    pool: &SqlitePool,
    client: &reqwest::Client,
    song_id: i64,
    force_refresh: bool,
) -> Result<Option<LyricsData>, ApiError> {
    if !force_refresh {
        let existing = sqlx::query(
            "SELECT id, song_id, lyrics_text, synced, provider, updated_at FROM lyrics WHERE song_id = ?"
        )
        .bind(song_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        if let Some(r) = existing {
            let lyrics_text: String = r.get("lyrics_text");
            let synced: bool = r.get::<i64, _>("synced") != 0;
            let lines = if synced { parse_lrc(&lyrics_text).1 } else { Vec::new() };
            return Ok(Some(LyricsData {
                id: r.get("id"),
                song_id: r.get("song_id"),
                title: None,
                artist: None,
                synced,
                provider: r.get("provider"),
                lines,
                raw_text: Some(lyrics_text.clone()),
                lyrics_text: Some(lyrics_text),
                updated_at: Some(r.get("updated_at")),
            }));
        }
    }

    // Fetch song metadata to search LRCLIB
    let row = sqlx::query(
        r#"
        SELECT s.title, s.duration, a.name AS artist_name, al.title AS album_title
        FROM songs s
        LEFT JOIN artists a ON a.id = s.artist_id
        LEFT JOIN albums al ON al.id = s.album_id
        WHERE s.id = ?
        "#,
    )
    .bind(song_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let Some(r) = row else {
        return Err(ApiError::not_found("Song not found"));
    };

    let title: String = r.get("title");
    let duration: f64 = r.get("duration");
    let artist_name: Option<String> = r.get("artist_name");
    let album_title: Option<String> = r.get("album_title");

    if let Some((text, synced, provider)) = fetch_lyrics_from_lrclib(
        client,
        song_id,
        &title,
        artist_name.as_deref().unwrap_or(""),
        album_title.as_deref(),
        Some(duration),
    )
    .await
    {
        return Ok(Some(
            save_custom_lyrics(pool, song_id, &text, Some(synced), &provider).await?,
        ));
    }

    Ok(None)
}

pub async fn save_custom_lyrics(
    pool: &SqlitePool,
    song_id: i64,
    lyrics_text: &str,
    synced_override: Option<bool>,
    provider: &str,
) -> Result<LyricsData, ApiError> {
    let clean = lyrics_text.trim();
    let synced = synced_override.unwrap_or_else(|| is_synced_lrc(clean));
    let now_str = Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO lyrics (song_id, lyrics_text, synced, provider, updated_at)
        VALUES (?, ?, ?, ?, ?)
        ON CONFLICT(song_id) DO UPDATE SET
            lyrics_text = excluded.lyrics_text,
            synced = excluded.synced,
            provider = excluded.provider,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(song_id)
    .bind(clean)
    .bind(if synced { 1 } else { 0 })
    .bind(provider)
    .bind(&now_str)
    .execute(pool)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let row = sqlx::query(
        "SELECT id, song_id, lyrics_text, synced, provider, updated_at FROM lyrics WHERE song_id = ?",
    )
    .bind(song_id)
    .fetch_one(pool)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let lines = if synced { parse_lrc(clean).1 } else { Vec::new() };

    Ok(LyricsData {
        id: row.get("id"),
        song_id: row.get("song_id"),
        title: None,
        artist: None,
        synced,
        provider: row.get("provider"),
        lines,
        raw_text: Some(clean.to_string()),
        lyrics_text: Some(clean.to_string()),
        updated_at: Some(row.get("updated_at")),
    })
}

pub const ALLOWED_AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "m4a", "wav", "ogg"];

pub async fn get_or_create_artist_for_user(
    pool: &SqlitePool,
    user_id: i64,
    fallback_name: &str,
) -> Result<(i64, String), ApiError> {
    if let Some(row) = sqlx::query("SELECT id, name FROM artists WHERE user_id = ? LIMIT 1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    {
        return Ok((row.get("id"), row.get("name")));
    }

    let clean = if fallback_name.trim().is_empty() {
        "Local Studio".to_string()
    } else {
        fallback_name.trim().to_string()
    };

    get_or_create_artist_by_name(pool, &clean, Some(user_id)).await
}

pub async fn get_or_create_artist_by_name(
    pool: &SqlitePool,
    name: &str,
    default_user_id: Option<i64>,
) -> Result<(i64, String), ApiError> {
    let clean = if name.trim().is_empty() {
        "Various Artists"
    } else {
        name.trim()
    };

    if let Some(row) = sqlx::query("SELECT id, name FROM artists WHERE name = ? LIMIT 1")
        .bind(clean)
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    {
        return Ok((row.get("id"), row.get("name")));
    }

    let now_str = Utc::now().to_rfc3339();
    let img = mymusic_core::generate_album_cover_svg(clean, clean, "Artist");
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO artists (user_id, name, image_url, created_at) VALUES (?, ?, ?, ?) RETURNING id",
    )
    .bind(default_user_id)
    .bind(clean)
    .bind(&img)
    .bind(&now_str)
    .fetch_one(pool)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok((id, clean.to_string()))
}

#[allow(clippy::too_many_arguments)]
pub async fn import_single_audio_file(
    pool: &SqlitePool,
    storage: &LocalStorage,
    http_client: &reqwest::Client,
    audio_bytes: &[u8],
    filename: &str,
    content_type: Option<&str>,
    default_artist_id: i64,
    default_artist_name: &str,
    default_user_id: i64,
    album_id_override: Option<i64>,
    title_override: Option<&str>,
    genre_override: Option<&str>,
    track_number_override: Option<i32>,
    download_allowed: bool,
    companion_artwork: Option<(&[u8], &str)>,
) -> Result<Song, ApiError> {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if !ALLOWED_AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        return Err(ApiError::bad_request(format!(
            "Unsupported audio format '.{}'. Allowed: {:?}",
            ext, ALLOWED_AUDIO_EXTENSIONS
        )));
    }
    if audio_bytes.is_empty() {
        return Err(ApiError::bad_request("Audio file is empty"));
    }

    let meta = extract_audio_metadata(audio_bytes, filename, content_type);

    let song_title = title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&meta.title)
        .to_string();

    // Resolve Artist
    let (artist_id, artist_name) = if !meta.artist.trim().is_empty()
        && !meta.artist.trim().eq_ignore_ascii_case("Local Artist")
        && !meta.artist.trim().eq_ignore_ascii_case(default_artist_name)
    {
        get_or_create_artist_by_name(pool, &meta.artist, Some(default_user_id)).await?
    } else {
        (default_artist_id, default_artist_name.to_string())
    };

    // Resolve Album
    let mut resolved_album_id = album_id_override;
    if resolved_album_id.is_none() && !meta.album.trim().is_empty() {
        let album_title = meta.album.trim();
        let existing_album: Option<i64> =
            sqlx::query_scalar("SELECT id FROM albums WHERE artist_id = ? AND title = ? LIMIT 1")
                .bind(artist_id)
                .bind(album_title)
                .fetch_optional(pool)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?;

        if let Some(aid) = existing_album {
            resolved_album_id = Some(aid);
        } else {
            let now_str = Utc::now().to_rfc3339();
            let aid: i64 = sqlx::query_scalar(
                "INSERT INTO albums (artist_id, title, year, release_date, created_at) VALUES (?, ?, ?, ?, ?) RETURNING id",
            )
            .bind(artist_id)
            .bind(album_title)
            .bind(meta.year.map(|y| y as i32))
            .bind(&now_str)
            .bind(&now_str)
            .fetch_one(pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
            resolved_album_id = Some(aid);
        }
    }

    // Resolve Cover Artwork (Embedded -> Companion Folder Cover -> Aesthetic SVG Cover)
    let mut cover_url: Option<String> = None;
    let artwork_pair = meta
        .artwork_bytes
        .as_deref()
        .map(|b| (b, meta.artwork_mime.as_deref().unwrap_or("image/jpeg")))
        .or(companion_artwork);

    if let Some((art_bytes, art_mime)) = artwork_pair {
        if !art_bytes.is_empty() {
            let img_ext = if art_mime.contains("png") { "png" } else { "jpg" };
            let cover_key = format!("covers/{}/{}.{}", artist_id, Uuid::new_v4().simple(), img_ext);
            storage
                .upload(&cover_key, art_bytes)
                .map_err(ApiError::internal)?;
            let url = format!("/api/v1/storage/file?key={}", cover_key);
            if let Some(aid) = resolved_album_id {
                sqlx::query("UPDATE albums SET cover_url = COALESCE(cover_url, ?) WHERE id = ?")
                    .bind(&url)
                    .bind(aid)
                    .execute(pool)
                    .await
                    .map_err(|e| ApiError::internal(e.to_string()))?;
            }
            cover_url = Some(url);
        }
    }

    if cover_url.is_none() {
        let fallback_svg = mymusic_core::generate_album_cover_svg(&song_title, &artist_name, &meta.album);
        if let Some(aid) = resolved_album_id {
            sqlx::query("UPDATE albums SET cover_url = COALESCE(cover_url, ?) WHERE id = ?")
                .bind(&fallback_svg)
                .bind(aid)
                .execute(pool)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?;
        }
        cover_url = Some(fallback_svg);
    }

    // Store audio bytes
    let album_folder = resolved_album_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "singles".to_string());
    let storage_key = format!("audio/{}/{}/{}.{}", artist_id, album_folder, Uuid::new_v4().simple(), ext);
    storage
        .upload(&storage_key, audio_bytes)
        .map_err(ApiError::internal)?;

    let now_str = Utc::now().to_rfc3339();
    let final_genre = genre_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or(meta.genre);
    let final_track = track_number_override.or(meta.track_number.map(|n| n as i32));
    let disc = meta.disc_number.map(|d| d as i32).unwrap_or(1);

    let song_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO songs (
            artist_id, album_id, title, duration, track_number, disc_number,
            audio_key, cover_url, genre, release_date, download_allowed,
            codec, bitrate, sample_rate, channels, bit_depth, file_size_bytes, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        RETURNING id
        "#,
    )
    .bind(artist_id)
    .bind(resolved_album_id)
    .bind(&song_title)
    .bind(meta.duration_seconds)
    .bind(final_track)
    .bind(disc)
    .bind(&storage_key)
    .bind(&cover_url)
    .bind(&final_genre)
    .bind(&now_str)
    .bind(if download_allowed { 1 } else { 0 })
    .bind(&meta.codec)
    .bind(meta.bitrate.map(|b| b as i32))
    .bind(meta.sample_rate.map(|s| s as i32))
    .bind(meta.channels.map(|c| c as i32))
    .bind(meta.bit_depth.map(|b| b as i32))
    .bind(audio_bytes.len() as i64)
    .bind(&now_str)
    .fetch_one(pool)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    // Save embedded lyrics or best-effort LRCLIB lookup
    if let Some(embedded) = meta.lyrics.filter(|s| !s.trim().is_empty()) {
        let _ = save_custom_lyrics(pool, song_id, &embedded, None, "embedded_tag").await;
    } else {
        let _ = get_or_fetch_song_lyrics(pool, http_client, song_id, false).await;
    }

    fetch_song_by_id(pool, song_id, Some(default_user_id))
        .await?
        .ok_or_else(|| ApiError::internal("Newly inserted song could not be fetched"))
}
