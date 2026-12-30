# Build a Chrome Web Store-ready package + official store listing graphics
# Usage: powershell -ExecutionPolicy Bypass -File scripts\build-cws.ps1

$ErrorActionPreference = "Stop"
$repo = (Get-Item $PSScriptRoot).Parent.FullName
$version = (Get-Content (Join-Path $repo "VERSION")).Trim()
$outRoot = Join-Path $repo "dist\chrome-web-store"
$stage = Join-Path $outRoot "stage"

Write-Host "=====================================================" -ForegroundColor Cyan
Write-Host "CX Downloader v$version — Chrome Web Store Packager" -ForegroundColor Cyan
Write-Host "=====================================================" -ForegroundColor Cyan

if (Test-Path $outRoot) { Remove-Item $outRoot -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

# 1. Copy runtime-only extension files (NO tests, NO README, NO Firefox manifest)
$runtimeFiles = @(
    "background.js", "bridge.js", "browserdl.js", "content.js",
    "mp4merge.js", "offscreen.html", "offscreen.js",
    "page-hook.js", "page-relay.js", "popup.html", "popup.js",
    "rank.js", "streams.js", "welcome.html", "welcome.js"
)
foreach ($f in $runtimeFiles) {
    Copy-Item (Join-Path $repo "browser-extension\$f") -Destination (Join-Path $stage $f) -Force
}
Copy-Item (Join-Path $repo "browser-extension\icons") -Destination (Join-Path $stage "icons") -Recurse -Force
Copy-Item (Join-Path $repo "browser-extension\_locales") -Destination (Join-Path $stage "_locales") -Recurse -Force

# 2. Enable CWS_RESTRICTED mode in background.js, content.js, popup.js (YouTube policy compliance)
foreach ($f in @("background.js", "content.js", "popup.js")) {
    $p = Join-Path $stage $f
    $txt = [System.IO.File]::ReadAllText($p)
    if ($txt -notmatch "const CWS_RESTRICTED = false;") {
        throw "Missing CWS_RESTRICTED marker in $f"
    }
    $txt = $txt.Replace("const CWS_RESTRICTED = false;", "const CWS_RESTRICTED = true;")
    [System.IO.File]::WriteAllText($p, $txt, [System.Text.UTF8Encoding]::new($false))
}

# 3. Transform manifest.json for Chrome Web Store:
#    - Remove "key" (CWS rejects uploads with "key")
#    - Add homepage_url
#    - Add YouTube exclude_matches to all content_scripts
#    - Verify NO "proxy" permission and "downloads.ui" only in optional_permissions
$manifestPath = Join-Path $repo "browser-extension\manifest.json"
$m = Get-Content $manifestPath -Raw | ConvertFrom-Json
$m.PSObject.Properties.Remove("key")
$m | Add-Member -NotePropertyName "homepage_url" -NotePropertyValue "https://github.com/cathaxor/cx-downloader" -Force

if ($m.permissions -contains "proxy") { throw "CWS manifest must not include proxy permission!" }
if ($m.permissions -contains "downloads.ui") { throw "CWS manifest must keep downloads.ui in optional_permissions!" }

$ytExcludes = @(
    "*://*.youtube.com/*",
    "*://youtube.com/*",
    "*://youtu.be/*",
    "*://*.youtu.be/*",
    "*://*.youtube-nocookie.com/*"
)
foreach ($cs in $m.content_scripts) {
    $cs | Add-Member -NotePropertyName "exclude_matches" -NotePropertyValue $ytExcludes -Force
}

$cwsManifestJson = $m | ConvertTo-Json -Depth 12
[System.IO.File]::WriteAllText((Join-Path $stage "manifest.json"), $cwsManifestJson, [System.Text.UTF8Encoding]::new($false))

# 4. Create ZIP with forward slashes (strictly compatible with CWS validator)
$zipPath = Join-Path $outRoot "CXDownloader-ChromeWebStore-$version.zip"
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$fs = [System.IO.File]::Create($zipPath)
$archive = New-Object System.IO.Compression.ZipArchive($fs, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    $baseLen = $stage.Length + 1
    Get-ChildItem -Path $stage -Recurse -File | ForEach-Object {
        $rel = $_.FullName.Substring($baseLen).Replace('\', '/')
        $entry = $archive.CreateEntry($rel, [System.IO.Compression.CompressionLevel]::Optimal)
        $es = $entry.Open()
        $inStream = [System.IO.File]::OpenRead($_.FullName)
        try { $inStream.CopyTo($es) } finally { $inStream.Dispose(); $es.Dispose() }
    }
} finally {
    $archive.Dispose()
    $fs.Dispose()
}
Remove-Item $stage -Recurse -Force
Write-Host "Created CWS ZIP: $zipPath ($((Get-Item $zipPath).Length) bytes)" -ForegroundColor Green

# 5. Generate exact Chrome Web Store graphics (24-bit RGB PNGs for promo/screenshots, 128x128 padded icon)
Add-Type -AssemblyName System.Drawing

function New-RoundedRectPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $path.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $path.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function Draw-FluentCanvas([int]$w, [int]$h) {
    # 24-bit RGB bitmap (Format24bppRgb = NO alpha channel, required by CWS screenshots & promo tiles)
    $bmp = New-Object System.Drawing.Bitmap($w, $h, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic

    $bgBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.Point(0, 0)),
        (New-Object System.Drawing.Point($w, $h)),
        [System.Drawing.Color]::FromArgb(13, 17, 23),
        [System.Drawing.Color]::FromArgb(17, 24, 39)
    )
    $g.FillRectangle($bgBrush, 0, 0, $w, $h)
    $bgBrush.Dispose()

    # Subtle electric blue radial accent glow in top-right
    $gp = New-Object System.Drawing.Drawing2D.GraphicsPath
    $gp.AddEllipse([int]($w * 0.45), [int](-$h * 0.35), [int]($w * 0.9), [int]($h * 1.1))
    $pgb = New-Object System.Drawing.Drawing2D.PathGradientBrush($gp)
    $pgb.CenterColor = [System.Drawing.Color]::FromArgb(46, 37, 99, 235)
    $pgb.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 13, 17, 23))
    $g.FillPath($pgb, $gp)
    $pgb.Dispose(); $gp.Dispose()

    return @{ bmp = $bmp; g = $g }
}

$iconSrcPath = Join-Path $repo "browser-extension\icons\icon.png"
$iconSrc = [System.Drawing.Image]::FromFile($iconSrcPath)

# 5a. Store Icon 128x128 (96x96 centered inside 16px transparent padding per CWS guidelines)
$icon128 = New-Object System.Drawing.Bitmap(128, 128, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$gIcon = [System.Drawing.Graphics]::FromImage($icon128)
$gIcon.Clear([System.Drawing.Color]::Transparent)
$gIcon.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$gIcon.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$gIcon.DrawImage($iconSrc, 16, 16, 96, 96)
$gIcon.Dispose()
$icon128.Save((Join-Path $outRoot "store-icon-128.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$icon128.Dispose()

# Helper colors & fonts
$colWhite = [System.Drawing.Color]::FromArgb(248, 250, 252)
$colSub = [System.Drawing.Color]::FromArgb(148, 163, 184)
$colBlue = [System.Drawing.Color]::FromArgb(37, 99, 235)
$colCyan = [System.Drawing.Color]::FromArgb(56, 189, 248)
$colGreen = [System.Drawing.Color]::FromArgb(52, 211, 153)
$colCard = [System.Drawing.Color]::FromArgb(20, 27, 40)
$colBorder = [System.Drawing.Color]::FromArgb(39, 52, 75)

# 5b. Small Promo Tile 440x280
$c = Draw-FluentCanvas 440 280
$g = $c.g
$g.DrawImage($iconSrc, 34, 42, 64, 64)
$fTitle = New-Object System.Drawing.Font("Segoe UI", 22, [System.Drawing.FontStyle]::Bold)
$fSub = New-Object System.Drawing.Font("Segoe UI", 11.5, [System.Drawing.FontStyle]::Regular)
$fBadge = New-Object System.Drawing.Font("Segoe UI", 9.5, [System.Drawing.FontStyle]::Bold)
$bWhite = New-Object System.Drawing.SolidBrush($colWhite)
$bSub = New-Object System.Drawing.SolidBrush($colSub)
$bCyan = New-Object System.Drawing.SolidBrush($colCyan)
$bBlue = New-Object System.Drawing.SolidBrush($colBlue)
$bCard = New-Object System.Drawing.SolidBrush($colCard)
$pBorder = New-Object System.Drawing.Pen($colBorder, 1.2)
$g.DrawString("CX Downloader", $fTitle, $bWhite, 112, 46)
$g.DrawString("Browser Companion Extension", $fSub, $bCyan, 114, 82)
$g.DrawString("32x Parallel Acceleration · Batch Links · VPN Safe", $fSub, $bSub, 34, 134)
$pill = New-RoundedRectPath 34 184 182 36 7
$g.FillPath($bBlue, $pill)
$g.DrawString("Fast & Privacy-First", $fBadge, $bWhite, 56, 194)
$pill.Dispose()
$pill2 = New-RoundedRectPath 228 184 176 36 7
$g.FillPath($bCard, $pill2); $g.DrawPath($pBorder, $pill2)
$g.DrawString("Zero VPN Conflicts", $fBadge, $bCyan, 250, 194)
$pill2.Dispose()
$g.Dispose()
$c.bmp.Save((Join-Path $outRoot "promo-small-440x280.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$c.bmp.Dispose()

# 5c. Marquee Promo Tile 1400x560
$c = Draw-FluentCanvas 1400 560
$g = $c.g
$g.DrawImage($iconSrc, 84, 112, 96, 96)
$fHero = New-Object System.Drawing.Font("Segoe UI", 42, [System.Drawing.FontStyle]::Bold)
$fHeroSub = New-Object System.Drawing.Font("Segoe UI", 18, [System.Drawing.FontStyle]::Regular)
$fCardT = New-Object System.Drawing.Font("Segoe UI", 15, [System.Drawing.FontStyle]::Bold)
$fCardS = New-Object System.Drawing.Font("Segoe UI", 12, [System.Drawing.FontStyle]::Regular)
$g.DrawString("Send to CX Downloader", $fHero, $bWhite, 204, 108)
$g.DrawString("High-speed multi-connection download handoff, batch link grabbing & browser fallback.", $fHeroSub, $bSub, 206, 180)
$cards = @(
    @("32x Segmented Speed", "Instant pause, resume & work-stealing acceleration"),
    @("Zero VPN Conflicts", "No proxy permission — works alongside every VPN"),
    @("100% Local & Private", "Open source, zero telemetry, zero remote servers")
)
for ($i = 0; $i -lt 3; $i++) {
    $x = 84 + $i * 416
    $rect = New-RoundedRectPath $x 296 392 156 12
    $g.FillPath($bCard, $rect); $g.DrawPath($pBorder, $rect); $rect.Dispose()
    $g.DrawString($cards[$i][0], $fCardT, $bCyan, ($x + 26), 330)
    $g.DrawString($cards[$i][1], $fCardS, $bSub, (New-Object System.Drawing.RectangleF(($x + 26), 368, 340, 70)))
}
$g.Dispose()
$c.bmp.Save((Join-Path $outRoot "promo-marquee-1400x560.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$c.bmp.Dispose()

# 5d. Three 1280x800 Screenshots (24-bit RGB PNG, NO alpha)
function Save-StoreScreenshot([string]$fileName, [string]$eyebrow, [string]$headline, [string]$subtext, [string[]]$bullets, [string]$badgeRight, [string[]]$rows) {
    $c = Draw-FluentCanvas 1280 800
    $g = $c.g
    $fEye = New-Object System.Drawing.Font("Segoe UI", 12, [System.Drawing.FontStyle]::Bold)
    $fH1 = New-Object System.Drawing.Font("Segoe UI", 34, [System.Drawing.FontStyle]::Bold)
    $fBody = New-Object System.Drawing.Font("Segoe UI", 14.5, [System.Drawing.FontStyle]::Regular)
    $fBullet = New-Object System.Drawing.Font("Segoe UI", 13.5, [System.Drawing.FontStyle]::Regular)
    $fWin = New-Object System.Drawing.Font("Segoe UI", 13, [System.Drawing.FontStyle]::Bold)
    $fRow = New-Object System.Drawing.Font("Segoe UI", 12, [System.Drawing.FontStyle]::Regular)
    $bGreen = New-Object System.Drawing.SolidBrush($colGreen)
    $bTrack = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(30, 41, 59))

    # Left column: brand + value prop
    $g.DrawImage($iconSrc, 64, 62, 54, 54)
    $g.DrawString($eyebrow.ToUpper(), $fEye, $bCyan, 134, 70)
    $g.DrawString("Send to CX Downloader", $fWin, $bSub, 134, 92)
    $g.DrawString($headline, $fH1, $bWhite, (New-Object System.Drawing.RectangleF(64, 152, 500, 140)))
    $g.DrawString($subtext, $fBody, $bSub, (New-Object System.Drawing.RectangleF(64, 296, 490, 126)))

    $y = 438
    foreach ($b in $bullets) {
        $dot = New-RoundedRectPath 64 ($y + 7) 10 10 5
        $g.FillPath($bGreen, $dot); $dot.Dispose()
        $g.DrawString($b, $fBullet, $bWhite, (New-Object System.Drawing.RectangleF(88, $y, 460, 46)))
        $y += 58
    }

    # Right column: clean Fluent UI mockup window
    $win = New-RoundedRectPath 600 94 616 550 14
    $g.FillPath($bCard, $win); $g.DrawPath($pBorder, $win); $win.Dispose()
    $g.DrawLine($pBorder, 600, 156, 1216, 156)
    $g.DrawImage($iconSrc, 626, 110, 30, 30)
    $g.DrawString("CX Downloader Extension", $fWin, $bWhite, 668, 114)
    $pill = New-RoundedRectPath 1018 110 174 30 6
    $g.FillPath($bBlue, $pill); $pill.Dispose()
    $g.DrawString($badgeRight, $fBadge, $bWhite, 1036, 117)

    $ry = 182
    $idx = 0
    foreach ($r in $rows) {
        $parts = $r.Split("|")
        $cardR = New-RoundedRectPath 626 $ry 564 92 10
        $bInner = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(14, 19, 28))
        $g.FillPath($bInner, $cardR); $g.DrawPath($pBorder, $cardR); $cardR.Dispose(); $bInner.Dispose()
        $g.DrawString($parts[0], $fWin, $bWhite, 646, ($ry + 16))
        $g.DrawString($parts[1], $fRow, $bSub, 646, ($ry + 42))
        $g.DrawString($parts[2], $fBadge, $bCyan, 1068, ($ry + 18))
        # Progress bar
        $track = New-RoundedRectPath 646 ($ry + 70) 524 7 3
        $g.FillPath($bTrack, $track); $track.Dispose()
        $pct = [int]$parts[3]
        if ($pct -gt 0) {
            $fillW = [int](524 * $pct / 100)
            $barBrush = if ($pct -ge 100) { $bGreen } else { $bBlue }
            $fill = New-RoundedRectPath 646 ($ry + 70) $fillW 7 3
            $g.FillPath($barBrush, $fill); $fill.Dispose()
        }
        $ry += 108
        $idx++
    }

    $bGreen.Dispose(); $bTrack.Dispose()
    $fEye.Dispose(); $fH1.Dispose(); $fBody.Dispose(); $fBullet.Dispose(); $fWin.Dispose(); $fRow.Dispose()
    $g.Dispose()
    $c.bmp.Save((Join-Path $outRoot $fileName), [System.Drawing.Imaging.ImageFormat]::Png)
    $c.bmp.Dispose()
}

Save-StoreScreenshot "screenshot-1-manager-1280x800.png" `
    "Desktop Companion" `
    "Accelerate Every Browser Download" `
    "Automatically hand off downloads from Chrome to CX Downloader Desktop with up to 32 parallel connections, pause/resume recovery, and checksum verification." `
    @(
        "Instant automatic capture with 1-key Alt bypass",
        "Seamless resume in Chrome if desktop app is closed",
        "Batch grab all links on any page via right-click",
        "Supports large archives, ISOs, docs & media streams"
    ) `
    "● App Connected" `
    @(
        "ubuntu-24.04-desktop-amd64.iso|5.8 GB · 32 connections · 42.6 MB/s|78% Active|78",
        "blender-4.2.0-windows-x64.zip|365 MB · SHA-256 verified|Finished|100",
        "design-assets-pack-v3.7z|1.24 GB · Dynamic work stealing|46% Active|46",
        "release-sdk-bundle.tar.gz|612 MB · Resumable transfer|92% Active|92"
    )

Save-StoreScreenshot "screenshot-2-extension-1280x800.png" `
    "Clean Fluent Popup" `
    "Smart Detection & Flexible Controls" `
    "Inspect downloadable media and files on the active tab, filter by size or domain, and control auto-capture in one click — in both Dark and Light themes." `
    @(
        "One-click Auto-Capture & Detection toggles",
        "Minimum size filter & per-site exclusion rules",
        "Built-in browser download fallback tab",
        "Follows your Dark / Light / System theme"
    ) `
    "Dark & Light UI" `
    @(
        "Capture Browser Downloads|Automatically hand off downloads to CX Downloader|ON|100",
        "Batch Link Grabber|Right-click any page to pick & queue multiple files|Ready|100",
        "Smart Size & Host Filters|Skip tiny files and exclude selected websites|100 KB min|100",
        "Browser-Only Fallback|Keep downloading even when desktop app is closed|Enabled|100"
    )

Save-StoreScreenshot "screenshot-3-privacy-vpn-safe-1280x800.png" `
    "Zero-Conflict Architecture" `
    "Built to Work Alongside Every VPN" `
    "Engineered with minimal permissions so it never interferes with VPN extensions, ad blockers, or other browser tools — with 100% local privacy." `
    @(
        "No proxy permission — 0% conflict with VPN extensions",
        "Opt-in download bubble control (never hijacks UI)",
        "Ignores downloads & traffic from other extensions",
        "100% local: zero telemetry, zero remote servers"
    ) `
    "Privacy Verified" `
    @(
        "VPN Compatibility Check|No proxy permission requested in manifest|100% Safe|100",
        "Extension Isolation|Other extensions' downloads & requests untouched|Isolated|100",
        "Local Native Messaging|Direct Chrome-to-Desktop transfer on your PC|Local Only|100",
        "Open-Source Transparency|Full source & privacy policy published on GitHub|MIT License|100"
    )

$iconSrc.Dispose()
$fTitle.Dispose(); $fSub.Dispose(); $fBadge.Dispose(); $fHero.Dispose(); $fHeroSub.Dispose(); $fCardT.Dispose(); $fCardS.Dispose()
$bWhite.Dispose(); $bSub.Dispose(); $bCyan.Dispose(); $bBlue.Dispose(); $bCard.Dispose(); $pBorder.Dispose()

Write-Host "`nChrome Web Store Kit Ready in: $outRoot" -ForegroundColor Cyan
Get-ChildItem $outRoot | Select-Object Name, Length | Format-Table -AutoSize
