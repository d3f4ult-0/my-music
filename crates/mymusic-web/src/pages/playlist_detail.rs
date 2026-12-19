use leptos::prelude::*;
use mymusic_core::{PlaylistDetail, PlaylistReorderRequest};

use crate::api::{api_delete, api_get, api_put_json, resolve_asset_url};
use crate::components::common::SongRow;
use crate::components::icons::{ListMusicIcon, PlayIcon, ShuffleIcon, TrashIcon, XIcon};
use crate::state::AppStateContext;

#[component]
pub fn PlaylistPage(id: i64) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let playlist = RwSignal::new(Option::<PlaylistDetail>::None);
    let loading = RwSignal::new(true);

    Effect::new(move |_| {
        loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(pl) = api_get::<PlaylistDetail>(&format!("/playlists/{}", id)).await {
                playlist.set(Some(pl));
            }
            loading.set(false);
        });
    });

    view! {
        <div class="space-y-8 max-w-7xl mx-auto">
            {move || {
                if loading.get() {
                    return view! { <div class="py-20 text-center text-neutral-500 text-sm">"Loading playlist..."</div> }.into_any();
                }
                let Some(pl) = playlist.get() else {
                    return view! { <div class="py-20 text-center text-neutral-500 text-sm">"Playlist not found or private."</div> }.into_any();
                };
                let cov = resolve_asset_url(pl.cover_url.as_deref());
                let songs_play = pl.songs.clone();
                let songs_shuf = pl.songs.clone();
                let pid = pl.id;
                let pl_songs = pl.songs.clone();

                view! {
                    <div class="space-y-8">
                        <div class="flex flex-col sm:flex-row gap-6 items-start sm:items-end pb-6 border-b border-border-subtle">
                            {if !cov.is_empty() {
                                view! { <img src=cov alt=pl.name.clone() class="w-44 h-44 sm:w-52 sm:h-52 rounded-xl object-cover shadow-2xl bg-neutral-900 flex-shrink-0" /> }.into_any()
                            } else {
                                view! {
                                    <div class="w-44 h-44 sm:w-52 sm:h-52 rounded-xl bg-surface-card border border-border-subtle flex items-center justify-center text-neutral-500 flex-shrink-0">
                                        <ListMusicIcon size=56 />
                                    </div>
                                }.into_any()
                            }}

                            <div class="space-y-2 flex-1">
                                <div class="text-xs uppercase font-bold tracking-wider text-neutral-400">
                                    {if pl.is_public { "Playlist • Public" } else { "Playlist • Private" }}
                                </div>
                                <h1 class="text-3xl sm:text-5xl font-extrabold text-white tracking-tight">{pl.name}</h1>
                                <div class="text-sm text-neutral-300">
                                    {format!("{} songs", pl.songs.len())}
                                </div>
                                {pl.description.map(|d| view! { <p class="text-xs text-neutral-400 max-w-2xl pt-1">{d}</p> })}
                            </div>
                        </div>

                        <div class="flex items-center justify-between">
                            <div class="flex items-center gap-4">
                                <button
                                    on:click=move |_| {
                                        if let Some(first) = songs_play.first().cloned() {
                                            state.play_track(first, Some(songs_play.clone()), Some(0));
                                        }
                                    }
                                    class="px-6 py-3 rounded-full bg-primary text-black font-bold text-sm flex items-center gap-2 hover:scale-105 transition-all shadow-lg"
                                >
                                    <PlayIcon size=18 />
                                    <span>"Play"</span>
                                </button>
                                <button
                                    on:click=move |_| {
                                        if !songs_shuf.is_empty() {
                                            state.play_track(songs_shuf[0].clone(), Some(songs_shuf.clone()), Some(0));
                                            state.toggle_shuffle();
                                        }
                                    }
                                    class="p-3 rounded-full bg-surface-card hover:bg-surface-hover text-neutral-300 hover:text-white border border-border-subtle"
                                >
                                    <ShuffleIcon size=18 />
                                </button>
                            </div>

                            <button
                                on:click=move |_| {
                                    wasm_bindgen_futures::spawn_local(async move {
                                        if api_delete(&format!("/playlists/{}", pid)).await.is_ok() {
                                            state.navigate("/playlists");
                                        }
                                    });
                                }
                                class="text-xs font-semibold text-neutral-400 hover:text-red-400 flex items-center gap-1.5 px-3 py-2 rounded-lg hover:bg-red-500/10"
                            >
                                <TrashIcon size=16 />
                                <span>"Delete Playlist"</span>
                            </button>
                        </div>

                        {if pl_songs.is_empty() {
                            view! { <div class="py-16 text-center text-neutral-500 text-sm">"This playlist is currently empty."</div> }.into_any()
                        } else {
                            view! {
                                <div class="divide-y divide-border-subtle/30">
                                    {pl_songs.clone().into_iter().enumerate().map(|(idx, s)| {
                                        let sid = s.id;
                                        let total = pl_songs.len();
                                        view! {
                                            <div class="flex items-center gap-2 group">
                                                <div class="flex-1 min-w-0">
                                                    <SongRow song=s index=idx playlist_context=pl_songs.clone() />
                                                </div>
                                                <div class="flex items-center gap-1 pr-2">
                                                    {(idx > 0).then(|| view! {
                                                        <button
                                                            on:click=move |_| {
                                                                playlist.update(|p| {
                                                                    if let Some(ref mut det) = p {
                                                                        det.songs.swap(idx, idx - 1);
                                                                        let ids: Vec<i64> = det.songs.iter().map(|x| x.id).collect();
                                                                        wasm_bindgen_futures::spawn_local(async move {
                                                                            let _ = api_put_json::<_, serde_json::Value>(
                                                                                &format!("/playlists/{}/reorder", pid),
                                                                                &PlaylistReorderRequest { song_ids: ids },
                                                                            ).await;
                                                                        });
                                                                    }
                                                                });
                                                            }
                                                            class="px-1.5 py-1 text-xs text-neutral-400 hover:text-white"
                                                            title="Move up"
                                                        >
                                                            "↑"
                                                        </button>
                                                    })}
                                                    {(idx + 1 < total).then(|| view! {
                                                        <button
                                                            on:click=move |_| {
                                                                playlist.update(|p| {
                                                                    if let Some(ref mut det) = p {
                                                                        det.songs.swap(idx, idx + 1);
                                                                        let ids: Vec<i64> = det.songs.iter().map(|x| x.id).collect();
                                                                        wasm_bindgen_futures::spawn_local(async move {
                                                                            let _ = api_put_json::<_, serde_json::Value>(
                                                                                &format!("/playlists/{}/reorder", pid),
                                                                                &PlaylistReorderRequest { song_ids: ids },
                                                                            ).await;
                                                                        });
                                                                    }
                                                                });
                                                            }
                                                            class="px-1.5 py-1 text-xs text-neutral-400 hover:text-white"
                                                            title="Move down"
                                                        >
                                                            "↓"
                                                        </button>
                                                    })}
                                                    <button
                                                        on:click=move |_| {
                                                            playlist.update(|p| {
                                                                if let Some(ref mut det) = p {
                                                                    det.songs.retain(|x| x.id != sid);
                                                                }
                                                            });
                                                            wasm_bindgen_futures::spawn_local(async move {
                                                                let _ = api_delete(&format!("/playlists/{}/songs/{}", pid, sid)).await;
                                                            });
                                                        }
                                                        class="p-1 text-neutral-500 hover:text-red-400"
                                                        title="Remove from playlist"
                                                    >
                                                        <XIcon size=14 />
                                                    </button>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
