use eframe::{egui, egui_wgpu, wgpu};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedBackend {
    Wgpu,
    Glow,
    WgpuFallback,
    Cpu,
}

impl SelectedBackend {
    pub fn as_env_str(self) -> &'static str {
        match self {
            Self::Wgpu => "wgpu",
            Self::Glow => "glow",
            Self::WgpuFallback => "wgpu-fallback",
            Self::Cpu => "cpu",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Wgpu => "wgpu (hardware GPU)",
            Self::Glow => "glow (OpenGL compatibility)",
            Self::WgpuFallback => "wgpu (software fallback)",
            Self::Cpu => "CPU software rasterizer (Win32 GDI)",
        }
    }
}

pub fn parse_forced_backend(val: &str) -> Option<SelectedBackend> {
    match val.trim().to_ascii_lowercase().as_str() {
        "wgpu" => Some(SelectedBackend::Wgpu),
        "glow" | "gl" | "opengl" => Some(SelectedBackend::Glow),
        "wgpu-fallback" | "fallback" | "software" => Some(SelectedBackend::WgpuFallback),
        "cpu" | "gdi" | "software-cpu" => Some(SelectedBackend::Cpu),
        _ => None,
    }
}

#[derive(Clone, Debug, Default)]
pub struct AdapterProbe {
    pub hardware_count: usize,
    pub cpu_count: usize,
    pub summaries: Vec<String>,
}

impl AdapterProbe {
    pub fn has_cpu(&self) -> bool {
        self.cpu_count > 0
    }

    pub fn has_hardware(&self) -> bool {
        self.hardware_count > 0
    }

    pub fn format_list(&self) -> String {
        if self.summaries.is_empty() {
            "(none found)".to_string()
        } else {
            self.summaries.join("\n  - ")
        }
    }
}

fn default_wgpu_backends() -> wgpu::Backends {
    wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY | wgpu::Backends::GL)
}

pub fn probe_wgpu_adapters() -> AdapterProbe {
    let backends = default_wgpu_backends();
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        flags: wgpu::InstanceFlags::from_build_config().with_env(),
        backend_options: wgpu::BackendOptions::from_env_or_default(),
    });
    let adapters = instance.enumerate_adapters(backends);

    let mut probe = AdapterProbe::default();
    for adapter in adapters {
        let info = adapter.get_info();
        match info.device_type {
            wgpu::DeviceType::Cpu => probe.cpu_count += 1,
            _ => probe.hardware_count += 1,
        }
        let driver = if info.driver.is_empty() {
            String::new()
        } else {
            format!(", driver: {}", info.driver)
        };
        probe.summaries.push(format!(
            "{} ({:?}, {:?}{})",
            info.name, info.backend, info.device_type, driver
        ));
    }
    probe
}

fn adapter_rank(device_type: wgpu::DeviceType, prefer_cpu: bool) -> u8 {
    if prefer_cpu {
        match device_type {
            wgpu::DeviceType::Cpu => 4,
            wgpu::DeviceType::VirtualGpu => 3,
            wgpu::DeviceType::IntegratedGpu => 2,
            wgpu::DeviceType::DiscreteGpu => 1,
            wgpu::DeviceType::Other => 0,
        }
    } else {
        match device_type {
            wgpu::DeviceType::DiscreteGpu => 4,
            wgpu::DeviceType::IntegratedGpu => 3,
            wgpu::DeviceType::VirtualGpu => 2,
            wgpu::DeviceType::Other => 1,
            wgpu::DeviceType::Cpu => 0,
        }
    }
}

fn select_wgpu_adapter(
    adapters: &[wgpu::Adapter],
    compatible_surface: Option<&wgpu::Surface<'_>>,
    prefer_cpu: bool,
) -> Result<wgpu::Adapter, String> {
    if adapters.is_empty() {
        return Err("No wgpu adapters were found on this system.".to_string());
    }

    let mut best: Option<&wgpu::Adapter> = None;
    let mut best_rank = 0u8;
    let mut descriptions = Vec::with_capacity(adapters.len());

    for adapter in adapters {
        let info = adapter.get_info();
        let supported = compatible_surface.is_none_or(|s| adapter.is_surface_supported(s));
        descriptions.push(format!(
            "{} ({:?}, {:?}, surface_supported={supported})",
            info.name, info.backend, info.device_type
        ));
        if !supported {
            continue;
        }
        let rank = adapter_rank(info.device_type, prefer_cpu);
        if best.is_none() || rank > best_rank {
            best = Some(adapter);
            best_rank = rank;
        }
    }

    if let Some(adapter) = best {
        let info = adapter.get_info();
        log::info!(
            "Selected wgpu adapter: {} ({:?}, {:?})",
            info.name,
            info.backend,
            info.device_type
        );
        Ok(adapter.clone())
    } else {
        Err(format!(
            "No surface-compatible wgpu adapter found among: {}",
            descriptions.join("; ")
        ))
    }
}

pub fn select_initial_backend(
    forced: Option<SelectedBackend>,
    probe: &AdapterProbe,
) -> SelectedBackend {
    if let Some(b) = forced {
        return b;
    }
    if probe.has_hardware() {
        SelectedBackend::Wgpu
    } else {
        // When no hardware wgpu adapter is available, try OpenGL (`glow`) before
        // falling back to a CPU/software wgpu adapter (like DX12 WARP). Older GPUs
        // that lack DX12/Vulkan/GL 3.3+ often still run smoothly on OpenGL 2.0-3.2.
        SelectedBackend::Glow
    }
}

pub fn next_fallback_backend(
    current: SelectedBackend,
    tried: &[String],
    user_forced: bool,
    probe: &AdapterProbe,
    cpu_available: bool,
) -> Option<SelectedBackend> {
    if user_forced {
        return None;
    }
    let already_tried = |b: SelectedBackend| tried.iter().any(|t| t == b.as_env_str());

    match current {
        SelectedBackend::Wgpu => {
            if !already_tried(SelectedBackend::Glow) {
                Some(SelectedBackend::Glow)
            } else if probe.has_cpu() && !already_tried(SelectedBackend::WgpuFallback) {
                Some(SelectedBackend::WgpuFallback)
            } else if cpu_available && !already_tried(SelectedBackend::Cpu) {
                Some(SelectedBackend::Cpu)
            } else {
                None
            }
        }
        SelectedBackend::Glow => {
            if probe.has_cpu() && !already_tried(SelectedBackend::WgpuFallback) {
                Some(SelectedBackend::WgpuFallback)
            } else if cpu_available && !already_tried(SelectedBackend::Cpu) {
                Some(SelectedBackend::Cpu)
            } else {
                None
            }
        }
        SelectedBackend::WgpuFallback => {
            if cpu_available && !already_tried(SelectedBackend::Cpu) {
                Some(SelectedBackend::Cpu)
            } else {
                None
            }
        }
        SelectedBackend::Cpu => None,
    }
}

pub fn parse_tried_list(csv: &str) -> Vec<String> {
    csv.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

pub fn format_tried_list(tried: &[String], current: SelectedBackend) -> String {
    let mut list = tried.to_vec();
    let cur = current.as_env_str();
    if !list.iter().any(|t| t == cur) {
        list.push(cur.to_string());
    }
    list.join(",")
}

pub fn build_native_options(
    viewport: egui::ViewportBuilder,
    backend: SelectedBackend,
) -> eframe::NativeOptions {
    match backend {
        SelectedBackend::Glow | SelectedBackend::Cpu => eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            hardware_acceleration: eframe::HardwareAcceleration::Preferred,
            viewport,
            ..Default::default()
        },
        SelectedBackend::Wgpu | SelectedBackend::WgpuFallback => {
            let prefer_cpu = backend == SelectedBackend::WgpuFallback;
            let backends = default_wgpu_backends();
            let power_preference = if prefer_cpu {
                wgpu::PowerPreference::LowPower
            } else {
                wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance)
            };

            let wgpu_setup = egui_wgpu::WgpuSetup::CreateNew(egui_wgpu::WgpuSetupCreateNew {
                instance_descriptor: wgpu::InstanceDescriptor {
                    backends,
                    flags: wgpu::InstanceFlags::from_build_config().with_env(),
                    backend_options: wgpu::BackendOptions::from_env_or_default(),
                },
                power_preference,
                native_adapter_selector: Some(Arc::new(move |adapters, surface| {
                    select_wgpu_adapter(adapters, surface, prefer_cpu)
                })),
                device_descriptor: Arc::new(|adapter| {
                    let adapter_limits = adapter.limits();
                    let base_limits = if adapter.get_info().backend == wgpu::Backend::Gl {
                        wgpu::Limits::downlevel_webgl2_defaults()
                    } else {
                        wgpu::Limits::default()
                    };
                    let max_tex_2d = adapter_limits.max_texture_dimension_2d.min(8192);
                    wgpu::DeviceDescriptor {
                        label: Some("egui wgpu device"),
                        required_features: wgpu::Features::default(),
                        required_limits: wgpu::Limits {
                            max_texture_dimension_2d: max_tex_2d,
                            ..base_limits.using_resolution(adapter_limits)
                        },
                        memory_hints: wgpu::MemoryHints::default(),
                    }
                }),
                trace_path: std::env::var("WGPU_TRACE").ok().map(PathBuf::from),
            });

            eframe::NativeOptions {
                renderer: eframe::Renderer::Wgpu,
                wgpu_options: egui_wgpu::WgpuConfiguration {
                    wgpu_setup,
                    ..Default::default()
                },
                viewport,
                ..Default::default()
            }
        }
    }
}

/// Re-launch the current executable with a fallback renderer so `winit` always
/// starts with a completely fresh `EventLoop` and graphics context.
pub fn relaunch_with_backend(
    backend: SelectedBackend,
    next_tried_csv: &str,
) -> std::io::Result<std::process::ExitStatus> {
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env("LELO_RENDERER_INTERNAL", backend.as_env_str())
        .env("LELO_RENDERER_TRIED", next_tried_csv)
        .status()
}

pub fn startup_error_log_path() -> PathBuf {
    let db_path = wc_core::storage::default_db_path();
    db_path
        .parent()
        .map(|p| p.join("startup-error.log"))
        .unwrap_or_else(|| PathBuf::from("startup-error.log"))
}

pub fn report_startup_error(
    backend: SelectedBackend,
    tried_csv: &str,
    probe: &AdapterProbe,
    err: &str,
) {
    let log_path = startup_error_log_path();
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S %z");
    let report = format!(
        "Lelo Stream {} ({}/{})\n\
         Time: {}\n\
         Last renderer attempted: {}\n\
         All renderers attempted: {}\n\
         Detected wgpu adapters:\n  - {}\n\
         Error: {}\n\n\
         How to fix:\n\
         1. Install or update your GPU driver (Intel, AMD, or NVIDIA).\n\
            On Windows, open Device Manager -> Display adapters. If it shows\n\
            \"Microsoft Basic Display Adapter\", Windows only provides OpenGL 1.1\n\
            and lacks hardware DX12/Vulkan/OpenGL acceleration.\n\
         2. If running inside a VM or Remote Desktop session, enable GPU/3D\n\
            acceleration or launch directly on the host desktop.\n\
         3. For diagnostics, run from a terminal with:\n\
            RUST_LOG=wgpu_hal=debug,wgpu_core=debug,egui_wgpu=debug\n\
         4. You can also test forcing a backend with LELO_RENDERER=glow or\n\
            WGPU_BACKEND=dx12.\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        timestamp,
        backend.label(),
        tried_csv,
        probe.format_list(),
        err,
    );

    log::error!("{report}");

    let log_note = if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
        match std::fs::write(&log_path, &report) {
            Ok(()) => format!("\nDiagnostic log saved to:\n{}", log_path.display()),
            Err(_) => String::new(),
        }
    } else {
        String::new()
    };

    if std::env::var_os("LELO_NO_ERROR_DIALOG").is_none() {
        let summary = format!(
            "Lelo Stream could not initialize a compatible graphics renderer.\n\n\
             Attempted: {tried_csv}\n\
             Detected wgpu adapters: {}\n\
             Error: {err}\n\n\
             Common causes & fixes:\n\
             • Outdated or missing GPU driver (e.g. \"Microsoft Basic Display Adapter\" \
               only provides OpenGL 1.1). Install your latest Intel, AMD, or NVIDIA driver.\n\
             • Remote Desktop / VM without 3D graphics acceleration.\n\
             • Older GPU without DirectX 12 / Vulkan / OpenGL 2.0+ support.{log_note}",
            if probe.summaries.is_empty() {
                "none".to_string()
            } else {
                probe.summaries.join(", ")
            },
        );
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Lelo Stream — Graphics Error")
            .set_description(&summary)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_forced_backend_variants() {
        assert_eq!(parse_forced_backend("wgpu"), Some(SelectedBackend::Wgpu));
        assert_eq!(parse_forced_backend("GLOW"), Some(SelectedBackend::Glow));
        assert_eq!(parse_forced_backend("opengl"), Some(SelectedBackend::Glow));
        assert_eq!(
            parse_forced_backend("software"),
            Some(SelectedBackend::WgpuFallback)
        );
        assert_eq!(parse_forced_backend("cpu"), Some(SelectedBackend::Cpu));
        assert_eq!(parse_forced_backend("gdi"), Some(SelectedBackend::Cpu));
        assert_eq!(parse_forced_backend("auto"), None);
    }

    #[test]
    fn initial_backend_prefers_hardware_wgpu_then_glow() {
        let empty = AdapterProbe::default();
        assert_eq!(select_initial_backend(None, &empty), SelectedBackend::Glow);

        let cpu_only = AdapterProbe {
            hardware_count: 0,
            cpu_count: 1,
            summaries: vec!["WARP".into()],
        };
        assert_eq!(
            select_initial_backend(None, &cpu_only),
            SelectedBackend::Glow
        );

        let hw = AdapterProbe {
            hardware_count: 1,
            cpu_count: 0,
            summaries: vec!["Intel UHD".into()],
        };
        assert_eq!(select_initial_backend(None, &hw), SelectedBackend::Wgpu);

        assert_eq!(
            select_initial_backend(Some(SelectedBackend::Wgpu), &empty),
            SelectedBackend::Wgpu
        );
    }

    #[test]
    fn fallback_sequence_covers_wgpu_glow_and_cpu() {
        let cpu_probe = AdapterProbe {
            hardware_count: 1,
            cpu_count: 1,
            summaries: vec!["GPU".into(), "WARP".into()],
        };
        let no_cpu_probe = AdapterProbe {
            hardware_count: 0,
            cpu_count: 0,
            summaries: vec![],
        };

        assert_eq!(
            next_fallback_backend(
                SelectedBackend::Wgpu,
                &["wgpu".into()],
                false,
                &cpu_probe,
                true
            ),
            Some(SelectedBackend::Glow)
        );
        assert_eq!(
            next_fallback_backend(
                SelectedBackend::Glow,
                &["wgpu".into(), "glow".into()],
                false,
                &cpu_probe,
                true
            ),
            Some(SelectedBackend::WgpuFallback)
        );
        assert_eq!(
            next_fallback_backend(
                SelectedBackend::WgpuFallback,
                &["wgpu".into(), "glow".into(), "wgpu-fallback".into()],
                false,
                &cpu_probe,
                true
            ),
            Some(SelectedBackend::Cpu)
        );
        assert_eq!(
            next_fallback_backend(
                SelectedBackend::Glow,
                &["glow".into()],
                false,
                &no_cpu_probe,
                true
            ),
            Some(SelectedBackend::Cpu)
        );
        assert_eq!(
            next_fallback_backend(
                SelectedBackend::Glow,
                &["glow".into()],
                false,
                &no_cpu_probe,
                false
            ),
            None
        );
        assert_eq!(
            next_fallback_backend(
                SelectedBackend::Cpu,
                &["glow".into(), "cpu".into()],
                false,
                &no_cpu_probe,
                true
            ),
            None
        );
        assert_eq!(
            next_fallback_backend(
                SelectedBackend::Wgpu,
                &["wgpu".into()],
                true,
                &cpu_probe,
                true
            ),
            None
        );
    }

    #[test]
    fn adapter_rank_orders_properly() {
        assert!(
            adapter_rank(wgpu::DeviceType::DiscreteGpu, false)
                > adapter_rank(wgpu::DeviceType::IntegratedGpu, false)
        );
        assert!(
            adapter_rank(wgpu::DeviceType::IntegratedGpu, false)
                > adapter_rank(wgpu::DeviceType::Cpu, false)
        );
        assert!(
            adapter_rank(wgpu::DeviceType::Cpu, true)
                > adapter_rank(wgpu::DeviceType::DiscreteGpu, true)
        );
    }
}
