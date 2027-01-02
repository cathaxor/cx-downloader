<div align="center">

<img src="assets/icon.png" alt="CX Downloader — Free IDM Alternative and Master Download Manager Logo" width="108">

# CX Downloader — Free IDM Alternative & Master Download Manager

**A fast, free, open-source Internet Download Manager (IDM) alternative for Windows, macOS, and Linux — built in Rust with a 64× multi-connection accelerator, 8K/4K YouTube & Instagram Reels video downloader, native BitTorrent client, universal VPN/SOCKS5 proxy tunnel support, and a zero-conflict browser extension.**

<p>
  <a href="https://github.com/cathaxor/cx-downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/cathaxor/cx-downloader?label=Latest%20Release&style=for-the-badge&color=2563eb" alt="CX Downloader Latest Release">
  </a>
  <a href="https://github.com/cathaxor/cx-downloader/releases">
    <img src="https://img.shields.io/github/downloads/cathaxor/cx-downloader/total?style=for-the-badge&color=16a34a" alt="CX Downloader Total Downloads">
  </a>
  <a href="https://github.com/cathaxor/cx-downloader/stargazers">
    <img src="https://img.shields.io/github/stars/cathaxor/cx-downloader?style=for-the-badge&color=eab308" alt="GitHub Stars">
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT%20(100%25%20Free)-0891b2?style=for-the-badge" alt="MIT License Free Forever">
  </a>
  <img src="https://img.shields.io/badge/Built%20with-Rust-ea580c?style=for-the-badge&logo=rust&logoColor=white" alt="Built with Rust">
  <img src="https://img.shields.io/badge/Ads%20%26%20Telemetry-None-0f172a?style=for-the-badge" alt="Zero Ads and Zero Telemetry">
</p>

<p>
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-Setup-2.0.1.exe">
    <img src="https://img.shields.io/badge/Download-Windows%20Setup%20(.exe)-0284c7?style=for-the-badge&logo=windows&logoColor=white" alt="Download CX Downloader Windows Setup EXE">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-2.0.1-windows-x64.zip">
    <img src="https://img.shields.io/badge/Windows-Portable%20(.zip)-334155?style=for-the-badge&logo=windows&logoColor=white" alt="Download CX Downloader Windows Portable ZIP">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-2.0.1-macos-Universal.zip">
    <img src="https://img.shields.io/badge/Download-macOS%20Universal-111827?style=for-the-badge&logo=apple&logoColor=white" alt="Download CX Downloader for macOS">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/tag/v2.0.1">
    <img src="https://img.shields.io/badge/Download-Linux%20(DEB%2FRPM%2FAppImage)-d97706?style=for-the-badge&logo=linux&logoColor=white" alt="Download CX Downloader for Linux">
  </a>
</p>

<p>
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-Extension-Chrome-Edge-2.0.1.crx">
    <img src="https://img.shields.io/badge/Extension%20(.crx)-Chrome%20%7C%20Edge%20%7C%20Brave%20%7C%20Opera-2563eb?style=flat-square&logo=googlechrome&logoColor=white" alt="Download Chrome Edge Brave CRX3 Browser Extension">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-Firefox-2.0.1.xpi">
    <img src="https://img.shields.io/badge/Extension%20(.xpi)-Firefox-ea580c?style=flat-square&logo=firefoxbrowser&logoColor=white" alt="Download Firefox XPI Browser Extension">
  </a>
  &nbsp;
  <a href="https://cathaxor.github.io/cx-downloader/">
    <img src="https://img.shields.io/badge/Official%20Website-cathaxor.github.io-10b981?style=flat-square&logo=googlechrome&logoColor=white" alt="CX Downloader Official Website">
  </a>
</p>

<sub>
  <a href="#-why-cx-downloader">Highlights</a> ·
  <a href="#-cx-downloader-vs-idm-internet-download-manager">Compare with IDM</a> ·
  <a href="#-whats-new-in-v201">What's New</a> ·
  <a href="#-vpn-socks5--tunnel-support">VPN &amp; SOCKS5</a> ·
  <a href="#-screenshots">Screenshots</a> ·
  <a href="#-install--setup">Download &amp; Install</a> ·
  <a href="#-browser-extension">Browser Extension</a> ·
  <a href="#-frequently-asked-questions-faq">FAQ</a> ·
  <a href="#-build-from-source">Build</a>
</sub>

<br><br>

<img src="docs/screenshot-main-window.png" alt="CX Downloader — Free IDM Alternative and Master Download Manager main desktop window showing high-speed multi-connection downloads" width="94%">

</div>

---

## ⚡ Why CX Downloader?

Looking for a **free Internet Download Manager (IDM) alternative**, a modern **Master Download Manager for Windows 11/10**, or an all-in-one **PC download accelerator** without licenses, trials, popups, or bloat? **CX Downloader** combines IDM's iconic speed and workflow with a native Rust engine, built-in media & torrent support, and universal VPN/SOCKS5 routing.

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🚀 64× Multi-Connection Download Accelerator</h3>
      Up to <b>64 parallel connections</b> per file with dynamic work stealing, up to <b>64 simultaneous queue downloads</b>, crash-safe resume journals, mirror rotation, speed limiter, scheduler, and cross-host CDN redirect recovery — with <b>zero artificial file size or format limits</b>.
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Universal 8K / 4K Video, Playlists &amp; IG Reels</h3>
      Ships with <b>bundled <code>yt-dlp</code></b> and auto-manages <b>FFmpeg</b> + <b>Deno JS runtime</b> for 1,800+ video &amp; audio sites: <b>YouTube (4K/8K, Shorts, Playlists)</b>, <b>Instagram Multiple Reels</b>, Facebook, TikTok, X/Twitter, Reddit, Vimeo, Twitch, Bilibili, SoundCloud, HLS/DASH &amp; subtitles.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🌐 Universal VPN, SOCKS5 &amp; Tunnel Support</h3>
      Auto-connects live to <b>Windows System Proxy</b>, <b>VPN TUN adapters</b> (WireGuard, OpenVPN, Cloudflare WARP, ProtonVPN, NordLynx, Tailscale), and <b>local SOCKS5 tunnels</b> (<b>v2rayN, Clash/Mihomo, Sing-box, Shadowsocks, NekoBox, Hiddify, Tor, SSH <code>-D</code></b>) across HTTP, <code>yt-dlp</code>, FTP, and BitTorrent.
    </td>
    <td width="50%" valign="top">
      <h3>🧩 Zero-Conflict Chrome, Edge &amp; Firefox Extension</h3>
      Works seamlessly in <b>Chrome, Edge, Brave, Opera, Vivaldi, and Firefox</b> via drag-and-drop <code>.crx</code> / <code>.xpi</code> with IDM-style video grabber buttons and browser download hand-off. Zero <code>"proxy"</code> permission means <b>zero conflicts with VPN extensions</b>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🛠️ Built-In BitTorrent, Direct Hosters &amp; Pro Tools</h3>
      Native <b>BitTorrent &amp; Magnet</b> client, direct resolvers for <b>Google Drive, MediaFire, Pixeldrain, Gofile, Buzzheavier &amp; 1Fichier</b>, <b>Debrid Unrestrictor</b> (Real-Debrid / AllDebrid), <b>RSS Auto-Downloader</b>, FFmpeg Trim/MP3/GIF tools, ZIP/RAR/7z Auto-Extractor, and a PIN-protected <b>Wi-Fi Remote Web Dashboard</b>.
    </td>
    <td width="50%" valign="top">
      <h3>🖥️ Ultra-Lightweight (0% dGPU) &amp; Privacy-First</h3>
      Prioritizes integrated GPUs so NVIDIA/AMD cards stay at <b>0% VRAM</b>, and runs smoothly on old PCs or VMs with <b>CPU Software Mode</b>. 100% free MIT open source, zero telemetry, zero ads, silent <b>Windows Defender Auto-Scan</b>, and <b>395 automated tests</b>.
    </td>
  </tr>
</table>

---

## 📊 CX Downloader vs IDM (Internet Download Manager)

| Feature | **CX Downloader** | Internet Download Manager (IDM) |
| :--- | :---: | :---: |
| **Price & License** | **100% Free & Open Source (MIT)** | Paid License (30-day trial) |
| **Platforms** | **Windows, macOS (Universal), Linux** | Windows only |
| **Max Connections per File** | **Up to 64 (Dynamic Work Stealing)** | Up to 32 |
| **Browser Extension (Chrome / Edge / Brave / Firefox)** | **Built-in (.crx & .xpi, VPN-safe)** | Built-in |
| **YouTube 4K/8K, Playlists & Instagram Multi-Reels** | **Built-in (`yt-dlp` + `FFmpeg` + `Deno`)** | Basic stream capture |
| **Native BitTorrent & Magnet Downloads** | **Built-in (BEP 3/9/15)** | Not supported |
| **VPN / SOCKS5 / Local Tunnel Auto-Connect** | **Auto-detects Clash, v2rayN, Tor, WireGuard, WARP + Test IP** | Manual HTTP/SOCKS setup |
| **Direct File-Hoster Resolvers (MediaFire, Gofile, Pixeldrain, etc.)** | **Built-in** | Browser-dependent |
| **Built-in FFmpeg Trim / MP3 / GIF & Archive Auto-Extract** | **Built-in** | Not supported |
| **Wi-Fi Remote Web Dashboard, Debrid & RSS Auto-Downloader** | **Built-in** | Not supported |
| **Cancel Download + Clean Partial Files & Speed Limiter Pill** | **Built-in** | Built-in |
| **Zero Dedicated GPU Usage (Old PC / Laptop Friendly)** | **0% dGPU + CPU Software Mode** | Native Win32 |

---

## ✨ What's New in `v2.0.1`

> **CX Downloader v2.0.1 — Quiet Tray & OS Notifications, 1-Click "Download Again", ~3–10 MB Idle RAM, 0% Discrete GPU & Full Audit Hardening**

- **Zero Notification Spam & 1-Click "Download Again"**: Silenced *"CX Downloader is still running"* and routine Windows/browser completion toasts by default (opt-in toggles in Settings, keeping critical Defender Threat alerts active); re-downloading a Finished URL now offers instant 1-click **`Download Again`** / **`Add Copy`** instead of blocking; prevented mid-batch "Download complete" popup floods and cleaned stale lock files.
- **IDM-Class Ultra-Low RAM (~3–10 MB Idle) & Instant Tray Wake**: Eliminated 420+ MB of redundant Vulkan/NVIDIA/AMD graphics drivers via direct DX12 `LowPower` + automatic OpenGL fallback for legacy Windows/Wine, cut engine write buffers 8× (`1 MiB → 128 KiB`), added 0 FPS Deep Tray Sleep with instant 0ms left-click/double-click/settings/clipboard/remote wake, and capped Tokio workers to 4.
- **Full Core Engine, Proxy/VPN/IPv6 & Protocol Hardening**: Eliminated UTF-8 slicing panics, hardened RFC 3986 proxy credentials & IPv6 handshakes, fixed BitTorrent UDP proxy leaks & SSRF peer filtering, switched `.dcpart`/`.dcmeta` sidecars to collision-free suffix naming, added `Content-Range` + ZIP CRC-32 bomb protection, enabled WebP thumbnails, and fixed single Instagram Reel permalink handling.
- **Rock-Solid Multi-Downloading, Installer & Browser Extension**: Strictly enforced `max_concurrent` across all queue/batch paths with collision-free naming (`unique_dest_filename`), zero-lock upgrades & clean uninstalls (unregistering `NativeMessagingHosts` before `taskkill`), Web Worker/Service Worker sniffing, Incognito/Firefox Container cookie scoping, and 395 passing automated tests.

📄 Read the complete changelog (including `v1.4.3` Cancel Everywhere & Universal VPN/SOCKS5 Hub) in **[RELEASE-NOTES.md](RELEASE-NOTES.md)**.

---

## 🌐 VPN, SOCKS5 & Tunnel Support

CX Downloader is engineered to work seamlessly behind any VPN or proxy tunnel without restarting the app:

- **TUN / Tap VPN Clients**: Automatically detects and routes through **WireGuard, Wintun, OpenVPN, Cloudflare WARP, ProtonVPN, NordVPN (NordLynx), Mullvad, Surfshark, ExpressVPN, Tailscale, ZeroTier, Clash TUN, Sing-box TUN, Cisco AnyConnect, FortiGate, and GlobalProtect** — plus optional direct **VPN Network Adapter Binding** in Settings.
- **Local SOCKS5 / HTTP Tunnels**: Automatically detects verified local SOCKS5 proxies (**v2rayN `10808`**, **Clash / Mihomo `7890` / `7897`**, **Shadowsocks / SSH `-D` `1080`**, **NekoBox / NekoRay `2080`**, **Hiddify `12334`**, **Tor `9050` / `9150`**) even when Windows System Proxy is turned off, using remote DNS (`socks5h://`) to prevent ISP DNS leaks.
- **Live Route Verification**: Click the **`● VPN / Proxy`** badge in the bottom status bar to open **Settings → Network**, click **Scan Local Tunnels** for 1-click binding, or click **Test Connection** to verify your live exit IP and ping latency.

---

## 📸 Screenshots

<table>
  <tr>
    <td width="54%" valign="top">
      <img src="docs/screenshot-download-file-info.png" alt="CX Downloader IDM-style Download File Info dialog showing file size, category, and save path">
      <p align="center"><b>Download File Info</b> — instant probe for real filename, size, category, and connection count.</p>
    </td>
    <td width="46%" valign="top">
      <img src="docs/screenshot-progress-window.png" alt="CX Downloader IDM-style multi-connection download progress window with live speed graph and segment bars">
      <p align="center"><b>Multi-Connection Progress</b> — real-time speed graph, ETA, Pause/Cancel controls, and per-segment bars.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshot-extension-popup.png" alt="CX Downloader browser extension popup for Chrome, Edge, Brave, and Firefox">
      <p align="center"><b>Extension Popup</b> — download detected videos via CX Downloader or directly in the browser.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshot-extension-downloads.png" alt="CX Downloader browser extension unified Downloads tab">
      <p align="center"><b>Unified Downloads Tab</b> — monitor both in-browser and desktop app downloads side by side.</p>
    </td>
  </tr>
  <tr>
    <td width="54%" valign="top">
      <img src="docs/screenshot-settings.png" alt="CX Downloader Settings panel with Remote Web Dashboard, Debrid Unrestrictor, and RSS Auto-Downloader">
      <p align="center"><b>Settings → Pro Tools</b> — PIN-protected Wi-Fi Remote Dashboard, Debrid Unrestrictor, and RSS feeds.</p>
    </td>
    <td width="46%" valign="top">
      <img src="docs/screenshot-installer.png" alt="CX Downloader Windows Setup Wizard installer">
      <p align="center"><b>Windows Setup Wizard</b> — 1-click guided installer with bundled <code>yt-dlp</code> and browser integration.</p>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshot-download-all-links.png" alt="CX Downloader Site Grabber and Download All Links batch picker" width="90%"><br>
  <b>Download All Links (Site Grabber)</b> — filter by media type, search, sort, and queue entire pages in one click.
</p>

<p align="center">
  <img src="docs/screenshot-download-complete.png" alt="CX Downloader Download Complete dialog" width="54%"><br>
  <b>Download Complete</b> — open file, open with another app, or reveal in folder.
</p>

---

## 📦 Install & Setup

| Platform | Package | Installation |
| :--- | :--- | :--- |
| **Windows 10/11** *(Recommended)* | [`CXDownloader-Setup-2.0.1.exe`](https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-Setup-2.0.1.exe) | Run the standalone GUI Setup Wizard — embeds `cx-downloader.exe`, offline-ready `yt-dlp.exe`, drag-and-drop `.crx` & `.xpi` extensions, auto-installs missing `FFmpeg` + `Deno`, and sets up shortcuts & primary browser integration. |
| **Windows 10/11** *(Portable)* | [`CXDownloader-2.0.1-windows-x64.zip`](https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-2.0.1-windows-x64.zip) | Extract anywhere and double-click `cx-downloader.exe` — zero installation required. |
| **macOS 12+** *(Universal)* | [`CXDownloader-2.0.1-macos-Universal.zip`](https://github.com/cathaxor/cx-downloader/releases/download/v2.0.1/CXDownloader-2.0.1-macos-Universal.zip) | Drag **CX Downloader.app** to Applications (Apple Silicon + Intel). |
| **Ubuntu / Debian / Mint** | [`cx-downloader_2.0.1_amd64.deb`](https://github.com/cathaxor/cx-downloader/releases/tag/v2.0.1) | `sudo apt install ./cx-downloader_2.0.1_amd64.deb` |
| **Fedora / RHEL / openSUSE** | [`cx-downloader-2.0.1-1.x86_64.rpm`](https://github.com/cathaxor/cx-downloader/releases/tag/v2.0.1) | `sudo dnf install ./cx-downloader-2.0.1-1.x86_64.rpm` |
| **Other Linux (x86-64)** | [`CXDownloader-2.0.1-x86_64.AppImage`](https://github.com/cathaxor/cx-downloader/releases/tag/v2.0.1) | `chmod +x CXDownloader-2.0.1-x86_64.AppImage && ./CXDownloader-2.0.1-x86_64.AppImage` |

> Your queue, rules, and settings are stored safely in `%APPDATA%\cx_downloader` (Windows), `~/Library/Application Support/cx_downloader` (macOS), or `~/.config/cx_downloader` (Linux) and carry over automatically across upgrades.

<details>
<summary><b>First-run notes for unsigned builds (Windows SmartScreen / macOS Gatekeeper)</b></summary>
<br>

- **Windows**: If Windows Defender SmartScreen shows *"Windows protected your PC"* on a freshly released binary, click **More info → Run anyway** (all releases include verifiable `SHA256SUMS.txt` generated by GitHub Actions).
- **macOS**: Right-click **CX Downloader.app → Open** on the first launch.
</details>

---

## 🧩 Browser Extension

No Chrome Web Store or Edge Add-ons upload is required — the extension ships directly inside the installer and release assets with a pinned local extension ID (`pgdhmfgefjnfijmlheboncdmfhcnoikk`).

1. **Chrome · Edge · Brave · Opera · Vivaldi (Single-File `.crx` Drag & Drop or Unpacked)**:
   - The Setup Wizard and **Settings → Browser Integration** automatically open your browser's Extensions page (`chrome://extensions` / `edge://extensions` / `brave://extensions`) and highlight **`CXDownloader-Extension.crx`** in File Explorer (and copy the unpacked folder path to clipboard).
   - Toggle **Developer mode** ON, then drag **`CXDownloader-Extension.crx`** straight onto the page *(or click **Load unpacked → Ctrl+V**)*.
   - The live connection banner in Setup & Settings automatically flips to **`✓ Extension Connected`** and verifies VPN conflict-safety and Private/Incognito access.
2. **Mozilla Firefox (Permanent Signed `.xpi` Support)**:
   - Add-on ID: `cx-downloader@cathaxor.github.io`.
   - When signed via Mozilla AMO Unlisted (`AMO_JWT_ISSUER` + `AMO_JWT_SECRET`), CX Downloader opens `CXDownloader-Firefox.xpi` directly in Firefox for permanent 1-click installation (survives restarts).
   - Unsigned builds open `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on…** → select `CXDownloader-Firefox-2.0.1.xpi` (or `browser-extension-firefox/manifest.json`).

**Extension Highlights:**
- **IDM-Style Seamless Hand-Off**: Browser downloads are paused while handed to CX Downloader (along with cookies, referer, headers, and form `POST` body) and resumed cleanly in the browser if the app declines or isn't running. Hold **Alt** while clicking any link to keep it in the browser.
- **Zero VPN / Extension Conflicts**: Never requests `"proxy"`, keeps `"downloads.ui"` strictly opt-in, and ignores requests and downloads created by other extensions.
- **Works Without the Desktop App**: Captures and muxes HLS, DASH, and video+audio streams directly inside the browser when CX Downloader is closed.

---

## ⚡ The Engine

The core multi-connection download engine lives in its own MIT-licensed Rust crate: **[`crates/cx-engine`](crates/cx-engine)**.

- **Dynamic Work Stealing**: Whenever a worker finishes its chunk, it splits the slowest remaining segment proportionally to measured throughput — slow connections never bottleneck a transfer.
- **Zero-Copy Pre-Allocation**: Ranges write directly into their final file offsets with no post-download reassembly pass.
- **Crash-Safe Resume Journal**: Persists missing ranges cleanly and detects upstream file changes (`ETag`, `Last-Modified`, size) so stale data is never stitched onto a changed file.
- **Self-Healing & Smart Backoff**: Automatically dials down connections on `429`/`503`/per-IP throttling, refreshes expired signed URLs, and rejects HTML error pages posing as binaries.

| Benchmark (100 MB, 8 connections) | Single-Stream / Legacy | CX Engine (`cx-engine`) |
| :--- | :---: | :---: |
| `speedtest.belwue.net` | 70.6 s | **21.4 s** *(3.3× faster)* |
| `mirror.nforce.com` | 28.2 s | **19.7 s** *(1.4× faster)* |

```rust
use cx_engine::{Downloader, Job};

let done = Downloader::new(reqwest::Client::new())
    .download(Job::new("https://example.com/file.iso", "file.iso"), progress, control)
    .await?;
```

---

## ⌨️ CLI

CX Downloader includes a full CLI sharing the same queue, resume engine, and settings as the GUI:

| Command | Description |
| :--- | :--- |
| `cx-downloader add "<url>"` | Queue a URL in the desktop app |
| `cx-downloader get "<url>" -o out.zip` | Download directly to disk from the terminal |
| `cx-downloader peek "<zip-url>"` | Preview files inside a remote ZIP without downloading the archive |
| `cx-downloader helpers --install-all` | Install or update `yt-dlp`, `FFmpeg`, `ffprobe`, and `Deno` |
| `cx-downloader --software` | Launch the GUI in 0% GPU CPU software rendering mode |
| `cx-downloader --help` | Show all commands and options |

---

## ❓ Frequently Asked Questions (FAQ)

### Is CX Downloader a completely free alternative to IDM (Internet Download Manager)?
Yes. CX Downloader is **100% free and open-source under the MIT License** with zero trial limits, zero ads, and zero telemetry. It brings IDM's multi-connection acceleration (up to 64 segments), browser capture, floating video bar, drop basket, speed limiter, scheduler, site grabber, and pause/resume/cancel controls to Windows, macOS, and Linux.

### Does CX Downloader work with VPNs, SOCKS5 proxies, Clash, v2rayN, and Tor?
Yes. CX Downloader automatically connects to Windows System Proxy, TUN-mode VPN adapters (WireGuard, OpenVPN, Cloudflare WARP, ProtonVPN, NordLynx, Tailscale), and active local SOCKS5 tunnels (v2rayN, Clash/Mihomo, Sing-box, Shadowsocks, NekoBox, Hiddify, Tor, SSH `-D`) with remote DNS (`socks5h://`) and a built-in **Test Connection** tool.

### Can it download 4K/8K YouTube videos, playlists, and multiple Instagram Reels?
Yes. CX Downloader bundles `yt-dlp` and automatically installs `FFmpeg` and `Deno` so you can download 4K/8K YouTube videos, select specific items from playlists, or batch-download multiple Instagram Reels, Facebook videos, TikTok clips, and streams from 1,800+ websites.

### Will CX Downloader run smoothly on an old PC or laptop without a graphics card?
Yes. CX Downloader prioritizes integrated graphics so dedicated NVIDIA/AMD GPUs stay at 0% usage, and automatically falls back to Microsoft WARP CPU rendering on older PCs, virtual machines, or systems without a GPU. You can also toggle **CPU Software Mode** anytime in Settings.

---

## 🏗️ Project Layout

```text
cx-downloader/
├── src/                        # Desktop GUI (egui/wgpu), CLI, installer, protocols, Pro Tools
│   ├── app.rs                  # Main Fluent UI, queue manager, scheduler, dialogs, inline controls
│   ├── engine.rs               # Universal downloader, yt-dlp/FFmpeg/Deno manager, HLS/DASH
│   ├── sysproxy.rs             # Universal VPN, SOCKS5, Local Tunnel auto-detect & TCP proxy connector
│   ├── hosters.rs              # Direct resolvers: MediaFire, Pixeldrain, Gofile, Buzzheavier, 1Fichier
│   ├── defender.rs             # Silent Windows Defender (MpCmdRun.exe) auto-scanner
│   ├── torrent.rs              # Native BEP 3 / BEP 9 / BEP 15 BitTorrent & Magnet engine
│   ├── remote.rs               # PIN-protected Local Wi-Fi Remote Web Dashboard
│   ├── debrid.rs / rss.rs      # Debrid Unrestrictor & RSS 2.0 / Atom Auto-Downloader
│   ├── installer.rs            # Standalone Windows Setup & Uninstall Wizard
│   └── gpu.rs                  # Low-power iGPU priority + WARP CPU software fallback
├── crates/cx-engine/           # Reusable MIT-licensed segmented HTTP download crate
├── browser-extension/          # Chromium & Firefox MV3 extension + Node test suite
├── docs/                       # Screenshots & GitHub Pages SEO landing site
└── scripts/                    # Cross-platform build & packaging scripts
```

---

## 🛠️ Build from Source

**Prerequisites:** [Rust stable](https://www.rust-lang.org/tools/install) (with MSVC Build Tools on Windows) and Node.js 20+ (for extension tests).

```powershell
# Build optimized release binary (target\release\cx-downloader.exe)
cargo build --release

# Run all Rust tests (desktop app, installer, and cx-engine crate)
cargo test --workspace

# Run all browser extension tests (164 tests)
node --test browser-extension/*.test.js

# Build standalone Windows Setup.exe + Portable ZIP + Extension archives
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

Cross-platform packaging: macOS Universal ZIP via `python scripts/package.py --platform macos --arch Universal`, and Linux DEB/RPM/AppImage via `python scripts/package_linux.py`.

---

## 📄 License & Credits

Released under the **[MIT License](LICENSE)** — free for personal, open-source, and commercial use.  
Third-party fonts and icon attributions are listed in **[NOTICE.md](NOTICE.md)**.

<div align="center">
  <br>
  <sub>If CX Downloader saved you time, please consider giving it a ⭐ on GitHub!</sub>
</div>
