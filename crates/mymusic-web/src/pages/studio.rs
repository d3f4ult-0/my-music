use leptos::prelude::*;
use mymusic_core::{
    AlbumBasic, BatchImportSummary, DirectoryScanRequest, Song,
};
use wasm_bindgen::JsCast;
use web_sys::{FormData, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use crate::api::{api_delete, api_get, api_post_form_data, api_post_json, resolve_asset_url};
use crate::components::icons::{
    CheckIcon, DiscIcon, FolderPlusIcon, MusicIcon, PlayIcon, PlusIcon, TrashIcon, UploadIcon,
    WifiOffIcon,
};
use crate::state::{default_cover_fallback, format_time, AppStateContext};

#[component]
pub fn StudioPage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    let active_tab = RwSignal::new("batch");
    let albums = RwSignal::new(Vec::<AlbumBasic>::new());
    let songs = RwSignal::new(Vec::<Song>::new());
    let loading = RwSignal::new(true);
    let server_offline_notice = RwSignal::new(Option::<String>::None);
    let busy = RwSignal::new(false);
    let feedback_msg = RwSignal::new(Option::<String>::None);

    // Batch upload + server folder scan state
    let batch_download_allowed = RwSignal::new(true);
    let batch_summary = RwSignal::new(Option::<BatchImportSummary>::None);
    let dir_path = RwSignal::new(String::new());
    let dir_download_allowed = RwSignal::new(true);
    let batch_input_ref = NodeRef::<leptos::html::Input>::new();

    // Single track upload state
    let single_title = RwSignal::new(String::new());
    let single_genre = RwSignal::new(String::new());
    let single_track_num = RwSignal::new(String::new());
    let single_album_id = RwSignal::new(String::new());
    let single_download_allowed = RwSignal::new(true);
    let single_file_input_ref = NodeRef::<leptos::html::Input>::new();

    // Create album state
    let album_title = RwSignal::new(String::new());
    let album_year = RwSignal::new(String::new());
    let album_desc = RwSignal::new(String::new());
    let album_cover_input_ref = NodeRef::<leptos::html::Input>::new();

    let reload_catalog = move || {
        loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match api_get::<Vec<AlbumBasic>>("/albums").await {
                Ok(al) => {
                    albums.set(al);
                    server_offline_notice.set(None);
                }
                Err(e) => {
                    server_offline_notice.set(Some(format!(
                        "Peer/studio server unavailable ({}). You can still import songs locally into your Device Library.",
                        e
                    )));
                }
            }
            if let Ok(s) = api_get::<Vec<Song>>("/songs").await {
                songs.set(s);
            }
            loading.set(false);
        });
    };

    Effect::new(move |_| {
        reload_catalog();
    });

    let on_batch_upload = move |ev: web_sys::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let Some(files) = input.files() else {
            return;
        };
        let count = files.length();
        if count == 0 {
            return;
        }
        let Ok(form) = FormData::new() else {
            return;
        };
        let dl_flag = if batch_download_allowed.get_untracked() {
            "true"
        } else {
            "false"
        };
        let _ = form.append_with_str("download_allowed", dl_flag);
        for idx in 0..count {
            if let Some(f) = files.item(idx) {
                let _ = form.append_with_blob_and_filename("files", &f, &f.name());
            }
        }

        busy.set(true);
        feedback_msg.set(Some(format!("Uploading {} audio file(s)...", count)));
        batch_summary.set(None);

        wasm_bindgen_futures::spawn_local(async move {
            match api_post_form_data::<BatchImportSummary>("/studio/songs/batch-upload", &form).await {
                Ok(summary) => {
                    let msg = format!(
                        "Processed {} file(s): {} imported, {} new album(s).",
                        summary.total_processed,
                        summary.imported_songs.len(),
                        summary.created_albums
                    );
                    feedback_msg.set(Some(msg));
                    batch_summary.set(Some(summary));
                    reload_catalog();
                }
                Err(e) => {
                    feedback_msg.set(Some(format!("Batch upload error: {}", e)));
                }
            }
            busy.set(false);
        });
    };

    let on_scan_directory = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let path = dir_path.get_untracked().trim().to_string();
        if path.is_empty() {
            feedback_msg.set(Some("Enter a folder path on the host server to scan.".to_string()));
            return;
        }
        busy.set(true);
        feedback_msg.set(Some(format!("Scanning server folder: {}...", path)));
        let req = DirectoryScanRequest {
            directory_path: path,
            download_allowed: dir_download_allowed.get_untracked(),
        };
        wasm_bindgen_futures::spawn_local(async move {
            match api_post_json::<DirectoryScanRequest, serde_json::Value>(
                "/studio/import-directory",
                &req,
            )
            .await
            {
                Ok(val) => {
                    let msg = val
                        .get("message")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| {
                            let scanned = val.get("scanned").and_then(|v| v.as_u64()).unwrap_or(0);
                            let imported = val.get("imported").and_then(|v| v.as_u64()).unwrap_or(0);
                            format!("Folder scan finished: {} of {} track(s) imported.", imported, scanned)
                        });
                    feedback_msg.set(Some(msg));
                    reload_catalog();
                }
                Err(e) => {
                    feedback_msg.set(Some(format!("Directory scan failed: {}", e)));
                }
            }
            busy.set(false);
        });
    };

    let on_single_upload = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Some(input) = single_file_input_ref.get_untracked() else {
            return;
        };
        let Some(files) = input.files() else {
            feedback_msg.set(Some("Select an audio file first.".to_string()));
            return;
        };
        let Some(file) = files.item(0) else {
            feedback_msg.set(Some("Select an audio file first.".to_string()));
            return;
        };
        let Ok(form) = FormData::new() else {
            return;
        };
        let _ = form.append_with_blob_and_filename("file", &file, &file.name());

        let title = single_title.get_untracked();
        if !title.trim().is_empty() {
            let _ = form.append_with_str("title", title.trim());
        }
        let genre = single_genre.get_untracked();
        if !genre.trim().is_empty() {
            let _ = form.append_with_str("genre", genre.trim());
        }
        let trk = single_track_num.get_untracked();
        if !trk.trim().is_empty() {
            let _ = form.append_with_str("track_number", trk.trim());
        }
        let alb = single_album_id.get_untracked();
        if !alb.trim().is_empty() {
            let _ = form.append_with_str("album_id", alb.trim());
        }
        let _ = form.append_with_str(
            "download_allowed",
            if single_download_allowed.get_untracked() { "true" } else { "false" },
        );

        busy.set(true);
        feedback_msg.set(Some(format!("Uploading {}...", file.name())));
        wasm_bindgen_futures::spawn_local(async move {
            match api_post_form_data::<Song>("/studio/songs/upload", &form).await {
                Ok(song) => {
                    feedback_msg.set(Some(format!("Uploaded track \"{}\" successfully.", song.title)));
                    single_title.set(String::new());
                    single_genre.set(String::new());
                    single_track_num.set(String::new());
                    reload_catalog();
                }
                Err(e) => feedback_msg.set(Some(format!("Upload failed: {}", e))),
            }
            busy.set(false);
        });
    };

    let on_create_album = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let title = album_title.get_untracked().trim().to_string();
        if title.is_empty() {
            feedback_msg.set(Some("Album title is required.".to_string()));
            return;
        }
        let Ok(form) = FormData::new() else {
            return;
        };
        let _ = form.append_with_str("title", &title);

        let desc = album_desc.get_untracked();
        if !desc.trim().is_empty() {
            let _ = form.append_with_str("description", desc.trim());
        }
        let year = album_year.get_untracked();
        if !year.trim().is_empty() {
            let _ = form.append_with_str("year", year.trim());
        }
        if let Some(cover_inp) = album_cover_input_ref.get_untracked() {
            if let Some(files) = cover_inp.files() {
                if let Some(file) = files.item(0) {
                    let _ = form.append_with_blob_and_filename("cover_file", &file, &file.name());
                }
            }
        }

        busy.set(true);
        feedback_msg.set(Some(format!("Creating album \"{}\"...", title)));
        wasm_bindgen_futures::spawn_local(async move {
            match api_post_form_data::<AlbumBasic>("/studio/albums", &form).await {
                Ok(created) => {
                    feedback_msg.set(Some(format!("Created album \"{}\".", created.title)));
                    album_title.set(String::new());
                    album_year.set(String::new());
                    album_desc.set(String::new());
                    single_album_id.set(created.id.to_string());
                    reload_catalog();
                }
                Err(e) => feedback_msg.set(Some(format!("Album creation failed: {}", e))),
            }
            busy.set(false);
        });
    };

    let delete_song = move |song_id: i64, title: String| {
        busy.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match api_delete(&format!("/studio/songs/{}", song_id)).await {
                Ok(_) => {
                    songs.update(|list| list.retain(|s| s.id != song_id));
                    feedback_msg.set(Some(format!("Deleted \"{}\".", title)));
                }
                Err(e) => feedback_msg.set(Some(format!("Delete failed: {}", e))),
            }
            busy.set(false);
        });
    };

    view! {
        <div class="space-y-6 pb-8">
            <div class="flex flex-wrap items-center justify-between gap-4 bg-gradient-to-r from-surface-card to-[#181818] p-6 rounded-2xl border border-border-subtle">
                <div class="flex items-center gap-4">
                    <div class="w-12 h-12 rounded-xl bg-primary/15 border border-primary/30 flex items-center justify-center text-primary">
                        <UploadIcon size=24 />
                    </div>
                    <div>
                        <h1 class="text-2xl font-extrabold text-white tracking-tight">"Import & Studio"</h1>
                        <p class="text-sm text-neutral-400">
                            "Upload audio files, auto-extract ID3 tags & covers, or scan local server folders."
                        </p>
                    </div>
                </div>
                <button
                    on:click=move |_| state.navigate("/offline")
                    class="flex items-center gap-2 px-4 py-2.5 rounded-full bg-primary hover:bg-primary-hover text-black text-xs font-extrabold transition-colors"
                >
                    <WifiOffIcon size=15 />
                    <span>"Device Offline Scanner"</span>
                </button>
            </div>

            {move || server_offline_notice.get().map(|msg| view! {
                <div class="p-4 rounded-xl bg-amber-500/10 border border-amber-500/30 text-sm text-amber-200 flex flex-wrap items-center justify-between gap-3">
                    <span>{msg}</span>
                    <button
                        on:click=move |_| state.navigate("/offline")
                        class="px-3 py-1.5 rounded-full bg-amber-500/20 hover:bg-amber-500/30 text-xs font-bold text-amber-100"
                    >
                        "Import Directly on Device"
                    </button>
                </div>
            })}

            {move || feedback_msg.get().map(|msg| view! {
                <div class="px-4 py-3 rounded-xl bg-primary/10 border border-primary/30 text-sm text-primary font-medium flex items-center justify-between">
                    <div class="flex items-center gap-2">
                        <CheckIcon size=16 />
                        <span>{msg}</span>
                    </div>
                    <button
                        on:click=move |_| feedback_msg.set(None)
                        class="text-xs text-neutral-400 hover:text-white ml-4"
                    >
                        "Close"
                    </button>
                </div>
            })}

            // Mode Tabs
            <div class="flex flex-wrap gap-2">
                {[
                    ("batch", "Batch & Folder Scan"),
                    ("single", "Single Track"),
                    ("album", "Create Album"),
                ].into_iter().map(|(tab_id, label)| {
                    view! {
                        <button
                            on:click=move |_| active_tab.set(tab_id)
                            class=move || format!(
                                "px-4 py-2 rounded-full text-xs font-bold border transition-all {}",
                                if active_tab.get() == tab_id {
                                    "bg-primary text-black border-primary"
                                } else {
                                    "bg-surface-card text-neutral-300 border-border-subtle hover:text-white hover:bg-surface-hover"
                                }
                            )
                        >
                            {label}
                        </button>
                    }
                }).collect::<Vec<_>>()}
            </div>

            // Active Tab Form
            {move || match active_tab.get() {
                "batch" => view! {
                    <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
                        <div class="bg-surface-card border border-border-subtle rounded-2xl p-6 space-y-4">
                            <div class="flex items-center gap-2">
                                <UploadIcon size=18 class="text-primary" />
                                <h2 class="text-lg font-bold text-white">"Multi-File Batch Upload"</h2>
                            </div>
                            <p class="text-xs text-neutral-400">
                                "Select multiple MP3, FLAC, M4A, OGG, or WAV files. Embedded album artwork and ID3 metadata are parsed automatically."
                            </p>
                            <label class="flex items-center gap-2 text-xs text-neutral-300 cursor-pointer select-none">
                                <input
                                    type="checkbox"
                                    prop:checked=move || batch_download_allowed.get()
                                    on:change=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            batch_download_allowed.set(el.checked());
                                        }
                                    }
                                    class="accent-primary"
                                />
                                <span>"Allow offline downloads for connected LAN peers"</span>
                            </label>
                            <input
                                node_ref=batch_input_ref
                                type="file"
                                multiple
                                accept=".mp3,.flac,.wav,.m4a,.ogg,audio/*"
                                on:change=on_batch_upload
                                class="hidden"
                            />
                            <button
                                type="button"
                                disabled=move || busy.get()
                                on:click=move |_| {
                                    if let Some(inp) = batch_input_ref.get_untracked() {
                                        inp.click();
                                    }
                                }
                                class="w-full py-3 rounded-xl bg-primary hover:bg-primary-hover text-black font-bold text-sm transition-colors disabled:opacity-50"
                            >
                                {move || if busy.get() { "Processing..." } else { "Select Audio Files to Upload" }}
                            </button>

                            {move || batch_summary.get().map(|sum| view! {
                                <div class="p-3 rounded-xl bg-surface border border-border-subtle text-xs space-y-1">
                                    <p class="text-white font-semibold">
                                        {format!("Imported {}/{} files ({} album(s))", sum.imported_songs.len(), sum.total_processed, sum.created_albums)}
                                    </p>
                                    {(!sum.failed_files.is_empty()).then(|| view! {
                                        <p class="text-red-400">
                                            {format!("{} file(s) failed.", sum.failed_files.len())}
                                        </p>
                                    })}
                                </div>
                            })}
                        </div>

                        <form
                            on:submit=on_scan_directory
                            class="bg-surface-card border border-border-subtle rounded-2xl p-6 space-y-4"
                        >
                            <div class="flex items-center gap-2">
                                <FolderPlusIcon size=18 class="text-primary" />
                                <h2 class="text-lg font-bold text-white">"Scan Server Music Folder"</h2>
                            </div>
                            <p class="text-xs text-neutral-400">
                                "Recursively scan a directory path accessible to your Rust backend server and import its tracks."
                            </p>
                            <input
                                type="text"
                                prop:value=move || dir_path.get()
                                on:input=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                        dir_path.set(el.value());
                                    }
                                }
                                placeholder="e.g. D:\\Music or /home/user/Music"
                                class="w-full px-3.5 py-2.5 rounded-xl bg-surface border border-border-subtle text-sm text-white placeholder-neutral-500 focus:outline-none focus:border-primary"
                            />
                            <label class="flex items-center gap-2 text-xs text-neutral-300 cursor-pointer select-none">
                                <input
                                    type="checkbox"
                                    prop:checked=move || dir_download_allowed.get()
                                    on:change=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            dir_download_allowed.set(el.checked());
                                        }
                                    }
                                    class="accent-primary"
                                />
                                <span>"Allow downloads by peer listeners"</span>
                            </label>
                            <button
                                type="submit"
                                disabled=move || busy.get()
                                class="w-full py-3 rounded-xl bg-surface-hover hover:bg-surface-active text-white font-bold text-sm border border-border-subtle transition-colors disabled:opacity-50"
                            >
                                "Scan Directory"
                            </button>
                        </form>
                    </div>
                }.into_any(),
                "single" => view! {
                    <form
                        on:submit=on_single_upload
                        class="bg-surface-card border border-border-subtle rounded-2xl p-6 space-y-4 max-w-2xl"
                    >
                        <div class="flex items-center gap-2">
                            <MusicIcon size=18 class="text-primary" />
                            <h2 class="text-lg font-bold text-white">"Upload Single Audio Track"</h2>
                        </div>
                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label class="block text-xs font-semibold text-neutral-400 mb-1">"Track Title (optional override)"</label>
                                <input
                                    type="text"
                                    prop:value=move || single_title.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            single_title.set(el.value());
                                        }
                                    }
                                    placeholder="Auto-detected from tags"
                                    class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                                />
                            </div>
                            <div>
                                <label class="block text-xs font-semibold text-neutral-400 mb-1">"Genre (optional)"</label>
                                <input
                                    type="text"
                                    prop:value=move || single_genre.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            single_genre.set(el.value());
                                        }
                                    }
                                    placeholder="e.g. Electronic, Rock"
                                    class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                                />
                            </div>
                            <div>
                                <label class="block text-xs font-semibold text-neutral-400 mb-1">"Album"</label>
                                <select
                                    prop:value=move || single_album_id.get()
                                    on:change=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) {
                                            single_album_id.set(el.value());
                                        }
                                    }
                                    class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                                >
                                    <option value="">"Auto / Standalone Single"</option>
                                    {move || albums.get().into_iter().map(|a| {
                                        let id_str = a.id.to_string();
                                        view! { <option value=id_str>{a.title}</option> }
                                    }).collect::<Vec<_>>()}
                                </select>
                            </div>
                            <div>
                                <label class="block text-xs font-semibold text-neutral-400 mb-1">"Track #"</label>
                                <input
                                    type="number"
                                    prop:value=move || single_track_num.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            single_track_num.set(el.value());
                                        }
                                    }
                                    placeholder="1"
                                    class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                                />
                            </div>
                        </div>
                        <div>
                            <label class="block text-xs font-semibold text-neutral-400 mb-1">"Audio File"</label>
                            <input
                                node_ref=single_file_input_ref
                                type="file"
                                accept=".mp3,.flac,.wav,.m4a,.ogg,audio/*"
                                class="block w-full text-xs text-neutral-300 file:mr-4 file:py-2 file:px-4 file:rounded-lg file:border-0 file:text-xs file:font-bold file:bg-surface-hover file:text-white hover:file:bg-surface-active"
                            />
                        </div>
                        <label class="flex items-center gap-2 text-xs text-neutral-300 cursor-pointer select-none">
                            <input
                                type="checkbox"
                                prop:checked=move || single_download_allowed.get()
                                on:change=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                        single_download_allowed.set(el.checked());
                                    }
                                }
                                class="accent-primary"
                            />
                            <span>"Allow offline downloads"</span>
                        </label>
                        <button
                            type="submit"
                            disabled=move || busy.get()
                            class="px-6 py-2.5 rounded-xl bg-primary hover:bg-primary-hover text-black font-bold text-sm transition-colors disabled:opacity-50"
                        >
                            {move || if busy.get() { "Uploading..." } else { "Upload Track" }}
                        </button>
                    </form>
                }.into_any(),
                _ => view! {
                    <form
                        on:submit=on_create_album
                        class="bg-surface-card border border-border-subtle rounded-2xl p-6 space-y-4 max-w-2xl"
                    >
                        <div class="flex items-center gap-2">
                            <DiscIcon size=18 class="text-primary" />
                            <h2 class="text-lg font-bold text-white">"Create New Album"</h2>
                        </div>
                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label class="block text-xs font-semibold text-neutral-400 mb-1">"Album Title *"</label>
                                <input
                                    type="text"
                                    required
                                    prop:value=move || album_title.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            album_title.set(el.value());
                                        }
                                    }
                                    placeholder="Album name"
                                    class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                                />
                            </div>
                            <div>
                                <label class="block text-xs font-semibold text-neutral-400 mb-1">"Release Year"</label>
                                <input
                                    type="number"
                                    prop:value=move || album_year.get()
                                    on:input=move |ev| {
                                        if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                                            album_year.set(el.value());
                                        }
                                    }
                                    placeholder="2026"
                                    class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                                />
                            </div>
                        </div>
                        <div>
                            <label class="block text-xs font-semibold text-neutral-400 mb-1">"Description"</label>
                            <textarea
                                rows="2"
                                prop:value=move || album_desc.get()
                                on:input=move |ev| {
                                    if let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) {
                                        album_desc.set(el.value());
                                    }
                                }
                                placeholder="Album liner notes..."
                                class="w-full px-3 py-2 rounded-lg bg-surface border border-border-subtle text-sm text-white focus:outline-none focus:border-primary"
                            />
                        </div>
                        <div>
                            <label class="block text-xs font-semibold text-neutral-400 mb-1">"Cover Artwork (JPG / PNG / WebP)"</label>
                            <input
                                node_ref=album_cover_input_ref
                                type="file"
                                accept="image/png,image/jpeg,image/webp"
                                class="block w-full text-xs text-neutral-300 file:mr-4 file:py-2 file:px-4 file:rounded-lg file:border-0 file:text-xs file:font-bold file:bg-surface-hover file:text-white hover:file:bg-surface-active"
                            />
                        </div>
                        <button
                            type="submit"
                            disabled=move || busy.get()
                            class="flex items-center gap-2 px-6 py-2.5 rounded-xl bg-primary hover:bg-primary-hover text-black font-bold text-sm transition-colors disabled:opacity-50"
                        >
                            <PlusIcon size=16 />
                            <span>"Create Album"</span>
                        </button>
                    </form>
                }.into_any(),
            }}

            // Uploaded Tracks Section
            <section class="bg-surface-card border border-border-subtle rounded-2xl p-5 space-y-3">
                <div class="flex items-center justify-between">
                    <h2 class="text-lg font-bold text-white">"Server Track Catalog"</h2>
                    <span class="text-xs text-neutral-400">{move || format!("{} track(s)", songs.get().len())}</span>
                </div>
                {move || {
                    if loading.get() {
                        return view! { <p class="text-sm text-neutral-400 py-4">"Loading studio catalog..."</p> }.into_any();
                    }
                    let list = songs.get();
                    if list.is_empty() {
                        return view! {
                            <p class="text-sm text-neutral-400 py-6 text-center">
                                "No server tracks imported yet."
                            </p>
                        }.into_any();
                    }
                    let full_queue = list.clone();
                    view! {
                        <div class="divide-y divide-border-subtle/40">
                            {list.into_iter().enumerate().map(|(idx, song)| {
                                let sid = song.id;
                                let title = song.title.clone();
                                let artist = song.artist.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Unknown Artist".to_string());
                                let album_title = song.album_title.clone().unwrap_or_else(|| "Single".to_string());
                                let resolved = resolve_asset_url(song.cover_url.as_deref());
                                let cover = if resolved.is_empty() {
                                    default_cover_fallback(&title, &artist, &album_title)
                                } else {
                                    resolved
                                };
                                let dur = song.duration;
                                let play_song = song.clone();
                                let play_ctx = full_queue.clone();
                                let del_title = title.clone();
                                view! {
                                    <div class="flex items-center justify-between gap-3 py-2.5 px-2 rounded-lg hover:bg-surface-hover">
                                        <div class="flex items-center gap-3 min-w-0">
                                            <img src=cover alt=title.clone() class="w-10 h-10 rounded object-cover bg-surface flex-shrink-0" />
                                            <div class="min-w-0">
                                                <p class="text-sm font-semibold text-white truncate">{title}</p>
                                                <p class="text-xs text-neutral-400 truncate">{artist}" • "{album_title}</p>
                                            </div>
                                        </div>
                                        <div class="flex items-center gap-3 flex-shrink-0">
                                            <span class="text-xs text-neutral-400 tabular-nums hidden sm:inline">
                                                {format_time(dur)}
                                            </span>
                                            <button
                                                on:click=move |_| state.play_track(play_song.clone(), Some(play_ctx.clone()), Some(idx))
                                                class="p-2 rounded-full bg-primary/15 hover:bg-primary/25 text-primary transition-colors"
                                                title="Play track"
                                            >
                                                <PlayIcon size=14 />
                                            </button>
                                            <button
                                                on:click=move |_| delete_song(sid, del_title.clone())
                                                class="p-2 rounded-full hover:bg-red-500/15 text-neutral-400 hover:text-red-400 transition-colors"
                                                title="Delete track"
                                            >
                                                <TrashIcon size=14 />
                                            </button>
                                        </div>
                                    </div>
                                }
                            }).collect::<Vec<_>>()}
                        </div>
                    }.into_any()
                }}
            </section>
        </div>
    }
}
