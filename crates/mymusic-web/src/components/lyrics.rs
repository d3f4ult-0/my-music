use leptos::prelude::*;
use mymusic_core::{parse_lrc, LyricsData, Song};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlTextAreaElement};

use crate::api::resolve_asset_url;
use crate::components::icons::{
    CheckIcon, DiscIcon, MaximizeIcon, MicIcon, MinimizeIcon, MusicIcon, PauseIcon, PlayIcon,
    PlusIcon, Repeat1Icon, RepeatIcon, SearchIcon, ShuffleIcon, SkipBackIcon, SkipForwardIcon,
    SlidersIcon, TrashIcon, UploadIcon, XIcon,
};
use crate::state::{format_time, AppStateContext};
use crate::storage::lyrics_client::{
    delete_lyrics_offline, fetch_lyrics_from_lrclib, get_lyrics_for_song, save_lyrics_offline,
};

#[component]
pub fn LyricsEditorModal(
    song: Signal<Option<Song>>,
    initial_lyrics: Signal<Option<LyricsData>>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_saved: Callback<LyricsData>,
    #[prop(into)] on_deleted: Callback<()>,
) -> impl IntoView {
    let text_sig = RwSignal::new(String::new());
    let is_searching = RwSignal::new(false);
    let is_saving = RwSignal::new(false);
    let status_msg = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        let Some(_) = song.get() else {
            return;
        };
        if let Some(lrc) = initial_lyrics.get() {
            if let Some(raw) = lrc.raw_text.or(lrc.lyrics_text) {
                text_sig.set(raw);
            } else if !lrc.lines.is_empty() {
                let formatted = lrc
                    .lines
                    .iter()
                    .map(|l| {
                        let m = (l.time / 60.0).floor() as u64;
                        let s = (l.time % 60.0).floor() as u64;
                        let cs = ((l.time.fract()) * 100.0).floor() as u64;
                        format!("[{:02}:{:02}.{:02}] {}", m, s, cs, l.text)
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                text_sig.set(formatted);
            } else {
                text_sig.set(String::new());
            }
        } else {
            text_sig.set(String::new());
        }
        status_msg.set(None);
    });

    let on_auto_search = move |_| {
        let Some(s) = song.get_untracked() else {
            return;
        };
        is_searching.set(true);
        status_msg.set(Some("Searching LRCLIB public lyrics database...".to_string()));
        wasm_bindgen_futures::spawn_local(async move {
            let artist_name = s.artist.as_ref().map(|a| a.name.as_str());
            match fetch_lyrics_from_lrclib(&s.title, artist_name, Some(s.duration)).await {
                Some(res) => {
                    let kind = if res.synced { "synced" } else { "plain" };
                    let provider = res.provider.clone().unwrap_or_else(|| "LRCLIB".to_string());
                    if let Some(raw) = res.raw_text.or(res.lyrics_text) {
                        text_sig.set(raw);
                    }
                    status_msg.set(Some(format!("Found {} lyrics via {}!", kind, provider)));
                }
                None => {
                    status_msg.set(Some(
                        "No match found on LRCLIB. Paste lyrics manually below.".to_string(),
                    ));
                }
            }
            is_searching.set(false);
        });
    };

    let on_file_selected = move |ev: web_sys::Event| {
        let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else {
            return;
        };
        let Some(file) = files.item(0) else {
            return;
        };
        let fname = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(buf) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                let bytes = js_sys::Uint8Array::new(&buf).to_vec();
                let content = String::from_utf8_lossy(&bytes).into_owned();
                text_sig.set(content);
                status_msg.set(Some(format!("Loaded file \"{}\"", fname)));
            }
        });
    };

    let on_save = move |_| {
        let Some(s) = song.get_untracked() else {
            return;
        };
        let raw = text_sig.get_untracked();
        if raw.trim().is_empty() {
            return;
        }
        is_saving.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let artist = s.artist.as_ref().map(|a| a.name.clone());
            if let Ok(saved) =
                save_lyrics_offline(s.id, &raw, Some(&s.title), artist.as_deref()).await
            {
                on_saved.run(saved);
                on_close.run(());
            }
            is_saving.set(false);
        });
    };

    let on_delete = move |_| {
        let Some(s) = song.get_untracked() else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            delete_lyrics_offline(s.id).await;
            on_deleted.run(());
            on_close.run(());
        });
    };

    view! {
        <Show when=move || song.get().is_some()>
            {move || song.get().map(|current_song| {
                let title_str = current_song.title.clone();
                let artist_str = current_song.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local Artist".to_string());
                let has_initial = initial_lyrics.get().is_some();

                view! {
                    <div
                        class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-black/80 backdrop-blur-md select-none"
                        on:click=move |_| on_close.run(())
                    >
                        <div
                            class="w-full max-w-xl bg-[#18191c] border border-neutral-700/70 rounded-2xl p-5 shadow-2xl flex flex-col space-y-4 max-h-[92vh] overflow-hidden"
                            on:click=move |e| e.stop_propagation()
                        >
                            // Header
                            <div class="flex items-center justify-between border-b border-neutral-800 pb-3">
                                <div class="flex items-center gap-2.5 min-w-0">
                                    <div class="p-2 rounded-xl bg-primary/20 text-primary">
                                        <MicIcon size=20 />
                                    </div>
                                    <div class="min-w-0">
                                        <h3 class="font-bold text-base text-white truncate">"Add / Edit Lyrics"</h3>
                                        <p class="text-xs text-neutral-400 truncate">
                                            {format!("{} • {}", title_str, artist_str)}
                                        </p>
                                    </div>
                                </div>
                                <button
                                    on:click=move |_| on_close.run(())
                                    class="p-1.5 rounded-lg text-neutral-400 hover:text-white hover:bg-neutral-800"
                                >
                                    <XIcon size=18 />
                                </button>
                            </div>

                            // Actions
                            <div class="flex flex-wrap items-center gap-2">
                                <button
                                    on:click=on_auto_search
                                    disabled=move || is_searching.get()
                                    class="flex-1 min-w-[140px] flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl bg-primary/10 hover:bg-primary/20 text-primary border border-primary/30 text-xs font-semibold transition-all disabled:opacity-50"
                                >
                                    <SearchIcon size=14 />
                                    <span>{move || if is_searching.get() { "Searching..." } else { "Auto-Search LRCLIB" }}</span>
                                </button>

                                <label class="flex-1 min-w-[140px] flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl bg-neutral-800 hover:bg-neutral-700 text-neutral-200 border border-neutral-700 text-xs font-semibold cursor-pointer transition-all">
                                    <UploadIcon size=14 />
                                    <span>"Import .LRC File"</span>
                                    <input
                                        type="file"
                                        accept=".lrc,.txt"
                                        on:change=on_file_selected
                                        class="sr-only"
                                    />
                                </label>
                            </div>

                            <Show when=move || status_msg.get().is_some()>
                                <div class="px-3 py-2 rounded-lg bg-neutral-900 border border-neutral-800 text-xs text-neutral-300 flex items-center gap-2">
                                    <CheckIcon size=14 class="text-primary flex-shrink-0" />
                                    <span class="truncate">{move || status_msg.get().unwrap_or_default()}</span>
                                </div>
                            </Show>

                            // Textarea
                            <div class="flex-1 flex flex-col min-h-[200px]">
                                <div class="flex items-center justify-between text-xs text-neutral-400 mb-1.5">
                                    <span class="font-semibold uppercase tracking-wider text-[11px]">"LRC / Plain Lyrics Input"</span>
                                    <span class="font-mono text-[11px]">
                                        {move || {
                                            let (synced, lines) = parse_lrc(&text_sig.get());
                                            if synced {
                                                view! { <span class="text-primary font-bold">{format!("Karaoke Synced ({} lines)", lines.len())}</span> }.into_any()
                                            } else {
                                                view! { <span class="text-neutral-400">{format!("Plain text ({} lines)", lines.len())}</span> }.into_any()
                                            }
                                        }}
                                    </span>
                                </div>
                                <textarea
                                    prop:value=move || text_sig.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) {
                                            text_sig.set(el.value());
                                        }
                                    }
                                    placeholder="[00:12.50] First verse line...\n[00:16.80] Second verse line...\nOr paste plain lyrics line-by-line."
                                    class="flex-1 w-full bg-neutral-950 border border-neutral-800 rounded-xl p-3 text-xs sm:text-sm font-mono text-neutral-200 placeholder-neutral-600 focus:outline-none focus:border-primary/60 resize-none"
                                />
                            </div>

                            <div class="flex items-center justify-between pt-2 border-t border-neutral-800">
                                {if has_initial {
                                    view! {
                                        <button
                                            on:click=on_delete
                                            class="flex items-center gap-1.5 text-xs text-red-400 hover:text-red-300 px-3 py-2 rounded-xl hover:bg-red-500/10"
                                        >
                                            <TrashIcon size=14 />
                                            <span>"Delete"</span>
                                        </button>
                                    }.into_any()
                                } else {
                                    view! { <div></div> }.into_any()
                                }}

                                <div class="flex items-center gap-2">
                                    <button
                                        on:click=move |_| on_close.run(())
                                        class="px-4 py-2 rounded-xl text-neutral-400 hover:text-white text-xs font-semibold"
                                    >
                                        "Cancel"
                                    </button>
                                    <button
                                        on:click=on_save
                                        disabled=move || is_saving.get() || text_sig.get().trim().is_empty()
                                        class="flex items-center gap-1.5 px-5 py-2 rounded-xl bg-primary text-black font-bold text-xs hover:scale-105 active:scale-95 transition-all disabled:opacity-50"
                                    >
                                        <CheckIcon size=14 />
                                        <span>{move || if is_saving.get() { "Saving..." } else { "Save Lyrics" }}</span>
                                    </button>
                                </div>
                            </div>
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}

#[component]
pub fn SpicyLyricsPanel() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let lyrics_data = RwSignal::new(Option::<LyricsData>::None);
    let is_loading = RwSignal::new(false);
    let edit_song = RwSignal::new(Option::<Song>::None);

    // Fetch lyrics whenever current track changes
    Effect::new(move |_| {
        let track_opt = state.current_track.get();
        let Some(track) = track_opt else {
            lyrics_data.set(None);
            return;
        };
        let sid = track.id;
        let title = track.title.clone();
        let artist = track.artist.as_ref().map(|a| a.name.clone());
        let dur = track.duration;
        is_loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let res = get_lyrics_for_song(sid, Some(&title), artist.as_deref(), Some(dur)).await;
            if state.current_track.get_untracked().map(|t| t.id) == Some(sid) {
                lyrics_data.set(res);
                is_loading.set(false);
            }
        });
    });

    view! {
        <Show when=move || state.is_lyrics_open.get()>
            <aside
                class="hidden xl:flex flex-col w-80 2xl:w-96 bg-[#121212]/95 border-l border-border-subtle select-none flex-shrink-0 relative overflow-hidden transition-all duration-300"
                style=move || format!(
                    "background-image: radial-gradient(circle at 50% 10%, {}30 0%, transparent 60%);",
                    state.dominant_color.get()
                )
            >
                // Header
                <div class="h-14 px-5 border-b border-border-subtle/60 flex items-center justify-between z-10 bg-surface/30 backdrop-blur-md">
                    <span class="font-bold text-sm text-neutral-100 truncate">
                        {move || state.current_track.get().and_then(|t| t.album_title).unwrap_or_else(|| "Now Playing".to_string())}
                    </span>
                    <div class="flex items-center gap-1.5 text-neutral-400">
                        <button
                            on:click=move |_| edit_song.set(state.current_track.get_untracked())
                            class="p-1.5 hover:text-white rounded-lg hover:bg-surface-hover transition-colors"
                            title="Add or Edit Lyrics"
                        >
                            <MicIcon size=16 />
                        </button>
                        <button
                            on:click=move |_| state.is_fullscreen_lyrics.update(|v| *v = !*v)
                            class="p-1.5 hover:text-white rounded-lg hover:bg-surface-hover transition-colors"
                            title="Spicy Lyrics Fullscreen"
                        >
                            <MaximizeIcon size=16 />
                        </button>
                        <button
                            on:click=move |_| state.is_lyrics_open.set(false)
                            class="p-1.5 hover:text-white rounded-lg hover:bg-surface-hover transition-colors"
                            title="Close Panel"
                        >
                            <XIcon size=16 />
                        </button>
                    </div>
                </div>

                // Body
                <div class="flex-1 overflow-y-auto px-5 py-4 space-y-6">
                    {move || match state.current_track.get() {
                        Some(track) => {
                            let cover_url = resolve_asset_url(track.cover_url.as_deref());
                            let artist_name = track.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local Artist".to_string());
                            let title_str = track.title.clone();
                            let track_for_btn = track.clone();
                            view! {
                                <div class="space-y-6">
                                    // Vinyl Artwork
                                    <div class="relative mx-auto w-52 h-52 sm:w-60 sm:h-60 mt-1 flex items-center justify-center">
                                        <div
                                            class="absolute inset-0 rounded-full blur-2xl opacity-40 pointer-events-none transition-opacity duration-700"
                                            style=move || format!("background-color: {};", state.dominant_color.get())
                                        />
                                        <div
                                            class=move || format!(
                                                "relative w-full h-full rounded-full shadow-2xl p-2.5 bg-neutral-900 border-4 border-neutral-800/80 overflow-hidden flex items-center justify-center gpu-layer {}",
                                                if state.is_playing.get() { "animate-vinyl-spin" } else { "" }
                                            )
                                            style=move || format!(
                                                "animation-play-state: {};",
                                                if state.is_playing.get() { "running" } else { "paused" }
                                            )
                                        >
                                            <div class="absolute inset-0 rounded-full border border-neutral-700/40 opacity-70 pointer-events-none" />
                                            <div class="absolute inset-4 rounded-full border border-neutral-700/30 opacity-60 pointer-events-none" />
                                            <img
                                                src=cover_url.clone()
                                                alt=title_str.clone()
                                                class="w-32 h-32 sm:w-36 sm:h-36 rounded-full object-cover shadow-inner pointer-events-none"
                                            />
                                            <div class="absolute w-6 h-6 rounded-full bg-neutral-950 border border-neutral-600 shadow-inner flex items-center justify-center pointer-events-none">
                                                <div class="w-1.5 h-1.5 rounded-full bg-neutral-800" />
                                            </div>
                                        </div>
                                    </div>

                                    // Info
                                    <div class="space-y-1 text-center">
                                        <h3 class="font-extrabold text-base text-white truncate">{title_str.clone()}</h3>
                                        <p class="text-xs text-neutral-400 font-medium truncate">{artist_name.clone()}</p>
                                    </div>

                                    // Spicy Lyrics Card
                                    <div class="bg-surface-card/80 border border-border-subtle rounded-2xl p-4 shadow-xl backdrop-blur-md space-y-2">
                                        <div class="flex items-center justify-between border-b border-border-subtle/60 pb-2">
                                            <div class="flex items-center gap-2">
                                                <MicIcon size=15 class="text-primary" />
                                                <span class="font-bold text-xs uppercase tracking-wider text-neutral-200">"Spicy Lyrics"</span>
                                            </div>
                                            <button
                                                on:click=move |_| edit_song.set(Some(track_for_btn.clone()))
                                                class="text-[11px] text-neutral-400 hover:text-white px-2 py-0.5 rounded hover:bg-surface-hover"
                                            >
                                                {move || if lyrics_data.get().is_some() { "Edit" } else { "Add" }}
                                            </button>
                                        </div>

                                        <div class="max-h-72 overflow-y-auto space-y-3 pr-1 scrollbar-none py-3 select-text">
                                            {move || {
                                                if is_loading.get() {
                                                    view! { <div class="py-10 text-center text-xs text-neutral-400">"Finding authentic lyrics..."</div> }.into_any()
                                                } else if let Some(lrc) = lyrics_data.get() {
                                                    let cur_time = state.current_time.get();
                                                    let active_idx = lrc.lines.iter().enumerate().fold(None, |acc, (i, l)| {
                                                        if cur_time >= l.time { Some(i) } else { acc }
                                                    });
                                                    if !lrc.lines.is_empty() {
                                                        lrc.lines.into_iter().enumerate().map(|(idx, line)| {
                                                            let t = line.time;
                                                            let is_act = active_idx == Some(idx);
                                                            let is_past = active_idx.map(|a| idx < a).unwrap_or(false);
                                                            let cls = if is_act {
                                                                "text-white font-extrabold text-base md:text-lg scale-[1.02] bg-white/5"
                                                            } else if is_past {
                                                                "text-neutral-500 font-semibold text-xs md:text-sm hover:text-neutral-300"
                                                            } else {
                                                                "text-neutral-400 font-medium text-xs md:text-sm hover:text-neutral-200"
                                                            };
                                                            view! {
                                                                <div
                                                                    on:click=move |_| state.seek_to(t)
                                                                    class=format!("transition-all duration-300 cursor-pointer rounded-lg px-2 py-1 {}", cls)
                                                                >
                                                                    {if line.text.is_empty() { "♪".to_string() } else { line.text }}
                                                                </div>
                                                            }
                                                        }).collect_view().into_any()
                                                    } else {
                                                        view! {
                                                            <div class="whitespace-pre-line text-xs leading-relaxed text-neutral-300">
                                                                {lrc.raw_text.unwrap_or_default()}
                                                            </div>
                                                        }.into_any()
                                                    }
                                                } else {
                                                    view! {
                                                        <div class="py-8 text-center space-y-2">
                                                            <p class="text-xs text-neutral-400">"No lyrics saved for this song yet."</p>
                                                            <button
                                                                on:click=move |_| edit_song.set(state.current_track.get_untracked())
                                                                class="py-1.5 px-3 bg-primary text-black font-semibold rounded-lg text-xs inline-flex items-center gap-1.5"
                                                            >
                                                                <PlusIcon size=14 />
                                                                <span>"Add / Search Lyrics"</span>
                                                            </button>
                                                        </div>
                                                    }.into_any()
                                                }
                                            }}
                                        </div>
                                    </div>

                                    // About Artist
                                    <div class="bg-surface-card/60 border border-border-subtle/80 rounded-2xl p-4 space-y-3">
                                        <h4 class="text-xs font-bold text-white uppercase tracking-wider">"About the Artist"</h4>
                                        <div class="flex items-center gap-3">
                                            <div class="w-12 h-12 rounded-full bg-surface-hover flex items-center justify-center text-neutral-400 overflow-hidden flex-shrink-0">
                                                <MusicIcon size=20 />
                                            </div>
                                            <div class="min-w-0">
                                                <div class="font-bold text-sm text-white truncate">{artist_name}</div>
                                                <div class="text-[11px] text-neutral-400">"Rust Native Audio Master"</div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            }.into_any()
                        }
                        None => view! {
                            <div class="py-24 text-center space-y-3 text-neutral-500">
                                <DiscIcon size=40 class="mx-auto text-neutral-700" />
                                <p class="text-xs">"Play a track to view rotating artwork and Spicy Lyrics."</p>
                            </div>
                        }.into_any()
                    }}
                </div>

                <LyricsEditorModal
                    song=edit_song.into()
                    initial_lyrics=lyrics_data.into()
                    on_close=move |_| edit_song.set(None)
                    on_saved=move |saved| lyrics_data.set(Some(saved))
                    on_deleted=move |_| lyrics_data.set(None)
                />
            </aside>
        </Show>
    }
}

#[component]
pub fn SpicyLyricsFullscreen() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let lyrics_data = RwSignal::new(Option::<LyricsData>::None);
    let is_loading = RwSignal::new(false);
    let edit_song = RwSignal::new(Option::<Song>::None);

    Effect::new(move |_| {
        if !state.is_fullscreen_lyrics.get() {
            return;
        }
        let Some(track) = state.current_track.get() else {
            return;
        };
        let sid = track.id;
        let title = track.title.clone();
        let artist = track.artist.as_ref().map(|a| a.name.clone());
        let dur = track.duration;
        is_loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let res = get_lyrics_for_song(sid, Some(&title), artist.as_deref(), Some(dur)).await;
            lyrics_data.set(res);
            is_loading.set(false);
        });
    });

    view! {
        <Show when=move || state.is_fullscreen_lyrics.get() && state.current_track.get().is_some()>
            {move || state.current_track.get().map(|track| {
                let cover = resolve_asset_url(track.cover_url.as_deref());
                let title = track.title.clone();
                let artist = track.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local Artist".to_string());
                let album = track.album_title.clone();
                let track_btn = track.clone();

                view! {
                    <div
                        class="fixed inset-0 z-50 flex flex-col bg-[#0b0c10] text-white select-none overflow-hidden"
                        style=move || format!(
                            "background-image: radial-gradient(ellipse at 20% 30%, {}55 0%, #0c0d12 80%);",
                            state.dominant_color.get()
                        )
                    >
                        // Top Bar
                        <div class="h-16 px-6 sm:px-8 flex items-center justify-between z-20 flex-shrink-0">
                            <div class="flex items-center gap-2">
                                <MicIcon size=20 class="text-primary" />
                                <span class="font-bold text-sm tracking-wide text-neutral-200 uppercase">"Spicy Lyrics"</span>
                                <Show when=move || lyrics_data.get().map(|l| l.synced).unwrap_or(false)>
                                    <span class="text-[10px] bg-primary/20 text-primary border border-primary/40 px-2 py-0.5 rounded font-mono font-bold">
                                        "KARAOKE SYNC"
                                    </span>
                                </Show>
                            </div>

                            <div class="flex items-center gap-2">
                                <button
                                    on:click=move |_| edit_song.set(Some(track_btn.clone()))
                                    class="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-white/10 hover:bg-white/20 text-xs font-semibold text-neutral-200"
                                >
                                    <MicIcon size=14 class="text-primary" />
                                    <span>{move || if lyrics_data.get().is_some() { "Edit Lyrics" } else { "Add Lyrics" }}</span>
                                </button>
                                <button
                                    on:click=move |_| state.is_eq_open.set(true)
                                    class="p-2 rounded-full bg-white/10 hover:bg-white/20 text-neutral-200"
                                    title="Equalizer"
                                >
                                    <SlidersIcon size=18 />
                                </button>
                                <button
                                    on:click=move |_| state.is_fullscreen_lyrics.set(false)
                                    class="p-2 rounded-full bg-white/10 hover:bg-white/20 text-white"
                                    title="Exit Fullscreen"
                                >
                                    <MinimizeIcon size=20 />
                                </button>
                            </div>
                        </div>

                        // Split Layout
                        <div class="flex-1 grid grid-cols-1 lg:grid-cols-12 gap-8 px-6 lg:px-16 py-2 overflow-hidden z-10 max-w-7xl mx-auto w-full items-center min-h-0">
                            <div class="lg:col-span-5 flex flex-col items-center justify-center text-center space-y-5">
                                <div class="relative w-52 h-52 sm:w-72 sm:h-72 md:w-80 md:h-80 flex items-center justify-center">
                                    <div
                                        class="absolute inset-0 rounded-full blur-3xl opacity-60 pointer-events-none"
                                        style=move || format!("background-color: {};", state.dominant_color.get())
                                    />
                                    <div
                                        class=move || format!(
                                            "relative w-full h-full rounded-full shadow-2xl p-4 bg-neutral-950 border-4 border-neutral-800/90 overflow-hidden flex items-center justify-center gpu-layer {}",
                                            if state.is_playing.get() { "animate-vinyl-spin" } else { "" }
                                        )
                                        style=move || format!(
                                            "animation-play-state: {};",
                                            if state.is_playing.get() { "running" } else { "paused" }
                                        )
                                    >
                                        <img src=cover alt=title.clone() class="w-36 h-36 sm:w-48 sm:h-48 rounded-full object-cover shadow-2xl pointer-events-none" />
                                    </div>
                                </div>
                                <div class="space-y-1 max-w-sm">
                                    <h2 class="text-xl sm:text-2xl font-extrabold text-white tracking-tight truncate">{title}</h2>
                                    <p class="text-sm text-neutral-300 font-medium truncate">{artist}</p>
                                    {album.map(|a| view! { <p class="text-xs text-neutral-400 font-mono truncate">{a}</p> })}
                                </div>
                            </div>

                            <div class="lg:col-span-7 h-full max-h-[55vh] lg:max-h-[65vh] overflow-y-auto px-4 py-4 space-y-5 text-left select-text scrollbar-none">
                                {move || {
                                    if is_loading.get() {
                                        view! { <div class="py-24 text-center text-neutral-400 text-sm">"Loading synchronized lyrics..."</div> }.into_any()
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
                                                    "text-white font-extrabold text-xl sm:text-2xl lg:text-3xl scale-[1.02]"
                                                } else if is_past {
                                                    "text-neutral-500 font-bold text-base sm:text-lg lg:text-xl hover:text-neutral-300"
                                                } else {
                                                    "text-neutral-400 font-semibold text-base sm:text-lg lg:text-xl hover:text-neutral-200"
                                                };
                                                view! {
                                                    <div
                                                        on:click=move |_| state.seek_to(t)
                                                        class=format!("transition-all duration-300 cursor-pointer rounded-2xl p-2.5 {}", cls)
                                                    >
                                                        {if line.text.is_empty() { "♪".to_string() } else { line.text }}
                                                    </div>
                                                }
                                            }).collect_view().into_any()
                                        } else {
                                            view! { <div class="whitespace-pre-line text-base sm:text-lg leading-relaxed text-neutral-300 py-8">{lrc.raw_text.unwrap_or_default()}</div> }.into_any()
                                        }
                                    } else {
                                        view! {
                                            <div class="py-20 text-center space-y-4">
                                                <p class="text-base text-neutral-400">"No lyrics available for this song yet."</p>
                                                <button
                                                    on:click=move |_| edit_song.set(state.current_track.get_untracked())
                                                    class="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary text-black font-bold text-xs"
                                                >
                                                    <PlusIcon size=16 />
                                                    <span>"Add / Search Lyrics"</span>
                                                </button>
                                            </div>
                                        }.into_any()
                                    }
                                }}
                            </div>
                        </div>

                        // Bottom Full Controls
                        <div class="px-6 sm:px-12 py-3 z-20 bg-black/50 backdrop-blur-md border-t border-white/10 flex flex-col space-y-2 flex-shrink-0">
                            <div class="flex items-center gap-3 max-w-3xl mx-auto w-full text-xs font-mono text-neutral-400">
                                <span class="w-10 text-right">{move || format_time(state.current_time.get())}</span>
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
                                    class="flex-1 h-1.5 bg-neutral-700 rounded-lg appearance-none cursor-pointer accent-primary"
                                />
                                <span class="w-10">{move || format_time(state.duration.get())}</span>
                            </div>

                            <div class="flex items-center justify-between max-w-md mx-auto w-full pt-1">
                                <button
                                    on:click=move |_| state.toggle_shuffle()
                                    class=move || format!("p-2 transition-colors {}", if state.shuffle.get() { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                >
                                    <ShuffleIcon size=20 />
                                </button>
                                <button on:click=move |_| state.previous() class="p-2 text-neutral-300 hover:text-white">
                                    <SkipBackIcon size=24 />
                                </button>
                                <button
                                    on:click=move |_| state.toggle_play()
                                    class="w-12 h-12 rounded-full bg-white text-black flex items-center justify-center shadow-xl hover:scale-105 active:scale-95 transition-all"
                                >
                                    {move || if state.is_playing.get() { view! { <PauseIcon size=22 /> }.into_any() } else { view! { <PlayIcon size=22 /> }.into_any() }}
                                </button>
                                <button on:click=move |_| state.next() class="p-2 text-neutral-300 hover:text-white">
                                    <SkipForwardIcon size=24 />
                                </button>
                                <button
                                    on:click=move |_| state.cycle_repeat()
                                    class=move || format!("p-2 transition-colors {}", if state.repeat_mode.get() != crate::state::RepeatMode::Off { "text-primary" } else { "text-neutral-400 hover:text-white" })
                                >
                                    {move || if state.repeat_mode.get() == crate::state::RepeatMode::One { view! { <Repeat1Icon size=20 /> }.into_any() } else { view! { <RepeatIcon size=20 /> }.into_any() }}
                                </button>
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
