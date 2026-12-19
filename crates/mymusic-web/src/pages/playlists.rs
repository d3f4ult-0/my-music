use leptos::prelude::*;
use mymusic_core::{PlaylistBasic, PlaylistCreateRequest};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlTextAreaElement};

use crate::api::{api_get, api_post_json};
use crate::components::common::PlaylistCard;
use crate::components::icons::{ListMusicIcon, PlusIcon};

#[component]
pub fn PlaylistsOverviewPage() -> impl IntoView {
    let playlists = RwSignal::new(Vec::<PlaylistBasic>::new());
    let loading = RwSignal::new(true);
    let is_creating = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let is_public = RwSignal::new(true);

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(list) = api_get::<Vec<PlaylistBasic>>("/playlists").await {
                playlists.set(list);
            }
            loading.set(false);
        });
    });

    let on_create = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let name = title.get_untracked().trim().to_string();
        if name.is_empty() {
            return;
        }
        let desc = description.get_untracked().trim().to_string();
        let pub_flag = is_public.get_untracked();
        wasm_bindgen_futures::spawn_local(async move {
            let req = PlaylistCreateRequest {
                name,
                description: if desc.is_empty() { None } else { Some(desc) },
                is_public: pub_flag,
            };
            if let Ok(pl) = api_post_json::<_, PlaylistBasic>("/playlists", &req).await {
                playlists.update(|l| l.insert(0, pl));
                title.set(String::new());
                description.set(String::new());
                is_creating.set(false);
            }
        });
    };

    view! {
        <div class="space-y-8 max-w-7xl mx-auto">
            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-4 border-b border-border-subtle">
                <div>
                    <h1 class="text-2xl sm:text-3xl font-extrabold text-white flex items-center gap-2.5">
                        <ListMusicIcon size=28 class="text-primary" />
                        <span>"Playlists"</span>
                    </h1>
                    <p class="text-xs sm:text-sm text-neutral-400 mt-1">
                        "Curated song collections created by listeners and artists."
                    </p>
                </div>

                <button
                    on:click=move |_| is_creating.set(true)
                    class="px-4 py-2 bg-primary text-black font-semibold text-xs rounded-full flex items-center gap-1.5 hover:bg-primary-hover shadow self-start"
                >
                    <PlusIcon size=16 />
                    <span>"Create Playlist"</span>
                </button>
            </div>

            <Show when=move || is_creating.get()>
                <div class="p-5 rounded-xl bg-surface-card border border-border-subtle max-w-md">
                    <h3 class="font-bold text-white text-sm mb-3">"Create New Playlist"</h3>
                    <form on:submit=on_create class="space-y-3 text-xs sm:text-sm">
                        <div>
                            <label class="block text-neutral-400 mb-1">"Playlist Name *"</label>
                            <input
                                type="text"
                                required=true
                                prop:value=move || title.get()
                                on:input=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                        title.set(el.value());
                                    }
                                }
                                placeholder="e.g. Ambient Rain Focus"
                                class="w-full px-3 py-2 bg-background border border-border-subtle rounded-lg text-white focus:outline-none focus:border-primary"
                            />
                        </div>
                        <div>
                            <label class="block text-neutral-400 mb-1">"Description"</label>
                            <textarea
                                rows="2"
                                prop:value=move || description.get()
                                on:input=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) {
                                        description.set(el.value());
                                    }
                                }
                                placeholder="What is this playlist about?"
                                class="w-full px-3 py-2 bg-background border border-border-subtle rounded-lg text-white focus:outline-none focus:border-primary resize-none"
                            />
                        </div>
                        <div class="flex items-center gap-2">
                            <input
                                type="checkbox"
                                prop:checked=move || is_public.get()
                                on:change=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                        is_public.set(el.checked());
                                    }
                                }
                                class="w-4 h-4 accent-primary"
                            />
                            <span class="text-xs text-neutral-300">"Make playlist public"</span>
                        </div>
                        <div class="flex gap-2 justify-end pt-2">
                            <button type="button" on:click=move |_| is_creating.set(false) class="px-3 py-1.5 text-xs text-neutral-400 hover:text-white">"Cancel"</button>
                            <button type="submit" class="px-4 py-1.5 bg-primary text-black font-bold text-xs rounded-lg">"Create"</button>
                        </div>
                    </form>
                </div>
            </Show>

            {move || {
                if loading.get() {
                    view! { <div class="py-20 text-center text-neutral-500 text-sm">"Loading playlists..."</div> }.into_any()
                } else {
                    let list = playlists.get();
                    if list.is_empty() {
                        view! { <div class="py-16 text-center text-neutral-500 text-sm">"No playlists available yet."</div> }.into_any()
                    } else {
                        view! {
                            <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                {list.into_iter().map(|pl| view! { <PlaylistCard playlist=pl /> }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}
