use leptos::prelude::*;
use mymusic_core::{LyricsData, OfflineTrack, Song};
use std::collections::BTreeMap;
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement};

use crate::api::resolve_asset_url;
use crate::components::icons::{
    BookOpenIcon, CheckIcon, ChevronLeftIcon, DiscIcon, FolderPlusIcon, HardDriveIcon,
    ListMusicIcon, MicIcon, MusicIcon, PauseIcon, PlayIcon, SearchIcon, ShuffleIcon, TrashIcon,
    WifiOffIcon, ZapIcon,
};
use crate::components::lyrics::LyricsEditorModal;
use crate::state::{default_cover_fallback, format_bytes, format_time, AppStateContext};
use crate::storage::offline_db::{clear_all_offline_tracks, scan_device_files};

#[derive(Clone, PartialEq)]
struct AlbumGroup {
    name: String,
    artist: String,
    cover_url: String,
    tracks: Vec<OfflineTrack>,
    total_duration: f64,
}

#[derive(Clone, PartialEq)]
struct ArtistGroup {
    name: String,
    cover_url: String,
    tracks: Vec<OfflineTrack>,
}

#[component]
pub fn OfflinePage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    let active_tab = RwSignal::new("tracks");
    let selected_album = RwSignal::new(Option::<AlbumGroup>::None);
    let selected_artist = RwSignal::new(Option::<ArtistGroup>::None);

    let search_query = RwSignal::new(String::new());
    let sort_by = RwSignal::new("date".to_string());
    let is_scanning = RwSignal::new(false);
    let scan_progress = RwSignal::new(Option::<(usize, usize, String)>::None);
    let import_status = RwSignal::new(Option::<String>::None);
    let lyrics_modal_song = RwSignal::new(Option::<Song>::None);
    let empty_lyrics = RwSignal::new(Option::<LyricsData>::None);

    let file_input_ref = NodeRef::<leptos::html::Input>::new();
    let folder_input_ref = NodeRef::<leptos::html::Input>::new();

    Effect::new(move |_| {
        if let Some(inp) = folder_input_ref.get() {
            let _ = inp.set_attribute("webkitdirectory", "");
            let _ = inp.set_attribute("directory", "");
        }
    });

    let on_files_selected = move |ev: web_sys::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let Some(files) = input.files() else {
            return;
        };
        if files.length() == 0 {
            return;
        }
        is_scanning.set(true);
        import_status.set(Some("Extracting ID3 tags & album art in Rust WASM...".to_string()));
        wasm_bindgen_futures::spawn_local(async move {
            match scan_device_files(files, move |c, t, f| {
                scan_progress.set(Some((c, t, f)));
            })
            .await
            {
                Ok(count) => {
                    import_status.set(Some(format!(
                        "Imported {} track{} with real ID3 tags & covers!",
                        count,
                        if count == 1 { "" } else { "s" }
                    )));
                    state.refresh_offline();
                }
                Err(e) => import_status.set(Some(format!("Scan notice: {}", e))),
            }
            is_scanning.set(false);
            scan_progress.set(None);
        });
    };

    let album_groups = Memo::new(move |_| {
        let tracks = state.offline_tracks.get();
        let mut map: BTreeMap<String, AlbumGroup> = BTreeMap::new();
        for t in tracks {
            let name = t
                .song
                .album_title
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Single / Unknown Album".to_string());
            let artist = t
                .song
                .artist
                .as_ref()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Local Artist".to_string());
            let cover = resolve_asset_url(t.song.cover_url.as_deref());
            let entry = map.entry(name.clone()).or_insert_with(|| AlbumGroup {
                name,
                artist,
                cover_url: cover.clone(),
                tracks: Vec::new(),
                total_duration: 0.0,
            });
            entry.total_duration += t.song.duration;
            if entry.cover_url.is_empty() && !cover.is_empty() {
                entry.cover_url = cover;
            }
            entry.tracks.push(t);
        }
        map.into_values().collect::<Vec<_>>()
    });

    let artist_groups = Memo::new(move |_| {
        let tracks = state.offline_tracks.get();
        let mut map: BTreeMap<String, ArtistGroup> = BTreeMap::new();
        for t in tracks {
            let name = t
                .song
                .artist
                .as_ref()
                .map(|a| a.name.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Local Artist".to_string());
            let cover = resolve_asset_url(t.song.cover_url.as_deref());
            let entry = map.entry(name.clone()).or_insert_with(|| ArtistGroup {
                name,
                cover_url: cover.clone(),
                tracks: Vec::new(),
            });
            if entry.cover_url.is_empty() && !cover.is_empty() {
                entry.cover_url = cover;
            }
            entry.tracks.push(t);
        }
        map.into_values().collect::<Vec<_>>()
    });

    let filtered_tracks = Memo::new(move |_| {
        let q = search_query.get().trim().to_lowercase();
        let sort = sort_by.get();
        let mut list: Vec<OfflineTrack> = state
            .offline_tracks
            .get()
            .into_iter()
            .filter(|t| {
                if q.is_empty() {
                    return true;
                }
                let artist = t
                    .song
                    .artist
                    .as_ref()
                    .map(|a| a.name.to_lowercase())
                    .unwrap_or_default();
                let album = t
                    .song
                    .album_title
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase();
                t.song.title.to_lowercase().contains(&q) || artist.contains(&q) || album.contains(&q)
            })
            .collect();

        match sort.as_str() {
            "title" => list.sort_by(|a, b| a.song.title.to_lowercase().cmp(&b.song.title.to_lowercase())),
            "artist" => list.sort_by(|a, b| {
                let aa = a.song.artist.as_ref().map(|x| x.name.to_lowercase()).unwrap_or_default();
                let ba = b.song.artist.as_ref().map(|x| x.name.to_lowercase()).unwrap_or_default();
                aa.cmp(&ba)
            }),
            "album" => list.sort_by(|a, b| {
                let aa = a.song.album_title.as_deref().unwrap_or("").to_lowercase();
                let ba = b.song.album_title.as_deref().unwrap_or("").to_lowercase();
                aa.cmp(&ba)
            }),
            "duration" => list.sort_by(|a, b| b.song.duration.total_cmp(&a.song.duration)),
            "size" => list.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)),
            _ => list.sort_by(|a, b| b.downloaded_at.cmp(&a.downloaded_at)),
        }
        list
    });

    view! {
        <div class="space-y-6 max-w-7xl mx-auto pb-12">
            // Hidden File & Folder inputs
            <input
                node_ref=file_input_ref
                type="file"
                multiple=true
                accept="audio/*,.mp3,.flac,.wav,.m4a,.aac,.ogg,.opus,.wma"
                on:change=on_files_selected.clone()
                class="hidden"
            />
            <input
                node_ref=folder_input_ref
                type="file"
                multiple=true
                on:change=on_files_selected
                class="hidden"
            />

            // Header
            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-4 border-b border-border-subtle">
                <div>
                    <div class="flex items-center gap-2 text-xs font-semibold text-primary uppercase tracking-wider mb-1">
                        <WifiOffIcon size=15 />
                        <span>"Offline Music Library"</span>
                    </div>
                    <h1 class="text-2xl sm:text-3xl font-extrabold text-white">"Device Music & Albums"</h1>
                    <p class="text-xs text-neutral-400 mt-1 max-w-xl">
                        "Rust Lofty ID3/FLAC tag parsing, real embedded album art, and permanent offline IndexedDB storage."
                    </p>
                </div>

                <div class="flex flex-wrap items-center gap-2">
                    <button
                        on:click=move |_| state.manual_modal_open.set(true)
                        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-surface hover:bg-surface-hover border border-border-subtle text-xs text-neutral-300 hover:text-white"
                    >
                        <BookOpenIcon size=14 class="text-primary" />
                        <span>"P2P Manual"</span>
                    </button>

                    <div class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs text-neutral-300">
                        <HardDriveIcon size=15 class="text-primary" />
                        <span>
                            {move || {
                                let tracks = state.offline_tracks.get();
                                let bytes: u64 = tracks.iter().map(|t| t.size_bytes).sum();
                                format!("{} tracks • {} albums • {}", tracks.len(), album_groups.get().len(), format_bytes(bytes))
                            }}
                        </span>
                    </div>
                </div>
            </div>

            // Action Bar
            <div class="bg-surface-card border border-border-subtle rounded-2xl p-4 sm:p-5 shadow-sm space-y-4">
                <div class="flex flex-col md:flex-row md:items-center justify-between gap-3">
                    <div class="flex flex-wrap items-center gap-2">
                        <button
                            on:click=move |_| state.trigger_android_scan(true)
                            disabled=move || state.is_scanning_library.get() || is_scanning.get()
                            class="px-4 py-2.5 bg-gradient-to-r from-primary to-emerald-400 text-black font-extrabold text-xs rounded-xl hover:scale-105 active:scale-95 disabled:opacity-60 transition-all flex items-center gap-2 shadow-lg"
                        >
                            <ZapIcon size=15 />
                            <span>{move || if state.is_scanning_library.get() { "Scanning..." } else { "Rescan Library" }}</span>
                        </button>

                        <button
                            on:click=move |_| {
                                if let Some(el) = file_input_ref.get() {
                                    let inp: &HtmlInputElement = el.as_ref();
                                    inp.click();
                                }
                            }
                            disabled=move || is_scanning.get()
                            class="px-3.5 py-2.5 bg-surface hover:bg-surface-hover text-neutral-200 border border-border-subtle font-semibold text-xs rounded-xl flex items-center gap-1.5"
                        >
                            <FolderPlusIcon size=15 />
                            <span>"Pick Music Files"</span>
                        </button>

                        <button
                            on:click=move |_| {
                                if let Some(el) = folder_input_ref.get() {
                                    let inp: &HtmlInputElement = el.as_ref();
                                    inp.click();
                                }
                            }
                            disabled=move || is_scanning.get()
                            class="px-3.5 py-2.5 bg-surface hover:bg-surface-hover text-neutral-200 border border-border-subtle font-semibold text-xs rounded-xl flex items-center gap-1.5"
                        >
                            <FolderPlusIcon size=15 />
                            <span>"Scan Folder"</span>
                        </button>

                        <Show when=move || !filtered_tracks.get().is_empty()>
                            <button
                                on:click=move |_| {
                                    let list: Vec<Song> = filtered_tracks.get_untracked().into_iter().map(|t| t.song).collect();
                                    if let Some(first) = list.first().cloned() {
                                        state.play_track(first, Some(list), Some(0));
                                    }
                                }
                                class="px-3.5 py-2.5 bg-neutral-800 hover:bg-neutral-700 text-neutral-100 font-semibold text-xs rounded-xl flex items-center gap-1.5"
                            >
                                <PlayIcon size=14 class="text-primary" />
                                <span>"Play All"</span>
                            </button>

                            <button
                                on:click=move |_| {
                                    let mut list: Vec<Song> = filtered_tracks.get_untracked().into_iter().map(|t| t.song).collect();
                                    let len = list.len();
                                    if len > 1 {
                                        for i in (1..len).rev() {
                                            let j = (js_sys::Math::random() * ((i + 1) as f64)).floor() as usize;
                                            list.swap(i, j.min(i));
                                        }
                                    }
                                    if let Some(first) = list.first().cloned() {
                                        state.play_track(first, Some(list), Some(0));
                                    }
                                }
                                class="px-3.5 py-2.5 bg-neutral-800 hover:bg-neutral-700 text-neutral-100 font-semibold text-xs rounded-xl flex items-center gap-1.5"
                            >
                                <ShuffleIcon size=14 class="text-primary" />
                                <span>"Shuffle"</span>
                            </button>
                        </Show>
                    </div>

                    <Show when=move || !state.offline_tracks.get().is_empty()>
                        <div class="flex items-center gap-2">
                            <div class="relative flex-1 sm:w-56">
                                <SearchIcon size=14 class="absolute left-3 top-1/2 -translate-y-1/2 text-neutral-500" />
                                <input
                                    type="text"
                                    placeholder="Search tracks, albums..."
                                    prop:value=move || search_query.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            search_query.set(el.value());
                                        }
                                    }
                                    class="w-full pl-8 pr-3 py-1.5 bg-surface border border-border-subtle rounded-lg text-xs text-white placeholder-neutral-500 focus:outline-none focus:border-primary"
                                />
                            </div>

                            <Show when=move || active_tab.get() == "tracks">
                                <select
                                    on:change=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) {
                                            sort_by.set(el.value());
                                        }
                                    }
                                    class="bg-surface border border-border-subtle rounded-lg px-2 py-1.5 text-xs text-neutral-300 outline-none"
                                >
                                    <option value="date">"Date Added"</option>
                                    <option value="title">"Title (A-Z)"</option>
                                    <option value="artist">"Artist"</option>
                                    <option value="album">"Album"</option>
                                    <option value="duration">"Duration"</option>
                                    <option value="size">"File Size"</option>
                                </select>
                            </Show>

                            <button
                                on:click=move |_| {
                                    if web_sys::window()
                                        .and_then(|w| w.confirm_with_message("Remove all offline tracks from local device storage?").ok())
                                        .unwrap_or(false)
                                    {
                                        wasm_bindgen_futures::spawn_local(async move {
                                            let _ = clear_all_offline_tracks().await;
                                            state.refresh_offline();
                                        });
                                        selected_album.set(None);
                                        selected_artist.set(None);
                                    }
                                }
                                class="p-2 text-neutral-400 hover:text-red-400 bg-surface border border-border-subtle rounded-lg"
                                title="Clear all offline tracks"
                            >
                                <TrashIcon size=14 />
                            </button>
                        </div>
                    </Show>
                </div>

                <Show when=move || is_scanning.get() && scan_progress.get().is_some()>
                    {move || scan_progress.get().map(|(c, t, f)| {
                        let pct = if t > 0 { (c * 100) / t } else { 0 };
                        view! {
                            <div class="p-3 rounded-xl bg-primary/10 border border-primary/20 space-y-1.5">
                                <div class="flex justify-between text-xs text-primary font-semibold">
                                    <span>{format!("Extracting ID3 tags & covers ({}/{})", c, t)}</span>
                                    <span>{format!("{}%", pct)}</span>
                                </div>
                                <div class="w-full h-1.5 bg-neutral-800 rounded-full overflow-hidden">
                                    <div class="h-full bg-primary" style=format!("width: {}%;", pct) />
                                </div>
                                <div class="text-[11px] font-mono text-neutral-400 truncate">{f}</div>
                            </div>
                        }
                    })}
                </Show>

                <Show when=move || import_status.get().is_some() && !is_scanning.get()>
                    <div class="p-3 rounded-xl bg-emerald-950/40 border border-emerald-500/30 text-emerald-300 text-xs flex items-center gap-2">
                        <CheckIcon size=15 />
                        <span>{move || import_status.get().unwrap_or_default()}</span>
                    </div>
                </Show>
            </div>

            // Section Tabs (Tracks / Albums / Artists)
            <Show when=move || selected_album.get().is_none() && selected_artist.get().is_none()>
                <div class="flex items-center gap-2 border-b border-border-subtle pb-3 overflow-x-auto">
                    <button
                        on:click=move |_| active_tab.set("tracks")
                        class=move || format!(
                            "px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center gap-2 {}",
                            if active_tab.get() == "tracks" { "bg-primary text-black" } else { "bg-surface hover:bg-surface-hover text-neutral-300" }
                        )
                    >
                        <MusicIcon size=15 />
                        <span>{move || format!("All Tracks ({})", state.offline_tracks.get().len())}</span>
                    </button>

                    <button
                        on:click=move |_| active_tab.set("albums")
                        class=move || format!(
                            "px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center gap-2 {}",
                            if active_tab.get() == "albums" { "bg-primary text-black" } else { "bg-surface hover:bg-surface-hover text-neutral-300" }
                        )
                    >
                        <DiscIcon size=15 />
                        <span>{move || format!("Albums ({})", album_groups.get().len())}</span>
                    </button>

                    <button
                        on:click=move |_| active_tab.set("artists")
                        class=move || format!(
                            "px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center gap-2 {}",
                            if active_tab.get() == "artists" { "bg-primary text-black" } else { "bg-surface hover:bg-surface-hover text-neutral-300" }
                        )
                    >
                        <MicIcon size=15 />
                        <span>{move || format!("Artists ({})", artist_groups.get().len())}</span>
                    </button>
                </div>
            </Show>

            // Selected Album Drilldown
            {move || selected_album.get().map(|alb| {
                let songs: Vec<Song> = alb.tracks.iter().map(|t| t.song.clone()).collect();
                let songs_play = songs.clone();
                let songs_shuf = songs.clone();
                let cov = if alb.cover_url.is_empty() {
                    default_cover_fallback(&alb.name, &alb.artist, &alb.name)
                } else {
                    alb.cover_url.clone()
                };
                view! {
                    <div class="space-y-6">
                        <button
                            on:click=move |_| selected_album.set(None)
                            class="flex items-center gap-1.5 text-xs text-neutral-400 hover:text-white font-semibold"
                        >
                            <ChevronLeftIcon size=16 />
                            <span>"Back to All Albums"</span>
                        </button>

                        <div class="flex flex-col sm:flex-row items-center sm:items-end gap-6 bg-gradient-to-b from-surface-card to-[#121212] border border-border-subtle p-6 rounded-2xl">
                            <img src=cov alt=alb.name.clone() class="w-44 h-44 rounded-2xl object-cover shadow-2xl bg-neutral-900" />
                            <div class="space-y-3 text-center sm:text-left">
                                <span class="text-[11px] font-bold uppercase tracking-wider text-primary">"Album"</span>
                                <h2 class="text-2xl sm:text-3xl font-extrabold text-white">{alb.name}</h2>
                                <div class="text-xs text-neutral-300">
                                    {format!("{} • {} songs • {}", alb.artist, alb.tracks.length_or_len(), format_time(alb.total_duration))}
                                </div>
                                <div class="flex items-center justify-center sm:justify-start gap-3 pt-2">
                                    <button
                                        on:click=move |_| {
                                            if let Some(first) = songs_play.first().cloned() {
                                                state.play_track(first, Some(songs_play.clone()), Some(0));
                                            }
                                        }
                                        class="px-6 py-2.5 bg-primary text-black font-extrabold text-xs rounded-full flex items-center gap-2 shadow-lg"
                                    >
                                        <PlayIcon size=16 />
                                        <span>"Play Album"</span>
                                    </button>
                                    <button
                                        on:click=move |_| {
                                            let mut list = songs_shuf.clone();
                                            let len = list.len();
                                            if len > 1 {
                                                for i in (1..len).rev() {
                                                    let j = (js_sys::Math::random() * ((i + 1) as f64)).floor() as usize;
                                                    list.swap(i, j.min(i));
                                                }
                                            }
                                            if let Some(first) = list.first().cloned() {
                                                state.play_track(first, Some(list), Some(0));
                                            }
                                        }
                                        class="px-4 py-2.5 bg-surface hover:bg-surface-hover text-white border border-border-subtle font-semibold text-xs rounded-full flex items-center gap-1.5"
                                    >
                                        <ShuffleIcon size=15 />
                                        <span>"Shuffle"</span>
                                    </button>
                                </div>
                            </div>
                        </div>

                        <div class="space-y-1.5">
                            {alb.tracks.into_iter().enumerate().map(|(i, item)| {
                                let song = item.song.clone();
                                let q = songs.clone();
                                let song_lrc = song.clone();
                                let song_q = song.clone();
                                let sid = song.id;
                                let dur = song.duration;
                                view! {
                                    <div class="flex items-center justify-between p-2.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle">
                                        <div
                                            on:click=move |_| state.play_track(song.clone(), Some(q.clone()), Some(i))
                                            class="flex items-center gap-3 flex-1 min-w-0 cursor-pointer"
                                        >
                                            <span class="w-5 text-xs font-mono text-neutral-500 text-center">{i + 1}</span>
                                            <div class="min-w-0 flex-1">
                                                <div class=move || format!("text-sm font-semibold truncate {}", if state.current_track.get().map(|t| t.id) == Some(sid) { "text-primary" } else { "text-neutral-100" })>
                                                    {item.song.title}
                                                </div>
                                                <div class="text-xs text-neutral-400 truncate">
                                                    {item.song.artist.map(|a| a.name).unwrap_or_default()}
                                                </div>
                                            </div>
                                        </div>
                                        <div class="flex items-center gap-2">
                                            <span class="text-xs text-neutral-400 font-mono">{format_time(dur)}</span>
                                            <button on:click=move |_| lyrics_modal_song.set(Some(song_lrc.clone())) class="p-1.5 text-neutral-400 hover:text-primary" title="Add/View Lyrics">
                                                <MicIcon size=15 />
                                            </button>
                                            <button on:click=move |_| state.add_to_queue(song_q.clone()) class="p-1.5 text-neutral-400 hover:text-white" title="Add to queue">
                                                <ListMusicIcon size=15 />
                                            </button>
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                }
            })}

            // Selected Artist Drilldown
            {move || selected_artist.get().map(|art| {
                let songs: Vec<Song> = art.tracks.iter().map(|t| t.song.clone()).collect();
                let songs_play = songs.clone();
                let cov = if art.cover_url.is_empty() {
                    default_cover_fallback(&art.name, &art.name, "Artist")
                } else {
                    art.cover_url.clone()
                };
                view! {
                    <div class="space-y-6">
                        <button
                            on:click=move |_| selected_artist.set(None)
                            class="flex items-center gap-1.5 text-xs text-neutral-400 hover:text-white font-semibold"
                        >
                            <ChevronLeftIcon size=16 />
                            <span>"Back to Artists"</span>
                        </button>

                        <div class="flex flex-col sm:flex-row items-center gap-6 bg-surface-card border border-border-subtle p-6 rounded-2xl">
                            <img src=cov alt=art.name.clone() class="w-36 h-36 rounded-full object-cover shadow-2xl border-2 border-neutral-700" />
                            <div class="space-y-3 text-center sm:text-left">
                                <span class="text-[11px] font-bold uppercase tracking-wider text-primary">"Artist"</span>
                                <h2 class="text-2xl sm:text-3xl font-extrabold text-white">{art.name}</h2>
                                <button
                                    on:click=move |_| {
                                        if let Some(first) = songs_play.first().cloned() {
                                            state.play_track(first, Some(songs_play.clone()), Some(0));
                                        }
                                    }
                                    class="px-6 py-2.5 bg-primary text-black font-extrabold text-xs rounded-full inline-flex items-center gap-2"
                                >
                                    <PlayIcon size=16 />
                                    <span>"Play Artist"</span>
                                </button>
                            </div>
                        </div>

                        <div class="space-y-1.5">
                            {art.tracks.into_iter().enumerate().map(|(i, item)| {
                                let song = item.song.clone();
                                let q = songs.clone();
                                let song_lrc = song.clone();
                                let song_q = song.clone();
                                let dur = song.duration;
                                view! {
                                    <div class="flex items-center justify-between p-2.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle">
                                        <div
                                            on:click=move |_| state.play_track(song.clone(), Some(q.clone()), Some(i))
                                            class="flex items-center gap-3 flex-1 min-w-0 cursor-pointer"
                                        >
                                            <div class="min-w-0 flex-1">
                                                <div class="text-sm font-semibold text-neutral-100 truncate">{item.song.title}</div>
                                                <div class="text-xs text-neutral-400 truncate">{item.song.album_title.unwrap_or_else(|| "Single".to_string())}</div>
                                            </div>
                                        </div>
                                        <div class="flex items-center gap-2">
                                            <span class="text-xs text-neutral-400 font-mono">{format_time(dur)}</span>
                                            <button on:click=move |_| lyrics_modal_song.set(Some(song_lrc.clone())) class="p-1.5 text-neutral-400 hover:text-primary" title="Lyrics">
                                                <MicIcon size=15 />
                                            </button>
                                            <button on:click=move |_| state.add_to_queue(song_q.clone()) class="p-1.5 text-neutral-400 hover:text-white" title="Queue">
                                                <ListMusicIcon size=15 />
                                            </button>
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                }
            })}

            // Tab Views
            <Show when=move || selected_album.get().is_none() && selected_artist.get().is_none()>
                {move || match active_tab.get() {
                    "albums" => {
                        let albums = album_groups.get();
                        if albums.is_empty() {
                            view! { <div class="py-12 text-center text-neutral-500 text-sm">"No albums yet. Pick songs from your device."</div> }.into_any()
                        } else {
                            view! {
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                    {albums.into_iter().map(|alb| {
                                        let alb_click = alb.clone();
                                        let cov = if alb.cover_url.is_empty() {
                                            default_cover_fallback(&alb.name, &alb.artist, &alb.name)
                                        } else {
                                            alb.cover_url.clone()
                                        };
                                        view! {
                                            <div
                                                on:click=move |_| selected_album.set(Some(alb_click.clone()))
                                                class="p-3 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle cursor-pointer group transition-all"
                                            >
                                                <div class="relative aspect-square rounded-lg overflow-hidden mb-3 bg-neutral-900">
                                                    <img src=cov alt=alb.name.clone() class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300" />
                                                </div>
                                                <div class="font-bold text-sm text-white truncate group-hover:text-primary">{alb.name}</div>
                                                <div class="text-xs text-neutral-400 truncate mt-0.5">
                                                    {format!("{} • {} songs", alb.artist, alb.tracks.len())}
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }
                    }
                    "artists" => {
                        let artists = artist_groups.get();
                        if artists.is_empty() {
                            view! { <div class="py-12 text-center text-neutral-500 text-sm">"No artists yet."</div> }.into_any()
                        } else {
                            view! {
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                    {artists.into_iter().map(|art| {
                                        let art_click = art.clone();
                                        let cov = if art.cover_url.is_empty() {
                                            default_cover_fallback(&art.name, &art.name, "Artist")
                                        } else {
                                            art.cover_url.clone()
                                        };
                                        view! {
                                            <div
                                                on:click=move |_| selected_artist.set(Some(art_click.clone()))
                                                class="bg-surface-card hover:bg-surface-hover border border-border-subtle rounded-2xl p-4 cursor-pointer group flex flex-col items-center text-center space-y-3"
                                            >
                                                <img src=cov alt=art.name.clone() class="w-28 h-28 rounded-full object-cover border-2 border-border-subtle group-hover:border-primary shadow-md" />
                                                <div class="w-full">
                                                    <div class="font-bold text-white text-sm truncate group-hover:text-primary">{art.name}</div>
                                                    <div class="text-[11px] text-neutral-400 mt-0.5">{format!("{} songs", art.tracks.len())}</div>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }
                    }
                    _ => {
                        let tracks = filtered_tracks.get();
                        if tracks.is_empty() {
                            view! {
                                <div class="py-16 text-center max-w-md mx-auto space-y-4">
                                    <div class="w-16 h-16 rounded-2xl bg-primary/10 border border-primary/30 text-primary flex items-center justify-center mx-auto">
                                        <MusicIcon size=32 />
                                    </div>
                                    <h2 class="text-lg font-bold text-white">"No device songs scanned yet"</h2>
                                    <p class="text-xs text-neutral-400 leading-relaxed">
                                        "Tap Pick Music Files or Scan Folder to load MP3, FLAC, WAV, or M4A songs from your phone's storage."
                                    </p>
                                </div>
                            }.into_any()
                        } else {
                            let all_songs: Vec<Song> = tracks.iter().map(|t| t.song.clone()).collect();
                            view! {
                                <div class="space-y-1.5">
                                    {tracks.into_iter().enumerate().map(|(idx, item)| {
                                        let sid = item.song.id;
                                        let song = item.song.clone();
                                        let q = all_songs.clone();
                                        let song_lrc = song.clone();
                                        let song_q = song.clone();
                                        let cover = resolve_asset_url(song.cover_url.as_deref());
                                        let artist = song.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local Artist".to_string());
                                        let album = song.album_title.clone();
                                        let codec = song.codec.clone();
                                        let dur = song.duration;

                                        view! {
                                            <div class=move || format!(
                                                "flex items-center justify-between p-2.5 rounded-xl border transition-all group {}",
                                                if state.current_track.get().map(|t| t.id) == Some(sid) {
                                                    "bg-surface-active/80 border-primary/40"
                                                } else {
                                                    "bg-surface-card hover:bg-surface-hover border-border-subtle"
                                                }
                                            )>
                                                <div
                                                    on:click=move |_| {
                                                        if state.current_track.get_untracked().map(|t| t.id) == Some(sid) {
                                                            state.toggle_play();
                                                        } else {
                                                            state.play_track(song.clone(), Some(q.clone()), Some(idx));
                                                        }
                                                    }
                                                    class="flex items-center gap-3 flex-1 min-w-0 cursor-pointer"
                                                >
                                                    <div class="relative w-11 h-11 rounded-lg overflow-hidden flex-shrink-0 bg-neutral-900 border border-neutral-800">
                                                        <img src=cover alt="" class="w-full h-full object-cover" />
                                                        <div class="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                                                            {move || {
                                                                let playing = state.current_track.get().map(|t| t.id) == Some(sid) && state.is_playing.get();
                                                                if playing { view! { <PauseIcon size=15 class="text-primary" /> }.into_any() } else { view! { <PlayIcon size=15 class="text-white" /> }.into_any() }
                                                            }}
                                                        </div>
                                                    </div>

                                                    <div class="min-w-0 flex-1">
                                                        <div class=move || format!("text-xs sm:text-sm font-semibold truncate {}", if state.current_track.get().map(|t| t.id) == Some(sid) { "text-primary" } else { "text-neutral-100 group-hover:text-primary" })>
                                                            {item.song.title}
                                                        </div>
                                                        <div class="text-[11px] text-neutral-400 truncate flex items-center gap-1.5 mt-0.5">
                                                            <span>{artist}</span>
                                                            {album.map(|al| view! { <span>{format!("• {}", al)}</span> })}
                                                            <span class="font-mono text-neutral-500">{format!("• {}", format_bytes(item.size_bytes))}</span>
                                                            {codec.map(|c| view! { <span class="text-[10px] bg-neutral-800/80 px-1 rounded text-neutral-400">{c}</span> })}
                                                        </div>
                                                    </div>
                                                </div>

                                                <div class="flex items-center gap-1.5 sm:gap-3 pl-2">
                                                    <span class="text-xs text-neutral-400 font-mono hidden sm:inline">{format_time(dur)}</span>
                                                    <button
                                                        on:click=move |_| lyrics_modal_song.set(Some(song_lrc.clone()))
                                                        class="p-1.5 text-neutral-400 hover:text-primary hover:bg-surface rounded-lg"
                                                        title="View or add lyrics"
                                                    >
                                                        <MicIcon size=15 />
                                                    </button>
                                                    <button
                                                        on:click=move |_| state.add_to_queue(song_q.clone())
                                                        class="p-1.5 text-neutral-400 hover:text-white hover:bg-surface rounded-lg"
                                                        title="Add to queue"
                                                    >
                                                        <ListMusicIcon size=15 />
                                                    </button>
                                                    <button
                                                        on:click=move |_| {
                                                            state.remove_device_track(sid);
                                                        }
                                                        class="p-1.5 text-neutral-500 hover:text-red-400 hover:bg-surface rounded-lg"
                                                        title="Remove track"
                                                    >
                                                        <TrashIcon size=15 />
                                                    </button>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }
                    }
                }}
            </Show>

            <LyricsEditorModal
                song=lyrics_modal_song.into()
                initial_lyrics=empty_lyrics.into()
                on_close=move |_| lyrics_modal_song.set(None)
                on_saved=move |_| {}
                on_deleted=move |_| {}
            />
        </div>
    }
}

trait TrackLenCompat {
    fn length_or_len(&self) -> usize;
}
impl<T> TrackLenCompat for Vec<T> {
    fn length_or_len(&self) -> usize {
        self.len()
    }
}
