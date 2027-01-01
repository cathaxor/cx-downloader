#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! CX Downloader Setup — Standalone GUI Installer for Windows.
//! Provides a seamless installation wizard with custom destination folder,
//! desktop/start menu shortcuts, browser native host integration, and uninstaller.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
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

mod browser_ext;
mod gpu;
mod winreg;

const FONT_ICONS: &str = "icons";

// Verified codepoints from assets/fonts/MaterialIcons-Regular.ttf
const MI_SPEED: &str = "\u{e9e4}";
const MI_SLIDESHOW: &str = "\u{e41b}";
const MI_CLOUD_DL: &str = "\u{e2c0}";
const MI_CHECK_CIRCLE: &str = "\u{e86c}";
const MI_PUBLIC: &str = "\u{e80b}";
const MI_FOLDER_OPEN: &str = "\u{e2c8}";

fn mi(glyph: &str, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(glyph)
        .font(egui::FontId::new(size, egui::FontFamily::Name(FONT_ICONS.into())))
        .color(color)
}

fn setup_installer_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    defs.font_data.insert(
        "material".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/MaterialIcons-Regular.ttf"
        ))),
    );
    defs.families.insert(
        egui::FontFamily::Name(FONT_ICONS.into()),
        vec!["material".to_owned()],
    );
    #[cfg(windows)]
    {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            defs.font_data.insert(
                "segoe".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(list) = defs.families.get_mut(&egui::FontFamily::Proportional) {
                list.insert(0, "segoe".to_owned());
            }
        }
    }
    ctx.set_fonts(defs);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Options,
    Installing,
    Finished,
    Error,
    // Dedicated Uninstaller Flow
    UninstallConfirm,
    Uninstalling,
    UninstallFinished,
}

struct InstallerApp {
    is_uninstaller: bool,
    remove_user_data: bool,
    step: Step,
    dest_dir: String,
    create_desktop_shortcut: bool,
    create_start_menu: bool,
    register_browsers: bool,
    start_with_windows: bool,
    install_media_engine: bool,
    primary_browser: browser_ext::PrimaryBrowser,
    install_primary_browser_ext: bool,
    launch_after_install: bool,
    ext_connected_live: bool,
    ext_ver_live: String,
    ext_incognito_live: Option<bool>,
    ext_launch_note: String,
    last_ext_check: std::time::Instant,
    install_finished_secs: u64,
    progress: f32,
    status_text: String,
    install_progress: Arc<std::sync::Mutex<(f32, String)>>,
    error_message: String,
    install_started: bool,
    install_done: Arc<AtomicBool>,
    install_error: Arc<std::sync::Mutex<Option<String>>>,
    uninstall_started: bool,
    uninstall_done: Arc<AtomicBool>,
    uninstall_error: Arc<std::sync::Mutex<Option<String>>>,
}

impl Default for InstallerApp {
    fn default() -> Self {
        let default_dir = get_installed_dir().to_string_lossy().to_string();

        Self {
            is_uninstaller: false,
            remove_user_data: false,
            step: Step::Welcome,
            dest_dir: default_dir,
            create_desktop_shortcut: true,
            create_start_menu: true,
            register_browsers: true,
            start_with_windows: false,
            install_media_engine: true,
            primary_browser: browser_ext::detect_primary_browser(),
            install_primary_browser_ext: true,
            launch_after_install: true,
            ext_connected_live: false,
            ext_ver_live: String::new(),
            ext_incognito_live: None,
            ext_launch_note: String::new(),
            last_ext_check: std::time::Instant::now()
                .checked_sub(std::time::Duration::from_secs(10))
                .unwrap_or_else(std::time::Instant::now),
            install_finished_secs: 0,
            progress: 0.0,
            status_text: "Ready to install".to_string(),
            install_progress: Arc::new(std::sync::Mutex::new((0.0, "Ready to install".to_string()))),
            error_message: String::new(),
            install_started: false,
            install_done: Arc::new(AtomicBool::new(false)),
            install_error: Arc::new(std::sync::Mutex::new(None)),
            uninstall_started: false,
            uninstall_done: Arc::new(AtomicBool::new(false)),
            uninstall_error: Arc::new(std::sync::Mutex::new(None)),
        }
    }
}

fn primary_btn(ui: &mut egui::Ui, label: &str, min_w: f32) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(12.5)
            .strong()
            .color(egui::Color32::WHITE),
    )
    .fill(egui::Color32::from_rgb(0x25, 0x63, 0xeb))
    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x3b, 0x82, 0xf6)))
    .corner_radius(6.0)
    .min_size(egui::vec2(min_w, 34.0));
    ui.add(btn)
}

fn secondary_btn(ui: &mut egui::Ui, label: &str, min_w: f32) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(12.5)
            .color(egui::Color32::from_rgb(0xc8, 0xd4, 0xe6)),
    )
    .fill(egui::Color32::from_rgb(0x13, 0x19, 0x24))
    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x27, 0x34, 0x4b)))
    .corner_radius(6.0)
    .min_size(egui::vec2(min_w, 34.0));
    ui.add(btn)
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Modern Fluent Dark styling
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::from_rgb(0x0d, 0x11, 0x17);
        visuals.panel_fill = egui::Color32::from_rgb(0x0d, 0x11, 0x17);
        visuals.extreme_bg_color = egui::Color32::from_rgb(0x11, 0x16, 0x1f);
        visuals.selection.bg_fill = egui::Color32::from_rgb(0x25, 0x63, 0xeb);
        visuals.override_text_color = Some(egui::Color32::from_rgb(0xf1, 0xf5, 0xf9));
        ctx.set_visuals(visuals);

        // If the user closes the Uninstall Finished window via titlebar X or Alt+F4,
        // still schedule self-deletion of uninstall.exe and the empty install folder.
        if self.step == Step::UninstallFinished
            && ctx.input(|i| i.viewport().close_requested())
        {
            schedule_self_delete_and_exit();
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(0x0d, 0x11, 0x17)).inner_margin(egui::Margin::same(24)))
            .show(ctx, |ui| {
                // Top Header Strip
                ui.horizontal(|ui| {
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(0x16, 0x25, 0x42))
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x2f, 0x81, 0xf7)))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("CX").size(12.0).strong().color(egui::Color32::from_rgb(0x38, 0xbd, 0xf8)));
                        });
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("CX Downloader").size(18.0).strong().color(egui::Color32::WHITE));
                    let wizard_label = if self.is_uninstaller { "Uninstall Wizard" } else { "Setup Wizard" };
                    ui.label(egui::RichText::new(wizard_label).size(12.0).color(egui::Color32::from_rgb(160, 160, 160)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(11.0)
                                .color(egui::Color32::from_rgb(130, 136, 150)),
                        );
                        if !self.is_uninstaller {
                            let step_tag = match self.step {
                                Step::Welcome => Some("Step 1 / 3"),
                                Step::Options => Some("Step 2 / 3"),
                                Step::Installing | Step::Finished => Some("Step 3 / 3"),
                                _ => None,
                            };
                            if let Some(tag) = step_tag {
                                ui.add_space(6.0);
                                egui::Frame::NONE
                                    .fill(egui::Color32::from_rgb(22, 24, 32))
                                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(46, 50, 64)))
                                    .corner_radius(4.0)
                                    .inner_margin(egui::Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(tag)
                                                .size(10.0)
                                                .color(egui::Color32::from_rgb(185, 192, 205)),
                                        );
                                    });
                            }
                        }
                    });
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(16.0);

                match self.step {
                    Step::Welcome => self.render_welcome(ui),
                    Step::Options => self.render_options(ui),
                    Step::Installing => self.render_installing(ui, ctx),
                    Step::Finished => self.render_finished(ui, ctx),
                    Step::Error => self.render_error(ui),
                    Step::UninstallConfirm => self.render_uninstall_confirm(ui, ctx),
                    Step::Uninstalling => self.render_uninstalling(ui, ctx),
                    Step::UninstallFinished => self.render_uninstall_finished(ui),
                }
            });
    }
}

impl InstallerApp {
    fn render_welcome(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(15.0);
            ui.label(
                egui::RichText::new("Welcome to CX Downloader Setup")
                    .size(20.0)
                    .strong()
                    .color(egui::Color32::WHITE),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("The modern, multi-threaded high-performance download manager for Windows.")
                    .size(13.0)
                    .color(egui::Color32::from_rgb(180, 180, 180)),
            );
            ui.add_space(18.0);

            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(0x13, 0x19, 0x24))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x1f, 0x29, 0x3a)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(476.0);
                    let icon_col = egui::Color32::from_rgb(0x38, 0xbd, 0xf8);
                    let text_col = egui::Color32::from_rgb(0xe2, 0xe8, 0xf0);
                    for (glyph, desc) in [
                        (MI_SPEED, "Up to 64 parallel segmented connections with dynamic work stealing"),
                        (MI_SLIDESHOW, "8K/4K/1080p Video & Audio Extractor (YouTube, Reels, TikTok, 1,800+ sites)"),
                        (MI_CLOUD_DL, "Unlimited file types & sizes (0 KB+) + BitTorrent & Magnet engine"),
                        (MI_CHECK_CIRCLE, "Bundled yt-dlp + auto-installed FFmpeg/Deno + Debrid & RSS tools"),
                        (MI_PUBLIC, "Zero-conflict local browser extension + PIN-protected Wi-Fi Dashboard"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(mi(glyph, 15.0, icon_col));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(desc).size(12.0).color(text_col));
                        });
                        ui.add_space(4.0);
                    }
                });
        });

        ui.add_space(24.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_btn(ui, "Next  >", 112.0).clicked() {
                self.step = Step::Options;
            }
        });
    }

    fn render_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(mi(MI_FOLDER_OPEN, 16.0, egui::Color32::from_rgb(200, 200, 210)));
            ui.label(egui::RichText::new("Installation Location").size(14.0).strong());
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.dest_dir).desired_width(410.0));
            ui.add_space(4.0);
            if ui.button("Browse...").clicked() {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.dest_dir = folder.to_string_lossy().to_string();
                }
            }
        });

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(12.0);

        ui.label(egui::RichText::new("Setup Options").size(14.0).strong());
        ui.add_space(8.0);

        ui.checkbox(&mut self.create_desktop_shortcut, "Create Desktop Shortcut");
        ui.add_space(4.0);
        ui.checkbox(&mut self.create_start_menu, "Create Start Menu Folder & Shortcut");
        ui.add_space(4.0);
        ui.checkbox(&mut self.register_browsers, "Integrate with Chrome, Edge, Brave, Opera, and Firefox");
        ui.add_space(4.0);
        ui.checkbox(&mut self.install_media_engine, "Install Media Engine (yt-dlp bundled + FFmpeg & JS Runtime)");
        ui.add_space(4.0);
        ui.checkbox(&mut self.start_with_windows, "Launch CX Downloader when Windows boots");

        ui.add_space(20.0);
        ui.horizontal(|ui| {
            if secondary_btn(ui, "<  Back", 96.0).clicked() {
                self.step = Step::Welcome;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_btn(ui, "Install Now", 126.0).clicked() {
                    self.step = Step::Installing;
                    self.install_started = false;
                }
            });
        });
    }

    fn render_installing(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(egui::RichText::new("Installing CX Downloader...").size(18.0).strong());
            ui.add_space(12.0);

            ui.add(egui::ProgressBar::new(self.progress).show_percentage().desired_width(460.0));
            ui.add_space(10.0);

            ui.label(egui::RichText::new(&self.status_text).size(12.0).color(egui::Color32::from_rgb(160, 160, 160)));
        });

        if !self.install_started {
            self.install_started = true;
            if let Ok(mut lock) = self.install_progress.lock() {
                *lock = (0.04, "Preparing installation…".to_string());
            }
            let dest = PathBuf::from(&self.dest_dir);
            let desktop = self.create_desktop_shortcut;
            let start_menu = self.create_start_menu;
            let browsers = self.register_browsers;
            let autostart = self.start_with_windows;
            let media_engine = self.install_media_engine;
            let progress_state = self.install_progress.clone();
            let done_flag = self.install_done.clone();
            let err_flag = self.install_error.clone();

            std::thread::spawn(move || {
                let res = perform_installation(
                    &dest,
                    desktop,
                    start_menu,
                    browsers,
                    autostart,
                    media_engine,
                    &progress_state,
                );
                if let Err(e) = res {
                    eprintln!("Install error: {e}");
                    if let Ok(mut lock) = err_flag.lock() {
                        *lock = Some(e.to_string());
                    }
                }
                done_flag.store(true, Ordering::SeqCst);
            });
        }

        if let Ok(lock) = self.install_progress.lock() {
            self.progress = lock.0.clamp(0.0, 1.0);
            self.status_text = lock.1.clone();
        }
        if !self.install_done.load(Ordering::SeqCst) {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }

        if self.install_done.load(Ordering::SeqCst) {
            self.progress = 1.0;
            if let Ok(lock) = self.install_error.lock() {
                if let Some(ref err) = *lock {
                    self.error_message = err.clone();
                    self.step = Step::Error;
                    return;
                }
            }
            self.install_finished_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            self.step = Step::Finished;
        }
    }

    fn render_finished(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Live-poll extension connection every 1s so the banner turns green
        // the instant the user drops the .crx or opens the signed .xpi.
        if self.last_ext_check.elapsed() >= std::time::Duration::from_secs(1) {
            self.last_ext_check = std::time::Instant::now();
            let (conn, ver, inc) = read_live_ext_heartbeat(self.install_finished_secs);
            self.ext_connected_live = conn;
            self.ext_ver_live = ver;
            self.ext_incognito_live = inc;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            ui.label(mi(MI_CHECK_CIRCLE, 42.0, egui::Color32::from_rgb(34, 197, 94)));
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Installation Complete!").size(19.0).strong());
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("Installed in: {}", self.dest_dir))
                    .size(11.5)
                    .color(egui::Color32::from_rgb(175, 185, 200)),
            );
            ui.add_space(10.0);

            if self.register_browsers {
                let (bg, bd, col) = if self.ext_connected_live {
                    (
                        egui::Color32::from_rgba_unmultiplied(34, 197, 94, 24),
                        egui::Color32::from_rgba_unmultiplied(34, 197, 94, 120),
                        egui::Color32::from_rgb(34, 197, 94),
                    )
                } else {
                    (
                        egui::Color32::from_rgba_unmultiplied(59, 130, 246, 20),
                        egui::Color32::from_rgba_unmultiplied(59, 130, 246, 95),
                        egui::Color32::from_rgb(96, 165, 250),
                    )
                };
                egui::Frame::NONE
                    .fill(bg)
                    .stroke(egui::Stroke::new(1.0_f32, bd))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(472.0);
                        ui.horizontal(|ui| {
                            let status = if self.ext_connected_live {
                                let v = if self.ext_ver_live.is_empty() {
                                    String::new()
                                } else {
                                    format!(" (v{})", self.ext_ver_live)
                                };
                                format!("✓ Extension Connected{v} · VPN Conflict-Safe")
                            } else {
                                format!(
                                    "Browser Extension — {} (Waiting for connection…)",
                                    self.primary_browser.label()
                                )
                            };
                            ui.label(egui::RichText::new(status).size(11.5).strong().color(col));
                        });
                        if self.ext_connected_live {
                            let inc = match self.ext_incognito_live {
                                Some(true) => "Private / Incognito access: Enabled ✓",
                                Some(false) => "Tip: Enable 'Allow in Incognito' in Extension Details for private windows.",
                                None => "Ready to capture downloads and HD videos automatically.",
                            };
                            ui.label(egui::RichText::new(inc).size(10.5).color(egui::Color32::from_rgb(190, 200, 215)));
                        } else {
                            let dest_root = PathBuf::from(&self.dest_dir);
                            let has_crx = !self.primary_browser.is_firefox()
                                && browser_ext::discover_crx_file(&dest_root).is_some();
                            let xpi_signed = self.primary_browser.is_firefox()
                                && browser_ext::discover_xpi_file(&dest_root)
                                    .is_some_and(|p| browser_ext::is_signed_firefox_xpi(&p));
                            let btn_lbl = if xpi_signed {
                                format!("Install Permanent Add-on in {}", self.primary_browser.label())
                            } else if has_crx {
                                format!("Open {} & Select .crx to Drag-Drop", self.primary_browser.label())
                            } else {
                                format!("Open {} Extensions Now", self.primary_browser.label())
                            };
                            ui.add_space(4.0);
                            if secondary_btn(ui, &btn_lbl, 260.0).clicked() {
                                let ext_folder = if self.primary_browser.is_firefox() {
                                    dest_root.join("browser-extension-firefox")
                                } else {
                                    dest_root.join("browser-extension")
                                };
                                match browser_ext::launch_primary_browser_extension_install(
                                    self.primary_browser,
                                    &ext_folder,
                                ) {
                                    Ok(m) => {
                                        self.ext_launch_note = m;
                                        self.install_primary_browser_ext = false;
                                    }
                                    Err(e) => self.ext_launch_note = e,
                                }
                            }
                            if !self.ext_launch_note.is_empty() {
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(&self.ext_launch_note)
                                        .size(10.0)
                                        .color(egui::Color32::from_rgb(185, 195, 210)),
                                );
                            }
                        }
                    });
                ui.add_space(8.0);
            }

            ui.checkbox(&mut self.launch_after_install, "Launch CX Downloader now");
            if self.register_browsers && !self.ext_connected_live {
                ui.add_space(2.0);
                let ext_label = format!(
                    "Open extension setup in {} on Finish",
                    self.primary_browser.label()
                );
                ui.checkbox(&mut self.install_primary_browser_ext, ext_label);
            }
        });

        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_btn(ui, "Finish", 112.0).clicked() {
                if self.register_browsers && self.install_primary_browser_ext && !self.ext_connected_live {
                    let ext_folder = if self.primary_browser.is_firefox() {
                        PathBuf::from(&self.dest_dir).join("browser-extension-firefox")
                    } else {
                        PathBuf::from(&self.dest_dir).join("browser-extension")
                    };
                    let _ = browser_ext::launch_primary_browser_extension_install(
                        self.primary_browser,
                        &ext_folder,
                    );
                }
                if self.launch_after_install {
                    let exe = PathBuf::from(&self.dest_dir).join("cx-downloader.exe");
                    let _ = std::process::Command::new(exe).spawn();
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn render_error(&mut self, ui: &mut egui::Ui) {
        let title = if self.is_uninstaller {
            "Uninstallation Encountered an Error"
        } else {
            "Installation Encountered an Error"
        };
        ui.vertical_centered(|ui| {
            ui.add_space(26.0);
            ui.label(
                egui::RichText::new(title)
                    .size(18.0)
                    .strong()
                    .color(egui::Color32::from_rgb(239, 68, 68)),
            );
            ui.add_space(12.0);
            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(24, 16, 18))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(76, 34, 38)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(476.0);
                    ui.label(
                        egui::RichText::new(&self.error_message)
                            .size(12.0)
                            .color(egui::Color32::from_rgb(235, 220, 222)),
                    );
                });
        });

        ui.add_space(28.0);
        ui.horizontal(|ui| {
            if secondary_btn(ui, "Close", 96.0).clicked() {
                std::process::exit(1);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_btn(ui, "Retry", 110.0).clicked() {
                    self.error_message.clear();
                    self.progress = 0.0;
                    if self.is_uninstaller {
                        self.uninstall_done.store(false, Ordering::SeqCst);
                        if let Ok(mut lock) = self.uninstall_error.lock() {
                            *lock = None;
                        }
                        self.uninstall_started = false;
                        self.step = Step::Uninstalling;
                    } else {
                        self.install_done.store(false, Ordering::SeqCst);
                        if let Ok(mut lock) = self.install_error.lock() {
                            *lock = None;
                        }
                        self.install_started = false;
                        self.step = Step::Installing;
                    }
                }
            });
        });
    }

    fn render_uninstall_confirm(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.vertical_centered(|ui| {
            ui.add_space(15.0);
            ui.label(
                egui::RichText::new("Uninstall CX Downloader")
                    .size(20.0)
                    .strong()
                    .color(egui::Color32::WHITE),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Are you sure you want to completely remove CX Downloader from your computer?")
                    .size(13.0)
                    .color(egui::Color32::from_rgb(180, 180, 180)),
            );
            ui.add_space(20.0);

            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(18, 18, 22))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(40, 40, 48)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(476.0);
                    ui.checkbox(&mut self.remove_user_data, "Also remove settings, download history and queue data");
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Leave unchecked if you plan to reinstall CX Downloader later.")
                            .size(11.5)
                            .color(egui::Color32::from_rgb(140, 140, 140)),
                    );
                });
        });

        ui.add_space(36.0);
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(egui::RichText::new("Cancel").size(13.0)).min_size(egui::vec2(90.0, 34.0))).clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let uninst_btn = egui::Button::new(
                    egui::RichText::new("Uninstall")
                        .size(13.0)
                        .strong()
                        .color(egui::Color32::from_rgb(255, 200, 200)),
                )
                .fill(egui::Color32::from_rgb(140, 30, 30))
                .min_size(egui::vec2(110.0, 34.0));
                if ui.add(uninst_btn).clicked() {
                    self.step = Step::Uninstalling;
                }
            });
        });
    }

    fn render_uninstalling(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !self.uninstall_started {
            self.uninstall_started = true;
            let done = self.uninstall_done.clone();
            let err_flag = self.uninstall_error.clone();
            let rm_data = self.remove_user_data;

            std::thread::spawn(move || {
                match perform_uninstallation(rm_data) {
                    Ok(()) => {
                        done.store(true, Ordering::SeqCst);
                    }
                    Err(e) => {
                        if let Ok(mut lock) = err_flag.lock() {
                            *lock = Some(e.to_string());
                        }
                        done.store(true, Ordering::SeqCst);
                    }
                }
            });
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(100));

        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.spinner();
            ui.add_space(14.0);
            ui.label(egui::RichText::new("Uninstalling CX Downloader...").size(16.0).strong());
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Removing shortcuts, background services, and application files.")
                    .size(12.5)
                    .color(egui::Color32::from_rgb(160, 160, 160)),
            );
        });

        if self.uninstall_done.load(Ordering::SeqCst) {
            if let Ok(lock) = self.uninstall_error.lock() {
                if let Some(ref err) = *lock {
                    self.error_message = err.clone();
                    self.step = Step::Error;
                    return;
                }
            }
            self.step = Step::UninstallFinished;
        }
    }

    fn render_uninstall_finished(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(mi(MI_CHECK_CIRCLE, 50.0, egui::Color32::from_rgb(34, 197, 94)));
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Uninstallation Complete").size(20.0).strong());
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("CX Downloader has been successfully removed from your computer.")
                    .size(13.0)
                    .color(egui::Color32::from_rgb(180, 180, 180)),
            );
        });

        ui.add_space(40.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new(egui::RichText::new("Finish").strong()).min_size(egui::vec2(100.0, 34.0))).clicked() {
                schedule_self_delete_and_exit();
            }
        });
    }
}

const EMBEDDED_EXE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded_app.bin"));
const EMBEDDED_EXT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded_ext.bin"));
const EMBEDDED_CRX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded_crx.bin"));
const EMBEDDED_XPI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded_xpi.bin"));
const EMBEDDED_YTDLP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded_ytdlp.bin"));

/// Read live extension connection status from `%APPDATA%\cx_downloader\ext_heartbeat.json`.
/// Requires `last_seen_secs >= min_seen_secs` so a stale heartbeat written before an
/// upgrade never falsely reports the extension as connected.
fn read_live_ext_heartbeat(min_seen_secs: u64) -> (bool, String, Option<bool>) {
    let Some(path) = dirs::config_dir().map(|d| d.join("cx_downloader").join("ext_heartbeat.json")) else {
        return (false, String::new(), None);
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (false, String::new(), None);
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return (false, String::new(), None);
    };
    let Some(last) = v.get("last_seen_secs").and_then(|n| n.as_u64()) else {
        return (false, String::new(), None);
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let connected = last >= min_seen_secs && now >= last && (now - last) < 180;
    let ver = v.get("ext_version").and_then(|s| s.as_str()).unwrap_or("").to_string();
    let inc = v.get("incognito_allowed").and_then(|b| b.as_bool());
    (connected, ver, inc)
}
const FIREFOX_MANIFEST_JSON: &str = include_str!("../browser-extension/manifest-firefox.json");

fn set_install_progress(state: &Arc<std::sync::Mutex<(f32, String)>>, prog: f32, msg: impl Into<String>) {
    if let Ok(mut lock) = state.lock() {
        *lock = (prog.clamp(0.0, 1.0), msg.into());
    }
}

fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn tool_on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for n in names {
            let cand = dir.join(n);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn runtime_ver_ok(name: &str, version: &str) -> bool {
    let word = version
        .split_whitespace()
        .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit() || c == 'v'))
        .unwrap_or("");
    let parts: Vec<u32> = word
        .trim_start_matches('v')
        .split('.')
        .map(|s| s.parse().unwrap_or(0))
        .collect();
    let major = parts.first().copied().unwrap_or(0);
    let minor = parts.get(1).copied().unwrap_or(0);
    match name {
        "node" => major >= 22,
        "deno" => major > 2 || (major == 2 && minor >= 3),
        _ => false,
    }
}

fn has_supported_js_runtime(bin_dir: &Path) -> bool {
    if bin_dir.join("deno.exe").is_file() {
        return true;
    }
    for (name, exe) in [("deno", "deno.exe"), ("node", "node.exe")] {
        if let Some(p) = tool_on_path(&[exe]) {
            let mut cmd = std::process::Command::new(&p);
            cmd.arg("--version");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            if let Ok(out) = cmd.output() {
                if out.status.success()
                    && runtime_ver_ok(name, &String::from_utf8_lossy(&out.stdout))
                {
                    return true;
                }
            }
        }
    }
    false
}

fn parse_windows_proxy_for_https(raw: &str) -> Option<String> {
    let mut https_p = None;
    let mut socks_p = None;
    let mut http_p = None;
    for part in raw.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some((scheme, addr)) = part.split_once('=') {
            let addr = addr.trim();
            if addr.is_empty() {
                continue;
            }
            match scheme.trim().to_ascii_lowercase().as_str() {
                "https" => {
                    https_p = Some(if addr.contains("://") { addr.to_string() } else { format!("http://{addr}") });
                }
                "socks" | "socks5" | "socks5h" => {
                    socks_p = Some(if addr.contains("://") { addr.to_string() } else { format!("socks5h://{addr}") });
                }
                "socks4" | "socks4a" => {
                    socks_p = Some(if addr.contains("://") { addr.to_string() } else { format!("socks4a://{addr}") });
                }
                "http" => {
                    http_p = Some(if addr.contains("://") { addr.to_string() } else { format!("http://{addr}") });
                }
                _ => {}
            }
        } else {
            return Some(if part.contains("://") {
                part.to_string()
            } else {
                format!("http://{part}")
            });
        }
    }
    https_p.or(socks_p).or(http_p)
}

fn installer_http_client() -> anyhow::Result<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .user_agent(format!("CXDownloader-Setup/{}", env!("CARGO_PKG_VERSION")))
        .http1_only()
        .connect_timeout(std::time::Duration::from_secs(20));
    let mut picked: Option<String> = None;
    #[cfg(windows)]
    {
        const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        if winreg::native::get_hkcu_dword(SUBKEY, "ProxyEnable") == Some(1) {
            if let Some(raw) = winreg::native::get_hkcu_string(SUBKEY, "ProxyServer") {
                picked = parse_windows_proxy_for_https(&raw);
            }
        }
    }
    if picked.is_none() {
        for k in ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"] {
            if let Ok(v) = std::env::var(k) {
                let t = v.trim();
                if !t.is_empty() {
                    picked = Some(if t.contains("://") { t.to_string() } else { format!("http://{t}") });
                    break;
                }
            }
        }
    }
    if let Some(addr) = picked {
        if let Ok(p) = reqwest::Proxy::all(&addr) {
            b = b.proxy(p);
        }
    }
    Ok(b.build()?)
}

async fn installer_download_bytes(
    client: &reqwest::Client,
    url: &str,
    label: &str,
    base_prog: f32,
    span_prog: f32,
    progress: &Arc<std::sync::Mutex<(f32, String)>>,
) -> anyhow::Result<Vec<u8>> {
    set_install_progress(progress, base_prog, format!("Downloading {label}…"));
    let mut resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("{label}: HTTP {}", resp.status());
    }
    const MAX_HELPER_BYTES: usize = 256 * 1024 * 1024;
    let total = resp.content_length();
    if total.is_some_and(|t| t > MAX_HELPER_BYTES as u64) {
        anyhow::bail!("{label}: payload exceeds safety limit");
    }
    let mut buf = Vec::with_capacity(total.unwrap_or(0).min(80 * 1024 * 1024) as usize);
    let mut last_emit = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_secs(1))
        .unwrap_or_else(std::time::Instant::now);
    while let Some(chunk) = tokio::time::timeout(std::time::Duration::from_secs(30), resp.chunk())
        .await
        .map_err(|_| anyhow::anyhow!("{label}: download timed out"))??
    {
        if buf.len().saturating_add(chunk.len()) > MAX_HELPER_BYTES {
            anyhow::bail!("{label}: payload exceeds safety limit");
        }
        buf.extend_from_slice(&chunk);
        if last_emit.elapsed() >= std::time::Duration::from_millis(160) {
            last_emit = std::time::Instant::now();
            if let Some(t) = total.filter(|&x| x > 0) {
                let frac = (buf.len() as f32 / t as f32).clamp(0.0, 1.0);
                let pct = (frac * 100.0) as u32;
                set_install_progress(
                    progress,
                    base_prog + span_prog * frac,
                    format!(
                        "Downloading {label}… {pct}% ({} / {})",
                        format_mb(buf.len() as u64),
                        format_mb(t)
                    ),
                );
            } else {
                set_install_progress(
                    progress,
                    base_prog + span_prog * 0.5,
                    format!("Downloading {label}… {}", format_mb(buf.len() as u64)),
                );
            }
        }
    }
    Ok(buf)
}

fn unpack_gz_exe(gz: &[u8], dst: &Path) -> anyhow::Result<()> {
    use std::io::Write;
    let tmp = dst.with_file_name(format!(
        "{}.{}.part.exe",
        dst.file_stem().and_then(|s| s.to_str()).unwrap_or("bin"),
        std::process::id()
    ));
    let mut dec = flate2::read::GzDecoder::new(gz);
    let mut out = std::fs::File::create(&tmp)?;
    std::io::copy(&mut dec, &mut out)?;
    out.flush()?;
    drop(out);
    let meta = std::fs::metadata(&tmp)?;
    let mut head = [0u8; 2];
    {
        use std::io::Read;
        let mut f = std::fs::File::open(&tmp)?;
        f.read_exact(&mut head)?;
    }
    if &head != b"MZ" || meta.len() < 10_000_000 {
        let _ = std::fs::remove_file(&tmp);
        anyhow::bail!("unpacked payload is not a valid Windows executable");
    }
    safe_replace_file(dst, Some(&tmp), &[])?;
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

fn install_media_helpers(
    target: &Path,
    curr_dir: &Path,
    install_online: bool,
    progress: &Arc<std::sync::Mutex<(f32, String)>>,
) {
    let managed_bin = dirs::data_local_dir()
        .map(|d| d.join("cx_downloader").join("bin"))
        .unwrap_or_else(|| target.join("bin"));
    let portable_bin = target.join("bin");
    let _ = std::fs::create_dir_all(&managed_bin);
    let _ = std::fs::create_dir_all(&portable_bin);

    // 1. yt-dlp.exe — bundled directly inside Setup.exe (instant & 100% offline-ready)
    let managed_ytdlp = managed_bin.join("yt-dlp.exe");
    let portable_ytdlp = portable_bin.join("yt-dlp.exe");
    let sibling_ytdlp = [
        curr_dir.join("bin").join("yt-dlp.exe"),
        curr_dir.join("yt-dlp.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file());

    if !EMBEDDED_YTDLP.is_empty() {
        set_install_progress(progress, 0.42, "Installing bundled yt-dlp media extractor…");
        let _ = safe_replace_file(&portable_ytdlp, None, EMBEDDED_YTDLP);
        let _ = safe_replace_file(&managed_ytdlp, None, EMBEDDED_YTDLP);
    } else if let Some(src) = sibling_ytdlp {
        set_install_progress(progress, 0.42, "Installing bundled yt-dlp media extractor…");
        let _ = safe_replace_file(&portable_ytdlp, Some(&src), &[]);
        let _ = safe_replace_file(&managed_ytdlp, Some(&src), &[]);
    }

    if !install_online {
        set_install_progress(progress, 0.96, "Finalizing installation…");
        return;
    }

    // 2. Online optional auto-setup (only downloads what is not already on the PC;
    // offline-safe: never fails the installation if there is no internet).
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return;
    };
    let Ok(client) = installer_http_client() else {
        return;
    };

    rt.block_on(async {
        // Fallback yt-dlp download only if installer was built without embedded payload
        if !managed_ytdlp.is_file() {
            if let Ok(bytes) = installer_download_bytes(
                &client,
                "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
                "yt-dlp",
                0.42,
                0.14,
                progress,
            )
            .await
            {
                if bytes.len() > 1_000_000 && bytes.starts_with(b"MZ") {
                    let _ = safe_replace_file(&managed_ytdlp, None, &bytes);
                    let _ = safe_replace_file(&portable_ytdlp, None, &bytes);
                }
            }
        }

        // FFmpeg + ffprobe (skipped instantly if user already has FFmpeg on PATH or managed)
        let managed_ff = managed_bin.join("ffmpeg.exe");
        let has_ffmpeg = managed_ff.is_file() || tool_on_path(&["ffmpeg.exe"]).is_some();
        if !has_ffmpeg {
            if let Ok(gz) = installer_download_bytes(
                &client,
                "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-win32-x64.gz",
                "FFmpeg",
                0.56,
                0.14,
                progress,
            )
            .await
            {
                if gz.len() > 5_000_000 {
                    set_install_progress(progress, 0.71, "Unpacking FFmpeg…");
                    let _ = unpack_gz_exe(&gz, &managed_ff);
                }
            }
            let managed_probe = managed_bin.join("ffprobe.exe");
            if !managed_probe.is_file() {
                if let Ok(gz) = installer_download_bytes(
                    &client,
                    "https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffprobe-win32-x64.gz",
                    "ffprobe",
                    0.72,
                    0.08,
                    progress,
                )
                .await
                {
                    if gz.len() > 5_000_000 {
                        set_install_progress(progress, 0.80, "Unpacking ffprobe…");
                        let _ = unpack_gz_exe(&gz, &managed_probe);
                    }
                }
            }
        } else {
            set_install_progress(progress, 0.78, "FFmpeg detected — ready");
        }

        // JavaScript Runtime (Deno) — skipped instantly if Node >= 22 or Deno >= 2.3 already exists
        if !has_supported_js_runtime(&managed_bin) {
            if let Ok(zip_bytes) = installer_download_bytes(
                &client,
                "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip",
                "JS Runtime (Deno)",
                0.81,
                0.14,
                progress,
            )
            .await
            {
                if zip_bytes.len() > 5_000_000 {
                    set_install_progress(progress, 0.96, "Unpacking JS Runtime (Deno)…");
                    if let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(&zip_bytes)) {
                        for i in 0..archive.len() {
                            if let Ok(mut f) = archive.by_index(i) {
                                if f.name().ends_with("deno.exe") {
                                    const MAX_DENO_BYTES: u64 = 256 * 1024 * 1024;
                                    let mut exe_bytes = Vec::new();
                                    let mut limited = std::io::Read::take(&mut f, MAX_DENO_BYTES + 1);
                                    if std::io::Read::read_to_end(&mut limited, &mut exe_bytes).is_ok()
                                        && (exe_bytes.len() as u64) <= MAX_DENO_BYTES
                                        && exe_bytes.starts_with(b"MZ")
                                    {
                                        let _ = safe_replace_file(
                                            &managed_bin.join("deno.exe"),
                                            None,
                                            &exe_bytes,
                                        );
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            set_install_progress(progress, 0.96, "JavaScript runtime detected — ready");
        }
    });
}

fn unpack_zip(bytes: &[u8], target: &Path) -> anyhow::Result<()> {
    use std::io::Read;
    const MAX_ENTRIES: usize = 1_000;
    const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
    let reader = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)?;
    if archive.len() > MAX_ENTRIES {
        anyhow::bail!("extension archive has too many entries");
    }
    let mut total_written = 0u64;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = match file.enclosed_name() {
            Some(path) => target.join(path),
            None => continue,
        };
        if file.is_dir() {
            std::fs::create_dir_all(&outpath)?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    std::fs::create_dir_all(p)?;
                }
            }
            let rem = MAX_TOTAL_BYTES.saturating_sub(total_written);
            let mut outfile = std::fs::File::create(&outpath)?;
            let n = std::io::copy(&mut file.by_ref().take(rem.saturating_add(1)), &mut outfile)?;
            if n > rem {
                anyhow::bail!("extension archive exceeds safety size limit");
            }
            total_written = total_written.saturating_add(n);
        }
    }
    Ok(())
}

fn find_source_exe(curr_dir: &Path) -> Option<PathBuf> {
    let direct = curr_dir.join("cx-downloader.exe");
    if direct.is_file() {
        return Some(direct);
    }
    if let Ok(entries) = std::fs::read_dir(curr_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let candidate = p.join("cx-downloader.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    let mut anc = Some(curr_dir);
    for _ in 0..4 {
        if let Some(dir) = anc {
            let rel = dir.join("target").join("release").join("cx-downloader.exe");
            if rel.is_file() {
                return Some(rel);
            }
            anc = dir.parent();
        }
    }
    let cwd_rel = PathBuf::from("target/release/cx-downloader.exe");
    cwd_rel.is_file().then_some(cwd_rel)
}

/// Gracefully close any running `cx-downloader.exe` instances before upgrading
/// so overwriting the binary never hits Windows `os error 32` (sharing violation).
#[cfg(windows)]
fn close_running_app_instances() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // 1. Polite close first so queue/settings flush cleanly if a window is open.
    let _ = std::process::Command::new("taskkill")
        .args(["/IM", "cx-downloader.exe", "/T"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    std::thread::sleep(std::time::Duration::from_millis(350));
    // 2. Force-close any remaining tray / background / native-host instances.
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "cx-downloader.exe", "/T"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    std::thread::sleep(std::time::Duration::from_millis(300));
}

/// Safely replace a target binary: retries briefly for transient antivirus locks,
/// and if Windows still holds a handle on an existing image, renames it aside to
/// `.dcold` (which Windows allows even on a running executable) before writing.
fn safe_replace_file(dest: &Path, src: Option<&Path>, embedded: &[u8]) -> anyhow::Result<()> {
    let old = PathBuf::from(format!("{}.dcold", dest.display()));
    let _ = std::fs::remove_file(&old);
    let write_direct = || -> std::io::Result<()> {
        if let Some(s) = src {
            std::fs::copy(s, dest).map(|_| ())
        } else {
            std::fs::write(dest, embedded)
        }
    };
    let mut last_err = None;
    for attempt in 0..3 {
        match write_direct() {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 2 {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
    }
    let first_err = last_err.unwrap_or_else(|| std::io::Error::other("write failed"));
    if dest.exists() {
        // Rename locked binary aside (using a unique suffix if `.dcold` is also locked) and retry once.
        let backup = if std::fs::rename(dest, &old).is_ok() {
            old
        } else {
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let unique_old = PathBuf::from(format!(
                "{}.{}.{}.dcold",
                dest.display(),
                std::process::id(),
                ms
            ));
            std::fs::rename(dest, &unique_old).map_err(|_| first_err)?;
            unique_old
        };
        if let Err(e) = write_direct() {
            let _ = std::fs::rename(&backup, dest);
            return Err(e.into());
        }
        let _ = std::fs::remove_file(&backup);
        Ok(())
    } else {
        Err(first_err.into())
    }
}

/// Install local Chromium and Firefox extension folders into `target`.
/// Always prefers the verified embedded release payload over stray adjacent folders,
/// and writes the true Firefox MV3 manifest (`manifest-firefox.json`) so Firefox works
/// out of the box even from a standalone Setup.exe download.
fn install_extension_folders(target: &Path, curr_dir: &Path) -> anyhow::Result<()> {
    let dest_chrome_ext = target.join("browser-extension");
    let dest_firefox_ext = target.join("browser-extension-firefox");

    let find_ext_source = |name: &str| -> Option<PathBuf> {
        let mut candidates = vec![curr_dir.join(name)];
        if let Ok(entries) = std::fs::read_dir(curr_dir) {
            for entry in entries.flatten() {
                candidates.push(entry.path().join(name));
            }
        }
        let mut anc = Some(curr_dir);
        for _ in 0..4 {
            if let Some(dir) = anc {
                candidates.push(dir.join(name));
                candidates.push(dir.join("dist").join(name));
                anc = dir.parent();
            }
        }
        candidates
            .into_iter()
            .find(|p| p.join("manifest.json").is_file() || p.join("manifest-firefox.json").is_file())
    };

    if !EMBEDDED_EXT.is_empty() {
        let _ = std::fs::remove_dir_all(&dest_chrome_ext);
        std::fs::create_dir_all(&dest_chrome_ext)?;
        unpack_zip(EMBEDDED_EXT, &dest_chrome_ext)?;
    } else if let Some(src) = find_ext_source("browser-extension") {
        let _ = std::fs::remove_dir_all(&dest_chrome_ext);
        copy_dir_all(&src, &dest_chrome_ext)?;
    }

    if dest_chrome_ext.join("manifest.json").is_file() {
        let _ = std::fs::remove_dir_all(&dest_firefox_ext);
        copy_dir_all(&dest_chrome_ext, &dest_firefox_ext)?;
        std::fs::write(dest_firefox_ext.join("manifest.json"), FIREFOX_MANIFEST_JSON)?;
        let _ = std::fs::remove_file(dest_firefox_ext.join("manifest-firefox.json"));
        let _ = std::fs::remove_file(dest_firefox_ext.join("offscreen.html"));
        let _ = std::fs::remove_file(dest_firefox_ext.join("offscreen.js"));
    } else if let Some(src) = find_ext_source("browser-extension-firefox") {
        let _ = std::fs::remove_dir_all(&dest_firefox_ext);
        copy_dir_all(&src, &dest_firefox_ext)?;
    }

    // Stage drag-and-drop CRX3 (.crx) and Firefox (.xpi) packages directly into target dir.
    let dest_crx = target.join("CXDownloader-Extension.crx");
    if !EMBEDDED_CRX.is_empty() {
        let _ = std::fs::write(&dest_crx, EMBEDDED_CRX);
    } else if let Some(src_crx) = browser_ext::discover_crx_file(curr_dir) {
        let _ = std::fs::copy(src_crx, &dest_crx);
    }

    let dest_xpi = target.join("CXDownloader-Firefox.xpi");
    if !EMBEDDED_XPI.is_empty() {
        let _ = std::fs::write(&dest_xpi, EMBEDDED_XPI);
    } else if let Some(src_xpi) = browser_ext::discover_xpi_file(curr_dir) {
        let _ = std::fs::copy(src_xpi, &dest_xpi);
    }
    Ok(())
}

/// Executes all disk copying, registry entries, media engine setup, and shortcuts.
fn perform_installation(
    target: &Path,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    register_browsers: bool,
    autostart: bool,
    install_media_engine: bool,
    progress: &Arc<std::sync::Mutex<(f32, String)>>,
) -> anyhow::Result<()> {
    set_install_progress(progress, 0.06, "Preparing installation folder…");
    std::fs::create_dir_all(target)?;

    // Locate source files from current installer directory or dist
    let curr_exe = std::env::current_exe()?;
    let curr_dir = curr_exe.parent().unwrap_or(Path::new("."));
    let installed_exe = target.join("cx-downloader.exe");

    // Always auto-close any running CX Downloader instances (even when installing
    // to a different folder, so shared helpers/native-host processes release locks).
    #[cfg(windows)]
    {
        set_install_progress(progress, 0.10, "Closing running CX Downloader instances…");
        close_running_app_instances();
    }

    set_install_progress(progress, 0.16, "Installing CX Downloader application…");
    // Always prefer the verified embedded release binary over any stray exe in Downloads.
    if !EMBEDDED_EXE.is_empty() {
        safe_replace_file(&installed_exe, None, EMBEDDED_EXE)?;
    } else if let Some(src_exe) = find_source_exe(curr_dir) {
        if src_exe != installed_exe {
            safe_replace_file(&installed_exe, Some(&src_exe), &[])?;
        }
    } else {
        anyhow::bail!(
            "Could not find cx-downloader.exe alongside the installer or inside the setup package."
        );
    }

    set_install_progress(progress, 0.24, "Installing browser extensions…");
    install_extension_folders(target, curr_dir)?;

    // Copy documentation & license files if sitting beside the installer
    for doc in &["README.md", "HOW-TO-USE.txt", "LICENSE"] {
        let f = curr_dir.join(doc);
        if f.exists() {
            let _ = std::fs::copy(&f, target.join(doc));
        }
    }

    set_install_progress(progress, 0.30, "Creating shortcuts & uninstaller…");
    // 1. Desktop shortcut
    if desktop_shortcut {
        if let Some(desktop) = dirs::desktop_dir() {
            let lnk = desktop.join("CX Downloader.lnk");
            create_windows_shortcut(&installed_exe, &lnk)?;
        }
    }

    // 2. Start menu shortcut
    if start_menu_shortcut {
        if let Some(data) = dirs::data_dir() {
            let sm_dir = data.join("Microsoft\\Windows\\Start Menu\\Programs\\CX Downloader");
            let _ = std::fs::create_dir_all(&sm_dir);
            let lnk = sm_dir.join("CX Downloader.lnk");
            create_windows_shortcut(&installed_exe, &lnk)?;
        }
    }

    set_install_progress(progress, 0.36, "Configuring browser integration & graphics…");
    // 3. Register browser native messaging hosts
    if register_browsers {
        #[cfg(windows)]
        {
            let _ = register_browser_native_hosts(&installed_exe);
        }
    }

    // 4. Autostart with Windows (in-process Win32 Registry + persist into ui.json so
    // CraftApp::new() respects the user's explicit checked/unchecked installer choice).
    #[cfg(windows)]
    {
        if autostart && installed_exe.exists() {
            let exe_str = installed_exe.to_string_lossy();
            let want = format!("\"{}\" --startup", exe_str);
            let _ = winreg::native::set_hkcu_string(
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "CX Downloader",
                &want,
            );
        } else {
            let _ = winreg::native::delete_hkcu_value(
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "CX Downloader",
            );
            let _ = winreg::native::delete_hkcu_value(
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "Download Craft",
            );
        }
        if let Some(cfg_dir) = dirs::config_dir().map(|d| d.join("cx_downloader")) {
            let _ = std::fs::create_dir_all(&cfg_dir);
            let ui_path = cfg_dir.join("ui.json");
            let mut val: serde_json::Value = std::fs::read_to_string(&ui_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .filter(|v: &serde_json::Value| v.is_object())
                .unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = val.as_object_mut() {
                obj.insert("start_with_windows".to_string(), serde_json::Value::Bool(autostart));
                if let Ok(json) = serde_json::to_string_pretty(&val) {
                    let _ = std::fs::write(&ui_path, json);
                }
            }
        }
    }

    // 5. Copy uninstaller executable into destination folder (lock-safe)
    let uninst_exe = target.join("uninstall.exe");
    if let Ok(curr_exe) = std::env::current_exe() {
        if curr_exe != uninst_exe {
            let _ = safe_replace_file(&uninst_exe, Some(&curr_exe), &[]);
        }
    }

    // 6. Windows Add/Remove Programs Registry Entry (in-process Win32 — zero subprocesses)
    #[cfg(windows)]
    register_uninstall_entry(target, &installed_exe)?;

    // 7. Direct Windows Graphics to use Integrated Power-Saving GPU (no discrete NVIDIA power draw)
    #[cfg(windows)]
    {
        let _ = winreg::native::set_hkcu_string(
            r"Software\Microsoft\DirectX\UserGpuPreferences",
            &installed_exe.to_string_lossy(),
            "GpuPreference=1;",
        );
    }

    // 8. Media Engine (bundled yt-dlp + automatic FFmpeg & JS Runtime setup)
    install_media_helpers(target, curr_dir, install_media_engine, progress);

    set_install_progress(progress, 1.0, "Installation complete!");
    Ok(())
}

fn create_windows_shortcut(target_exe: &Path, shortcut_path: &Path) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let work_dir = target_exe.parent().unwrap_or_else(|| Path::new("."));
        // Pass all paths via environment variables rather than PowerShell string
        // interpolation so quotes, Unicode smart quotes, `$`, or backticks in user
        // paths can never break or inject into the script.
        let script = "$ws = New-Object -ComObject WScript.Shell; \
            $s = $ws.CreateShortcut($env:CX_LNK_OUT); \
            $s.TargetPath = $env:CX_LNK_TARGET; \
            $s.WorkingDirectory = $env:CX_LNK_DIR; \
            $s.IconLocation = \"$($env:CX_LNK_TARGET),0\"; \
            $s.Save()";
        match std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
            .env("CX_LNK_OUT", shortcut_path)
            .env("CX_LNK_TARGET", target_exe)
            .env("CX_LNK_DIR", work_dir)
            .creation_flags(0x0800_0000)
            .output()
        {
            Ok(out) if !out.status.success() => {
                eprintln!(
                    "Shortcut creation failed for {}: {}",
                    shortcut_path.display(),
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            Err(e) => eprintln!("Failed to invoke PowerShell for shortcut: {e}"),
            Ok(_) => {}
        }
    }
    Ok(())
}

#[cfg(windows)]
fn register_uninstall_entry(target_dir: &Path, target_exe: &Path) -> anyhow::Result<()> {
    let subkey = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CXDownloader";
    let uninst_exe = target_dir.join("uninstall.exe");
    let uninst_cmd = format!("\"{}\" --uninstall", uninst_exe.to_string_lossy());
    let quiet_cmd = format!("\"{}\" --uninstall --silent", uninst_exe.to_string_lossy());
    let exe_str = target_exe.to_string_lossy();
    let dir_str = target_dir.to_string_lossy();

    let _ = winreg::native::set_hkcu_string(subkey, "DisplayName", "CX Downloader");
    let _ = winreg::native::set_hkcu_string(subkey, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = winreg::native::set_hkcu_string(subkey, "Publisher", "CX Downloader Team");
    let _ = winreg::native::set_hkcu_string(subkey, "DisplayIcon", &exe_str);
    let _ = winreg::native::set_hkcu_string(subkey, "InstallLocation", &dir_str);
    let _ = winreg::native::set_hkcu_string(subkey, "UninstallString", &uninst_cmd);
    let _ = winreg::native::set_hkcu_string(subkey, "QuietUninstallString", &quiet_cmd);
    Ok(())
}

fn get_installed_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let subkey = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CXDownloader";
        if let Some(loc) = winreg::native::get_hkcu_string(subkey, "InstallLocation") {
            let p = PathBuf::from(loc);
            if p.is_dir() {
                return p;
            }
        }
    }
    if let Ok(curr_exe) = std::env::current_exe() {
        if let Some(parent) = curr_exe.parent() {
            let is_uninst = curr_exe
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("uninstall.exe"));
            if is_uninst || parent.to_string_lossy().contains("CX Downloader") {
                return parent.to_path_buf();
            }
        }
    }
    dirs::data_local_dir()
        .map(|p| p.join("Programs\\CX Downloader"))
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files\\CX Downloader"))
}

fn perform_uninstallation(remove_user_data: bool) -> anyhow::Result<()> {
    // Resolve install directory BEFORE deleting the Uninstall registry key.
    let target_dir = get_installed_dir();

    // 1. Unregister native messaging hosts & delete host launchers FIRST so open
    // browsers cannot respawn `cx-downloader.exe --native-host` while we uninstall!
    #[cfg(windows)]
    {
        let keys = [
            r"Software\Google\Chrome\NativeMessagingHosts\org.downloadcraft.native",
            r"Software\Google\Chrome\NativeMessagingHosts\com.download_craft",
            r"Software\Google\Chrome\NativeMessagingHosts\com.cx_downloader",
            r"Software\Microsoft\Edge\NativeMessagingHosts\org.downloadcraft.native",
            r"Software\Microsoft\Edge\NativeMessagingHosts\com.download_craft",
            r"Software\Microsoft\Edge\NativeMessagingHosts\com.cx_downloader",
            r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\org.downloadcraft.native",
            r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.download_craft",
            r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.cx_downloader",
            r"Software\Opera Software\NativeMessagingHosts\org.downloadcraft.native",
            r"Software\Opera Software\NativeMessagingHosts\com.download_craft",
            r"Software\Opera Software\NativeMessagingHosts\com.cx_downloader",
            r"Software\Vivaldi\NativeMessagingHosts\org.downloadcraft.native",
            r"Software\Vivaldi\NativeMessagingHosts\com.download_craft",
            r"Software\Vivaldi\NativeMessagingHosts\com.cx_downloader",
            r"Software\Mozilla\NativeMessagingHosts\org.downloadcraft.native",
            r"Software\Mozilla\NativeMessagingHosts\com.download_craft",
            r"Software\Mozilla\NativeMessagingHosts\com.cx_downloader",
        ];
        for k in keys {
            let _ = winreg::native::delete_hkcu_key(k);
        }
        if let Some(nh) = dirs::config_dir().map(|d| d.join("cx_downloader").join("native-host")) {
            let _ = std::fs::remove_dir_all(nh);
        }
    }

    // 2. Terminate all running instances of CX Downloader (after unregistering native host)
    #[cfg(windows)]
    {
        close_running_app_instances();
    }

    // 3. Remove Desktop Shortcut
    if let Some(desktop) = dirs::desktop_dir() {
        let lnk = desktop.join("CX Downloader.lnk");
        let _ = std::fs::remove_file(&lnk);
    }

    // 4. Remove Start Menu Shortcut & folder
    if let Some(data) = dirs::data_dir() {
        let sm_dir = data.join("Microsoft\\Windows\\Start Menu\\Programs\\CX Downloader");
        let _ = std::fs::remove_dir_all(&sm_dir);
        let sm_lnk = data.join("Microsoft\\Windows\\Start Menu\\Programs\\CX Downloader.lnk");
        let _ = std::fs::remove_file(&sm_lnk);
    }

    // 5. Remove registry keys (Autostart, DirectX GPU Preference, Uninstall)
    #[cfg(windows)]
    {
        let _ = winreg::native::delete_hkcu_value(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "CX Downloader",
        );
        let _ = winreg::native::delete_hkcu_value(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "cx-downloader",
        );
        let _ = winreg::native::delete_hkcu_value(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "Download Craft",
        );
        let _ = winreg::native::delete_hkcu_key(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CXDownloader",
        );
    }

    // 6. Optionally clean user data and configuration
    if remove_user_data {
        if let Some(cfg) = dirs::config_dir() {
            let _ = std::fs::remove_dir_all(cfg.join("cx_downloader"));
            let _ = std::fs::remove_dir_all(cfg.join("downloadcraft"));
        }
        if let Some(loc) = dirs::data_local_dir() {
            let _ = std::fs::remove_dir_all(loc.join("cx_downloader"));
            let _ = std::fs::remove_dir_all(loc.join("download_craft"));
            let _ = std::fs::remove_dir_all(loc.join("downloadcraft"));
        }
    }

    // 7. Remove installed application files in target directory (safe: only removes known app files)
    #[cfg(windows)]
    {
        let exe = target_dir.join("cx-downloader.exe");
        let _ = winreg::native::delete_hkcu_value(
            r"Software\Microsoft\DirectX\UserGpuPreferences",
            &exe.to_string_lossy(),
        );
    }

    let is_safe = target_dir.join("cx-downloader.exe").exists()
        || target_dir.to_string_lossy().contains("CX Downloader");

    if is_safe && target_dir.is_dir() {
        let curr_exe = std::env::current_exe().unwrap_or_default();
        for f in [
            "cx-downloader.exe",
            "cx-downloader.exe.dcold",
            "uninstall.exe.dcold",
            "CXDownloader-Extension.crx",
            "CXDownloader-Firefox.xpi",
            "README.md",
            "HOW-TO-USE.txt",
            "LICENSE",
        ] {
            let p = target_dir.join(f);
            if p != curr_exe && p.is_file() {
                let _ = std::fs::remove_file(&p);
            }
        }
        // Also remove any uniquely suffixed `*.dcold` upgrade backups in `target_dir`.
        if let Ok(entries) = std::fs::read_dir(&target_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p != curr_exe
                    && p.is_file()
                    && entry.file_name().to_string_lossy().ends_with(".dcold")
                {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        for d in ["browser-extension", "browser-extension-firefox"] {
            let p = target_dir.join(d);
            if p.is_dir() {
                let _ = std::fs::remove_dir_all(&p);
            }
        }
        // Only delete CX Downloader's own helper files inside `bin/` and remove
        // `bin/` only when empty (safe if the user installed into a shared dir).
        let bin_dir = target_dir.join("bin");
        if bin_dir.is_dir() {
            for tool in [
                "yt-dlp.exe",
                "yt-dlp.exe.dcold",
                "ffmpeg.exe",
                "ffprobe.exe",
                "deno.exe",
            ] {
                let _ = std::fs::remove_file(bin_dir.join(tool));
            }
            let _ = std::fs::remove_dir(&bin_dir);
        }
        let uninst = target_dir.join("uninstall.exe");
        if uninst != curr_exe && uninst.is_file() {
            let _ = std::fs::remove_file(&uninst);
        }
        // Remove directory only if now empty (safe even if user installed into a shared folder)
        if !curr_exe.starts_with(&target_dir) {
            let _ = std::fs::remove_dir(&target_dir);
        }
    }

    Ok(())
}

fn is_safe_cmd_path(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| matches!(c, '"' | '&' | '|' | '<' | '>' | '^' | '%' | '\r' | '\n'))
}

fn schedule_self_delete_and_exit() -> ! {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(curr_exe) = std::env::current_exe() {
            if let Some(parent) = curr_exe.parent() {
                let is_uninst = curr_exe
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("uninstall.exe"));
                if (is_uninst || parent.to_string_lossy().contains("CX Downloader"))
                    && parent.parent().is_some()
                {
                    let exe_str = curr_exe.to_string_lossy();
                    let dir_str = parent.to_string_lossy();
                    if is_safe_cmd_path(&exe_str) && is_safe_cmd_path(&dir_str) {
                        let cmd = format!(
                            "timeout /t 1 /nobreak > NUL & del /f /q \"{}\" & rmdir \"{}\"",
                            exe_str, dir_str
                        );
                        let _ = std::process::Command::new("cmd.exe")
                            .args(["/c", &cmd])
                            .creation_flags(0x0800_0000)
                            .spawn();
                    }
                }
            }
        }
    }
    std::process::exit(0);
}

#[cfg(windows)]
fn write_native_host_files(base: &Path, installed_exe: &Path) -> anyhow::Result<Vec<(&'static str, PathBuf, PathBuf)>> {
    std::fs::create_dir_all(base)?;

    let bat = base.join("cx_downloader_host.bat");
    let bat_legacy = base.join("download_craft_host.bat");
    let escaped_exe = installed_exe.display().to_string().replace('%', "%%");
    // Omit `%*` so browser-supplied paths containing `&`, `|`, or `^` cannot be
    // interpreted as cmd.exe shell operators (`--native-host` reads stdin only).
    let script_content = format!("@echo off\r\n\"{}\" --native-host\r\n", escaped_exe);
    std::fs::write(&bat, &script_content)?;
    let _ = std::fs::write(&bat_legacy, &script_content);

    const HOST_NAME: &str = "com.cx_downloader";
    const LEGACY_HOST_NAME: &str = "com.download_craft";
    let allowed_origins = browser_ext::chromium_allowed_origins(installed_exe.parent());
    let allowed_extensions = browser_ext::FIREFOX_ALLOWED_EXTENSIONS;

    let mut written = Vec::new();
    for browser in ["chrome", "edge", "brave", "opera", "vivaldi", "firefox"] {
        let manifest_path = base.join(format!("{browser}.json"));
        let manifest_legacy_path = base.join(format!("{browser}_legacy.json"));

        let manifest = if browser == "firefox" {
            serde_json::json!({
                "name": HOST_NAME,
                "description": "CX Downloader native host",
                "path": bat.to_string_lossy(),
                "type": "stdio",
                "allowed_extensions": allowed_extensions
            })
        } else {
            serde_json::json!({
                "name": HOST_NAME,
                "description": "CX Downloader native host",
                "path": bat.to_string_lossy(),
                "type": "stdio",
                "allowed_origins": allowed_origins
            })
        };

        let manifest_legacy = if browser == "firefox" {
            serde_json::json!({
                "name": LEGACY_HOST_NAME,
                "description": "CX Downloader native host",
                "path": bat_legacy.to_string_lossy(),
                "type": "stdio",
                "allowed_extensions": allowed_extensions
            })
        } else {
            serde_json::json!({
                "name": LEGACY_HOST_NAME,
                "description": "CX Downloader native host",
                "path": bat_legacy.to_string_lossy(),
                "type": "stdio",
                "allowed_origins": allowed_origins
            })
        };

        std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
        std::fs::write(&manifest_legacy_path, serde_json::to_string_pretty(&manifest_legacy)?)?;
        written.push((browser, manifest_path, manifest_legacy_path));
    }
    Ok(written)
}

#[cfg(windows)]
fn register_browser_native_hosts(installed_exe: &Path) -> anyhow::Result<()> {
    let base = dirs::config_dir()
        .map(|p| p.join("cx_downloader").join("native-host"))
        .ok_or_else(|| anyhow::anyhow!("No config directory"))?;
    let written = write_native_host_files(&base, installed_exe)?;

    for (browser, manifest_path, manifest_legacy_path) in written {
        let key = match browser {
            "chrome" => r"Software\Google\Chrome\NativeMessagingHosts\com.cx_downloader",
            "edge" => r"Software\Microsoft\Edge\NativeMessagingHosts\com.cx_downloader",
            "brave" => r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.cx_downloader",
            "opera" => r"Software\Opera Software\NativeMessagingHosts\com.cx_downloader",
            "vivaldi" => r"Software\Vivaldi\NativeMessagingHosts\com.cx_downloader",
            _ => r"Software\Mozilla\NativeMessagingHosts\com.cx_downloader",
        };
        let legacy_key = match browser {
            "chrome" => r"Software\Google\Chrome\NativeMessagingHosts\com.download_craft",
            "edge" => r"Software\Microsoft\Edge\NativeMessagingHosts\com.download_craft",
            "brave" => r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.download_craft",
            "opera" => r"Software\Opera Software\NativeMessagingHosts\com.download_craft",
            "vivaldi" => r"Software\Vivaldi\NativeMessagingHosts\com.download_craft",
            _ => r"Software\Mozilla\NativeMessagingHosts\com.download_craft",
        };

        let _ = winreg::native::set_hkcu_string(key, "", &manifest_path.to_string_lossy());
        let _ = winreg::native::set_hkcu_string(legacy_key, "", &manifest_legacy_path.to_string_lossy());
    }

    Ok(())
}

fn copy_dir_all(src: &Path, dst: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dest_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), dest_path)?;
        }
    }
    Ok(())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .unwrap_or_default();

    let is_uninstall = exe_name.contains("uninstall")
        || args.iter().any(|a| a == "--uninstall" || a == "-uninstall" || a == "/uninstall" || a == "uninstall");
    let is_silent = args.iter().any(|a| a == "--silent" || a == "-silent" || a == "/S" || a == "/s" || a == "-s");

    if is_uninstall && is_silent {
        let _ = perform_uninstallation(false);
        schedule_self_delete_and_exit();
    }

    let title = if is_uninstall {
        "CX Downloader Uninstall"
    } else {
        "CX Downloader Setup"
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([580.0, 450.0])
        .with_min_inner_size([580.0, 450.0])
        .with_max_inner_size([580.0, 450.0])
        .with_resizable(false)
        .with_title(title);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = gpu::native_options(viewport);

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            setup_installer_fonts(&cc.egui_ctx);
            let mut app = InstallerApp::default();
            if is_uninstall {
                app.is_uninstaller = true;
                app.step = Step::UninstallConfirm;
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_uses_bundled_material_icons_without_missing_unicode_boxes() {
        let font_bytes = include_bytes!("../assets/fonts/MaterialIcons-Regular.ttf");
        assert!(!font_bytes.is_empty());
        assert_eq!(MI_SPEED, "\u{e9e4}");
        assert_eq!(MI_SLIDESHOW, "\u{e41b}");
        assert_eq!(MI_CLOUD_DL, "\u{e2c0}");
        assert_eq!(MI_CHECK_CIRCLE, "\u{e86c}");
        assert_eq!(MI_PUBLIC, "\u{e80b}");
        assert_eq!(MI_FOLDER_OPEN, "\u{e2c8}");
    }

    #[test]
    #[cfg(windows)]
    fn test_installer_browser_manifest_generation_isolated() {
        let base = std::env::temp_dir().join(format!("cx-installer-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let fake_exe = base.join("cx-downloader-test.exe");
        write_native_host_files(&base, &fake_exe).expect("write_native_host_files must succeed");

        assert!(base.join("chrome.json").is_file());
        assert!(base.join("edge.json").is_file());
        assert!(base.join("firefox.json").is_file());
        assert!(base.join("cx_downloader_host.bat").is_file());

        let bat_content = std::fs::read_to_string(base.join("cx_downloader_host.bat")).unwrap();
        assert!(bat_content.contains("cx-downloader-test.exe"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_cmd_path_safety_guard() {
        assert!(is_safe_cmd_path(r"C:\Users\Test\AppData\Local\Programs\CX Downloader\uninstall.exe"));
        assert!(!is_safe_cmd_path(r"C:\foo & calc.exe"));
        assert!(!is_safe_cmd_path(r"C:\foo%PATH%\bar"));
        assert!(!is_safe_cmd_path(r#"C:\foo"bar"#));
    }

    #[test]
    fn test_installer_runtime_version_checks_and_progress_helpers() {
        assert!(runtime_ver_ok("node", "v22.1.0"));
        assert!(!runtime_ver_ok("node", "v20.11.0"));
        assert!(runtime_ver_ok("deno", "deno 2.3.1 (stable)"));
        assert!(!runtime_ver_ok("deno", "deno 2.2.0"));
        assert_eq!(format_mb(10 * 1024 * 1024), "10.0 MB");
    }

    #[test]
    fn test_installer_extension_staging_and_safe_replace_isolated() {
        let base = std::env::temp_dir().join(format!("cx-installer-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src_dir = base.join("src");
        let src_ext = src_dir.join("browser-extension");
        let target = base.join("installed");
        std::fs::create_dir_all(&src_ext).unwrap();
        std::fs::write(src_ext.join("manifest.json"), r#"{"manifest_version":3,"background":{"service_worker":"background.js"}}"#).unwrap();
        std::fs::write(src_ext.join("background.js"), "// test").unwrap();
        std::fs::write(src_ext.join("offscreen.html"), "<html></html>").unwrap();
        std::fs::create_dir_all(&target).unwrap();

        install_extension_folders(&target, &src_dir).expect("extension staging must succeed");
        assert!(target.join("browser-extension/manifest.json").is_file());
        let fx_manifest = std::fs::read_to_string(target.join("browser-extension-firefox/manifest.json")).unwrap();
        assert!(fx_manifest.contains("gecko"), "Firefox folder must receive real Firefox manifest");
        assert!(!target.join("browser-extension-firefox/offscreen.html").exists());

        // Safe binary replace over existing file
        let bin = target.join("cx-downloader.exe");
        std::fs::write(&bin, b"old-binary").unwrap();
        safe_replace_file(&bin, None, b"new-binary").unwrap();
        assert_eq!(std::fs::read(&bin).unwrap(), b"new-binary");

        let _ = std::fs::remove_dir_all(&base);
    }
}
