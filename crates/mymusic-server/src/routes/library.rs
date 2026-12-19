use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use mymusic_core::{AlbumBasic, ArtistBasic, Song};
use std::collections::HashSet;

use crate::auth::ApiError;
use crate::routes::songs::{map_song_row, SONG_SELECT_SQL};
use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/library/tracks", get(get_legacy_tracks))
        .route("/library/albums", get(get_legacy_albums))
        .route("/library/artists", get(get_legacy_artists))
}

pub async fn get_legacy_tracks(State(state): State<AppState>) -> Result<Json<Vec<Song>>, ApiError> {
    let sql = format!("{} ORDER BY s.title ASC", SONG_SELECT_SQL);
    let rows = sqlx::query(&sql)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let empty = HashSet::new();
    Ok(Json(rows.iter().map(|r| map_song_row(r, &empty)).collect()))
}

pub async fn get_legacy_albums(
    State(state): State<AppState>,
) -> Result<Json<Vec<AlbumBasic>>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT al.id, al.title, al.cover_url, al.release_date, al.year, al.artist_id,
               ar.name AS artist_name, COUNT(s.id) AS track_count
        FROM albums al
        LEFT JOIN artists ar ON ar.id = al.artist_id
        LEFT JOIN songs s ON s.album_id = al.id
        GROUP BY al.id
        ORDER BY al.title ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(
        rows.iter()
            .map(|r| AlbumBasic {
                id: sqlx::Row::get(r, "id"),
                title: sqlx::Row::get(r, "title"),
                cover_url: sqlx::Row::get(r, "cover_url"),
                release_date: sqlx::Row::get(r, "release_date"),
                year: sqlx::Row::get(r, "year"),
                artist_id: sqlx::Row::get(r, "artist_id"),
                artist_name: sqlx::Row::get(r, "artist_name"),
                track_count: Some(sqlx::Row::get(r, "track_count")),
            })
            .collect(),
    ))
}

pub async fn get_legacy_artists(
    State(state): State<AppState>,
) -> Result<Json<Vec<ArtistBasic>>, ApiError> {
    let rows = sqlx::query("SELECT id, name, image_url FROM artists ORDER BY name ASC")
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(
        rows.iter()
            .map(|r| ArtistBasic {
                id: sqlx::Row::get(r, "id"),
                name: sqlx::Row::get(r, "name"),
                image_url: sqlx::Row::get(r, "image_url"),
            })
            .collect(),
    ))
}
