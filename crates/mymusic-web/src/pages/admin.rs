use leptos::prelude::*;
use mymusic_core::{ReportItem, ReportStatus, SystemStats, UserProfile, UserRole};

use crate::api::{api_delete, api_get, api_patch_empty};
use crate::components::icons::{
    CheckIcon, DiscIcon, FlagIcon, HardDriveIcon, MusicIcon, ShieldIcon, TrashIcon, XIcon,
};
use crate::state::AppStateContext;

#[component]
pub fn AdminPage() -> impl IntoView {
    let state = expect_context::<AppStateContext>();

    let stats = RwSignal::new(Option::<SystemStats>::None);
    let reports = RwSignal::new(Vec::<ReportItem>::new());
    let users = RwSignal::new(Vec::<UserProfile>::new());
    let loading = RwSignal::new(true);
    let error_msg = RwSignal::new(Option::<String>::None);
    let status_notice = RwSignal::new(Option::<String>::None);
    let report_filter = RwSignal::new("all");
    let busy_id = RwSignal::new(Option::<String>::None);

    let reload_all = move || {
        loading.set(true);
        error_msg.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match api_get::<SystemStats>("/admin/stats").await {
                Ok(s) => stats.set(Some(s)),
                Err(e) => error_msg.set(Some(format!(
                    "Unable to reach peer server admin API ({}).",
                    e
                ))),
            }
            if let Ok(r) = api_get::<Vec<ReportItem>>("/reports").await {
                reports.set(r);
            }
            if let Ok(u) = api_get::<Vec<UserProfile>>("/admin/users").await {
                users.set(u);
            }
            loading.set(false);
        });
    };

    Effect::new(move |_| {
        reload_all();
    });

    let resolve_report = move |report_id: i64, action: &'static str| {
        busy_id.set(Some(format!("rep-{}", report_id)));
        status_notice.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            let endpoint = format!("/reports/{}/resolve?action={}", report_id, action);
            match api_patch_empty(&endpoint).await {
                Ok(_) => {
                    let target_status = if action == "resolve" {
                        ReportStatus::RESOLVED
                    } else {
                        ReportStatus::DISMISSED
                    };
                    reports.update(|list| {
                        for item in list.iter_mut() {
                            if item.id == report_id {
                                item.status = target_status.clone();
                            }
                        }
                    });
                    if let Ok(s) = api_get::<SystemStats>("/admin/stats").await {
                        stats.set(Some(s));
                    }
                    status_notice.set(Some(format!("Report #{} updated ({}).", report_id, action)));
                }
                Err(e) => status_notice.set(Some(format!("Failed to update report: {}", e))),
            }
            busy_id.set(None);
        });
    };

    let delete_reported_song = move |song_id: i64, report_id: i64| {
        busy_id.set(Some(format!("del-song-{}", song_id)));
        status_notice.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match api_delete(&format!("/admin/songs/{}", song_id)).await {
                Ok(_) => {
                    let _ = api_patch_empty(&format!(
                        "/reports/{}/resolve?action=resolve",
                        report_id
                    ))
                    .await;
                    reports.update(|list| {
                        for item in list.iter_mut() {
                            if item.song_id == song_id {
                                item.status = ReportStatus::RESOLVED;
                            }
                        }
                    });
                    if let Ok(s) = api_get::<SystemStats>("/admin/stats").await {
                        stats.set(Some(s));
                    }
                    status_notice.set(Some(format!("Removed track #{} and resolved report.", song_id)));
                }
                Err(e) => status_notice.set(Some(format!("Delete failed: {}", e))),
            }
            busy_id.set(None);
        });
    };

    let toggle_user_active = move |user_id: i64, current_active: bool| {
        busy_id.set(Some(format!("user-{}", user_id)));
        status_notice.set(None);
        let next_active = !current_active;
        wasm_bindgen_futures::spawn_local(async move {
            let endpoint = format!("/admin/users/{}/status?is_active={}", user_id, next_active);
            match api_patch_empty(&endpoint).await {
                Ok(_) => {
                    users.update(|list| {
                        for u in list.iter_mut() {
                            if u.id == user_id {
                                u.is_active = next_active;
                            }
                        }
                    });
                    status_notice.set(Some(format!(
                        "User #{} is now {}.",
                        user_id,
                        if next_active { "active" } else { "suspended" }
                    )));
                }
                Err(e) => status_notice.set(Some(format!("User update failed: {}", e))),
            }
            busy_id.set(None);
        });
    };

    let filtered_reports = Memo::new(move |_| {
        let mode = report_filter.get();
        reports
            .get()
            .into_iter()
            .filter(|r| match mode {
                "pending" => r.status == ReportStatus::PENDING,
                "resolved" => r.status != ReportStatus::PENDING,
                _ => true,
            })
            .collect::<Vec<_>>()
    });

    view! {
        <div class="space-y-6 pb-8">
            <div class="flex flex-wrap items-center justify-between gap-4 bg-gradient-to-r from-surface-card to-[#181818] p-6 rounded-2xl border border-border-subtle">
                <div class="flex items-center gap-4">
                    <div class="w-12 h-12 rounded-xl bg-primary/15 border border-primary/30 flex items-center justify-center text-primary">
                        <ShieldIcon size=26 />
                    </div>
                    <div>
                        <h1 class="text-2xl font-extrabold text-white tracking-tight">"Admin & Moderation"</h1>
                        <p class="text-sm text-neutral-400">
                            "Manage peer accounts, track catalog metrics, and resolve moderation reports."
                        </p>
                    </div>
                </div>
                <button
                    on:click=move |_| reload_all()
                    class="px-4 py-2 rounded-full bg-surface-hover hover:bg-surface-active text-xs font-bold text-white border border-border-subtle transition-colors"
                >
                    "Refresh Dashboard"
                </button>
            </div>

            {move || status_notice.get().map(|msg| view! {
                <div class="px-4 py-3 rounded-xl bg-primary/10 border border-primary/30 text-sm text-primary font-medium flex items-center justify-between">
                    <span>{msg}</span>
                    <button
                        on:click=move |_| status_notice.set(None)
                        class="text-xs text-neutral-400 hover:text-white ml-4"
                    >
                        "Dismiss"
                    </button>
                </div>
            })}

            {move || error_msg.get().map(|err| view! {
                <div class="p-4 rounded-xl bg-amber-500/10 border border-amber-500/30 text-sm text-amber-200 flex flex-wrap items-center justify-between gap-3">
                    <span>{err}</span>
                    <button
                        on:click=move |_| state.navigate("/offline")
                        class="px-3 py-1.5 rounded-full bg-amber-500/20 hover:bg-amber-500/30 text-xs font-bold text-amber-100"
                    >
                        "Open Device Library"
                    </button>
                </div>
            })}

            // KPI Stats Grid
            <div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
                {move || {
                    let s = stats.get().unwrap_or(SystemStats {
                        users: 0,
                        artists: 0,
                        albums: 0,
                        songs: 0,
                        pending_reports: 0,
                    });
                    view! {
                        <div class="bg-surface-card border border-border-subtle rounded-xl p-4">
                            <p class="text-xs text-neutral-400 font-semibold uppercase tracking-wider">"Users"</p>
                            <p class="text-2xl font-extrabold text-white mt-1 tabular-nums">{s.users}</p>
                        </div>
                        <div class="bg-surface-card border border-border-subtle rounded-xl p-4">
                            <p class="text-xs text-neutral-400 font-semibold uppercase tracking-wider">"Artists"</p>
                            <p class="text-2xl font-extrabold text-white mt-1 tabular-nums">{s.artists}</p>
                        </div>
                        <div class="bg-surface-card border border-border-subtle rounded-xl p-4">
                            <div class="flex items-center justify-between text-neutral-400">
                                <p class="text-xs font-semibold uppercase tracking-wider">"Albums"</p>
                                <DiscIcon size=15 />
                            </div>
                            <p class="text-2xl font-extrabold text-white mt-1 tabular-nums">{s.albums}</p>
                        </div>
                        <div class="bg-surface-card border border-border-subtle rounded-xl p-4">
                            <div class="flex items-center justify-between text-neutral-400">
                                <p class="text-xs font-semibold uppercase tracking-wider">"Tracks"</p>
                                <MusicIcon size=15 />
                            </div>
                            <p class="text-2xl font-extrabold text-white mt-1 tabular-nums">{s.songs}</p>
                        </div>
                        <div class="bg-surface-card border border-border-subtle rounded-xl p-4 col-span-2 sm:col-span-1">
                            <div class="flex items-center justify-between text-amber-400">
                                <p class="text-xs font-semibold uppercase tracking-wider">"Pending Flags"</p>
                                <FlagIcon size=15 />
                            </div>
                            <p class="text-2xl font-extrabold text-amber-300 mt-1 tabular-nums">{s.pending_reports}</p>
                        </div>
                    }
                }}
            </div>

            // Moderation Reports
            <section class="bg-surface-card border border-border-subtle rounded-2xl p-5 space-y-4">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <div class="flex items-center gap-2">
                        <FlagIcon size=18 class="text-amber-400" />
                        <h2 class="text-lg font-bold text-white">"Content Reports"</h2>
                    </div>
                    <div class="flex items-center gap-1.5 bg-surface p-1 rounded-full border border-border-subtle">
                        {["all", "pending", "resolved"].into_iter().map(|mode| {
                            let label = match mode {
                                "pending" => "Pending",
                                "resolved" => "Closed",
                                _ => "All",
                            };
                            view! {
                                <button
                                    on:click=move |_| report_filter.set(mode)
                                    class=move || format!(
                                        "px-3 py-1 rounded-full text-xs font-semibold transition-colors {}",
                                        if report_filter.get() == mode {
                                            "bg-primary text-black"
                                        } else {
                                            "text-neutral-400 hover:text-white"
                                        }
                                    )
                                >
                                    {label}
                                </button>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                </div>

                {move || {
                    if loading.get() {
                        return view! { <p class="text-sm text-neutral-400 py-4">"Loading moderation queue..."</p> }.into_any();
                    }
                    let items = filtered_reports.get();
                    if items.is_empty() {
                        return view! {
                            <div class="py-8 text-center text-sm text-neutral-400">
                                "No reports matching this filter."
                            </div>
                        }.into_any();
                    }
                    view! {
                        <div class="space-y-2.5">
                            {items.into_iter().map(|r| {
                                let rid = r.id;
                                let sid = r.song_id;
                                let is_pending = r.status == ReportStatus::PENDING;
                                let badge_cls = match r.status {
                                    ReportStatus::PENDING => "bg-amber-500/20 text-amber-300 border-amber-500/30",
                                    ReportStatus::RESOLVED => "bg-emerald-500/20 text-emerald-300 border-emerald-500/30",
                                    ReportStatus::DISMISSED => "bg-neutral-500/20 text-neutral-300 border-neutral-500/30",
                                };
                                view! {
                                    <div class="p-4 rounded-xl bg-surface/70 border border-border-subtle flex flex-col md:flex-row md:items-center justify-between gap-4">
                                        <div class="space-y-1 min-w-0">
                                            <div class="flex flex-wrap items-center gap-2">
                                                <span class=format!("text-[11px] font-bold px-2 py-0.5 rounded-full border {}", badge_cls)>
                                                    {r.status.as_str()}
                                                </span>
                                                <span class="text-xs font-semibold text-neutral-300 bg-surface-hover px-2 py-0.5 rounded">
                                                    {r.reason}
                                                </span>
                                                <span class="text-sm font-bold text-white truncate">{r.song_title}</span>
                                            </div>
                                            <p class="text-xs text-neutral-400">
                                                "Reported by "
                                                <span class="text-neutral-200 font-medium">{r.reporter_username}</span>
                                                " • Song #" {sid}
                                            </p>
                                            {r.description.map(|desc| view! {
                                                <p class="text-xs text-neutral-300 mt-1">{desc}</p>
                                            })}
                                        </div>

                                        <div class="flex flex-wrap items-center gap-2 flex-shrink-0">
                                            <Show when=move || is_pending>
                                                <button
                                                    disabled=move || busy_id.get().is_some()
                                                    on:click=move |_| resolve_report(rid, "resolve")
                                                    class="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-300 text-xs font-bold border border-emerald-500/30 transition-colors"
                                                >
                                                    <CheckIcon size=14 />
                                                    <span>"Resolve"</span>
                                                </button>
                                                <button
                                                    disabled=move || busy_id.get().is_some()
                                                    on:click=move |_| resolve_report(rid, "dismiss")
                                                    class="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-surface-hover hover:bg-surface-active text-neutral-200 text-xs font-bold border border-border-subtle transition-colors"
                                                >
                                                    <XIcon size=14 />
                                                    <span>"Dismiss"</span>
                                                </button>
                                            </Show>
                                            <button
                                                disabled=move || busy_id.get().is_some()
                                                on:click=move |_| delete_reported_song(sid, rid)
                                                class="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-red-500/15 hover:bg-red-500/25 text-red-300 text-xs font-bold border border-red-500/30 transition-colors"
                                            >
                                                <TrashIcon size=14 />
                                                <span>"Delete Song"</span>
                                            </button>
                                        </div>
                                    </div>
                                }
                            }).collect::<Vec<_>>()}
                        </div>
                    }.into_any()
                }}
            </section>

            // Accounts Table
            <section class="bg-surface-card border border-border-subtle rounded-2xl p-5 space-y-4">
                <div class="flex items-center gap-2">
                    <HardDriveIcon size=18 class="text-primary" />
                    <h2 class="text-lg font-bold text-white">"Registered Peer & Server Accounts"</h2>
                </div>
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-sm">
                        <thead>
                            <tr class="border-b border-border-subtle text-xs uppercase text-neutral-400">
                                <th class="py-2.5 px-3">"User"</th>
                                <th class="py-2.5 px-3">"Role"</th>
                                <th class="py-2.5 px-3">"Status"</th>
                                <th class="py-2.5 px-3 text-right">"Action"</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-border-subtle/50">
                            {move || users.get().into_iter().map(|u| {
                                let uid = u.id;
                                let is_active = u.is_active;
                                let is_admin_role = u.role == UserRole::ADMIN;
                                view! {
                                    <tr class="hover:bg-surface-hover/50">
                                        <td class="py-3 px-3">
                                            <div class="font-semibold text-white">{u.display_name.unwrap_or_else(|| u.username.clone())}</div>
                                            <div class="text-xs text-neutral-400">{"@"}{u.username}" • "{u.email}</div>
                                        </td>
                                        <td class="py-3 px-3">
                                            <span class=format!(
                                                "text-[11px] font-bold px-2 py-0.5 rounded-full {}",
                                                if is_admin_role { "bg-primary/20 text-primary" } else { "bg-surface-hover text-neutral-300" }
                                            )>
                                                {u.role.as_str()}
                                            </span>
                                        </td>
                                        <td class="py-3 px-3">
                                            <span class=format!(
                                                "text-xs font-semibold {}",
                                                if is_active { "text-emerald-400" } else { "text-red-400" }
                                            )>
                                                {if is_active { "Active" } else { "Suspended" }}
                                            </span>
                                        </td>
                                        <td class="py-3 px-3 text-right">
                                            <button
                                                disabled=move || busy_id.get().is_some()
                                                on:click=move |_| toggle_user_active(uid, is_active)
                                                class=format!(
                                                    "px-3 py-1 rounded-lg text-xs font-bold border transition-colors {}",
                                                    if is_active {
                                                        "bg-red-500/10 hover:bg-red-500/20 text-red-300 border-red-500/30"
                                                    } else {
                                                        "bg-emerald-500/10 hover:bg-emerald-500/20 text-emerald-300 border-emerald-500/30"
                                                    }
                                                )
                                            >
                                                {if is_active { "Suspend" } else { "Activate" }}
                                            </button>
                                        </td>
                                    </tr>
                                }
                            }).collect::<Vec<_>>()}
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}
