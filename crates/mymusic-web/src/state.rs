use gloo_storage::{LocalStorage, Storage};
use mymusic_core::{fallback_dominant_color, OfflineTrack, Song, UserProfile, UserRole};
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::api::{api_get, api_post_empty, api_post_json, api_delete};
use crate::storage::offline_db::load_offline_tracks;

const VOLUME_STORAGE_KEY: &str = "mymusic_volume";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    #[allow(dead_code)]
    pub fn as_str(&self) -> &'static str {
        match self {
            RepeatMode::Off => "off",
            RepeatMode::All => "all",
            RepeatMode::One => "one",
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct AppStateContext {
    pub user: RwSignal<UserProfile>,
    pub route: RwSignal<String>,
    pub current_track: RwSignal<Option<Song>>,
    pub queue: RwSignal<Vec<Song>>,
    pub original_queue: RwSignal<Vec<Song>>,
    pub queue_index: RwSignal<Option<usize>>,
    pub is_playing: RwSignal<bool>,
    pub is_loading_audio: RwSignal<bool>,
    pub current_time: RwSignal<f64>,
    pub duration: RwSignal<f64>,
    pub seek_request: RwSignal<Option<f64>>,
    pub volume: RwSignal<f64>,
    pub is_muted: RwSignal<bool>,
    pub shuffle: RwSignal<bool>,
    pub repeat_mode: RwSignal<RepeatMode>,
    pub is_queue_open: RwSignal<bool>,
    pub is_lyrics_open: RwSignal<bool>,
    pub is_fullscreen_lyrics: RwSignal<bool>,
    pub is_mobile_full_player: RwSignal<bool>,
    pub is_eq_open: RwSignal<bool>,
    pub eq_version: RwSignal<u64>,
    pub dominant_color: RwSignal<String>,
    pub offline_tracks: RwSignal<Vec<OfflineTrack>>,
    pub playlist_target_song: RwSignal<Option<Song>>,
    pub report_target_song: RwSignal<Option<Song>>,
    pub lyrics_editor_song: RwSignal<Option<Song>>,
    pub manual_modal_open: RwSignal<bool>,
}

pub fn read_initial_hash_route() -> String {
    let Some(win) = web_sys::window() else {
        return "/".to_string();
    };
    let hash = win.location().hash().unwrap_or_default();
    normalize_hash(&hash)
}

pub fn normalize_hash(hash: &str) -> String {
    let trimmed = hash.trim().trim_start_matches('#');
    if trimmed.is_empty() {
        "/".to_string()
    } else if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{}", trimmed)
    }
}

pub fn provide_app_state() -> AppStateContext {
    let initial_vol = LocalStorage::get::<String>(VOLUME_STORAGE_KEY)
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .map(|v| v.clamp(0.0, 1.0))
        .unwrap_or(0.8);

    let ctx = AppStateContext {
        user: RwSignal::new(UserProfile {
            id: 1,
            username: "local_peer".to_string(),
            email: "local@device".to_string(),
            display_name: Some("Local Library".to_string()),
            avatar_url: None,
            role: UserRole::ADMIN,
            is_active: true,
            created_at: String::new(),
            artist_id: None,
            artist_name: None,
        }),
        route: RwSignal::new(read_initial_hash_route()),
        current_track: RwSignal::new(None),
        queue: RwSignal::new(Vec::new()),
        original_queue: RwSignal::new(Vec::new()),
        queue_index: RwSignal::new(None),
        is_playing: RwSignal::new(false),
        is_loading_audio: RwSignal::new(false),
        current_time: RwSignal::new(0.0),
        duration: RwSignal::new(0.0),
        seek_request: RwSignal::new(None),
        volume: RwSignal::new(initial_vol),
        is_muted: RwSignal::new(false),
        shuffle: RwSignal::new(false),
        repeat_mode: RwSignal::new(RepeatMode::Off),
        is_queue_open: RwSignal::new(false),
        is_lyrics_open: RwSignal::new(true),
        is_fullscreen_lyrics: RwSignal::new(false),
        is_mobile_full_player: RwSignal::new(false),
        is_eq_open: RwSignal::new(false),
        eq_version: RwSignal::new(0),
        dominant_color: RwSignal::new("#1e3a5f".to_string()),
        offline_tracks: RwSignal::new(Vec::new()),
        playlist_target_song: RwSignal::new(None),
        report_target_song: RwSignal::new(None),
        lyrics_editor_song: RwSignal::new(None),
        manual_modal_open: RwSignal::new(false),
    };

    provide_context(ctx);

    // Load initial offline IndexedDB library
    ctx.refresh_offline();

    // Watch browser hashchange events so Back / Forward work seamlessly
    if let Some(win) = web_sys::window() {
        let route_sig = ctx.route;
        let on_hash = Closure::<dyn FnMut()>::new(move || {
            route_sig.set(read_initial_hash_route());
        });
        let _ = win.add_event_listener_with_callback("hashchange", on_hash.as_ref().unchecked_ref());
        on_hash.forget();

        // Global keyboard shortcuts (Space, ArrowLeft, ArrowRight, N, P, M)
        let on_key = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
            if let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
                let tag = target.tag_name().to_uppercase();
                if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" || target.is_content_editable() {
                    return;
                }
            }

            match e.code().as_str() {
                "Space" => {
                    e.prevent_default();
                    ctx.toggle_play();
                }
                "ArrowLeft" => {
                    e.prevent_default();
                    let t = (ctx.current_time.get_untracked() - 5.0).max(0.0);
                    ctx.seek_to(t);
                }
                "ArrowRight" => {
                    e.prevent_default();
                    let dur = ctx.duration.get_untracked();
                    let max_t = if dur > 0.0 { dur } else { f64::INFINITY };
                    let t = (ctx.current_time.get_untracked() + 5.0).min(max_t);
                    ctx.seek_to(t);
                }
                "KeyN" if !e.meta_key() && !e.ctrl_key() => {
                    e.prevent_default();
                    ctx.next();
                }
                "KeyP" if !e.meta_key() && !e.ctrl_key() => {
                    e.prevent_default();
                    ctx.previous();
                }
                "KeyM" if !e.meta_key() && !e.ctrl_key() => {
                    e.prevent_default();
                    ctx.toggle_mute();
                }
                _ => {}
            }
        });
        let _ = win.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref());
        on_key.forget();
    }

    ctx
}

impl AppStateContext {
    pub fn navigate(&self, path: &str) {
        let target = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{}", path)
        };
        if let Some(win) = web_sys::window() {
            let _ = win.location().set_hash(&format!("#{}", target));
        }
        self.route.set(target);
    }

    pub fn go_back(&self) {
        if let Some(win) = web_sys::window() {
            if let Ok(h) = win.history() {
                let _ = h.back();
            }
        }
    }

    pub fn go_forward(&self) {
        if let Some(win) = web_sys::window() {
            if let Ok(h) = win.history() {
                let _ = h.forward();
            }
        }
    }

    pub fn refresh_offline(&self) {
        let sig = self.offline_tracks;
        wasm_bindgen_futures::spawn_local(async move {
            let list = load_offline_tracks().await;
            sig.set(list);
        });
    }

    pub fn update_dominant_color(&self, track: &Song) {
        let seed = track
            .cover_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&track.title);
        self.dominant_color
            .set(fallback_dominant_color(seed).to_string());
    }

    pub fn play_track(&self, track: Song, new_queue: Option<Vec<Song>>, index: Option<usize>) {
        let mut queue = new_queue.clone().unwrap_or_else(|| self.queue.get_untracked());
        let mut q_idx = index.or_else(|| queue.iter().position(|t| t.id == track.id));

        if q_idx.is_none() {
            queue.insert(0, track.clone());
            q_idx = Some(0);
        }

        if let Some(nq) = new_queue {
            self.original_queue.set(nq);
        }

        self.update_dominant_color(&track);
        self.queue.set(queue);
        self.queue_index.set(q_idx);
        self.duration.set(track.duration);
        self.current_time.set(0.0);
        self.is_loading_audio.set(true);
        self.current_track.set(Some(track));
        self.is_playing.set(true);
    }

    pub fn toggle_play(&self) {
        if self.current_track.get_untracked().is_none() {
            let q = self.queue.get_untracked();
            if let Some(first) = q.first().cloned() {
                self.play_track(first, Some(q), Some(0));
                return;
            }
        }
        self.is_playing.update(|p| *p = !*p);
    }

    pub fn next(&self) {
        let q = self.queue.get_untracked();
        if q.is_empty() {
            return;
        }
        if self.repeat_mode.get_untracked() == RepeatMode::One {
            self.seek_to(0.0);
            self.is_playing.set(true);
            return;
        }
        let current_idx = self.queue_index.get_untracked().unwrap_or(0);
        let mut next_idx = current_idx + 1;
        if next_idx >= q.len() {
            if self.repeat_mode.get_untracked() == RepeatMode::All {
                next_idx = 0;
            } else {
                self.is_playing.set(false);
                return;
            }
        }

        let next_track = q[next_idx].clone();
        self.update_dominant_color(&next_track);
        self.queue_index.set(Some(next_idx));
        self.current_time.set(0.0);
        self.duration.set(next_track.duration);
        self.current_track.set(Some(next_track));
        self.is_playing.set(true);
    }

    pub fn previous(&self) {
        if self.current_time.get_untracked() > 3.0 {
            self.seek_to(0.0);
            return;
        }
        let q = self.queue.get_untracked();
        if q.is_empty() {
            return;
        }
        let current_idx = self.queue_index.get_untracked().unwrap_or(0);
        let prev_idx = if current_idx > 0 {
            current_idx - 1
        } else {
            q.len() - 1
        };
        let prev_track = q[prev_idx].clone();
        self.update_dominant_color(&prev_track);
        self.queue_index.set(Some(prev_idx));
        self.current_time.set(0.0);
        self.duration.set(prev_track.duration);
        self.current_track.set(Some(prev_track));
        self.is_playing.set(true);
    }

    pub fn seek_to(&self, seconds: f64) {
        self.current_time.set(seconds);
        self.seek_request.set(Some(seconds));
    }

    pub fn set_volume(&self, v: f64) {
        let clamped = v.clamp(0.0, 1.0);
        let _ = LocalStorage::set(VOLUME_STORAGE_KEY, clamped.to_string());
        self.volume.set(clamped);
        self.is_muted.set(clamped == 0.0);
    }

    pub fn toggle_mute(&self) {
        self.is_muted.update(|m| *m = !*m);
    }

    pub fn toggle_shuffle(&self) {
        let currently_shuffled = self.shuffle.get_untracked();
        let current = self.current_track.get_untracked();
        if !currently_shuffled {
            let mut others: Vec<Song> = self
                .queue
                .get_untracked()
                .into_iter()
                .filter(|t| Some(t.id) != current.as_ref().map(|c| c.id))
                .collect();
            // Fisher-Yates shuffle via js_sys::Math::random()
            let len = others.len();
            if len > 1 {
                for i in (1..len).rev() {
                    let j = (js_sys::Math::random() * ((i + 1) as f64)).floor() as usize;
                    others.swap(i, j.min(i));
                }
            }
            let mut new_q = Vec::with_capacity(others.len() + 1);
            if let Some(c) = current {
                new_q.push(c);
            }
            new_q.extend(others);
            self.shuffle.set(true);
            self.queue.set(new_q);
            self.queue_index.set(Some(0));
        } else {
            let orig = self.original_queue.get_untracked();
            let idx = current
                .as_ref()
                .and_then(|c| orig.iter().position(|t| t.id == c.id))
                .unwrap_or(0);
            self.shuffle.set(false);
            self.queue.set(orig);
            self.queue_index.set(Some(idx));
        }
    }

    pub fn cycle_repeat(&self) {
        self.repeat_mode.update(|m| *m = m.cycle());
    }

    pub fn add_to_queue(&self, track: Song) {
        self.queue.update(|q| q.push(track.clone()));
        self.original_queue.update(|q| q.push(track));
    }

    pub fn remove_from_queue(&self, index: usize) {
        let mut q = self.queue.get_untracked();
        if index < q.len() {
            q.remove(index);
            self.queue.set(q);
            if let Some(cur) = self.queue_index.get_untracked() {
                if index < cur {
                    self.queue_index.set(Some(cur.saturating_sub(1)));
                }
            }
        }
    }

    pub fn clear_queue(&self) {
        if let Some(c) = self.current_track.get_untracked() {
            self.queue.set(vec![c.clone()]);
            self.original_queue.set(vec![c]);
            self.queue_index.set(Some(0));
        } else {
            self.queue.set(Vec::new());
            self.original_queue.set(Vec::new());
            self.queue_index.set(None);
        }
    }

    pub fn toggle_favorite(&self, track_id: i64) {
        let mut became_fav = false;
        self.current_track.update(|ct| {
            if let Some(ref mut s) = ct {
                if s.id == track_id {
                    s.is_favorite = !s.is_favorite;
                    became_fav = s.is_favorite;
                }
            }
        });
        let toggle_vec = |list: &mut Vec<Song>| {
            for s in list.iter_mut() {
                if s.id == track_id {
                    s.is_favorite = !s.is_favorite;
                }
            }
        };
        self.queue.update(toggle_vec);
        self.original_queue.update(toggle_vec);

        if track_id < 100_000 {
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(chk) = api_get::<serde_json::Value>(&format!("/favorites/{}/check", track_id)).await {
                    let is_fav = chk.get("is_favorite").and_then(|v| v.as_bool()).unwrap_or(false);
                    if is_fav {
                        let _ = api_delete(&format!("/favorites/{}", track_id)).await;
                    } else {
                        let _ = api_post_empty(&format!("/favorites/{}", track_id)).await;
                    }
                } else if became_fav {
                    let _ = api_post_json::<_, serde_json::Value>(&format!("/favorites/{}", track_id), &serde_json::json!({})).await;
                }
            });
        }
    }

    pub fn is_downloaded(&self, song_id: i64) -> bool {
        self.offline_tracks.with(|list| list.iter().any(|t| t.id == song_id))
    }
}

pub fn format_time(seconds: f64) -> String {
    if seconds.is_nan() || seconds < 0.0 {
        return "0:00".to_string();
    }
    let total = seconds.floor() as u64;
    let mins = total / 60;
    let secs = total % 60;
    format!("{}:{:02}", mins, secs)
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx + 1 < units.len() {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", val, units[idx])
    }
}

pub fn default_cover_fallback(title: &str, artist: &str, album: &str) -> String {
    mymusic_core::generate_album_cover_svg(title, artist, album)
}
