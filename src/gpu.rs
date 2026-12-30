//! Universal graphics & low-power / zero-GPU rendering configuration.
//!
//! Ensures CX Downloader runs smoothly on EVERY PC:
//! - Dual-GPU laptops & desktops (AMD/Intel iGPU + NVIDIA/AMD dGPU):
//!   selects the integrated GPU via DirectX 12 (`wgpu`), keeping discrete
//!   graphics cards (e.g. NVIDIA RTX) completely idle (0% usage, 0 MB VRAM).
//! - Old PCs, VMs, Remote Desktop (RDP), and machines with NO graphics card:
//!   automatically uses Microsoft Basic Render Driver (WARP) CPU software
//!   rasterization via DX12, or falls back to OpenGL (`glow`) if DX12/Vulkan
//!   is unavailable (e.g. legacy Windows 7/8).
//! - Optional explicit software/CPU mode (`"render_mode": "software"` in
//!   `ui.json`, `--software`, or `CX_SOFTWARE_RENDER=1`): forces 0% GPU usage
//!   even on single-dGPU desktops.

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
        configure_windows_renderer(&mut opts);
    }

    opts
}

#[cfg(windows)]
fn configure_windows_renderer(opts: &mut eframe::NativeOptions) {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;

    // Escape hatch for debugging or legacy OpenGL-only environments.
    if std::env::var("CX_RENDERER")
        .ok()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("opengl") || v.trim().eq_ignore_ascii_case("glow"))
    {
        opts.renderer = eframe::Renderer::Glow;
        return;
    }

    let backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    let probe = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });
    // On ancient OSes without DX12/Vulkan/WARP, gracefully fall back to OpenGL (`glow`).
    if probe.enumerate_adapters(backends).is_empty() {
        opts.renderer = eframe::Renderer::Glow;
        return;
    }

    let software_only = want_software_mode();
    let selector: eframe::egui_wgpu::NativeAdapterSelectorMethod =
        std::sync::Arc::new(move |adapters, surface| {
            let mut candidates: Vec<(u8, u8, &wgpu::Adapter)> = adapters
                .iter()
                .filter(|a| surface.map_or(true, |s| a.is_surface_supported(s)))
                .map(|a| {
                    let info = a.get_info();
                    let dev_rank = if software_only {
                        match info.device_type {
                            wgpu::DeviceType::Cpu => 0,
                            wgpu::DeviceType::IntegratedGpu => 1,
                            wgpu::DeviceType::VirtualGpu => 2,
                            wgpu::DeviceType::DiscreteGpu => 3,
                            wgpu::DeviceType::Other => 4,
                        }
                    } else {
                        match info.device_type {
                            // Prefer integrated GPU (Intel/AMD iGPU) so discrete GPUs stay 0% idle.
                            // On no-GPU/VM/old PCs, only Cpu (WARP) or VirtualGpu is present and wins automatically.
                            wgpu::DeviceType::IntegratedGpu => 0,
                            wgpu::DeviceType::VirtualGpu => 1,
                            wgpu::DeviceType::DiscreteGpu => 2,
                            wgpu::DeviceType::Cpu => 3,
                            wgpu::DeviceType::Other => 4,
                        }
                    };
                    let backend_rank = match info.backend {
                        wgpu::Backend::Dx12 => 0,
                        wgpu::Backend::Vulkan => 1,
                        _ => 2,
                    };
                    (dev_rank, backend_rank, a)
                })
                .collect();
            candidates.sort_by_key(|(d, b, _)| (*d, *b));
            candidates
                .first()
                .map(|(_, _, a)| (*a).clone())
                .ok_or_else(|| "No compatible graphics or software adapter found".to_string())
        });

    opts.renderer = eframe::Renderer::Wgpu;
    opts.wgpu_options = WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(WgpuSetupCreateNew {
            instance_descriptor: wgpu::InstanceDescriptor {
                backends,
                ..Default::default()
            },
            power_preference: wgpu::PowerPreference::LowPower,
            native_adapter_selector: Some(selector),
            ..Default::default()
        }),
        ..Default::default()
    };
}
