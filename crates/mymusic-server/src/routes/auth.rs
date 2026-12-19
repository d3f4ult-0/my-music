use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use mymusic_core::{
    RefreshTokenRequest, RefreshTokenResponse, TokenResponse, UserLoginRequest, UserProfile,
    UserRegisterRequest, UserRole,
};
use serde::Deserialize;
use sqlx::Row;

use crate::auth::{
    create_access_token, create_refresh_token, decode_token, fetch_user_profile_by_id,
    hash_password, verify_password, ApiError, AuthUser,
};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct UserUpdateRequest {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/register", post(register))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/refresh", post(refresh_token))
        .route("/api/v1/auth/me", get(get_me).patch(update_me))
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<UserRegisterRequest>,
) -> Result<(StatusCode, Json<TokenResponse>), ApiError> {
    let username = req.username.trim();
    let email = req.email.trim().to_lowercase();

    if username.len() < 3 || username.len() > 50 {
        return Err(ApiError::bad_request("Username must be between 3 and 50 characters"));
    }
    if !email.contains('@') || !email.contains('.') {
        return Err(ApiError::bad_request("Invalid email format"));
    }
    if req.password.len() < 6 || req.password.len() > 128 {
        return Err(ApiError::bad_request("Password must be between 6 and 128 characters"));
    }

    let existing = sqlx::query("SELECT username, email FROM users WHERE username = ? OR email = ? LIMIT 1")
        .bind(username)
        .bind(&email)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    if let Some(row) = existing {
        let ex_user: String = row.get("username");
        if ex_user == username {
            return Err(ApiError::bad_request("Username is already taken"));
        }
        return Err(ApiError::bad_request("Email address is already registered"));
    }

    let pw_hash = hash_password(&req.password)?;
    let display_name = req
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(username)
        .to_string();
    let now_str = Utc::now().to_rfc3339();

    let user_id: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, display_name, role, is_active, created_at) VALUES (?, ?, ?, ?, ?, 1, ?) RETURNING id"
    )
    .bind(username)
    .bind(&email)
    .bind(&pw_hash)
    .bind(&display_name)
    .bind(req.role.as_str())
    .bind(&now_str)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    if req.role == UserRole::ARTIST || req.artist_name.is_some() {
        let mut artist_name = req
            .artist_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&display_name)
            .to_string();

        let existing_artist = sqlx::query("SELECT id, user_id FROM artists WHERE name = ? LIMIT 1")
            .bind(&artist_name)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        if let Some(arow) = existing_artist {
            let owner: Option<i64> = arow.get("user_id");
            let aid: i64 = arow.get("id");
            if owner.is_none() {
                sqlx::query("UPDATE artists SET user_id = ?, bio = COALESCE(?, bio) WHERE id = ?")
                    .bind(user_id)
                    .bind(&req.bio)
                    .bind(aid)
                    .execute(&state.db)
                    .await
                    .map_err(|e| ApiError::internal(e.to_string()))?;
            } else {
                artist_name = format!("{} ({})", artist_name, username);
                let img = mymusic_core::generate_album_cover_svg(&artist_name, &artist_name, "Artist");
                sqlx::query(
                    "INSERT INTO artists (user_id, name, bio, image_url, created_at) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(user_id)
                .bind(&artist_name)
                .bind(&req.bio)
                .bind(&img)
                .bind(&now_str)
                .execute(&state.db)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?;
            }
        } else {
            let img = mymusic_core::generate_album_cover_svg(&artist_name, &artist_name, "Artist");
            sqlx::query(
                "INSERT INTO artists (user_id, name, bio, image_url, created_at) VALUES (?, ?, ?, ?, ?)",
            )
            .bind(user_id)
            .bind(&artist_name)
            .bind(&req.bio)
            .bind(&img)
            .bind(&now_str)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        }
    }

    let profile = fetch_user_profile_by_id(&state.db, user_id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::internal("Registered user lookup failed"))?;

    let access_token = create_access_token(
        profile.id,
        &profile.username,
        &profile.role,
        &state.config.jwt_secret_key,
        state.config.jwt_access_token_expire_minutes,
    )?;
    let refresh_token = create_refresh_token(
        profile.id,
        &profile.username,
        &profile.role,
        &state.config.jwt_secret_key,
        state.config.jwt_refresh_token_expire_days,
    )?;

    Ok((
        StatusCode::CREATED,
        Json(TokenResponse {
            access_token,
            refresh_token,
            token_type: "bearer".to_string(),
            user: profile,
        }),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<UserLoginRequest>,
) -> Result<Json<TokenResponse>, ApiError> {
    let identity = req.username_or_email.trim();
    let row = sqlx::query(
        "SELECT id, password_hash, is_active FROM users WHERE username = ? OR email = ? LIMIT 1",
    )
    .bind(identity)
    .bind(identity.to_lowercase())
    .fetch_optional(&state.db)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let Some(r) = row else {
        return Err(ApiError::unauthorized("Incorrect username/email or password"));
    };

    let pw_hash: String = r.get("password_hash");
    if !verify_password(&req.password, &pw_hash) {
        return Err(ApiError::unauthorized("Incorrect username/email or password"));
    }
    if r.get::<i64, _>("is_active") == 0 {
        return Err(ApiError::forbidden("Account is deactivated"));
    }

    let uid: i64 = r.get("id");
    let profile = fetch_user_profile_by_id(&state.db, uid)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::unauthorized("User not found"))?;

    let access_token = create_access_token(
        profile.id,
        &profile.username,
        &profile.role,
        &state.config.jwt_secret_key,
        state.config.jwt_access_token_expire_minutes,
    )?;
    let refresh_token = create_refresh_token(
        profile.id,
        &profile.username,
        &profile.role,
        &state.config.jwt_secret_key,
        state.config.jwt_refresh_token_expire_days,
    )?;

    Ok(Json(TokenResponse {
        access_token,
        refresh_token,
        token_type: "bearer".to_string(),
        user: profile,
    }))
}

pub async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshTokenRequest>,
) -> Result<Json<RefreshTokenResponse>, ApiError> {
    let claims = decode_token(&req.refresh_token, &state.config.jwt_secret_key)
        .ok_or_else(|| ApiError::unauthorized("Invalid refresh token"))?;
    if claims.token_type != "refresh" {
        return Err(ApiError::unauthorized("Token is not a refresh token"));
    }
    let uid = claims
        .sub
        .parse::<i64>()
        .map_err(|_| ApiError::unauthorized("Invalid subject"))?;
    let profile = fetch_user_profile_by_id(&state.db, uid)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .filter(|u| u.is_active)
        .ok_or_else(|| ApiError::unauthorized("User unavailable"))?;

    let access_token = create_access_token(
        profile.id,
        &profile.username,
        &profile.role,
        &state.config.jwt_secret_key,
        state.config.jwt_access_token_expire_minutes,
    )?;

    Ok(Json(RefreshTokenResponse {
        access_token,
        token_type: "bearer".to_string(),
    }))
}

pub async fn get_me(AuthUser(user): AuthUser) -> Json<UserProfile> {
    Json(user)
}

pub async fn update_me(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
    Json(req): Json<UserUpdateRequest>,
) -> Result<Json<UserProfile>, ApiError> {
    if let Some(dn) = &req.display_name {
        sqlx::query("UPDATE users SET display_name = ? WHERE id = ?")
            .bind(dn.trim())
            .bind(user.id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    if let Some(av) = &req.avatar_url {
        sqlx::query("UPDATE users SET avatar_url = ? WHERE id = ?")
            .bind(av.trim())
            .bind(user.id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }

    let updated = fetch_user_profile_by_id(&state.db, user.id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("User not found"))?;
    Ok(Json(updated))
}
