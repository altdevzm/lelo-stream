mod app;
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
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let workers = (cores / 2).clamp(2, 4);
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .thread_name(|i| format!("lelo-compositor-{i}"))
        .build_global();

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

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport,
        ..Default::default()
    };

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
}
