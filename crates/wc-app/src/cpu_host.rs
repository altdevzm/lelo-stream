//! Pure-CPU window host backed by `winit` + `egui-winit` + [`CpuRenderer`].
//!
//! On Windows, frames are presented directly with Win32 GDI (`SetDIBitsToDevice`),
//! which works on every Windows version and display driver — including OpenGL 1.1,
//! Microsoft Basic Display Adapter, VMs, and Remote Desktop — with zero GPU required.

use crate::{app::WirecastApp, cpu_renderer::CpuRenderer, theme};
use eframe::egui;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

#[derive(Debug)]
enum UserEvent {
    RequestRepaint,
}

struct CpuApp {
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    window: Option<Arc<Window>>,
    viewport_builder: egui::ViewportBuilder,
    viewport_info: egui::ViewportInfo,
    actions_requested: egui::ahash::HashSet<egui_winit::ActionRequested>,
    renderer: CpuRenderer,
    app: Option<WirecastApp>,
    proxy: EventLoopProxy<UserEvent>,
    repaint_at: Option<Instant>,
    exiting: bool,
    init_error: Option<String>,
}

impl CpuApp {
    fn new(viewport_builder: egui::ViewportBuilder, proxy: EventLoopProxy<UserEvent>) -> Self {
        let egui_ctx = egui::Context::default();
        theme::apply_wirecast_theme(&egui_ctx);

        let cb_proxy = proxy.clone();
        egui_ctx.set_request_repaint_callback(move |info| {
            if info.delay <= Duration::from_millis(16) {
                let _ = cb_proxy.send_event(UserEvent::RequestRepaint);
            }
        });

        Self {
            egui_ctx,
            egui_state: None,
            window: None,
            viewport_builder,
            viewport_info: egui::ViewportInfo::default(),
            actions_requested: egui::ahash::HashSet::default(),
            renderer: CpuRenderer::new(),
            app: None,
            proxy,
            repaint_at: None,
            exiting: false,
            init_error: None,
        }
    }

    fn shutdown_app(&mut self) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        if let Some(app) = self.app.take() {
            app.output.stop_all();
            app.media.stop_all();
        }
    }

    fn render_frame(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some(egui_state), Some(app)) = (
            self.window.as_ref(),
            self.egui_state.as_mut(),
            self.app.as_mut(),
        ) else {
            return;
        };

        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }

        let raw_input = egui_state.take_egui_input(window);
        let full_output = self.egui_ctx.run(raw_input, |ctx| {
            app.render_ui(ctx);
        });

        egui_state.handle_platform_output(window, full_output.platform_output);

        let mut close_requested = false;
        if let Some(root_vp) = full_output.viewport_output.get(&egui::ViewportId::ROOT) {
            if root_vp
                .commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Close))
            {
                close_requested = true;
            }
            egui_winit::process_viewport_commands(
                &self.egui_ctx,
                &mut self.viewport_info,
                root_vp.commands.clone(),
                window,
                &mut self.actions_requested,
            );
            let delay = root_vp.repaint_delay;
            if delay.is_zero() {
                window.request_redraw();
                self.repaint_at = Some(Instant::now() + Duration::from_millis(16));
            } else if delay < Duration::from_secs(3600) {
                self.repaint_at = Some(Instant::now() + delay);
            } else {
                self.repaint_at = None;
            }
        } else {
            self.repaint_at = Some(Instant::now() + Duration::from_millis(33));
        }

        // Drain clipboard actions requested via viewport commands.
        for action in self.actions_requested.drain() {
            let _ = action;
        }

        self.renderer
            .apply_textures_delta(&full_output.textures_delta);
        let clipped_primitives = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        // Dark studio clear color matching Lelo Stream theme.
        self.renderer.paint(
            size.width as usize,
            size.height as usize,
            full_output.pixels_per_point,
            [24, 24, 28, 255],
            &clipped_primitives,
        );

        present_buffer(
            window,
            self.renderer.width,
            self.renderer.height,
            &self.renderer.buffer,
        );

        if close_requested {
            self.shutdown_app();
            event_loop.exit();
        }
    }
}

impl ApplicationHandler<UserEvent> for CpuApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = match egui_winit::create_window(
            &self.egui_ctx,
            event_loop,
            &self.viewport_builder,
        ) {
            Ok(w) => Arc::new(w),
            Err(err) => {
                self.init_error = Some(format!("Failed to create window for CPU mode: {err}"));
                event_loop.exit();
                return;
            }
        };

        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            Some(8192),
        );

        let mut app = WirecastApp::new_instance();
        if let Some(arg) = std::env::args().nth(1) {
            let p = std::path::Path::new(&arg);
            if p.exists() && p.is_file() {
                app.cmd_load_document_path(&arg);
                app.active_dialog = None;
            }
        }
        app.set_status(
            "Running in CPU compatibility mode (no compatible GPU driver detected).",
            false,
        );

        window.request_redraw();
        let _ = self.proxy.send_event(UserEvent::RequestRepaint);
        self.window = Some(window);
        self.egui_state = Some(egui_state);
        self.app = Some(app);
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        if matches!(event, UserEvent::RequestRepaint) {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().is_none_or(|w| w.id() != window_id) {
            return;
        }

        if let (Some(window), Some(egui_state)) = (self.window.as_ref(), self.egui_state.as_mut()) {
            let response = egui_state.on_window_event(window, &event);
            if response.repaint {
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                self.shutdown_app();
                event_loop.exit();
            }
            WindowEvent::Resized(_) => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                self.render_frame(event_loop);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.exiting {
            return;
        }
        if let Some(when) = self.repaint_at {
            if when <= Instant::now() {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(16),
                ));
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(when));
            }
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.shutdown_app();
    }
}

pub fn run_cpu_app(viewport: egui::ViewportBuilder) -> Result<(), String> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| format!("Failed to create CPU event loop: {e}"))?;
    let proxy = event_loop.create_proxy();
    let mut cpu_app = CpuApp::new(viewport, proxy);
    event_loop
        .run_app(&mut cpu_app)
        .map_err(|e| format!("CPU window loop error: {e}"))?;
    if let Some(err) = cpu_app.init_error {
        return Err(err);
    }
    Ok(())
}

pub fn cpu_presenter_available() -> bool {
    cfg!(target_os = "windows")
}

#[cfg(target_os = "windows")]
fn present_buffer(window: &Window, width: usize, height: usize, buffer: &[u32]) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    if width == 0 || height == 0 || buffer.len() < width * height {
        return;
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn SetDIBitsToDevice(
            hdc: *mut c_void,
            x_dest: i32,
            y_dest: i32,
            w: u32,
            h: u32,
            x_src: i32,
            y_src: i32,
            start_scan: u32,
            c_lines: u32,
            lpv_bits: *const c_void,
            lpbmi: *const BitmapInfo,
            color_use: u32,
        ) -> i32;
    }

    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as *mut c_void;

    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: width as i32,
            // Negative height indicates a top-down DIB matching CpuRenderer::buffer.
            bi_height: -(height as i32),
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };

    unsafe {
        let hdc = GetDC(hwnd);
        if !hdc.is_null() {
            SetDIBitsToDevice(
                hdc,
                0,
                0,
                width as u32,
                height as u32,
                0,
                0,
                0,
                height as u32,
                buffer.as_ptr() as *const c_void,
                &bmi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(hwnd, hdc);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn present_buffer(_window: &Window, _width: usize, _height: usize, _buffer: &[u32]) {}
