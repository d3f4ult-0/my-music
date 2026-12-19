use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use mymusic_core::{
    ConnectPeerRequest, ConnectedPeer, DisconnectPeerRequest, PeerListResponse,
    PeerManifestProxyResponse, PeerNodeInfo, Song,
};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

use crate::api::{api_get, api_post_json, resolve_asset_url, url_encode};
use crate::components::icons::{
    BookOpenIcon, CheckIcon, CopyIcon, DownloadIcon, ListMusicIcon, PlusIcon,
    RadioIcon, TrashIcon,
};
use crate::state::{format_time, AppStateContext};
use crate::storage::offline_db::download_song_offline;

const SAVED_PEERS_KEY: &str = "mymusic_connected_peers";

fn get_saved_peers() -> Vec<ConnectedPeer> {
    LocalStorage::get::<String>(SAVED_PEERS_KEY)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_peers(list: &[ConnectedPeer]) {
    if let Ok(raw) = serde_json::to_string(list) {
        let _ = LocalStorage::set(SAVED_PEERS_KEY, &raw);
    }
}

#[component]
pub fn PeersPage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    let local_node = RwSignal::new(Option::<PeerNodeInfo>::None);
    let peers = RwSignal::new(get_saved_peers());
    let copied = RwSignal::new(false);

    let peer_url_input = RwSignal::new(String::new());
    let peer_name_input = RwSignal::new(String::new());
    let is_connecting = RwSignal::new(false);
    let error_msg = RwSignal::new(Option::<String>::None);

    let selected_peer = RwSignal::new(Option::<ConnectedPeer>::None);
    let peer_tracks = RwSignal::new(Vec::<Song>::new());
    let is_loading_manifest = RwSignal::new(false);

    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match api_get::<PeerNodeInfo>("/p2p/peer").await {
                Ok(info) => {
                    local_node.set(Some(info));
                    if let Ok(pl) = api_get::<PeerListResponse>("/p2p/peers").await {
                        let mut combined = pl.peers;
                        for sp in get_saved_peers() {
                            if !combined.iter().any(|p| p.peer_url == sp.peer_url) {
                                combined.push(sp);
                            }
                        }
                        save_peers(&combined);
                        peers.set(combined);
                    }
                }
                Err(_) => {
                    local_node.set(Some(PeerNodeInfo {
                        peer_id: "wasm-node".to_string(),
                        device_name: "Standalone Rust Player".to_string(),
                        local_ip: "Connected via Wi-Fi".to_string(),
                        port: 8000,
                        track_count: state.offline_tracks.get_untracked().len() as i64,
                        album_count: 1,
                        artist_count: 1,
                        version: "2.0.0-rust".to_string(),
                    }));
                }
            }
        });
    });

    let browse_peer = move |peer: ConnectedPeer| {
        selected_peer.set(Some(peer.clone()));
        is_loading_manifest.set(true);
        let clean_peer = peer.peer_url.trim_end_matches('/').to_string();
        wasm_bindgen_futures::spawn_local(async move {
            let mut tracks: Vec<Song> = if let Ok(res) = api_get::<PeerManifestProxyResponse>(&format!(
                "/p2p/peers/manifest?peer_url={}",
                url_encode(&clean_peer)
            ))
            .await
            {
                res.tracks
            } else if let Ok(resp) = Request::get(&format!("{}/api/v1/p2p/manifest", clean_peer)).send().await {
                if resp.ok() {
                    resp.json::<Vec<Song>>().await.unwrap_or_default()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };

            for t in &mut tracks {
                match &mut t.stream_url {
                    Some(su) if su.starts_with('/') => *su = format!("{}{}", clean_peer, su),
                    None => t.stream_url = Some(format!("{}/api/v1/songs/{}/stream", clean_peer, t.id)),
                    _ => {}
                }
                if let Some(ref mut cu) = t.cover_url {
                    if cu.starts_with('/') {
                        *cu = format!("{}{}", clean_peer, cu);
                    }
                }
                t.peer_origin = Some(clean_peer.clone());
            }

            peer_tracks.set(tracks);
            is_loading_manifest.set(false);
        });
    };

    let on_connect = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let raw = peer_url_input.get_untracked().trim().to_string();
        if raw.is_empty() {
            return;
        }
        is_connecting.set(true);
        error_msg.set(None);

        let trimmed = raw.trim_end_matches('/');
        let clean_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("http://{}", trimmed)
        };
        let name_opt = {
            let n = peer_name_input.get_untracked().trim().to_string();
            if n.is_empty() { None } else { Some(n) }
        };

        wasm_bindgen_futures::spawn_local(async move {
            let req = ConnectPeerRequest {
                peer_url: clean_url.clone(),
                name: name_opt.clone(),
            };
            let peer_obj = match api_post_json::<_, ConnectedPeer>("/p2p/peers/connect", &req).await {
                Ok(p) => p,
                Err(_) => {
                    // Direct browser/Android peer probe fallback
                    if let Ok(resp) = Request::get(&format!("{}/api/v1/p2p/peer", clean_url)).send().await {
                        if let Ok(info) = resp.json::<PeerNodeInfo>().await {
                            ConnectedPeer {
                                peer_url: clean_url.clone(),
                                name: name_opt.unwrap_or_else(|| info.device_name.clone()),
                                peer_id: info.peer_id,
                                device_name: info.device_name,
                                track_count: info.track_count,
                                album_count: Some(info.album_count),
                                status: "online".to_string(),
                            }
                        } else {
                            ConnectedPeer {
                                peer_url: clean_url.clone(),
                                name: name_opt.unwrap_or_else(|| clean_url.clone()),
                                peer_id: "remote-peer".to_string(),
                                device_name: "LAN Peer".to_string(),
                                track_count: 0,
                                album_count: None,
                                status: "unverified".to_string(),
                            }
                        }
                    } else {
                        ConnectedPeer {
                            peer_url: clean_url.clone(),
                            name: name_opt.unwrap_or_else(|| clean_url.clone()),
                            peer_id: "remote-peer".to_string(),
                            device_name: "LAN Peer".to_string(),
                            track_count: 0,
                            album_count: None,
                            status: "unverified".to_string(),
                        }
                    }
                }
            };

            let mut updated: Vec<ConnectedPeer> = peers
                .get_untracked()
                .into_iter()
                .filter(|p| p.peer_url != peer_obj.peer_url)
                .collect();
            updated.insert(0, peer_obj.clone());
            save_peers(&updated);
            peers.set(updated);

            peer_url_input.set(String::new());
            peer_name_input.set(String::new());
            is_connecting.set(false);
            browse_peer(peer_obj);
        });
    };

    view! {
        <div class="space-y-8 max-w-7xl mx-auto pb-12">
            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-4 border-b border-border-subtle">
                <div>
                    <h1 class="text-2xl sm:text-3xl font-extrabold text-white flex items-center gap-2.5">
                        <RadioIcon size=28 class="text-primary" />
                        <span>"P2P & LAN Music Network"</span>
                    </h1>
                    <p class="text-xs sm:text-sm text-neutral-400 mt-1">
                        "Stream music directly across friends' phones and computers on the same Wi-Fi or Hotspot."
                    </p>
                </div>

                <button
                    on:click=move |_| state.manual_modal_open.set(true)
                    class="flex items-center gap-2 px-4 py-2 rounded-xl bg-surface hover:bg-surface-hover border border-border-subtle text-xs font-semibold text-white"
                >
                    <BookOpenIcon size=15 class="text-primary" />
                    <span>"P2P User Manual"</span>
                </button>
            </div>

            // Local Node & Connect Form
            <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
                // Local Node Info
                <div class="p-5 rounded-2xl bg-surface-card border border-border-subtle space-y-4">
                    <div class="flex items-center justify-between">
                        <span class="text-xs font-bold uppercase tracking-wider text-primary">"Your Local Node"</span>
                        <span class="px-2 py-0.5 rounded-full text-[10px] font-mono bg-primary/20 text-primary border border-primary/30">
                            {move || local_node.get().map(|n| n.peer_id).unwrap_or_else(|| "node".to_string())}
                        </span>
                    </div>

                    {move || local_node.get().map(|node| {
                        let addr = if node.local_ip.starts_with("http") || node.local_ip.contains("Connected") {
                            node.local_ip.clone()
                        } else {
                            format!("http://{}:{}", node.local_ip, node.port)
                        };
                        let addr_copy = addr.clone();
                        view! {
                            <div class="space-y-3">
                                <div class="text-sm font-semibold text-white">{node.device_name}</div>
                                <div class="flex items-center gap-2 p-2.5 rounded-xl bg-neutral-900 border border-neutral-800">
                                    <code class="text-xs text-primary font-mono flex-1 truncate">{addr}</code>
                                    <button
                                        on:click=move |_| {
                                            if let Some(win) = web_sys::window() {
                                                let cb = win.navigator().clipboard();
                                                let _ = cb.write_text(&addr_copy);
                                                copied.set(true);
                                            }
                                        }
                                        class="px-3 py-1.5 rounded-lg bg-surface hover:bg-surface-hover text-xs font-semibold text-white flex items-center gap-1"
                                    >
                                        {move || if copied.get() { view! { <CheckIcon size=14 class="text-primary" /> }.into_any() } else { view! { <CopyIcon size=14 /> }.into_any() }}
                                        <span>{move || if copied.get() { "Copied" } else { "Copy" }}</span>
                                    </button>
                                </div>
                                <div class="text-xs text-neutral-400">
                                    {format!("Sharing {} tracks • {} albums", node.track_count, node.album_count)}
                                </div>
                            </div>
                        }
                    })}
                </div>

                // Connect Peer Form
                <form on:submit=on_connect class="p-5 rounded-2xl bg-surface-card border border-border-subtle space-y-4">
                    <div class="text-xs font-bold uppercase tracking-wider text-blue-400">"Connect to Remote Peer"</div>
                    <div class="space-y-3">
                        <input
                            type="text"
                            required=true
                            placeholder="Peer LAN URL (e.g. 192.168.1.25:8000)"
                            prop:value=move || peer_url_input.get()
                            on:input=move |ev| {
                                if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                    peer_url_input.set(el.value());
                                }
                            }
                            class="w-full px-3.5 py-2.5 bg-background border border-border-subtle rounded-xl text-xs sm:text-sm text-white font-mono focus:outline-none focus:border-primary"
                        />
                        <input
                            type="text"
                            placeholder="Nickname (optional, e.g. Living Room PC)"
                            prop:value=move || peer_name_input.get()
                            on:input=move |ev| {
                                if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                    peer_name_input.set(el.value());
                                }
                            }
                            class="w-full px-3.5 py-2 bg-background border border-border-subtle rounded-xl text-xs sm:text-sm text-white focus:outline-none focus:border-primary"
                        />
                    </div>
                    <Show when=move || error_msg.get().is_some()>
                        <p class="text-xs text-red-400">{move || error_msg.get().unwrap_or_default()}</p>
                    </Show>
                    <button
                        type="submit"
                        disabled=move || is_connecting.get()
                        class="w-full py-2.5 rounded-xl bg-primary text-black font-bold text-xs flex items-center justify-center gap-1.5 hover:scale-[1.01] active:scale-[0.99] transition-all"
                    >
                        <PlusIcon size=15 />
                        <span>{move || if is_connecting.get() { "Connecting..." } else { "Connect & Browse Library" }}</span>
                    </button>
                </form>
            </div>

            // Saved Peers
            <section class="space-y-3">
                <h2 class="text-lg font-bold text-white">"Connected Peers"</h2>
                {move || {
                    let list = peers.get();
                    if list.is_empty() {
                        view! {
                            <div class="p-8 text-center text-xs text-neutral-500 bg-surface-card rounded-xl border border-border-subtle">
                                "No peers added yet. Enter a friend's LAN URL above to browse and stream their tracks."
                            </div>
                        }.into_any()
                    } else {
                        view! {
                            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                                {list.into_iter().map(|p| {
                                    let p_browse = p.clone();
                                    let p_del_url = p.peer_url.clone();
                                    let status_str = p.status.clone();
                                    let status_cls = if status_str == "online" { "bg-primary/20 text-primary" } else { "bg-neutral-800 text-neutral-400" };
                                    view! {
                                        <div class="p-4 rounded-xl bg-surface-card border border-border-subtle flex flex-col justify-between gap-3">
                                            <div>
                                                <div class="flex items-center justify-between">
                                                    <span class="font-bold text-sm text-white truncate">{p.name}</span>
                                                    <span class=format!("text-[10px] px-2 py-0.5 rounded-full font-mono {}", status_cls)>
                                                        {status_str}
                                                    </span>
                                                </div>
                                                <div class="text-xs font-mono text-neutral-400 truncate mt-1">{p.peer_url}</div>
                                                <div class="text-[11px] text-neutral-500 mt-1">{format!("{} tracks", p.track_count)}</div>
                                            </div>
                                            <div class="flex items-center gap-2">
                                                <button
                                                    on:click=move |_| browse_peer(p_browse.clone())
                                                    class="flex-1 py-1.5 rounded-lg bg-primary text-black font-bold text-xs"
                                                >
                                                    "Browse Tracks"
                                                </button>
                                                <button
                                                    on:click=move |_| {
                                                        let purl = p_del_url.clone();
                                                        let updated: Vec<ConnectedPeer> = peers.get_untracked().into_iter().filter(|x| x.peer_url != purl).collect();
                                                        save_peers(&updated);
                                                        peers.set(updated);
                                                        wasm_bindgen_futures::spawn_local(async move {
                                                            let _ = api_post_json::<_, serde_json::Value>("/p2p/peers/disconnect", &DisconnectPeerRequest { peer_url: purl }).await;
                                                        });
                                                    }
                                                    class="p-2 rounded-lg text-neutral-400 hover:text-red-400 bg-surface hover:bg-surface-hover"
                                                >
                                                    <TrashIcon size=14 />
                                                </button>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }}
            </section>

            // Remote Peer Tracks Catalog
            <Show when=move || selected_peer.get().is_some()>
                <section class="space-y-4">
                    <h2 class="text-lg font-bold text-white">
                        {move || format!("Remote Catalog: {}", selected_peer.get().map(|p| p.name).unwrap_or_default())}
                    </h2>

                    {move || {
                        if is_loading_manifest.get() {
                            view! { <div class="py-12 text-center text-xs text-neutral-400">"Loading remote library manifest..."</div> }.into_any()
                        } else {
                            let tracks = peer_tracks.get();
                            if tracks.is_empty() {
                                view! { <div class="p-8 text-center text-xs text-neutral-500 bg-surface-card rounded-xl border border-border-subtle">"Peer returned 0 shared tracks or is unreachable."</div> }.into_any()
                            } else {
                                let all = tracks.clone();
                                view! {
                                    <div class="space-y-1.5">
                                        {tracks.into_iter().enumerate().map(|(idx, s)| {
                                            let cover = resolve_asset_url(s.cover_url.as_deref());
                                            let artist = s.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Peer Artist".to_string());
                                            let dur = s.duration;
                                            let s_play = s.clone();
                                            let s_q = s.clone();
                                            let s_dl = s.clone();
                                            let q_all = all.clone();
                                            view! {
                                                <div class="flex items-center justify-between p-2.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle">
                                                    <div
                                                        on:click=move |_| state.play_track(s_play.clone(), Some(q_all.clone()), Some(idx))
                                                        class="flex items-center gap-3 flex-1 min-w-0 cursor-pointer"
                                                    >
                                                        <img src=cover alt="" class="w-10 h-10 rounded-lg object-cover bg-neutral-900" />
                                                        <div class="min-w-0 flex-1">
                                                            <div class="text-sm font-semibold text-white truncate">{s.title}</div>
                                                            <div class="text-xs text-neutral-400 truncate">{artist}</div>
                                                        </div>
                                                    </div>
                                                    <div class="flex items-center gap-2">
                                                        <span class="text-xs font-mono text-neutral-400">{format_time(dur)}</span>
                                                        <button
                                                            on:click=move |_| state.add_to_queue(s_q.clone())
                                                            class="p-1.5 text-neutral-400 hover:text-white"
                                                            title="Add to queue"
                                                        >
                                                            <ListMusicIcon size=15 />
                                                        </button>
                                                        <button
                                                            on:click=move |_| {
                                                                let sc = s_dl.clone();
                                                                wasm_bindgen_futures::spawn_local(async move {
                                                                    let _ = download_song_offline(sc).await;
                                                                    state.refresh_offline();
                                                                });
                                                            }
                                                            class="p-1.5 text-neutral-400 hover:text-primary"
                                                            title="Save to local device"
                                                        >
                                                            <DownloadIcon size=15 />
                                                        </button>
                                                    </div>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }
                        }
                    }}
                </section>
            </Show>
        </div>
    }
}
