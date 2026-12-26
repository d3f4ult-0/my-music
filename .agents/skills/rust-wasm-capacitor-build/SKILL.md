---
name: rust-wasm-capacitor-build
description: >-
  Build, test, bundle, and verify the MyMusic pure-Rust workspace, Leptos WASM UI,
  Capacitor Android project, and GitHub Actions APK releases. Use when running
  Rust checks/tests, building Trunk WASM assets into web/dist, syncing Android,
  modifying web/package.json, or debugging CI builds on Windows or Linux.
---

# MyMusic Rust WASM & Capacitor Android Build Runbook

## Prerequisites on Windows
- MSVC `link.exe`/`cl.exe` may not be on default `PATH`. Wrap `cargo` and `trunk` commands with Visual Studio's environment script when needed:
  ```bat
  call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" >nul
  ```
- Trunk's cached `wasm-bindgen` and `tailwindcss` binaries live under `%LOCALAPPDATA%\trunkrs\trunk\cache\`. Run pure `cargo` steps sandboxed with `--offline` first, and only run external cache binaries, `git` lock/network operations, or CI API queries outside the sandbox if blocked.

## Steps

### 1. Verify Rust Core, Server & WASM Frontend
1. Type-check the WASM frontend:
   ```powershell
   cargo check -p mymusic-web --target wasm32-unknown-unknown --offline
   ```
2. Run core unit tests and Axum platform integration tests:
   ```powershell
   cargo test --workspace --exclude mymusic-web --offline
   ```

### 2. Build Production WASM Bundle
1. Build optimized WASM + Tailwind v4 assets into `web/dist`:
   ```powershell
   cd crates\mymusic-web
   trunk build --offline --release --skip-version-check --dist ..\..\web\dist
   ```
2. Remove Trunk's temporary lock file before Capacitor copies `dist/`:
   ```powershell
   Remove-Item -Force -ErrorAction SilentlyContinue ..\..\web\dist\.trunk-lock
   ```

### 3. Sync Capacitor Android (`com.mymusic.audio`)
1. If `web/package.json` changed, refresh `web/package-lock.json` (`npm install --package-lock-only --offline`) so `npm ci` in GitHub Actions stays synchronized.
2. Confirm `web/capacitor.config.json` exists (and no `.ts` config was added), then run:
   ```powershell
   cd web
   npx cap sync android
   ```
3. Verify `web/android/app/src/main/assets/public/` contains `index.html`, the hashed `.wasm`/`.js`/`.css` files, and `public/*`.

### 4. Validate Releases & Git Hygiene
- Ensure `target/`, `.trunk-lock`, `dist/`, and local `*.db` remain excluded in `.gitignore` before committing.
- Check GitHub Actions runs (`Build & Release Android APK` and `Deploy to GitHub Pages`) and verify `MyMusic-Player.apk`, `MyMusic-release.apk`, and `MyMusic-debug.apk` appear on the target release tag.
