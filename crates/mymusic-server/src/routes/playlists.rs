use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use mymusic_core::{
    PlaylistAddSongRequest, PlaylistBasic, PlaylistCreateRequest, PlaylistDetail,
    PlaylistReorderRequest, PlaylistUpdateRequest, UserRole,
};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{ApiError, AuthUser, OptionalUser};
use crate::routes::songs::{get_user_favorite_ids, map_song_row, SONG_SELECT_SQL};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct PlaylistsQuery {
    #[serde(default)]
    pub only_mine: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/playlists", get(list_playlists).post(create_playlist))
        .route(
            "/api/v1/playlists/{playlist_id}",
            get(get_playlist)
                .patch(update_playlist)
                .delete(delete_playlist),
        )
        .route("/api/v1/playlists/{playlist_id}/songs", post(add_song_to_playlist))
        .route(
            "/api/v1/playlists/{playlist_id}/songs/{song_id}",
            delete(remove_song_from_playlist),
        )
        .route("/api/v1/playlists/{playlist_id}/reorder", put(reorder_playlist))
}

pub async fn list_playlists(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Query(q): Query<PlaylistsQuery>,
) -> Result<Json<Vec<PlaylistBasic>>, ApiError> {
    let rows = if q.only_mine {
        let Some(u) = &user else {
            return Err(ApiError::unauthorized("Authentication required"));
        };
        sqlx::query(
            r#"
            SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
                   COALESCE(u.display_name, u.username) AS owner_name,
                   COUNT(ps.id) AS track_count
            FROM playlists p
            LEFT JOIN users u ON u.id = p.user_id
            LEFT JOIN playlist_songs ps ON ps.playlist_id = p.id
            WHERE p.user_id = ?
            GROUP BY p.id
            ORDER BY p.updated_at DESC
            "#,
        )
        .bind(u.id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    } else if let Some(u) = &user {
        sqlx::query(
            r#"
            SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
                   COALESCE(u.display_name, u.username) AS owner_name,
                   COUNT(ps.id) AS track_count
            FROM playlists p
            LEFT JOIN users u ON u.id = p.user_id
            LEFT JOIN playlist_songs ps ON ps.playlist_id = p.id
            WHERE p.is_public = 1 OR p.user_id = ?
            GROUP BY p.id
            ORDER BY p.updated_at DESC
            "#,
        )
        .bind(u.id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    } else {
        sqlx::query(
            r#"
            SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
                   COALESCE(u.display_name, u.username) AS owner_name,
                   COUNT(ps.id) AS track_count
            FROM playlists p
            LEFT JOIN users u ON u.id = p.user_id
            LEFT JOIN playlist_songs ps ON ps.playlist_id = p.id
            WHERE p.is_public = 1
            GROUP BY p.id
            ORDER BY p.updated_at DESC
            "#,
        )
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    };

    let res = rows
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
        .collect();

    Ok(Json(res))
}

pub async fn create_playlist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Json(req): Json<PlaylistCreateRequest>,
) -> Result<(StatusCode, Json<PlaylistBasic>), ApiError> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 255 {
        return Err(ApiError::bad_request("Playlist name must be 1..255 characters"));
    }

    let now_str = Utc::now().to_rfc3339();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO playlists (user_id, name, description, is_public, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(user.id)
    .bind(name)
    .bind(&req.description)
    .bind(if req.is_public { 1 } else { 0 })
    .bind(&now_str)
    .bind(&now_str)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok((
        StatusCode::CREATED,
        Json(PlaylistBasic {
            id,
            name: name.to_string(),
            description: req.description,
            cover_url: None,
            is_public: req.is_public,
            user_id: user.id,
            owner_name: Some(user.display_name.unwrap_or(user.username)),
            track_count: 0,
            created_at: now_str,
        }),
    ))
}

pub async fn get_playlist(
    OptionalUser(user): OptionalUser,
    State(state): State<AppState>,
    Path(playlist_id): Path<i64>,
) -> Result<Json<PlaylistDetail>, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
               COALESCE(u.display_name, u.username) AS owner_name
        FROM playlists p
        LEFT JOIN users u ON u.id = p.user_id
        WHERE p.id = ?
        LIMIT 1
        "#,
    )
    .bind(playlist_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let r = row.ok_or_else(|| ApiError::not_found("Playlist not found"))?;
    let is_public = r.get::<i64, _>("is_public") != 0;
    let owner_id: i64 = r.get("user_id");
    let uid = user.as_ref().map(|u| u.id);

    if !is_public && uid != Some(owner_id) {
        return Err(ApiError::forbidden("This playlist is private"));
    }

    let sql = format!(
        "{} JOIN playlist_songs ps ON ps.song_id = s.id WHERE ps.playlist_id = ? ORDER BY ps.position ASC, ps.id ASC",
        SONG_SELECT_SQL
    );
    let track_rows = sqlx::query(&sql)
        .bind(playlist_id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let fav_ids = get_user_favorite_ids(&state.db, uid).await;
    let songs: Vec<_> = track_rows.iter().map(|tr| map_song_row(tr, &fav_ids)).collect();
    let track_count = songs.len() as i64;

    Ok(Json(PlaylistDetail {
        id: r.get("id"),
        name: r.get("name"),
        description: r.get("description"),
        cover_url: r.get("cover_url"),
        is_public,
        user_id: owner_id,
        owner_name: r.get("owner_name"),
        track_count,
        created_at: r.get("created_at"),
        songs,
    }))
}

async fn ensure_playlist_owner(
    state: &AppState,
    playlist_id: i64,
    user_id: i64,
    role: &UserRole,
) -> Result<(), ApiError> {
    let owner_id: Option<i64> = sqlx::query_scalar("SELECT user_id FROM playlists WHERE id = ?")
        .bind(playlist_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let Some(oid) = owner_id else {
        return Err(ApiError::not_found("Playlist not found"));
    };
    if oid != user_id && *role != UserRole::ADMIN {
        return Err(ApiError::forbidden("You can only modify your own playlist"));
    }
    Ok(())
}

pub async fn update_playlist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(playlist_id): Path<i64>,
    Json(req): Json<PlaylistUpdateRequest>,
) -> Result<Json<PlaylistBasic>, ApiError> {
    ensure_playlist_owner(&state, playlist_id, user.id, &user.role).await?;
    let now_str = Utc::now().to_rfc3339();

    if let Some(name) = &req.name {
        sqlx::query("UPDATE playlists SET name = ?, updated_at = ? WHERE id = ?")
            .bind(name.trim())
            .bind(&now_str)
            .bind(playlist_id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    if let Some(desc) = &req.description {
        sqlx::query("UPDATE playlists SET description = ?, updated_at = ? WHERE id = ?")
            .bind(desc)
            .bind(&now_str)
            .bind(playlist_id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    if let Some(is_pub) = req.is_public {
        sqlx::query("UPDATE playlists SET is_public = ?, updated_at = ? WHERE id = ?")
            .bind(if is_pub { 1 } else { 0 })
            .bind(&now_str)
            .bind(playlist_id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    if let Some(cover) = &req.cover_url {
        sqlx::query("UPDATE playlists SET cover_url = ?, updated_at = ? WHERE id = ?")
            .bind(cover)
            .bind(&now_str)
            .bind(playlist_id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }

    let r = sqlx::query(
        r#"
        SELECT p.id, p.name, p.description, p.cover_url, p.is_public, p.user_id, p.created_at,
               COALESCE(u.display_name, u.username) AS owner_name, COUNT(ps.id) AS track_count
        FROM playlists p
        LEFT JOIN users u ON u.id = p.user_id
        LEFT JOIN playlist_songs ps ON ps.playlist_id = p.id
        WHERE p.id = ?
        GROUP BY p.id
        "#,
    )
    .bind(playlist_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(PlaylistBasic {
        id: r.get("id"),
        name: r.get("name"),
        description: r.get("description"),
        cover_url: r.get("cover_url"),
        is_public: r.get::<i64, _>("is_public") != 0,
        user_id: r.get("user_id"),
        owner_name: r.get("owner_name"),
        track_count: r.get("track_count"),
        created_at: r.get("created_at"),
    }))
}

pub async fn delete_playlist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(playlist_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    ensure_playlist_owner(&state, playlist_id, user.id, &user.role).await?;
    sqlx::query("DELETE FROM playlists WHERE id = ?")
        .bind(playlist_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_song_to_playlist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(playlist_id): Path<i64>,
    Json(req): Json<PlaylistAddSongRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_playlist_owner(&state, playlist_id, user.id, &user.role).await?;

    let song_exists: Option<i64> = sqlx::query_scalar("SELECT id FROM songs WHERE id = ?")
        .bind(req.song_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if song_exists.is_none() {
        return Err(ApiError::not_found("Song not found"));
    }

    let next_pos: i32 = if let Some(pos) = req.position {
        pos
    } else {
        let max_pos: Option<i32> =
            sqlx::query_scalar("SELECT MAX(position) FROM playlist_songs WHERE playlist_id = ?")
                .bind(playlist_id)
                .fetch_one(&state.db)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?;
        max_pos.map(|m| m + 1).unwrap_or(0)
    };

    sqlx::query("INSERT INTO playlist_songs (playlist_id, song_id, position) VALUES (?, ?, ?)")
        .bind(playlist_id)
        .bind(req.song_id)
        .bind(next_pos)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
        .bind(Utc::now().to_rfc3339())
        .bind(playlist_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({
        "status": "added",
        "playlist_id": playlist_id,
        "song_id": req.song_id,
        "position": next_pos
    })))
}

pub async fn remove_song_from_playlist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path((playlist_id, song_id)): Path<(i64, i64)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_playlist_owner(&state, playlist_id, user.id, &user.role).await?;
    sqlx::query("DELETE FROM playlist_songs WHERE playlist_id = ? AND song_id = ?")
        .bind(playlist_id)
        .bind(song_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(serde_json::json!({ "status": "removed", "song_id": song_id })))
}

pub async fn reorder_playlist(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Path(playlist_id): Path<i64>,
    Json(req): Json<PlaylistReorderRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    ensure_playlist_owner(&state, playlist_id, user.id, &user.role).await?;

    sqlx::query("DELETE FROM playlist_songs WHERE playlist_id = ?")
        .bind(playlist_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    for (idx, sid) in req.song_ids.iter().enumerate() {
        sqlx::query("INSERT INTO playlist_songs (playlist_id, song_id, position) VALUES (?, ?, ?)")
            .bind(playlist_id)
            .bind(sid)
            .bind(idx as i32)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }

    sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
        .bind(Utc::now().to_rfc3339())
        .bind(playlist_id)
        .execute(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    Ok(Json(serde_json::json!({ "status": "reordered", "playlist_id": playlist_id })))
}
