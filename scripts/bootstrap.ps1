# OrcaSync bootstrap (Windows). Run from an elevated PowerShell.
$ErrorActionPreference = "Stop"

function Install-WingetPackage($id) {
    Write-Host "Installing $id ..." -ForegroundColor Cyan
    winget install --id $id --silent --accept-source-agreements --accept-package-agreements
}

Install-WingetPackage "Rustlang.Rustup"
Install-WingetPackage "OpenJS.NodeJS.LTS"
Install-WingetPackage "Microsoft.EdgeWebView2Runtime"
Install-WingetPackage "Microsoft.VisualStudio.2022.BuildTools"

Write-Host "Open a new shell, then run: rustup default stable; cargo install tauri-cli --version `"^2.0`"" -ForegroundColor Yellow
