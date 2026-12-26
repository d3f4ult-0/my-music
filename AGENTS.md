---
description: Architectural invariants, Android APK requirements, and Leptos WASM guardrails for MyMusic.
---

# MyMusic Project Rules

Follow these project invariants for all changes in this repository:

## 1. Pure Rust Stack & Config Boundaries
- **Stack**: `mymusic-core` (shared models, `lofty` metadata/SVG cover art, LRC lyrics, EQ presets), `mymusic-server` (Axum + SQLx SQLite), and `mymusic-web` (Leptos 0.8 CSR WASM + Trunk + Tailwind CSS v4) synced into Capacitor Android (`web/android/`).
- **No TypeScript / Python reintroduction**: Never add `capacitor.config.ts` or TypeScript dependencies to `web/package.json`. Keep declarative `web/capacitor.config.json`—`@capacitor/cli` requires `typescript` at runtime if a `.ts` config exists, which breaks lean CI builds.
- **Zero-registration `local_peer` auth**: In `crates/mymusic-server/src/auth.rs`, local fallback resolution must explicitly look up/create `WHERE username = 'local_peer'` (`ADMIN`), never `ORDER BY id ASC LIMIT 1` (which picks a seeded non-admin user and triggers `403 Forbidden` on Studio/Admin endpoints).

## 2. Android APK & Packaging Constraints (`web/android/app/build.gradle`)
- Preserve `applicationId "com.mymusic.audio"`, `minSdkVersion >= 24` (required by Capacitor 8 / Cordova 14), permanent keystore `mymusic-release.keystore` with `v1SigningEnabled true` and `v2SigningEnabled true`, `minifyEnabled false`, and `shrinkResources false`.
- Always bump `versionCode` and `versionName` before shipping a new APK release so Android installs cleanly over prior builds.
- Preserve the standalone ~45–55 MB packaging in `.github/workflows/android-release.yml` (`web/android/app/src/main/assets/demo/`) unless the user explicitly asks to change APK size.

## 3. Media, Artwork & Playback Guarantees
- **Never use app icons as track covers**: Never fall back to `favicon.png`, `icon-192.png`, or `icon-512.png` for audio artwork. Use real embedded tags via `lofty` or deterministic SVG covers (`generate_album_cover_svg` / `default_cover_fallback`).
- **Playback lifecycle isolation**: Keep active audio `blob:` URL management isolated from page/component mounts and route changes so tracks do not randomly stop during navigation.
- Preserve Tracks/Albums/Artists views, auto-scan import, full/mini mobile player controls, `navigator.mediaSession`, 5-band Web Audio EQ + Bass Boost, synced LRC/LRCLIB lyrics, and P2P LAN sharing.

## 4. Leptos 0.8 & WASM Build Invariants
- Set directory-input attributes (`webkitdirectory`, `directory`) via `Effect::new` + `set_attribute` on a `NodeRef` rather than `attr:webkitdirectory=""` inside `view!` macros.
- Interact with `navigator.mediaSession` via `js_sys::Reflect` so `mymusic-web` compiles without unstable `web_sys` cfg flags.
- In root `Cargo.toml` `[profile.release]`, keep `strip = "debuginfo"` (never `strip = "symbols"`) so `wasm-bindgen` export/custom sections remain intact.
