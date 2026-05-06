Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = 'Stop'

$out = Join-Path $PSScriptRoot '..\src-tauri\icons'
$out = (Resolve-Path $out).Path

function New-OrcaPng([int]$size, [string]$path) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g   = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $bg = [System.Drawing.Color]::FromArgb(255, 30, 90, 140)
    $g.Clear($bg)
    $fg = [System.Drawing.Color]::FromArgb(255, 240, 240, 240)
    $brush = New-Object System.Drawing.SolidBrush($fg)
    $font = New-Object System.Drawing.Font('Segoe UI', [int]($size * 0.5), [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $sf = New-Object System.Drawing.StringFormat
    $sf.Alignment = 'Center'; $sf.LineAlignment = 'Center'
    $g.DrawString('O', $font, $brush, [System.Drawing.RectangleF]::FromLTRB(0,0,$size,$size), $sf)
    $g.Dispose(); $font.Dispose(); $brush.Dispose()
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

function New-OrcaIco([int]$size, [string]$path) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g   = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::FromArgb(255, 30, 90, 140))
    $g.Dispose()
    $hIcon = $bmp.GetHicon()
    $icon  = [System.Drawing.Icon]::FromHandle($hIcon)
    $fs    = [System.IO.File]::Open($path, 'Create')
    try { $icon.Save($fs) } finally { $fs.Close() }
    $bmp.Dispose()
}

New-OrcaPng 32  (Join-Path $out '32x32.png')
New-OrcaPng 128 (Join-Path $out '128x128.png')
New-OrcaPng 256 (Join-Path $out '128x128@2x.png')
New-OrcaPng 512 (Join-Path $out 'icon.png')
New-OrcaIco 256 (Join-Path $out 'icon.ico')

# Placeholder icns: copy the 512 png renamed; tauri only requires it exist on macOS bundle.
Copy-Item -Force (Join-Path $out 'icon.png') (Join-Path $out 'icon.icns')

Write-Host "Wrote placeholder icons to $out" -ForegroundColor Green
