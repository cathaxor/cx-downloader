# CX Downloader v2.0.1 — Quiet Tray Notifications, 1-Click Download Again & Stability Polish

## What's new in v2.0.1

- **Zero Notification Spam by Default (`src/app.rs`, `src/settings.rs`, `browser-extension/background.js`)**:
  - Removed the recurring *"CX Downloader is still running — In the tray…"* Windows toast when closing or minimizing to the system tray.
  - Added an opt-in **Show Windows desktop notifications (tray toasts)** toggle in **Settings → General** (default **OFF**), silencing routine *Download finished*, *Queue finished*, *Download failed*, *Extracted*, *Checksum*, and *Update* OS toasts while keeping critical Windows Defender **Threat Detected!** alerts active.
  - Changed the browser extension's **Browser notification when done** (`notify_done`) default to **OFF** to eliminate duplicate Chrome/Edge/Firefox Windows notifications.
- **1-Click "Download Again" & Working "Save as Copy" (`src/model.rs`, `src/confirm.rs`, `src/app.rs`)**:
  - Re-downloading a URL that already exists in **Finished** no longer dead-ends with *"Already downloaded — see Finished."* — the **Download File Info** dialog now switches directly to **`Download Again`** / **`Add Copy`** and saves a fresh numbered copy (`name (1).ext`) in one click.
  - Fixed the main window's **Save as Copy**, `merge_queue_from_disk()`, and `save_queue()` so fresh copies are never skipped when an older `Completed` entry shares the same URL.
- **Batch Popup, BOM & Lock Cleanup Fixes (`src/app.rs`, `src/complete.rs`, `src/main.rs`, `src/model.rs`)**:
  - Guarded the standalone **"Download complete"** popup against mid-batch triggers while queued items are still waiting (`!has_queued`).
  - Added UTF-8 BOM tolerance to `complete.rs::read_item()` via `read_queue_items()`.
  - Tightened startup pruning of stale `job-*.lock` (> 1h) and `audit-held-*.lock` (> 60s) files in `%APPDATA%\cx_downloader`.

---

## Included from v2.0.0 — Major Stable Release (Ultra-Low RAM, Full Audit Hardening, Universal VPN/SOCKS5 & Zero-Conflict Extension)

## What's new in v2.0.0

**Deep Tray Sleep, GPU Compatibility & Queue Fixes (`src/tray.rs`, `src/gpu.rs`, `src/app.rs`, `src/progress.rs`, `src/remote.rs`)**
- **Instant Tray Left-Click / Double-Click Wake**: Registered `TrayIconEvent::set_event_handler` alongside the menu handler so waking CX Downloader from 0 FPS Deep Tray Sleep (~3–10 MB RAM) is instant on left-click or double-click.
- **Instant Wake on Settings, Clipboard & Remote Web Dashboard**: Changes saved in `--settings`, URLs copied to clipboard, and Remote Web Dashboard API actions now wake Deep Tray Sleep immediately.
- **Automatic OpenGL Fallback on Legacy Windows**: Automatically checks `d3d12.dll` availability and falls back to OpenGL (`Glow`) on Windows 7/8/Wine systems without DirectX 12 while keeping 0% discrete NVIDIA/AMD GPU usage on Windows 10/11.
- **Reliable Queue Pumping & Cancel Command Delivery**: Cancelling or removing an active download now pumps `fill_next()` immediately, prevents entering Deep Tray Sleep while queued items are waiting, and retries `cmd.json` lock writes in the Progress window so Cancel clicks are never dropped.

**Core Engine, Networking, Proxy/VPN & Protocol Fixes (`src/sysproxy.rs`, `src/engine.rs`, `crates/cx-engine`, `src/ftp.rs`, `src/torrent.rs`, `src/video.rs`, `src/selfupdate.rs`, `src/native_host.rs`)**
- **Zero UTF-8 Crash Guarantees**: Eliminated char-boundary slicing panics on non-ASCII/Unicode filenames, FTP replies, YouTube JS parsing, log rotation, and Debrid error messages.
- **Hardened Proxy / SOCKS5 / VPN / IPv6 Routing**: Added RFC 3986 percent-encoding/decoding for proxy passwords containing `@`, `:`, `/`, `#`, spaces; fixed `<local>` bypass leaking IPv6 literals; bracketed IPv6 in TCP/HTTP CONNECT/SOCKS5 handshakes with timeouts; prevented silent direct fallback on unsupported proxy schemes; fixed Windows default `fAutoDetect` breaking VPN adapter binding and stalling Tokio workers; fixed BitTorrent UDP tracker IP leaks when an HTTP/SOCKS proxy is active; fixed `yt-dlp` Direct/bypass handling and avoided breaking `ffmpeg` with `socks5h://` in `HTTP_PROXY`.
- **Zero Task Leaks & Zero Sidecar Collisions**: Fixed `run_dce` detached 100ms polling task leak on Cancel/Pause; converted HLS, DASH, and BitTorrent workers to `JoinSet`; switched `.dcpart`/`.dcmeta`/`.dcftp`/`.hls*` sidecars from extension-replacing to suffix-appending (`video.mp4.dcpart` vs `video.mkv.dcpart`); validated `Content-Range` on every HTTP `206` response; fixed `RateLimiter` global `0` wiping out per-download caps; hardened remote ZIP extraction with streaming size cap & CRC-32 verification; added WebP thumbnail decoding (`image` `"webp"` feature) and fixed single Instagram Reel permalink classification.
- **FTP, BitTorrent, Self-Update & Native Host Hardening**: Threaded credentials/proxies into segmented FTP and auto-reconnected dead FTP control channels; added BitTorrent tracker peer SSRF filtering and peer pool replenishment; fixed Windows self-update rollback & temp folder cleanup; hardened `--referer` validation and `site_rules.json` atomic updates.

**Installer, Uninstaller, Browser Extension & CI Fixes (`src/installer.rs`, `src/browser_ext.rs`, `build.rs`, `browser-extension/`, `.github/workflows/portable.yml`)**
- **Clean Uninstall & Upgrade Reliability**: Uninstaller now unregisters `NativeMessagingHosts` before `taskkill` (preventing browser respawn locks), deletes `.crx`/`.xpi`/`*.dcold`/legacy keys cleanly, and triggers self-deletion even when closed via `X`/`Alt+F4`. Setup now persists unchecked "Start with Windows" into `ui.json`, preserves custom install directories and existing CRX3 origins across upgrades, parses per-protocol Windows `ProxyServer` strings accurately, requires a fresh post-install extension heartbeat, and embeds separate PE `OriginalFilename` metadata per binary.
- **Browser Extension MV3 & Cross-Browser Fixes**: Fixed Web Worker / Service Worker HLS/DASH sniffing (`tabId < 0` with web origin), scoped `cookiesFor()` to each tab's cookie store (fixing Incognito/Private & Firefox Container auth and privacy), fixed truthy `-1` `fileSize` check, fixed Chromium `Content-Disposition` filename race, eliminated per-iframe native-host ping storms, persisted active browser downloads in `storage.session` + `alarms` reconnect backup, fixed `F5` reload vs `#hash` media tracking, and fixed Firefox popup Clear persistence.
- **CI & Packaging**: Eliminated parallel Mozilla AMO signing race, added automated version-sync checks, tightened workflow permissions, and fixed packaging script edge cases.

---

## Included from 1.4.4 — Massive RAM Reduction (~85% Lower Idle Memory) & Multi-Download Stability Fixes

## What's new in 1.4.4

**Massive RAM & GPU Driver Bloat Fix (`src/gpu.rs`, `src/main.rs`, `src/tray.rs`, `crates/cx-engine`)**
- **Eliminated 420+ MB of Redundant Graphics Drivers**: Removed simultaneous Vulkan + DX12 adapter enumeration and the duplicate `wgpu` probe instance that forced Windows to load AMD Vulkan (`amdvlk64.dll` 92 MB), NVIDIA OpenGL (`nvoglv64.dll` 41 MB), NVIDIA Shader Compiler (`nvgpucomp64.dll` 110 MB), NVIDIA DX12 (`nvwgf2umx.dll` 89 MB), and AMD DX12 (`amdxc64.dll` 70 MB) all into the same process at startup. CX Downloader now initializes **DX12 `LowPower` directly** with `MemoryHints::MemoryUsage`, keeping discrete GPUs completely untouched and drastically reducing RAM.
- **8× Smaller Engine Write Buffers & Leaner Pools**: Reduced `cx-engine` per-connection write buffer from `1 MiB` to `128 KiB` (saving ~140 MB during multi-file downloads with identical disk throughput) and reduced idle HTTP connection pool cap from `64` to `16`.
- **Leaner Runtime & Automatic Tray Working-Set Trim**: Capped Tokio worker threads to `4` (down from 16–24 idle worker threads on multi-core CPUs), added automatic Windows `SetProcessWorkingSetSize` trimming when parking into the system tray or finishing a download batch, and pruned old stale `job-*.lock` files at startup.

**Multiple-Item Download Stability Overhaul (`src/app.rs`, `src/engine.rs`, `src/settings.rs`)**
- **Strict Concurrency Enforcement (`start_or_queue`)**: Fixed `check_wake`, bulk `Resume`, RSS auto-downloader, Remote API, Add URL, and batch queue paths bypassing `max_concurrent` and launching 10–20 simultaneous downloads at once. Every path now respects the concurrent download cap (default `3`, adjustable `1–64`) and pumps queued items smoothly via `fill_next()`.
- **No More Filename Collisions or Silent Overwrites**: Added `unique_dest_filename()` across playlists, Instagram Multi-Reels, and multi-link batches (and fixed queued-item clash detection) so two concurrent downloads never write to the same output file / `.dcpart` journal or overwrite each other.
- **No More Popup Storms**: Batch/playlist downloads no longer spawn 5–20 simultaneous `--progress` or `--complete` OS windows (which previously multiplied RAM usage and flooded the desktop). Single interactive downloads still pop the IDM progress window automatically, and double-clicking any row opens it anytime.
- **Built-In `yt-dlp` Concurrency Gate (`YTDLP_SLOTS`, max 2) & Adaptive Connection Scaling**: Caps simultaneous `yt-dlp` subprocesses to 2 (preventing Python/PyInstaller RAM spikes and YouTube/Instagram HTTP 429 rate-limit blocks) and adaptively shares a ~48-socket budget across simultaneous transfers so routers and VPN tunnels never choke.

---

## Included from 1.4.3 — Cancel Download Everywhere, Universal VPN / SOCKS5 / Local Tunnel Hub & IDM Controls

## What's new in 1.4.3

**Cancel Download Everywhere (with Clean Partial File Cleanup)**
- **Progress Window (`src/progress.rs`)**: Added a dedicated red **Cancel** button right alongside **Pause / Resume / Retry** and **Close** on Downloading, Queued, Paused, and Failed states — immediately aborts the transfer, deletes incomplete `.part`/`.dcpart`/`.ytdl`/journal files, removes the unfinished item, and closes the progress window.
- **Main Window (`src/app.rs`)**: Added a **Cancel** button in the main Toolbar, **Cancel download** in the right-click context menu, instant inline hover **Pause/Resume + Cancel (×)** mini buttons right on active/queued/paused rows, **Cancel** inside the Details dialog, **Cancel Analysis** while `yt-dlp` probes videos/playlists, and **Tasks → Cancel selected / Cancel all active**.
- **Windows File-Lock Fix**: `cancel_and_delete()` and `remove_file()` now abort the active task / `yt-dlp` handle *before* removing partial files, with automatic background retry so Windows never leaves orphaned locked `.part` files.

**Universal VPN, SOCKS5 & Any-Tunnel Connectivity (`src/sysproxy.rs`, `src/engine.rs`, `src/ftp.rs`, `src/torrent.rs`, `src/settings.rs`)**
- **IDM-Style Proxy / SOCKS5 & VPN Hub** (**Settings → Download Engine → Network, Proxy / SOCKS5 & VPN**):
  - **Connection Modes**: `Auto` (System Proxy + VPN TUN + Verified Local SOCKS5 Tunnels), `System` (Windows IE/WinHTTP/PAC/env), `Manual` (separate **Protocol** `SOCKS5h / HTTP / HTTPS / SOCKS4a`, **Host**, **Port**, **Username**, **Password**, and **Bypass / Exceptions** list), and `Direct`.
  - **Local SOCKS5 / HTTP Tunnel Auto-Detection & Scanner**: Automatically detects active verified local SOCKS5 tunnels (v2rayN `10808`, Clash/Mihomo `7890`/`7897`/`7891`, Shadowsocks/SSH `-D` `1080`, NekoBox/NekoRay `2080`, Hiddify `12334`, Tor `9050`/`9150`) via real RFC 1928 handshakes — even when Windows System Proxy is turned off — plus a 1-click **Scan Local Tunnels** button and **Get from System** button.
  - **Live VPN / TUN Adapter Detection & Interface Binding**: Detects WireGuard, Wintun, OpenVPN, TAP-Windows, Cloudflare WARP, ProtonVPN, NordLynx, Tailscale, ZeroTier, Sing-box/Clash TUN, AnyConnect, FortiGate, and GlobalProtect via Windows `GetAdaptersAddresses`; displays live **`● VPN: <Name>`** or **`● Proxy: ...`** in the bottom status bar and lets you optionally bind direct traffic to any specific VPN adapter IP.
  - **Live Connection Tester**: Click **Test Connection** to verify your active VPN/SOCKS5/Proxy route, live exit IP, and latency in milliseconds.
- **100% Unified Tunnel Routing**: Wired every single HTTP client (`engine`, `video`, `helpers`, `selfupdate`, `native_host`, `rss`, `debrid`, `installer`), `yt-dlp` (`--proxy` + `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY` env for internal `ffmpeg`), **FTP/FTPS** control & data connections, and **BitTorrent** trackers + peer TCP sockets through the unified SOCKS5 / HTTP CONNECT / VPN layer.

**IDM-Style Quality-of-Life Controls (`src/app.rs`, `lang/bn.json`)**
- **Clickable Bottom Status Bar Pills**: Click **`● VPN / Proxy`** to jump straight into **Settings → Network**, and click **`⚡ Unlimited / Limit`** to cycle live IDM speed limits (`Unlimited → 500 KB/s → 2 MB/s → 5 MB/s → 10 MB/s`, right-click for Unlimited).
- **Menus & Shortcuts**: Exposed **Drop Basket (Floating)** and **Mini Speed Bar** in **Tools**, added **Resume all / Pause all / Cancel all active / Toggle Speed Limiter** in **Tasks**, and added **`Ctrl+V`** (instant paste URL into Add Download) & **`Ctrl+N`** keyboard shortcuts.

---

## Included from 1.4.2 — Proxy / SOCKS5 & VPN Routing Fix, Instagram Multiple Reels Downloader & UI Bug Fixes

## What's new in 1.4.2

**Proxy / SOCKS5 & Live VPN Client Speed Fix (`src/sysproxy.rs`, `src/engine.rs`, `src/winreg.rs`, `Cargo.toml`)**
- **Native SOCKS5 / SOCKS5h / SOCKS4 Support**: Added the `socks` feature to `reqwest` in both `cx-downloader` and `cx-engine`, normalizing `socks5://` to `socks5h://` (remote DNS resolution through the proxy/VPN to prevent ISP DNS poisoning).
- **Live Windows System Proxy Detection (No Restart Needed)**: Fixed `src/sysproxy.rs` throwing away Windows fixed System Proxy (`lpszProxy` / `ProxyEnable` / `ProxyServer` / `ProxyOverride`), added `socks=` scheme parsing and `<local>` / wildcard bypass matching, and replaced the startup-only `OnceLock` with a 3-second live cache so connecting or disconnecting Clash, v2rayN, Sing-box, Shadowsocks, Psiphon, or Windows Proxy takes effect immediately.
- **Full Speed Over VPN & Proxy**: Stopped forcing `local_address(0.0.0.0)` when any proxy is active, stopped `pinned_client()` from bypassing an active system proxy to stale ISP IPs, routed `yt-dlp`, helper downloads, thumbnails, and self-updater through the live proxy, and added live Proxy status readouts in both the main window status bar and **Settings → Download Engine → Network**.

**Instagram Multiple Reels Downloader (`src/video.rs`, `src/app.rs`)**
- Added an **Instagram Multi-Reels** batch mode right inside the Video Downloader modal: paste multiple Reel/Post links at once (one per line, space/comma separated, or append one-by-one with `+ Paste Link`) to instantly load all deduplicated reels into the interactive checkbox selector with quality choice, Chrome/Edge/Firefox/Brave cookies, and optional `01 - Title` numbering.
- Added automatic collection detection and shortcode URL resolution for Instagram creator reels tabs (`https://instagram.com/<username>/reels/` and `/reels/audio/<id>/`).

**Desktop UI Bug Fixes (`src/app.rs`, `src/dm.rs`, `src/settings.rs`)**
- Fixed Light-mode invisible white-on-white CX monogram logo (`src/dm.rs` now tints to `pl().txt`).
- Fixed Video Downloader modal clipping its bottom action buttons on large playlists/multi-reel batches by making the middle body scrollable while pinning the footer.
- Fixed scrolled-out phantom hit rectangles stealing clicks inside `ScrollArea` containers (Video Reels/Playlist picker, Sidebar Navigation, and Queues Next-Up list).
- Fixed broken `□` glyph on thumbnail placeholders (`crate::fonts::icon(24.0)` instead of proportional font).
- Fixed Duplicate Download, Trim Media, and ZIP Contents modals (`Order::Foreground`, responsive auto-height, wrapping chips, modal backdrop blocking).
- Eliminated semi-transparent desktop ghosting on modals (`opaque` Fluent cards) and synced toolbar `Resume / Pause / Stop All` visual enabled states with actual queue state.

---

## Included from 1.4.1 — CRX3 Drag-and-Drop Extension, Live Health Banner & Permanent Firefox XPI Signing

## What's new in 1.4.1

**Single-File CRX3 Drag-and-Drop Extension (`scripts/pack_crx.py`, `src/browser_ext.rs`)**
- Automatically builds and cryptographically verifies a Chromium **CRX3** (`CXDownloader-Extension.crx`) package alongside the unpacked extension folder inside Windows Setup, Portable ZIP, and GitHub Releases.
- Added a pure-Rust CRX3 protobuf header parser (`parse_crx3_extension_id`) so CX Downloader automatically registers BOTH the pinned unpacked ID and the `.crx` file's cryptographic ID in Chrome/Edge/Brave/Opera/Vivaldi native messaging manifests.
- Clicking **Install Extension (.crx)** opens the primary browser's Extensions page and highlights `CXDownloader-Extension.crx` in File Explorer for instant drag-and-drop (while also copying the unpacked folder path to clipboard as a fallback).

**Live Auto-Detect Connection & Health Banner (`src/settings.rs`, `src/installer.rs`, `src/native_host.rs`, `browser-extension/bridge.js`)**
- The browser extension's `hello` handshake now reports live `extVersion`, `browser`, `vpnSafe` (no `proxy` permission), and `incognitoAllowed` status directly into `ext_heartbeat.json` without delay.
- Both **Settings → Browser Integration** and the **Windows Setup Wizard** Finished screen auto-poll every second and flip instantaneously to **`✓ Extension Connected`** the moment your browser loads the extension — showing VPN conflict safety and Private/Incognito access status.

**Firefox Permanent Signed `.xpi` Pipeline (`scripts/sign_firefox.py`, `browser-extension/manifest-firefox.json`)**
- Migrated Gecko add-on ID from `@example` to `cx-downloader@cathaxor.github.io` (while keeping legacy IDs in `allowed_extensions` for seamless upgrades).
- Added automated Mozilla AMO unlisted signing (`web-ext sign --channel=unlisted` via `AMO_JWT_ISSUER` / `AMO_JWT_SECRET` in local or GitHub Actions builds) and automatic `META-INF/mozilla.rsa` detection so signed `.xpi` builds open directly in Firefox for permanent 1-click installation across restarts.

---

## Included from 1.4.0 — Direct File-Hoster Resolvers, Playlist Picker, FFmpeg Trim/GIF, Live Speed Graphs & Defender Auto-Scan

## What's new in 1.4.0

**Repository Cleanup & Branding Polish**
- Removed stray/foreign upstream files (`remade-submission/`, `examples/input_probe.rs`, outdated `docs/STORE_LISTING.md` and `docs/ROADMAP.md`) and updated remaining repository links (`crates/downloadcraft-engine/README.md`, `crates/downloadcraft-engine/src/lib.rs`, `PORTABLE-BUILDS.md`, `src/autostart.rs`).
- Completed the built-in Bengali (`বাংলা`) translation in `lang/bn.json` covering all UI panels, Settings cards, and new v1.4.0 features.

**Windows Defender Auto-Scan (`src/defender.rs`)**
- Added silent background scanning via Microsoft Defender (`MpCmdRun.exe`, preferring the newest `Platform\<ver>\MpCmdRun.exe` build with `CREATE_NO_WINDOW`) for finished executables, installers, scripts, and archives.
- Configurable toggle in **Settings → Download Engine → On completion**, plus on-demand right-click **Scan with Windows Defender** on any finished download.

**Direct File-Hoster Resolvers (`src/hosters.rs`, `src/engine.rs`)**
- Added native direct-download resolvers for **MediaFire**, **Pixeldrain**, **Gofile** (guest token + session cookie), **Buzzheavier** (`hx-redirect`), and **1Fichier** alongside Google Drive — wired cleanly into both size probing and multi-connection downloads.

**Playlist Selective Picker UI (`src/app.rs`)**
- Upgraded the Video Downloader modal with an interactive **Playlist Selector** when analyzing YouTube playlists or channels: individual video checkboxes, **Select All / Select None**, and optional **`01 - Title`** file numbering.

**Live Speed Graphs & Multi-Segment Visualizer (`src/app.rs`, `src/progress.rs`)**
- Added a real-time translucent area speed sparkline right inside the main window's bottom status bar.
- Upgraded the standalone progress window's Speed tab with a translucent shaded area curve + `now` / `avg` / `peak` readouts, and added an IDM-style multi-segment byte-range visualizer bar when parallel connections are active.

**Built-In FFmpeg Quick Tools (`src/app.rs`)**
- Extended the right-click **Convert** submenu on completed media with **Convert to GIF (10s clip)** (palettegen/paletteuse) and an interactive **Trim video / audio…** modal (`Start`–`End` timestamps, fast `-c copy` stream cut or MP3 audio export).

**Duplicate Detection, Missing-File Cleanup & Backup/Restore (`src/app.rs`, `src/model.rs`, `src/settings.rs`)**
- Added a **Duplicate Download** dialog (*Open Existing / Re-download / Download as Copy*) whenever adding an already-tracked URL, plus **Tasks → Clean missing files** to remove completed rows whose files no longer exist on disk.
- Added 1-click **Export Backup (.json)** and **Import Backup (.json)** in both the **File** menu and **Settings → Updates** to portably back up and restore `ui.json`, `queue.json` (with transient session cookies stripped), and `rss.json`.

---

## Included from 1.3.2 — Full-Suite Security, Engine, UI & Extension Audit Release

## What's new in 1.3.2

**Security, Protocol & Archive Hardening**
- **BitTorrent & Magnet Engine (`src/torrent.rs`, `src/model.rs`)**: Sanitized single-file `info.name` against path traversal, enforced 64-level bencode depth & overflow checks, strict `is_torrent` vs `is_local_torrent_file` separation (rejecting UNC/SMB paths from remote sources), randomized BEP 15 UDP transaction IDs + reply validation, BEP 9 metadata length & deadline validation, bounds-checked `MSG_HAVE` bitfield allocation (preventing OOM), peer stall deadlines, clean pause support (no longer marking paused torrents as Failed), and recursive directory byte counting so completed multi-file torrents reliably finish as `Completed`.
- **FTP/FTPS, Archives, Google Drive, Debrid & RSS (`src/ftp.rs`, `src/archive.rs`, `src/gdrive.rs`, `src/debrid.rs`, `src/rss.rs`)**: Blocked FTP CRLF/NUL command injection & PASV SSRF to private/loopback/link-local hosts, added 30s timeouts & bounded 16 KiB reply reads, honored saved site logins; hardened 7z solid-archive drain limits & RAR symlink/size enforcement; moved AllDebrid/Premiumize API tokens out of URL query strings with secret scrubbing on error messages and cleared origin cookies/headers before Debrid CDN downloads; capped RSS feeds (10 MiB / 30s), fixed XML entity double-unescaping, CDATA handling, unique feed IDs, and newest-GUID polling; fixed Google Drive multi-form confirmation scanning, Drawings export URLs, and 429/5xx handling.
- **Self-Updater, Installer, Native Host & Remote Dashboard (`src/selfupdate.rs`, `src/installer.rs`, `src/native_host.rs`, `src/remote.rs`, `src/main.rs`)**: Enforced mandatory SHA-256 checksum verification + trusted GitHub URL + 200 MiB download / 300 MiB zip-bomb limits + symlink-safe cleanup in `selfupdate.rs`; switched shortcut creation to environment variables (zero PowerShell quoting bugs), removed `%*` from `.bat` native-host launchers (preventing `&`/`|` command injection on Windows usernames), fixed Uninstaller error/retry UI & safe `bin/` cleanup; added OS-seeded PINs, constant-time comparison, per-IP brute-force lockout (`429`), 32-connection semaphore, `watch` shutdown channel, and strict `/api/add` URL validation to Remote Dashboard; tightened CLI mode dispatch to `args[1]` and guarded 1 MiB native-messaging frames + heartbeats.

**Download Engine & Media Extraction (`src/engine.rs`, `src/video.rs`)**
- Fixed `is_video_url()` to use strict `url::Url` host matching (preventing `x.com` from falsely matching `dropbox.com`/`firefox.com`/`netflix.com`) and added `--` terminators before all `yt-dlp` URL arguments.
- Restored YouTube native-engine fallback when `yt-dlp` fails, propagated cancellation & real `yt-dlp` errors, preserved real audio extensions (`.mp3`/`.m4a`/`.opus`) on audio-only downloads, added HLS/DASH segment timeouts and capped HLS probe storms (>256 segments), claimed destination locks in `download_dash`, persisted scrubbed cross-host headers across fallback retries, and eliminated redundant concurrent helper fetches.

**Desktop UI, Settings & Companion Windows (`src/app.rs`, `src/settings.rs`, `src/confirm.rs`, `src/links.rs`, `src/gpu.rs`, `src/browser_ext.rs`)**
- Fixed draggable manual sliders (`slider_cap`), implemented the Queues *"When queue finishes"* dropdown menu, enabled OS `"system"` theme detection, fixed live speed-limit updates, synced `add_conns` with `connections_default`, fixed title-bar restart chip & `"Updating…"` state, fixed About License/Credits links, and fixed `start_probe` magnet disconnect lock.
- Fixed destructive truncation of `folder_rules` (8 → 32) and `speed_windows` (6 → 24) across `app.rs` & `confirm.rs`, added **Simultaneous downloads (1–64)** slider in `Settings → Download Engine`, fixed Windows Startup toggle persistence, multi-digit `slider_row` editing, unique `window_row` IDs, persistent `open_gfx`/`open_lang` cards, `ZIP/RAR/7z` checkbox layout, `plugin_card_ffmpeg` state, masked Debrid API key input, cached 2s polling for IP/browser/extension checks, and proper `explorer.exe /select,"<path>"` quoting for paths with spaces.

**Browser Extension (`browser-extension/`)**
- Eliminated YouTube Trusted Types CSP crash by replacing `innerHTML` on in-page connection badges with pure DOM construction; added full Light/Dark theme support to the floating video bar & panel buttons and stripped duplicate extensions on `.vtt` subtitles.
- Decoupled video detection toggle (`detectionOn`) from regular file downloads (`autoCapture`), fixed `onCreated` → `onDeterminingFilename` filename race, updated `appPrefs` immediately on popup setting changes (up to `10,000,000 KB`), added Firefox `pageFetch` cross-browser messaging, Firefox `captureAttachmentResponse` filters, DASH `SegmentTimeline r="-1"` support, safe URL hostname parsing in the Downloads tab, consistent YouTube browser-mode counts, idle offscreen document closing, and accurate `DCBridge` disconnect badges.

---

## Included from 1.3.1 — Verified Windows Setup Installer, Unlimited Downloads & Universal Smooth Video

## What's new in 1.3.1

**Hardened All-in-One Windows Setup Installer (`CXDownloader-Setup-1.3.1.exe`)**
- **Verified Embedded Payload Priority**: Standalone `CXDownloader-Setup-1.3.1.exe` now always installs its verified embedded `cx-downloader.exe`, local `browser-extension`, and offline-ready `yt-dlp.exe` payloads first instead of accidentally picking up stale files sitting in `Downloads`.
- **Standalone Firefox MV3 Manifest Support**: Embedded `manifest-firefox.json` directly into `cx-installer` so `browser-extension-firefox/` is staged with a valid Gecko MV3 manifest even when `Setup.exe` is run completely standalone.
- **Zero-Lock Upgrades & Complete Shortcuts**: Added 3× antivirus-lock retry + `.dcold` atomic swap in `safe_replace_file` (also used for `uninstall.exe`), set `WorkingDirectory` on Desktop & Start Menu shortcuts, synced stage-by-stage progress reporting, removed all Chrome Web Store registry clutter, and verified end-to-end extension staging & replacement with isolated installer unit tests.

---

## Included from 1.3.0 — Unlimited Downloads & Universal Smooth Video

## What's new in 1.3.0

**Zero-Setup Portable Release & Local-First Browser Extension**
- **Removed `CXDownloader-Setup` Installer Binary**: Eliminated the separate Windows setup wizard (`cx-installer` / `CXDownloader-Setup-*.exe`) in favor of a clean, instant-run portable bundle (`cx-downloader.exe` + bundled `bin/yt-dlp.exe` + local `browser-extension/`).
- **No Chrome Web Store Upload Needed**: Removed store-ID registry scaffolding and web-store messaging in favor of fast, 1-click local primary-browser extension loading right from `Settings → Browser Integration`.

**Universal Smooth Video Downloads (1,800+ Sites, HLS/DASH, 4K/8K)**
- **Direct Routing & Universal `yt-dlp` Fallback**: Automatically routes Facebook (Watch/Reels/Videos/Share), Twitch, Dailymotion, Bilibili, Rumble, Kick, SoundCloud, Bandcamp, Pinterest, Threads, Odysee, Streamable, VK, OK.ru, Rutube, Loom, Douyin, Niconico, TED, and more straight to `yt-dlp` + `FFmpeg`, AND falls back to `yt-dlp` for ANY of 1,800+ HTML video sites or complex HLS/DASH manifests when native scraping cannot resolve them.
- **Lifted HLS/DASH Stream Caps**: Raised HLS segment ceiling from `2,000` → `100,000`, rotating AES-128 key ceiling from `8` → `1,000`, parallel segment concurrency up to `16`, and added automatic `yt-dlp` + `FFmpeg` fallback for complex DASH manifests (varying timelines, timeline gaps, live/dynamic DASH, `EXT-X-MAP BYTERANGE`).
- **Rock-Solid Resumable Video Transfers**: Added `--continue`, `--fragment-retries 15`, `--retry-sleep fragment:exp=1:5`, `--extractor-retries 5`, `--file-access-retries 10`, up to `16` concurrent fragments, removed unconditional `--abort-on-unavailable-fragments` so a single hiccuping fragment never aborts long movies, raised Video Downloader analysis timeout to `180s`, added 8K (`4320p`) labels, and removed the `200`-video playlist truncation cap.

**Zero Artificial File Download Limitations**
- **Capture Every File Size & Every File Type**: Changed default minimum capture size from `100 KB` → `0 KB` everywhere (and fixed the `0 || 100` JS bug in `background.js`), expanded click-capture, link-list, category, MIME, and ZIP-family recognition to cover APKs/XAPKs, IPAs, MSIX, Torrents, disk images (ISO/IMG/VHD/VMDK/OVA), modern archives (ZST/LZ4/LZMA/CAB), eBooks, Office docs, creative assets, and direct `.html` file downloads.
- **Cross-Host CDN Redirect Recovery**: Raised redirect limit (`10` → `25`) and added automatic safe retry without origin-scoped `captured_headers` when a CDN redirects across domains (zero credential leak + zero failed CDN redirects).
- **Lifted Performance & Resilience Ceilings**: Raised parallel connections (`1–64`), concurrent downloads (`1–64`, default `5`), retries (`1–100`, default `10`), timeout (`5–3,600s`, stall guard up to `600s`), speed limit slider (`0` = unlimited, up to `250 MB/s`), per-host cap (`0–128`, default unlimited), presigned URL length (`16 KB`), batch/playlist capacity (`50,000`), and removed premature retry ceilings while bytes are actively advancing on multi-gigabyte transfers.

---

## Included from 1.2.2 — Silky Extension UI & Primary Browser Auto-Setup

## What's new in 1.2.2

**Silky-Smooth Browser Extension UI (Popup, Welcome & In-Page Video Bar)**
- **True Fluent Slate Dark & Light Theme**: Fixed `rank.js` dark tokens overriding `popup.html` with pure `#000000` and breaking Light mode contrast; unified Popup, Welcome page, In-Page floating video bar, and Quality Picker panel to crisp Fluent Slate (`#0d1117` / `#131924`) + Electric Blue (`#2563eb` / `#38bdf8`).
- **Fluid Micro-Interactions**: Added GPU-composited `cubic-bezier(0.22, 1, 0.36, 1)` transitions, smooth view fade-in, dropdown pop-in, spring toggle switches, glassmorphic `backdrop-filter: blur(14px)` floating video bar, Electric Blue primary download buttons, and gradient progress bars.

**IDM-Style Primary Browser Detection & Auto-Setup (`src/browser_ext.rs`)**
- **Primary Browser Auto-Detection**: Automatically detects the user's default Windows browser (`Chrome`, `Edge`, `Brave`, `Opera`, `Vivaldi`, `Firefox`) from `UrlAssociations\https\UserChoice`.
- **Official External Extension Registry Support**: Supports compile-time Chrome Web Store (`CX_CHROME_STORE_ID`) and Microsoft Edge Add-ons (`CX_EDGE_STORE_ID`) IDs to register official `update_url` registry entries automatically (the exact mechanism IDM uses), with clean removal on uninstall.
- **1-Click Primary Browser Extension Setup**: Added checked-by-default primary browser extension setup on the Setup Wizard Finish screen and a prominent **Primary Browser Quick Install** card in `Settings → Browser Integration` — registers the native host, opens the primary browser straight to its store/extensions page, copies the extension folder path to the clipboard, and highlights the folder in Explorer for instant drag-and-drop or `Load unpacked → Ctrl+V`.

---

## Included from 1.2.1 — Zero-Conflict Browser Extension (VPN & Multi-Extension Safe)

## What's new in 1.2.1

**Zero-Interference Browser Extension Architecture**
- **Removed `"proxy"` Permission (`manifest.json`)**: VPN extensions (Urban VPN, Browsec, Windscribe, ProtonVPN, NordVPN, ExpressVPN, Surfshark, Hola, TouchVPN, SwitchyOmega, etc.) scan for other extensions requesting `"proxy"` and automatically disable them or force Chrome conflict banners. Removing `"proxy"` completely eliminates all VPN conflicts — while CX Downloader Desktop continues reading Windows/macOS/Linux system proxy & PAC natively.
- **Made `"downloads.ui"` Strictly Opt-In (`optional_permissions`)**: CX Downloader no longer claims exclusive control over Chromium's download bubble/shelf unless the user explicitly enables *"Hide browser download bubble"* in the popup settings (and releases/revokes the permission when turned off), preventing conflicts with other download managers and UI extensions.
- **Isolated Downloads, `webRequest` & `page-hook.js`**:
  - Downloads initiated by any other extension (`item.byExtensionId`) or non-HTTP URLs (`blob:`, `data:`) are released synchronously in `onDeterminingFilename` and never paused, cancelled, or hijacked; added a 4-second watchdog so Chrome's filename pipeline can never stall.
  - All `webRequest` listeners (`background.js` & `bridge.js`) now ignore traffic initiated by other extensions (`chrome-extension:`, `moz-extension:`) and background worker requests (`tabId < 0`).
  - Made MAIN-world `page-hook.js` non-enumerable and stream-safe (skips extension URLs, SSE `text/event-stream`, binary/opaque responses) and made `content.js` respect `ev.defaultPrevented` and `autoCapture`.
- **Unit Test Coverage**: Added `browser-extension/isolation.test.js` (164/164 extension tests passing).

---

## Included from 1.2.0 — Bundled Media Engine & Automatic Package Auto-Updater

## What's new in 1.2.0

**Zero-Config Master Download Manager Media Engine (`yt-dlp`, `FFmpeg`, `ffprobe`, `Deno` JS Runtime)**
- **Bundled `yt-dlp` Included Out-of-the-Box**: `CXDownloader-Setup-1.2.0.exe` now embeds the latest official `yt-dlp.exe` directly inside the installer, and Windows Portable ZIP, macOS Universal `.app`, and Linux DEB/RPM/AppImage packages ship `yt-dlp` pre-bundled in `bin/` so 1000+ video & subtitle sites work immediately — even offline.
- **Automatic Setup Wizard Media Engine Installer**: During installation, `CXDownloader-Setup-1.2.0.exe` extracts bundled `yt-dlp.exe` and automatically checks for & installs missing `FFmpeg` + `ffprobe` and portable `Deno` JS Runtime (skipping anything already installed on your PC) with a real streaming MB/percentage progress bar — offline-safe so installation never fails without internet.
- **Automatic Background Bootstrap & Daily Auto-Updater**: On launch, CX Downloader silently verifies your media packages, auto-installs any missing managed helper (`yt-dlp`, `FFmpeg`, `Deno`) with live progress in the bottom status bar (`⟳ Installing yt-dlp 48%`), and checks rate-limit-free GitHub release redirects every 24 hours to hot-swap newer `yt-dlp` / `FFmpeg` releases automatically in place.
- **Fixed Cold-Start & Defender Verification Failures**: Increased executable `--version` timeout from 5s → 20s (preventing PyInstaller `yt-dlp.exe` cold starts under Windows Defender from being falsely killed and deleted), added PE/ELF/Mach-O magic-byte verification, Defender-lock retry on atomic renames, automatic retries on interrupted helper downloads, auto-install of `FFmpeg` on Convert actions, live progress in the Video Downloader modal, and a new **Media Engine Auto-Setup** card with 1-click **Install / Update All Packages** in `Settings → Plugins`.
- **CLI Fix**: `cx-downloader helpers --install-ffmpeg` now works natively on Windows, macOS, and Linux, plus new `cx-downloader helpers --install-all`.

---

## Included from 1.1.0 — Modern Fluent / Linear Redesign

## What's new in 1.1.0

**Complete Modern Fluent / Linear Dark & Light Design System**
- **Spacious Edge-to-Edge Workspace (`1120×660`)**: Eliminated cramped nested box-inside-box frames in favor of a clean borderless `216px` left navigation rail, crisp 1px hairline dividers, layered deep-slate Dark (`#0d1117` / `#11161f` / `#0e131b`) and crisp Light themes, and cohesive Electric Blue (`#2563eb` / `#38bdf8`) brand accents.
- **Smooth Anti-Aliased Icons & Full Labeled Toolbar**: Replaced jagged stroke vectors and unlabeled mystery buttons with smooth bundled Material Icons + clear labels (`+ Add URL`, `Resume`, `Pause`, `Stop All`, `Delete`, `Video`, `Queues`, `Grabber`, `Settings`), with subtle cyan highlight on Video and red hover accent on Delete.
- **Always-Visible Inline Search & Clean Table**: Replaced the shrinking search circle with a permanent `210px` inline search field in the title bar, switched table headers to clean uppercase typography (no cluttered header icons), expanded row height to an airy `44px`, and styled inline status dots without bulky capsule pills.
- **Open Actionable Empty State**: Replaced the awkward boxed empty screen with an open, balanced hero canvas featuring direct `+ Add Download URL` and `Video Downloader` buttons.
- **Unified Dialogs, Settings, Extension & Remote Dashboard**: Upgraded Add Download, Download File Info, Video Downloader, Details, About, Download All Links, Settings (`760×560`), Windows Setup Wizard, Browser Extension popup, and Remote Web Dashboard to share the exact same Fluent Slate + Electric Blue design tokens and crisp `5px–6px` geometry.

---

## Included from 1.0.3 — Universal Low-Power / Zero-GPU Engine & Seamless Installer

## What's new in 1.0.3

**Universal Graphics Optimization (Works Smoothly With or Without a GPU)**
- **Zero Discrete GPU Drain (`src/gpu.rs`)**: Windows builds now render via DirectX 12 (`wgpu`) with strict integrated-GPU priority (Intel UHD/Iris, AMD Radeon iGPU), keeping discrete NVIDIA/AMD cards completely idle (0% usage, 0 MB VRAM).
- **Runs on Old PCs, VMs & No-GPU Machines**: Automatically falls back to Windows' built-in Microsoft Basic Render Driver (WARP CPU software rasterizer) when no hardware GPU is available, and falls back to OpenGL (`glow`) on legacy Windows without DX12/Vulkan.
- **CPU Software Mode Toggle (`Settings → Appearance`)**: Optional 1-click **CPU Software Rendering (0% GPU)** toggle (and `--software` CLI flag / `CX_SOFTWARE_RENDER=1`) for guaranteed 0% GPU usage on any machine.
- **Eliminated GPU Repaint Spins**: Fixed unlimited-FPS `request_repaint()` loops during Video analysis, Site Grabber crawling, and file probing; throttled progress window repaints (`30ms` → `150ms`) and idle/tray wake intervals (`2s–3s`), with MSAA/depth/stencil buffers disabled (`0`) across all windows.

**Sharp, Professional UI & Crisp Vector Iconography**
- **Crisp Architectural Geometry**: Eliminated overly-rounded capsule/pill blobs across the main window, status column, sidebar, Settings cards, Download All Links chips, and Setup Wizard (`4px–6px` precision desktop corners instead of puffy pills).
- **Uniform Lucide-Style Vector Icons**: Replaced mismatched font glyphs across the toolbar and table headers with pixel-clean stroke vector icons — fixing the duplicate Pause / Stop All icon bug and the oversized solid Date calendar icon.
- **Fixed Visual Bugs Across Dialogs**:
  - Fixed `CX` monogram overlapping the `Download File Info` title (`src/dm.rs` + `src/confirm.rs`) and clipping edges in the Progress window.
  - Fixed the white-on-white `Hide web pages` toggle switch in `Download all links` (`src/links.rs`).
  - Fixed icon font rendering on the Windows Startup status badge in Settings (`src/settings.rs`).
  - Fixed sidebar active text contrast in Light mode and removed harsh hover outline boxes.

**Seamless Auto-Close Installer (`os error 32` Fix)**
- **Auto-Close Running Instances**: `CXDownloader-Setup-1.0.3.exe` now cleanly closes running background/tray `cx-downloader.exe` instances before upgrading, and safely renames locked executables aside (`.dcold`) so Windows `os error 32` sharing violations can never block an upgrade.
- **Polished Error Screen**: Styled error summary box with `Retry` and `Close` actions.

---

## Included from 1.0.2 — Rate-Limit-Free Update Checker Fix

**Fixed `Update check failed: HTTP 403 Forbidden`**
- **Zero-Rate-Limit Release Detection**: App updates (`Check for updates` in About & on launch) and helper updates (`yt-dlp` / `ffmpeg` in Settings → Plugins) now resolve the latest tag directly via GitHub's `https://github.com/<repo>/releases/latest` redirect instead of calling the unauthenticated `api.github.com` REST API (which fails with `HTTP 403 rate limit exceeded` on shared ISP / CGNAT IP addresses).
- **Resilient Self-Update Fallback**: When a newer release is available and `api.github.com` is rate-limited, CX Downloader automatically builds the release asset URL and verifies its integrity directly against `SHA256SUMS.txt`.
- **Unit Test Coverage**: Added unit tests for GitHub redirect tag parsing and `SHA256SUMS.txt` parsing (`standard` and `*binary` formats).

---

## Included from 1.0.1 — Polished Pro UI Release

**Full UI Polish (Desktop App, Settings, Installer, Extension & Remote Dashboard)**
- **High-Contrast Monochrome Hero CTAs**: Crisp inverted primary buttons (`Add URL`, `Save`, `Download Now`, `Install Now`, `Add RSS Feed`) across both Dark and Light themes for effortless visual hierarchy.
- **Refined Download Table & Badges**: Specular-highlighted 5px capsule progress bars, glowing status pills (`Finished`, `Failed`, `Queued`), and theme-aware crisp checkboxes.
- **Redesigned Glass Empty State & Live Status Bar**: Clean welcome card with capability chips when the list is empty, plus live `● Remote :PORT`, `✦ Debrid`, and emerald `↓ speed` indicators in the bottom status bar.
- **Settings Window Polish**: Fixed the white-on-white active theme tile checkmark in Dark mode, added a 3px active left indicator pill to the navigation rail, and upgraded Save & Pro Tools actions.
- **Setup Wizard, Extension Popup & Remote Dashboard**: Added `Step 1/3` progress pill and high-contrast buttons in `CXDownloader-Setup-1.0.1.exe`, ambient radial glass spotlight + custom thin scrollbars in the browser extension popup, and live total speed + gradient progress bars in the PIN-protected Remote Web Dashboard.

---

## Included from 1.0.0 Pro

**Standalone Graphical Setup Wizard (`CXDownloader-Setup-1.0.0.exe`)**
- **Modern Windows GUI Installer**: Built with Rust/egui matching the dark monochrome aesthetic.
- **Custom Destination Picker**: Choose your own install path or use the default standard Program directory.
- **Full System Integration**: Automatically creates Desktop & Start Menu shortcuts, registers browser native messaging hosts, registers Windows Run autostart, and configures Windows Add/Remove Programs uninstall entries.
- **1-Click Launch**: Installs in seconds and launches CX Downloader immediately upon completion.

**Universal Media & Video Extractor (30+ Platforms)**
- **Expanded Global Support**: Extracts 4K/1080p video, audio, and streams from YouTube, Instagram Reels/Stories, TikTok, Twitter/X, Twitch, SoundCloud, Bandcamp, Reddit, Rumble, Bilibili, Dailymotion, Vimeo, Facebook, Pinterest, Threads, Bluesky, VK, and direct HLS/DASH streams.
- **Playlist Mode, Browser Cookies & Subtitles**: Batch-queue entire playlists (`--flat-playlist`), pass signed-in browser cookies (`Chrome`/`Edge`/`Firefox`/`Brave`), toggle automatic subtitle downloads, and choose **MP3 (320k)**, **M4A (AAC)**, or **FLAC (Lossless)** audio.
- **Decoded Media Thumbnail Card**: High-res preview with duration badge, channel info, and video title.

**Debrid Filehost Unrestrictor (`debrid.rs` + Settings → Pro Tools)**
- **Real-Debrid, AllDebrid, and Premiumize Support**: Auto-unrestricts premium filehosters (Rapidgator, 1fichier, Turbobit, Mega, etc.) directly into segmented high-speed downloads.
- **DPAPI-Encrypted Credentials & Live Account Check**: Protects your API key locally and verifies account/premium status in real time.

**PIN-Protected Local Wi-Fi Remote Web Dashboard (`remote.rs` + Settings → Pro Tools)**
- **Control Downloads from Any Phone/Tablet**: Embedded async Tokio HTTP server serving an XSS-safe mobile dark glass UI.
- **Secure by Default**: Binds `127.0.0.1` by default with opt-in Wi-Fi/LAN access (`0.0.0.0`), 6-digit PIN authentication (`X-CX-Token`), and live queue/pause/resume/delete/add controls.

**Native BitTorrent & Magnet Engine (`torrent.rs`)**
- **BEP 3 Multi-Peer Engine + BEP 9 Magnet Metadata**: Concurrent multi-peer pipelined 16 KiB block downloads, BEP 10/BEP 9 `ut_metadata` magnet resolution, SHA-1 piece verification, multi-file writing/resume, and head/tail sequential streaming priority.
- **RSS 2.0 & Atom Auto-Downloader (`rss.rs`)**: Polls configured feeds every 5 minutes and auto-queues matching links using include/exclude keyword filters.
- **Offline Server Geolocation (`geo.rs`)**: Displays server country flag & region in Download Details without external telemetry.

**Pro-Level Monochrome Glass UI & Browser Extension**
- **Refined Glassmorphism**: Translucent charcoal surfaces (`#070709`, `#121216`), fine borders (`rgba(255,255,255,0.09)`), smooth hover animations, and zero colorful clutter.
- **Live Pulsing Connectivity Dot**: Dynamic green/amber/red status dot indicating live desktop native messaging connection.
- **Streamlined Popup**: 1-click clipboard paste button, instant quality switching, and responsive filter toolbar.
- **Clean-room MIT Architecture**: High performance, zero NTFS stalling with native sparse file allocation.

**Browser extension**
- **Instagram, TikTok, X and Reddit**: the video button finds the post the video belongs to (even in a feed)
  and offers Best / 1080p / 720p / 480p / 360p or MP3; the app fetches it with its sound.
- **One click in your quality**: the button remembers the quality you picked last ("Download 720p"); its ▾
  opens the full menu. Turn it off in the popup's Settings.
- **Right-click → Download video with CX Downloader** on the video under the pointer.
- **YouTube Shorts**: a small round button in the Short's own control row; it hides while you scroll and comes
  back for the next Short, and it can be dragged anywhere.
- **Download in browser** now writes a normal, indexed MP4: the sound no longer drops out partway through or
  after skipping ahead.
- The popup lists videos again (a translation step had emptied it), scrolls in one place, and its badge
  counts the same videos the list shows.
- Smaller things: the button is never cut off, waits for the player while a page loads, lights up as a whole
  on hover; the menu has a sun / moon theme switch and one Cancel.
- **Self-check**: when a site changes its layout so the button cannot find what it needs, a line appears in
  the app's log.

**App**
- **Site Grabber redesign**: clear sections, file-type chips, a levels stepper, and a results list.
- List headers with icons (Size, Status, Speed, Time left, Date), centred with their values; a selected row is
  a soft tint without an outline; Add URL looks like the other toolbar buttons.
- The toolbar fits narrow windows (icons only, then fewer buttons) and never covers Settings; Settings opens
  even while a dialog is open.
- Double-click a running download, or right-click → **Show download window**, to open its progress window.

## Install

**Windows 10/11.**
- **GUI Installer**: Double-click `CXDownloader-Setup-1.0.0.exe` for an easy 1-click guided installation wizard.
- **Portable**: Extract `CXDownloader-1.0.0-windows-x64.zip` and run `cx-downloader.exe` directly.

**Browser extension (1.0.0).**
- Chrome / Edge / Brave: extract `CXDownloader-Extension-Chrome-Edge-1.0.0.zip`, open `chrome://extensions`, enable
  Developer mode, **Load unpacked** → the `browser-extension` folder.
- Firefox: `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on…** →
  `CXDownloader-Firefox-1.0.0.xpi`.
- Then in the app: Settings → Browser Integration → **Install** for your browser.

## Media helpers

Settings → Plugins downloads and updates **yt-dlp**, **FFmpeg + ffprobe** and a portable
**JavaScript runtime** (Deno) into the app's own folder — no installers, no PATH changes, no sudo.
System copies on PATH or a custom file can be chosen instead.

RAR archives are read with the UnRAR source code (freeware licence, extraction only); see `NOTICE.md`.
