use leptos::prelude::*;
use mymusic_core::AlbumDetail;

use crate::api::{api_get, resolve_asset_url};
use crate::components::common::SongRow;
use crate::components::icons::{PlayIcon, ShuffleIcon};
use crate::state::{default_cover_fallback, AppStateContext};

#[component]
pub fn AlbumPage(id: i64) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let album = RwSignal::new(Option::<AlbumDetail>::None);
    let loading = RwSignal::new(true);

    Effect::new(move |_| {
        loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(a) = api_get::<AlbumDetail>(&format!("/albums/{}", id)).await {
                album.set(Some(a));
            }
            loading.set(false);
        });
    });

    view! {
        <div class="space-y-8 max-w-7xl mx-auto">
            {move || {
                if loading.get() {
                    return view! { <div class="py-20 text-center text-neutral-500 text-sm">"Loading album..."</div> }.into_any();
                }
                let Some(al) = album.get() else {
                    return view! { <div class="py-20 text-center text-neutral-500 text-sm">"Album not found."</div> }.into_any();
                };
                let cov = {
                    let r = resolve_asset_url(al.cover_url.as_deref());
                    if r.is_empty() { default_cover_fallback(&al.title, &al.artist.name, &al.title) } else { r }
                };
                let total_secs: f64 = al.tracks.iter().map(|s| s.duration).sum();
                let mins = (total_secs / 60.0).floor() as u64;
                let tracks_play = al.tracks.clone();
                let tracks_shuf = al.tracks.clone();
                let artist_id = al.artist.id;

                view! {
                    <div class="space-y-8">
                        <div class="flex flex-col sm:flex-row gap-6 items-start sm:items-end pb-4 border-b border-border-subtle">
                            <img src=cov alt=al.title.clone() class="w-44 h-44 sm:w-52 sm:h-52 rounded-xl object-cover shadow-2xl bg-neutral-900 flex-shrink-0" />
                            <div class="space-y-2">
                                <div class="text-xs uppercase font-bold tracking-wider text-neutral-400">"Album"</div>
                                <h1 class="text-2xl sm:text-4xl lg:text-5xl font-extrabold text-white tracking-tight">{al.title}</h1>
                                <div class="flex flex-wrap items-center gap-2 text-sm text-neutral-300 pt-1">
                                    <button
                                        on:click=move |_| state.navigate(&format!("/artists/{}", artist_id))
                                        class="font-semibold text-white hover:underline hover:text-primary"
                                    >
                                        {al.artist.name}
                                    </button>
                                    {al.year.map(|y| view! { <span>{format!("• {}", y)}</span> })}
                                    <span>{format!("• {} songs, ~{} min", al.tracks.len(), mins)}</span>
                                </div>
                                {al.description.map(|d| view! { <p class="text-xs text-neutral-400 max-w-2xl pt-2">{d}</p> })}
                            </div>
                        </div>

                        <div class="flex items-center gap-4">
                            <button
                                on:click=move |_| {
                                    if let Some(first) = tracks_play.first().cloned() {
                                        state.play_track(first, Some(tracks_play.clone()), Some(0));
                                    }
                                }
                                class="px-6 py-3 rounded-full bg-primary text-black font-bold text-sm flex items-center gap-2 hover:scale-105 transition-all shadow-lg"
                            >
                                <PlayIcon size=18 />
                                <span>"Play Album"</span>
                            </button>
                            <button
                                on:click=move |_| {
                                    if !tracks_shuf.is_empty() {
                                        state.play_track(tracks_shuf[0].clone(), Some(tracks_shuf.clone()), Some(0));
                                        state.toggle_shuffle();
                                    }
                                }
                                class="p-3 rounded-full bg-surface-card hover:bg-surface-hover text-neutral-300 hover:text-white border border-border-subtle"
                            >
                                <ShuffleIcon size=18 />
                            </button>
                        </div>

                        <div class="divide-y divide-border-subtle/30">
                            {al.tracks.clone().into_iter().enumerate().map(|(idx, s)| {
                                view! { <SongRow song=s index=idx playlist_context=al.tracks.clone() /> }
                            }).collect_view()}
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
