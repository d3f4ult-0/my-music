use leptos::prelude::*;
use mymusic_core::Song;

use crate::api::api_get;
use crate::components::common::SongRow;
use crate::components::icons::{HeartIcon, PlayIcon, ShuffleIcon};
use crate::state::AppStateContext;

#[component]
pub fn FavoritesPage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let favorites = RwSignal::new(Vec::<Song>::new());
    let loading = RwSignal::new(true);

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(list) = api_get::<Vec<Song>>("/favorites").await {
                favorites.set(list);
            }
            loading.set(false);
        });
    });

    view! {
        <div class="space-y-8 max-w-7xl mx-auto">
            <div class="flex flex-col sm:flex-row gap-6 items-start sm:items-end pb-6 border-b border-border-subtle">
                <div class="w-40 h-40 sm:w-48 sm:h-48 rounded-xl bg-gradient-to-br from-emerald-600 to-teal-900 flex items-center justify-center text-white shadow-2xl flex-shrink-0">
                    <HeartIcon size=64 filled=true />
                </div>
                <div class="space-y-2">
                    <div class="text-xs uppercase font-bold tracking-wider text-neutral-400">"Playlist"</div>
                    <h1 class="text-3xl sm:text-5xl font-extrabold text-white tracking-tight">"Liked Songs"</h1>
                    <div class="text-sm text-neutral-300">
                        {move || format!("Local Library • {} songs", favorites.get().len())}
                    </div>
                </div>
            </div>

            {move || {
                if loading.get() {
                    view! { <div class="py-20 text-center text-neutral-500 text-sm">"Loading favorites..."</div> }.into_any()
                } else {
                    let list = favorites.get();
                    if list.is_empty() {
                        view! { <div class="py-16 text-center text-neutral-500 text-sm">"You haven't liked any songs yet. Tap the heart icon on any track to save it here."</div> }.into_any()
                    } else {
                        let l1 = list.clone();
                        let l2 = list.clone();
                        view! {
                            <div class="space-y-6">
                                <div class="flex items-center gap-4">
                                    <button
                                        on:click=move |_| state.play_track(l1[0].clone(), Some(l1.clone()), Some(0))
                                        class="px-6 py-3 rounded-full bg-primary text-black font-bold text-sm flex items-center gap-2 hover:scale-105 transition-all shadow-lg"
                                    >
                                        <PlayIcon size=18 />
                                        <span>"Play"</span>
                                    </button>
                                    <button
                                        on:click=move |_| {
                                            state.play_track(l2[0].clone(), Some(l2.clone()), Some(0));
                                            state.toggle_shuffle();
                                        }
                                        class="p-3 rounded-full bg-surface-card hover:bg-surface-hover text-neutral-300 hover:text-white border border-border-subtle"
                                    >
                                        <ShuffleIcon size=18 />
                                    </button>
                                </div>
                                <div class="divide-y divide-border-subtle/30">
                                    {list.clone().into_iter().enumerate().map(|(i, s)| {
                                        view! { <SongRow song=s index=i playlist_context=list.clone() /> }
                                    }).collect_view()}
                                </div>
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}
