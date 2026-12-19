use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use mymusic_core::{AlbumBasic, AlbumDetail, ArtistDetail, ConnectedPeer, HomeFeed, ListeningHistoryItem, LyricsData, PeerListResponse, PeerNodeInfo, PlaylistBasic, PlaylistDetail, ReportItem, SearchResult, Song, SystemStats, TokenResponse};
use mymusic_server::config::AppConfig;
use mymusic_server::db::{init_pool, seed_database};
use mymusic_server::storage::LocalStorage;
use mymusic_server::{build_app, AppState};
use serde_json::json;
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_test_app() -> (axum::Router, TempDir) {
    let tmp = TempDir::new().expect("temp dir");
    let mut cfg = AppConfig::from_env();
    cfg.database_url = "sqlite::memory:".to_string();
    cfg.storage_local_path = tmp.path().join("storage");
    cfg.frontend_dist = None;

    let storage = LocalStorage::new(cfg.storage_local_path.clone()).expect("storage");
    let pool = init_pool(&cfg.database_url).await.expect("db");
    seed_database(&pool, &storage).await.expect("seed");

    let state = AppState::new(pool, storage, cfg);
    (build_app(state), tmp)
}

async fn json_body<T: serde::de::DeserializeOwned>(resp: axum::response::Response) -> T {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).expect("valid json")
}

#[tokio::test]
async fn test_full_platform_workflows() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Health & Ready checks
    let health_resp = app
        .clone()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(health_resp.status(), StatusCode::OK);

    let ready_resp = app
        .clone()
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ready_resp.status(), StatusCode::OK);

    // 2. Register & Login User
    let reg_payload = json!({
        "username": "rust_auditor",
        "email": "rust_auditor@test.com",
        "password": "StrongPassword123!",
        "display_name": "Rust Auditor",
        "role": "USER"
    });
    let reg_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(reg_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_resp.status(), StatusCode::CREATED);
    let reg_data: TokenResponse = json_body(reg_resp).await;
    assert_eq!(reg_data.user.username, "rust_auditor");
    let user_token = reg_data.access_token;

    // Login
    let login_payload = json!({
        "username_or_email": "rust_auditor@test.com",
        "password": "StrongPassword123!"
    });
    let login_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(login_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let _: TokenResponse = json_body(login_resp).await;

    // 3. Catalog: Songs, Albums, Artists
    let songs_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/songs?limit=20")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(songs_resp.status(), StatusCode::OK);
    let songs: Vec<Song> = json_body(songs_resp).await;
    assert_eq!(songs.len(), 15);
    let first_song = &songs[0];

    let albums_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/albums").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let albums: Vec<AlbumBasic> = json_body(albums_resp).await;
    assert_eq!(albums.len(), 5);

    let album_detail_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/albums/{}", albums[0].id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let album_detail: AlbumDetail = json_body(album_detail_resp).await;
    assert!(!album_detail.tracks.is_empty());

    // 4. HTTP 206 Partial Content Range Streaming
    let range_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/songs/{}/stream", first_song.id))
                .header(header::RANGE, "bytes=0-1023")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        range_resp.headers().get(header::CONTENT_LENGTH).unwrap(),
        "1024"
    );
    assert!(range_resp.headers().contains_key(header::CONTENT_RANGE));

    // 5. Download Permissions Gate (allowed vs restricted 403)
    let allowed_song = songs.iter().find(|s| s.download_allowed).unwrap();
    let restricted_song = songs.iter().find(|s| !s.download_allowed).unwrap();

    let dl_ok = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/songs/{}/download", allowed_song.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dl_ok.status(), StatusCode::OK);
    assert!(dl_ok.headers().contains_key(header::CONTENT_DISPOSITION));

    let dl_forbidden = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/songs/{}/download", restricted_song.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dl_forbidden.status(), StatusCode::FORBIDDEN);

    // 6. Favorites Flow
    let fav_add = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/favorites/{}", first_song.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fav_add.status(), StatusCode::OK);

    let fav_list_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/favorites")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let favs: Vec<Song> = json_body(fav_list_resp).await;
    assert!(favs.iter().any(|s| s.id == first_song.id));

    let fav_del = app
        .clone()
        .oneshot(
            Request::delete(format!("/api/v1/favorites/{}", first_song.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fav_del.status(), StatusCode::OK);

    // 7. Playlists CRUD + Add + Reorder
    let pl_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/playlists")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "name": "Rust Focus", "description": "Fast & Safe", "is_public": true })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pl_resp.status(), StatusCode::CREATED);
    let pl: PlaylistBasic = json_body(pl_resp).await;

    for s in [&songs[0], &songs[1]] {
        let r = app
            .clone()
            .oneshot(
                Request::post(format!("/api/v1/playlists/{}/songs", pl.id))
                    .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({ "song_id": s.id }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }

    let reorder = app
        .clone()
        .oneshot(
            Request::put(format!("/api/v1/playlists/{}/reorder", pl.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "song_ids": [songs[1].id, songs[0].id] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reorder.status(), StatusCode::OK);

    let pl_detail_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/playlists/{}", pl.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let pl_detail: PlaylistDetail = json_body(pl_detail_resp).await;
    assert_eq!(pl_detail.songs.len(), 2);
    assert_eq!(pl_detail.songs[0].id, songs[1].id);

    // 8. Threshold-gated Listening History
    let hist_sub_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/history")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "song_id": first_song.id, "progress_seconds": 5.0, "duration": 200.0, "completed": false })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let hist_sub: serde_json::Value = json_body(hist_sub_resp).await;
    assert_eq!(hist_sub["recorded"], false);

    let hist_ok_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/history")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "song_id": first_song.id, "progress_seconds": 45.0, "duration": 200.0, "completed": false })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let hist_ok: serde_json::Value = json_body(hist_ok_resp).await;
    assert_eq!(hist_ok["recorded"], true);

    let hist_list_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/history")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let hist_list: Vec<ListeningHistoryItem> = json_body(hist_list_resp).await;
    assert_eq!(hist_list.len(), 1);

    // 9. Global Search + Home Feed
    let search_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/search?q=Neon&limit=10")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let search: SearchResult = json_body(search_resp).await;
    assert!(!search.artists.is_empty() || !search.songs.is_empty());

    let home_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/home").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let home: HomeFeed = json_body(home_resp).await;
    assert!(!home.new_releases.is_empty());
    assert!(!home.popular_songs.is_empty());

    // 10. Artist Follow + Detail
    let artist_id = songs[0].artist.as_ref().unwrap().id;
    let follow_resp = app
        .clone()
        .oneshot(
            Request::post(format!("/api/v1/artists/{}/follow", artist_id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(follow_resp.status(), StatusCode::OK);

    let artist_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/artists/{}", artist_id))
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let artist_detail: ArtistDetail = json_body(artist_resp).await;
    assert!(artist_detail.is_following);

    // 11. Lyrics Put & Parsed Retrieval
    let lrc_put = app
        .clone()
        .oneshot(
            Request::put(format!("/api/v1/songs/{}/lyrics", songs[1].id))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "lyrics_text": "[00:01.00] First line\n[00:03.50] Second line" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(lrc_put.status(), StatusCode::OK);
    let parsed_lrc: LyricsData = json_body(lrc_put).await;
    assert!(parsed_lrc.synced);
    assert_eq!(parsed_lrc.lines.len(), 2);

    // 12. Admin Login, Moderation Report + Resolution, Stats
    let admin_login_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "username_or_email": "admin@mymusic.dev", "password": "DemoAdmin123!" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let admin_login: TokenResponse = json_body(admin_login_resp).await;
    let admin_token = admin_login.access_token;

    let rep_create = app
        .clone()
        .oneshot(
            Request::post("/api/v1/reports")
                .header(header::AUTHORIZATION, format!("Bearer {}", user_token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "song_id": first_song.id, "reason": "COPYRIGHT", "description": "Test audit" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rep_create.status(), StatusCode::CREATED);
    let rep: ReportItem = json_body(rep_create).await;

    let rep_resolve = app
        .clone()
        .oneshot(
            Request::patch(format!("/api/v1/reports/{}/resolve?action=resolve", rep.id))
                .header(header::AUTHORIZATION, format!("Bearer {}", admin_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rep_resolve.status(), StatusCode::OK);

    let stats_resp = app
        .clone()
        .oneshot(
            Request::get("/api/v1/admin/stats")
                .header(header::AUTHORIZATION, format!("Bearer {}", admin_token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let stats: SystemStats = json_body(stats_resp).await;
    assert_eq!(stats.songs, 15);
    assert_eq!(stats.pending_reports, 0);

    // 13. P2P Discovery & Manifest
    let peer_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/p2p/peer").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let peer_info: PeerNodeInfo = json_body(peer_resp).await;
    assert_eq!(peer_info.track_count, 15);

    let manifest_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/p2p/manifest").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let manifest: Vec<Song> = json_body(manifest_resp).await;
    assert_eq!(manifest.len(), 15);
}


fn build_minimal_wav(duration_ms: usize) -> Vec<u8> {
    let sample_rate: u32 = 8000;
    let num_samples: u32 = ((sample_rate as usize * duration_ms) / 1000).max(80) as u32;
    let data_bytes: u32 = num_samples * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    wav.resize(44 + data_bytes as usize, 0u8);
    wav
}

#[tokio::test]
async fn test_studio_upload_p2p_peers_and_spa_fallback() {
    let tmp = TempDir::new().expect("temp dir");
    let dist_dir = tmp.path().join("dist");
    std::fs::create_dir_all(&dist_dir).expect("dist dir");
    std::fs::write(
        dist_dir.join("index.html"),
        "<!doctype html><html><body>MyMusic Rust SPA</body></html>",
    )
    .expect("index html");

    let mut cfg = AppConfig::from_env();
    cfg.database_url = "sqlite::memory:".to_string();
    cfg.storage_local_path = tmp.path().join("storage");
    cfg.frontend_dist = Some(dist_dir);

    let storage = LocalStorage::new(cfg.storage_local_path.clone()).expect("storage");
    let pool = init_pool(&cfg.database_url).await.expect("db");
    seed_database(&pool, &storage).await.expect("seed");
    let app = build_app(AppState::new(pool, storage, cfg));

    // 1. Verify SPA root + client-side route fallback serve index.html
    let root_resp = app
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(root_resp.status(), StatusCode::OK);
    let root_bytes = root_resp.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&root_bytes).contains("MyMusic Rust SPA"));

    // 2. Zero-registration Studio WAV upload (no Bearer token -> local_peer ADMIN)
    let wav_bytes = build_minimal_wav(250);
    let boundary = "----mymusic-rust-boundary";
    let mut multipart_body = Vec::new();
    multipart_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nTest Tone WAV\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"download_allowed\"\r\n\r\ntrue\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"tone.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    multipart_body.extend_from_slice(&wav_bytes);
    multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let upload_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/studio/songs/upload")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(multipart_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_resp.status(), StatusCode::CREATED);
    let uploaded: Song = json_body(upload_resp).await;
    assert_eq!(uploaded.title, "Test Tone WAV");
    assert_eq!(uploaded.codec.as_deref(), Some("WAV"));
    assert!(uploaded.cover_url.is_some());

    let stream_resp = app
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/songs/{}/stream", uploaded.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stream_resp.status(), StatusCode::OK);

    // 3. P2P Peer connect, list, and disconnect
    let connect_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/p2p/peers/connect")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "peer_url": "192.168.1.44:8000", "name": "Studio Desktop" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(connect_resp.status(), StatusCode::OK);
    let peer: ConnectedPeer = json_body(connect_resp).await;
    assert_eq!(peer.peer_url, "http://192.168.1.44:8000");

    let list_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/p2p/peers").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let list: PeerListResponse = json_body(list_resp).await;
    assert_eq!(list.peers.len(), 1);

    let disconnect_resp = app
        .clone()
        .oneshot(
            Request::post("/api/v1/p2p/peers/disconnect")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "peer_url": "http://192.168.1.44:8000" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(disconnect_resp.status(), StatusCode::OK);

    let list_after_resp = app
        .clone()
        .oneshot(Request::get("/api/v1/p2p/peers").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let list_after: PeerListResponse = json_body(list_after_resp).await;
    assert!(list_after.peers.is_empty());
}
