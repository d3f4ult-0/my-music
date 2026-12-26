use gloo_storage::{LocalStorage, Storage};
use js_sys::{Array, Function, Object, Promise, Reflect};
use mymusic_core::{ArtistBasic, OfflineTrack, Song};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

const ANDROID_CACHE_KEY: &str = "mymusic_android_media_cache_v1";
const HIDDEN_MEDIA_IDS_KEY: &str = "mymusic_hidden_media_ids_v1";
pub const FIRST_LAUNCH_PERM_KEY: &str = "mymusic_audio_perm_prompted_v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioPermStatus {
    pub granted: bool,
    pub state: String,
    #[serde(default)]
    pub should_show_rationale: bool,
    #[serde(default)]
    pub sdk_int: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMediaTrack {
    media_id: i64,
    song_id: i64,
    title: String,
    artist: String,
    album: String,
    duration: f64,
    #[serde(default)]
    track_number: Option<i32>,
    #[serde(default)]
    disc_number: Option<i32>,
    #[serde(default)]
    album_id: i64,
    #[serde(default)]
    date_added: i64,
    #[serde(default)]
    size_bytes: u64,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    codec: String,
    #[serde(default)]
    content_uri: String,
    #[serde(default)]
    stream_url: String,
    #[serde(default)]
    cover_url: String,
}

fn get_local_music_plugin() -> Option<JsValue> {
    let win = web_sys::window()?;
    let cap = Reflect::get(&win, &"Capacitor".into()).ok()?;
    if cap.is_undefined() || cap.is_null() {
        return None;
    }
    let plugins = Reflect::get(&cap, &"Plugins".into()).ok()?;
    if plugins.is_undefined() || plugins.is_null() {
        return None;
    }
    let plugin = Reflect::get(&plugins, &"LocalMusic".into()).ok()?;
    if plugin.is_undefined() || plugin.is_null() {
        None
    } else {
        Some(plugin)
    }
}

pub fn is_android_local_music_available() -> bool {
    get_local_music_plugin().is_some()
}

async fn call_plugin(method: &str, arg: Option<JsValue>) -> Result<JsValue, String> {
    let plugin = get_local_music_plugin()
        .ok_or_else(|| "Android LocalMusic bridge not available".to_string())?;
    let func_val = Reflect::get(&plugin, &JsValue::from_str(method))
        .map_err(|e| format!("Plugin lookup failed for {}: {:?}", method, e))?;
    let func = func_val
        .dyn_ref::<Function>()
        .ok_or_else(|| format!("Plugin method {} is not callable", method))?;

    let call_res = match arg {
        Some(a) => func.call1(&plugin, &a),
        None => func.call0(&plugin),
    }
    .map_err(|e| format!("Plugin call {} threw: {:?}", method, e))?;

    let promise = call_res
        .dyn_into::<Promise>()
        .map_err(|_| format!("Plugin method {} did not return a Promise", method))?;

    JsFuture::from(promise)
        .await
        .map_err(|e| format!("Plugin call {} rejected: {:?}", method, e))
}

fn to_offline_track(raw: RawMediaTrack) -> OfflineTrack {
    let iso_date = if raw.date_added > 0 {
        js_sys::Date::new(&JsValue::from_f64((raw.date_added as f64) * 1000.0))
            .to_iso_string()
            .as_string()
            .unwrap_or_default()
    } else {
        String::new()
    };

    let audio_key = if raw.content_uri.is_empty() {
        format!("content://media/external/audio/media/{}", raw.media_id)
    } else {
        raw.content_uri
    };

    let stream_url = if raw.stream_url.is_empty() {
        format!("https://localhost/__local_audio__/{}", raw.media_id)
    } else {
        raw.stream_url
    };

    let cover_url = if raw.cover_url.is_empty() {
        format!(
            "https://localhost/__local_art__/{}/{}",
            raw.media_id, raw.album_id
        )
    } else {
        raw.cover_url
    };

    let desc = if raw.display_name.is_empty() {
        "Scanned from device MediaStore".to_string()
    } else {
        format!("Device Library • {}", raw.display_name)
    };

    let codec = if raw.codec.is_empty() {
        None
    } else {
        Some(raw.codec)
    };

    OfflineTrack {
        id: raw.song_id,
        song: Song {
            id: raw.song_id,
            title: raw.title,
            description: Some(desc),
            duration: raw.duration,
            track_number: raw.track_number,
            disc_number: raw.disc_number.or(Some(1)),
            audio_key,
            cover_url: Some(cover_url),
            genre: Some("Device Audio".to_string()),
            release_date: None,
            download_allowed: false,
            stream_url: Some(stream_url),
            peer_origin: None,
            artist: Some(ArtistBasic {
                id: raw.song_id,
                name: raw.artist,
                image_url: None,
            }),
            album_id: (raw.album_id > 0).then_some(raw.album_id),
            album_title: Some(raw.album),
            is_favorite: false,
            codec,
            bitrate: None,
        },
        downloaded_at: iso_date,
        size_bytes: raw.size_bytes,
    }
}

pub fn parse_tracks_payload(val: &JsValue) -> Vec<OfflineTrack> {
    let Ok(tracks_val) = Reflect::get(val, &"tracks".into()) else {
        return Vec::new();
    };
    let Ok(arr) = tracks_val.dyn_into::<Array>() else {
        return Vec::new();
    };
    let Ok(json_str) = js_sys::JSON::stringify(&arr) else {
        return Vec::new();
    };
    let Some(raw_json) = json_str.as_string() else {
        return Vec::new();
    };
    let parsed: Vec<RawMediaTrack> = serde_json::from_str(&raw_json).unwrap_or_default();
    parsed.into_iter().map(to_offline_track).collect()
}

pub fn load_cached_android_tracks_local() -> Vec<OfflineTrack> {
    LocalStorage::get::<String>(ANDROID_CACHE_KEY)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_cached_android_tracks_local(tracks: &[OfflineTrack]) {
    if let Ok(json) = serde_json::to_string(tracks) {
        let _ = LocalStorage::set(ANDROID_CACHE_KEY, json);
    }
}

pub fn get_hidden_android_ids() -> HashSet<i64> {
    LocalStorage::get::<String>(HIDDEN_MEDIA_IDS_KEY)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<i64>>(&raw).ok())
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

pub fn hide_android_track(song_id: i64) {
    let mut set = get_hidden_android_ids();
    set.insert(song_id);
    let vec: Vec<i64> = set.into_iter().collect();
    if let Ok(json) = serde_json::to_string(&vec) {
        let _ = LocalStorage::set(HIDDEN_MEDIA_IDS_KEY, json);
    }
}

pub fn clear_hidden_android_ids() {
    LocalStorage::delete(HIDDEN_MEDIA_IDS_KEY);
}

pub fn is_android_scanned_id(song_id: i64) -> bool {
    song_id >= 900_000_000
}

pub async fn check_android_audio_permission() -> Option<AudioPermStatus> {
    let val = call_plugin("checkAudioPermission", None).await.ok()?;
    let json = js_sys::JSON::stringify(&val).ok()?.as_string()?;
    serde_json::from_str(&json).ok()
}

pub async fn request_android_audio_permission() -> Option<AudioPermStatus> {
    let val = call_plugin("requestAudioPermission", None).await.ok()?;
    let json = js_sys::JSON::stringify(&val).ok()?.as_string()?;
    serde_json::from_str(&json).ok()
}

pub async fn open_android_app_settings() -> Result<(), String> {
    let _ = call_plugin("openAppSettings", None).await?;
    Ok(())
}

pub async fn get_cached_android_tracks() -> Result<Vec<OfflineTrack>, String> {
    let val = call_plugin("getCachedTracks", None).await?;
    let tracks = parse_tracks_payload(&val);
    if !tracks.is_empty() {
        save_cached_android_tracks_local(&tracks);
    }
    Ok(tracks)
}

pub async fn scan_android_library(force: bool) -> Result<(Vec<OfflineTrack>, Option<AudioPermStatus>), String> {
    let arg = Object::new();
    let _ = Reflect::set(&arg, &"force".into(), &JsValue::from_bool(force));
    let val = call_plugin("scanLibrary", Some(arg.into())).await?;

    let perm_needed = Reflect::get(&val, &"permissionRequired".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if perm_needed {
        let perm = js_sys::JSON::stringify(&val)
            .ok()
            .and_then(|s| s.as_string())
            .and_then(|s| serde_json::from_str::<AudioPermStatus>(&s).ok());
        return Ok((Vec::new(), perm));
    }

    let tracks = parse_tracks_payload(&val);
    save_cached_android_tracks_local(&tracks);
    Ok((tracks, None))
}

fn register_plugin_listener(event_name: &str, cb: &Closure<dyn FnMut(JsValue)>) {
    if let Some(plugin) = get_local_music_plugin() {
        if let Ok(add_listener) = Reflect::get(&plugin, &"addListener".into()) {
            if let Some(func) = add_listener.dyn_ref::<Function>() {
                let _ = func.call2(
                    &plugin,
                    &JsValue::from_str(event_name),
                    cb.as_ref().unchecked_ref(),
                );
                return;
            }
        }
    }
    if let Some(win) = web_sys::window() {
        if let Ok(cap) = Reflect::get(&win, &"Capacitor".into()) {
            if let Ok(add_listener) = Reflect::get(&cap, &"addListener".into()) {
                if let Some(func) = add_listener.dyn_ref::<Function>() {
                    let _ = func.call3(
                        &cap,
                        &JsValue::from_str("LocalMusic"),
                        &JsValue::from_str(event_name),
                        cb.as_ref().unchecked_ref(),
                    );
                }
            }
        }
    }
}

pub fn attach_android_library_listeners<FStart, FUpdate, FFail>(
    on_start: FStart,
    on_update: FUpdate,
    on_fail: FFail,
) where
    FStart: Fn() + 'static,
    FUpdate: Fn(Vec<OfflineTrack>) + 'static,
    FFail: Fn(String) + 'static,
{
    if !is_android_local_music_available() {
        return;
    }

    let cb_start = Closure::<dyn FnMut(JsValue)>::new(move |_: JsValue| {
        on_start();
    });
    register_plugin_listener("scanStarted", &cb_start);
    cb_start.forget();

    let cb_update = Closure::<dyn FnMut(JsValue)>::new(move |payload: JsValue| {
        let tracks = parse_tracks_payload(&payload);
        save_cached_android_tracks_local(&tracks);
        on_update(tracks);
    });
    register_plugin_listener("libraryUpdated", &cb_update);
    cb_update.forget();

    let cb_fail = Closure::<dyn FnMut(JsValue)>::new(move |payload: JsValue| {
        let msg = Reflect::get(&payload, &"error".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "Scan failed".to_string());
        on_fail(msg);
    });
    register_plugin_listener("scanFailed", &cb_fail);
    cb_fail.forget();
}
