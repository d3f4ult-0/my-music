pub mod auth;
pub mod config;
pub mod db;
pub mod metadata;
pub mod routes;
pub mod storage;

use axum::extract::State;
use axum::http::Method;
use axum::routing::get;
use axum::{Json, Router};
use mymusic_core::ConnectedPeer;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use config::AppConfig;
use storage::LocalStorage;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub storage: LocalStorage,
    pub config: AppConfig,
    pub http_client: reqwest::Client,
    pub peer_id: String,
    pub connected_peers: Arc<RwLock<HashMap<String, ConnectedPeer>>>,
}

impl AppState {
    pub fn new(db: SqlitePool, storage: LocalStorage, config: AppConfig) -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(6))
            .build()
            .unwrap_or_default();
        let peer_id = uuid::Uuid::new_v4().simple().to_string()[..8].to_string();

        Self {
            db,
            storage,
            config,
            http_client,
            peer_id,
            connected_peers: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

pub fn build_app(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any);

    let dist_dir = state.config.frontend_dist.clone();

    let mut router: Router<AppState> = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/health/database", get(ready))
        .merge(routes::auth::router())
        .merge(routes::songs::router())
        .merge(routes::albums::router())
        .merge(routes::artists::router())
        .merge(routes::playlists::router())
        .merge(routes::favorites::router())
        .merge(routes::history::router())
        .merge(routes::search::router())
        .merge(routes::home::router())
        .merge(routes::studio::router())
        .merge(routes::lyrics::router())
        .merge(routes::p2p::router())
        .merge(routes::reports::router())
        .merge(routes::admin::router())
        .merge(routes::storage::router())
        .merge(routes::library::router())
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    if let Some(dir) = dist_dir {
        let index_path = dir.join("index.html");
        let serve = ServeDir::new(dir).not_found_service(ServeFile::new(index_path));
        router = router.fallback_service(serve);
    } else {
        router = router.route("/", get(api_root));
    }

    router.with_state(state)
}

async fn api_root(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "name": "MyMusic Platform API (Rust)",
        "version": "2.0.0",
        "status": "online",
        "environment": state.config.environment,
        "peer_id": state.peer_id
    }))
}

async fn health(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "healthy",
        "storage": state.config.storage_provider,
        "environment": state.config.environment,
        "engine": "rust-axum"
    }))
}

async fn ready(State(state): State<AppState>) -> Json<serde_json::Value> {
    match sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.db)
        .await
    {
        Ok(_) => Json(serde_json::json!({ "status": "ready", "database": "connected" })),
        Err(e) => Json(serde_json::json!({ "status": "not_ready", "database": format!("error: {}", e) })),
    }
}
