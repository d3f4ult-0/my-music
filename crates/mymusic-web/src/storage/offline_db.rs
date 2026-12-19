use gloo_net::http::Request;
use js_sys::{Array, Reflect, Uint8Array};
use mymusic_core::{extract_audio_metadata, generate_album_cover_svg, ArtistBasic, OfflineTrack, Song};
use rexie::{ObjectStore, Rexie, TransactionMode};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, BlobPropertyBag, File, FileList, Url};

use crate::api::resolve_asset_url;
use crate::storage::lyrics_client::save_lyrics_offline;

const DB_NAME: &str = "mymusic_offline_db";
const DB_VERSION: u32 = 2;
pub const TRACKS_STORE: &str = "offline_tracks";
pub const LYRICS_STORE: &str = "offline_lyrics";

thread_local! {
    // Persistent blob URL cache for cover artwork so UI renders smoothly without revoking playback streams
    static COVER_URL_CACHE: RefCell<HashMap<i64, String>> = RefCell::new(HashMap::new());
}

pub async fn open_db() -> Result<Rexie, String> {
    Rexie::builder(DB_NAME)
        .version(DB_VERSION)
        .add_object_store(ObjectStore::new(TRACKS_STORE).key_path("id"))
        .add_object_store(ObjectStore::new(LYRICS_STORE).key_path("song_id"))
        .build()
        .await
        .map_err(|e| format!("IndexedDB open failed: {:?}", e))
}

fn stable_track_id(name: &str, size: f64) -> i64 {
    let mut hash: i64 = 0;
    let seed = format!("{}_{}", name, size as u64);
    for ch in seed.encode_utf16() {
        hash = hash.wrapping_shl(5).wrapping_sub(hash).wrapping_add(ch as i64);
    }
    100_000 + (hash.abs() % 89_000_000)
}

pub async fn load_offline_tracks() -> Vec<OfflineTrack> {
    let Ok(db) = open_db().await else {
        return Vec::new();
    };
    let Ok(tx) = db.transaction(&[TRACKS_STORE], TransactionMode::ReadOnly) else {
        return Vec::new();
    };
    let Ok(store) = tx.store(TRACKS_STORE) else {
        return Vec::new();
    };
    let Ok(records) = store.get_all(None, None).await else {
        return Vec::new();
    };

    let mut out = Vec::with_capacity(records.len());
    for item in records {
        let id = Reflect::get(&item, &"id".into())
            .ok()
            .and_then(|v| v.as_f64())
            .map(|v| v as i64)
            .unwrap_or(0);
        if id == 0 {
            continue;
        }

        let song_json = Reflect::get(&item, &"song_json".into())
            .ok()
            .and_then(|v| v.as_string());

        let mut song: Song = if let Some(raw) = song_json {
            serde_json::from_str(&raw).unwrap_or_else(|_| default_offline_song(id))
        } else if let Ok(js_song) = Reflect::get(&item, &"song".into()) {
            // Backward compatibility with existing v1 JS IndexedDB records
            if let Ok(json_val) = js_sys::JSON::stringify(&js_song) {
                serde_json::from_str(&json_val.as_string().unwrap_or_default())
                    .unwrap_or_else(|_| default_offline_song(id))
            } else {
                default_offline_song(id)
            }
        } else {
            default_offline_song(id)
        };

        // Never leave stale revoked blob URLs on Song
        if let Some(ref su) = song.stream_url {
            if !su.starts_with("http://") && !su.starts_with("https://") {
                song.stream_url = None;
            }
        }

        // Resolve cover artwork cleanly via persistent cache
        let cover_blob = Reflect::get(&item, &"cover_blob".into())
            .ok()
            .and_then(|v| v.dyn_into::<Blob>().ok());

        if let Some(cblob) = cover_blob {
            let cached = COVER_URL_CACHE.with(|c| c.borrow().get(&id).cloned());
            let cover_url = match cached {
                Some(u) => u,
                None => {
                    let u = Url::create_object_url_with_blob(&cblob).unwrap_or_default();
                    if !u.is_empty() {
                        COVER_URL_CACHE.with(|c| c.borrow_mut().insert(id, u.clone()));
                    }
                    u
                }
            };
            if !cover_url.is_empty() {
                song.cover_url = Some(cover_url);
            }
        } else {
            let needs_svg = match song.cover_url.as_deref() {
                None | Some("") | Some("/icon-512.png") => true,
                Some(s) if s.contains("unsplash") || s.starts_with("blob:") => true,
                _ => false,
            };
            if needs_svg {
                let artist_name = song
                    .artist
                    .as_ref()
                    .map(|a| a.name.as_str())
                    .unwrap_or("Local Artist");
                let album_name = song.album_title.as_deref().unwrap_or("Music");
                song.cover_url = Some(generate_album_cover_svg(&song.title, artist_name, album_name));
            }
        }

        let size_bytes = Reflect::get(&item, &"size_bytes".into())
            .ok()
            .and_then(|v| v.as_f64())
            .map(|v| v as u64)
            .unwrap_or(0);

        let downloaded_at = Reflect::get(&item, &"downloaded_at".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();

        out.push(OfflineTrack {
            id,
            song,
            downloaded_at,
            size_bytes,
        });
    }

    out
}

fn default_offline_song(id: i64) -> Song {
    Song {
        id,
        title: format!("Track {}", id),
        description: None,
        duration: 0.0,
        track_number: None,
        disc_number: Some(1),
        audio_key: format!("device_{}", id),
        cover_url: None,
        genre: None,
        release_date: None,
        download_allowed: true,
        stream_url: None,
        peer_origin: None,
        artist: Some(ArtistBasic {
            id,
            name: "Local Artist".to_string(),
            image_url: None,
        }),
        album_id: None,
        album_title: Some("Device Music".to_string()),
        is_favorite: false,
        codec: None,
        bitrate: None,
    }
}

pub async fn get_offline_track_blob(song_id: i64) -> Option<Blob> {
    let db = open_db().await.ok()?;
    let tx = db
        .transaction(&[TRACKS_STORE], TransactionMode::ReadOnly)
        .ok()?;
    let store = tx.store(TRACKS_STORE).ok()?;
    let record = store.get(JsValue::from_f64(song_id as f64)).await.ok()??;
    let blob_val = Reflect::get(&record, &"blob".into()).ok()?;
    blob_val.dyn_into::<Blob>().ok()
}

pub async fn remove_offline_track(song_id: i64) -> Result<(), String> {
    COVER_URL_CACHE.with(|c| {
        if let Some(u) = c.borrow_mut().remove(&song_id) {
            if u.starts_with("blob:") {
                let _ = Url::revoke_object_url(&u);
            }
        }
    });

    let db = open_db().await?;
    let tx = db
        .transaction(&[TRACKS_STORE], TransactionMode::ReadWrite)
        .map_err(|e| format!("{:?}", e))?;
    let store = tx.store(TRACKS_STORE).map_err(|e| format!("{:?}", e))?;
    store
        .delete(JsValue::from_f64(song_id as f64))
        .await
        .map_err(|e| format!("{:?}", e))?;
    tx.done().await.map_err(|e| format!("{:?}", e))?;
    Ok(())
}

pub async fn clear_all_offline_tracks() -> Result<(), String> {
    COVER_URL_CACHE.with(|c| {
        for (_, u) in c.borrow_mut().drain() {
            if u.starts_with("blob:") {
                let _ = Url::revoke_object_url(&u);
            }
        }
    });

    let db = open_db().await?;
    let tx = db
        .transaction(&[TRACKS_STORE], TransactionMode::ReadWrite)
        .map_err(|e| format!("{:?}", e))?;
    let store = tx.store(TRACKS_STORE).map_err(|e| format!("{:?}", e))?;
    store.clear().await.map_err(|e| format!("{:?}", e))?;
    tx.done().await.map_err(|e| format!("{:?}", e))?;
    Ok(())
}

fn is_supported_audio_file(name: &str, mime: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    mime.starts_with("audio/")
        || lower.ends_with(".mp3")
        || lower.ends_with(".flac")
        || lower.ends_with(".wav")
        || lower.ends_with(".m4a")
        || lower.ends_with(".aac")
        || lower.ends_with(".ogg")
        || lower.ends_with(".opus")
        || lower.ends_with(".wma")
}

pub async fn scan_device_files<F>(file_list: FileList, on_progress: F) -> Result<usize, String>
where
    F: Fn(usize, usize, String),
{
    let mut audio_files: Vec<File> = Vec::new();
    for i in 0..file_list.length() {
        if let Some(f) = file_list.item(i) {
            if is_supported_audio_file(&f.name(), &f.type_()) {
                audio_files.push(f);
            }
        }
    }

    if audio_files.is_empty() {
        return Err("No supported audio files found (.mp3, .flac, .wav, .m4a, .ogg)".to_string());
    }

    let db = open_db().await?;
    let total = audio_files.len();
    let mut imported = 0usize;

    for (idx, file) in audio_files.into_iter().enumerate() {
        let fname = file.name();
        on_progress(idx + 1, total, fname.clone());

        let file_size = file.size();
        let file_id = stable_track_id(&fname, file_size);
        let mime = file.type_();

        // Read audio bytes in WASM for lofty tag + cover artwork extraction
        let buf_js = wasm_bindgen_futures::JsFuture::from(file.array_buffer())
            .await
            .map_err(|e| format!("Failed reading file {}: {:?}", fname, e))?;
        let bytes = Uint8Array::new(&buf_js).to_vec();

        let meta = extract_audio_metadata(&bytes, &fname, Some(&mime));

        // Optional embedded image Blob
        let cover_blob: Option<Blob> = match (&meta.artwork_bytes, &meta.artwork_mime) {
            (Some(raw), Some(m)) if !raw.is_empty() => bytes_to_blob(raw, m).ok(),
            _ => None,
        };

        // Always persist clean audio Blob (use original File blob directly!)
        let song = Song {
            id: file_id,
            title: meta.title.clone(),
            description: Some(format!("Scanned from device: {}", fname)),
            duration: meta.duration_seconds,
            track_number: meta.track_number.map(|n| n as i32),
            disc_number: meta.disc_number.map(|n| n as i32).or(Some(1)),
            audio_key: format!("device_{}_{}", file_id, fname),
            cover_url: Some(meta.cover_data_url.clone()),
            genre: meta.genre.clone().or_else(|| Some("Device Audio".to_string())),
            release_date: None,
            download_allowed: false,
            stream_url: None,
            peer_origin: None,
            artist: Some(ArtistBasic {
                id: file_id,
                name: meta.artist.clone(),
                image_url: None,
            }),
            album_id: None,
            album_title: Some(meta.album.clone()),
            is_favorite: false,
            codec: Some(meta.codec.clone()),
            bitrate: meta.bitrate.map(|b| b as i32),
        };

        let record = js_sys::Object::new();
        let _ = Reflect::set(&record, &"id".into(), &JsValue::from_f64(file_id as f64));
        let song_json = serde_json::to_string(&song).unwrap_or_default();
        let _ = Reflect::set(&record, &"song_json".into(), &JsValue::from_str(&song_json));
        let _ = Reflect::set(&record, &"blob".into(), &file);
        if let Some(cb) = &cover_blob {
            let _ = Reflect::set(&record, &"cover_blob".into(), cb);
        }
        let now_iso = js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .unwrap_or_default();
        let _ = Reflect::set(&record, &"downloaded_at".into(), &JsValue::from_str(&now_iso));
        let _ = Reflect::set(&record, &"size_bytes".into(), &JsValue::from_f64(file_size));

        let tx = db
            .transaction(&[TRACKS_STORE], TransactionMode::ReadWrite)
            .map_err(|e| format!("{:?}", e))?;
        let store = tx.store(TRACKS_STORE).map_err(|e| format!("{:?}", e))?;
        store
            .put(&record.into(), None)
            .await
            .map_err(|e| format!("{:?}", e))?;
        tx.done().await.map_err(|e| format!("{:?}", e))?;

        // Persist embedded ID3/FLAC lyrics if present!
        if let Some(lrc) = meta.lyrics.filter(|s| !s.trim().is_empty()) {
            let _ = save_lyrics_offline(file_id, &lrc, Some(&meta.title), Some(&meta.artist)).await;
        }

        imported += 1;
    }

    Ok(imported)
}

pub async fn download_song_offline(song: Song) -> Result<(), String> {
    let url = match &song.stream_url {
        Some(su) if su.starts_with("http://") || su.starts_with("https://") => su.clone(),
        _ => resolve_asset_url(Some(&format!("/api/v1/songs/{}/download", song.id))),
    };

    let resp = Request::get(&url)
        .send()
        .await
        .map_err(|_| "Failed downloading audio stream".to_string())?;
    if !resp.ok() {
        return Err(format!("Download failed: HTTP {}", resp.status()));
    }
    let bytes = resp.binary().await.map_err(|e| e.to_string())?;
    let mime = resp
        .headers()
        .get("content-type")
        .unwrap_or_else(|| "audio/mpeg".to_string());
    let audio_blob = bytes_to_blob(&bytes, &mime)?;
    let size = bytes.len() as f64;

    let mut stored_song = song.clone();
    stored_song.stream_url = None;

    let db = open_db().await?;
    let record = js_sys::Object::new();
    let _ = Reflect::set(&record, &"id".into(), &JsValue::from_f64(song.id as f64));
    let song_json = serde_json::to_string(&stored_song).unwrap_or_default();
    let _ = Reflect::set(&record, &"song_json".into(), &JsValue::from_str(&song_json));
    let _ = Reflect::set(&record, &"blob".into(), &audio_blob);
    let now_iso = js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .unwrap_or_default();
    let _ = Reflect::set(&record, &"downloaded_at".into(), &JsValue::from_str(&now_iso));
    let _ = Reflect::set(&record, &"size_bytes".into(), &JsValue::from_f64(size));

    let tx = db
        .transaction(&[TRACKS_STORE], TransactionMode::ReadWrite)
        .map_err(|e| format!("{:?}", e))?;
    let store = tx.store(TRACKS_STORE).map_err(|e| format!("{:?}", e))?;
    store
        .put(&record.into(), None)
        .await
        .map_err(|e| format!("{:?}", e))?;
    tx.done().await.map_err(|e| format!("{:?}", e))?;

    Ok(())
}

fn bytes_to_blob(bytes: &[u8], mime: &str) -> Result<Blob, String> {
    let uint8 = Uint8Array::from(bytes);
    let arr = Array::new();
    arr.push(&uint8.buffer());
    let bag = BlobPropertyBag::new();
    bag.set_type(mime);
    Blob::new_with_u8_array_sequence_and_options(&arr, &bag)
        .map_err(|e| format!("Blob creation failed: {:?}", e))
}
