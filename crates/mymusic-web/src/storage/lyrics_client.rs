use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use js_sys::Reflect;
use mymusic_core::{parse_lrc, LyricsCreateRequest, LyricsData};
use rexie::TransactionMode;
use wasm_bindgen::JsValue;

use crate::api::{api_get, api_put_json, url_encode};
use crate::storage::offline_db::{open_db, LYRICS_STORE};

const LS_PREFIX: &str = "mymusic_lyrics_";

fn is_navigator_online() -> bool {
    web_sys::window()
        .map(|w| w.navigator().on_line())
        .unwrap_or(true)
}

pub async fn fetch_lyrics_from_lrclib(
    title: &str,
    artist: Option<&str>,
    duration: Option<f64>,
) -> Option<LyricsData> {
    if title.trim().is_empty() {
        return None;
    }

    let clean_title = title
        .trim()
        .trim_end_matches(|c| c == ' ')
        .to_string();
    let clean_artist = artist
        .unwrap_or("")
        .replace("Local Artist", "")
        .replace("Unknown Artist", "");
    let clean_artist = clean_artist.trim().to_string();

    // 1. Exact get query
    let mut url = format!(
        "https://lrclib.net/api/get?track_name={}",
        url_encode(&clean_title)
    );
    if !clean_artist.is_empty() {
        url.push_str(&format!("&artist_name={}", url_encode(&clean_artist)));
    }
    if let Some(d) = duration.filter(|&v| v > 0.0) {
        url.push_str(&format!("&duration={}", d.round() as i64));
    }

    if let Ok(resp) = Request::get(&url)
        .header("Accept", "application/json")
        .send()
        .await
    {
        if resp.ok() {
            if let Ok(data) = resp.json::<serde_json::Value>().await {
                if let Some(res) = build_lrclib_result(&data, &clean_title, &clean_artist, "LRCLIB") {
                    return Some(res);
                }
            }
        }
    }

    // 2. Fallback search endpoint
    let query = format!("{} {}", clean_title, clean_artist).trim().to_string();
    let search_url = format!("https://lrclib.net/api/search?q={}", url_encode(&query));
    if let Ok(resp) = Request::get(&search_url)
        .header("Accept", "application/json")
        .send()
        .await
    {
        if resp.ok() {
            if let Ok(list) = resp.json::<Vec<serde_json::Value>>().await {
                if !list.is_empty() {
                    let best = list
                        .iter()
                        .find(|r| {
                            r.get("syncedLyrics")
                                .and_then(|v| v.as_str())
                                .is_some_and(|s| !s.trim().is_empty())
                        })
                        .unwrap_or(&list[0]);
                    if let Some(res) =
                        build_lrclib_result(best, &clean_title, &clean_artist, "LRCLIB Search")
                    {
                        return Some(res);
                    }
                }
            }
        }
    }

    None
}

fn build_lrclib_result(
    data: &serde_json::Value,
    fallback_title: &str,
    fallback_artist: &str,
    source: &str,
) -> Option<LyricsData> {
    if let Some(synced) = data
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        let (_, lines) = parse_lrc(synced);
        return Some(LyricsData {
            id: 0,
            song_id: 0,
            title: Some(
                data.get("trackName")
                    .and_then(|v| v.as_str())
                    .unwrap_or(fallback_title)
                    .to_string(),
            ),
            artist: Some(
                data.get("artistName")
                    .and_then(|v| v.as_str())
                    .unwrap_or(fallback_artist)
                    .to_string(),
            ),
            synced: true,
            provider: Some(format!("{} (Synced)", source)),
            lines,
            raw_text: Some(synced.to_string()),
            lyrics_text: Some(synced.to_string()),
            updated_at: None,
        });
    }

    if let Some(plain) = data
        .get("plainLyrics")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        let (_, lines) = parse_lrc(plain);
        return Some(LyricsData {
            id: 0,
            song_id: 0,
            title: Some(
                data.get("trackName")
                    .and_then(|v| v.as_str())
                    .unwrap_or(fallback_title)
                    .to_string(),
            ),
            artist: Some(
                data.get("artistName")
                    .and_then(|v| v.as_str())
                    .unwrap_or(fallback_artist)
                    .to_string(),
            ),
            synced: false,
            provider: Some(format!("{} (Plain)", source)),
            lines,
            raw_text: Some(plain.to_string()),
            lyrics_text: Some(plain.to_string()),
            updated_at: None,
        });
    }

    None
}

pub async fn save_lyrics_offline(
    song_id: i64,
    lyrics_text: &str,
    title: Option<&str>,
    artist: Option<&str>,
) -> Result<LyricsData, String> {
    let clean = lyrics_text.trim();
    let (synced, lines) = parse_lrc(clean);

    let data = LyricsData {
        id: song_id,
        song_id,
        title: title.map(|s| s.to_string()),
        artist: artist.map(|s| s.to_string()),
        synced,
        provider: Some(if synced {
            "Synced LRC".to_string()
        } else {
            "User Lyrics".to_string()
        }),
        lines,
        raw_text: Some(clean.to_string()),
        lyrics_text: Some(clean.to_string()),
        updated_at: None,
    };

    let json = serde_json::to_string(&data).map_err(|e| e.to_string())?;
    let _ = LocalStorage::set(format!("{}{}", LS_PREFIX, song_id), &json);

    if let Ok(db) = open_db().await {
        let obj = js_sys::Object::new();
        let _ = Reflect::set(&obj, &"song_id".into(), &JsValue::from_f64(song_id as f64));
        let _ = Reflect::set(&obj, &"json".into(), &JsValue::from_str(&json));
        if let Ok(tx) = db.transaction(&[LYRICS_STORE], TransactionMode::ReadWrite) {
            if let Ok(store) = tx.store(LYRICS_STORE) {
                let _ = store.put(&obj.into(), None).await;
                let _ = tx.done().await;
            }
        }
    }

    // Also sync to backend server if it happens to exist (best-effort)
    if song_id < 100_000 {
        let req = LyricsCreateRequest {
            lyrics_text: clean.to_string(),
            synced: Some(synced),
            provider: data.provider.clone(),
        };
        let _ = api_put_json::<_, serde_json::Value>(&format!("/songs/{}/lyrics", song_id), &req).await;
    }

    Ok(data)
}

pub async fn get_lyrics_for_song(
    song_id: i64,
    title: Option<&str>,
    artist: Option<&str>,
    duration: Option<f64>,
) -> Option<LyricsData> {
    // 1. Check IndexedDB offline cache
    if let Ok(db) = open_db().await {
        if let Ok(tx) = db.transaction(&[LYRICS_STORE], TransactionMode::ReadOnly) {
            if let Ok(store) = tx.store(LYRICS_STORE) {
                if let Ok(Some(record)) = store.get(JsValue::from_f64(song_id as f64)).await {
                    if let Some(json_str) = Reflect::get(&record, &"json".into())
                        .ok()
                        .and_then(|v| v.as_string())
                    {
                        if let Ok(parsed) = serde_json::from_str::<LyricsData>(&json_str) {
                            if !parsed.lines.is_empty() || parsed.raw_text.is_some() {
                                return Some(parsed);
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Check localStorage fallback
    if let Ok(raw) = LocalStorage::get::<String>(format!("{}{}", LS_PREFIX, song_id)) {
        if let Ok(parsed) = serde_json::from_str::<LyricsData>(&raw) {
            if !parsed.lines.is_empty() || parsed.raw_text.is_some() {
                return Some(parsed);
            }
        }
    }

    // 3. Try server API if this is a server track ID
    if song_id < 100_000 {
        if let Ok(server_lrc) =
            api_get::<LyricsData>(&format!("/songs/{}/lyrics/parsed", song_id)).await
        {
            return Some(server_lrc);
        }
    }

    // 4. Online LRCLIB fallback & automatic offline persistence
    if is_navigator_online() {
        if let Some(t) = title {
            if let Some(mut lrclib) = fetch_lyrics_from_lrclib(t, artist, duration).await {
                lrclib.song_id = song_id;
                if let Some(raw) = lrclib.raw_text.clone() {
                    let _ = save_lyrics_offline(song_id, &raw, Some(t), artist).await;
                }
                return Some(lrclib);
            }
        }
    }

    None
}

pub async fn delete_lyrics_offline(song_id: i64) {
    LocalStorage::delete(format!("{}{}", LS_PREFIX, song_id));
    if let Ok(db) = open_db().await {
        if let Ok(tx) = db.transaction(&[LYRICS_STORE], TransactionMode::ReadWrite) {
            if let Ok(store) = tx.store(LYRICS_STORE) {
                let _ = store.delete(JsValue::from_f64(song_id as f64)).await;
                let _ = tx.done().await;
            }
        }
    }
}
