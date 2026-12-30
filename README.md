<div align="center">

<img src="assets/icon.png" alt="CX Downloader Logo" width="104">

# CX Downloader

**A fast, free, offline-first desktop download manager — built in Rust with a universal media engine and a zero-conflict browser extension.**

<p>
  <a href="https://github.com/cathaxor/cx-downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/cathaxor/cx-downloader?label=release&style=for-the-badge&color=2563eb" alt="Latest release">
  </a>
  <a href="https://github.com/cathaxor/cx-downloader/releases">
    <img src="https://img.shields.io/github/downloads/cathaxor/cx-downloader/total?style=for-the-badge&color=16a34a" alt="Total downloads">
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-0891b2?style=for-the-badge" alt="MIT License">
  </a>
  <img src="https://img.shields.io/badge/built%20with-Rust-ea580c?style=for-the-badge&logo=rust&logoColor=white" alt="Built with Rust">
  <img src="https://img.shields.io/badge/telemetry-None-0f172a?style=for-the-badge" alt="Zero Telemetry">
</p>

<p>
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-Setup-1.3.2.exe">
    <img src="https://img.shields.io/badge/Download-Windows%20Setup%20(.exe)-0284c7?style=for-the-badge&logo=windows&logoColor=white" alt="Download Windows Setup">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-1.3.2-windows-x64.zip">
    <img src="https://img.shields.io/badge/Windows-Portable%20(.zip)-334155?style=for-the-badge&logo=windows&logoColor=white" alt="Download Windows Portable">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-1.3.2-macos-Universal.zip">
    <img src="https://img.shields.io/badge/Download-macOS%20Universal-111827?style=for-the-badge&logo=apple&logoColor=white" alt="Download macOS">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/tag/v1.3.2">
    <img src="https://img.shields.io/badge/Download-Linux%20(DEB%2FRPM%2FAppImage)-d97706?style=for-the-badge&logo=linux&logoColor=white" alt="Download Linux">
  </a>
</p>

<p>
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-Extension-Chrome-Edge-1.3.2.zip">
    <img src="https://img.shields.io/badge/Extension-Chrome%20%7C%20Edge%20%7C%20Brave%20%7C%20Opera-2563eb?style=flat-square&logo=googlechrome&logoColor=white" alt="Chromium Extension">
  </a>
  &nbsp;
  <a href="https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-Firefox-1.3.2.xpi">
    <img src="https://img.shields.io/badge/Extension-Firefox-ea580c?style=flat-square&logo=firefoxbrowser&logoColor=white" alt="Firefox Extension">
  </a>
</p>

<sub>
  <a href="#-highlights">Highlights</a> ·
  <a href="#-whats-new-in-v132">What's New</a> ·
  <a href="#-screenshots">Screenshots</a> ·
  <a href="#-install--setup">Install</a> ·
  <a href="#-browser-extension">Browser Extension</a> ·
  <a href="#-the-engine">Engine</a> ·
  <a href="#-cli">CLI</a> ·
  <a href="#-build-from-source">Build</a>
</sub>

<br><br>

<img src="docs/screenshot-main-window.png" alt="CX Downloader main window showing active, paused, finished, and failed transfers" width="94%">

</div>

---

## ⚡ Highlights

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🚀 High-Speed Segmented Engine</h3>
      Up to <b>64 parallel connections</b> per download with dynamic work stealing, up to <b>64 simultaneous queue transfers</b>, crash-safe resume journals, mirror rotation, and cross-host CDN redirect recovery — with <b>zero artificial file size or format limits</b>.
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Universal 8K / 4K Video & Streams</h3>
      Ships with <b>bundled <code>yt-dlp</code></b> and automatically manages <b>FFmpeg</b> + <b>Deno JS runtime</b> for 1,800+ video & audio sites (YouTube, Facebook, Instagram, TikTok, X, Reddit, Vimeo, Twitch, Bilibili, SoundCloud), HLS/DASH streams, AES-128, and subtitles.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🧩 Zero-Conflict Browser Extension</h3>
      Works seamlessly in <b>Chrome, Edge, Brave, Opera, Vivaldi, and Firefox</b> without requiring Chrome Web Store upload. Zero <code>"proxy"</code> permission means <b>zero conflicts with VPN extensions</b>, plus standalone in-browser video saving even when the app is closed.
    </td>
    <td width="50%" valign="top">
      <h3>🖥️ Runs Smoothly on Any PC (0% dGPU)</h3>
      DirectX 12 (<code>wgpu</code>) prioritizes integrated GPUs so discrete NVIDIA/AMD cards stay completely idle (0% VRAM). Automatically uses Microsoft WARP CPU rendering on old PCs, VMs, or no-GPU machines — plus a 1-click <b>CPU Software Mode</b> toggle in Settings.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🛠️ Built-In Pro Tools</h3>
      Includes a real <b>BitTorrent & Magnet (BEP 3 / BEP 9)</b> engine, <b>Debrid Unrestrictor</b> (Real-Debrid, AllDebrid, Premiumize), <b>RSS 2.0 / Atom Auto-Downloader</b>, Site Grabber, Archive Auto-Extractor (ZIP/RAR/7z), and a PIN-protected <b>Local Wi-Fi Remote Web Dashboard</b>.
    </td>
    <td width="50%" valign="top">
      <h3>🔒 Offline-First & Security Audited</h3>
      Zero telemetry, zero ads, DPAPI-encrypted local credentials, mandatory SHA-256 verification on self-updates, hardened FTP/BitTorrent/archive/RPC security guards, and <b>377 automated Rust & extension tests</b>.
    </td>
  </tr>
</table>

---

## ✨ What's New in `v1.3.2`

> **Full-Suite Security, Reliability, Engine, Desktop UI & Browser Extension Audit**

- **Protocol & Security Hardening**: Hardened BitTorrent path/bencode/BEP 9/BEP 15 validation and fixed multi-file torrent completion accounting; blocked FTP CRLF injection & PASV SSRF; added 7z/RAR extraction bomb & symlink guards; enforced mandatory SHA-256 verification & zip-bomb guards on self-updates; added brute-force lockout & constant-time PIN verification to Remote Dashboard; hardened Debrid token handling, RSS entity parsing, shortcut env-var creation, and `.bat` native-host launchers.
- **Engine & Stream Reliability**: Fixed `is_video_url()` strict host matching (preventing false matches on `dropbox.com`/`firefox.com`), restored native YouTube engine fallback when `yt-dlp` fails, preserved real extensions (`.mp3`/`.m4a`/`.opus`) on audio-only extractions, added HLS/DASH segment timeouts and capped probe storms, and persisted scrubbed cross-host headers across fallback retries.
- **Desktop UI & Settings Polish**: Fixed draggable manual sliders, rendered the Queues *"When queue finishes"* dropdown, enabled OS `"system"` theme detection, fixed truncation of Folder Rules (up to 32) and Speed Windows (up to 24), added a **Simultaneous downloads (1–64)** slider in Settings, masked Debrid API keys, fixed Windows Startup persistence & multi-digit slider input, and cached system/IP/browser polling.
- **Browser Extension Fixes**: Fixed YouTube Trusted Types CSP crash (100% pure DOM badges, zero `innerHTML`), decoupled video detection from regular file downloads, fixed `onCreated`/`onDeterminingFilename` filename races, synced popup filter edits immediately, added Firefox cross-browser `pageFetch` + DASH `SegmentTimeline r="-1"`, and closed idle Chrome offscreen documents.

📄 Read the complete changelog in **[RELEASE-NOTES.md](RELEASE-NOTES.md)**.

---

## 📸 Screenshots

<table>
  <tr>
    <td width="54%" valign="top">
      <img src="docs/screenshot-download-file-info.png" alt="Download File Info dialog">
      <p align="center"><b>Download File Info</b> — instant probe for real filename, size, category, and connection count.</p>
    </td>
    <td width="46%" valign="top">
      <img src="docs/screenshot-progress-window.png" alt="Live multi-connection progress window">
      <p align="center"><b>Multi-Connection Progress</b> — real-time speed graph, ETA, and per-segment progress bars.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshot-extension-popup.png" alt="Browser extension popup showing app and in-browser video options">
      <p align="center"><b>Extension Popup</b> — download detected videos via CX Downloader or directly in the browser.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshot-extension-downloads.png" alt="Browser extension Downloads tab">
      <p align="center"><b>Unified Downloads Tab</b> — monitor both in-browser and desktop app downloads side by side.</p>
    </td>
  </tr>
  <tr>
    <td width="54%" valign="top">
      <img src="docs/screenshot-settings.png" alt="Settings Pro Tools: Remote Web Dashboard, Debrid, and RSS">
      <p align="center"><b>Settings → Pro Tools</b> — PIN-protected Wi-Fi Remote Dashboard, Debrid Unrestrictor, and RSS feeds.</p>
    </td>
    <td width="46%" valign="top">
      <img src="docs/screenshot-installer.png" alt="Windows Setup Wizard">
      <p align="center"><b>Windows Setup Wizard</b> — 1-click guided installer with bundled <code>yt-dlp</code> and browser integration.</p>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshot-download-all-links.png" alt="Download All Links batch picker" width="90%"><br>
  <b>Download All Links</b> — filter by media type, search, sort, and queue entire pages in one click.
</p>

<table>
  <tr>
    <td width="60%" valign="top">
      <img src="docs/screenshot-video-bar.jpg" alt="Floating glassmorphic video download bar">
      <p align="center"><b>In-Page Video Bar</b> — see-through floating download pill with quality picker & Light/Dark sync.</p>
    </td>
    <td width="40%" valign="top">
      <img src="docs/screenshot-download-complete.png" alt="Download complete dialog">
      <p align="center"><b>Download Complete</b> — open file, open with another app, or reveal in folder.</p>
    </td>
  </tr>
</table>

---

## 📦 Install & Setup

| Platform | Package | Installation |
| :--- | :--- | :--- |
| **Windows 10/11** *(Recommended)* | [`CXDownloader-Setup-1.3.2.exe`](https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-Setup-1.3.2.exe) | Run the standalone GUI Setup Wizard — embeds `cx-downloader.exe`, offline-ready `yt-dlp.exe`, and Chromium/Firefox extensions, auto-installs missing `FFmpeg` + `Deno`, and sets up shortcuts & primary browser integration. |
| **Windows 10/11** *(Portable)* | [`CXDownloader-1.3.2-windows-x64.zip`](https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-1.3.2-windows-x64.zip) | Extract anywhere and double-click `cx-downloader.exe` — zero installation required. |
| **macOS 12+** *(Universal)* | [`CXDownloader-1.3.2-macos-Universal.zip`](https://github.com/cathaxor/cx-downloader/releases/download/v1.3.2/CXDownloader-1.3.2-macos-Universal.zip) | Drag **CX Downloader.app** to Applications (Apple Silicon + Intel). |
| **Ubuntu / Debian / Mint** | [`cx-downloader_1.3.2_amd64.deb`](https://github.com/cathaxor/cx-downloader/releases/tag/v1.3.2) | `sudo apt install ./cx-downloader_1.3.2_amd64.deb` |
| **Fedora / RHEL / openSUSE** | [`cx-downloader-1.3.2-1.x86_64.rpm`](https://github.com/cathaxor/cx-downloader/releases/tag/v1.3.2) | `sudo dnf install ./cx-downloader-1.3.2-1.x86_64.rpm` |
| **Other Linux (x86-64)** | [`CXDownloader-1.3.2-x86_64.AppImage`](https://github.com/cathaxor/cx-downloader/releases/tag/v1.3.2) | `chmod +x CXDownloader-1.3.2-x86_64.AppImage && ./CXDownloader-1.3.2-x86_64.AppImage` |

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

1. **Chrome · Edge · Brave · Opera · Vivaldi**:
   - The Windows Setup Wizard automatically opens your primary browser's Extensions page (`chrome://extensions` / `edge://extensions` / `brave://extensions`), copies the extension path to your clipboard, and highlights the local `browser-extension` folder in Explorer.
   - Toggle **Developer mode** ON, then drag the `browser-extension` folder onto the page *(or click **Load unpacked → Ctrl+V**)*.
   - You can re-run this 1-click flow anytime from **Settings → Browser Integration → Install Extension**.
2. **Mozilla Firefox**:
   - Open `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on…** → select `browser-extension-firefox/manifest.json` (or `CXDownloader-Firefox-1.3.2.xpi`).

**Extension Highlights:**
- **IDM-Style Seamless Hand-Off**: Browser downloads are paused while handed to CX Downloader (along with cookies, referer, headers, and form `POST` body) and resumed cleanly in the browser if the app declines or isn't running. Hold **Alt** while clicking any link to keep it in the browser.
- **Zero VPN / Extension Conflicts**: Never requests `"proxy"`, keeps `"downloads.ui"` strictly opt-in, and ignores requests and downloads created by other extensions.
- **Works Without the Desktop App**: Captures and muxes HLS, DASH, and video+audio streams directly inside the browser when CX Downloader is closed.

---

## ⚡ The Engine

The core multi-connection download engine lives in its own MIT-licensed Rust crate: **[`crates/downloadcraft-engine`](crates/downloadcraft-engine)**.

- **Dynamic Work Stealing**: Whenever a worker finishes its chunk, it splits the slowest remaining segment proportionally to measured throughput — slow connections never bottleneck a transfer.
- **Zero-Copy Pre-Allocation**: Ranges write directly into their final file offsets with no post-download reassembly pass.
- **Crash-Safe Resume Journal**: Persists missing ranges cleanly and detects upstream file changes (`ETag`, `Last-Modified`, size) so stale data is never stitched onto a changed file.
- **Self-Healing & Smart Backoff**: Automatically dials down connections on `429`/`503`/per-IP throttling, refreshes expired signed URLs, and rejects HTML error pages posing as binaries.

| Benchmark (100 MB, 8 connections) | Single-Stream / Legacy | CX Engine (`downloadcraft-engine`) |
| :--- | :---: | :---: |
| `speedtest.belwue.net` | 70.6 s | **21.4 s** *(3.3× faster)* |
| `mirror.nforce.com` | 28.2 s | **19.7 s** *(1.4× faster)* |

```rust
use downloadcraft_engine::{Downloader, Job};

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

## 🏗️ Project Layout

```text
cx-downloader/
├── src/                        # Desktop GUI (egui/wgpu), CLI, installer, protocols, Pro Tools
│   ├── app.rs                  # Main Fluent UI, queue manager, scheduler, dialogs
│   ├── engine.rs               # Universal downloader, yt-dlp/FFmpeg/Deno manager, HLS/DASH
│   ├── torrent.rs              # Native BEP 3 / BEP 9 / BEP 15 BitTorrent & Magnet engine
│   ├── remote.rs               # PIN-protected Local Wi-Fi Remote Web Dashboard
│   ├── debrid.rs / rss.rs      # Debrid Unrestrictor & RSS 2.0 / Atom Auto-Downloader
│   ├── installer.rs            # Standalone Windows Setup & Uninstall Wizard
│   └── gpu.rs                  # Low-power iGPU priority + WARP CPU software fallback
├── crates/downloadcraft-engine/# Reusable MIT-licensed segmented HTTP download crate
├── browser-extension/          # Chromium & Firefox MV3 extension + Node test suite
└── scripts/                    # Cross-platform build & packaging scripts
```

---

## 🛠️ Build from Source

**Prerequisites:** [Rust stable](https://www.rust-lang.org/tools/install) (with MSVC Build Tools on Windows) and Node.js 20+ (for extension tests).

```powershell
# Build optimized release binary (target\release\cx-downloader.exe)
cargo build --release

# Run all Rust tests (desktop app, installer, and downloadcraft-engine crate)
cargo test --workspace

# Run all browser extension tests (164 tests)
node --test browser-extension/*.test.js

# Build standalone Windows Setup.exe + Portable ZIP + Extension archives
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

Cross-platform packaging (macOS Universal & Linux DEB/RPM/AppImage): `python scripts/package.py --platform <windows|macos|linux> --arch <x64|universal>` — see [PORTABLE-BUILDS.md](PORTABLE-BUILDS.md).

---

## 📄 License & Credits

Released under the **[MIT License](LICENSE)** — free for personal, open-source, and commercial use.  
Third-party fonts and icon attributions are listed in **[NOTICE.md](NOTICE.md)**.

<div align="center">
  <br>
  <sub>Screenshots feature Blender Foundation open movies (CC BY) and public test streams.</sub>
</div>
