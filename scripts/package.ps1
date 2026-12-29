# CX Downloader - Full Release Packaging Script
# Creates complete distribution zip for Windows Desktop, Chromium extension, and Firefox add-on.

$ErrorActionPreference = "Stop"
$repo = (Get-Item $PSScriptRoot).Parent.FullName
$version = (Get-Content (Join-Path $repo "VERSION")).Trim()
$dist = Join-Path $repo "dist"

Write-Host "=============================================" -ForegroundColor Cyan
Write-Host "CX Downloader v$version - Final Packaging" -ForegroundColor Cyan
Write-Host "=============================================" -ForegroundColor Cyan

# 1. Clean and create dist directory
if (Test-Path $dist) {
    Get-ChildItem -Path $dist | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
} else {
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
}

# 2. Build fresh release executable (cx-downloader)
$exe = Join-Path $repo "target\release\cx-downloader.exe"
$installerExe = Join-Path $repo "target\release\cx-installer.exe"
Write-Host "Compiling release binary (cx-downloader)..." -ForegroundColor Yellow
Remove-Item Env:CX_EMBED_EXE -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_EXT -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_YTDLP -ErrorAction SilentlyContinue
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

# Zip Chromium extension (ready for Chrome Web Store, manual sharing, and embedding into installer)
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

# 5b. Fetch official latest yt-dlp.exe to bundle directly inside Setup & Portable ZIP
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

# 6. Compile standalone GUI installer (cx-installer with embedded app + extension + yt-dlp payloads)
Write-Host "Compiling standalone GUI installer (cx-installer with embedded app, extension & yt-dlp payloads)..." -ForegroundColor Yellow
$env:CX_EMBED_EXE = $exe
$env:CX_EMBED_EXT = $chromeZip
$env:CX_EMBED_YTDLP = $ytdlpExe
cargo build --release --manifest-path (Join-Path $repo "Cargo.toml") --bin cx-installer
Remove-Item Env:CX_EMBED_EXE -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_EXT -ErrorAction SilentlyContinue
Remove-Item Env:CX_EMBED_YTDLP -ErrorAction SilentlyContinue
if ($LASTEXITCODE -ne 0) { throw "cx-installer build failed" }

# Copy Standalone GUI Installer to dist
$setupExe = Join-Path $dist "CXDownloader-Setup-$version.exe"
if (Test-Path $installerExe) {
    Copy-Item $installerExe -Destination $setupExe -Force
    Write-Host "Created Standalone GUI Setup: $setupExe" -ForegroundColor Yellow
}

# 7. Create Full Windows Desktop Release Bundle
Write-Host "Packaging Desktop Release Archive..." -ForegroundColor Green
$stageDesktop = Join-Path $dist "CXDownloader-$version-windows-x64"
New-Item -ItemType Directory -Path $stageDesktop -Force | Out-Null

Copy-Item $exe -Destination $stageDesktop -Force
if (Test-Path $installerExe) {
    Copy-Item $installerExe -Destination (Join-Path $stageDesktop "cx-installer.exe") -Force
}
# Bundle yt-dlp.exe inside portable bin/ folder so portable ZIP works out of the box
$stageBin = Join-Path $stageDesktop "bin"
New-Item -ItemType Directory -Path $stageBin -Force | Out-Null
Copy-Item $ytdlpExe -Destination (Join-Path $stageBin "yt-dlp.exe") -Force
Remove-Item $stagedHelpers -Recurse -Force -ErrorAction SilentlyContinue
Copy-Item (Join-Path $repo "README.md") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "RELEASE-NOTES.md") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "LICENSE") -Destination $stageDesktop -Force
Copy-Item (Join-Path $repo "NOTICE.md") -Destination $stageDesktop -Force

# Include ready-to-load extensions in the desktop bundle
Copy-Item $stageChrome -Destination (Join-Path $stageDesktop "browser-extension") -Recurse -Force
Copy-Item $stageFirefox -Destination (Join-Path $stageDesktop "browser-extension-firefox") -Recurse -Force
Copy-Item $xpiPath -Destination $stageDesktop -Force

# Create instructions file in the bundle
$instructions = @"
CX Downloader v$version - Quick Start Guide
========================================

0. GRAPHICAL INSTALLER:
   Run CXDownloader-Setup-$version.exe (or cx-installer.exe) for a seamless 1-click
   setup wizard that creates shortcuts and configures browser integration.

1. PORTABLE DESKTOP APP:
   Double-click cx-downloader.exe to run the download manager anywhere.
   - Fully portable: no installation needed.
   - 30+ Video & Audio platforms (YouTube, Reels, TikTok, Twitter/X, Bilibili, etc.).
   - BitTorrent engine supporting magnet links and .torrent files.
   - Real-Debrid and AllDebrid hoster unrestrictor integration.
   - Multi-threaded segmented download acceleration (up to 32 connections).
   - Local Wi-Fi Remote Web Dashboard to control downloads from phone.
   - Dark monochrome glassmorphic UI.
   - Automatically registers browser integration on launch.

2. CHROME / EDGE / BRAVE / OPERA / VIVALDI EXTENSION:
   a. Open your browser's extensions page:
      - Chrome: chrome://extensions
      - Edge:   edge://extensions
      - Brave:  brave://extensions
   b. Turn ON "Developer mode" (toggle in top-right corner).
   c. Click "Load unpacked" (button in top-left).
   d. Select the "browser-extension" folder included in this bundle.
   e. The extension is now loaded with ID: pgdhmfgefjnfijmlheboncdmfhcnoikk.
   f. Pin the extension to your toolbar. It will show "App connected".

3. FIREFOX EXTENSION:
   a. Open about:debugging#/runtime/this-firefox in Firefox.
   b. Click "Load Temporary Add-on...".
   c. Select "CXDownloader-Firefox-$version.xpi" (or "browser-extension-firefox\manifest.json").
   d. The extension is active and connected.

4. SHARING / PUBLISHING:
   - Share "CXDownloader-$version-windows-x64.zip" with any Windows user.
   - Share "CXDownloader-Extension-Chrome-Edge-$version.zip" for Chrome Web Store.
   - Share "CXDownloader-Firefox-$version.xpi" for Firefox Add-ons (AMO).
"@
$instructions | Set-Content (Join-Path $stageDesktop "HOW-TO-USE.txt") -Encoding utf8

$desktopZip = Join-Path $dist "CXDownloader-$version-windows-x64.zip"
Compress-Archive -Path (Join-Path $stageDesktop "*") -DestinationPath $desktopZip -CompressionLevel Optimal
Write-Host "Created: $desktopZip" -ForegroundColor Yellow

# Copy root convenience artifacts
Copy-Item $xpiPath -Destination (Join-Path $repo "CXDownloader-Firefox-$version.xpi") -Force

Write-Host "`nRelease Build Complete!" -ForegroundColor Cyan
Get-ChildItem -Path $dist | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
