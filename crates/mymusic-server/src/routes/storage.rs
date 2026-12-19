use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde::Deserialize;

use crate::auth::ApiError;
use crate::routes::songs::build_range_audio_response;
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct StorageKeyQuery {
    pub key: String,
    pub filename: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/storage/file", get(get_file))
        .route("/api/v1/storage/stream", get(stream_file))
        .route("/api/v1/storage/download", get(download_file))
}

pub async fn get_file(
    State(state): State<AppState>,
    Query(q): Query<StorageKeyQuery>,
) -> Result<Response, ApiError> {
    if !state.storage.exists(&q.key) {
        return Err(ApiError::not_found("File not found"));
    }
    let size = state.storage.file_size(&q.key).map_err(ApiError::internal)?;
    let mime = state.storage.mime_for(&q.key);
    let data = state
        .storage
        .read_slice(&q.key, 0, size)
        .map_err(ApiError::internal)?;

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, size.to_string())
        .body(Body::from(data))
        .map_err(|e| ApiError::internal(e.to_string()))
}

pub async fn stream_file(
    State(state): State<AppState>,
    Query(q): Query<StorageKeyQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    build_range_audio_response(&state.storage, &q.key, &headers)
}

pub async fn download_file(
    State(state): State<AppState>,
    Query(q): Query<StorageKeyQuery>,
) -> Result<Response, ApiError> {
    if !state.storage.exists(&q.key) {
        return Err(ApiError::not_found("File not found"));
    }
    let size = state.storage.file_size(&q.key).map_err(ApiError::internal)?;
    let data = state
        .storage
        .read_slice(&q.key, 0, size)
        .map_err(ApiError::internal)?;
    let dl_name = q
        .filename
        .unwrap_or_else(|| q.key.split('/').next_back().unwrap_or("track.bin").to_string());

    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", dl_name),
        )
        .header(header::CONTENT_LENGTH, size.to_string())
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from(data))
        .map_err(|e| ApiError::internal(e.to_string()))
}
