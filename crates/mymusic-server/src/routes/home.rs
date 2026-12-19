use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{Local, Timelike};
use mymusic_core::{AlbumBasic, ArtistBasic, HomeFeed, Song};
use sqlx::Row;
use std::collections::HashSet;

use crate::auth::{ApiError, OptionalUser};
use crate::routes::songs::{get_user_favorite_ids, map_song_row, SONG_SELECT_SQL};
use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/home", get(get_home_feed))
}

pub async fn get_home_feed(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
) -> Result<Json<HomeFeed>, ApiError> {
    let hour = Local::now().hour();
    let base_greeting = if hour < 12 {
        "Good morning"
    } else if hour < 18 {
        "Good afternoon"
    } else {
        "Good evening"
    };

    let greeting = if let Some(dn) = user.as_ref().and_then(|u| u.display_name.as_deref()) {
        format!("{}, {}", base_greeting, dn)
    } else {
        base_greeting.to_string()
    };

    let uid = user.as_ref().map(|u| u.id);
    let fav_ids = get_user_favorite_ids(&state.db, uid).await;

    let mut recently_played: Vec<Song> = Vec::new();
    let mut favorites: Vec<Song> = Vec::new();

    if let Some(u_id) = uid {
        let hist_sql = format!(
            "{} JOIN listening_history h ON h.song_id = s.id WHERE h.user_id = ? ORDER BY h.played_at DESC LIMIT 20",
            SONG_SELECT_SQL
        );
        let hist_rows = sqlx::query(&hist_sql)
            .bind(u_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        let mut seen = HashSet::new();
        for r in &hist_rows {
            let s = map_song_row(r, &fav_ids);
            if seen.insert(s.id) {
                recently_played.push(s);
                if recently_played.len() >= 10 {
                    break;
                }
            }
        }

        let fav_sql = format!(
            "{} JOIN favorites f ON f.song_id = s.id WHERE f.user_id = ? ORDER BY f.created_at DESC LIMIT 10",
            SONG_SELECT_SQL
        );
        let fav_rows = sqlx::query(&fav_sql)
            .bind(u_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        favorites = fav_rows.iter().map(|r| map_song_row(r, &fav_ids)).collect();
    }

    let album_rows = sqlx::query(
        r#"
        SELECT al.id, al.title, al.cover_url, al.release_date, al.year, al.artist_id,
               ar.name AS artist_name, COUNT(s.id) AS track_count
        FROM albums al
        LEFT JOIN artists ar ON ar.id = al.artist_id
        LEFT JOIN songs s ON s.album_id = al.id
        GROUP BY al.id
        ORDER BY al.created_at DESC
        LIMIT 8
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let new_releases = album_rows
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

    let pop_sql = format!("{} ORDER BY s.id DESC LIMIT 10", SONG_SELECT_SQL);
    let pop_rows = sqlx::query(&pop_sql)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let popular_songs = pop_rows.iter().map(|r| map_song_row(r, &fav_ids)).collect();

    let artist_rows = sqlx::query("SELECT id, name, image_url FROM artists ORDER BY id ASC LIMIT 8")
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let featured_artists = artist_rows
        .iter()
        .map(|r| ArtistBasic {
            id: r.get("id"),
            name: r.get("name"),
            image_url: r.get("image_url"),
        })
        .collect();

    Ok(Json(HomeFeed {
        greeting,
        recently_played,
        favorites,
        new_releases,
        popular_songs,
        featured_artists,
    }))
}
