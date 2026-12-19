use leptos::prelude::*;

use crate::components::icons::{BookOpenIcon, RadioIcon, XIcon, ZapIcon};

#[component]
pub fn P2PUserManualModal(
    is_open: Signal<bool>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(optional, into)] local_address: Option<Signal<String>>,
) -> impl IntoView {
    let active_tab = RwSignal::new("quickstart");

    view! {
        <Show when=move || is_open.get()>
            <div
                class="fixed inset-0 z-50 bg-black/85 backdrop-blur-md flex items-center justify-center p-3 sm:p-5 overflow-y-auto"
                on:click=move |_| on_close.run(())
            >
                <div
                    class="bg-[#161616] border border-border-subtle rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col shadow-2xl overflow-hidden"
                    on:click=move |e| e.stop_propagation()
                >
                    // Header
                    <div class="p-4 sm:p-5 border-b border-border-subtle flex items-center justify-between bg-surface-card/60">
                        <div class="flex items-center gap-3">
                            <div class="w-10 h-10 rounded-xl bg-primary/20 text-primary border border-primary/30 flex items-center justify-center flex-shrink-0">
                                <RadioIcon size=22 />
                            </div>
                            <div>
                                <div class="flex items-center gap-2">
                                    <h2 class="text-base sm:text-lg font-bold text-white">"P2P Music Sharing Manual"</h2>
                                    <span class="text-[10px] uppercase font-mono px-2 py-0.5 rounded-full bg-primary/20 text-primary border border-primary/40 font-semibold">
                                        "Zero Data"
                                    </span>
                                </div>
                                <p class="text-xs text-neutral-400">
                                    "Stream & listen to music together across phones and PCs without internet"
                                </p>
                            </div>
                        </div>

                        <button
                            on:click=move |_| on_close.run(())
                            class="p-1.5 rounded-lg text-neutral-400 hover:text-white hover:bg-surface transition-colors"
                        >
                            <XIcon size=20 />
                        </button>
                    </div>

                    // Navigation Tabs
                    <div class="flex border-b border-border-subtle bg-surface/80 px-3 pt-2 gap-1 overflow-x-auto scrollbar-none">
                        {
                            let tabs = [
                                ("quickstart", "Quick Start (3 Steps)"),
                                ("hotspot", "Mobile Hotspot Mode"),
                                ("pc2phone", "PC to Phone"),
                                ("faq", "FAQ & Tips"),
                            ];
                            tabs.into_iter().map(|(id, label)| {
                                view! {
                                    <button
                                        on:click=move |_| active_tab.set(id)
                                        class=move || format!(
                                            "px-3 py-2 text-xs font-semibold rounded-t-lg transition-all flex items-center gap-1.5 whitespace-nowrap {}",
                                            if active_tab.get() == id {
                                                "bg-[#161616] text-primary border-t-2 border-primary"
                                            } else {
                                                "text-neutral-400 hover:text-neutral-200 hover:bg-surface-hover"
                                            }
                                        )
                                    >
                                        <span>{label}</span>
                                    </button>
                                }
                            }).collect_view()
                        }
                    </div>

                    // Body
                    <div class="p-4 sm:p-6 overflow-y-auto space-y-5 text-sm flex-1">
                        {move || match active_tab.get() {
                            "hotspot" => view! {
                                <div class="space-y-4 text-xs text-neutral-300 leading-relaxed">
                                    <h3 class="text-sm font-bold text-white flex items-center gap-2">
                                        <ZapIcon size=15 class="text-primary" />
                                        "Share Offline Music Using a Phone Hotspot"
                                    </h3>
                                    <div class="p-3.5 rounded-xl bg-surface-card border border-border-subtle space-y-2">
                                        <p><strong class="text-white">"1. Enable Personal Hotspot: "</strong>"Turn on Wi-Fi Hotspot on Host Device A (no mobile data needed!)."</p>
                                        <p><strong class="text-white">"2. Connect Listener Device B: "</strong>"Connect Phone B to Phone A's hotspot Wi-Fi network."</p>
                                        <p><strong class="text-white">"3. Enter Host IP: "</strong>"On Device B, open P2P & LAN Sharing and enter Host A's address (typically " <code class="text-primary">"http://192.168.43.1:8000"</code> ")."</p>
                                    </div>
                                </div>
                            }.into_any(),
                            "pc2phone" => view! {
                                <div class="space-y-4 text-xs text-neutral-300 leading-relaxed">
                                    <h3 class="text-sm font-bold text-white flex items-center gap-2">
                                        <BookOpenIcon size=15 class="text-primary" />
                                        "Stream Your PC Library to Your Android Phone"
                                    </h3>
                                    <div class="p-3.5 rounded-xl bg-surface-card border border-border-subtle space-y-2">
                                        <p><strong class="text-white">"1. Start the Rust Server on PC: "</strong>"Run " <code class="text-primary">"cargo run -p mymusic-server"</code> " on your computer."</p>
                                        <p><strong class="text-white">"2. Copy LAN Node URL: "</strong>"Open the app on your PC and check the P2P node badge in the top bar (e.g. " <code class="text-primary">"http://192.168.1.15:8000"</code> ")."</p>
                                        <p><strong class="text-white">"3. Configure Phone: "</strong>"Tap Settings (gear icon) or P2P & LAN Sharing on Android and paste your PC's LAN URL to stream FLAC/MP3 over Wi-Fi!"</p>
                                    </div>
                                </div>
                            }.into_any(),
                            "faq" => view! {
                                <div class="space-y-3 text-xs text-neutral-300">
                                    <div class="p-3.5 rounded-xl bg-surface-card border border-border-subtle">
                                        <div class="font-bold text-white mb-1">"Does P2P consume mobile internet data?"</div>
                                        <p class="text-neutral-400">"No. Audio bytes travel directly across local Wi-Fi / hotspot frames with zero internet bandwidth."</p>
                                    </div>
                                    <div class="p-3.5 rounded-xl bg-surface-card border border-border-subtle">
                                        <div class="font-bold text-white mb-1">"Can I save songs from a peer for offline listening?"</div>
                                        <p class="text-neutral-400">"Yes! When browsing a peer's manifest, tap Download to store the track permanently in local IndexedDB."</p>
                                    </div>
                                    <div class="p-3.5 rounded-xl bg-surface-card border border-border-subtle">
                                        <div class="font-bold text-white mb-1">"Connection timed out?"</div>
                                        <p class="text-neutral-400">"Ensure both devices are on the exact same Wi-Fi subnet and port 8000 is allowed by Windows Defender / firewall."</p>
                                    </div>
                                </div>
                            }.into_any(),
                            _ => {
                                let addr = local_address
                                    .map(|s| s.get())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or_else(|| "http://192.168.1.15:8000".to_string());
                                view! {
                                    <div class="space-y-4">
                                        <div class="p-3.5 rounded-xl bg-primary/10 border border-primary/20 text-xs text-neutral-200">
                                            <strong class="text-white block mb-1">"How Direct P2P Streaming Works:"</strong>
                                            "MyMusic streams lossless & compressed audio directly between peers on the same Wi-Fi or mobile hotspot using Rust Axum HTTP 206 byte-range requests. Zero accounts, zero cloud upload."
                                        </div>

                                        <div class="space-y-3">
                                            <div class="flex gap-3 p-3.5 rounded-xl bg-surface-card border border-border-subtle">
                                                <div class="w-7 h-7 rounded-full bg-primary text-black font-bold text-xs flex items-center justify-center flex-shrink-0">"1"</div>
                                                <div>
                                                    <h4 class="font-bold text-white text-sm">"Join the Same Wi-Fi or Hotspot"</h4>
                                                    <p class="text-xs text-neutral-400 mt-0.5">"Connect both devices to the same router or one device's Mobile Hotspot."</p>
                                                </div>
                                            </div>
                                            <div class="flex gap-3 p-3.5 rounded-xl bg-surface-card border border-border-subtle">
                                                <div class="w-7 h-7 rounded-full bg-primary text-black font-bold text-xs flex items-center justify-center flex-shrink-0">"2"</div>
                                                <div>
                                                    <h4 class="font-bold text-white text-sm">"Share Host LAN Address"</h4>
                                                    <p class="text-xs text-neutral-400 mt-0.5">
                                                        "Open " <strong class="text-neutral-200">"P2P & LAN Sharing"</strong> " on the host and copy its address: "
                                                        <code class="text-primary font-mono bg-neutral-900 px-1 py-0.5 rounded text-[11px]">{addr}</code>
                                                    </p>
                                                </div>
                                            </div>
                                            <div class="flex gap-3 p-3.5 rounded-xl bg-surface-card border border-border-subtle">
                                                <div class="w-7 h-7 rounded-full bg-primary text-black font-bold text-xs flex items-center justify-center flex-shrink-0">"3"</div>
                                                <div>
                                                    <h4 class="font-bold text-white text-sm">"Connect, Stream & Download"</h4>
                                                    <p class="text-xs text-neutral-400 mt-0.5">"Paste the host URL on the listener device to browse albums, play live streams, or cache tracks offline."</p>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any()
                            }
                        }}
                    </div>

                    // Footer
                    <div class="px-5 py-3 border-t border-border-subtle bg-surface/60 flex justify-end">
                        <button
                            on:click=move |_| on_close.run(())
                            class="px-5 py-2 rounded-xl bg-primary text-black font-bold text-xs hover:scale-105 active:scale-95 transition-all"
                        >
                            "Got It"
                        </button>
                    </div>
                </div>
            </div>
        </Show>
    }
}
