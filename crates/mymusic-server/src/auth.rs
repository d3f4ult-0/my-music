use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use mymusic_core::{UserProfile, UserRole};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::AppState;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub detail: String,
}

impl ApiError {
    pub fn new(status: StatusCode, detail: impl Into<String>) -> Self {
        Self {
            status,
            detail: detail.into(),
        }
    }

    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, msg)
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, msg)
    }

    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, msg)
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, msg)
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "detail": self.detail })),
        )
            .into_response()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub username: String,
    pub role: String,
    pub token_type: String,
    pub exp: usize,
    pub iat: usize,
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::internal(format!("Password hashing error: {e}")))
}

pub fn verify_password(plain: &str, hashed: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hashed) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

pub fn create_access_token(
    user_id: i64,
    username: &str,
    role: &UserRole,
    secret: &str,
    expire_minutes: i64,
) -> Result<String, ApiError> {
    let now = Utc::now();
    let exp = (now + Duration::minutes(expire_minutes)).timestamp() as usize;
    let claims = JwtClaims {
        sub: user_id.to_string(),
        username: username.to_string(),
        role: role.as_str().to_string(),
        token_type: "access".to_string(),
        exp,
        iat: now.timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| ApiError::internal(format!("JWT encode failed: {e}")))
}

pub fn create_refresh_token(
    user_id: i64,
    username: &str,
    role: &UserRole,
    secret: &str,
    expire_days: i64,
) -> Result<String, ApiError> {
    let now = Utc::now();
    let exp = (now + Duration::days(expire_days)).timestamp() as usize;
    let claims = JwtClaims {
        sub: user_id.to_string(),
        username: username.to_string(),
        role: role.as_str().to_string(),
        token_type: "refresh".to_string(),
        exp,
        iat: now.timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| ApiError::internal(format!("JWT encode failed: {e}")))
}

pub fn decode_token(token: &str, secret: &str) -> Option<JwtClaims> {
    decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|d| d.claims)
    .ok()
}

pub async fn fetch_user_profile_by_id(
    pool: &sqlx::SqlitePool,
    user_id: i64,
) -> Result<Option<UserProfile>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT u.id, u.username, u.email, u.display_name, u.avatar_url, u.role, u.is_active, u.created_at,
               a.id AS artist_id, a.name AS artist_name
        FROM users u
        LEFT JOIN artists a ON a.user_id = u.id
        WHERE u.id = ?
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserProfile {
        id: r.get("id"),
        username: r.get("username"),
        email: r.get("email"),
        display_name: r.get("display_name"),
        avatar_url: r.get("avatar_url"),
        role: UserRole::from_str_lossy(r.get::<&str, _>("role")),
        is_active: r.get::<i64, _>("is_active") != 0,
        created_at: r.get("created_at"),
        artist_id: r.get("artist_id"),
        artist_name: r.get("artist_name"),
    }))
}

fn extract_bearer(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
}

pub async fn get_or_create_local_peer(pool: &sqlx::SqlitePool) -> Result<UserProfile, ApiError> {
    if let Some(row) = sqlx::query("SELECT id FROM users WHERE username = 'local_peer' LIMIT 1")
        .fetch_optional(pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    {
        let id: i64 = row.get("id");
        if let Some(profile) = fetch_user_profile_by_id(pool, id)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?
        {
            return Ok(profile);
        }
    }

    let now_str = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT OR IGNORE INTO users (username, email, password_hash, display_name, role, is_active, created_at) VALUES ('local_peer', 'peer@local.mymusic', 'peer_local_auth', 'Local Library', 'ADMIN', 1, ?)",
    )
    .bind(&now_str)
    .execute(pool)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'local_peer' LIMIT 1")
        .fetch_one(pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    fetch_user_profile_by_id(pool, uid)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::internal("Failed creating local peer user"))
}

#[derive(Debug, Clone)]
pub struct OptionalUser(pub Option<UserProfile>);

impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        if let Some(token) = extract_bearer(parts) {
            if let Some(claims) = decode_token(token, &state.config.jwt_secret_key) {
                if claims.token_type == "access" {
                    if let Ok(uid) = claims.sub.parse::<i64>() {
                        if let Some(user) = fetch_user_profile_by_id(&state.db, uid)
                            .await
                            .map_err(|e| ApiError::internal(e.to_string()))?
                            .filter(|u| u.is_active)
                        {
                            return Ok(OptionalUser(Some(user)));
                        }
                    }
                }
            }
        }
        let local = get_or_create_local_peer(&state.db).await?;
        Ok(OptionalUser(Some(local)))
    }
}

#[derive(Debug, Clone)]
pub struct AuthUser(pub UserProfile);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        if let Some(token) = extract_bearer(parts) {
            let claims = decode_token(token, &state.config.jwt_secret_key)
                .ok_or_else(|| ApiError::unauthorized("Invalid or expired token"))?;
            if claims.token_type != "access" {
                return Err(ApiError::unauthorized("Invalid token type"));
            }
            let uid = claims
                .sub
                .parse::<i64>()
                .map_err(|_| ApiError::unauthorized("Invalid token subject"))?;
            let user = fetch_user_profile_by_id(&state.db, uid)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?
                .ok_or_else(|| ApiError::unauthorized("User account not found"))?;
            if !user.is_active {
                return Err(ApiError::forbidden("Account is deactivated"));
            }
            return Ok(AuthUser(user));
        }

        // Zero-registration fallback: use default local_peer profile
        let local = get_or_create_local_peer(&state.db).await?;
        Ok(AuthUser(local))
    }
}

#[derive(Debug, Clone)]
pub struct ArtistUser(pub UserProfile);

impl FromRequestParts<AppState> for ArtistUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        if user.role != UserRole::ARTIST && user.role != UserRole::ADMIN {
            return Err(ApiError::forbidden("Artist or Admin role required"));
        }
        Ok(ArtistUser(user))
    }
}

#[derive(Debug, Clone)]
pub struct AdminUser(pub UserProfile);

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        if user.role != UserRole::ADMIN {
            return Err(ApiError::forbidden("Administrator privileges required"));
        }
        Ok(AdminUser(user))
    }
}
