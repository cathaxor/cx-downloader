# CX Downloader - Windows Portable Packaging Script
# Builds standalone cx-downloader.exe + bundled yt-dlp + ready-to-load browser extensions
# (no separate Setup wizard executable and no Chrome Web Store upload required).

$ErrorActionPreference = "Stop"
$repo = (Get-Item $PSScriptRoot).Parent.FullName
$version = (Get-Content (Join-Path $repo "VERSION")).Trim()
$dist = Join-Path $repo "dist"

Write-Host "=============================================" -ForegroundColor Cyan
Write-Host "CX Downloader v$version - Portable Packaging" -ForegroundColor Cyan
Write-Host "=============================================" -ForegroundColor Cyan

# 1. Clean and create dist directory (also delete any leftover Setup binaries)
if (Test-Path $dist) {
    Get-ChildItem -Path $dist | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
} else {
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
}
Get-ChildItem -Path $repo -Filter "CXDownloader-Firefox-*.xpi" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path $repo "target\release\cx-installer.exe") -Force -ErrorAction SilentlyContinue

# 2. Build fresh release executable (cx-downloader)
$exe = Join-Path $repo "target\release\cx-downloader.exe"
Write-Host "Compiling release binary (cx-downloader)..." -ForegroundColor Yellow
cargo build --release --manifest-path (Join-Path $repo "Cargo.toml") --bin cx-downloader
if ($LASTEXITCODE -ne 0) { throw "cx-downloader build failed" }

# 3. Build Firefox XPI
Write-Host "Building Firefox XPI..." -ForegroundColor Green
$firefoxBuildScript = Join-Path $repo "browser-extension\build-firefox.ps1"
$xpiPath = Join-Path $dist "CXDownloader-Firefox-$version.xpi"
& powershell -ExecutionPolicy Bypass -File $firefoxBuildScript -Out $xpiPath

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

# Zip Chromium extension for easy sharing / backup
$chromeZip = Join-Path $dist "CXDownloader-Extension-Chrome-Edge-$version.zip"
Compress-Archive -Path (Join-Path $stageChrome "*") -DestinationPath $chromeZip -CompressionLevel Optimal
Write-Host "Created: $chromeZip" -ForegroundColor Yellow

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
# Firefox uses manifest-firefox.json renamed to manifest.json
Copy-Item (Join-Path $repo "browser-extension\manifest-firefox.json") -Destination (Join-Path $stageFirefox "manifest.json") -Force

# 6. Fetch official latest yt-dlp.exe to bundle directly inside Portable folder & ZIP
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

# 7. Create Ready-to-Run Portable Windows Desktop Bundle (zero setup needed)
Write-Host "Packaging Portable Desktop Release Archive..." -ForegroundColor Green
$stageDesktop = Join-Path $dist "CXDownloader-$version-windows-x64"
New-Item -ItemType Directory -Path $stageDesktop -Force | Out-Null

Copy-Item $exe -Destination $stageDesktop -Force
# Bundle yt-dlp.exe inside portable bin/ folder so every video site works out of the box
$stageBin = Join-Path $stageDesktop "bin"
New-Item -ItemType Directory -Path $stageBin -Force | Out-Null
Copy-Item $ytdlpExe -Destination (Join-Path $stageBin "yt-dlp.exe") -Force
Remove-Item $stagedHelpers -Recurse -Force -ErrorAction SilentlyContinue
Copy-Item (Join-Path $repo "README.md") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "RELEASE-NOTES.md") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "LICENSE") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "NOTICE.md") -Destination $stageDesktop -Force

# Include ready-to-load local extensions in the desktop bundle
Copy-Item $stageChrome -Destination (Join-Path $stageDesktop "browser-extension") -Recurse -Force
Copy-Item $stageFirefox -Destination (Join-Path $stageDesktop "browser-extension-firefox") -Recurse -Force
Copy-Item $xpiPath -Destination $stageDesktop -Force

$instructions = @"
CX Downloader v$version - Quick Start Guide
========================================

1. RUN IMMEDIATELY (NO SETUP REQUIRED):
   Double-click cx-downloader.exe directly — fully portable and self-contained.
   - Automatically registers browser integration on launch.
   - yt-dlp is pre-bundled in bin\ and FFmpeg / JS Runtime auto-install & auto-update in the background.
   - Downloads ANY file type and ANY file size with zero artificial restrictions.
   - Downloads smooth HD/4K/8K videos & audio from 1,800+ sites (YouTube, Facebook, Instagram, TikTok, X, Twitch, Vimeo, HLS/DASH, etc.).
   - BitTorrent engine (magnet links & .torrent files), Real-Debrid/AllDebrid, RSS Auto-Downloader, and Local Wi-Fi Remote Dashboard.

2. CHROME / EDGE / BRAVE / OPERA / VIVALDI EXTENSION (LOCAL — NO WEB STORE NEEDED):
   Fastest way: Open CX Downloader -> Settings -> Browser Integration -> click "Install Extension in <Your Browser>".
   Or manually:
   a. Open chrome://extensions (or edge://extensions / brave://extensions).
   b. Turn ON "Developer mode" (top-right).
   c. Drag the "browser-extension" folder onto the page (or click "Load unpacked" -> select "browser-extension").
   d. Extension ID is pinned to pgdhmfgefjnfijmlheboncdmfhcnoikk and connects automatically.

3. FIREFOX EXTENSION:
   a. Open about:debugging#/runtime/this-firefox in Firefox.
   b. Click "Load Temporary Add-on...".
   c. Select "CXDownloader-Firefox-$version.xpi" (or "browser-extension-firefox\manifest.json").
"@
$instructions | Set-Content (Join-Path $stageDesktop "HOW-TO-USE.txt") -Encoding utf8

$desktopZip = Join-Path $dist "CXDownloader-$version-windows-x64.zip"
Compress-Archive -Path (Join-Path $stageDesktop "*") -DestinationPath $desktopZip -CompressionLevel Optimal
Write-Host "Created: $desktopZip" -ForegroundColor Yellow

Write-Host "`nPortable Release Build Complete!" -ForegroundColor Cyan
Get-ChildItem -Path $dist | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
