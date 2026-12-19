use leptos::prelude::*;
use mymusic_core::{ListeningHistoryItem, Song};

use crate::api::api_get;
use crate::components::common::SongRow;
use crate::components::icons::HistoryIcon;

#[component]
pub fn HistoryPage() -> impl IntoView {
    let history = RwSignal::new(Vec::<ListeningHistoryItem>::new());
    let loading = RwSignal::new(true);

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(list) = api_get::<Vec<ListeningHistoryItem>>("/history?limit=50").await {
                history.set(list);
            }
            loading.set(false);
        });
    });

    view! {
        <div class="space-y-6 max-w-7xl mx-auto">
            <div>
                <h1 class="text-2xl sm:text-3xl font-extrabold text-white flex items-center gap-2.5">
                    <HistoryIcon size=26 class="text-primary" />
                    <span>"Listening History"</span>
                </h1>
                <p class="text-xs text-neutral-400 mt-1">
                    "Songs you've played for at least 30 seconds or completed."
                </p>
            </div>

            {move || {
                if loading.get() {
                    view! { <div class="py-20 text-center text-neutral-500 text-sm">"Loading history..."</div> }.into_any()
                } else {
                    let list = history.get();
                    if list.is_empty() {
                        view! { <div class="py-16 text-center text-neutral-500 text-sm">"No listening activity recorded yet."</div> }.into_any()
                    } else {
                        let songs: Vec<Song> = list.iter().map(|h| h.song.clone()).collect();
                        view! {
                            <div class="divide-y divide-border-subtle/30">
                                {list.into_iter().enumerate().map(|(idx, item)| {
                                    view! {
                                        <div class="flex items-center justify-between">
                                            <div class="flex-1 min-w-0">
                                                <SongRow song=item.song index=idx playlist_context=songs.clone() />
                                            </div>
                                            <div class="text-[11px] text-neutral-500 pr-3 font-mono hidden sm:block">
                                                {item.played_at}
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}
