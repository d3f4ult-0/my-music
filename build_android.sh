#!/usr/bin/env bash
# ==============================================================================
# MyMusic - Android Production Build Script (Bash, 100% Pure Rust)
# ==============================================================================

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

echo "=================================================="
echo "   MyMusic - Building Rust WASM Android Bundle    "
echo "=================================================="

echo -e "\n[1/3] Building Rust Leptos WASM & Tailwind bundle..."
cd "$SCRIPT_DIR/crates/mymusic-web"
trunk build --release --skip-version-check --dist ../../web/dist
rm -f "$SCRIPT_DIR/web/dist/.trunk-lock"

echo -e "\n[2/3] Synchronizing assets into Android project (Capacitor)..."
cd "$SCRIPT_DIR/web"
npx cap sync android

echo -e "\n[3/3] Checking native Android build environment..."
cd "$SCRIPT_DIR/web/android"
if [ -f "./gradlew" ] && command -v java >/dev/null 2>&1; then
    chmod +x ./gradlew
    echo "Compiling Android APK..."
    ./gradlew :app:assembleRelease --no-daemon || ./gradlew :app:assembleDebug --no-daemon
    echo -e "\nNative build complete. APKs located in web/android/app/build/outputs/apk/"
else
    echo -e "\nAndroid project is completely synced and ready."
    echo "To open in Android Studio: cd web && npx cap open android"
fi
