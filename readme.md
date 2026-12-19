# MyMusic Platform (100% Pure Rust)

> Modern, self-hostable music streaming, offline player, and P2P/LAN sharing platform rebuilt end-to-end in Rust without accounts or registration walls.
>
> *Product philosophy: Spotify's usability + Apple Music's visual cleanliness + Bandcamp's artist ownership + Local-first peer freedom.*

---

## 🌟 Key Features

- **100% Pure Rust Architecture**:
  - `mymusic-core`: Shared domain models, LRC lyric parser, equalizer presets, and `lofty`-based ID3/FLAC/M4A/WAV metadata + deterministic SVG cover engine (cross-compiles to native and `wasm32-unknown-unknown`).
  - `mymusic-server`: High-performance **Axum + SQLite (`sqlx`)** backend with Argon2id + JWT auth, zero-registration `local_peer` fallback, HTTP 206 Partial Content byte-range streaming, LRCLIB lookup, and P2P LAN manifest discovery.
  - `mymusic-web`: **Leptos 0.8 CSR WebAssembly + Tailwind CSS v4** frontend running directly in browsers and inside the Android Capacitor shell (`com.mymusic.audio`).
- **Zero-Registration & Instant Playback**: No login gate required—auto-provisions a `local_peer` node immediately upon launch.
- **Offline Device Scanner (`lofty` in WASM + `rexie` IndexedDB)**:
  - Pick audio files or scan folders directly from the device, extract embedded ID3/FLAC/M4A/WAV metadata and embedded artwork (with deterministic fallback covers—never reusing the app icon).
  - Browse cleanly across **Tracks**, **Albums**, and **Artists** tabs with search and sorting.
- **Full-Screen Mobile Player & MediaSession**:
  - Floating mini-player + Spotify-style slide-up full player with Artwork / Synced Lyrics switcher, interactive timeline scrubber, Shuffle, Previous, Play/Pause, Next, 3-state Repeat (`off`, `all`, `one`), Volume, Queue Drawer, and Android lockscreen/Bluetooth `navigator.mediaSession` controls.
- **Built-in 5-Band Equalizer & Bass Booster**:
  - Web Audio API 5-band `BiquadFilterNode` graph (`60Hz`, `230Hz`, `910Hz`, `3.6kHz`, `14kHz`, `-12dB..+12dB`) + Deep Bass Boost (`0..+12dB`) + 9 presets persisted in `localStorage`.
- **Spicy Synced Lyrics & LRCLIB Auto-Search**:
  - Real-time karaoke highlighting with click-to-seek, `.lrc`/`.txt` import, inline editor, IndexedDB persistence, and 1-click LRCLIB lookup.
- **P2P & LAN Music Network**:
  - Discover and stream across peers on your Wi-Fi via `/api/v1/p2p/peer` and `/api/v1/p2p/manifest`, complete with an interactive User Manual modal.

---

## 🏗️ Workspace Layout

```
my-music/
├── Cargo.toml                      # Rust workspace & LTO size-optimized release profile
├── crates/
│   ├── mymusic-core/               # Shared DTOs, lofty metadata/cover art, LRC & EQ logic
│   ├── mymusic-server/             # Axum + SQLx (SQLite) REST/streaming/P2P backend
│   └── mymusic-web/                # Leptos 0.8 CSR WASM + Trunk + Tailwind v4 UI
├── web/
│   ├── android/                    # Capacitor Android native project (com.mymusic.audio)
│   ├── dist/                       # Built Trunk WASM + CSS distribution
│   ├── capacitor.config.json
│   └── package.json                # Minimal @capacitor/* CLI deps
├── .github/workflows/
│   ├── android-release.yml         # CI builds Rust WASM, syncs Capacitor, builds 45-55 MB APK
│   └── deploy-pages.yml            # CI deploys WASM web app to GitHub Pages
├── docker-compose.yml
└── Makefile
```

---

## 🚀 Quick Start

### Prerequisites
- Rust toolchain (`rustup target add wasm32-unknown-unknown`)
- Trunk (`cargo install trunk`)
- Node.js 20+ (only for Capacitor Android sync)

### 1. Build Web UI & Start Rust Server
```bash
# Build WASM + Tailwind production UI into web/dist
cd crates/mymusic-web
trunk build --release --dist ../../web/dist

# Run Axum backend server (serves API + web/dist SPA on http://localhost:8000)
cd ../..
cargo run --release -p mymusic-server
```

### 2. Development Mode with Live Reload
In two terminals (or `./run_dev.ps1` on Windows):
```bash
cargo run -p mymusic-server
cd crates/mymusic-web && trunk serve
```

### 3. Docker Compose
```bash
docker compose up -d --build
```
- Web Application: [http://localhost:3000](http://localhost:3000)
- API: [http://localhost:8000/health](http://localhost:8000/health)

---

## 📱 Android APK Build (`com.mymusic.audio`)

```bash
# 1. Build Rust WASM bundle into web/dist
cd crates/mymusic-web
trunk build --release --skip-version-check --dist ../../web/dist

# 2. Sync Capacitor Android shell
cd ../../web
npx cap sync android

# 3. Assemble APK or open Android Studio
npx cap open android
```

Automated GitHub Actions releases (`v2.0.0-rust`) bundle the standalone ~45–55 MB APK with V1+V2 signing.

---

## 🧪 Testing

Run all Rust core unit tests and Axum platform integration tests:

```bash
cargo test --workspace --exclude mymusic-web
```
