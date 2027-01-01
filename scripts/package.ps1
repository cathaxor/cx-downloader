# CX Downloader - Windows Release Packaging Script
# Builds standalone CXDownloader-Setup.exe (with embedded app, local extension, and yt-dlp),
# plus the Portable ZIP and ready-to-load browser extensions (no Chrome Web Store upload needed).

$ErrorActionPreference = "Stop"
$repo = (Get-Item $PSScriptRoot).Parent.FullName
$version = (Get-Content (Join-Path $repo "VERSION")).Trim()
$dist = Join-Path $repo "dist"

Write-Host "=============================================" -ForegroundColor Cyan
Write-Host "CX Downloader v$version - Full Release Build" -ForegroundColor Cyan
Write-Host "=============================================" -ForegroundColor Cyan

# 1. Clean and create dist directory
if (Test-Path $dist) {
    Get-ChildItem -Path $dist | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
} else {
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
}
Get-ChildItem -Path $repo -Filter "CXDownloader-Firefox-*.xpi" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue

# 2. Build fresh release executable (cx-downloader)
$exe = Join-Path $repo "target\release\cx-downloader.exe"
$installerExe = Join-Path $repo "target\release\cx-installer.exe"
Write-Host "Compiling release binary (cx-downloader)..." -ForegroundColor Yellow
Remove-Item Env:CX_EMBED_EXE -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_EXT -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_CRX -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_XPI -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_YTDLP -ErrorAction SilentlyContinue
cargo build --release --manifest-path (Join-Path $repo "Cargo.toml") --bin cx-downloader
if ($LASTEXITCODE -ne 0) { throw "cx-downloader build failed" }

# 3. Build Firefox XPI
Write-Host "Building Firefox XPI..." -ForegroundColor Green
$firefoxBuildScript = Join-Path $repo "browser-extension\build-firefox.ps1"
$xpiPath = Join-Path $dist "CXDownloader-Firefox-$version.xpi"
& powershell -ExecutionPolicy Bypass -File $firefoxBuildScript -Out $xpiPath
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $xpiPath)) { throw "Firefox XPI build failed" }

# 4. Stage Chromium Extension (clean, without test files)
Write-Host "Staging Chromium Extension (Chrome, Edge, Brave, Opera, Vivaldi)..." -ForegroundColor Green
$stageChrome = Join-Path $dist "browser-extension"
New-Item -ItemType Directory -Path $stageChrome -Force | Out-Null

$extFiles = @(
    "background.js", "bridge.js", "browserdl.js", "content.js",
    "manifest.json", "mp4merge.js", "offscreen.html", "offscreen.js",
    "page-hook.js", "page-relay.js", "popup.html", "popup.js",
    "rank.js", "streams.js", "welcome.html", "welcome.js", "README.md"
)
foreach ($f in $extFiles) {
    $src = Join-Path $repo "browser-extension\$f"
    if (Test-Path $src) {
        Copy-Item $src -Destination $stageChrome -Force
    }
}
Copy-Item (Join-Path $repo "browser-extension\icons") -Destination $stageChrome -Recurse -Force
Copy-Item (Join-Path $repo "browser-extension\_locales") -Destination $stageChrome -Recurse -Force

# Zip Chromium extension (embedded into Setup.exe and shareable locally)
$chromeZip = Join-Path $dist "CXDownloader-Extension-Chrome-Edge-$version.zip"
Compress-Archive -Path (Join-Path $stageChrome "*") -DestinationPath $chromeZip -CompressionLevel Optimal
Write-Host "Created: $chromeZip" -ForegroundColor Yellow

# Pack drag-and-drop CRX3 (.crx) for Chrome, Edge, Brave, Opera, Vivaldi
$chromeCrx = Join-Path $dist "CXDownloader-Extension-Chrome-Edge-$version.crx"
$localKeyPath = Join-Path $env:APPDATA "cx_downloader\crx-signing.pem"
Write-Host "Packing Chromium CRX3 drag-and-drop package..." -ForegroundColor Green
if (Test-Path $localKeyPath) {
    & python (Join-Path $repo "scripts\pack_crx.py") $stageChrome $chromeCrx --key $localKeyPath
} else {
    & python (Join-Path $repo "scripts\pack_crx.py") $stageChrome $chromeCrx
}
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $chromeCrx)) { throw "CRX3 packing failed" }

# 5. Stage Firefox Extension (unpacked folder)
Write-Host "Staging Firefox Unpacked Extension..." -ForegroundColor Green
$stageFirefox = Join-Path $dist "browser-extension-firefox"
New-Item -ItemType Directory -Path $stageFirefox -Force | Out-Null
foreach ($f in @("background.js", "bridge.js", "browserdl.js", "content.js",
                 "mp4merge.js", "page-hook.js", "page-relay.js", "popup.html",
                 "popup.js", "rank.js", "streams.js", "welcome.html", "welcome.js", "README.md")) {
    $src = Join-Path $repo "browser-extension\$f"
    if (Test-Path $src) {
        Copy-Item $src -Destination $stageFirefox -Force
    }
}
Copy-Item (Join-Path $repo "browser-extension\icons") -Destination $stageFirefox -Recurse -Force
Copy-Item (Join-Path $repo "browser-extension\_locales") -Destination $stageFirefox -Recurse -Force
Copy-Item (Join-Path $repo "browser-extension\manifest-firefox.json") -Destination (Join-Path $stageFirefox "manifest.json") -Force

# Optional: Sign Firefox XPI via Mozilla AMO unlisted channel when AMO_JWT_ISSUER & AMO_JWT_SECRET are set
& python (Join-Path $repo "scripts\sign_firefox.py") $stageFirefox $xpiPath
if ($LASTEXITCODE -ne 0) { throw "Firefox AMO signing failed" }

# 6. Fetch official latest yt-dlp.exe to bundle directly inside Setup.exe & Portable ZIP
Write-Host "Fetching official latest yt-dlp.exe for offline-ready bundling..." -ForegroundColor Green
$stagedHelpers = Join-Path $dist "staged-helpers"
New-Item -ItemType Directory -Path $stagedHelpers -Force | Out-Null
$ytdlpExe = Join-Path $stagedHelpers "yt-dlp.exe"
& curl.exe -4 -fL --retry 3 --retry-delay 2 -o $ytdlpExe "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $ytdlpExe) -or (Get-Item $ytdlpExe).Length -lt 1000000) {
    throw "Failed to fetch official yt-dlp.exe for release bundling"
}
$ytdlpVer = (& $ytdlpExe --version 2>&1 | Select-Object -First 1).ToString().Trim()
Write-Host "Bundling yt-dlp.exe v$ytdlpVer ($((Get-Item $ytdlpExe).Length) bytes)" -ForegroundColor Yellow

# 7. Compile standalone GUI Setup installer (embedded cx-downloader.exe + extension + .crx + .xpi + yt-dlp.exe)
Write-Host "Compiling standalone GUI Setup (cx-installer with embedded app, extension, .crx, .xpi & yt-dlp)..." -ForegroundColor Yellow
$env:CX_EMBED_EXE = $exe
$env:CX_EMBED_EXT = $chromeZip
$env:CX_EMBED_CRX = $chromeCrx
$env:CX_EMBED_XPI = $xpiPath
$env:CX_EMBED_YTDLP = $ytdlpExe
cargo build --release --manifest-path (Join-Path $repo "Cargo.toml") --bin cx-installer
Remove-Item Env:CX_EMBED_EXE -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_EXT -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_CRX -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_XPI -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_YTDLP -ErrorAction SilentlyContinue
if ($LASTEXITCODE -ne 0) { throw "cx-installer build failed" }

$setupExe = Join-Path $dist "CXDownloader-Setup-$version.exe"
if (Test-Path $installerExe) {
    Copy-Item $installerExe -Destination $setupExe -Force
    Write-Host "Created Standalone GUI Setup: $setupExe" -ForegroundColor Yellow
}

# 8. Create Ready-to-Run Portable Windows Desktop Bundle
Write-Host "Packaging Portable Desktop Release Archive..." -ForegroundColor Green
$stageDesktop = Join-Path $dist "CXDownloader-$version-windows-x64"
New-Item -ItemType Directory -Path $stageDesktop -Force | Out-Null

Copy-Item $exe -Destination $stageDesktop -Force
$stageBin = Join-Path $stageDesktop "bin"
New-Item -ItemType Directory -Path $stageBin -Force | Out-Null
Copy-Item $ytdlpExe -Destination (Join-Path $stageBin "yt-dlp.exe") -Force
Remove-Item $stagedHelpers -Recurse -Force -ErrorAction SilentlyContinue
Copy-Item (Join-Path $repo "README.md") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "RELEASE-NOTES.md") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "LICENSE") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "NOTICE.md") -Destination $stageDesktop -Force

Copy-Item $stageChrome -Destination (Join-Path $stageDesktop "browser-extension") -Recurse -Force
Copy-Item $stageFirefox -Destination (Join-Path $stageDesktop "browser-extension-firefox") -Recurse -Force
Copy-Item $chromeCrx -Destination (Join-Path $stageDesktop "CXDownloader-Extension.crx") -Force
Copy-Item $xpiPath -Destination (Join-Path $stageDesktop "CXDownloader-Firefox.xpi") -Force

$instructions = @"
CX Downloader v$version - Quick Start Guide
========================================

1. SETUP INSTALLER:
   Run CXDownloader-Setup-$version.exe for a 1-click installation with shortcuts,
   bundled yt-dlp, automatic FFmpeg/Deno setup, and primary browser extension setup.

2. PORTABLE APP:
   Or double-click cx-downloader.exe directly — fully portable, no installation needed.
   - Downloads ANY file type and ANY file size with zero artificial limitations.
   - Downloads smooth HD/4K/8K videos & audio from 1,800+ sites (YouTube, Facebook, Instagram, TikTok, X, Twitch, Vimeo, HLS/DASH, etc.).

3. CHROME / EDGE / BRAVE / OPERA / VIVALDI EXTENSION (LOCAL — NO WEB STORE NEEDED):
   Open CX Downloader -> Settings -> Browser Integration -> click "Install Extension in <Your Browser>".
   Or open chrome://extensions -> enable Developer mode -> drag "browser-extension" folder in.
"@
$instructions | Set-Content (Join-Path $stageDesktop "HOW-TO-USE.txt") -Encoding utf8

$desktopZip = Join-Path $dist "CXDownloader-$version-windows-x64.zip"
Compress-Archive -Path (Join-Path $stageDesktop "*") -DestinationPath $desktopZip -CompressionLevel Optimal
Write-Host "Created: $desktopZip" -ForegroundColor Yellow

Write-Host "`nRelease Build Complete!" -ForegroundColor Cyan
Get-ChildItem -Path $dist | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
