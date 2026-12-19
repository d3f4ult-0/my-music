use leptos::prelude::*;
use mymusic_core::{LyricsData, Song, EQUALIZER_PRESETS};
use wasm_bindgen::JsCast;
use web_sys::{HtmlAudioElement, HtmlInputElement};

use crate::api::resolve_asset_url;
use crate::audio::equalizer::{
    apply_eq_preset, connect_audio_element, get_eq_settings, reset_eq_flat, set_eq_band_gain,
    set_eq_bass_boost, set_eq_enabled,
};
use crate::audio::player::{
    record_history_beacon, resolve_track_stream_url, sync_audio_playback, update_android_media_session,
};
use crate::components::icons::{
    ChevronDownIcon, DownloadIcon, HeartIcon, ListMusicIcon, MaximizeIcon, MicIcon, MusicIcon,
    PauseIcon, PlayIcon, PlusIcon, Repeat1Icon, RepeatIcon, ShuffleIcon, SkipBackIcon,
    SkipForwardIcon, SlidersIcon, TrashIcon, Volume2Icon, VolumeXIcon, XIcon, ZapIcon,
};
use crate::components::lyrics::LyricsEditorModal;
use crate::state::{format_time, AppStateContext, RepeatMode};
use crate::storage::lyrics_client::get_lyrics_for_song;
use crate::storage::offline_db::download_song_offline;

#[component]
pub fn EqualizerModal() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    view! {
        <Show when=move || state.is_eq_open.get()>
            {move || {
                let _v = state.eq_version.get();
                let settings = get_eq_settings();
                let enabled = settings.enabled;
                let preset_active = settings.preset.clone();
                let bass_boost = settings.bass_boost;
                let bands = settings.bands.clone();

                view! {
                    <div
                        class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm select-none"
                        on:click=move |_| state.is_eq_open.set(false)
                    >
                        <div
                            class="w-full max-w-lg bg-[#18191c] border border-neutral-700/60 rounded-2xl p-5 shadow-2xl flex flex-col space-y-5 max-h-[90vh] overflow-y-auto"
                            on:click=move |e| e.stop_propagation()
                        >
                            // Header
                            <div class="flex items-center justify-between border-b border-neutral-800 pb-3">
                                <div class="flex items-center gap-2.5">
                                    <div class="p-2 rounded-lg bg-primary/20 text-primary">
                                        <SlidersIcon size=20 />
                                    </div>
                                    <div>
                                        <h3 class="font-bold text-base text-white">"Equalizer"</h3>
                                        <p class="text-xs text-neutral-400">"5-Band Web Audio & Deep Bass Response"</p>
                                    </div>
                                </div>

                                <div class="flex items-center gap-3">
                                    <button
                                        on:click=move |_| {
                                            set_eq_enabled(!enabled);
                                            state.eq_version.update(|n| *n += 1);
                                        }
                                        class=format!(
                                            "px-3 py-1 rounded-full text-xs font-bold transition-colors {}",
                                            if enabled { "bg-primary text-black" } else { "bg-neutral-700 text-neutral-300" }
                                        )
                                    >
                                        {if enabled { "Enabled" } else { "Bypass" }}
                                    </button>
                                    <button
                                        on:click=move |_| state.is_eq_open.set(false)
                                        class="p-1.5 rounded-lg text-neutral-400 hover:text-white hover:bg-neutral-800"
                                    >
                                        <XIcon size=18 />
                                    </button>
                                </div>
                            </div>

                            // Presets
                            <div>
                                <div class="text-xs font-semibold text-neutral-400 uppercase tracking-wider mb-2">"Presets"</div>
                                <div class="flex items-center gap-2 overflow-x-auto pb-1 scrollbar-none">
                                    {EQUALIZER_PRESETS.iter().map(|(name, _)| {
                                        let pname = *name;
                                        let is_act = preset_active == pname;
                                        view! {
                                            <button
                                                disabled=!enabled
                                                on:click=move |_| {
                                                    apply_eq_preset(pname);
                                                    state.eq_version.update(|n| *n += 1);
                                                }
                                                class=format!(
                                                    "px-3 py-1.5 rounded-full text-xs font-medium whitespace-nowrap transition-all {} {}",
                                                    if is_act { "bg-primary text-black font-bold" } else { "bg-neutral-800 text-neutral-300 hover:bg-neutral-700" },
                                                    if !enabled { "opacity-50" } else { "" }
                                                )
                                            >
                                                {pname}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>

                            // Deep Bass Boost
                            <div class="bg-neutral-900/80 p-3.5 rounded-xl border border-neutral-800">
                                <div class="flex items-center justify-between mb-2">
                                    <div class="flex items-center gap-2 text-xs font-semibold text-neutral-200">
                                        <ZapIcon size=15 class="text-amber-400" />
                                        <span>"Deep Bass Boost"</span>
                                    </div>
                                    <span class="text-xs font-mono font-bold text-amber-400">
                                        {format!("+{:.1} dB", bass_boost)}
                                    </span>
                                </div>
                                <input
                                    type="range"
                                    min="0"
                                    max="12"
                                    step="0.5"
                                    disabled=!enabled
                                    prop:value=bass_boost.to_string()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            if let Ok(v) = el.value().parse::<f32>() {
                                                set_eq_bass_boost(v);
                                                state.eq_version.update(|n| *n += 1);
                                            }
                                        }
                                    }
                                    class="w-full h-1.5 bg-neutral-700 rounded-lg appearance-none cursor-pointer accent-amber-400"
                                />
                            </div>

                            // 5-Band Sliders
                            <div class="bg-neutral-900/60 p-4 rounded-xl border border-neutral-800/80 space-y-3">
                                <div class="text-xs font-semibold text-neutral-400 uppercase tracking-wider flex items-center justify-between">
                                    <span>"5-Band Frequency Response"</span>
                                    <span class="text-[10px] text-neutral-500 font-mono">"-12 dB to +12 dB"</span>
                                </div>
                                <div class="space-y-2.5">
                                    {bands.into_iter().enumerate().map(|(idx, band)| {
                                        let g_label = if band.gain > 0.0 { format!("+{:.0}", band.gain) } else { format!("{:.0}", band.gain) };
                                        let g_color = if band.gain > 0.0 { "text-primary" } else { "text-neutral-400" };
                                        view! {
                                            <div class="flex items-center gap-3">
                                                <span class="w-12 text-[11px] font-semibold text-neutral-300 font-mono">{band.label}</span>
                                                <input
                                                    type="range"
                                                    min="-12"
                                                    max="12"
                                                    step="1"
                                                    disabled=!enabled
                                                    prop:value=band.gain.to_string()
                                                    on:input=move |ev| {
                                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                                            if let Ok(v) = el.value().parse::<f32>() {
                                                                set_eq_band_gain(idx, v);
                                                                state.eq_version.update(|n| *n += 1);
                                                            }
                                                        }
                                                    }
                                                    class="flex-1 h-1.5 bg-neutral-700 rounded-lg appearance-none cursor-pointer accent-primary"
                                                />
                                                <span class=format!("w-10 text-right text-[11px] font-mono font-bold {}", g_color)>
                                                    {format!("{}dB", g_label)}
                                                </span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>

                            <div class="flex items-center justify-between pt-2">
                                <button
                                    on:click=move |_| {
                                        reset_eq_flat();
                                        state.eq_version.update(|n| *n += 1);
                                    }
                                    class="text-xs text-neutral-400 hover:text-white px-3 py-1.5 rounded-lg hover:bg-neutral-800"
                                >
                                    "Reset to Flat"
                                </button>
                                <button
                                    on:click=move |_| state.is_eq_open.set(false)
                                    class="px-5 py-2 rounded-xl bg-primary text-black font-bold text-xs hover:scale-105 transition-all"
                                >
                                    "Done"
                                </button>
                            </div>
                        </div>
                    </div>
                }
            }}
        </Show>
    }
}

#[component]
pub fn QueueDrawer() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    view! {
        <Show when=move || state.is_queue_open.get()>
            <aside class="fixed top-0 right-0 bottom-20 md:bottom-24 w-80 md:w-96 bg-surface border-l border-border-subtle z-40 p-4 flex flex-col shadow-2xl">
                <div class="flex items-center justify-between pb-3 border-b border-border-subtle">
                    <h2 class="text-base font-semibold text-neutral-100 flex items-center gap-2">
                        <MusicIcon size=18 class="text-primary" />
                        <span>"Play Queue"</span>
                    </h2>
                    <div class="flex items-center gap-2">
                        <button
                            on:click=move |_| state.clear_queue()
                            class="text-xs text-neutral-400 hover:text-red-400 flex items-center gap-1 px-2 py-1 rounded"
                        >
                            <TrashIcon size=14 />
                            <span>"Clear"</span>
                        </button>
                        <button
                            on:click=move |_| state.is_queue_open.set(false)
                            class="p-1 text-neutral-400 hover:text-white rounded-full hover:bg-surface-hover"
                        >
                            <XIcon size=18 />
                        </button>
                    </div>
                </div>

                <div class="flex-1 overflow-y-auto pt-4 space-y-4">
                    {move || state.current_track.get().map(|ct| {
                        let cover = resolve_asset_url(ct.cover_url.as_deref());
                        view! {
                            <div>
                                <div class="text-xs uppercase font-medium tracking-wider text-neutral-400 mb-2">"Now Playing"</div>
                                <div class="flex items-center gap-3 p-2 rounded-lg bg-surface-active/60 border border-primary/20">
                                    <img src=cover alt="" class="w-11 h-11 rounded object-cover flex-shrink-0" />
                                    <div class="flex-1 min-w-0">
                                        <div class="text-sm font-medium text-primary truncate">{ct.title}</div>
                                        <div class="text-xs text-neutral-400 truncate">
                                            {ct.artist.map(|a| a.name).unwrap_or_else(|| "Unknown Artist".to_string())}
                                        </div>
                                    </div>
                                    <span class="text-xs font-mono text-neutral-400">{format_time(ct.duration)}</span>
                                </div>
                            </div>
                        }
                    })}

                    <div>
                        {move || {
                            let q = state.queue.get();
                            let idx = state.queue_index.get().unwrap_or(0);
                            let up_next: Vec<(usize, Song)> = q
                                .into_iter()
                                .enumerate()
                                .skip(idx + 1)
                                .collect();
                            let count = up_next.len();
                            view! {
                                <div class="text-xs uppercase font-medium tracking-wider text-neutral-400 mb-2">
                                    {format!("Next Up ({})", count)}
                                </div>
                                {if up_next.is_empty() {
                                    view! { <div class="text-xs text-neutral-500 py-6 text-center">"No tracks lined up next in queue."</div> }.into_any()
                                } else {
                                    up_next.into_iter().map(|(actual_idx, trk)| {
                                        let cover = resolve_asset_url(trk.cover_url.as_deref());
                                        let trk_play = trk.clone();
                                        let artist = trk.artist.as_ref().map(|a| a.name.clone()).unwrap_or_default();
                                        let dur = trk.duration;
                                        view! {
                                            <div class="group flex items-center justify-between p-2 rounded-md hover:bg-surface-hover transition-colors">
                                                <div
                                                    on:click=move |_| {
                                                        let full_q = state.queue.get_untracked();
                                                        state.play_track(trk_play.clone(), Some(full_q), Some(actual_idx));
                                                    }
                                                    class="flex items-center gap-3 flex-1 min-w-0 cursor-pointer"
                                                >
                                                    <img src=cover alt="" class="w-9 h-9 rounded object-cover flex-shrink-0" />
                                                    <div class="min-w-0 flex-1">
                                                        <div class="text-xs font-medium text-neutral-200 truncate group-hover:text-primary">{trk.title}</div>
                                                        <div class="text-[11px] text-neutral-400 truncate">{artist}</div>
                                                    </div>
                                                </div>
                                                <div class="flex items-center gap-2">
                                                    <span class="text-xs font-mono text-neutral-500">{format_time(dur)}</span>
                                                    <button
                                                        on:click=move |_| state.remove_from_queue(actual_idx)
                                                        class="p-1 text-neutral-400 hover:text-red-400"
                                                    >
                                                        <XIcon size=14 />
                                                    </button>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view().into_any()
                                }}
                            }
                        }}
                    </div>
                </div>
            </aside>
        </Show>
    }
}

#[component]
pub fn MobileFullPlayerModal() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let active_tab = RwSignal::new("cover");
    let lyrics_data = RwSignal::new(Option::<LyricsData>::None);
    let is_loading_lyrics = RwSignal::new(false);
    let edit_song = RwSignal::new(Option::<Song>::None);

    Effect::new(move |_| {
        let Some(track) = state.current_track.get() else {
            lyrics_data.set(None);
            return;
        };
        let sid = track.id;
        let title = track.title.clone();
        let artist = track.artist.as_ref().map(|a| a.name.clone());
        let dur = track.duration;
        is_loading_lyrics.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let res = get_lyrics_for_song(sid, Some(&title), artist.as_deref(), Some(dur)).await;
            if state.current_track.get_untracked().map(|t| t.id) == Some(sid) {
                lyrics_data.set(res);
                is_loading_lyrics.set(false);
            }
        });
    });

    view! {
        <Show when=move || state.is_mobile_full_player.get() && state.current_track.get().is_some()>
            {move || state.current_track.get().map(|track| {
                let cover = resolve_asset_url(track.cover_url.as_deref());
                let title = track.title.clone();
                let artist = track.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local Artist".to_string());
                let album = track.album_title.clone().unwrap_or_else(|| "Local Audio".to_string());
                let is_p2p = track.peer_origin.is_some();
                let codec = track.codec.clone();
                let track_id = track.id;
                let is_fav = track.is_favorite;
                let track_for_edit = track.clone();
                let cover_alt = title.clone();

                view! {
                    <div
                        class="fixed inset-0 z-50 flex flex-col bg-[#0d0e12] text-white select-none overflow-hidden"
                        style=move || format!(
                            "background-image: radial-gradient(ellipse at 50% 20%, {}55 0%, #0d0e12 80%);",
                            state.dominant_color.get()
                        )
                    >
                        // Top Header
                        <header class="h-16 px-4 flex items-center justify-between flex-shrink-0 z-20">
                            <button
                                on:click=move |_| state.is_mobile_full_player.set(false)
                                class="p-2.5 rounded-full hover:bg-white/10 text-neutral-300"
                            >
                                <ChevronDownIcon size=26 />
                            </button>

                            <div class="flex flex-col items-center max-w-[200px] text-center">
                                <span class="text-[10px] tracking-wider uppercase text-neutral-400 font-semibold">"Playing From Library"</span>
                                <span class="text-xs font-bold text-neutral-200 truncate w-full">{album}</span>
                            </div>

                            <div class="flex items-center gap-1">
                                <button
                                    on:click=move |_| state.is_eq_open.set(true)
                                    class="p-2 rounded-full hover:bg-white/10 text-neutral-300"
                                    title="Equalizer"
                                >
                                    <SlidersIcon size=20 />
                                </button>
                                <button
                                    on:click=move |_| {
                                        state.is_mobile_full_player.set(false);
                                        state.is_queue_open.set(true);
                                    }
                                    class="p-2 rounded-full hover:bg-white/10 text-neutral-300"
                                    title="Queue"
                                >
                                    <ListMusicIcon size=20 />
                                </button>
                            </div>
                        </header>

                        // Artwork / Lyrics Pill Switch
                        <div class="flex items-center justify-center gap-2 py-1 flex-shrink-0 z-20">
                            <button
                                on:click=move |_| active_tab.set("cover")
                                class=move || format!(
                                    "px-3.5 py-1 rounded-full text-xs font-medium transition-all {}",
                                    if active_tab.get() == "cover" { "bg-white/20 text-white font-bold" } else { "text-neutral-400 hover:text-white" }
                                )
                            >
                                "Artwork"
                            </button>
                            <button
                                on:click=move |_| active_tab.set("lyrics")
                                class=move || format!(
                                    "flex items-center gap-1 px-3.5 py-1 rounded-full text-xs font-medium transition-all {}",
                                    if active_tab.get() == "lyrics" { "bg-primary text-black font-bold" } else { "text-neutral-400 hover:text-white" }
                                )
                            >
                                <MicIcon size=13 />
                                <span>"Lyrics"</span>
                            </button>
                        </div>

                        // Center View
                        <div class="flex-1 flex flex-col items-center justify-center px-6 py-2 overflow-hidden z-10 min-h-0">
                            {move || if active_tab.get() == "cover" {
                                view! {
                                    <div class="relative w-64 h-64 sm:w-72 sm:h-72 aspect-square rounded-2xl overflow-hidden shadow-2xl border border-white/10 bg-neutral-900">
                                        <img src=cover.clone() alt=cover_alt.clone() class="w-full h-full object-cover" />
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <div class="w-full h-full max-w-lg overflow-y-auto px-2 py-4 space-y-5 text-center scrollbar-none select-text">
                                        {move || {
                                            if is_loading_lyrics.get() {
                                                view! { <div class="py-20 text-neutral-400 text-sm">"Loading lyrics..."</div> }.into_any()
                                            } else if let Some(lrc) = lyrics_data.get() {
                                                let cur_t = state.current_time.get();
                                                let active_idx = lrc.lines.iter().enumerate().fold(None, |acc, (i, l)| {
                                                    if cur_t >= l.time { Some(i) } else { acc }
                                                });
                                                if !lrc.lines.is_empty() {
                                                    lrc.lines.into_iter().enumerate().map(|(idx, line)| {
                                                        let t = line.time;
                                                        let is_act = active_idx == Some(idx);
                                                        let is_past = active_idx.map(|a| idx < a).unwrap_or(false);
                                                        let cls = if is_act {
                                                            "text-white font-extrabold text-2xl sm:text-3xl scale-[1.03]"
                                                        } else if is_past {
                                                            "text-neutral-500 font-semibold text-base sm:text-lg"
                                                        } else {
                                                            "text-neutral-400 font-semibold text-base sm:text-lg"
                                                        };
                                                        view! {
                                                            <div
                                                                on:click=move |_| state.seek_to(t)
                                                                class=format!("cursor-pointer transition-all duration-300 py-1.5 px-3 rounded-xl {}", cls)
                                                            >
                                                                {if line.text.is_empty() { "♪".to_string() } else { line.text }}
                                                            </div>
                                                        }
                                                    }).collect_view().into_any()
                                                } else {
                                                    view! { <div class="whitespace-pre-line text-base text-neutral-300 py-6">{lrc.raw_text.unwrap_or_default()}</div> }.into_any()
                                                }
                                            } else {
                                                view! {
                                                    <div class="py-16 flex flex-col items-center justify-center space-y-4">
                                                        <MicIcon size=36 class="text-neutral-500" />
                                                        <p class="text-sm text-neutral-400">"No lyrics found for this song yet."</p>
                                                        <button
                                                            on:click=move |_| edit_song.set(state.current_track.get_untracked())
                                                            class="flex items-center gap-2 px-4 py-2 rounded-xl bg-primary text-black font-bold text-xs"
                                                        >
                                                            <PlusIcon size=15 />
                                                            <span>"Add / Search Lyrics"</span>
                                                        </button>
                                                    </div>
                                                }.into_any()
                                            }
                                        }}
                                    </div>
                                }.into_any()
                            }}
                        </div>

                        // Bottom Section
                        <div class="w-full max-w-md mx-auto px-6 pb-6 pt-2 flex flex-col space-y-3 z-20 flex-shrink-0">
                            <div class="flex items-center justify-between">
                                <div class="min-w-0 pr-3">
                                    <h2 class="text-lg sm:text-xl font-bold text-white truncate">{title}</h2>
                                    <div class="flex items-center gap-1.5 text-xs text-neutral-400 truncate">
                                        <span class="truncate">{artist}</span>
                                        {is_p2p.then(|| view! {
                                            <span class="text-[9px] bg-primary/20 text-primary border border-primary/40 px-1 rounded font-mono font-bold">"P2P"</span>
                                        })}
                                        {codec.map(|c| view! {
                                            <span class="text-[9px] bg-neutral-800 text-neutral-400 px-1 rounded font-mono uppercase">{c}</span>
                                        })}
                                    </div>
                                </div>
                                <div class="flex items-center gap-1">
                                    <button
                                        on:click=move |_| edit_song.set(Some(track_for_edit.clone()))
                                        class="p-2 text-neutral-400 hover:text-white"
                                        title="Add / Edit Lyrics"
                                    >
                                        <MicIcon size=20 />
                                    </button>
                                    <button
                                        on:click=move |_| state.toggle_favorite(track_id)
                                        class="p-2 text-neutral-400 hover:text-white"
                                    >
                                        <HeartIcon size=22 filled=is_fav class=if is_fav { "text-primary" } else { "" } />
                                    </button>
                                </div>
                            </div>

                            // Timeline Scrubber
                            <div class="space-y-1">
                                <input
                                    type="range"
                                    min="0"
                                    max=move || {
                                        let d = state.duration.get();
                                        if d > 0.0 { d.to_string() } else { "100".to_string() }
                                    }
                                    step="0.5"
                                    prop:value=move || state.current_time.get().to_string()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            if let Ok(sec) = el.value().parse::<f64>() {
                                                state.seek_to(sec);
                                            }
                                        }
                                    }
                                    class="w-full h-1.5 bg-neutral-700/80 rounded-lg appearance-none cursor-pointer accent-primary"
                                />
                                <div class="flex items-center justify-between text-[11px] font-mono text-neutral-400">
                                    <span>{move || format_time(state.current_time.get())}</span>
                                    <span>{move || format_time(state.duration.get())}</span>
                                </div>
                            </div>

                            // Controls
                            <div class="flex items-center justify-between px-2 pt-1">
                                <button
                                    on:click=move |_| state.toggle_shuffle()
                                    class=move || format!("p-2 {}", if state.shuffle.get() { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                >
                                    <ShuffleIcon size=22 />
                                </button>
                                <button on:click=move |_| state.previous() class="p-2 text-neutral-200 hover:text-white">
                                    <SkipBackIcon size=30 />
                                </button>
                                <button
                                    on:click=move |_| state.toggle_play()
                                    class="w-16 h-16 rounded-full bg-white text-black flex items-center justify-center shadow-2xl hover:scale-105 active:scale-95 transition-all"
                                >
                                    {move || if state.is_playing.get() { view! { <PauseIcon size=28 /> }.into_any() } else { view! { <PlayIcon size=28 /> }.into_any() }}
                                </button>
                                <button on:click=move |_| state.next() class="p-2 text-neutral-200 hover:text-white">
                                    <SkipForwardIcon size=30 />
                                </button>
                                <button
                                    on:click=move |_| state.cycle_repeat()
                                    class=move || format!("p-2 {}", if state.repeat_mode.get() != RepeatMode::Off { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                >
                                    {move || if state.repeat_mode.get() == RepeatMode::One { view! { <Repeat1Icon size=22 /> }.into_any() } else { view! { <RepeatIcon size=22 /> }.into_any() }}
                                </button>
                            </div>

                            // Volume Slider
                            <div class="flex items-center gap-3 pt-2 px-1">
                                <button on:click=move |_| state.toggle_mute() class="text-neutral-400 hover:text-white">
                                    {move || if state.is_muted.get() || state.volume.get() == 0.0 {
                                        view! { <VolumeXIcon size=18 /> }.into_any()
                                    } else {
                                        view! { <Volume2Icon size=18 /> }.into_any()
                                    }}
                                </button>
                                <input
                                    type="range"
                                    min="0"
                                    max="1"
                                    step="0.02"
                                    prop:value=move || if state.is_muted.get() { "0".to_string() } else { state.volume.get().to_string() }
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            if let Ok(v) = el.value().parse::<f64>() {
                                                state.set_volume(v);
                                            }
                                        }
                                    }
                                    class="w-full h-1 bg-neutral-700 rounded-lg appearance-none cursor-pointer accent-primary"
                                />
                            </div>
                        </div>

                        <LyricsEditorModal
                            song=edit_song.into()
                            initial_lyrics=lyrics_data.into()
                            on_close=move |_| edit_song.set(None)
                            on_saved=move |saved| lyrics_data.set(Some(saved))
                            on_deleted=move |_| lyrics_data.set(None)
                        />
                    </div>
                }
            })}
        </Show>
    }
}

#[component]
pub fn GlobalAudioPlayer() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let audio_ref = NodeRef::<leptos::html::Audio>::new();
    let resolved_url = RwSignal::new(Option::<String>::None);
    let progress_reported = RwSignal::new(false);
    let has_error = RwSignal::new(false);

    // Connect Equalizer once audio element mounts
    Effect::new(move |_| {
        if let Some(audio) = audio_ref.get() {
            let el: &HtmlAudioElement = audio.as_ref();
            connect_audio_element(el);
        }
    });

    // Resolve stream URL cleanly on track ID change
    Effect::new(move |_| {
        let track_opt = state.current_track.get();
        let Some(track) = track_opt else {
            resolved_url.set(None);
            return;
        };
        let sid = track.id;
        progress_reported.set(false);
        has_error.set(false);
        wasm_bindgen_futures::spawn_local(async move {
            let url = resolve_track_stream_url(&track).await;
            if state.current_track.get_untracked().map(|t| t.id) == Some(sid) {
                resolved_url.set(Some(url));
            }
        });
    });

    // Synchronize play/pause + MediaSession metadata
    Effect::new(move |_| {
        let playing = state.is_playing.get();
        let track = state.current_track.get();
        let _url = resolved_url.get();
        if let Some(audio) = audio_ref.get() {
            let el: &HtmlAudioElement = audio.as_ref();
            if track.is_some() {
                sync_audio_playback(el, playing, state);
            }
        }
        if let Some(t) = track {
            update_android_media_session(&t, playing, state);
        }
    });

    // Synchronize volume
    Effect::new(move |_| {
        let vol = state.volume.get();
        let muted = state.is_muted.get();
        if let Some(audio) = audio_ref.get() {
            let el: &HtmlAudioElement = audio.as_ref();
            el.set_volume(if muted { 0.0 } else { vol });
        }
    });

    // Execute explicit seek requests
    Effect::new(move |_| {
        if let Some(sec) = state.seek_request.get() {
            if let Some(audio) = audio_ref.get() {
                let el: &HtmlAudioElement = audio.as_ref();
                el.set_current_time(sec);
            }
            state.seek_request.set(None);
        }
    });

    let on_time_update = move |_| {
        let Some(audio) = audio_ref.get() else {
            return;
        };
        let el: &HtmlAudioElement = audio.as_ref();
        let cur = el.current_time();
        let dur_raw = el.duration();
        let track_dur = state
            .current_track
            .get_untracked()
            .map(|t| t.duration)
            .unwrap_or(0.0);
        let dur = if dur_raw.is_finite() && dur_raw > 0.0 {
            dur_raw
        } else {
            track_dur
        };
        state.current_time.set(cur);
        if dur > 0.0 {
            state.duration.set(dur);
        }

        if !progress_reported.get_untracked() && cur >= 30.0 {
            if let Some(ct) = state.current_track.get_untracked() {
                progress_reported.set(true);
                record_history_beacon(ct.id, cur, dur, false);
            }
        }
    };

    let on_ended = move |_| {
        if let Some(ct) = state.current_track.get_untracked() {
            let dur = state.duration.get_untracked();
            record_history_beacon(ct.id, dur, dur, true);
        }
        if state.repeat_mode.get_untracked() == RepeatMode::One {
            if let Some(audio) = audio_ref.get() {
                let el: &HtmlAudioElement = audio.as_ref();
                el.set_current_time(0.0);
                let _ = el.play();
            }
        } else {
            state.next();
        }
    };

    view! {
        <audio
            node_ref=audio_ref
            src=move || resolved_url.get().unwrap_or_default()
            on:timeupdate=on_time_update
            on:ended=on_ended
            on:waiting=move |_| state.is_loading_audio.set(true)
            on:canplay=move |_| state.is_loading_audio.set(false)
            on:error=move |_| {
                if resolved_url.get_untracked().is_some() {
                    has_error.set(true);
                }
                state.is_loading_audio.set(false);
            }
            preload="metadata"
        />

        <Show when=move || state.current_track.get().is_some()>
            {move || state.current_track.get().map(|track| {
                let cover = resolve_asset_url(track.cover_url.as_deref());
                let title = track.title.clone();
                let artist = track.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local Artist".to_string());
                let is_p2p = track.peer_origin.is_some();
                let is_fav = track.is_favorite;
                let tid = track.id;
                let dl_allowed = track.download_allowed;
                let track_dl = track.clone();

                view! {
                    // MOBILE MINI-PLAYER
                    <div
                        class="md:hidden fixed bottom-14 left-2 right-2 h-14 bg-[#18191c]/95 border border-border-subtle rounded-xl z-40 px-3 flex items-center justify-between shadow-2xl backdrop-blur-md select-none overflow-hidden cursor-pointer"
                        on:click=move |_| state.is_mobile_full_player.set(true)
                    >
                        <div
                            class="absolute bottom-0 left-0 h-[2.5px] bg-primary transition-all duration-300 pointer-events-none"
                            style=move || {
                                let d = state.duration.get();
                                let pct = if d > 0.0 { (state.current_time.get() / d * 100.0).min(100.0) } else { 0.0 };
                                format!("width: {:.2}%;", pct)
                            }
                        />
                        <div class="flex items-center gap-2.5 min-w-0 flex-1">
                            <img src=cover.clone() alt="" class="w-10 h-10 rounded-lg object-cover flex-shrink-0 bg-neutral-800" />
                            <div class="min-w-0 pr-1">
                                <div class="font-semibold text-xs text-white truncate">{title.clone()}</div>
                                <div class="text-[10px] text-neutral-400 truncate flex items-center gap-1">
                                    <span>{artist.clone()}</span>
                                    {is_p2p.then(|| view! { <span class="text-[8px] bg-primary/20 text-primary px-1 rounded font-mono">"P2P"</span> })}
                                </div>
                            </div>
                        </div>

                        <div
                            class="flex items-center gap-1.5 flex-shrink-0"
                            on:click=move |e| e.stop_propagation()
                        >
                            <button
                                on:click=move |_| state.toggle_favorite(tid)
                                class="p-1.5 text-neutral-400 hover:text-white"
                            >
                                <HeartIcon size=18 filled=is_fav class=if is_fav { "text-primary" } else { "" } />
                            </button>
                            <button
                                on:click=move |_| state.toggle_play()
                                class="w-9 h-9 rounded-full bg-white text-black flex items-center justify-center shadow"
                            >
                                {move || if state.is_playing.get() { view! { <PauseIcon size=18 /> }.into_any() } else { view! { <PlayIcon size=18 /> }.into_any() }}
                            </button>
                            <button
                                on:click=move |_| state.next()
                                class="p-1.5 text-neutral-400 hover:text-white"
                            >
                                <SkipForwardIcon size=18 />
                            </button>
                        </div>
                    </div>

                    // DESKTOP PERSISTENT PLAYER BAR
                    <footer class="hidden md:flex fixed bottom-0 left-0 right-0 h-20 md:h-24 bg-surface border-t border-border-subtle z-50 px-4 md:px-6 items-center justify-between shadow-2xl select-none">
                        <div class="flex items-center gap-3 w-1/4 min-w-[180px]">
                            <img src=cover alt="" class="w-12 h-12 md:w-14 md:h-14 rounded-md object-cover flex-shrink-0 bg-surface-card" />
                            <div class="min-w-0 pr-2">
                                <div class="font-medium text-sm text-neutral-100 truncate">{title}</div>
                                <div class="text-xs text-neutral-400 truncate flex items-center gap-1.5">
                                    <span>{artist}</span>
                                    {is_p2p.then(|| view! {
                                        <span class="text-[9px] bg-primary/20 text-primary border border-primary/40 px-1 rounded font-mono font-medium">"P2P Peer"</span>
                                    })}
                                </div>
                            </div>
                            <button
                                on:click=move |_| state.toggle_favorite(tid)
                                class="p-1.5 text-neutral-400 hover:text-white"
                            >
                                <HeartIcon size=18 filled=is_fav class=if is_fav { "text-primary" } else { "" } />
                            </button>
                            {dl_allowed.then(|| {
                                let downloaded = state.is_downloaded(tid);
                                let trk = track_dl.clone();
                                view! {
                                    <button
                                        on:click=move |_| {
                                            let song_copy = trk.clone();
                                            wasm_bindgen_futures::spawn_local(async move {
                                                let _ = download_song_offline(song_copy).await;
                                                state.refresh_offline();
                                            });
                                        }
                                        class=format!("p-1.5 transition-colors {}", if downloaded { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                        title="Download for offline playback"
                                    >
                                        <DownloadIcon size=17 />
                                    </button>
                                }
                            })}
                        </div>

                        // Center Controls + Seek Bar
                        <div class="flex flex-col items-center max-w-[45%] w-full">
                            <div class="flex items-center gap-4 md:gap-6 mb-1.5">
                                <button
                                    on:click=move |_| state.toggle_shuffle()
                                    class=move || format!("p-1 transition-colors {}", if state.shuffle.get() { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                >
                                    <ShuffleIcon size=17 />
                                </button>
                                <button on:click=move |_| state.previous() class="text-neutral-300 hover:text-white">
                                    <SkipBackIcon size=20 />
                                </button>
                                <button
                                    on:click=move |_| state.toggle_play()
                                    class="w-9 h-9 md:w-10 md:h-10 rounded-full bg-white text-black flex items-center justify-center shadow-md hover:scale-105 transition-all"
                                >
                                    {move || if state.is_playing.get() { view! { <PauseIcon size=20 /> }.into_any() } else { view! { <PlayIcon size=20 /> }.into_any() }}
                                </button>
                                <button on:click=move |_| state.next() class="text-neutral-300 hover:text-white">
                                    <SkipForwardIcon size=20 />
                                </button>
                                <button
                                    on:click=move |_| state.cycle_repeat()
                                    class=move || format!("p-1 transition-colors {}", if state.repeat_mode.get() != RepeatMode::Off { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                >
                                    {move || if state.repeat_mode.get() == RepeatMode::One { view! { <Repeat1Icon size=17 /> }.into_any() } else { view! { <RepeatIcon size=17 /> }.into_any() }}
                                </button>
                            </div>

                            <div class="w-full flex items-center gap-2 text-[11px] text-neutral-400">
                                <span class="w-9 text-right font-mono">{move || format_time(state.current_time.get())}</span>
                                <input
                                    type="range"
                                    min="0"
                                    max=move || {
                                        let d = state.duration.get();
                                        if d > 0.0 { d.to_string() } else { "100".to_string() }
                                    }
                                    step="0.5"
                                    prop:value=move || state.current_time.get().to_string()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            if let Ok(sec) = el.value().parse::<f64>() {
                                                state.seek_to(sec);
                                            }
                                        }
                                    }
                                    class="flex-1 h-1 bg-neutral-700 rounded-lg appearance-none cursor-pointer accent-primary hover:h-1.5 transition-all"
                                />
                                <span class="w-9 font-mono">{move || format_time(state.duration.get())}</span>
                            </div>
                        </div>

                        // Right Utilities: EQ, Lyrics, Queue, Fullscreen, Volume
                        <div class="flex items-center justify-end gap-2.5 w-1/4 min-w-[180px]">
                            <button
                                on:click=move |_| state.is_eq_open.set(true)
                                class="p-2 rounded-full text-neutral-400 hover:text-white transition-colors"
                                title="Audio Equalizer"
                            >
                                <SlidersIcon size=18 />
                            </button>
                            <button
                                on:click=move |_| state.is_lyrics_open.update(|v| *v = !*v)
                                class=move || format!("p-2 rounded-full transition-colors {}", if state.is_lyrics_open.get() { "text-primary bg-surface-hover" } else { "text-neutral-400 hover:text-white" })
                                title="Spicy Lyrics Panel"
                            >
                                <MicIcon size=18 />
                            </button>
                            <button
                                on:click=move |_| state.is_queue_open.update(|v| *v = !*v)
                                class=move || format!("p-2 rounded-full transition-colors {}", if state.is_queue_open.get() { "text-primary bg-surface-hover" } else { "text-neutral-400 hover:text-white" })
                                title="Queue"
                            >
                                <ListMusicIcon size=19 />
                            </button>
                            <button
                                on:click=move |_| state.is_fullscreen_lyrics.set(true)
                                class="p-2 rounded-full text-neutral-400 hover:text-white transition-colors hidden lg:block"
                                title="Full Screen Spicy Lyrics"
                            >
                                <MaximizeIcon size=17 />
                            </button>
                            <div class="hidden sm:flex items-center gap-2">
                                <button on:click=move |_| state.toggle_mute() class="text-neutral-400 hover:text-white">
                                    {move || if state.is_muted.get() || state.volume.get() == 0.0 {
                                        view! { <VolumeXIcon size=18 /> }.into_any()
                                    } else {
                                        view! { <Volume2Icon size=18 /> }.into_any()
                                    }}
                                </button>
                                <input
                                    type="range"
                                    min="0"
                                    max="1"
                                    step="0.01"
                                    prop:value=move || if state.is_muted.get() { "0".to_string() } else { state.volume.get().to_string() }
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            if let Ok(v) = el.value().parse::<f64>() {
                                                state.set_volume(v);
                                            }
                                        }
                                    }
                                    class="w-20 md:w-24 h-1 bg-neutral-700 rounded-lg appearance-none cursor-pointer accent-primary"
                                />
                            </div>
                        </div>
                    </footer>
                }
            })}
        </Show>

        <MobileFullPlayerModal />
        <EqualizerModal />
    }
}
