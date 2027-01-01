//! Universal low-RAM, low-power & zero-GPU graphics configuration.
//!
//! Ensures CX Downloader stays ultra-lightweight (~30–80 MB RAM instead of
//! 500+ MB) and runs smoothly on EVERY PC:
//! - Uses **DX12 only** on Windows (never probes Vulkan/OpenGL simultaneously,
//!   which previously loaded 400+ MB of redundant AMD + NVIDIA Vulkan/OpenGL/DX12
//!   drivers into a single process).
//! - Uses `PowerPreference::LowPower` directly without double-creating a `wgpu`
//!   probe instance or enumerating every GPU, so Windows DXGI picks the single
//!   integrated GPU (or Microsoft WARP on no-GPU PCs/VMs) and keeps discrete
//!   NVIDIA/AMD GPUs completely idle (0% usage, 0 MB VRAM).
//! - Requests `MemoryHints::MemoryUsage` to minimize DX12 staging buffers.
//! - Optional explicit software/CPU mode (`"render_mode": "software"` in
//!   `ui.json`, `--software`, or `CX_SOFTWARE_RENDER=1`) forces Microsoft WARP.

#![allow(dead_code)]

/// Read saved `render_mode` ("auto" | "software") from `ui.json`, plus CLI/env overrides.
pub fn want_software_mode() -> bool {
    if std::env::args().any(|a| a == "--software" || a == "--cpu-render") {
        return true;
    }
    if let Ok(v) = std::env::var("CX_SOFTWARE_RENDER") {
        let s = v.trim();
        if s == "1" || s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("yes") {
            return true;
        }
    }
    if let Ok(v) = std::env::var("CX_RENDER_MODE") {
        if v.trim().eq_ignore_ascii_case("software") {
            return true;
        }
    }
    let Some(base) = dirs::config_dir() else {
        return false;
    };
    let path = base.join("cx_downloader").join("ui.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    val.get("render_mode")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("software"))
}

/// Build universal low-footprint `eframe::NativeOptions` for any CX Downloader window.
pub fn native_options(viewport: egui::ViewportBuilder) -> eframe::NativeOptions {
    let sw = want_software_mode();
    let mut opts = eframe::NativeOptions {
        viewport,
        vsync: true,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: if sw {
            eframe::HardwareAcceleration::Off
        } else {
            eframe::HardwareAcceleration::Preferred
        },
        ..Default::default()
    };

    #[cfg(windows)]
    {
        configure_windows_renderer(&mut opts, sw);
    }

    opts
}

#[cfg(windows)]
fn has_d3d12_runtime() -> bool {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
    let wide: Vec<u16> = "d3d12.dll\0".encode_utf16().collect();
    unsafe {
        let h = LoadLibraryW(wide.as_ptr());
        if h.is_null() {
            false
        } else {
            FreeLibrary(h);
            true
        }
    }
}

#[cfg(windows)]
fn configure_windows_renderer(opts: &mut eframe::NativeOptions, software_only: bool) {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;

    // Escape hatch for legacy Windows 7/8 OpenGL-only environments, plus automatic
    // fallback if d3d12.dll is unavailable (e.g. Win 7/8, stripped Server, Wine).
    if std::env::var("CX_RENDERER")
        .ok()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("opengl") || v.trim().eq_ignore_ascii_case("glow"))
        || !has_d3d12_runtime()
    {
        opts.renderer = eframe::Renderer::Glow;
        return;
    }

    // DX12 ONLY: never include VULKAN here! Enumerating DX12 + VULKAN simultaneously
    // forces Windows to load AMD Vulkan (92 MB), NVIDIA OpenGL/Vulkan (41 MB),
    // NVIDIA Shader Compiler (110 MB), NVIDIA DX12 (89 MB), and AMD DX12 (70 MB)
    // all into the same process (~420+ MB wasted RAM per window).
    let backends = wgpu::Backends::DX12;

    // In Auto mode, leave `native_adapter_selector: None` so wgpu calls
    // DXGI `EnumAdapterByGpuPreference(MINIMUM_POWER)` directly — opening ONLY
    // the low-power integrated GPU (or WARP on no-GPU machines) without touching
    // discrete NVIDIA/AMD driver DLLs at all.
    let selector: Option<eframe::egui_wgpu::NativeAdapterSelectorMethod> = if software_only {
        Some(std::sync::Arc::new(|adapters, surface| {
            adapters
                .iter()
                .filter(|a| surface.map_or(true, |s| a.is_surface_supported(s)))
                .min_by_key(|a| match a.get_info().device_type {
                    wgpu::DeviceType::Cpu => 0u8,
                    wgpu::DeviceType::IntegratedGpu => 1,
                    wgpu::DeviceType::VirtualGpu => 2,
                    wgpu::DeviceType::DiscreteGpu => 3,
                    wgpu::DeviceType::Other => 4,
                })
                .cloned()
                .ok_or_else(|| "No compatible DX12 or WARP adapter found".to_string())
        }))
    } else {
        None
    };

    opts.renderer = eframe::Renderer::Wgpu;
    opts.wgpu_options = WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(WgpuSetupCreateNew {
            instance_descriptor: wgpu::InstanceDescriptor {
                backends,
                ..Default::default()
            },
            power_preference: wgpu::PowerPreference::LowPower,
            native_adapter_selector: selector,
            device_descriptor: std::sync::Arc::new(|_adapter| wgpu::DeviceDescriptor {
                label: Some("cx_downloader_dx12"),
                required_features: wgpu::Features::default(),
                required_limits: wgpu::Limits {
                    max_texture_dimension_2d: 4096,
                    ..wgpu::Limits::downlevel_defaults()
                },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
            }),
        }),
        ..Default::default()
    };
}
