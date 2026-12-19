use leptos::prelude::*;
use mymusic_core::ArtistDetail;

use crate::api::{api_delete, api_get, api_post_empty, resolve_asset_url};
use crate::components::common::{AlbumCard, SongRow};
use crate::components::icons::{PlayIcon, ShuffleIcon};
use crate::state::{default_cover_fallback, AppStateContext};

#[component]
pub fn ArtistPage(id: i64) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let artist = RwSignal::new(Option::<ArtistDetail>::None);
    let loading = RwSignal::new(true);

    Effect::new(move |_| {
        loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(a) = api_get::<ArtistDetail>(&format!("/artists/{}", id)).await {
                artist.set(Some(a));
            }
            loading.set(false);
        });
    });

    let toggle_follow = move |_| {
        let Some(cur) = artist.get_untracked() else {
            return;
        };
        let next = !cur.is_following;
        artist.update(|a| {
            if let Some(ref mut x) = a {
                x.is_following = next;
                x.follower_count = (x.follower_count + if next { 1 } else { -1 }).max(0);
            }
        });
        wasm_bindgen_futures::spawn_local(async move {
            let res = if next {
                api_post_empty(&format!("/artists/{}/follow", id))
                    .await
                    .map(|_| ())
            } else {
                api_delete(&format!("/artists/{}/follow", id)).await
            };
            if res.is_err() {
                artist.update(|a| {
                    if let Some(ref mut x) = a {
                        x.is_following = !next;
                        x.follower_count = (x.follower_count + if next { -1 } else { 1 }).max(0);
                    }
                });
            }
        });
    };

    view! {
        <div class="space-y-8 max-w-7xl mx-auto">
            {move || {
                if loading.get() {
                    return view! { <div class="py-20 text-center text-neutral-500 text-sm">"Loading artist..."</div> }.into_any();
                }
                let Some(art) = artist.get() else {
                    return view! { <div class="py-20 text-center text-neutral-500 text-sm">"Artist not found."</div> }.into_any();
                };
                let cov = {
                    let r = resolve_asset_url(art.image_url.as_deref());
                    if r.is_empty() { default_cover_fallback(&art.name, &art.name, "Artist") } else { r }
                };
                let pop_play = art.popular_songs.clone();
                let pop_shuf = art.popular_songs.clone();
                let pop_list = art.popular_songs;
                let albums_list = art.albums;
                let has_pop = !pop_play.is_empty();
                let has_albums = !albums_list.is_empty();

                view! {
                    <div class="space-y-8">
                        <div class="flex flex-col sm:flex-row gap-6 items-start sm:items-end pb-6 border-b border-border-subtle">
                            <img src=cov alt=art.name.clone() class="w-40 h-40 sm:w-48 sm:h-48 rounded-full object-cover shadow-2xl bg-neutral-900 border-2 border-border-subtle flex-shrink-0" />
                            <div class="space-y-2 flex-1 min-w-0">
                                <div class="text-xs uppercase font-bold tracking-wider text-neutral-400">"Verified Artist"</div>
                                <h1 class="text-3xl sm:text-5xl font-extrabold text-white tracking-tight">{art.name}</h1>
                                <div class="text-xs sm:text-sm text-neutral-300">
                                    {format!("{} follower{}", art.follower_count, if art.follower_count == 1 { "" } else { "s" })}
                                </div>
                                {art.bio.map(|b| view! { <p class="text-xs sm:text-sm text-neutral-400 max-w-2xl pt-1 leading-relaxed">{b}</p> })}
                            </div>
                        </div>

                        <div class="flex items-center gap-4">
                            {has_pop.then(|| view! {
                                <button
                                    on:click=move |_| state.play_track(pop_play[0].clone(), Some(pop_play.clone()), Some(0))
                                    class="px-6 py-3 rounded-full bg-primary text-black font-bold text-sm flex items-center gap-2 hover:scale-105 transition-all shadow-lg"
                                >
                                    <PlayIcon size=18 />
                                    <span>"Play"</span>
                                </button>
                                <button
                                    on:click=move |_| {
                                        state.play_track(pop_shuf[0].clone(), Some(pop_shuf.clone()), Some(0));
                                        state.toggle_shuffle();
                                    }
                                    class="p-3 rounded-full bg-surface-card hover:bg-surface-hover text-neutral-300 hover:text-white border border-border-subtle"
                                >
                                    <ShuffleIcon size=18 />
                                </button>
                            })}

                            <button
                                on:click=toggle_follow
                                class=format!(
                                    "px-5 py-2.5 rounded-full text-xs font-semibold border transition-all {}",
                                    if art.is_following { "border-primary text-primary bg-primary/10" } else { "border-border-muted text-white bg-surface-card hover:bg-surface-hover" }
                                )
                            >
                                {if art.is_following { "Following" } else { "Follow" }}
                            </button>
                        </div>

                        {has_pop.then(|| {
                            let ctx = pop_list.clone();
                            view! {
                                <section>
                                    <h2 class="text-lg font-bold text-white mb-3">"Popular"</h2>
                                    <div class="bg-surface-card/60 border border-border-subtle rounded-xl p-2 divide-y divide-border-subtle/40">
                                        {pop_list.into_iter().enumerate().map(|(i, s)| {
                                            view! { <SongRow song=s index=i playlist_context=ctx.clone() /> }
                                        }).collect_view()}
                                    </div>
                                </section>
                            }
                        })}

                        {has_albums.then(|| view! {
                            <section>
                                <h2 class="text-lg font-bold text-white mb-3">"Albums & Releases"</h2>
                                <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                                    {albums_list.into_iter().map(|a| view! { <AlbumCard album=a /> }).collect_view()}
                                </div>
                            </section>
                        })}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
