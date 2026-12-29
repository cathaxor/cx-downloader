//! Start with Windows (Settings → Appearance → Window, on by default).
//!
//! A value under the user's `…\CurrentVersion\Run` key starts this program
//! with `--startup` at sign-in; it then opens straight into the tray. The
//! value is rewritten on every launch, so a portable copy that was moved to
//! another folder (or updated in place) keeps starting from where it is now.
//! No admin rights are needed, and Windows' own Startup apps switch (Task
//! Manager / Settings) still wins: that lives in a separate key we never touch.

/// The argument a sign-in launch carries.
pub const STARTUP_ARG: &str = "--startup";

#[cfg(windows)]
pub const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
pub const VALUE: &str = "CX Downloader";
#[cfg(windows)]
pub const LEGACY_VALUE: &str = "Download Craft";

/// What the Run value should say for this program.
pub fn command_for(exe: &std::path::Path) -> String {
    format!("\"{}\" {STARTUP_ARG}", exe.display())
}

/// Check if CX Downloader is currently registered in Windows HKCU Run.
pub fn is_registered() -> bool {
    #[cfg(windows)]
    {
        read_value().is_some()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Return the raw registered command line from HKCU Run, if present.
pub fn get_registered_path() -> Option<String> {
    #[cfg(windows)]
    {
        read_value()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Enable or disable Windows auto-startup in HKCU Run.
/// Uses native Win32 Registry APIs — spawns zero child processes.
/// Returns Ok(()) on success, or Err with detailed message.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if enabled {
            let exe = crate::platform::launch_path()
                .map_err(|e| format!("Failed to get executable path: {e}"))?;
            let want = command_for(&exe);
            // Check if already set to avoid redundant registry writes
            let current = crate::winreg::native::get_hkcu_string(RUN_SUBKEY, VALUE);
            if current.as_deref() != Some(&want) {
                crate::winreg::native::set_hkcu_string(RUN_SUBKEY, VALUE, &want)?;
            }
            // Clean up legacy autostart value
            crate::winreg::native::delete_hkcu_value(RUN_SUBKEY, LEGACY_VALUE);
            Ok(())
        } else {
            crate::winreg::native::delete_hkcu_value(RUN_SUBKEY, VALUE);
            crate::winreg::native::delete_hkcu_value(RUN_SUBKEY, LEGACY_VALUE);
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

/// Make the Run entry match the setting: present and pointing at this
/// program when `enabled`, gone otherwise. Best effort, silent.
pub fn sync(enabled: bool) {
    let _ = set_enabled(enabled);
}

/// Whether this launch came from sign-in.
pub fn is_startup_launch(args: &[String]) -> bool {
    args.iter().any(|a| a == STARTUP_ARG)
}

/// The Run value's data, if the value exists (in-process Win32 query).
#[cfg(windows)]
fn read_value() -> Option<String> {
    crate::winreg::native::get_hkcu_string(RUN_SUBKEY, VALUE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_value_quotes_the_path_and_marks_the_launch() {
        let c = command_for(std::path::Path::new(r"D:\Apps\Download Craft\download_craft.exe"));
        assert_eq!(c, r#""D:\Apps\Download Craft\download_craft.exe" --startup"#);
        assert!(is_startup_launch(&["x".into(), "--startup".into()]));
        assert!(!is_startup_launch(&["x".into()]));
    }
}
