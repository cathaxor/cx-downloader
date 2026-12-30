//! Built-in Windows Defender (`MpCmdRun.exe`) file scanner.
//!
//! Automatically locates Microsoft Defender's command-line scanner (preferring
//! the latest `Platform\<ver>\MpCmdRun.exe` over the legacy Program Files path)
//! and scans completed downloads in the background without flashing a console
//! window.

use std::path::{Path, PathBuf};

/// File extensions scanned automatically when Defender Auto-Scan is enabled.
const AUTO_SCAN_EXTS: &[&str] = &[
    "exe", "msi", "msix", "msp", "bat", "cmd", "ps1", "vbs", "vbe", "js", "jse",
    "wsf", "wsh", "scr", "com", "pif", "dll", "cpl", "jar", "hta", "reg", "lnk",
    "zip", "rar", "7z", "iso", "img", "cab", "tar", "gz", "xz", "docm", "xlsm",
    "pptm", "apk",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanOutcome {
    Clean,
    ThreatFound(String),
    Unavailable(String),
    Error(String),
}

/// True when `path` has a high-risk executable, script, or archive extension
/// that should be scanned automatically after download.
pub fn should_auto_scan(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    AUTO_SCAN_EXTS.iter().any(|e| *e == lower)
}

/// Locate `MpCmdRun.exe` on Windows (newest Platform build first, then legacy
/// `Program Files\Windows Defender\MpCmdRun.exe`).
pub fn find_mpcmdrun() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Ok(program_data) = std::env::var("ProgramData") {
            let platform_dir = PathBuf::from(&program_data)
                .join("Microsoft")
                .join("Windows Defender")
                .join("Platform");
            if let Ok(entries) = std::fs::read_dir(&platform_dir) {
                let mut candidates: Vec<(Vec<u64>, PathBuf)> = entries
                    .flatten()
                    .filter_map(|e| {
                        let p = e.path().join("MpCmdRun.exe");
                        if p.is_file() {
                            let ver = parse_version_tuple(&e.file_name().to_string_lossy());
                            Some((ver, p))
                        } else {
                            None
                        }
                    })
                    .collect();
                candidates.sort_by(|a, b| b.0.cmp(&a.0));
                if let Some((_, best)) = candidates.into_iter().next() {
                    return Some(best);
                }
            }
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            let legacy = PathBuf::from(pf).join("Windows Defender").join("MpCmdRun.exe");
            if legacy.is_file() {
                return Some(legacy);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn parse_version_tuple(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

/// Interpret `MpCmdRun.exe` exit status and output text.
/// Exit code 0 = no threats; exit code 2 = threat detected (documented by Microsoft).
pub fn parse_scan_output(code: Option<i32>, stdout: &str, stderr: &str) -> ScanOutcome {
    let combined = format!("{stdout}\n{stderr}");
    let threat_line = combined
        .lines()
        .map(str::trim)
        .find(|l| {
            let low = l.to_ascii_lowercase();
            low.contains("threat") && !low.contains("found no threats") && !low.contains("0 threat")
        })
        .unwrap_or("")
        .to_string();
    match code {
        Some(0) => ScanOutcome::Clean,
        Some(2) => {
            let detail = if threat_line.is_empty() {
                "Windows Defender detected a threat in this file".to_string()
            } else {
                threat_line
            };
            ScanOutcome::ThreatFound(detail)
        }
        other => {
            let msg = combined
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("unknown error")
                .to_string();
            ScanOutcome::Error(format!(
                "exit {}: {msg}",
                other.map(|c| c.to_string()).unwrap_or_else(|| "?".to_string())
            ))
        }
    }
}

/// Scan `path` synchronously using Windows Defender (`MpCmdRun.exe`).
/// Call from a background thread or `spawn_blocking`.
pub fn scan_file(path: &Path) -> ScanOutcome {
    if !path.is_file() {
        return ScanOutcome::Error(format!("file not found: {}", path.display()));
    }
    let Some(exe) = find_mpcmdrun() else {
        return ScanOutcome::Unavailable(
            "Windows Defender (MpCmdRun.exe) is not available on this system".to_string(),
        );
    };
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(["-Scan", "-ScanType", "3", "-File"])
        .arg(path)
        .arg("-DisableRemediation");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            parse_scan_output(out.status.code(), &stdout, &stderr)
        }
        Err(e) => ScanOutcome::Error(format!("failed to run MpCmdRun.exe: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_scan_matches_executables_and_archives_only() {
        assert!(should_auto_scan(Path::new("setup.exe")));
        assert!(should_auto_scan(Path::new("ARCHIVE.ZIP")));
        assert!(should_auto_scan(Path::new("installer.msi")));
        assert!(should_auto_scan(Path::new("pack.7z")));
        assert!(!should_auto_scan(Path::new("movie.mp4")));
        assert!(!should_auto_scan(Path::new("photo.png")));
        assert!(!should_auto_scan(Path::new("readme.txt")));
    }

    #[test]
    fn parses_clean_and_threat_outcomes() {
        assert_eq!(
            parse_scan_output(Some(0), "Scan finished.\nScanning file found no threats.", ""),
            ScanOutcome::Clean
        );
        match parse_scan_output(
            Some(2),
            "Scanning file...\nThreat : Trojan:Win32/Eicar.Test",
            "",
        ) {
            ScanOutcome::ThreatFound(msg) => assert!(msg.contains("Trojan:Win32/Eicar.Test")),
            other => panic!("expected ThreatFound, got {other:?}"),
        }
        assert!(matches!(
            parse_scan_output(Some(1), "", "Access denied"),
            ScanOutcome::Error(_)
        ));
    }

    #[test]
    fn version_tuple_sorts_latest_platform_first() {
        assert!(parse_version_tuple("4.18.26020.10-0") > parse_version_tuple("4.18.25090.3-0"));
    }
}
