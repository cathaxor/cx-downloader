# Chrome Web Store Publishing Guide — Send to CX Downloader

Everything you need to publish **Send to CX Downloader** to the [Chrome Web Store Developer Dashboard](https://chrome.google.com/webstore/devconsole) cleanly on the first review.

---

## 1. Build the CWS-Ready Package & Store Graphics

Run from the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-cws.ps1
```

This generates `dist\chrome-web-store\`:
- **`CXDownloader-ChromeWebStore-<version>.zip`** — Upload this file on the **Package** tab:
  - Strips the development `"key"` field (Chrome Web Store rejects ZIPs containing `"key"`).
  - Omits `"proxy"` permission (zero VPN conflicts) and keeps `"downloads.ui"` in `optional_permissions`.
  - Excludes YouTube hosts (`exclude_matches` + `CWS_RESTRICTED = true`) to comply with Chrome Web Store's YouTube policy (while CX Downloader Desktop, Unpacked Chromium, and Firefox builds keep full functionality).
  - Excludes all test files, `README.md`, and Firefox manifests.
- **`store-icon-128.png`** — Exact `128×128` PNG Store Icon (96×96 artwork + 16px safe padding).
- **`screenshot-1-manager-1280x800.png`**, **`screenshot-2-extension-1280x800.png`**, **`screenshot-3-privacy-vpn-safe-1280x800.png`** — Exact `1280×800` 24-bit RGB PNGs (no alpha channel).
- **`promo-small-440x280.png`** — Exact `440×280` Small Promo Tile (24-bit RGB).
- **`promo-marquee-1400x560.png`** — Exact `1400×560` Marquee Promo Tile (24-bit RGB).

---

## 2. Store Listing Tab (Copy & Paste)

- **Name:** `Send to CX Downloader` *(auto-filled from manifest `_locales`)*
- **Summary (84 / 132 chars):**
  `Sends downloads and videos to CX Downloader — or downloads them right in the browser.`
- **Category:** `Tools` (or `Productivity`)
- **Language:** `English`
- **Homepage URL:** `https://github.com/cathaxor/cx-downloader`
- **Support URL:** `https://github.com/cathaxor/cx-downloader/issues`
- **Detailed Description:**

```text
Send to CX Downloader connects Chrome directly to the free, open-source CX Downloader desktop download manager for faster multi-connection file transfers, resumable downloads, and batch link grabbing.

KEY FEATURES
• Automatic Download Handoff — Seamlessly sends browser file downloads to CX Downloader for up to 32 parallel segmented connections, pause/resume recovery, and checksum verification.
• Hold Alt to Keep in Browser — Need a quick browser download? Hold Alt while clicking any link to bypass capture for that single file.
• Batch Link Grabber — Right-click any page or selection and choose "Download all links with CX Downloader" to queue multiple files at once.
• Works Even Without the Desktop App — Built-in browser download fallback ensures nothing is lost if CX Downloader Desktop is closed.
• Zero VPN & Extension Conflicts — Never requests the "proxy" permission, keeps download-bubble control strictly opt-in, and completely ignores downloads or network traffic created by VPNs and other extensions.
• 100% Local & Privacy-First — Open source, zero ads, zero telemetry, zero remote servers.

HOW TO USE
1. Install this extension from the Chrome Web Store.
2. Download and install the free CX Downloader desktop app from https://github.com/cathaxor/cx-downloader/releases
3. Open Settings → Browser Integration inside CX Downloader and click Install next to Chrome.

Note: In compliance with Chrome Web Store policies, downloading videos from YouTube is disabled in this Chrome Web Store extension.
```

---

## 3. Privacy Practices Tab (Copy & Paste)

### Privacy Policy URL
```text
https://github.com/cathaxor/cx-downloader/blob/main/PRIVACY.md
```

### Single Purpose Description
```text
Connect the Chrome browser to the local CX Downloader desktop download manager to capture user-initiated file downloads, extract page links and non-restricted media streams, and hand them off locally for accelerated downloading.
```

### Permission Justifications

| Permission | Justification (Copy & Paste) |
|---|---|
| **`nativeMessaging`** | Required to communicate locally with the CX Downloader desktop application (`com.cx_downloader`) installed on the user's computer to hand off downloads and sync user preferences. |
| **`downloads`** | Required to intercept user-initiated browser downloads, pause them while handing off to CX Downloader Desktop, and resume them seamlessly in Chrome if the user declines or the desktop app is closed. |
| **`downloads.open`** | Allows the user to open completed browser-downloaded files directly from the extension's Downloads tab. |
| **`downloads.ui` (optional)** | Strictly opt-in; only requested if the user turns on "Hide browser download bubble" in extension settings to avoid duplicate download notifications while CX Downloader is handling downloads. |
| **`contextMenus`** | Adds "Download with CX Downloader" and "Download all links with CX Downloader" items to the browser right-click menu. |
| **`storage`** | Saves user preferences locally (auto-capture toggle, minimum file size filter, site exclusion list, and Light/Dark theme). |
| **`tabs`** | Reads the active tab's URL and title to populate the popup, send accurate referrer metadata, and scope detected page links/media per tab. |
| **`scripting`** | Runs the "Download all links" link extractor on the active tab when invoked by the user, and performs same-session in-page fallback fetches when explicitly requested by the local desktop app. |
| **`cookies`** | Reads same-host cookies solely at the moment a user starts a download and sends them only over local Native Messaging to the user's local CX Downloader app so authenticated downloads do not fail with HTTP 401/403. Never sent to any remote server. |
| **`webRequest`** | Passively observes HTTP response headers (`Content-Type`, `Content-Disposition`, `Content-Length`) and request context (HTTP method/POST body/headers) on user-visited tabs so CX Downloader can detect downloadable files and accurately replay authenticated or POST-triggered downloads. Ignores all other extensions' traffic. |
| **`offscreen`** | Used in Chrome MV3 to assemble multi-segment HLS/DASH streams into a downloadable Blob file when the user chooses "Download in browser" while the desktop app is not running. |
| **`notifications`** | Displays optional desktop notifications when a download handed off from Chrome finishes or fails in CX Downloader Desktop. |
| **`host_permissions` (`http://*/*`, `https://*/*`)** | Users download files from arbitrary websites across the internet; broad HTTP/HTTPS host access is required so download handoff, link grabbing, and same-host cookie forwarding work on any site the user visits (excluding YouTube per CWS policy). |

### Remote Code Certification
- Select: **No, I am not using Remote code** (all JavaScript is statically bundled inside the extension package).

### Data Usage Disclosures
Check **Website content** / **Authentication information** (ONLY if Chrome prompts due to `cookies` + `webRequest`) OR declare clearly:
- **Does your extension collect or transmit user data to a remote server?**
  - All data stays **100% local on the user's device** (passed only via local Native Messaging to the local desktop app). Check the 3 compliance certification boxes:
    1. ☑ I do not sell or transfer user data to third parties, outside of the approved use cases
    2. ☑ I do not use or transfer user data for purposes that are unrelated to the item's single purpose
    3. ☑ I do not use or transfer user data to determine creditworthiness or for lending purposes

---

## 4. IMPORTANT: After Creating the Draft — Wire Your Store Extension ID!

When you upload `CXDownloader-ChromeWebStore-<version>.zip` to the Chrome Web Store Developer Dashboard (even as a Draft before clicking Submit):

1. Copy the **32-letter Item ID** shown in the Developer Dashboard URL (e.g. `https://chrome.google.com/webstore/devconsole/.../items/<32-CHAR-ID>`).
2. Add that `<32-CHAR-ID>` alongside the unpacked ID in `allowed_origins` in:
   - `src/app.rs` (`install_native_host`)
   - `src/installer.rs` (`write_native_host_files`)
   - `src/platform.rs` (`install_native_host`)
3. Release a new desktop build so **CX Downloader Desktop** automatically accepts native messaging connections from users who install the extension directly from the Chrome Web Store!
