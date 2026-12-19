# ==============================================================================
# MyMusic - Android Production Build Script (PowerShell, 100% Pure Rust)
# ==============================================================================

Write-Host "==================================================" -ForegroundColor Cyan
Write-Host "   MyMusic - Building Rust WASM Android Bundle    " -ForegroundColor Cyan
Write-Host "==================================================" -ForegroundColor Cyan

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "[ERROR] Rust Cargo is required but not found in PATH." -ForegroundColor Red
    exit 1
}

if (-not (Get-Command trunk -ErrorAction SilentlyContinue)) {
    Write-Host "[ERROR] Trunk CLI is required. Install with: cargo install trunk" -ForegroundColor Red
    exit 1
}

Write-Host "`n[1/3] Building Rust Leptos WASM & Tailwind production bundle..." -ForegroundColor Yellow
Set-Location "$ScriptDir\crates\mymusic-web"
trunk build --release --skip-version-check --dist ..\..\web\dist
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Rust WASM compilation failed." -ForegroundColor Red
    Set-Location $ScriptDir
    exit 1
}
Remove-Item -Force -ErrorAction SilentlyContinue "$ScriptDir\web\dist\.trunk-lock"

Write-Host "`n[2/3] Synchronizing assets into Android project (Capacitor)..." -ForegroundColor Yellow
Set-Location "$ScriptDir\web"
npx cap sync android
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Capacitor sync failed." -ForegroundColor Red
    Set-Location $ScriptDir
    exit 1
}

Write-Host "`n[3/3] Checking native Android build environment..." -ForegroundColor Yellow
$Gradlew = "$ScriptDir\web\android\gradlew.bat"

if (Test-Path $Gradlew) {
    $JavaCmd = Get-Command java -ErrorAction SilentlyContinue
    if ($JavaCmd -and $env:JAVA_HOME) {
        Write-Host "Java found at: $($JavaCmd.Source). Assembling APK..." -ForegroundColor Green
        Set-Location "$ScriptDir\web\android"
        cmd /c "gradlew.bat :app:assembleRelease --no-daemon"
        if ($LASTEXITCODE -eq 0) {
            Write-Host "`nSUCCESS! Production APK built in web\android\app\build\outputs\apk\release\" -ForegroundColor Green
            Set-Location $ScriptDir
            exit 0
        } else {
            Write-Host "[INFO] Running debug assembly fallback..." -ForegroundColor Yellow
            cmd /c "gradlew.bat :app:assembleDebug --no-daemon"
        }
    }
}

Write-Host "`nAndroid project synced & ready!" -ForegroundColor Green
Write-Host "Open in Android Studio: cd web && npx cap open android" -ForegroundColor Cyan
Set-Location $ScriptDir
