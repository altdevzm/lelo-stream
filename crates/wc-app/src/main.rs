mod app;
mod cpu_host;
mod cpu_renderer;
mod graphics;
mod icons;
mod theme;
mod ui;

use app::WirecastApp;
use eframe::egui;
use std::sync::Arc;

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/lelo_logo.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Cap the compositor's rayon pool. By default rayon spawns one worker per logical core,
    // and those workers spin-wait between the many small per-frame jobs, which showed up as
    // every core at ~30% before even going live. Half the cores (2..=4) is plenty for 854x480.
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let workers = (cores / 2).clamp(2, 4);
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .thread_name(|i| format!("lelo-compositor-{i}"))
        .build_global();

    let user_forced = std::env::var("LELO_RENDERER")
        .ok()
        .and_then(|v| graphics::parse_forced_backend(&v));
    let internal_forced = std::env::var("LELO_RENDERER_INTERNAL")
        .ok()
        .and_then(|v| graphics::parse_forced_backend(&v));
    let tried = std::env::var("LELO_RENDERER_TRIED")
        .map(|v| graphics::parse_tried_list(&v))
        .unwrap_or_default();

    let initial_probe = if user_forced.is_none() && internal_forced.is_none() {
        let probe = graphics::probe_wgpu_adapters();
        log::info!(
            "Detected {} hardware and {} software wgpu adapter(s): {}",
            probe.hardware_count,
            probe.cpu_count,
            if probe.summaries.is_empty() {
                "none".to_string()
            } else {
                probe.summaries.join(", ")
            }
        );
        Some(probe)
    } else {
        None
    };

    let backend = if let Some(b) = user_forced.or(internal_forced) {
        b
    } else {
        graphics::select_initial_backend(None, initial_probe.as_ref().unwrap())
    };
    log::info!("Starting Lelo Stream with renderer: {}", backend.label());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Untitled 1 - Lelo Stream")
        .with_inner_size([1440.0, 860.0])
        .with_min_inner_size([1200.0, 680.0]);
    #[cfg(not(target_os = "macos"))]
    {
        // Use sleek custom-rendered broadcast titlebar controls (−, □, ×) instead of fuzzy OS CSD buttons
        viewport = viewport.with_decorations(false);
    }
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let result = if backend == graphics::SelectedBackend::Cpu {
        cpu_host::run_cpu_app(viewport).map_err(|msg| eframe::Error::AppCreation(msg.into()))
    } else {
        let native_options = graphics::build_native_options(viewport, backend);
        eframe::run_native(
            "Lelo Stream",
            native_options,
            Box::new(|cc| {
                theme::apply_wirecast_theme(&cc.egui_ctx);
                let mut app = WirecastApp::new(cc);
                // Allow double-clicking or passing a `.lelo` / `.wcst` project file on the CLI
                if let Some(arg) = std::env::args().nth(1) {
                    let p = std::path::Path::new(&arg);
                    if p.exists() && p.is_file() {
                        app.cmd_load_document_path(&arg);
                        app.active_dialog = None;
                    }
                }
                Ok(Box::new(app))
            }),
        )
    };

    if let Err(err) = result {
        let err_msg = err.to_string();
        let next_tried_csv = graphics::format_tried_list(&tried, backend);
        let probe = initial_probe.unwrap_or_else(graphics::probe_wgpu_adapters);

        if let Some(fallback) = graphics::next_fallback_backend(
            backend,
            &graphics::parse_tried_list(&next_tried_csv),
            user_forced.is_some(),
            &probe,
            cpu_host::cpu_presenter_available(),
        ) {
            log::warn!(
                "Renderer {} failed ({err_msg}); retrying with {}",
                backend.label(),
                fallback.label()
            );
            match graphics::relaunch_with_backend(fallback, &next_tried_csv) {
                Ok(status) => {
                    std::process::exit(status.code().unwrap_or(1));
                }
                Err(spawn_err) => {
                    log::error!("Failed to relaunch with fallback renderer: {spawn_err}");
                }
            }
        }

        graphics::report_startup_error(backend, &next_tried_csv, &probe, &err_msg);
        return Err(err);
    }

    Ok(())
}
