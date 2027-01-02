#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! CX Downloader: GUI + CLI + native host + standalone dialogs.
//! Release builds run without a console window; all diagnostics go to
//! %APPDATA%/cx_downloader/crash.log and the in-app log/queues panels.

mod aes128;
mod archive;
mod app;
mod basket;
mod browser_ext;
mod cli;
mod complete;
mod confirm;
pub mod defender;
mod dm;
mod engine;
mod fonts;
mod ftp;
mod gdrive;
pub mod hosters;
mod gpu;
mod grabber;
mod i18n;
mod links;
mod manual;
mod model;
mod native_host;
mod progress;
mod settings;
mod shaped;
mod selfupdate;
mod autostart;
mod sysproxy;
mod winauth;
pub mod winreg;
#[cfg(windows)]
mod tray;
#[cfg(not(windows))]
#[path="tray_portable.rs"]
mod tray;
mod platform;
mod helpers;
pub mod torrent;
pub mod video;
pub mod debrid;
pub mod geo;
pub mod remote;
pub mod rss;

use app::CraftApp;
use clap::Parser;
use std::sync::Arc;

// Force NVIDIA Optimus and AMD PowerXpress to strictly use the Integrated GPU (iGPU)
// and NEVER engage the power-hungry discrete NVIDIA GPU.
#[cfg(target_os = "windows")]
#[no_mangle]
#[used]
pub static NvOptimusEnablement: u32 = 0x00000000;

#[cfg(target_os = "windows")]
#[no_mangle]
#[used]
pub static AmdPowerXpressRequestHighPerformance: i32 = 0;

/// Persist panics to %APPDATA%/cx_downloader/crash.log so a crash can be
/// diagnosed after the fact (the message also goes to the console).
fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let msg = format!("panic: {info}\nlocation: {:?}\nbacktrace:\n{bt}\n", info.location());
        if let Some(dir) = model::config_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("crash.log"), &msg);
        }
        eprintln!("{msg}");
        prev(info);
    }));
}

fn main() -> eframe::Result<()> {
    // Migrate legacy `idm_rust` config (queue/settings/inbox) forward.
    model::migrate_config();
    if let Err(e)=model::secure_config_directory() { eprintln!("Could not protect application state directory: {e}"); }
    install_panic_hook();
    // Native-messaging host and standalone dialog dispatch: check ONLY the primary
    // mode flag (`args.get(1)`) so untrusted values passed after `--filename` or
    // `--url` can never smuggle a mode switch like `--native-host`.
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--native-host") => return native_host::run(),
        Some("--confirm-download") => { tray::schedule_startup_trim(); return confirm::run(); }
        Some("--links") => { tray::schedule_startup_trim(); return links::run(); }
        Some("--progress") => { tray::schedule_startup_trim(); return progress::run(); }
        Some("--complete") => { tray::schedule_startup_trim(); return complete::run(); }
        Some("--basket") => { tray::schedule_startup_trim(); return basket::run_basket(); }
        Some("--settings") => { tray::schedule_startup_trim(); return settings::run(); }
        Some("--mini") => { tray::schedule_startup_trim(); return basket::run_mini(); }
        _ => {}
    }
    // Started by a one-click update: wait for the old version to close,
    // then start the window as usual.
    let after_update = args.iter().any(|a| a == "--wait-pid");
    // A sign-in launch (Start with Windows) opens the window into the tray.
    let at_startup = autostart::is_startup_launch(&args);
    if after_update {
        selfupdate::wait_for_previous(&args);
    }
    // Filter out renderer-only flags so `--software` launches the GUI normally.
    let cli_args: Vec<String> = args
        .iter()
        .filter(|a| a.as_str() != "--software" && a.as_str() != "--cpu-render")
        .cloned()
        .collect();
    // CLI mode when a subcommand is given (`--help` works too).
    if cli_args.len() > 1 && !after_update && !at_startup {
        match cli::Cli::try_parse_from(&cli_args) {
            Ok(c) => {
                if let Err(e) = cli::run(c) {
                    eprintln!("error: {e:#}");
                    std::process::exit(1);
                }
                return Ok(());
            }
            Err(e) => {
                // clap handles --help/--version (exit 0) vs real errors (exit 2).
                e.exit();
            }
        }
    }

    // One manager window only. A second launch (Start menu, pinned shortcut,
    // taskbar) wakes the running instance and raises it instead of opening a
    // fresh window behind whatever the user is looking at. If `--startup` is
    // fired while already running, exit quietly without stealing focus.
    let _instance = match tray::claim_main_instance_or_wake(!at_startup) {
        Some(slot) => slot,
        None => return Ok(()),
    };

    // Tell Windows Graphics to prefer the Integrated Power-Saving GPU for this app
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            let _ = crate::winreg::native::set_hkcu_string(
                r"Software\Microsoft\DirectX\UserGpuPreferences",
                &exe.to_string_lossy(),
                "GpuPreference=1;",
            );
        }
    }

    // Cap Tokio worker threads: async I/O handles 64+ concurrent downloads effortlessly
    // on 4 worker threads, preventing 16-24 idle thread stacks on high-core CPUs.
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .max_blocking_threads(12)
            .thread_stack_size(1024 * 1024)
            .enable_all()
            .build()
            .expect("tokio runtime"),
    );
    // Prune stale job-*.lock (> 1h) and audit-held-*.lock (> 60s) files once at startup.
    std::thread::spawn(|| {
        if let Some(dir) = model::config_dir() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                let job_cutoff = std::time::Duration::from_secs(3600);
                let audit_cutoff = std::time::Duration::from_secs(60);
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let cutoff = if name.starts_with("job-") && name.ends_with(".lock") {
                        Some(job_cutoff)
                    } else if name.starts_with("audit-held-") && name.ends_with(".lock") {
                        Some(audit_cutoff)
                    } else {
                        None
                    };
                    if let Some(cutoff) = cutoff {
                        if let Ok(meta) = entry.metadata() {
                            if meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > cutoff) {
                                let _ = std::fs::remove_file(entry.path());
                            }
                        }
                    }
                }
            }
        }
    });
    // No OS caption: the app paints its own title bar (brand, menus, search,
    // update chip, window buttons — `main_window_titlebar.html`). Drag, resize,
    // snap and double-click still go through the OS (`StartDrag` / `BeginResize`).
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 660.0])
        .with_min_inner_size([900.0, 520.0])
        .with_decorations(false);
    if at_startup {
        viewport = viewport.with_visible(false);
    }
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = gpu::native_options(viewport);
    // Schedule a background 3.5s post-startup working-set trim (independent of
    // egui's repaint loop) to release untouched DXGI enumeration pages (~190 MB).
    tray::schedule_startup_trim();
    // Site rules for the browser extension: newer ones from the project, at
    // most once a day, off the UI thread.
    std::thread::spawn(crate::native_host::refresh_site_rules);
    eframe::run_native(
        crate::model::APP_NAME,
        options,
        Box::new(|cc| {
            crate::app::setup_fonts(cc);
            app::apply_theme(&cc.egui_ctx, &app::stored_theme());

            Ok(Box::new(CraftApp::new(rt.clone())))
        }),
    )
}
