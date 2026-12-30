//! Primary browser auto-detection, official Chromium/Edge External Extension
//! Registry support (IDM-style `update_url` auto-install once store-listed),
//! and 1-click guided primary-browser extension setup.

use std::path::{Path, PathBuf};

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

/// Optional store IDs embedded at build time once published to Chrome Web Store
/// or Microsoft Edge Add-ons. When present, Setup registers the official browser
/// External Extension `update_url` registry keys (the exact mechanism IDM uses).
pub fn chrome_store_id() -> Option<&'static str> {
    option_env!("CX_CHROME_STORE_ID")
        .map(str::trim)
        .filter(|s| s.len() == 32 && s.chars().all(|c| c.is_ascii_lowercase()))
}

pub fn edge_store_id() -> Option<&'static str> {
    option_env!("CX_EDGE_STORE_ID")
        .map(str::trim)
        .filter(|s| s.len() == 32 && s.chars().all(|c| c.is_ascii_lowercase()))
}

pub fn firefox_amo_url() -> Option<&'static str> {
    option_env!("CX_FIREFOX_AMO_URL")
        .map(str::trim)
        .filter(|s| s.starts_with("https://"))
}

pub fn store_url_for(browser: PrimaryBrowser) -> Option<String> {
    match browser {
        PrimaryBrowser::Edge => edge_store_id()
            .map(|id| format!("https://microsoftedge.microsoft.com/addons/detail/{id}"))
            .or_else(|| {
                chrome_store_id()
                    .map(|id| format!("https://chromewebstore.google.com/detail/{id}"))
            }),
        PrimaryBrowser::Firefox => firefox_amo_url().map(str::to_string),
        PrimaryBrowser::Chrome
        | PrimaryBrowser::Brave
        | PrimaryBrowser::Opera
        | PrimaryBrowser::Vivaldi
        | PrimaryBrowser::Unknown => {
            chrome_store_id().map(|id| format!("https://chromewebstore.google.com/detail/{id}"))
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
        // Fallback: first installed major browser on this PC.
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

/// Official Chromium & Edge External Extension Registry registration
/// (identical to how IDM auto-installs its store-published extension on Windows).
/// Only registers when a verified Chrome Web Store / Edge Add-ons ID is configured.
#[cfg(windows)]
pub fn register_store_external_extensions() -> usize {
    const CHROME_UPDATE_URL: &str = "https://clients2.google.com/service/update2/crx";
    const EDGE_UPDATE_URL: &str = "https://edge.microsoft.com/extensionwebstorebase/v1/crx";
    let mut count = 0;

    if let Some(id) = chrome_store_id() {
        for base in [
            r"Software\Google\Chrome\Extensions",
            r"Software\BraveSoftware\Brave-Browser\Extensions",
            r"Software\Opera Software\Extensions",
            r"Software\Vivaldi\Extensions",
        ] {
            let key = format!(r"{base}\{id}");
            if crate::winreg::native::set_hkcu_string(&key, "update_url", CHROME_UPDATE_URL).is_ok()
            {
                count += 1;
            }
        }
    }
    if let Some(id) = edge_store_id() {
        let key = format!(r"Software\Microsoft\Edge\Extensions\{id}");
        if crate::winreg::native::set_hkcu_string(&key, "update_url", EDGE_UPDATE_URL).is_ok() {
            count += 1;
        }
    }
    count
}

#[cfg(windows)]
pub fn unregister_store_external_extensions() {
    if let Some(id) = chrome_store_id() {
        for base in [
            r"Software\Google\Chrome\Extensions",
            r"Software\BraveSoftware\Brave-Browser\Extensions",
            r"Software\Opera Software\Extensions",
            r"Software\Vivaldi\Extensions",
        ] {
            let _ = crate::winreg::native::delete_hkcu_key(&format!(r"{base}\{id}"));
        }
    }
    if let Some(id) = edge_store_id() {
        let _ = crate::winreg::native::delete_hkcu_key(&format!(
            r"Software\Microsoft\Edge\Extensions\{id}"
        ));
    }
}

/// Launch the fastest official extension installation flow in the user's primary browser:
/// 1. If published to Chrome Web Store / Edge Add-ons / Firefox AMO, registers the
///    official external-extension registry entry and opens the Store 1-click install page.
/// 2. Otherwise (pre-store local build), copies the extension folder path to the clipboard,
///    opens the primary browser directly to its Extensions page (`chrome://extensions`, etc.),
///    and opens the extension folder in File Explorer so the user can drag-and-drop it in
///    or click Load unpacked -> Ctrl+V.
pub fn launch_primary_browser_extension_install(
    browser: PrimaryBrowser,
    ext_dir: &Path,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        let _ = register_store_external_extensions();
    }

    // Store-published flow: 1-click official install directly in the primary browser.
    if let Some(url) = store_url_for(browser) {
        #[cfg(windows)]
        if let Some(exe) = find_browser_exe(browser) {
            let _ = std::process::Command::new(exe).arg(&url).spawn();
            return Ok(format!(
                "Opened {} Store page — click Add to finish installing.",
                browser.label()
            ));
        }
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("rundll32.exe")
                .args(["url.dll,FileProtocolHandler", &url])
                .spawn();
        }
        return Ok(format!(
            "Opened store page for {} — click Add to install.",
            browser.label()
        ));
    }

    // Pre-store local build flow: copy exact folder path + open primary browser's
    // extensions page + reveal the folder in Explorer for drag-and-drop / Ctrl+V.
    let dir_str = ext_dir.to_string_lossy().to_string();
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(dir_str.clone());
    }

    let ext_page = browser.extensions_page_url();
    #[cfg(windows)]
    {
        if let Some(exe) = find_browser_exe(browser) {
            let _ = std::process::Command::new(exe).arg(ext_page).spawn();
        }
        if ext_dir.is_dir() {
            // Open parent with folder selected so the user can immediately drag the
            // `browser-extension` folder straight onto Chrome/Edge/Brave Extensions!
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", ext_dir.display()))
                .spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(ext_dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(ext_dir).spawn();
    }

    if browser.is_firefox() {
        Ok(format!(
            "Opened {} ({ext_page}) & copied path — click Load Temporary Add-on and paste (Ctrl+V).",
            browser.label()
        ))
    } else {
        Ok(format!(
            "Opened {} ({ext_page}) & selected extension folder — turn on Developer mode, then drag the folder in (or Load unpacked → Ctrl+V).",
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
}
