use leptos::prelude::*;
use mymusic_core::SearchResult;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

use crate::api::{api_get, url_encode};
use crate::components::common::{AlbumCard, ArtistCard, PlaylistCard, SongRow};
use crate::components::icons::{SearchIcon, XIcon};
use crate::state::AppStateContext;

#[component]
pub fn SearchPage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    // Read initial ?q= from hash route if present
    let initial_q = {
        let r = state.route.get_untracked();
        if let Some((_, qs)) = r.split_once("?q=") {
            js_sys::decode_uri_component(qs)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_default()
        } else {
            String::new()
        }
    };

    let query = RwSignal::new(initial_q);
    let active_filter = RwSignal::new("all");
    let results = RwSignal::new(Option::<SearchResult>::None);
    let loading = RwSignal::new(false);

    Effect::new(move |_| {
        let q = query.get().trim().to_string();
        if q.is_empty() {
            results.set(None);
            loading.set(false);
            return;
        }

        loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(220).await;
            if query.get_untracked().trim() != q {
                return;
            }
            match api_get::<SearchResult>(&format!("/search?q={}&limit=20", url_encode(&q))).await {
                Ok(res) => results.set(Some(res)),
                Err(_) => results.set(None),
            }
            loading.set(false);
        });
    });

    view! {
        <div class="space-y-6 max-w-7xl mx-auto">
            <div class="relative max-w-xl">
                <div class="absolute inset-y-0 left-0 pl-3.5 flex items-center pointer-events-none text-neutral-400">
                    <SearchIcon size=19 />
                </div>
                <input
                    type="text"
                    placeholder="Search songs, artists, albums, or playlists..."
                    prop:value=move || query.get()
                    on:input=move |ev| {
                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                            query.set(el.value());
                        }
                    }
                    class="w-full pl-11 pr-10 py-3 bg-surface-card border border-border-subtle rounded-xl text-white placeholder-neutral-500 focus:outline-none focus:border-primary text-sm"
                />
                <Show when=move || !query.get().is_empty()>
                    <button
                        on:click=move |_| query.set(String::new())
                        class="absolute inset-y-0 right-0 pr-3 flex items-center text-neutral-400 hover:text-white"
                    >
                        <XIcon size=18 />
                    </button>
                </Show>
            </div>

            <Show when=move || results.get().is_some()>
                <div class="flex gap-2 pb-2 overflow-x-auto select-none">
                    {[("all", "All"), ("songs", "Songs"), ("albums", "Albums"), ("artists", "Artists"), ("playlists", "Playlists")]
                        .into_iter()
                        .map(|(id, label)| {
                            view! {
                                <button
                                    on:click=move |_| active_filter.set(id)
                                    class=move || format!(
                                        "px-3.5 py-1.5 rounded-full text-xs font-semibold transition-colors {}",
                                        if active_filter.get() == id { "bg-white text-black" } else { "bg-surface-card hover:bg-surface-hover text-neutral-300 border border-border-subtle" }
                                    )
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </Show>

            <Show when=move || loading.get()>
                <div class="py-12 text-center text-neutral-500 text-sm">"Searching catalog..."</div>
            </Show>

            {move || {
                if loading.get() {
                    return view! { <div></div> }.into_any();
                }
                let q = query.get();
                if q.trim().is_empty() {
                    return view! {
                        <div class="py-20 text-center text-neutral-500 text-sm">
                            "Type an artist, song title, or genre to explore the catalog."
                        </div>
                    }.into_any();
                }
                let Some(res) = results.get() else {
                    return view! {
                        <div class="py-16 text-center text-neutral-500 text-sm">
                            {format!("No matches found for \"{}\".", q)}
                        </div>
                    }.into_any();
                };
                if res.songs.is_empty() && res.albums.is_empty() && res.artists.is_empty() && res.playlists.is_empty() {
                    return view! {
                        <div class="py-16 text-center text-neutral-500 text-sm">
                            {format!("No matches found for \"{}\".", q)}
                        </div>
                    }.into_any();
                }
                let filter = active_filter.get();
                view! {
                    <div class="space-y-8">
                        {((filter == "all" || filter == "songs") && !res.songs.is_empty()).then(|| view! {
                            <section>
                                <h2 class="text-lg font-bold text-white mb-3">"Songs"</h2>
                                <div class="bg-surface-card/60 border border-border-subtle rounded-xl p-2 divide-y divide-border-subtle/50">
                                    {res.songs.clone().into_iter().enumerate().map(|(i, s)| {
                                        view! { <SongRow song=s index=i playlist_context=res.songs.clone() /> }
                                    }).collect_view()}
                                </div>
                            </section>
                        })}

                        {((filter == "all" || filter == "albums") && !res.albums.is_empty()).then(|| view! {
                            <section>
                                <h2 class="text-lg font-bold text-white mb-3">"Albums"</h2>
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                    {res.albums.clone().into_iter().map(|a| view! { <AlbumCard album=a /> }).collect_view()}
                                </div>
                            </section>
                        })}

                        {((filter == "all" || filter == "artists") && !res.artists.is_empty()).then(|| view! {
                            <section>
                                <h2 class="text-lg font-bold text-white mb-3">"Artists"</h2>
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
                                    {res.artists.clone().into_iter().map(|a| view! { <ArtistCard artist=a /> }).collect_view()}
                                </div>
                            </section>
                        })}

                        {((filter == "all" || filter == "playlists") && !res.playlists.is_empty()).then(|| view! {
                            <section>
                                <h2 class="text-lg font-bold text-white mb-3">"Playlists"</h2>
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                    {res.playlists.clone().into_iter().map(|p| view! { <PlaylistCard playlist=p /> }).collect_view()}
                                </div>
                            </section>
                        })}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
