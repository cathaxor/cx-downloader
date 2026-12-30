# Privacy Policy — Send to CX Downloader (Browser Extension)

**Last updated:** December 30, 2026  
**Developer:** CX Downloader (`cathaxor/cx-downloader`)  
**Repository & Support:** https://github.com/cathaxor/cx-downloader

## Summary

**Send to CX Downloader** is a companion browser extension for the open-source **CX Downloader** desktop application. It is designed to be **100% local and privacy-first**:

- **Zero analytics, zero telemetry, zero advertising, zero tracking.**
- **Zero third-party servers:** The extension never sends your browsing history, download URLs, cookies, or files to any external server operated by us or any third party.
- **Strictly local communication:** All data handled by the extension stays strictly on your own device — either inside your browser or sent locally via Chrome Native Messaging (`com.cx_downloader`) to the CX Downloader desktop app running on your own computer.

---

## What Data the Extension Accesses & Why

To hand off browser downloads and media files reliably to your local CX Downloader desktop application, the extension accesses the following data **only when needed for a download you initiate**:

1. **Download URLs, Filenames & Request Metadata (`downloads`, `webRequest`, `tabs`)**
   - Used solely to detect files and media links on the active page, capture downloads you initiate, and pass the exact URL, filename, HTTP method, and referrer to the local CX Downloader desktop application (or download directly in your browser if the desktop app is closed).
   - Network traffic and downloads initiated by other browser extensions (such as VPNs or password managers) are explicitly ignored.

2. **Same-Host Session Cookies (`cookies`)**
   - Accessed **only at the moment you download a file** and strictly scoped to the host of the file being downloaded.
   - Passed solely over local Native Messaging to your local CX Downloader desktop app so downloads from sites you are already logged into succeed without failing with HTTP 401/403 errors.
   - Cookies are never stored on disk by the extension, never logged, and never transmitted to any remote server.

3. **Local Preferences (`storage`)**
   - Stores your local settings (such as auto-capture toggle, minimum file size filter, site exclusion list, and UI theme) locally in `chrome.storage.local`.

4. **Optional Download Bubble Control (`downloads.ui` — Optional Permission)**
   - Not requested by default. Only requested if you manually turn on *"Hide browser download bubble"* in the extension settings, and revoked immediately when turned off.

---

## Data Sharing, Sale & Retention

- We **do not** collect, transmit, store remotely, sell, rent, or transfer any user data to third parties.
- The extension uses **no remote executable code**; all scripts are bundled locally inside the signed extension package.
- Uninstalling the extension removes all locally stored extension preferences immediately.

---

## Limited Use Disclosure

The use of information received from browser APIs adheres strictly to the [Chrome Web Store User Data Policy](https://developer.chrome.com/docs/webstore/program-policies/), including the Limited Use requirements.

---

## Contact

If you have questions or privacy concerns, please open an issue at:  
https://github.com/cathaxor/cx-downloader/issues
