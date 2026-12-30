//! Primary browser auto-detection and 1-click local extension loader
//! (no Chrome Web Store or Edge Add-ons upload required).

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

/// Launch the local extension installation flow in the user's primary browser:
/// copies the local extension folder path to the clipboard, opens the primary
/// browser directly to its Extensions page (`chrome://extensions`, etc.), and
/// reveals the extension folder in File Explorer so you can drag-and-drop it in
/// or click Load unpacked -> Ctrl+V.
pub fn launch_primary_browser_extension_install(
    browser: PrimaryBrowser,
    ext_dir: &Path,
) -> Result<String, String> {
    let dir_str = ext_dir.to_string_lossy().to_string();
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(dir_str.clone());
    }

    let ext_page = browser.extensions_page_url();
    let mut browser_opened = false;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Some(exe) = find_browser_exe(browser) {
            browser_opened = std::process::Command::new(exe).arg(ext_page).spawn().is_ok();
        }
        if ext_dir.is_dir() {
            // Pass `/select,"<path>"` via `raw_arg` so paths with spaces
            // (e.g. `CX Downloader`) select the exact folder in File Explorer.
            let safe_dir = ext_dir.display().to_string().replace('"', "");
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{safe_dir}\""))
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
        if browser_opened {
            Ok(format!(
                "Opened {} ({ext_page}) & copied path — click Load Temporary Add-on and paste (Ctrl+V).",
                browser.label()
            ))
        } else {
            Ok(format!(
                "Copied extension folder path & opened File Explorer — open {ext_page} in {}, click Load Temporary Add-on and paste (Ctrl+V).",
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
}
