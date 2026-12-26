use leptos::prelude::*;
use mymusic_core::{AlbumBasic, ArtistBasic, PeerNodeInfo, PlaylistBasic};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

use crate::api::{api_get, get_server_url, resolve_asset_url, set_server_url, url_encode};
use crate::components::common::{AddToPlaylistModal, ReportModal};
use crate::components::icons::{
    CheckIcon, ChevronLeftIcon, ChevronRightIcon, DiscIcon, HeartIcon, HistoryIcon, HomeIcon,
    LibraryIcon, ListMusicIcon, PlusIcon, RadioIcon, SearchIcon, SettingsIcon, ShieldIcon,
    UploadIcon, WifiOffIcon, XIcon, ZapIcon,
};
use crate::components::lyrics::{SpicyLyricsFullscreen, SpicyLyricsPanel};
use crate::components::p2p::P2PUserManualModal;
use crate::components::player::{GlobalAudioPlayer, QueueDrawer};
use crate::state::AppStateContext;

#[component]
pub fn Sidebar() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let filter_type = RwSignal::new("all");
    let playlists = RwSignal::new(Vec::<PlaylistBasic>::new());
    let artists = RwSignal::new(Vec::<ArtistBasic>::new());
    let albums = RwSignal::new(Vec::<AlbumBasic>::new());

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(d) = api_get::<Vec<PlaylistBasic>>("/playlists").await {
                playlists.set(d);
            }
            if let Ok(d) = api_get::<Vec<ArtistBasic>>("/artists").await {
                artists.set(d);
            }
            if let Ok(d) = api_get::<Vec<AlbumBasic>>("/albums").await {
                albums.set(d);
            }
        });
    });

    let nav_btn = move |path: &'static str, label: &'static str, icon_view: AnyView| {
        view! {
            <button
                on:click=move |_| state.navigate(path)
                class=move || {
                    let active = state.route.get() == path;
                    format!(
                        "w-full flex items-center gap-3 px-3 py-2 rounded-xl text-sm font-semibold transition-all text-left {}",
                        if active {
                            "bg-surface-active text-white"
                        } else {
                            "text-neutral-400 hover:text-neutral-100 hover:bg-surface-hover"
                        }
                    )
                }
            >
                {icon_view}
                <span>{label}</span>
            </button>
        }
    };

    view! {
        <aside class="hidden md:flex flex-col w-72 lg:w-80 bg-[#121212] border-r border-border-subtle p-2 select-none flex-shrink-0 gap-2">
            // Top Nav Card
            <div class="bg-surface-card/60 border border-border-subtle/40 rounded-xl p-3 space-y-1">
                {nav_btn("/", "Home", view! { <HomeIcon size=19 /> }.into_any())}
                {nav_btn("/search", "Search", view! { <SearchIcon size=19 /> }.into_any())}
                {nav_btn("/offline", "Device Library", view! { <WifiOffIcon size=19 class="text-primary" /> }.into_any())}
                {nav_btn("/peers", "P2P & LAN Sharing", view! { <RadioIcon size=19 class="text-primary" /> }.into_any())}
                {nav_btn("/studio", "Import Music", view! { <UploadIcon size=19 /> }.into_any())}
            </div>

            // Your Library Box
            <div class="flex-1 bg-surface-card/60 border border-border-subtle/40 rounded-xl p-3 flex flex-col min-h-0 overflow-hidden">
                <div class="flex items-center justify-between px-2 py-1 mb-2">
                    <button
                        on:click=move |_| state.navigate("/playlists")
                        class="flex items-center gap-2 text-neutral-300 hover:text-white font-bold text-sm transition-colors"
                    >
                        <DiscIcon size=20 class="text-neutral-400" />
                        <span>"Your Library"</span>
                    </button>

                    <button
                        on:click=move |_| state.navigate("/studio")
                        class="flex items-center gap-1 text-xs font-semibold px-2.5 py-1 rounded-full bg-surface hover:bg-surface-hover text-neutral-200 border border-border-subtle hover:text-white"
                    >
                        <PlusIcon size=14 />
                        <span>"Create"</span>
                    </button>
                </div>

                // Filter Pills
                <div class="flex items-center gap-1.5 px-2 py-1 mb-2 overflow-x-auto scrollbar-none">
                    {[("playlists", "Playlists"), ("albums", "Albums"), ("artists", "Artists")]
                        .into_iter()
                        .map(|(key, label)| {
                            view! {
                                <button
                                    on:click=move |_| {
                                        if filter_type.get_untracked() == key {
                                            filter_type.set("all");
                                        } else {
                                            filter_type.set(key);
                                        }
                                    }
                                    class=move || format!(
                                        "px-3 py-1 rounded-full text-xs font-medium transition-all {}",
                                        if filter_type.get() == key {
                                            "bg-white text-black"
                                        } else {
                                            "bg-surface hover:bg-surface-hover text-neutral-300"
                                        }
                                    )
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>

                // Quick Links
                <div class="flex-1 overflow-y-auto space-y-1 pr-1 mt-1">
                    <button
                        on:click=move |_| state.navigate("/favorites")
                        class="w-full flex items-center gap-3 p-2 rounded-lg hover:bg-surface-hover text-left transition-colors"
                    >
                        <div class="w-10 h-10 rounded-md bg-gradient-to-br from-emerald-600 to-teal-900 flex items-center justify-center text-white flex-shrink-0">
                            <HeartIcon size=18 filled=true />
                        </div>
                        <div class="min-w-0">
                            <div class="text-sm font-semibold text-white truncate">"Liked Songs"</div>
                            <div class="text-xs text-neutral-400">"Favorites Playlist"</div>
                        </div>
                    </button>

                    <button
                        on:click=move |_| state.navigate("/history")
                        class="w-full flex items-center gap-3 p-2 rounded-lg hover:bg-surface-hover text-left transition-colors"
                    >
                        <div class="w-10 h-10 rounded-md bg-surface flex items-center justify-center text-neutral-400 flex-shrink-0">
                            <HistoryIcon size=18 />
                        </div>
                        <div class="min-w-0">
                            <div class="text-sm font-semibold text-white truncate">"Listening History"</div>
                            <div class="text-xs text-neutral-400">"Recently Played"</div>
                        </div>
                    </button>

                    <button
                        on:click=move |_| state.navigate("/admin")
                        class="w-full flex items-center gap-3 p-2 rounded-lg hover:bg-surface-hover text-left transition-colors"
                    >
                        <div class="w-10 h-10 rounded-md bg-surface flex items-center justify-center text-neutral-400 flex-shrink-0">
                            <ShieldIcon size=18 />
                        </div>
                        <div class="min-w-0">
                            <div class="text-sm font-semibold text-white truncate">"System & Moderation"</div>
                            <div class="text-xs text-neutral-400">"Admin Console"</div>
                        </div>
                    </button>

                    // Dynamic playlists
                    <Show when=move || { let f = filter_type.get(); f == "all" || f == "playlists" }>
                        {move || playlists.get().into_iter().map(|pl| {
                            let pid = pl.id;
                            view! {
                                <button
                                    on:click=move |_| state.navigate(&format!("/playlists/{}", pid))
                                    class="w-full flex items-center gap-3 p-2 rounded-lg hover:bg-surface-hover text-left transition-colors"
                                >
                                    <div class="w-10 h-10 rounded-md bg-surface flex items-center justify-center text-neutral-400 flex-shrink-0">
                                        <ListMusicIcon size=18 />
                                    </div>
                                    <div class="min-w-0">
                                        <div class="text-sm font-medium text-neutral-200 truncate">{pl.name}</div>
                                        <div class="text-xs text-neutral-500">{format!("Playlist • {} songs", pl.track_count)}</div>
                                    </div>
                                </button>
                            }
                        }).collect_view()}
                    </Show>

                    // Dynamic albums
                    <Show when=move || { let f = filter_type.get(); f == "all" || f == "albums" }>
                        {move || albums.get().into_iter().map(|al| {
                            let aid = al.id;
                            let cov = resolve_asset_url(al.cover_url.as_deref());
                            view! {
                                <button
                                    on:click=move |_| state.navigate(&format!("/albums/{}", aid))
                                    class="w-full flex items-center gap-3 p-2 rounded-lg hover:bg-surface-hover text-left transition-colors"
                                >
                                    <img src=cov alt="" class="w-10 h-10 rounded-md object-cover bg-surface flex-shrink-0" />
                                    <div class="min-w-0">
                                        <div class="text-sm font-medium text-neutral-200 truncate">{al.title}</div>
                                        <div class="text-xs text-neutral-500 truncate">{al.artist_name.unwrap_or_default()}</div>
                                    </div>
                                </button>
                            }
                        }).collect_view()}
                    </Show>

                    // Dynamic artists
                    <Show when=move || { let f = filter_type.get(); f == "all" || f == "artists" }>
                        {move || artists.get().into_iter().map(|ar| {
                            let arid = ar.id;
                            let img = resolve_asset_url(ar.image_url.as_deref());
                            view! {
                                <button
                                    on:click=move |_| state.navigate(&format!("/artists/{}", arid))
                                    class="w-full flex items-center gap-3 p-2 rounded-lg hover:bg-surface-hover text-left transition-colors"
                                >
                                    <img src=img alt="" class="w-10 h-10 rounded-full object-cover bg-surface flex-shrink-0" />
                                    <div class="min-w-0">
                                        <div class="text-sm font-medium text-neutral-200 truncate">{ar.name}</div>
                                        <div class="text-xs text-neutral-500">"Artist"</div>
                                    </div>
                                </button>
                            }
                        }).collect_view()}
                    </Show>
                </div>
            </div>
        </aside>
    }
}

#[component]
pub fn Topbar() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let peer_info = RwSignal::new(Option::<PeerNodeInfo>::None);
    let is_online = RwSignal::new(false);
    let top_search = RwSignal::new(String::new());

    let show_server_modal = RwSignal::new(false);
    let server_input = RwSignal::new(get_server_url());
    let save_status = RwSignal::new("idle");

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match api_get::<PeerNodeInfo>("/p2p/peer").await {
                Ok(info) => {
                    peer_info.set(Some(info));
                    is_online.set(true);
                }
                Err(_) => is_online.set(false),
            }
        });
    });

    let on_search = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let q = top_search.get_untracked().trim().to_string();
        if !q.is_empty() {
            state.navigate(&format!("/search?q={}", url_encode(&q)));
        }
    };

    let on_save_server = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        save_status.set("testing");
        set_server_url(&server_input.get_untracked());
        wasm_bindgen_futures::spawn_local(async move {
            match api_get::<PeerNodeInfo>("/p2p/peer").await {
                Ok(info) => {
                    peer_info.set(Some(info));
                    is_online.set(true);
                    save_status.set("saved");
                    if let Some(win) = web_sys::window() {
                        let _ = win.location().reload();
                    }
                }
                Err(_) => save_status.set("error"),
            }
        });
    };

    view! {
        <header class="h-16 px-3 sm:px-4 md:px-6 bg-[#121212]/80 backdrop-blur-md border-b border-border-subtle/50 flex items-center justify-between sticky top-0 z-30 select-none">
            <div class="flex items-center gap-1.5 sm:gap-2">
                <button
                    on:click=move |_| state.go_back()
                    class="w-8 h-8 rounded-full bg-black/60 hover:bg-black/90 flex items-center justify-center text-neutral-300 hover:text-white"
                    title="Back"
                >
                    <ChevronLeftIcon size=18 />
                </button>
                <button
                    on:click=move |_| state.go_forward()
                    class="w-8 h-8 rounded-full bg-black/60 hover:bg-black/90 flex items-center justify-center text-neutral-300 hover:text-white"
                    title="Forward"
                >
                    <ChevronRightIcon size=18 />
                </button>
            </div>

            <div class="flex items-center gap-2 max-w-md w-full mx-2 sm:mx-4">
                <button
                    on:click=move |_| state.navigate("/")
                    class=move || format!(
                        "w-10 h-10 rounded-full flex items-center justify-center flex-shrink-0 transition-all {}",
                        if state.route.get() == "/" { "bg-neutral-800 text-white" } else { "bg-neutral-900/80 hover:bg-neutral-800 text-neutral-400 hover:text-white" }
                    )
                    title="Home"
                >
                    <HomeIcon size=19 />
                </button>

                <form on:submit=on_search class="flex-1 relative">
                    <div class="relative flex items-center">
                        <SearchIcon size=17 class="absolute left-3.5 text-neutral-400 pointer-events-none" />
                        <input
                            type="text"
                            placeholder="What do you want to play?"
                            prop:value=move || top_search.get()
                            on:input=move |ev| {
                                if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                    top_search.set(el.value());
                                }
                            }
                            class="w-full h-10 pl-10 pr-4 bg-neutral-900/90 hover:bg-neutral-800/90 focus:bg-neutral-800 text-xs sm:text-sm text-white placeholder-neutral-400 rounded-full border border-transparent focus:border-white/20 outline-none"
                        />
                    </div>
                </form>
            </div>

            <div class="flex items-center gap-2">
                <button
                    on:click=move |_| show_server_modal.set(true)
                    class="p-2 rounded-full hover:bg-neutral-800 text-neutral-400 hover:text-white transition-colors"
                    title="Server Connection Settings"
                >
                    <SettingsIcon size=18 />
                </button>

                <button
                    on:click=move |_| state.navigate("/peers")
                    class=move || format!(
                        "flex items-center gap-1.5 px-2.5 sm:px-3 py-1.5 rounded-full border transition-all {}",
                        if is_online.get() { "bg-neutral-900/80 hover:bg-neutral-800 border-border-subtle" } else { "bg-red-950/40 border-red-500/30" }
                    )
                >
                    <span class=move || format!("w-2 h-2 rounded-full {}", if is_online.get() { "bg-primary" } else { "bg-red-500" }) />
                    <span class="text-xs font-semibold text-neutral-200 hidden sm:inline">
                        {move || peer_info.get().map(|p| format!("Node: {}", p.peer_id)).unwrap_or_else(|| "Standalone".to_string())}
                    </span>
                </button>
            </div>
        </header>

        <Show when=move || show_server_modal.get()>
            <div
                class="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4"
                on:click=move |_| show_server_modal.set(false)
            >
                <div
                    class="bg-surface border border-border-subtle rounded-2xl max-w-md w-full p-6 shadow-2xl relative"
                    on:click=move |e| e.stop_propagation()
                >
                    <button
                        on:click=move |_| show_server_modal.set(false)
                        class="absolute top-4 right-4 text-neutral-400 hover:text-white"
                    >
                        <XIcon size=20 />
                    </button>

                    <h3 class="text-lg font-bold text-white mb-1">"Settings & Device Library"</h3>
                    <p class="text-xs text-neutral-400 mb-4">"Rescan local device music or configure your Rust peer host URL"</p>

                    // Local Android / Device Library Scan Section
                    <div class="mb-5 p-3.5 rounded-xl bg-neutral-900/90 border border-border-subtle space-y-3">
                        <div class="flex items-center justify-between gap-2">
                            <div>
                                <div class="text-xs font-bold text-white flex items-center gap-1.5">
                                    <ZapIcon size=14 class="text-primary" />
                                    <span>"Local Music Scanner"</span>
                                </div>
                                <div class="text-[11px] text-neutral-400 mt-0.5">
                                    {move || format!("{} indexed track(s) on device", state.offline_tracks.get().len())}
                                </div>
                            </div>
                            <button
                                type="button"
                                disabled=move || state.is_scanning_library.get()
                                on:click=move |_| state.trigger_android_scan(true)
                                class="px-3.5 py-2 rounded-lg text-xs font-bold bg-primary text-black hover:bg-primary-hover disabled:opacity-60 transition-colors"
                            >
                                {move || if state.is_scanning_library.get() { "Scanning..." } else { "Rescan Library" }}
                            </button>
                        </div>

                        <Show when=move || {
                            let s = state.audio_permission_state.get();
                            s == "denied" || s == "prompt" || s == "prompt-with-rationale"
                        }>
                            <div class="p-2.5 rounded-lg bg-amber-500/10 border border-amber-500/30 text-[11px] text-amber-200 space-y-2">
                                <p>"Audio storage permission is needed to auto-detect songs stored on this Android device."</p>
                                <div class="flex flex-wrap gap-2">
                                    <button
                                        type="button"
                                        on:click=move |_| state.request_android_permission_and_scan()
                                        class="px-3 py-1 rounded-md bg-amber-400 text-black font-bold text-[11px]"
                                    >
                                        "Grant Permission"
                                    </button>
                                    <button
                                        type="button"
                                        on:click=move |_| state.open_android_settings()
                                        class="px-3 py-1 rounded-md bg-neutral-800 hover:bg-neutral-700 text-neutral-200 font-semibold text-[11px]"
                                    >
                                        "App Settings"
                                    </button>
                                </div>
                            </div>
                        </Show>
                    </div>

                    <form on:submit=on_save_server.clone() class="space-y-4">
                        <div>
                            <label class="block text-xs font-semibold text-neutral-300 uppercase mb-1.5">"Backend Host URL"</label>
                            <input
                                type="text"
                                placeholder="http://192.168.1.15:8000"
                                prop:value=move || server_input.get()
                                on:input=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                        server_input.set(el.value());
                                    }
                                }
                                class="w-full px-3.5 py-2.5 bg-neutral-900 border border-neutral-700 focus:border-primary rounded-lg text-sm text-white font-mono outline-none"
                            />
                        </div>

                        {move || match save_status.get() {
                            "error" => view! {
                                <div class="p-3 bg-red-950/40 border border-red-500/30 rounded-lg text-xs text-red-300">
                                    "Could not reach server at this address. Check IP, port 8000, and WiFi."
                                </div>
                            }.into_any(),
                            "saved" => view! {
                                <div class="p-3 bg-green-950/40 border border-green-500/30 rounded-lg text-xs text-green-300 flex items-center gap-2">
                                    <CheckIcon size=16 />
                                    <span>"Connected!"</span>
                                </div>
                            }.into_any(),
                            _ => view! { <span></span> }.into_any(),
                        }}

                        <div class="flex items-center justify-between pt-2">
                            <button
                                type="button"
                                on:click=move |_| {
                                    set_server_url("");
                                    server_input.set(String::new());
                                    if let Some(win) = web_sys::window() {
                                        let _ = win.location().reload();
                                    }
                                }
                                class="text-xs text-neutral-400 hover:text-neutral-200 underline"
                            >
                                "Reset to Default"
                            </button>
                            <button
                                type="submit"
                                class="px-5 py-2 rounded-lg text-xs font-semibold bg-primary text-black hover:bg-primary-hover"
                            >
                                {move || if save_status.get() == "testing" { "Testing..." } else { "Save & Connect" }}
                            </button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>
    }
}

#[component]
pub fn BottomNav() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    let tab = move |path: &'static str, label: &'static str, icon_view: AnyView| {
        view! {
            <button
                on:click=move |_| state.navigate(path)
                class=move || {
                    let active = state.route.get() == path;
                    format!(
                        "flex flex-col items-center justify-center flex-1 py-1.5 text-[10px] font-medium transition-colors {}",
                        if active { "text-primary" } else { "text-neutral-400 hover:text-neutral-200" }
                    )
                }
            >
                {icon_view}
                <span>{label}</span>
            </button>
        }
    };

    view! {
        <nav class="md:hidden fixed bottom-0 left-0 right-0 h-14 bg-surface border-t border-border-subtle z-40 flex items-center justify-around select-none">
            {tab("/", "Home", view! { <HomeIcon size=19 /> }.into_any())}
            {tab("/search", "Search", view! { <SearchIcon size=19 /> }.into_any())}
            {tab("/favorites", "Favorites", view! { <HeartIcon size=19 /> }.into_any())}
            {tab("/playlists", "Playlists", view! { <LibraryIcon size=19 /> }.into_any())}
            {tab("/offline", "Offline", view! { <WifiOffIcon size=19 /> }.into_any())}
        </nav>
    }
}

#[component]
pub fn AppLayout(children: Children) -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    view! {
        <div class="flex h-screen bg-[#121212] text-neutral-200 overflow-hidden font-sans">
            <Sidebar />

            <div class="flex-1 flex flex-col min-w-0 overflow-hidden relative">
                <Topbar />

                <Show when=move || state.is_scanning_library.get()>
                    <div class="px-4 py-1.5 bg-primary/15 border-b border-primary/30 text-xs text-primary font-semibold flex items-center justify-center gap-2 z-20">
                        <span class="w-2 h-2 rounded-full bg-primary animate-pulse" />
                        <span>"Scanning library..."</span>
                    </div>
                </Show>

                <Show when=move || {
                    let s = state.audio_permission_state.get();
                    s == "denied" || s == "prompt-with-rationale"
                }>
                    <div class="px-4 py-2 bg-amber-950/70 border-b border-amber-500/30 text-xs text-amber-100 flex flex-wrap items-center justify-between gap-2 z-20">
                        <span>"Allow audio storage access to automatically scan and play music saved on your phone."</span>
                        <div class="flex items-center gap-2">
                            <button
                                on:click=move |_| state.request_android_permission_and_scan()
                                class="px-3 py-1 rounded-full bg-amber-400 text-black font-bold text-[11px]"
                            >
                                "Allow Access"
                            </button>
                            <button
                                on:click=move |_| state.open_android_settings()
                                class="px-3 py-1 rounded-full bg-black/40 border border-amber-400/40 text-amber-200 font-semibold text-[11px]"
                            >
                                "Settings"
                            </button>
                        </div>
                    </div>
                </Show>

                <div class="flex-1 flex min-h-0 overflow-hidden relative">
                    <main
                        class="flex-1 overflow-y-auto px-4 md:px-8 py-6 pb-28 md:pb-32 relative transition-all duration-700"
                        style=move || format!(
                            "background-image: radial-gradient(circle at 45% -15%, {}50 0%, rgba(18, 18, 18, 0.96) 50%, #121212 100%);",
                            state.dominant_color.get()
                        )
                    >
                        {children()}
                    </main>

                    <SpicyLyricsPanel />
                </div>

                <GlobalAudioPlayer />
                <QueueDrawer />
                <BottomNav />
            </div>

            <SpicyLyricsFullscreen />
            <AddToPlaylistModal />
            <ReportModal />
            <P2PUserManualModal
                is_open=state.manual_modal_open.into()
                on_close=move |_| state.manual_modal_open.set(false)
            />
        </div>
    }
}
