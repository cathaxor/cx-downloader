//! Primary browser auto-detection, CRX3 drag-and-drop ID discovery,
//! Mozilla-signed permanent Firefox XPI detection, and 1-click local
//! extension loader (no Chrome Web Store upload required).

use std::path::{Path, PathBuf};

/// Pinned unpacked Chromium extension ID (derived from `manifest.json` `"key"`).
pub const PINNED_CHROMIUM_EXT_ID: &str = "pgdhmfgefjnfijmlheboncdmfhcnoikk";

/// Allowed Firefox Gecko add-on IDs (current permanent AMO ID + legacy IDs).
pub const FIREFOX_ALLOWED_EXTENSIONS: &[&str] = &[
    "cx-downloader@cathaxor.github.io",
    "send-to-cx-downloader@example",
    "send-to-download-craft@example",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryBrowser {
    Chrome,
    Edge,
    Brave,
    Opera,
    Vivaldi,
    Firefox,
    Unknown,
}

impl PrimaryBrowser {
    pub fn label(self) -> &'static str {
        match self {
            Self::Chrome => "Google Chrome",
            Self::Edge => "Microsoft Edge",
            Self::Brave => "Brave",
            Self::Opera => "Opera",
            Self::Vivaldi => "Vivaldi",
            Self::Firefox => "Mozilla Firefox",
            Self::Unknown => "Primary Browser",
        }
    }

    #[allow(dead_code)]
    pub fn key(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
            Self::Brave => "brave",
            Self::Opera => "opera",
            Self::Vivaldi => "vivaldi",
            Self::Firefox => "firefox",
            Self::Unknown => "chrome",
        }
    }

    pub fn is_firefox(self) -> bool {
        matches!(self, Self::Firefox)
    }

    pub fn extensions_page_url(self) -> &'static str {
        match self {
            Self::Chrome | Self::Unknown => "chrome://extensions",
            Self::Edge => "edge://extensions",
            Self::Brave => "brave://extensions",
            Self::Opera => "opera://extensions",
            Self::Vivaldi => "vivaldi://extensions",
            Self::Firefox => "about:debugging#/runtime/this-firefox",
        }
    }
}

/// Map a Windows `UrlAssociations\https\UserChoice` `ProgId` to a browser.
pub fn detect_from_progid(prog_id: &str) -> PrimaryBrowser {
    let low = prog_id.trim().to_ascii_lowercase();
    if low.starts_with("chromehtml") || low.contains("chrome") {
        PrimaryBrowser::Chrome
    } else if low.starts_with("msedgehtm") || low.contains("edge") {
        PrimaryBrowser::Edge
    } else if low.starts_with("bravehtml") || low.contains("brave") {
        PrimaryBrowser::Brave
    } else if low.starts_with("opera") {
        PrimaryBrowser::Opera
    } else if low.starts_with("vivaldi") {
        PrimaryBrowser::Vivaldi
    } else if low.starts_with("firefox") {
        PrimaryBrowser::Firefox
    } else {
        PrimaryBrowser::Unknown
    }
}

/// Detect the user's primary (default) web browser on this machine.
pub fn detect_primary_browser() -> PrimaryBrowser {
    #[cfg(windows)]
    {
        for subkey in [
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice",
        ] {
            if let Some(prog_id) = crate::winreg::native::get_hkcu_string(subkey, "ProgId") {
                let b = detect_from_progid(&prog_id);
                if b != PrimaryBrowser::Unknown {
                    return b;
                }
            }
        }
        for b in [
            PrimaryBrowser::Chrome,
            PrimaryBrowser::Edge,
            PrimaryBrowser::Brave,
            PrimaryBrowser::Firefox,
            PrimaryBrowser::Opera,
            PrimaryBrowser::Vivaldi,
        ] {
            if find_browser_exe(b).is_some() {
                return b;
            }
        }
    }
    PrimaryBrowser::Unknown
}

/// Locate the executable path of a browser on Windows so we can open its
/// extensions page (`chrome://extensions`, `edge://extensions`, etc.) directly.
#[cfg(windows)]
pub fn find_browser_exe(browser: PrimaryBrowser) -> Option<PathBuf> {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let local = dirs::data_local_dir();

    let rels: &[&str] = match browser {
        PrimaryBrowser::Chrome => &[r"Google\Chrome\Application\chrome.exe"],
        PrimaryBrowser::Edge => &[r"Microsoft\Edge\Application\msedge.exe"],
        PrimaryBrowser::Brave => &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
        PrimaryBrowser::Opera => &[
            r"Programs\Opera\opera.exe",
            r"Programs\Opera GX\opera.exe",
            r"Opera\opera.exe",
        ],
        PrimaryBrowser::Vivaldi => &[r"Vivaldi\Application\vivaldi.exe"],
        PrimaryBrowser::Firefox => &[r"Mozilla Firefox\firefox.exe"],
        PrimaryBrowser::Unknown => return None,
    };

    for base in [pf.as_deref(), pf86.as_deref(), local.as_deref()]
        .into_iter()
        .flatten()
    {
        for rel in rels {
            let cand = base.join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

// ---- CRX3 header parser (pure Rust, zero extra dependencies) ----------------

fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7F) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(val);
        }
        shift += 7;
    }
    None
}

fn find_pb_bytes_field<'a>(buf: &'a [u8], want_field: u64) -> Option<&'a [u8]> {
    let mut pos = 0usize;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field_no = tag >> 3;
        let wire_type = tag & 7;
        match wire_type {
            0 => {
                let _ = read_varint(buf, &mut pos)?;
            }
            1 => {
                pos = pos.checked_add(8)?;
                if pos > buf.len() {
                    return None;
                }
            }
            2 => {
                let len = read_varint(buf, &mut pos)? as usize;
                let end = pos.checked_add(len)?;
                if end > buf.len() {
                    return None;
                }
                let slice = &buf[pos..end];
                pos = end;
                if field_no == want_field {
                    return Some(slice);
                }
            }
            5 => {
                pos = pos.checked_add(4)?;
                if pos > buf.len() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}

/// Extract the 32-character Chromium extension ID (`a`..`p`) from a CRX3 (`Cr24` v3) buffer.
pub fn parse_crx3_extension_id(data: &[u8]) -> Option<String> {
    if data.len() < 12 || &data[0..4] != b"Cr24" {
        return None;
    }
    let version = u32::from_le_bytes(data[4..8].try_into().ok()?);
    if version != 3 {
        return None;
    }
    let header_len = u32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    if header_len == 0 || header_len > 2 * 1024 * 1024 {
        return None;
    }
    let header_end = 12usize.checked_add(header_len)?;
    if header_end > data.len() {
        return None;
    }
    let header = &data[12..header_end];
    let signed_data = find_pb_bytes_field(header, 10000)?;
    let crx_id = find_pb_bytes_field(signed_data, 1)?;
    if crx_id.len() != 16 {
        return None;
    }
    let mut out = String::with_capacity(32);
    for &b in crx_id {
        out.push((b'a' + (b >> 4)) as char);
        out.push((b'a' + (b & 0x0F)) as char);
    }
    Some(out)
}

/// Locate a bundled `.crx` package near `base_dir` (install dir, portable dir, or `dist/`).
pub fn discover_crx_file(base_dir: &Path) -> Option<PathBuf> {
    let direct = base_dir.join("CXDownloader-Extension.crx");
    if direct.is_file() {
        return Some(direct);
    }
    for dir in [Some(base_dir), base_dir.parent()]
        .into_iter()
        .flatten()
    {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("CXDownloader-Extension") && name.ends_with(".crx") && entry.path().is_file() {
                    return Some(entry.path());
                }
            }
        }
    }
    None
}

/// Locate a bundled Firefox `.xpi` package near `base_dir`.
pub fn discover_xpi_file(base_dir: &Path) -> Option<PathBuf> {
    let direct = base_dir.join("CXDownloader-Firefox.xpi");
    if direct.is_file() {
        return Some(direct);
    }
    for dir in [Some(base_dir), base_dir.parent()]
        .into_iter()
        .flatten()
    {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("CXDownloader-Firefox") && name.ends_with(".xpi") && entry.path().is_file() {
                    return Some(entry.path());
                }
            }
        }
    }
    None
}

/// True when `path` is a Mozilla-signed `.xpi` (contains `META-INF/mozilla.rsa`
/// or `META-INF/zigbert.rsa`), meaning Firefox installs it permanently on 1-click open.
pub fn is_signed_firefox_xpi(path: &Path) -> bool {
    let Ok(f) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(mut z) = zip::ZipArchive::new(f) else {
        return false;
    };
    for i in 0..z.len().min(512) {
        if let Ok(entry) = z.by_index(i) {
            let low = entry.name().to_ascii_lowercase();
            if low == "meta-inf/mozilla.rsa" || low == "meta-inf/zigbert.rsa" {
                return true;
            }
        }
    }
    false
}

fn is_valid_chromium_ext_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// Build the full list of allowed Chromium extension origins for native messaging:
/// always includes the pinned unpacked extension ID, the cryptographic ID of any
/// bundled `CXDownloader-Extension.crx`, and any previously registered or live
/// CX Downloader extension IDs so `.crx` upgrades never break native messaging.
pub fn chromium_allowed_origins(app_dir: Option<&Path>) -> Vec<String> {
    let mut origins = vec![format!("chrome-extension://{PINNED_CHROMIUM_EXT_ID}/")];
    let mut push_id = |id: &str| {
        if is_valid_chromium_ext_id(id) {
            let origin = format!("chrome-extension://{id}/");
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
    };
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = app_dir {
        search_dirs.push(d.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            search_dirs.push(p.to_path_buf());
            if let Some(parent) = p.parent() {
                search_dirs.push(parent.join("dist"));
            }
        }
    }
    for dir in search_dirs {
        if let Some(crx) = discover_crx_file(&dir) {
            if let Ok(bytes) = std::fs::read(&crx) {
                if let Some(id) = parse_crx3_extension_id(&bytes) {
                    push_id(&id);
                }
            }
        }
    }
    // Preserve previously registered CRX IDs from existing native-host manifest & heartbeat.
    if let Some(cfg) = dirs::config_dir().map(|d| d.join("cx_downloader")) {
        if let Ok(raw) = std::fs::read_to_string(cfg.join("native-host").join("chrome.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(arr) = v.get("allowed_origins").and_then(|x| x.as_array()) {
                    for item in arr.iter().filter_map(|x| x.as_str()).take(12) {
                        if let Some(id) = item
                            .strip_prefix("chrome-extension://")
                            .and_then(|s| s.strip_suffix('/'))
                        {
                            push_id(id);
                        }
                    }
                }
            }
        }
        if let Ok(raw) = std::fs::read_to_string(cfg.join("ext_heartbeat.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(id) = v.get("ext_id").and_then(|x| x.as_str()) {
                    push_id(id);
                }
            }
        }
    }
    origins
}

/// Launch the local extension installation flow in the user's primary browser:
/// - For **Chromium** (Chrome/Edge/Brave/Opera/Vivaldi): copies the unpacked folder
///   path to clipboard, opens the browser's Extensions page, and selects the
///   drag-and-drop `CXDownloader-Extension.crx` file in File Explorer (falling back
///   to the `browser-extension` folder if no `.crx` is present).
/// - For **Firefox**: if a Mozilla-signed permanent `.xpi` is present, opens it
///   directly in Firefox for 1-click permanent installation; otherwise opens
///   `about:debugging#/runtime/this-firefox` and selects the `.xpi` / folder in Explorer.
pub fn launch_primary_browser_extension_install(
    browser: PrimaryBrowser,
    ext_dir: &Path,
) -> Result<String, String> {
    let base_dir = ext_dir.parent().unwrap_or(ext_dir);
    let crx_file = (!browser.is_firefox()).then(|| discover_crx_file(base_dir)).flatten();
    let xpi_file = browser.is_firefox().then(|| discover_xpi_file(base_dir)).flatten();
    let signed_xpi = xpi_file.as_ref().is_some_and(|p| is_signed_firefox_xpi(p));

    // Copy best path to clipboard (unpacked folder for Chromium Load Unpacked, XPI/folder for Firefox).
    let clip_target = if browser.is_firefox() {
        xpi_file.as_deref().unwrap_or(ext_dir)
    } else {
        ext_dir
    };
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(clip_target.to_string_lossy().to_string());
    }

    let ext_page = browser.extensions_page_url();
    let mut browser_opened = false;
    let reveal_target: &Path = if browser.is_firefox() {
        xpi_file.as_deref().unwrap_or(ext_dir)
    } else {
        crx_file.as_deref().unwrap_or(ext_dir)
    };

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Some(exe) = find_browser_exe(browser) {
            if browser.is_firefox() && signed_xpi {
                if let Some(ref xpi) = xpi_file {
                    browser_opened = std::process::Command::new(&exe).arg(xpi).spawn().is_ok();
                }
            }
            if !browser_opened {
                browser_opened = std::process::Command::new(exe).arg(ext_page).spawn().is_ok();
            }
        }
        if !(browser.is_firefox() && signed_xpi && browser_opened) && reveal_target.exists() {
            // Pass `/select,"<path>"` via `raw_arg` so paths with spaces
            // (e.g. `CX Downloader`) select the exact file/folder in File Explorer.
            let safe = reveal_target.display().to_string().replace('"', "");
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{safe}\""))
                .spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(reveal_target).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(reveal_target.parent().unwrap_or(reveal_target))
            .spawn();
    }

    if browser.is_firefox() {
        if signed_xpi && browser_opened {
            Ok(format!(
                "Opened Mozilla-signed permanent XPI in {} — click Add to install permanently.",
                browser.label()
            ))
        } else if browser_opened {
            Ok(format!(
                "Opened {} ({ext_page}) & selected extension — click Load Temporary Add-on and paste (Ctrl+V).",
                browser.label()
            ))
        } else {
            Ok(format!(
                "Copied extension path & opened File Explorer — open {ext_page} in {}, click Load Temporary Add-on and paste (Ctrl+V).",
                browser.label()
            ))
        }
    } else if crx_file.is_some() {
        if browser_opened {
            Ok(format!(
                "Opened {} ({ext_page}) & selected CXDownloader-Extension.crx — turn on Developer mode, then drag the .crx file onto the page (or Load unpacked → Ctrl+V).",
                browser.label()
            ))
        } else {
            Ok(format!(
                "Selected CXDownloader-Extension.crx in File Explorer — open {ext_page} in {}, turn on Developer mode, and drag the .crx file onto the page.",
                browser.label()
            ))
        }
    } else if browser_opened {
        Ok(format!(
            "Opened {} ({ext_page}) & selected extension folder — turn on Developer mode, then drag the folder in (or Load unpacked → Ctrl+V).",
            browser.label()
        ))
    } else {
        Ok(format!(
            "Copied extension folder path & selected it in File Explorer — open {ext_page} in {}, turn on Developer mode, then drag the folder in (or Load unpacked → Ctrl+V).",
            browser.label()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_windows_progids_to_primary_browsers() {
        assert_eq!(detect_from_progid("ChromeHTML"), PrimaryBrowser::Chrome);
        assert_eq!(detect_from_progid("MSEdgeHTM"), PrimaryBrowser::Edge);
        assert_eq!(detect_from_progid("BraveHTML"), PrimaryBrowser::Brave);
        assert_eq!(detect_from_progid("OperaStable"), PrimaryBrowser::Opera);
        assert_eq!(detect_from_progid("OperaGXStable"), PrimaryBrowser::Opera);
        assert_eq!(detect_from_progid("VivaldiHTM.XYZ"), PrimaryBrowser::Vivaldi);
        assert_eq!(detect_from_progid("FirefoxURL-308046B0AF4A39CB"), PrimaryBrowser::Firefox);
        assert_eq!(detect_from_progid("SomethingElse"), PrimaryBrowser::Unknown);
    }

    #[test]
    fn extensions_urls_match_browser_engines() {
        assert_eq!(PrimaryBrowser::Chrome.extensions_page_url(), "chrome://extensions");
        assert_eq!(PrimaryBrowser::Edge.extensions_page_url(), "edge://extensions");
        assert_eq!(PrimaryBrowser::Brave.extensions_page_url(), "brave://extensions");
        assert_eq!(PrimaryBrowser::Firefox.extensions_page_url(), "about:debugging#/runtime/this-firefox");
    }

    #[test]
    fn parses_crx3_header_extension_id() {
        // SignedData { field 1 (crx_id) = [0x01, 0x23, ..., 0xef] (16 bytes) }
        let crx_id: [u8; 16] = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
            0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10,
        ];
        let mut signed_data = vec![0x0a, 16];
        signed_data.extend_from_slice(&crx_id);
        // CrxFileHeader { field 10000 (tag = (10000<<3)|2 = 80002 = [0x82, 0xf1, 0x04]) }
        let mut header = vec![0x82, 0xf1, 0x04, signed_data.len() as u8];
        header.extend_from_slice(&signed_data);
        let mut crx = Vec::new();
        crx.extend_from_slice(b"Cr24");
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&(header.len() as u32).to_le_bytes());
        crx.extend_from_slice(&header);
        crx.extend_from_slice(b"PK\x05\x06");

        let parsed = parse_crx3_extension_id(&crx).expect("must parse CRX3 id");
        assert_eq!(parsed, "abcdefghijklmnopponmlkjihgfedcba");
        assert!(parse_crx3_extension_id(b"not a crx").is_none());
    }
}
