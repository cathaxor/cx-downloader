<div align="center">

<img src="assets/icon.png" alt="CX Downloader" width="96">

# CX Downloader

**A fast, free, modern download manager — with a browser extension that catches the videos other tools miss.**

Multi-connection downloads, a queue and scheduler, YouTube and 1,000+ sites through its own
yt-dlp, and an extension that works with the app — or on its own.

[![Latest release](https://img.shields.io/github/v/release/cathaxor/cx-downloader?label=latest&style=flat-square&color=00e5ff)](https://github.com/cathaxor/cx-downloader/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/cathaxor/cx-downloader/total?style=flat-square&color=22c55e)](https://github.com/cathaxor/cx-downloader/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-06b6d4?style=flat-square)](LICENSE)
[![Made with Rust](https://img.shields.io/badge/made%20with-Rust-f97316?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)

<br>

[![Download for Windows](https://img.shields.io/badge/Download-Windows-00e5ff?style=for-the-badge&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHZpZXdCb3g9JzAgMCAyNCAyNCc+PHBhdGggZmlsbD0nd2hpdGUnIGQ9J00yIDQuMmw4LjUtMS4ydjguNEgyek0xMS42IDIuOUwyMiAxLjV2OS45SDExLjZ6TTIgMTIuNmg4LjVWMjFMMiAxOS44ek0xMS42IDEyLjZIMjJ2OS45bC0xMC40LTEuNHonLz48L3N2Zz4=)](https://github.com/cathaxor/cx-downloader/releases/download/v1.2.2/CXDownloader-Setup-1.2.2.exe)
&nbsp;
[![Download for macOS](https://img.shields.io/badge/Download-macOS-111111?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/cathaxor/cx-downloader/releases/download/v1.2.2/CXDownloader-1.2.2-macos-Universal.zip)
&nbsp;
[![Download for Linux](https://img.shields.io/badge/Download-Linux-E95420?style=for-the-badge&logo=linux&logoColor=white)](https://github.com/cathaxor/cx-downloader/releases/tag/v1.2.2)

[![Chrome / Edge extension](https://img.shields.io/badge/Extension-Chrome%20%2F%20Edge-4285F4?style=for-the-badge&logo=googlechrome&logoColor=white)](https://github.com/cathaxor/cx-downloader/releases/download/v1.2.2/CXDownloader-Extension-Chrome-Edge-1.2.2.zip)
&nbsp;
[![Firefox extension](https://img.shields.io/badge/Extension-Firefox-FF7139?style=for-the-badge&logo=firefoxbrowser&logoColor=white)](https://github.com/cathaxor/cx-downloader/releases/download/v1.2.2/CXDownloader-Firefox-1.2.2.xpi)

<sub>Windows 10/11 · macOS 12+ (Apple Silicon & Intel) · Linux x86-64 (DEB, RPM, AppImage) · <a href="https://github.com/cathaxor/cx-downloader/releases">all releases</a></sub>

<br><br>

<img src="docs/screenshot-main-window.png" alt="CX Downloader main window with active, paused, finished and failed downloads" width="92%">

</div>

---

## ✨ What's new in 1.2.2 — Silky Extension UI & Primary Browser Auto-Setup

- **Silky-Smooth Extension UI & Primary Browser Quick Install**: Polished Fluent Dark/Light popup, glassmorphic in-page floating video bar, smooth GPU transitions, automatic primary browser detection (Chrome/Edge/Brave/Opera/Vivaldi/Firefox), official IDM-style store External Extension Registry support, and 1-click guided setup right from the Setup Wizard and Settings.
- **VPN & Multi-Extension Safe Browser Extension**: Removed `"proxy"` permission completely (so VPN extensions never disable CX Downloader), moved `"downloads.ui"` to opt-in `optional_permissions`, isolated `downloads` / `webRequest` / `page-hook.js` from other extensions' traffic and downloads.
- **Bundled `yt-dlp` + Zero-Config Media Engine**: `yt-dlp` is bundled directly inside `CXDownloader-Setup-1.2.2.exe`, Windows Portable ZIP, macOS Universal `.app`, and Linux DEB/RPM/AppImage packages (`bin/`). Setup Wizard and CX Downloader automatically install missing `FFmpeg` + `ffprobe` and portable `Deno` JS Runtime with live progress and keep everything updated daily via rate-limit-free GitHub release checks.
- **Complete Modern Fluent / Linear UI Redesign**: Edge-to-edge spacious `1120×660` workspace with a clean borderless left navigation rail, layered deep-slate Dark & crisp Light themes, and cohesive Electric Blue (`#2563eb` / `#38bdf8`) accents across every window, dialog, Settings pane, Setup Wizard, Browser Extension popup, and Remote Web Dashboard.
- **Smooth Anti-Aliased Icons & Labeled Toolbar**: Replaced rough stroke drawings and mystery unlabeled buttons with smooth Material Icons paired with clear text labels (`+ Add URL`, `Resume`, `Pause`, `Stop All`, `Delete`, `Video`, `Queues`, `Grabber`, `Settings`), an always-visible inline Search bar, airy `44px` download rows, clean text-only column headers, and an open actionable empty state (`+ Add Download URL` / `Video Downloader`).
- **Universal Low-Power & Zero-GPU Support**: DirectX 12 (`wgpu`) integrated-GPU priority, automatic Microsoft WARP CPU fallback on old/no-GPU PCs, 1-click **CPU Software Rendering (0% GPU)** in Settings, and seamless auto-close upgrades.
- **Settings & Installer Polish**: Fixed white-on-white active theme tile checkmark, added left active accent indicator in the Settings rail, step progress pill in the Windows Setup Wizard, ambient radial glass sheen & refined scrollbars in the Browser Extension Popup and Remote Web Dashboard.
- **Pro Tools (Settings → Pro Tools)**: PIN-protected **Local Wi-Fi Remote Web Dashboard**, **Debrid Unrestrictor** (Real-Debrid, AllDebrid, Premiumize with DPAPI-encrypted API keys), and **RSS 2.0 / Atom Auto-Downloader**.
- **Upgraded Video Downloader & Real BitTorrent Engine**: Playlist Mode, Browser Cookies, Subtitles, MP3/M4A/FLAC audio, plus BEP 3/BEP 9 multi-peer BitTorrent & Magnet engine.

Full notes: [RELEASE-NOTES.md](RELEASE-NOTES.md).

---

## 📸 Screenshots

<table>
  <tr>
    <td width="55%" valign="top">
      <img src="docs/screenshot-download-file-info.png" alt="Download File Info dialog">
      <p><b>Capture a link</b> — the app checks its real name and size before it starts.</p>
    </td>
    <td width="45%" valign="top">
      <img src="docs/screenshot-progress-window.png" alt="Progress window with eight connections">
      <p><b>Watch it fly</b> — live speed, time left and every parallel connection.</p>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshot-download-all-links.png" alt="Download all links window" width="92%"><br>
  <b>Download all links</b> — every file on a page with its type and size; check, filter, download.
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/screenshot-extension-popup.png" alt="Extension popup with Download with app and Download in browser sections">
      <p><b>Extension popup</b> — every video on the page, with the app or in the browser alone.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/screenshot-extension-downloads.png" alt="Extension Downloads tab">
      <p><b>Downloads tab</b> — browser downloads and the app's queue, side by side.</p>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshot-video-bar.jpg" alt="Download this video bar on a playing video" width="92%"><br>
  <b>On every player</b> — a small <i>Download this video</i> bar, see-through until you need it.
</p>

<table>
  <tr>
    <td width="55%" valign="top">
      <img src="docs/screenshot-settings.png" alt="CX Downloader Settings — Pro Tools (Remote Dashboard, Debrid, RSS)">
      <p><b>Settings → Pro Tools</b> — PIN-protected Remote Web Dashboard, Debrid Unrestrictor, and RSS Auto-Downloader.</p>
    </td>
    <td width="45%" valign="top">
      <img src="docs/screenshot-installer.png" alt="CX Downloader Setup Wizard for Windows">
      <p><b>Windows Setup Wizard</b> — guided 1-click installation with shortcuts and browser integration.</p>
      <img src="docs/screenshot-download-complete.png" alt="Download complete dialog">
      <p><b>Done</b> — open the file, open it with another app, or show its folder.</p>
    </td>
  </tr>
</table>

---

## 🚀 Features

**Downloading**
- **Dynamic segmentation** (1–32 connections): a free connection takes over half of whatever would finish
  last, so no connection idles while another crawls. Crash-safe resume, self-healing connections and
  automatic link refresh. See [the engine](#-the-engine).
- A global speed limit, per-download connections and a per-server connection cap.
- Queue with concurrency limit, scheduler, retry-all-failed and finish actions (shutdown / sleep / hibernate).
- Smart names from the server or the video title; safe auto-rename or overwrite; optional SHA-256 check.
- HLS and DASH streams (live recording, AES-128), video + audio merged with FFmpeg.

**Video sites**
- YouTube and 1,000+ sites through the app's own **yt-dlp**, kept up to date automatically — 1080p, 4K
  and merged audio + video. A portable JavaScript runtime installs in one click.
- Facebook / Instagram reels, Vimeo, Bilibili and generic players detected from the page itself.

**Browser extension (Chrome, Edge, Brave, Firefox)**
- Catches videos from network traffic, manifests and page data — HLS, DASH, MP4/WebM, subtitles.
- *Download this video* bar on players, quality menus with sizes, right-click *Download all links*.
- Works **without the app**: downloads, joins and saves videos in the browser.
- **IDM-style hand-off.** A browser download is *paused*, handed to the app, and resumed in the browser
  if the app can't take it, so nothing is lost. Form (POST) downloads, the browser's own request headers,
  its proxy and the server it used all go along. Hold **Alt** while clicking to keep a download in the
  browser.
- **A live connection to the app.** Capture settings (file types, excluded sites, minimum size) are
  edited in the app and pushed to the browser, with notifications when downloads finish. Site rules
  update from the project without a new extension release.
- **Safety net.** YouTube runs the app's own engine or yt-dlp first (your choice in Settings), and the
  other one takes over if it fails. A file the server refuses to the app is fetched inside the open
  page instead. A video the app can't get is downloaded in the browser.

**App**
- System / Dark / Light themes, status sidebar, search, sortable and resizable columns, bulk actions.
- File names in any script (Bangla, Arabic, CJK …) with proper Indic shaping.
- Clipboard detection, notifications, tray icon, antivirus hook, and a CLI that shares the same queue.

---

## ⚡ The engine

The download engine is a separate, reusable Rust crate,
[`crates/downloadcraft-engine`](crates/downloadcraft-engine). Use it to make your own downloader fast
too (MIT).

- **Work stealing.** When a connection finishes, it splits the part that will finish last, in
  proportion to the measured speeds. A slow connection never holds the whole download back, and very
  slow ones are reopened.
- **The first request is the probe.** Downloading starts at once; more connections join as soon as the
  server shows it supports ranges.
- **One pre-allocated file.** There is no joining of parts at the end, so bytes are not copied a second
  time.
- **Crash-safe resume.** A journal of the missing ranges is flushed every few seconds. A changed server
  file (size, ETag, Last-Modified) is detected instead of being stitched onto old bytes.
- **Self-healing.** HTTP 429/503 lowers the connection count, a per-IP connection limit is detected,
  and cut or stalled connections resume where they stopped.
- **Expired links.** A refused signed link is retried through its original URL, or re-resolved from
  its page, keeping every byte already downloaded.
- **Checks every reply.** A wrong `Content-Range`, a different size, or an HTML error page instead of
  the file is caught before it can corrupt the download.
- **ZIP preview.** `download_craft peek <url>` lists what's inside a remote ZIP without downloading it.

Measured on a home connection (100 MB, 8 connections) against 0.9.8: speedtest.belwue.net went from
70.6 s to **21.4 s**, and mirror.nforce.com from 28.2 s to **19.7 s**.

```rust
let done = downloadcraft_engine::Downloader::new(reqwest::Client::new())
    .download(Job::new(url, "file.iso"), progress, control)
    .await?;
```

---

## 📦 Install

| Platform | Download | How |
|---|---|---|
| **Windows 10/11** | `CXDownloader-Setup-1.2.2.exe` / `CXDownloader-1.2.2-windows-x64.zip` | Run the GUI setup wizard or extract and run `cx-downloader.exe`. |
| **macOS 12+** | `CXDownloader-1.2.2-macos-Universal.zip` | Move *CX Downloader.app* to Applications (development build, not notarized — right-click → Open the first time). |
| **Ubuntu / Debian / Mint** | `cx-downloader_1.2.2_amd64.deb` | `sudo apt install ./cx-downloader_1.2.2_amd64.deb` |
| **Fedora** | `cx-downloader-1.2.2-1.x86_64.rpm` | `sudo dnf install ./cx-downloader-1.2.2-1.x86_64.rpm` |
| **Other Linux** | `CXDownloader-1.2.2-x86_64.AppImage` | Make it executable and open it. |

**Browser extension**
1. **Chrome / Edge / Brave:** extract `CXDownloader-Extension-Chrome-Edge-1.2.2.zip`, open `chrome://extensions`, turn on
   *Developer mode*, choose **Load unpacked** and pick the `browser-extension` folder.
2. **Firefox:** open `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on…** → pick
   `CXDownloader-Firefox-1.2.2.xpi`.
3. In the app, open **Settings → Browser Integration** and press **Install** for your browser, so the
   extension can talk to the app. (Without it, the extension still downloads in the browser.)

Your queue and settings live in `%APPDATA%\cx_downloader` (Windows) and carry over automatically from older versions.

---

## 🛠️ Build from source

Prerequisites: [Rust stable](https://www.rust-lang.org/tools/install) (MSVC build tools on Windows).

```powershell
cargo build --release   # target\release\cx-downloader.exe (portable)
cargo test --workspace  # app + engine crate: unit and local HTTP tests (no network needed)
node --test browser-extension/*.test.js   # extension tests
```

Packaging: `python scripts/package.py --platform windows --arch x64` (see [PORTABLE-BUILDS.md](PORTABLE-BUILDS.md)
for macOS and Linux).

**Command line:** `cx-downloader.exe add "https://example.com/file.zip"`,
`cx-downloader.exe get "https://example.com/file.zip" -o out.zip`,
`cx-downloader.exe peek "https://example.com/file.zip"`, `cx-downloader.exe --help`.

---

## 📄 License

MIT — free for open-source, closed-source and commercial use. See [`LICENSE`](LICENSE);
[`NOTICE.md`](NOTICE.md) lists the bundled third-party assets (Material Icons, fonts).

<div align="center"><sub>Screenshots use Blender Foundation open movies (CC BY) and public test streams.</sub></div>
