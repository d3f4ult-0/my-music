use leptos::prelude::*;
use mymusic_core::HomeFeed;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

use crate::api::{api_get, resolve_asset_url};
use crate::components::common::{AlbumCard, ArtistCard, SongRow};
use crate::components::icons::{
    BookOpenIcon, CheckIcon, MusicIcon, PauseIcon, PlayIcon, RadioIcon, WifiOffIcon, ZapIcon,
};
use crate::state::AppStateContext;
use crate::storage::offline_db::scan_device_files;

#[component]
pub fn HomePage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let feed = RwSignal::new(Option::<HomeFeed>::None);
    let loading = RwSignal::new(true);
    let is_scanning = RwSignal::new(false);
    let scan_msg = RwSignal::new(Option::<String>::None);
    let scan_progress = RwSignal::new(Option::<(usize, usize, String)>::None);
    let file_input_ref = NodeRef::<leptos::html::Input>::new();

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match api_get::<HomeFeed>("/home").await {
                Ok(f) => feed.set(Some(f)),
                Err(_) => feed.set(Some(HomeFeed {
                    greeting: "Welcome to MyMusic".to_string(),
                    ..Default::default()
                })),
            }
            loading.set(false);
        });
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
        scan_msg.set(Some("Scanning & extracting ID3 tags and cover art...".to_string()));
        wasm_bindgen_futures::spawn_local(async move {
            match scan_device_files(files, move |cur, tot, fname| {
                scan_progress.set(Some((cur, tot, fname)));
            })
            .await
            {
                Ok(count) => {
                    scan_msg.set(Some(format!(
                        "Imported {} song{} with album art!",
                        count,
                        if count == 1 { "" } else { "s" }
                    )));
                    state.refresh_offline();
                }
                Err(e) => scan_msg.set(Some(format!("Notice: {}", e))),
            }
            is_scanning.set(false);
            scan_progress.set(None);
        });
    };

    view! {
        <div class="space-y-8 max-w-7xl mx-auto pb-10">
            <input
                node_ref=file_input_ref
                type="file"
                multiple=true
                accept="audio/*,.mp3,.flac,.wav,.m4a,.aac,.ogg,.opus,.wma"
                on:change=on_files_selected
                class="hidden"
            />

            <div>
                <h1 class="text-2xl md:text-3xl font-bold tracking-tight text-white mb-1.5">
                    {move || feed.get().map(|f| f.greeting).unwrap_or_else(|| "Welcome to MyMusic".to_string())}
                </h1>
                <p class="text-xs md:text-sm text-neutral-400">
                    "Pure Rust lossless music player, offline storage scanner, 5-band equalizer & P2P Wi-Fi sharing."
                </p>
            </div>

            // Hero Cards
            <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div class="p-4 sm:p-5 rounded-2xl bg-gradient-to-br from-neutral-900 to-[#181818] border border-border-subtle shadow-sm flex flex-col justify-between space-y-4">
                    <div class="space-y-2">
                        <div class="w-10 h-10 rounded-xl bg-primary/20 text-primary border border-primary/30 flex items-center justify-center">
                            <MusicIcon size=20 />
                        </div>
                        <div>
                            <h3 class="font-bold text-white text-base">"Your Downloaded Music"</h3>
                            <p class="text-xs text-neutral-400 mt-0.5 leading-relaxed">
                                "Scan MP3, FLAC, M4A, or WAV songs stored on your device. Play offline anytime with zero internet."
                            </p>
                        </div>
                    </div>

                    <div class="flex flex-wrap items-center gap-2 pt-1">
                        <button
                            on:click=move |_| state.trigger_android_scan(true)
                            disabled=move || state.is_scanning_library.get() || is_scanning.get()
                            class="px-4 py-2 bg-gradient-to-r from-primary to-emerald-400 text-black font-extrabold text-xs rounded-xl hover:scale-105 active:scale-95 disabled:opacity-50 transition-all flex items-center gap-1.5 shadow-md"
                        >
                            <ZapIcon size=14 />
                            <span>{move || if state.is_scanning_library.get() { "Scanning..." } else { "Auto-Scan Phone" }}</span>
                        </button>

                        <button
                            on:click=move |_| {
                                if let Some(inp) = file_input_ref.get() {
                                    let el: &HtmlInputElement = inp.as_ref();
                                    el.click();
                                }
                            }
                            disabled=move || is_scanning.get()
                            class="px-3.5 py-2 bg-surface hover:bg-surface-hover text-white border border-border-subtle rounded-xl text-xs font-semibold flex items-center gap-1.5"
                        >
                            <span>"Pick Files"</span>
                        </button>

                        <button
                            on:click=move |_| state.navigate("/offline")
                            class="px-3.5 py-2 bg-surface hover:bg-surface-hover text-white border border-border-subtle rounded-xl text-xs font-semibold flex items-center gap-1.5"
                        >
                            <WifiOffIcon size=14 class="text-primary" />
                            <span>{move || format!("Library ({})", state.offline_tracks.get().len())}</span>
                        </button>
                    </div>
                </div>

                <div class="p-4 sm:p-5 rounded-2xl bg-gradient-to-br from-blue-950/30 to-[#181818] border border-blue-500/25 shadow-sm flex flex-col justify-between space-y-4">
                    <div class="space-y-2">
                        <div class="w-10 h-10 rounded-xl bg-blue-500/20 text-blue-400 border border-blue-500/30 flex items-center justify-center">
                            <RadioIcon size=20 />
                        </div>
                        <div>
                            <h3 class="font-bold text-white text-base">"P2P Wi-Fi & Hotspot Sharing"</h3>
                            <p class="text-xs text-neutral-400 mt-0.5 leading-relaxed">
                                "Stream lossless music directly between phones & PCs on the same Wi-Fi or hotspot. Zero accounts."
                            </p>
                        </div>
                    </div>

                    <div class="flex flex-wrap items-center gap-2 pt-1">
                        <button
                            on:click=move |_| state.navigate("/peers")
                            class="px-4 py-2 bg-blue-500 text-white font-bold text-xs rounded-xl hover:scale-105 active:scale-95 transition-all flex items-center gap-1.5 shadow-md"
                        >
                            <RadioIcon size=14 />
                            <span>"Connect to Peers"</span>
                        </button>

                        <button
                            on:click=move |_| state.manual_modal_open.set(true)
                            class="px-3.5 py-2 bg-surface hover:bg-surface-hover text-white border border-border-subtle rounded-xl text-xs font-semibold flex items-center gap-1.5"
                        >
                            <BookOpenIcon size=14 class="text-blue-400" />
                            <span>"User Manual"</span>
                        </button>
                    </div>
                </div>
            </div>

            // Progress / Notice
            <Show when=move || is_scanning.get() && scan_progress.get().is_some()>
                {move || scan_progress.get().map(|(cur, tot, file)| {
                    let pct = if tot > 0 { (cur * 100) / tot } else { 0 };
                    view! {
                        <div class="p-3.5 rounded-xl bg-primary/10 border border-primary/20 space-y-2">
                            <div class="flex justify-between text-xs">
                                <span class="font-semibold text-primary">{format!("Scanning device songs ({}/{})...", cur, tot)}</span>
                                <span class="text-neutral-400 font-mono">{format!("{}%", pct)}</span>
                            </div>
                            <div class="w-full h-1.5 bg-neutral-800 rounded-full overflow-hidden">
                                <div class="h-full bg-primary" style=format!("width: {}%;", pct) />
                            </div>
                            <p class="text-[11px] text-neutral-400 truncate font-mono">{file}</p>
                        </div>
                    }
                })}
            </Show>

            <Show when=move || scan_msg.get().is_some() && !is_scanning.get()>
                <div class="p-3 rounded-xl bg-emerald-950/40 border border-emerald-500/30 text-emerald-300 text-xs flex items-center gap-2">
                    <CheckIcon size=15 />
                    <span>{move || scan_msg.get().unwrap_or_default()}</span>
                </div>
            </Show>

            // Device Library Quick Grid
            <Show when=move || !state.offline_tracks.get().is_empty()>
                <section class="space-y-3">
                    <div class="flex items-center justify-between">
                        <h2 class="text-lg font-bold text-white">"On Your Device"</h2>
                        <button on:click=move |_| state.navigate("/offline") class="text-xs font-semibold text-primary hover:underline">
                            "View All"
                        </button>
                    </div>
                    <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
                        {move || {
                            let all_tracks = state.offline_tracks.get();
                            let queue: Vec<_> = all_tracks.iter().map(|t| t.song.clone()).collect();
                            all_tracks.into_iter().take(6).enumerate().map(|(idx, ot)| {
                                let song = ot.song;
                                let sid = song.id;
                                let title = song.title.clone();
                                let artist = song.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Local".to_string());
                                let cover = resolve_asset_url(song.cover_url.as_deref());
                                let q = queue.clone();
                                let s = song.clone();
                                view! {
                                    <div
                                        on:click=move |_| {
                                            if state.current_track.get_untracked().map(|t| t.id) == Some(sid) {
                                                state.toggle_play();
                                            } else {
                                                state.play_track(s.clone(), Some(q.clone()), Some(idx));
                                            }
                                        }
                                        class="flex items-center justify-between p-2 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle cursor-pointer group"
                                    >
                                        <div class="flex items-center gap-3 min-w-0">
                                            <img src=cover alt="" class="w-11 h-11 rounded-lg object-cover bg-neutral-900 flex-shrink-0" />
                                            <div class="min-w-0">
                                                <div class="text-xs font-bold text-white truncate">{title}</div>
                                                <div class="text-[11px] text-neutral-400 truncate">{artist}</div>
                                            </div>
                                        </div>
                                        <div class="p-2 text-primary">
                                            {move || {
                                                let playing = state.current_track.get().map(|t| t.id) == Some(sid) && state.is_playing.get();
                                                if playing { view! { <PauseIcon size=15 /> }.into_any() } else { view! { <PlayIcon size=15 /> }.into_any() }
                                            }}
                                        </div>
                                    </div>
                                }
                            }).collect_view()
                        }}
                    </div>
                </section>
            </Show>

            // Remote Feed Sections
            {move || {
                if loading.get() {
                    return view! { <div class="py-12 text-center text-neutral-500 text-sm">"Curating your music space..."</div> }.into_any();
                }
                let Some(f) = feed.get() else {
                    return view! { <div></div> }.into_any();
                };
                let releases = f.new_releases;
                let popular = f.popular_songs;
                let artists = f.featured_artists;
                view! {
                    <div class="space-y-8">
                        {(!releases.is_empty()).then(|| view! {
                            <section>
                                <h2 class="text-xl font-bold text-white mb-4">"New Releases"</h2>
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                    {releases.into_iter().map(|a| view! { <AlbumCard album=a /> }).collect_view()}
                                </div>
                            </section>
                        })}

                        {(!popular.is_empty()).then(|| {
                            let ctx = popular.clone();
                            view! {
                                <section>
                                    <h2 class="text-xl font-bold text-white mb-4">"Popular Tracks"</h2>
                                    <div class="bg-surface-card/60 border border-border-subtle rounded-xl p-2 divide-y divide-border-subtle/40">
                                        {popular.into_iter().enumerate().map(|(idx, s)| {
                                            view! { <SongRow song=s index=idx playlist_context=ctx.clone() /> }
                                        }).collect_view()}
                                    </div>
                                </section>
                            }
                        })}

                        {(!artists.is_empty()).then(|| view! {
                            <section>
                                <h2 class="text-xl font-bold text-white mb-4">"Featured Artists"</h2>
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
                                    {artists.into_iter().map(|ar| view! { <ArtistCard artist=ar /> }).collect_view()}
                                </div>
                            </section>
                        })}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
