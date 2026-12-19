use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use mymusic_core::{
    ConnectPeerRequest, ConnectedPeer, DisconnectPeerRequest, PeerListResponse,
    PeerManifestProxyResponse, PeerNodeInfo, Song,
};
use serde::Deserialize;
use std::net::UdpSocket;

use crate::auth::ApiError;
use crate::routes::songs::{map_song_row, SONG_SELECT_SQL};
use crate::AppState;
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
pub struct ManifestQuery {
    pub peer_url: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/p2p/peer", get(get_peer_info))
        .route("/api/v1/p2p/manifest", get(get_manifest))
        .route("/api/v1/p2p/peers", get(list_peers))
        .route("/api/v1/p2p/peers/connect", post(connect_peer))
        .route("/api/v1/p2p/peers/disconnect", post(disconnect_peer))
        .route("/api/v1/p2p/peers/manifest", get(fetch_remote_manifest))
}

pub fn get_local_ip() -> String {
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

fn normalize_peer_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{}", trimmed)
    }
}

pub async fn get_peer_info(State(state): State<AppState>) -> Result<Json<PeerNodeInfo>, ApiError> {
    let track_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM songs")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let album_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM albums")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let artist_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM artists")
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let device_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "MyMusic-Rust-Node".to_string());

    Ok(Json(PeerNodeInfo {
        peer_id: state.peer_id.clone(),
        device_name,
        local_ip: get_local_ip(),
        port: state.config.port,
        track_count,
        album_count,
        artist_count,
        version: "2.0.0-rust".to_string(),
    }))
}

pub async fn get_manifest(State(state): State<AppState>) -> Result<Json<Vec<Song>>, ApiError> {
    let sql = format!("{} ORDER BY s.title ASC", SONG_SELECT_SQL);
    let rows = sqlx::query(&sql)
        .fetch_all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let empty = HashSet::new();
    let songs = rows.iter().map(|r| map_song_row(r, &empty)).collect();
    Ok(Json(songs))
}

pub async fn list_peers(State(state): State<AppState>) -> Json<PeerListResponse> {
    let map = state.connected_peers.read().await;
    Json(PeerListResponse {
        local_node: state.peer_id.clone(),
        local_ip: get_local_ip(),
        peers: map.values().cloned().collect(),
    })
}

pub async fn connect_peer(
    State(state): State<AppState>,
    Json(req): Json<ConnectPeerRequest>,
) -> Json<ConnectedPeer> {
    let clean_url = normalize_peer_url(&req.peer_url);
    let mut peer_data = ConnectedPeer {
        peer_url: clean_url.clone(),
        name: req.name.clone().unwrap_or_else(|| clean_url.clone()),
        peer_id: "remote-peer".to_string(),
        device_name: "LAN Peer".to_string(),
        track_count: 0,
        album_count: None,
        status: "unverified".to_string(),
    };

    if let Ok(resp) = state
        .http_client
        .get(format!("{}/api/v1/p2p/peer", clean_url))
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(info) = resp.json::<PeerNodeInfo>().await {
                peer_data.peer_id = info.peer_id;
                peer_data.device_name = info.device_name;
                peer_data.track_count = info.track_count;
                peer_data.album_count = Some(info.album_count);
                peer_data.status = "online".to_string();
            }
        }
    }

    let mut map = state.connected_peers.write().await;
    map.insert(clean_url, peer_data.clone());
    Json(peer_data)
}

pub async fn disconnect_peer(
    State(state): State<AppState>,
    Json(req): Json<DisconnectPeerRequest>,
) -> Json<serde_json::Value> {
    let clean_url = normalize_peer_url(&req.peer_url);
    let mut map = state.connected_peers.write().await;
    map.remove(&clean_url);
    Json(serde_json::json!({
        "status": "disconnected",
        "peer_url": clean_url
    }))
}

pub async fn fetch_remote_manifest(
    State(state): State<AppState>,
    Query(q): Query<ManifestQuery>,
) -> Result<Json<PeerManifestProxyResponse>, ApiError> {
    let clean_url = normalize_peer_url(&q.peer_url);
    let resp = state
        .http_client
        .get(format!("{}/api/v1/p2p/manifest", clean_url))
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| {
            ApiError::new(
                axum::http::StatusCode::BAD_GATEWAY,
                format!("Could not reach remote peer at {}: {}", clean_url, e),
            )
        })?;

    if !resp.status().is_success() {
        return Err(ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "Peer returned non-200 status",
        ));
    }

    let mut tracks: Vec<Song> = resp.json().await.map_err(|e| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            format!("Invalid manifest from peer: {}", e),
        )
    })?;

    for t in &mut tracks {
        if let Some(ref mut su) = t.stream_url {
            if su.starts_with('/') {
                *su = format!("{}{}", clean_url, su);
            }
        }
        if let Some(ref mut cu) = t.cover_url {
            if cu.starts_with('/') {
                *cu = format!("{}{}", clean_url, cu);
            }
        }
        t.peer_origin = Some(clean_url.clone());
    }

    Ok(Json(PeerManifestProxyResponse {
        peer_url: clean_url,
        tracks,
    }))
}
