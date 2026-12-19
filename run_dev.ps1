# Powershell Development Runner (100% Pure Rust)
Write-Host "=========================================" -ForegroundColor Cyan
Write-Host "   Starting MyMusic Platform (Rust Dev)  " -ForegroundColor Green
Write-Host "=========================================" -ForegroundColor Cyan

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

Write-Host "Starting Rust Axum Backend on http://localhost:8000..." -ForegroundColor Yellow
$backendJob = Start-Process -FilePath "cargo" -ArgumentList "run", "-p", "mymusic-server" -PassThru

Write-Host "Starting Trunk WASM Dev Server on http://localhost:5173..." -ForegroundColor Yellow
Set-Location "$ScriptDir\crates\mymusic-web"
trunk serve

if ($backendJob -and -not $backendJob.HasExited) {
    Stop-Process -Id $backendJob.Id -Force
}
Set-Location $ScriptDir
