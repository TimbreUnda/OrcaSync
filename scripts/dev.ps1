# Convenience wrapper: ensure frontend deps are installed, then run Tauri dev.
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
Push-Location $repo
try {
    if (-not (Test-Path "frontend/node_modules")) {
        npm --prefix frontend install
    }
    cargo tauri dev
} finally {
    Pop-Location
}
