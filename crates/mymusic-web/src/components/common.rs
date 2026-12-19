use leptos::prelude::*;
use mymusic_core::{AlbumBasic, ArtistBasic, PlaylistAddSongRequest, PlaylistBasic, PlaylistCreateRequest, ReportCreateRequest, ReportReason, Song};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use crate::api::{api_get, api_post_json, resolve_asset_url};
use crate::components::icons::{
    CheckIcon, DownloadIcon, FlagIcon, HeartIcon, ListMusicIcon, PauseIcon, PlayIcon, PlusIcon,
    XIcon,
};
use crate::state::{default_cover_fallback, format_time, AppStateContext};
use crate::storage::offline_db::download_song_offline;

#[component]
pub fn SongRow(
    song: Song,
    index: usize,
    #[prop(optional)] playlist_context: Option<Vec<Song>>,
) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let song_id = song.id;
    let title = song.title.clone();
    let artist_name = song
        .artist
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album_title = song
        .album_title
        .clone()
        .unwrap_or_else(|| "Single".to_string());
    let cover = {
        let resolved = resolve_asset_url(song.cover_url.as_deref());
        if resolved.is_empty() {
            default_cover_fallback(&title, &artist_name, &album_title)
        } else {
            resolved
        }
    };
    let dur = song.duration;
    let dl_allowed = song.download_allowed;
    let is_fav = song.is_favorite;

    let song_for_play = song.clone();
    let song_for_dl = song.clone();
    let song_for_pl = song.clone();
    let song_for_rep = song.clone();
    let ctx_clone = playlist_context.unwrap_or_else(|| vec![song]);

    let on_play_click = move |_| {
        if state.current_track.get_untracked().map(|t| t.id) == Some(song_id) {
            state.toggle_play();
        } else {
            state.play_track(song_for_play.clone(), Some(ctx_clone.clone()), Some(index));
        }
    };

    view! {
        <div
            class=move || {
                let is_cur = state.current_track.get().map(|t| t.id) == Some(song_id);
                format!(
                    "group flex items-center justify-between px-3 py-2.5 rounded-lg transition-colors text-sm select-none {}",
                    if is_cur { "bg-surface-active text-primary" } else { "hover:bg-surface-hover text-neutral-300" }
                )
            }
        >
            <div class="flex items-center gap-3.5 flex-1 min-w-0 pr-4">
                <div class="w-6 flex items-center justify-center flex-shrink-0 text-xs font-mono text-neutral-500">
                    <button on:click=on_play_click.clone() class="hidden group-hover:flex items-center justify-center text-white">
                        {move || {
                            let is_row_playing = state.current_track.get().map(|t| t.id) == Some(song_id) && state.is_playing.get();
                            if is_row_playing { view! { <PauseIcon size=14 /> }.into_any() } else { view! { <PlayIcon size=14 /> }.into_any() }
                        }}
                    </button>
                    <span class="group-hover:hidden">
                        {move || {
                            let is_row_playing = state.current_track.get().map(|t| t.id) == Some(song_id) && state.is_playing.get();
                            if is_row_playing {
                                view! { <span class="text-primary font-bold">"▶"</span> }.into_any()
                            } else {
                                view! { <span>{index + 1}</span> }.into_any()
                            }
                        }}
                    </span>
                </div>

                <img src=cover alt="" class="w-10 h-10 rounded object-cover flex-shrink-0 bg-surface-card" />

                <div class="min-w-0 flex-1">
                    <div
                        on:click=on_play_click
                        class=move || {
                            let is_cur = state.current_track.get().map(|t| t.id) == Some(song_id);
                            format!(
                                "font-medium truncate cursor-pointer hover:underline {}",
                                if is_cur { "text-primary font-semibold" } else { "text-neutral-100" }
                            )
                        }
                    >
                        {title}
                    </div>
                    <div class="text-xs text-neutral-400 truncate">{artist_name}</div>
                </div>
            </div>

            <div class="hidden md:block w-1/4 text-xs text-neutral-400 truncate pr-4">{album_title}</div>

            <div class="flex items-center gap-2 sm:gap-3 flex-shrink-0">
                <button
                    on:click=move |_| state.toggle_favorite(song_id)
                    class=format!(
                        "p-1.5 transition-colors {}",
                        if is_fav { "text-primary" } else { "text-neutral-500 hover:text-white opacity-0 group-hover:opacity-100" }
                    )
                    title="Favorite"
                >
                    <HeartIcon size=16 filled=is_fav />
                </button>

                {dl_allowed.then(|| {
                    let s_dl = song_for_dl.clone();
                    view! {
                        <button
                            on:click=move |_| {
                                let sc = s_dl.clone();
                                wasm_bindgen_futures::spawn_local(async move {
                                    let _ = download_song_offline(sc).await;
                                    state.refresh_offline();
                                });
                            }
                            class=move || format!(
                                "p-1.5 transition-colors {}",
                                if state.is_downloaded(song_id) { "text-primary" } else { "text-neutral-500 hover:text-white opacity-0 group-hover:opacity-100" }
                            )
                            title="Download offline"
                        >
                            <DownloadIcon size=16 />
                        </button>
                    }
                })}

                <button
                    on:click=move |_| state.playlist_target_song.set(Some(song_for_pl.clone()))
                    class="p-1.5 text-neutral-500 hover:text-white opacity-0 group-hover:opacity-100 transition-opacity"
                    title="Add to playlist"
                >
                    <PlusIcon size=16 />
                </button>

                <button
                    on:click=move |_| state.report_target_song.set(Some(song_for_rep.clone()))
                    class="p-1.5 text-neutral-500 hover:text-red-400 opacity-0 group-hover:opacity-100 transition-opacity"
                    title="Report track"
                >
                    <FlagIcon size=14 />
                </button>

                <span class="text-xs font-mono text-neutral-500 w-10 text-right">{format_time(dur)}</span>
            </div>
        </div>
    }
}

#[component]
pub fn AlbumCard(album: AlbumBasic) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let id = album.id;
    let title = album.title.clone();
    let artist = album.artist_name.clone().unwrap_or_else(|| "Artist".to_string());
    let cover = {
        let resolved = resolve_asset_url(album.cover_url.as_deref());
        if resolved.is_empty() {
            default_cover_fallback(&title, &artist, &title)
        } else {
            resolved
        }
    };
    let subtitle = match album.year {
        Some(y) => format!("{} • {}", artist, y),
        None => artist,
    };

    view! {
        <div
            on:click=move |_| state.navigate(&format!("/albums/{}", id))
            class="group p-3 rounded-xl bg-surface-card hover:bg-surface-hover transition-all duration-200 cursor-pointer flex flex-col border border-border-subtle hover:border-border-muted"
        >
            <div class="relative aspect-square w-full rounded-lg overflow-hidden mb-3 bg-neutral-900">
                <img src=cover alt=title.clone() class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300" />
                <div class="absolute right-2.5 bottom-2.5 w-10 h-10 rounded-full bg-primary text-black flex items-center justify-center opacity-0 group-hover:opacity-100 group-hover:translate-y-0 translate-y-2 transition-all duration-200 shadow-xl">
                    <PlayIcon size=18 />
                </div>
            </div>
            <div class="min-w-0">
                <div class="font-semibold text-sm text-neutral-100 truncate group-hover:text-primary transition-colors">{title}</div>
                <div class="text-xs text-neutral-400 truncate mt-0.5">{subtitle}</div>
            </div>
        </div>
    }
}

#[component]
pub fn ArtistCard(artist: ArtistBasic) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let id = artist.id;
    let name = artist.name.clone();
    let img = {
        let resolved = resolve_asset_url(artist.image_url.as_deref());
        if resolved.is_empty() {
            default_cover_fallback(&name, &name, "Artist")
        } else {
            resolved
        }
    };

    view! {
        <div
            on:click=move |_| state.navigate(&format!("/artists/{}", id))
            class="group p-3 rounded-xl bg-surface-card hover:bg-surface-hover transition-all duration-200 cursor-pointer flex flex-col items-center text-center border border-border-subtle hover:border-border-muted"
        >
            <div class="aspect-square w-full max-w-[140px] rounded-full overflow-hidden mb-3 bg-neutral-800 shadow-md">
                <img src=img alt=name.clone() class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300" />
            </div>
            <div class="font-semibold text-sm text-neutral-100 truncate w-full group-hover:text-primary transition-colors">{name}</div>
            <div class="text-xs text-neutral-400 mt-0.5">"Artist"</div>
        </div>
    }
}

#[component]
pub fn PlaylistCard(playlist: PlaylistBasic) -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let id = playlist.id;
    let name = playlist.name.clone();
    let cover = resolve_asset_url(playlist.cover_url.as_deref());
    let sub = format!(
        "{}{} {}",
        playlist.owner_name.map(|o| format!("By {} • ", o)).unwrap_or_default(),
        playlist.track_count,
        if playlist.track_count == 1 { "song" } else { "songs" }
    );

    view! {
        <div
            on:click=move |_| state.navigate(&format!("/playlists/{}", id))
            class="group p-3 rounded-xl bg-surface-card hover:bg-surface-hover transition-all duration-200 cursor-pointer flex flex-col border border-border-subtle hover:border-border-muted"
        >
            <div class="relative aspect-square w-full rounded-lg overflow-hidden mb-3 bg-neutral-900 flex items-center justify-center">
                {if !cover.is_empty() {
                    view! { <img src=cover alt=name.clone() class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300" /> }.into_any()
                } else {
                    view! { <ListMusicIcon size=40 class="text-neutral-600" /> }.into_any()
                }}
                <div class="absolute right-2.5 bottom-2.5 w-10 h-10 rounded-full bg-primary text-black flex items-center justify-center opacity-0 group-hover:opacity-100 translate-y-2 group-hover:translate-y-0 transition-all duration-200 shadow-xl">
                    <PlayIcon size=18 />
                </div>
            </div>
            <div class="min-w-0">
                <div class="font-semibold text-sm text-neutral-100 truncate group-hover:text-primary transition-colors">{name}</div>
                <div class="text-xs text-neutral-400 truncate mt-0.5">{sub}</div>
            </div>
        </div>
    }
}

#[component]
pub fn AddToPlaylistModal() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let playlists = RwSignal::new(Vec::<PlaylistBasic>::new());
    let new_title = RwSignal::new(String::new());
    let is_creating = RwSignal::new(false);
    let added_ids = RwSignal::new(Vec::<i64>::new());

    Effect::new(move |_| {
        if state.playlist_target_song.get().is_some() {
            added_ids.set(Vec::new());
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(list) = api_get::<Vec<PlaylistBasic>>("/playlists?only_mine=true").await {
                    playlists.set(list);
                }
            });
        }
    });

    view! {
        <Show when=move || state.playlist_target_song.get().is_some()>
            {move || state.playlist_target_song.get().map(|song| {
                let song_title = song.title.clone();
                let song_id = song.id;

                let on_create = move |ev: web_sys::SubmitEvent| {
                    ev.prevent_default();
                    let name = new_title.get_untracked().trim().to_string();
                    if name.is_empty() {
                        return;
                    }
                    wasm_bindgen_futures::spawn_local(async move {
                        let req = PlaylistCreateRequest { name, description: None, is_public: true };
                        if let Ok(pl) = api_post_json::<_, PlaylistBasic>("/playlists", &req).await {
                            let pl_id = pl.id;
                            playlists.update(|l| l.insert(0, pl));
                            new_title.set(String::new());
                            is_creating.set(false);
                            let add_req = PlaylistAddSongRequest { song_id, position: None };
                            if api_post_json::<_, serde_json::Value>(&format!("/playlists/{}/songs", pl_id), &add_req).await.is_ok() {
                                added_ids.update(|v| v.push(pl_id));
                            }
                        }
                    });
                };

                view! {
                    <div
                        class="fixed inset-0 bg-black/70 backdrop-blur-sm z-50 flex items-center justify-center p-4"
                        on:click=move |_| state.playlist_target_song.set(None)
                    >
                        <div
                            class="bg-surface border border-border-subtle rounded-xl max-w-sm w-full p-5 shadow-2xl"
                            on:click=move |e| e.stop_propagation()
                        >
                            <div class="flex items-center justify-between pb-3 border-b border-border-subtle mb-4">
                                <div class="min-w-0">
                                    <h3 class="font-semibold text-neutral-100 text-base">"Add to Playlist"</h3>
                                    <p class="text-xs text-neutral-400 truncate max-w-[240px]">{song_title}</p>
                                </div>
                                <button on:click=move |_| state.playlist_target_song.set(None) class="p-1.5 text-neutral-400 hover:text-white rounded-lg hover:bg-surface-hover">
                                    <XIcon size=18 />
                                </button>
                            </div>

                            <div class="max-h-60 overflow-y-auto space-y-1.5 mb-4">
                                {move || {
                                    let list = playlists.get();
                                    if list.is_empty() {
                                        view! { <p class="text-xs text-neutral-400 text-center py-4">"No playlists found. Create one below!"</p> }.into_any()
                                    } else {
                                        list.into_iter().map(|pl| {
                                            let pid = pl.id;
                                            let pname = pl.name.clone();
                                            view! {
                                                <button
                                                    on:click=move |_| {
                                                        wasm_bindgen_futures::spawn_local(async move {
                                                            let req = PlaylistAddSongRequest { song_id, position: None };
                                                            if api_post_json::<_, serde_json::Value>(&format!("/playlists/{}/songs", pid), &req).await.is_ok() {
                                                                added_ids.update(|v| v.push(pid));
                                                            }
                                                        });
                                                    }
                                                    class="w-full flex items-center justify-between p-2.5 rounded-lg hover:bg-surface-hover text-left transition-colors text-sm text-neutral-200"
                                                >
                                                    <span class="truncate">{pname}</span>
                                                    {move || if added_ids.get().contains(&pid) {
                                                        view! { <CheckIcon size=16 class="text-primary" /> }.into_any()
                                                    } else {
                                                        view! { <PlusIcon size=16 class="text-neutral-500" /> }.into_any()
                                                    }}
                                                </button>
                                            }
                                        }).collect_view().into_any()
                                    }
                                }}
                            </div>

                            {move || if is_creating.get() {
                                view! {
                                    <form on:submit=on_create.clone() class="space-y-2">
                                        <input
                                            type="text"
                                            placeholder="Playlist name..."
                                            prop:value=move || new_title.get()
                                            on:input=move |ev| {
                                                if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                                    new_title.set(el.value());
                                                }
                                            }
                                            class="w-full px-3 py-2 text-sm bg-surface-card border border-border-subtle rounded-lg text-white focus:outline-none focus:border-primary"
                                        />
                                        <div class="flex gap-2">
                                            <button type="submit" class="flex-1 py-1.5 bg-primary text-black font-semibold text-xs rounded-lg">"Create & Add"</button>
                                            <button type="button" on:click=move |_| is_creating.set(false) class="px-3 py-1.5 text-xs text-neutral-400 hover:text-white">"Cancel"</button>
                                        </div>
                                    </form>
                                }.into_any()
                            } else {
                                view! {
                                    <button
                                        on:click=move |_| is_creating.set(true)
                                        class="w-full py-2 flex items-center justify-center gap-1.5 text-xs font-semibold text-neutral-300 hover:text-white bg-surface-card hover:bg-surface-hover rounded-lg border border-border-subtle"
                                    >
                                        <PlusIcon size=15 />
                                        <span>"New Playlist"</span>
                                    </button>
                                }.into_any()
                            }}
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}

#[component]
pub fn ReportModal() -> impl IntoView {
    let state = expect_context::<AppStateContext>();
    let reason = RwSignal::new("COPYRIGHT".to_string());
    let description = RwSignal::new(String::new());
    let is_submitting = RwSignal::new(false);
    let is_success = RwSignal::new(false);

    view! {
        <Show when=move || state.report_target_song.get().is_some()>
            {move || state.report_target_song.get().map(|song| {
                let song_id = song.id;
                let stitle = song.title.clone();
                let sartist = song.artist.as_ref().map(|a| a.name.clone()).unwrap_or_default();

                let on_submit = move |ev: web_sys::SubmitEvent| {
                    ev.prevent_default();
                    is_submitting.set(true);
                    let r_enum = match reason.get_untracked().as_str() {
                        "INAPPROPRIATE" => ReportReason::INAPPROPRIATE,
                        "SPAM" => ReportReason::SPAM,
                        "INCORRECT_METADATA" => ReportReason::IncorrectMetadata,
                        "OTHER" => ReportReason::OTHER,
                        _ => ReportReason::COPYRIGHT,
                    };
                    let desc = description.get_untracked().trim().to_string();
                    wasm_bindgen_futures::spawn_local(async move {
                        let req = ReportCreateRequest {
                            song_id,
                            reason: r_enum,
                            description: if desc.is_empty() { None } else { Some(desc) },
                        };
                        if api_post_json::<_, serde_json::Value>("/reports", &req).await.is_ok() {
                            is_success.set(true);
                        }
                        is_submitting.set(false);
                    });
                };

                view! {
                    <div
                        class="fixed inset-0 bg-black/70 backdrop-blur-sm z-50 flex items-center justify-center p-4"
                        on:click=move |_| {
                            is_success.set(false);
                            state.report_target_song.set(None);
                        }
                    >
                        <div
                            class="bg-surface border border-border-subtle rounded-xl max-w-md w-full p-5 shadow-2xl"
                            on:click=move |e| e.stop_propagation()
                        >
                            <div class="flex items-center justify-between pb-3 border-b border-border-subtle mb-4">
                                <div class="flex items-center gap-2">
                                    <FlagIcon size=18 class="text-amber-400" />
                                    <h3 class="font-semibold text-neutral-100 text-base">"Report Track"</h3>
                                </div>
                                <button
                                    on:click=move |_| {
                                        is_success.set(false);
                                        state.report_target_song.set(None);
                                    }
                                    class="p-1.5 text-neutral-400 hover:text-white rounded-lg hover:bg-surface-hover"
                                >
                                    <XIcon size=18 />
                                </button>
                            </div>

                            {move || if is_success.get() {
                                view! {
                                    <div class="py-8 text-center text-sm text-primary font-medium">
                                        "Thank you. Your report has been submitted for moderation review."
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <form on:submit=on_submit.clone() class="space-y-4">
                                        <div>
                                            <p class="text-xs text-neutral-400 mb-2">
                                                "Reporting: " <span class="text-white font-medium">{stitle.clone()}</span>
                                                {(!sartist.is_empty()).then(|| view! { <span>{format!(" by {}", sartist)}</span> })}
                                            </p>
                                            <label class="block text-xs uppercase font-medium text-neutral-400 mb-1.5">"Reason"</label>
                                            <select
                                                on:change=move |ev| {
                                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) {
                                                        reason.set(el.value());
                                                    }
                                                }
                                                class="w-full px-3 py-2 text-sm bg-surface-card border border-border-subtle rounded-lg text-white focus:outline-none focus:border-primary"
                                            >
                                                <option value="COPYRIGHT">"Copyright infringement"</option>
                                                <option value="INAPPROPRIATE">"Inappropriate content"</option>
                                                <option value="SPAM">"Spam or misleading audio"</option>
                                                <option value="INCORRECT_METADATA">"Incorrect metadata or tags"</option>
                                                <option value="OTHER">"Other issue"</option>
                                            </select>
                                        </div>
                                        <div>
                                            <label class="block text-xs uppercase font-medium text-neutral-400 mb-1.5">"Details (Optional)"</label>
                                            <textarea
                                                rows="3"
                                                prop:value=move || description.get()
                                                on:input=move |ev| {
                                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) {
                                                        description.set(el.value());
                                                    }
                                                }
                                                placeholder="Explain the issue..."
                                                class="w-full px-3 py-2 text-sm bg-surface-card border border-border-subtle rounded-lg text-white placeholder-neutral-500 focus:outline-none focus:border-primary resize-none"
                                            />
                                        </div>
                                        <div class="flex gap-2 justify-end pt-2">
                                            <button
                                                type="button"
                                                on:click=move |_| state.report_target_song.set(None)
                                                class="px-4 py-2 text-xs font-semibold text-neutral-400 hover:text-white"
                                            >
                                                "Cancel"
                                            </button>
                                            <button
                                                type="submit"
                                                disabled=move || is_submitting.get()
                                                class="px-4 py-2 bg-red-600 hover:bg-red-500 text-white font-semibold text-xs rounded-lg"
                                            >
                                                {move || if is_submitting.get() { "Submitting..." } else { "Submit Report" }}
                                            </button>
                                        </div>
                                    </form>
                                }.into_any()
                            }}
                        </div>
                    </div>
                }
            })}
        </Show>
    }
}
