use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use mymusic_core::{ListeningHistoryCreateRequest, Song};
use std::cell::RefCell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlAudioElement, Url};

use crate::api::{api_post_json, resolve_asset_url};
use crate::state::AppStateContext;
use crate::storage::offline_db::get_offline_track_blob;

thread_local! {
    // Isolated active blob URL lifecycle so page navigation NEVER revokes playing streams
    static ACTIVE_AUDIO_BLOB_URL: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAST_RESOLVED_TRACK_ID: RefCell<Option<i64>> = const { RefCell::new(None) };
    static MEDIA_SESSION_WIRED: RefCell<bool> = const { RefCell::new(false) };
}

pub fn revoke_previous_blob() {
    ACTIVE_AUDIO_BLOB_URL.with(|cell| {
        if let Some(old) = cell.borrow_mut().take() {
            let _ = Url::revoke_object_url(&old);
        }
    });
}

pub async fn resolve_track_stream_url(song: &Song) -> String {
    if let Some(ref su) = song.stream_url {
        if su.starts_with("http://") || su.starts_with("https://") || su.starts_with("data:") {
            revoke_previous_blob();
            return resolve_asset_url(Some(su));
        }
    }

    if let Some(blob) = get_offline_track_blob(song.id).await {
        if let Ok(new_url) = Url::create_object_url_with_blob(&blob) {
            ACTIVE_AUDIO_BLOB_URL.with(|cell| {
                let mut slot = cell.borrow_mut();
                if let Some(old) = slot.replace(new_url.clone()) {
                    if old != new_url {
                        let _ = Url::revoke_object_url(&old);
                    }
                }
            });
            return new_url;
        }
    }

    revoke_previous_blob();
    resolve_asset_url(Some(&format!("/api/v1/songs/{}/stream", song.id)))
}

pub fn update_android_media_session(track: &Song, is_playing: bool, state: AppStateContext) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let nav = win.navigator();
    let Ok(ms) = Reflect::get(&nav, &"mediaSession".into()) else {
        return;
    };
    if ms.is_undefined() || ms.is_null() {
        return;
    }

    // Build MediaMetadata cleanly using js_sys::Reflect
    if let Ok(meta_ctor) = Reflect::get(&win, &"MediaMetadata".into()) {
        if let Some(ctor) = meta_ctor.dyn_ref::<Function>() {
            let init = Object::new();
            let _ = Reflect::set(&init, &"title".into(), &JsValue::from_str(&track.title));
            let artist = track
                .artist
                .as_ref()
                .map(|a| a.name.as_str())
                .unwrap_or("Local Artist");
            let _ = Reflect::set(&init, &"artist".into(), &JsValue::from_str(artist));
            let album = track.album_title.as_deref().unwrap_or("Single");
            let _ = Reflect::set(&init, &"album".into(), &JsValue::from_str(album));

            let cover = resolve_asset_url(track.cover_url.as_deref());
            if !cover.is_empty() {
                let img = Object::new();
                let _ = Reflect::set(&img, &"src".into(), &JsValue::from_str(&cover));
                let _ = Reflect::set(&img, &"sizes".into(), &JsValue::from_str("512x512"));
                let _ = Reflect::set(&img, &"type".into(), &JsValue::from_str("image/png"));
                let arr = Array::new();
                arr.push(&img);
                let _ = Reflect::set(&init, &"artwork".into(), &arr);
            }

            if let Ok(metadata) = Reflect::construct(ctor, &Array::of1(&init)) {
                let _ = Reflect::set(&ms, &"metadata".into(), &metadata);
            }
        }
    }

    let pb_state = if is_playing { "playing" } else { "paused" };
    let _ = Reflect::set(&ms, &"playbackState".into(), &JsValue::from_str(pb_state));

    let already_wired = MEDIA_SESSION_WIRED.with(|w| {
        let prev = *w.borrow();
        *w.borrow_mut() = true;
        prev
    });

    if !already_wired {
        if let Ok(set_handler) = Reflect::get(&ms, &"setActionHandler".into()) {
            if let Some(f) = set_handler.dyn_ref::<Function>() {
                let register_simple = |action: &str, cb: Closure<dyn FnMut()>| {
                    let _ = f.call2(&ms, &JsValue::from_str(action), cb.as_ref().unchecked_ref());
                    cb.forget();
                };

                let s1 = state;
                register_simple("play", Closure::new(move || s1.is_playing.set(true)));

                let s2 = state;
                register_simple("pause", Closure::new(move || s2.is_playing.set(false)));

                let s3 = state;
                register_simple("previoustrack", Closure::new(move || s3.previous()));

                let s4 = state;
                register_simple("nexttrack", Closure::new(move || s4.next()));

                let s5 = state;
                let seekto = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                    if let Ok(val) = Reflect::get(&details, &"seekTime".into()) {
                        if let Some(sec) = val.as_f64() {
                            s5.seek_to(sec);
                        }
                    }
                });
                let _ = f.call2(&ms, &JsValue::from_str("seekto"), seekto.as_ref().unchecked_ref());
                seekto.forget();

                let s6 = state;
                let seekback = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                    let skip = Reflect::get(&details, &"seekOffset".into())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(10.0);
                    let t = (s6.current_time.get_untracked() - skip).max(0.0);
                    s6.seek_to(t);
                });
                let _ = f.call2(&ms, &JsValue::from_str("seekbackward"), seekback.as_ref().unchecked_ref());
                seekback.forget();

                let s7 = state;
                let seekfwd = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                    let skip = Reflect::get(&details, &"seekOffset".into())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(10.0);
                    let dur = s7.duration.get_untracked();
                    let max_t = if dur > 0.0 { dur } else { f64::INFINITY };
                    let t = (s7.current_time.get_untracked() + skip).min(max_t);
                    s7.seek_to(t);
                });
                let _ = f.call2(&ms, &JsValue::from_str("seekforward"), seekfwd.as_ref().unchecked_ref());
                seekfwd.forget();
            }
        }
    }
}

pub fn record_history_beacon(song_id: i64, progress: f64, duration: f64, completed: bool) {
    if song_id >= 100_000 {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let req = ListeningHistoryCreateRequest {
            song_id,
            progress_seconds: progress,
            duration,
            completed,
        };
        let _ = api_post_json::<_, serde_json::Value>("/history", &req).await;
    });
}

pub fn sync_audio_playback(audio: &HtmlAudioElement, is_playing: bool, state: AppStateContext) {
    if is_playing {
        crate::audio::equalizer::ensure_audio_context_running();
        if let Ok(promise) = audio.play() {
            let st = state;
            let on_err = Closure::<dyn FnMut(JsValue)>::new(move |err: JsValue| {
                let name = Reflect::get(&err, &"name".into())
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();
                if name == "NotAllowedError" {
                    st.is_playing.set(false);
                }
            });
            let _ = promise.catch(&on_err);
            on_err.forget();
        }
    } else {
        let _ = audio.pause();
    }
}
