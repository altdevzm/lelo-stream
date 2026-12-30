use crate::theme;
use crate::ui;
use chrono::Utc;
use eframe::egui;
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;
use wc_audio::{AudioEngine, AudioSourceSpec, ChannelMixRequest};
use wc_core::{
    AppDatabase, AppPreferences, CommentOverlayConfig, EventLogEntry, InspectorTab, LogLevel,
    MediaKind, NewsTickerConfig, ProductionTemplateKind, ProjectDocument, Shot, ShotBinZoom,
    ShotLayer, SocialComment, SourceSpec, StudioWorkspace, TextWidgetConfig, UndoStack,
    blank_project_document, build_production_template, default_project_document, load_document,
    save_document,
};
use wc_media::{
    AudioDeviceInfo, CameraDeviceInfo, MediaEngine, ScreenDisplayInfo, enumerate_audio_inputs,
    enumerate_audio_outputs, enumerate_cameras, enumerate_screens,
};
use wc_output::{
    DestinationTestReport, OutputEngine, PreBroadcastChecklist, ReplayBufferEngine,
    evaluate_pre_broadcast_checklist, probe_internet_connection, spawn_destination_test,
};
use wc_render::CompositorEngine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Welcome,
    AddSource,
    OutputSettings,
    EncoderPresets,
    Preferences,
    ReplayIsoSettings,
    MultiViewerConfig,
    TransitionEditor,
    StingerManager,
    AssetManager,
    Statistics,
    EventLog,
    SocialComments,
    CustomCanvasSize,
    RenameShot,
    DuplicateShotOptions,
    AudioPluginExplorer,
    UsbDevices,
    RendezvousDashboard,
    RendezvousAudioMixer,
    DownloadManager,
    SyncTest,
    JoinZoomMeeting,
    FacebookCreatePoll,
    SendSupportInfo,
    PreBroadcastChecklist,
    RenderQueue,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewDragMode {
    Move,
    ResizeCorner(i8, i8), // (dx_sign, dy_sign) in {-1, 0, 1}
    Rotate,
}

pub struct WirecastApp {
    pub doc: ProjectDocument,
    pub current_file_path: Option<PathBuf>,
    pub undo_stack: UndoStack,
    pub clipboard_shot: Option<Shot>,
    pub preferences: AppPreferences,
    pub db: Option<AppDatabase>,

    // Real Production Engines
    pub media: MediaEngine,
    pub audio: AudioEngine,
    pub captions: wc_audio::LiveCaptionsEngine,
    pub caption_model_path: String,
    pub caption_language: String,
    pub rendezvous_server: Option<wc_media::RendezvousServer>,
    pub oauth_client_id: String,
    pub oauth_client_secret: String,
    pub oauth_rx: Option<crossbeam_channel::Receiver<Result<wc_output::OAuthResult, String>>>,
    pub oauth_status: String,
    pub lv2_host_available: bool,
    pub compositor: CompositorEngine,
    pub output: OutputEngine,
    pub protocol_mgr: wc_output::ProtocolConnectionManager,
    pub protocol_ui: crate::ui::protocol_manager_ui::ProtocolManagerUiState,
    pub replay: ReplayBufferEngine,
    pub render_queue: wc_output::RenderQueueEngine,
    pub system_monitor: wc_core::SystemResourceMonitor,
    pub hardware_recommendation: wc_core::QualityRecommendation,

    // GPU-backed egui/wgpu Textures
    pub preview_texture: Option<TextureHandle>,
    pub program_texture: Option<TextureHandle>,
    pub brand_logo_texture: Option<TextureHandle>,
    pub shot_thumbnails: HashMap<Uuid, TextureHandle>,
    last_thumb_refresh: Instant,
    last_render_tick: Instant,
    fps_counter_start: Instant,
    fps_counter_frames: u32,
    pub measured_render_fps: f32,
    pub active_transition_fraction: Option<f32>,

    // UI Workspace State
    pub inspector_open: bool,
    pub inspector_tab: InspectorTab,
    pub selected_shot_id: Option<Uuid>,
    pub selected_layer_index: usize,
    pub preview_live_split: f32,
    pub top_bottom_split: f32,
    pub preview_speed: f32,
    pub always_on_top: bool,
    pub vcam_flip_h: bool,
    pub vcam_resolution: Option<(u32, u32)>,
    pub vmic_active: bool,
    pub disable_ptz_recall: bool,
    pub secondary_live_out: bool,
    pub last_broadcast_toggle_at: Instant,

    // Secondary windows & dialogs
    pub show_audio_mixer: bool,
    pub show_multiviewer: bool,
    pub show_ptz_controller: bool,
    pub show_sports_studio: bool,
    pub show_news_studio: bool,
    pub show_podcast_studio: bool,
    pub show_design_studio: bool,
    pub show_nle_editor: bool,
    pub church: crate::ui::church_workspace::ChurchStudioState,
    pub mini_designer: crate::ui::mini_graphics_designer::MiniGraphicsDesignerState,
    pub church_start: Instant,
    pub detached_layer_window: Option<usize>,
    pub active_dialog: Option<DialogKind>,
    pub prefs_tab: usize,
    pub selected_destination_idx: usize,
    pub selected_preset_idx: usize,
    pub size_in_pixels: bool,
    pub chroma_eyedropper_active: bool,
    pub preview_drag_mode: Option<PreviewDragMode>,
    pub dragging_shot: Option<(usize, Uuid)>,
    pub available_hw_encoders: Vec<String>,
    pub osc_udp_port: u16,
    pub osc_rx: Option<crossbeam_channel::Receiver<String>>,

    // Real system USB & Audio Plugin Explorer inventories
    pub cached_usb_devices: Vec<(String, String, String)>,
    pub usb_show_all_devices: bool,
    pub cached_audio_plugins: Vec<(String, String, bool)>,

    // Rendezvous, Zoom, Facebook Poll, Duplicate Options, Support Assistant states
    pub rendezvous_session_id: String,
    pub rendezvous_active: bool,
    pub rendezvous_guests: Vec<(String, f32, bool)>,
    pub zoom_meeting_id: String,
    pub zoom_passcode: String,
    pub zoom_display_name: String,
    pub fb_poll_question: String,
    pub fb_poll_opt1: String,
    pub fb_poll_opt2: String,
    pub dup_opt_video: bool,
    pub dup_opt_audio: bool,
    pub dup_opt_media: bool,
    pub dup_opt_text: bool,
    pub support_email: String,
    pub support_first_name: String,
    pub support_last_name: String,
    pub support_company: String,
    pub support_subject: String,
    pub support_body: String,

    // Add source modal state
    pub add_source_target_layer: usize,
    pub add_source_target_shot: Option<Uuid>,
    pub add_source_category: String,
    pub add_source_search: String,
    pub add_source_selected_key: Option<String>,
    pub add_source_favorites: Vec<String>,
    pub expanded_template_cats: std::collections::HashSet<String>,
    pub add_network_url: String,
    pub cached_cameras: Vec<CameraDeviceInfo>,
    pub cached_screens: Vec<ScreenDisplayInfo>,
    pub cached_audio_inputs: Vec<AudioDeviceInfo>,
    pub cached_audio_outputs: Vec<AudioDeviceInfo>,

    // Playlists & auxiliary dialog buffers
    pub open_playlist_tabs: Vec<Uuid>,
    pub active_playlist_tab: Option<Uuid>,
    pub custom_canvas_w: String,
    pub custom_canvas_h: String,
    pub rename_shot_buf: String,
    pub renaming_master_layer: Option<usize>,
    pub rename_layer_buf: String,
    pub social_draft_author: String,
    pub social_draft_msg: String,

    // Logs & Status
    pub event_log: Vec<EventLogEntry>,
    pub status_banner: Option<(String, bool)>,

    // Live Production Studio State, 3-Stage Connection Testing & Pre-Broadcast Checklist
    #[allow(dead_code)]
    pub active_workspace: StudioWorkspace,
    pub audio_selected_layer_id: Option<Uuid>,
    pub audio_console_compact: bool,
    pub nle_active_tool: wc_core::EditTool,
    pub nle_selected_clip: Option<(usize, Uuid)>,
    pub nle_bin_search: String,
    pub nle_bin_folder: String,
    pub nle_kf_property: wc_core::AnimatableProperty,
    pub nle_kf_interp: wc_core::KeyframeInterpolation,
    pub last_recording_paths: Vec<String>,
    pub color_sub_tab: usize,
    pub color_curve_channel: usize,
    pub color_scope_mode: usize,
    pub color_scope_source_preview: bool,
    pub clipboard_grade: Option<wc_core::ColorGradeConfig>,
    pub export_container: wc_output::ExportContainer,
    pub export_codec: wc_output::ExportVideoCodec,
    pub export_aspect: wc_output::ExportAspectPreset,
    pub export_bitrate_kbps: u32,
    pub export_include_grade: bool,
    pub export_filename_buf: String,
    last_autosave_at: Instant,
    pub has_crash_recovery: bool,
    pub dest_test_reports: Arc<parking_lot::RwLock<HashMap<Uuid, DestinationTestReport>>>,
    pub internet_probe_result: Arc<parking_lot::RwLock<(bool, String)>>,
    pub sports_event_home: bool,
    pub sports_player_in: String,
    pub sports_player_out: String,
    pub news_headline_buf: String,
    pub news_presenter_buf: String,
    pub news_ticker_badge: String,
    pub news_ticker_draft: String,
    pub template_filter_cat: String,
    pub sponsor_name_buf: String,
    pub sponsor_tagline_buf: String,
    pub audience_search: String,
    pub audience_filter: String,
    pub audience_draft_platform: String,

    // Optional automated screenshot capture mode (WIRECAST_CAPTURE_DIR)
    capture_dir: Option<PathBuf>,
    capture_step: u32,
    capture_frames: u32,

    // Adaptive CPU/GPU frame-pacing & idle-render throttling state
    last_idle_canvas_refresh: Instant,
    program_was_non_empty: bool,

    // Onboarding Tour, Unsaved-Changes Close Guard & Dynamic Titlebar State
    pub onboarding: crate::ui::onboarding::OnboardingState,
    saved_doc_json: String,
    pub show_close_confirm: bool,
    pub allow_close: bool,
    last_window_title: String,
}

impl WirecastApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_instance()
    }

    pub fn new_instance() -> Self {
        let db = AppDatabase::open(&wc_core::storage::default_db_path()).ok();
        let preferences = db
            .as_ref()
            .map(|d| d.load_preferences())
            .unwrap_or_default();

        let doc = blank_project_document();
        let initial_shot = doc
            .master_layers
            .first()
            .and_then(|l| l.shots.first())
            .map(|s| s.id);

        // Compositor runs cleanly at 960x540 internal preview/live resolution for silky 30+fps real-time CPU+wgpu compositing,
        // scaling seamlessly to any output preset (720p/1080p/4K) in wc-output!
        let (comp_w, comp_h) = internal_compositor_size(doc.canvas.width, doc.canvas.height);

        let available_hw_encoders = wc_output::detect_available_hw_encoders();
        let show_welcome_on_start = preferences.show_landing_page;
        let mut app = Self {
            doc,
            current_file_path: None,
            undo_stack: UndoStack::new(),
            clipboard_shot: None,
            preferences,
            db,
            media: MediaEngine::new(),
            audio: AudioEngine::new(),
            captions: wc_audio::LiveCaptionsEngine::new(),
            caption_model_path: String::new(),
            caption_language: "en".into(),
            rendezvous_server: None,
            oauth_client_id: String::new(),
            oauth_client_secret: String::new(),
            oauth_rx: None,
            oauth_status: String::new(),
            lv2_host_available: wc_audio::is_gst_lv2_host_available(),
            compositor: CompositorEngine::new(comp_w, comp_h),
            output: OutputEngine::new(),
            protocol_mgr: wc_output::ProtocolConnectionManager::new(),
            protocol_ui: crate::ui::protocol_manager_ui::ProtocolManagerUiState::new(),
            replay: ReplayBufferEngine::new(comp_w, comp_h, 15, 20),
            render_queue: wc_output::RenderQueueEngine::new(),
            system_monitor: wc_core::SystemResourceMonitor::new(),
            preview_texture: None,
            program_texture: None,
            brand_logo_texture: None,
            shot_thumbnails: HashMap::new(),
            last_thumb_refresh: Instant::now() - std::time::Duration::from_secs(5),
            last_render_tick: Instant::now() - std::time::Duration::from_secs(1),
            fps_counter_start: Instant::now(),
            fps_counter_frames: 0,
            measured_render_fps: 30.0,
            active_transition_fraction: None,
            inspector_open: false,
            inspector_tab: InspectorTab::ShotLayers,
            selected_shot_id: initial_shot,
            selected_layer_index: 0,
            preview_live_split: 0.5,
            top_bottom_split: 0.60,
            preview_speed: 1.0,
            always_on_top: false,
            vcam_flip_h: false,
            vcam_resolution: None,
            vmic_active: false,
            disable_ptz_recall: false,
            secondary_live_out: false,
            last_broadcast_toggle_at: Instant::now() - std::time::Duration::from_secs(5),
            show_audio_mixer: false,
            show_multiviewer: false,
            show_ptz_controller: false,
            show_sports_studio: false,
            show_news_studio: false,
            show_podcast_studio: false,
            show_design_studio: false,
            show_nle_editor: false,
            church: crate::ui::church_workspace::ChurchStudioState::new(),
            mini_designer: crate::ui::mini_graphics_designer::MiniGraphicsDesignerState::new(),
            church_start: Instant::now(),
            detached_layer_window: None,
            active_dialog: if show_welcome_on_start {
                Some(DialogKind::Welcome)
            } else {
                None
            },
            prefs_tab: 0,
            selected_destination_idx: 0,
            selected_preset_idx: 0,
            size_in_pixels: true,
            chroma_eyedropper_active: false,
            preview_drag_mode: None,
            dragging_shot: None,
            available_hw_encoders: available_hw_encoders.clone(),
            hardware_recommendation: wc_core::recommend_quality_for_hardware(
                &wc_core::detect_hardware_profile(),
                &available_hw_encoders,
            ),
            osc_udp_port: 9800,
            osc_rx: None,
            cached_usb_devices: Vec::new(),
            usb_show_all_devices: false,
            cached_audio_plugins: Vec::new(),
            rendezvous_session_id: format!("WC-{}", &Uuid::new_v4().to_string()[..8].to_uppercase()),
            rendezvous_active: false,
            rendezvous_guests: Vec::new(),
            zoom_meeting_id: String::new(),
            zoom_passcode: String::new(),
            zoom_display_name: "Lelo Stream Studio".into(),
            fb_poll_question: String::new(),
            fb_poll_opt1: "Yes".into(),
            fb_poll_opt2: "No".into(),
            dup_opt_video: false,
            dup_opt_audio: false,
            dup_opt_media: true,
            dup_opt_text: true,
            support_email: String::new(),
            support_first_name: String::new(),
            support_last_name: String::new(),
            support_company: String::new(),
            support_subject: String::new(),
            support_body: String::new(),
            add_source_target_layer: 2,
            add_source_target_shot: None,
            add_source_category: "All".into(),
            add_source_search: String::new(),
            add_source_selected_key: None,
            add_source_favorites: Vec::new(),
            expanded_template_cats: std::collections::HashSet::from(["Football Live".to_string()]),
            add_network_url: String::new(),
            cached_cameras: Vec::new(),
            cached_screens: Vec::new(),
            cached_audio_inputs: Vec::new(),
            cached_audio_outputs: Vec::new(),
            open_playlist_tabs: Vec::new(),
            active_playlist_tab: None,
            custom_canvas_w: "1280".into(),
            custom_canvas_h: "720".into(),
            rename_shot_buf: String::new(),
            renaming_master_layer: None,
            rename_layer_buf: String::new(),
            social_draft_author: String::new(),
            social_draft_msg: String::new(),
            event_log: Vec::new(),
            status_banner: None,
            active_workspace: StudioWorkspace::Live,
            audio_selected_layer_id: None,
            audio_console_compact: false,
            nle_active_tool: wc_core::EditTool::Select,
            nle_selected_clip: None,
            nle_bin_search: String::new(),
            nle_bin_folder: "All".into(),
            nle_kf_property: wc_core::AnimatableProperty::Opacity,
            nle_kf_interp: wc_core::KeyframeInterpolation::EaseInOut,
            last_recording_paths: Vec::new(),
            color_sub_tab: 0,
            color_curve_channel: 0,
            color_scope_mode: 0,
            color_scope_source_preview: false,
            clipboard_grade: None,
            export_container: wc_output::ExportContainer::Mp4,
            export_codec: wc_output::ExportVideoCodec::H264,
            export_aspect: wc_output::ExportAspectPreset::Landscape1080p,
            export_bitrate_kbps: 6000,
            export_include_grade: true,
            export_filename_buf: "wirecast_export".into(),
            last_autosave_at: Instant::now(),
            has_crash_recovery: wc_core::check_autosave_recovery().is_some(),
            dest_test_reports: Arc::new(parking_lot::RwLock::new(HashMap::new())),
            internet_probe_result: Arc::new(parking_lot::RwLock::new((
                false,
                "Not yet tested — click Test All Destinations".into(),
            ))),
            sports_event_home: true,
            sports_player_in: String::new(),
            sports_player_out: String::new(),
            news_headline_buf: "BREAKING NEWS".into(),
            news_presenter_buf: "Live Anchor · Studio Desk".into(),
            news_ticker_badge: "BREAKING".into(),
            news_ticker_draft: String::new(),
            template_filter_cat: "All".into(),
            sponsor_name_buf: String::new(),
            sponsor_tagline_buf: String::new(),
            audience_search: String::new(),
            audience_filter: "All".into(),
            audience_draft_platform: "Facebook Live".into(),
            capture_dir: std::env::var_os("WIRECAST_CAPTURE_DIR").map(PathBuf::from),
            capture_step: 0,
            capture_frames: 0,
            last_idle_canvas_refresh: Instant::now() - std::time::Duration::from_secs(5),
            program_was_non_empty: true,
            onboarding: crate::ui::onboarding::OnboardingState::default(),
            saved_doc_json: String::new(),
            show_close_confirm: false,
            allow_close: false,
            last_window_title: String::new(),
        };

        // Auto-apply the hardware-recommended quality profile on startup so Lelo Stream matches this PC out of the box
        let startup_rec = wc_core::recommend_quality_for_hardware(
            &app.system_monitor.hardware,
            &app.available_hw_encoders,
        );
        app.hardware_recommendation = startup_rec.clone();
        app.cmd_apply_quality_recommendation(&startup_rec);

        app.refresh_hardware_devices();
        app.log_event(
            LogLevel::Info,
            "System",
            format!(
                "Initialized Lelo Stream (detected {} camera(s), {} display(s), {} audio input(s))",
                app.cached_cameras.len(),
                app.cached_screens.len(),
                app.cached_audio_inputs.len()
            ),
        );
        // Keep fresh Wirecast startup status bar clean (details remain in Window -> Notifications)
        app.status_banner = None;
        app.mark_document_saved();
        app
    }

    pub fn mark_document_saved(&mut self) {
        self.saved_doc_json = serde_json::to_string(&self.doc).unwrap_or_default();
    }

    pub fn has_unsaved_changes(&self) -> bool {
        if self.saved_doc_json.is_empty() {
            return false;
        }
        serde_json::to_string(&self.doc)
            .map(|cur| cur != self.saved_doc_json)
            .unwrap_or(false)
    }

    pub fn request_close_app(&mut self, ctx: &egui::Context) {
        if self.has_unsaved_changes() || self.output.is_streaming() || self.output.is_recording() {
            self.show_close_confirm = true;
        } else {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Apply a hardware-recommended or user-selected quality tier to canvas, FPS, and active encoder presets.
    pub fn cmd_apply_quality_recommendation(&mut self, rec: &wc_core::QualityRecommendation) {
        self.doc.canvas = wc_core::CanvasSize {
            width: rec.width,
            height: rec.height,
        };
        self.doc.fps = rec.fps;
        let (cw, ch) = internal_compositor_size(rec.width, rec.height);
        self.compositor.resize(cw, ch);
        for p in &mut self.doc.encoder_presets {
            p.width = rec.width;
            p.height = rec.height;
            p.fps = rec.fps;
            p.video_codec = rec.encoder.clone();
            p.video_bitrate_kbps = rec.video_bitrate_kbps;
            p.audio_bitrate_kbps = rec.audio_bitrate_kbps;
            p.keyframe_interval_frames = (rec.fps * 2).max(30);
            if rec.encoder == "libx264" {
                p.quality_preset = rec.x264_preset.clone();
            }
        }
        self.set_status(
            format!(
                "Applied recommended quality: {} ({}×{} @ {}fps, {} kbps, {})",
                rec.tier_label, rec.width, rec.height, rec.fps, rec.video_bitrate_kbps, rec.encoder
            ),
            false,
        );
    }

    pub fn set_status(&mut self, msg: impl Into<String>, is_err: bool) {
        let s = msg.into();
        self.event_log.push(EventLogEntry {
            timestamp: Utc::now(),
            level: if is_err { LogLevel::Error } else { LogLevel::Info },
            category: "UI".into(),
            message: s.clone(),
        });
        self.status_banner = Some((s, is_err));
    }

    pub fn refresh_hardware_devices(&mut self) {
        self.cached_cameras = enumerate_cameras();
        self.cached_screens = enumerate_screens();
        self.cached_audio_inputs = enumerate_audio_inputs();
        self.cached_audio_outputs = enumerate_audio_outputs();
        self.refresh_usb_devices();
        self.scan_audio_plugins();
    }

    pub fn refresh_usb_devices(&mut self) {
        self.cached_usb_devices.clear();
        #[cfg(target_os = "linux")]
        {
            if let Ok(out) = std::process::Command::new("lsusb").output() {
                if out.status.success() {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for line in txt.lines() {
                        // Format: Bus 003 Device 002: ID 046d:085e Logitech, Inc. ...
                        let bus = line.split_whitespace().nth(1).unwrap_or("001").to_string();
                        let name = line
                            .split_once("ID ")
                            .and_then(|(_, rest)| rest.split_once(' '))
                            .map(|(_, n)| n.trim().to_string())
                            .unwrap_or_else(|| line.trim().to_string());
                        if !name.is_empty() {
                            self.cached_usb_devices.push((name, format!("Bus {bus}"), "USB 2.0/3.0".into()));
                        }
                    }
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(out) = std::process::Command::new("system_profiler")
                .args(["SPUSBDataType"])
                .output()
            {
                if out.status.success() {
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        let t = line.trim();
                        if t.ends_with(':') && !t.starts_with("USB") {
                            self.cached_usb_devices.push((t.trim_end_matches(':').to_string(), "USB Bus".into(), "High/SuperSpeed".into()));
                        }
                    }
                }
            }
        }
        if self.cached_usb_devices.is_empty() {
            for cam in &self.cached_cameras {
                self.cached_usb_devices.push((cam.name.clone(), cam.path.clone(), "UVC Video".into()));
            }
        }
    }

    pub fn scan_audio_plugins(&mut self) {
        self.cached_audio_plugins = vec![
            ("Lelo Stream Parametric EQ (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream Dynamics Compressor (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream Brickwall Limiter (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream Loudness Normalizer (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream MultiBand Processor (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream De-Esser (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream Noise Reduction (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream Audio Delay (Built-in DSP)".into(), "Internal".into(), true),
            ("Lelo Stream Dub Delay (Built-in DSP)".into(), "Internal".into(), true),
        ];
        let search_dirs: &[&str] = &[
            "/usr/lib/vst3",
            "/usr/lib64/vst3",
            "/usr/lib/lv2",
            "/usr/lib64/lv2",
            "/Library/Audio/Plug-Ins/VST3",
            "/Library/Audio/Plug-Ins/Components",
            "C:\\Program Files\\Common Files\\VST3",
        ];
        for dir in search_dirs {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for entry in rd.flatten().take(32) {
                    let name = entry.file_name().to_string_lossy().to_string();
                    self.cached_audio_plugins.push((name, (*dir).to_string(), true));
                }
            }
        }
    }

    pub fn log_event(&mut self, level: LogLevel, category: &str, message: impl Into<String>) {
        let msg = message.into();
        let entry = EventLogEntry {
            timestamp: Utc::now(),
            level,
            category: category.to_string(),
            message: msg.clone(),
        };
        if let Some(db) = &self.db {
            let _ = db.append_log(&entry);
        }
        self.event_log.push(entry);
        if self.event_log.len() > 500 {
            self.event_log.remove(0);
        }
        self.status_banner = Some((msg, level == LogLevel::Error));
    }

    pub fn open_dialog(&mut self, kind: DialogKind) {
        if kind == DialogKind::AddSource {
            self.refresh_hardware_devices();
        }
        self.active_dialog = Some(kind);
    }

    pub fn push_undo(&mut self, label: &str) {
        self.undo_stack.push(label, self.doc.clone());
    }

    pub fn cmd_undo(&mut self) {
        if let Some(prev) = self.undo_stack.undo(self.doc.clone()) {
            self.doc = prev;
            self.log_event(LogLevel::Info, "Edit", "Undid last change");
        }
    }

    pub fn cmd_redo(&mut self) {
        if let Some(next) = self.undo_stack.redo(self.doc.clone()) {
            self.doc = next;
            self.log_event(LogLevel::Info, "Edit", "Redid change");
        }
    }

    pub fn cmd_go_live(&mut self) {
        self.compositor.start_transition(&mut self.doc);
    }

    pub fn cmd_new_document(&mut self) {
        self.output.stop_all();
        self.media.stop_all();
        self.doc = blank_project_document();
        self.current_file_path = None;
        self.undo_stack.clear();
        self.shot_thumbnails.clear();
        self.selected_shot_id = None;
        self.mark_document_saved();
        self.log_event(LogLevel::Info, "File", "Created new untitled document");
    }

    pub fn cmd_load_tutorial_document(&mut self) {
        self.output.stop_all();
        self.media.stop_all();
        self.doc = default_project_document();
        self.current_file_path = None;
        self.undo_stack.clear();
        self.shot_thumbnails.clear();
        self.selected_shot_id = self
            .doc
            .master_layers
            .first()
            .and_then(|l| l.shots.first())
            .map(|s| s.id);
        self.mark_document_saved();
        self.log_event(LogLevel::Info, "File", "Loaded demo production document");
    }

    /// Save current project. Returns `true` if saved cleanly (so callers like Save & Exit know whether to proceed).
    pub fn cmd_save_document(&mut self) -> bool {
        if let Some(path) = self.current_file_path.clone() {
            match save_document(&self.doc, &path) {
                Ok(()) => {
                    if let Some(db) = &self.db {
                        let _ = db.record_recent_document(&path, &self.doc.name);
                    }
                    self.mark_document_saved();
                    self.set_status(format!("Saved project: {}", path.display()), false);
                    true
                }
                Err(e) => {
                    self.set_status(format!("Save failed: {e}"), true);
                    false
                }
            }
        } else {
            self.cmd_save_document_as()
        }
    }

    /// Open native Save As dialog defaulting to `.lelo` (Lelo Stream Project). Returns `true` if saved.
    pub fn cmd_save_document_as(&mut self) -> bool {
        let default_name = if self.doc.name.trim().is_empty() || self.doc.name == "Untitled 1" {
            "production.lelo".to_string()
        } else {
            let clean = self.doc.name.trim().trim_end_matches(".lelo").trim_end_matches(".wcst");
            format!("{clean}.lelo")
        };
        if let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("Lelo Stream Project (.lelo)", &["lelo", "wcst", "json"])
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("lelo");
            }
            self.current_file_path = Some(path.clone());
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                self.doc.name = stem.to_string();
            }
            self.cmd_save_document()
        } else {
            false
        }
    }

    pub fn cmd_open_document_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Lelo Stream Project (.lelo, .wcst)", &["lelo", "wcst", "json"])
            .pick_file()
        {
            self.cmd_load_document_path(&path.to_string_lossy());
        }
    }

    pub fn cmd_load_document_path(&mut self, path_str: &str) {
        let p = Path::new(path_str);
        match load_document(p) {
            Ok(doc) => {
                self.output.stop_all();
                self.media.stop_all();
                let (cw, ch) = internal_compositor_size(doc.canvas.width, doc.canvas.height);
                self.compositor.resize(cw, ch);
                self.doc = doc;
                self.current_file_path = Some(p.to_path_buf());
                self.undo_stack.clear();
                self.shot_thumbnails.clear();
                if let Some(db) = &self.db {
                    let _ = db.record_recent_document(p, &self.doc.name);
                }
                self.mark_document_saved();
                self.set_status(format!("Opened project: {}", p.display()), false);
            }
            Err(e) => self.set_status(format!("Open failed: {e}"), true),
        }
    }

    pub fn recent_documents(&self) -> Vec<(String, String)> {
        self.db
            .as_ref()
            .map(|d| d.list_recent_documents(10))
            .unwrap_or_default()
    }

    pub fn save_preferences(&mut self) {
        if let Some(db) = &self.db {
            if let Err(e) = db.save_preferences(&self.preferences) {
                self.log_event(LogLevel::Error, "Prefs", e.to_string());
                return;
            }
        }
        self.log_event(LogLevel::Info, "Prefs", "Saved preferences to SQLite database");
    }

    pub fn cmd_merge_shots(
        &mut self,
        primary_layer: usize,
        primary_id: Uuid,
        secondary_layer: usize,
        secondary_id: Uuid,
        remove_secondary: bool,
    ) {
        if primary_id == secondary_id {
            return;
        }
        let sec_snapshot = self
            .doc
            .master_layers
            .get(secondary_layer)
            .and_then(|ml| ml.shots.iter().find(|s| s.id == secondary_id))
            .cloned();
        let Some(sec_shot) = sec_snapshot else {
            return;
        };

        self.push_undo("Merge Shots");

        let mut merged_name = String::new();
        if let Some(ml) = self.doc.master_layers.get_mut(primary_layer) {
            if let Some(pri) = ml.shots.iter_mut().find(|s| s.id == primary_id) {
                for mut l in sec_shot.layers {
                    if !remove_secondary {
                        l.id = Uuid::new_v4();
                    }
                    pri.layers.push(l);
                }
                pri.name = format!("{} + {}", pri.name, sec_shot.name);
                merged_name = pri.name.clone();
            }
            ml.preview_shot_id = Some(primary_id);
        }

        if remove_secondary {
            if let Some(ml) = self.doc.master_layers.get_mut(secondary_layer) {
                ml.shots.retain(|s| s.id != secondary_id);
                if ml.preview_shot_id == Some(secondary_id) {
                    ml.preview_shot_id = None;
                }
                if ml.live_shot_id == Some(secondary_id) {
                    ml.live_shot_id = None;
                }
            }
        }

        self.selected_shot_id = Some(primary_id);
        self.selected_layer_index = 0;
        self.inspector_open = true;
        self.inspector_tab = InspectorTab::ShotLayers;
        self.set_status(
            format!("Merged into '{merged_name}' — both sources now switch & move together"),
            false,
        );
    }

    pub fn cmd_add_master_layer(&mut self) {
        self.push_undo("Add Master Layer");
        let next_idx = self.doc.master_layers.len() + 1;
        self.doc.master_layers.push(wc_core::MasterLayer {
            index: next_idx,
            name: format!("Main Layer {next_idx}"),
            role_label: "Custom Layer".into(),
            visible: true,
            locked: false,
            shots: Vec::new(),
            preview_shot_id: None,
            live_shot_id: None,
        });
        self.set_status(format!("Added Main Layer {next_idx}"), false);
    }

    pub fn cmd_remove_master_layer(&mut self, idx: usize) {
        if self.doc.master_layers.len() <= 1 || idx >= self.doc.master_layers.len() {
            return;
        }
        self.push_undo("Remove Master Layer");
        self.doc.master_layers.remove(idx);
        for (i, ml) in self.doc.master_layers.iter_mut().enumerate() {
            ml.index = i + 1;
        }
        let max_idx = self.doc.master_layers.len().saturating_sub(1);
        self.add_source_target_layer = self.add_source_target_layer.min(max_idx);
        self.set_status(format!("Removed Main Layer {}", idx + 1), false);
    }

    pub fn cmd_add_source(&mut self, name: String, spec: SourceSpec) {
        self.push_undo("Add Source");
        let layer = ShotLayer::new(name.clone(), spec.clone());
        let lid = layer.id;
        self.media.ensure_source(lid, &spec);

        if let Some(target_sid) = self.add_source_target_shot {
            if let Some((_, shot)) = self.doc.find_shot_mut(target_sid) {
                shot.layers.insert(0, layer);
                self.selected_layer_index = 0;
                self.log_event(LogLevel::Info, "Source", format!("Added layer '{name}' to shot"));
                return;
            }
        }

        let max_l = self.doc.master_layers.len().saturating_sub(1);
        let li = self.add_source_target_layer.min(max_l);
        let shot = Shot::new(name.clone(), vec![layer]);
        let sid = shot.id;
        self.doc.master_layers[li].shots.push(shot);
        self.doc.master_layers[li].preview_shot_id = Some(sid);
        self.selected_shot_id = Some(sid);
        self.selected_layer_index = 0;
        self.log_event(
            LogLevel::Info,
            "Source",
            format!("Added shot '{name}' to Main Layer {}", li + 1),
        );
    }

    pub fn cmd_import_media_dialog(&mut self, target_layer: usize) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Media Files",
                &["mp4", "mkv", "mov", "webm", "avi", "png", "jpg", "jpeg", "webp", "wav", "mp3", "flac"],
            )
            .pick_files()
        {
            self.add_source_target_layer = target_layer.min(self.doc.master_layers.len().saturating_sub(1));
            self.add_source_target_shot = None;
            for f in files {
                let name = f
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Media")
                    .to_string();
                let ext = f
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_lowercase())
                    .unwrap_or_default();
                let kind = match ext.as_str() {
                    "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => MediaKind::Image,
                    "wav" | "mp3" | "flac" | "aac" | "ogg" => MediaKind::Audio,
                    _ => MediaKind::Video,
                };
                self.cmd_add_source(
                    name,
                    SourceSpec::MediaFile {
                        path: f.to_string_lossy().to_string(),
                        kind,
                    },
                );
            }
        }
    }

    pub fn cmd_cut_selected_shot(&mut self) {
        self.cmd_copy_selected_shot();
        self.cmd_delete_selected_shot();
    }

    pub fn cmd_copy_selected_shot(&mut self) {
        if let Some(sid) = self.selected_shot_id {
            if let Some((_, shot)) = self.doc.find_shot(sid) {
                self.clipboard_shot = Some(shot.clone());
                self.log_event(LogLevel::Info, "Edit", format!("Copied shot '{}'", shot.name));
            }
        }
    }

    pub fn cmd_paste_shot(&mut self) {
        if let Some(mut copy) = self.clipboard_shot.clone() {
            self.push_undo("Paste Shot");
            copy.id = Uuid::new_v4();
            copy.name = format!("{} Copy", copy.name);
            for l in &mut copy.layers {
                l.id = Uuid::new_v4();
            }
            let sid = copy.id;
            let max_l = self.doc.master_layers.len().saturating_sub(1);
        let li = self.add_source_target_layer.min(max_l);
            self.doc.master_layers[li].shots.push(copy);
            self.selected_shot_id = Some(sid);
        }
    }

    /// Wirecast `cmd_special_paste` (`Ctrl+Alt+V`): copies video geometry, color, filters & audio settings
    /// from the clipboard shot onto the currently selected shot without replacing its source.
    pub fn cmd_special_paste_shot(&mut self) {
        let Some(src_shot) = self.clipboard_shot.clone() else {
            return;
        };
        let Some(src_layer) = src_shot.layers.first() else {
            return;
        };
        let Some(target_sid) = self.selected_shot_id else {
            return;
        };
        self.push_undo("Special Paste Attributes");
        let mut pasted_name: Option<String> = None;
        if let Some((_, dst_shot)) = self.doc.find_shot_mut(target_sid) {
            if let Some(dst_layer) = dst_shot.layers.get_mut(self.selected_layer_index) {
                dst_layer.video = src_layer.video.clone();
                dst_layer.filters = src_layer.filters.clone();
                dst_layer.motion = src_layer.motion.clone();
                dst_layer.audio = src_layer.audio.clone();
                pasted_name = Some(dst_shot.name.clone());
            }
        }
        if let Some(name) = pasted_name {
            self.log_event(
                LogLevel::Info,
                "Edit",
                format!("Special-pasted attributes onto '{name}'"),
            );
        }
    }

    pub fn cmd_go_to_layer(&mut self, layer_idx: usize) {
        let li = layer_idx.min(self.doc.master_layers.len().saturating_sub(1));
        self.add_source_target_layer = li;
        let pick = self.doc.master_layers[li]
            .preview_shot_id
            .or_else(|| self.doc.master_layers[li].shots.first().map(|s| s.id));
        if let Some(sid) = pick {
            self.selected_shot_id = Some(sid);
            self.selected_layer_index = 0;
        }
        self.set_status(
            format!(
                "Focused Main Layer {} ({})",
                li + 1,
                self.doc.master_layers[li].role_label
            ),
            false,
        );
    }

    pub fn cmd_zoom_shot_bin(&mut self, zoom_in: bool) {
        self.doc.shot_bin_zoom = match (self.doc.shot_bin_zoom, zoom_in) {
            (ShotBinZoom::Small, true) => ShotBinZoom::Medium,
            (ShotBinZoom::Medium, true) | (ShotBinZoom::Large, true) => ShotBinZoom::Large,
            (ShotBinZoom::Large, false) => ShotBinZoom::Medium,
            (ShotBinZoom::Medium, false) | (ShotBinZoom::Small, false) => ShotBinZoom::Small,
        };
    }

    pub fn cmd_toggle_secondary_live_output(&mut self) {
        self.secondary_live_out = !self.secondary_live_out;
        if self.secondary_live_out {
            self.doc.multiviewer.layout = wc_core::MultiViewerLayout::OneSlot;
            self.show_multiviewer = true;
            self.log_event(LogLevel::Info, "Output", "Enabled Secondary Display Live Output");
        } else {
            self.show_multiviewer = false;
            self.log_event(LogLevel::Info, "Output", "Disabled Secondary Display Live Output");
        }
    }

    pub fn cmd_save_all_replay_shots(&mut self) {
        if self.replay.is_active() {
            self.cmd_create_replay_shot();
        }
        let folder = &self.doc.replay_iso.replay_folder;
        let _ = std::fs::create_dir_all(folder);
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(folder).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(folder).spawn();
    }

    /// Real 0..=5 stream signal health score matching decompiled `sub_1403d3700` (`Stream-On-0`..`Stream-On-5`)
    pub fn stream_signal_level(&self) -> Option<u8> {
        if !self.output.is_streaming() {
            return None;
        }
        let tel = self.output.telemetry_list();
        let streaming_entries: Vec<_> = tel
            .iter()
            .filter(|t| {
                !matches!(
                    t.kind,
                    wc_core::DestinationKind::RecordToDisk | wc_core::DestinationKind::VirtualCamera
                )
            })
            .collect();
        if streaming_entries.is_empty() {
            return Some(1);
        }
        let mut worst: u8 = 5;
        for t in streaming_entries {
            let lvl = match &t.state {
                wc_output::OutputStateKind::Error(_) | wc_output::OutputStateKind::Stopped => 0,
                wc_output::OutputStateKind::Starting | wc_output::OutputStateKind::Reconnecting => 1,
                wc_output::OutputStateKind::Live => {
                    if t.dropped_frames > 15 {
                        2
                    } else if t.dropped_frames > 3 {
                        3
                    } else if t.elapsed_secs < 1.5 {
                        4
                    } else {
                        5
                    }
                }
            };
            worst = worst.min(lvl);
        }
        Some(worst)
    }

    pub fn cmd_duplicate_selected_shot(&mut self) {
        if let Some(sid) = self.selected_shot_id {
            if let Some((li, shot)) = self.doc.find_shot(sid) {
                let mut dup = shot.clone();
                dup.id = Uuid::new_v4();
                dup.name = format!("{} Copy", dup.name);
                for l in &mut dup.layers {
                    l.id = Uuid::new_v4();
                }
                let new_id = dup.id;
                self.push_undo("Duplicate Shot");
                self.doc.master_layers[li].shots.push(dup);
                self.selected_shot_id = Some(new_id);
            }
        }
    }

    pub fn cmd_delete_selected_shot(&mut self) {
        if let Some(sid) = self.selected_shot_id {
            self.push_undo("Delete Shot");
            for ml in &mut self.doc.master_layers {
                if let Some(pos) = ml.shots.iter().position(|s| s.id == sid) {
                    let removed = ml.shots.remove(pos);
                    for l in removed.layers {
                        self.media.stop_source(l.id);
                    }
                    if ml.preview_shot_id == Some(sid) {
                        ml.preview_shot_id = None;
                    }
                    if ml.live_shot_id == Some(sid) {
                        ml.live_shot_id = None;
                    }
                    self.shot_thumbnails.remove(&sid);
                    self.selected_shot_id = None;
                    self.log_event(LogLevel::Info, "Edit", format!("Deleted shot '{}'", removed.name));
                    break;
                }
            }
        }
    }

    pub fn cmd_move_selected_shot_to_layer(&mut self, target_layer: usize) {
        let Some(sid) = self.selected_shot_id else {
            return;
        };
        let target = target_layer.min(self.doc.master_layers.len().saturating_sub(1));
        self.push_undo("Move Shot to Layer");
        let mut moved: Option<Shot> = None;
        for (li, ml) in self.doc.master_layers.iter_mut().enumerate() {
            if li == target {
                continue;
            }
            if let Some(pos) = ml.shots.iter().position(|s| s.id == sid) {
                if ml.preview_shot_id == Some(sid) {
                    ml.preview_shot_id = None;
                }
                if ml.live_shot_id == Some(sid) {
                    ml.live_shot_id = None;
                }
                moved = Some(ml.shots.remove(pos));
                break;
            }
        }
        if let Some(s) = moved {
            self.doc.master_layers[target].shots.push(s);
            self.log_event(LogLevel::Info, "Edit", format!("Moved shot to Main Layer {}", target + 1));
        }
    }

    pub fn open_rename_selected_shot(&mut self) {
        if let Some(sid) = self.selected_shot_id {
            if let Some((_, s)) = self.doc.find_shot(sid) {
                self.rename_shot_buf = s.name.clone();
                self.open_dialog(DialogKind::RenameShot);
            }
        }
    }

    pub fn cmd_shuffle_active_playlist(&mut self) {
        if let Some(pid) = self.active_playlist_tab {
            if let Some((_, shot)) = self.doc.find_shot_mut(pid) {
                if let Some(pl) = &mut shot.playlist {
                    pl.shuffle = !pl.shuffle;
                }
            }
        }
    }

    pub fn cmd_set_canvas_size(&mut self, w: u32, h: u32) {
        self.doc.canvas.width = w;
        self.doc.canvas.height = h;
        let (cw, ch) = internal_compositor_size(w, h);
        self.compositor.resize(cw, ch);
        self.log_event(LogLevel::Info, "Canvas", format!("Canvas size set to {w}x{h}"));
    }

    pub fn cmd_toggle_streaming(&mut self) {
        // Exact 2-second anti-double-click debounce guard from decompiled `vamExportGlass::vfunc_13`
        if self.last_broadcast_toggle_at.elapsed() < std::time::Duration::from_secs(2) {
            return;
        }
        self.last_broadcast_toggle_at = Instant::now();

        let auto_replay = self.doc.replay_iso.activate_on == wc_core::ReplayActivationMode::OnBroadcast;
        if self.output.is_streaming() {
            self.output.stop_streaming();
            if auto_replay && self.replay.is_active() {
                self.replay.stop();
            }
            self.log_event(LogLevel::Info, "Output", "Stopped network streaming");
        } else {
            let (cw, ch) = self.compositor.dimensions();
            let fps = self.doc.fps;
            let res = self.output.start_streaming(
                &self.doc.destinations,
                &self.doc.encoder_presets,
                cw,
                ch,
                fps,
                || self.audio.subscribe_master_pcm(),
            );
            match res {
                Ok(0) => {
                    self.log_event(
                        LogLevel::Warning,
                        "Output",
                        "No enabled network streaming destinations. Open Output Settings (Ctrl+Y) to enable RTMP/SRT.",
                    );
                    self.open_dialog(DialogKind::OutputSettings);
                }
                Ok(n) => {
                    if auto_replay && !self.replay.is_active() {
                        self.replay.start(cw, ch, fps.min(30), self.doc.replay_iso.default_clip_duration_secs.max(20));
                    }
                    self.log_event(
                        LogLevel::Info,
                        "Output",
                        format!("Started {n} live streaming destination(s)"),
                    );
                }
                Err(e) => self.log_event(LogLevel::Error, "Output", e.to_string()),
            }
        }
    }

    pub fn cmd_toggle_recording(&mut self) {
        let auto_replay = self.doc.replay_iso.activate_on == wc_core::ReplayActivationMode::OnRecord;
        if self.output.is_recording() {
            self.output.stop_recording();
            if auto_replay && self.replay.is_active() {
                self.replay.stop();
            }
            // Auto-import finalized live recordings directly into the NLE Media Bin!
            let rec_paths = std::mem::take(&mut self.last_recording_paths);
            for p in rec_paths {
                self.cmd_import_path_to_bin(Path::new(&p), "Live Recording");
            }
            self.log_event(
                LogLevel::Info,
                "Output",
                "Stopped local recording, finalized file & imported into Edit Media Bin",
            );
        } else {
            let (cw, ch) = self.compositor.dimensions();
            let fps = self.doc.fps;
            let res = self.output.start_recording(
                &self.doc.destinations,
                &self.doc.encoder_presets,
                cw,
                ch,
                fps,
                || self.audio.subscribe_master_pcm(),
            );
            match res {
                Ok(paths) if paths.is_empty() => {
                    self.log_event(
                        LogLevel::Warning,
                        "Output",
                        "No enabled Record-to-Disk destination. Open Output Settings (Ctrl+Y).",
                    );
                    self.open_dialog(DialogKind::OutputSettings);
                }
                Ok(paths) => {
                    self.last_recording_paths = paths.clone();
                    if auto_replay && !self.replay.is_active() {
                        self.replay.start(cw, ch, fps.min(30), self.doc.replay_iso.default_clip_duration_secs.max(20));
                    }
                    self.log_event(
                        LogLevel::Info,
                        "Output",
                        format!("Recording live program to: {}", paths.join(", ")),
                    );
                }
                Err(e) => self.log_event(LogLevel::Error, "Output", e.to_string()),
            }
        }
    }

    pub fn cmd_toggle_virtual_camera(&mut self) {
        if self.output.is_virtual_camera_running() {
            self.output.stop_virtual_camera();
            self.log_event(LogLevel::Info, "VirtualCam", "Stopped Virtual Camera output");
        } else {
            let (cw, ch) = self.vcam_resolution.unwrap_or_else(|| self.compositor.dimensions());
            match self.output.start_virtual_camera(
                "/dev/video10",
                cw,
                ch,
                self.doc.fps,
                self.vcam_flip_h,
                self.audio.subscribe_master_pcm(),
            ) {
                Ok(_) => self.log_event(
                    LogLevel::Info,
                    "VirtualCam",
                    format!("Virtual Camera active on /dev/video10 ({cw}x{ch})"),
                ),
                Err(e) => self.log_event(LogLevel::Error, "VirtualCam", e.to_string()),
            }
        }
    }

    pub fn cmd_take_live_snapshot(&mut self) {
        let (cw, ch) = self.compositor.dimensions();
        match self.output.save_snapshot(
            &self.compositor.program_rgba,
            cw,
            ch,
            &self.preferences.snapshot_folder,
        ) {
            Ok(p) => self.log_event(LogLevel::Info, "Snapshot", format!("Saved snapshot: {}", p.display())),
            Err(e) => self.log_event(LogLevel::Error, "Snapshot", e.to_string()),
        }
    }

    pub fn cmd_open_recordings_folder(&self) {
        let folder = &self.preferences.recording_folder;
        let _ = std::fs::create_dir_all(folder);
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(folder).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(folder).spawn();
    }

    pub fn cmd_toggle_replay_iso(&mut self) {
        if self.replay.is_active() {
            self.replay.stop();
            self.log_event(LogLevel::Info, "Replay", "Stopped Instant Replay / ISO rolling buffer");
        } else {
            let (cw, ch) = self.compositor.dimensions();
            self.replay.start(cw, ch, self.doc.fps.min(30), 20);
            self.log_event(LogLevel::Info, "Replay", "Started Instant Replay rolling buffer");
        }
    }

    pub fn cmd_create_replay_shot(&mut self) {
        let folder = self.doc.replay_iso.replay_folder.clone();
        let dur = self.doc.replay_iso.default_clip_duration_secs;
        match self.replay.create_replay_clip(&folder, dur) {
            Ok(clip_path) => {
                let name = format!(
                    "Replay {}",
                    chrono::Local::now().format("%H:%M:%S")
                );
                let mut layer = ShotLayer::new(
                    name.clone(),
                    SourceSpec::MediaFile {
                        path: clip_path.to_string_lossy().to_string(),
                        kind: MediaKind::Video,
                    },
                );
                layer.playback.speed = self.doc.replay_iso.default_speed;
                layer.audio.muted = self.doc.replay_iso.mute_replay_audio;
                let lid = layer.id;
                self.media.ensure_source(lid, &layer.source);
                self.media
                    .send_playback(lid, wc_media::PlaybackCommand::SetSpeed(self.doc.replay_iso.default_speed));

                let mut shot = Shot::new(name, vec![layer]);
                shot.is_replay = true;
                let sid = shot.id;
                let target_ml = self
                    .doc
                    .replay_iso
                    .target_master_layer
                    .saturating_sub(1)
                    .min(self.doc.master_layers.len().saturating_sub(1));
                self.doc.master_layers[target_ml].shots.push(shot);
                if self.doc.replay_iso.show_in_preview_after_create {
                    self.doc.master_layers[target_ml].preview_shot_id = Some(sid);
                    self.selected_shot_id = Some(sid);
                }
                // Auto-import Instant Replay clip into NLE Media Bin for highlight editing!
                self.cmd_import_path_to_bin(&clip_path, "Instant Replay");
                self.replay.clear_mark_in();
                self.log_event(
                    LogLevel::Info,
                    "Replay",
                    format!("Created Replay Shot -> {}", clip_path.display()),
                );
            }
            Err(e) => self.log_event(LogLevel::Warning, "Replay", e.to_string()),
        }
    }

    pub fn selected_media_layer_id(&self) -> Option<Uuid> {
        let sid = self.selected_shot_id?;
        let (_, shot) = self.doc.find_shot(sid)?;
        let layer = shot.layers.get(self.selected_layer_index)?;
        if matches!(
            layer.source,
            SourceSpec::MediaFile {
                kind: MediaKind::Video,
                ..
            }
        ) {
            Some(layer.id)
        } else {
            None
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        // Don't hijack typing when a text field has focus
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.mac_cmd;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;

            if ctrl && !shift && !alt {
                if i.key_pressed(egui::Key::G) {
                    self.cmd_go_live();
                } else if i.key_pressed(egui::Key::Num1) {
                    self.doc.active_transition_slot = 0;
                } else if i.key_pressed(egui::Key::Num2) {
                    self.doc.active_transition_slot = 1;
                } else if i.key_pressed(egui::Key::Num3) {
                    self.doc.active_transition_slot = 2;
                } else if i.key_pressed(egui::Key::L) {
                    self.doc.auto_live = !self.doc.auto_live;
                } else if i.key_pressed(egui::Key::B) {
                    self.cmd_toggle_streaming();
                } else if i.key_pressed(egui::Key::K) {
                    self.cmd_toggle_recording();
                } else if i.key_pressed(egui::Key::Y) {
                    self.open_dialog(DialogKind::OutputSettings);
                } else if i.key_pressed(egui::Key::U) {
                    self.show_audio_mixer = !self.show_audio_mixer;
                } else if i.key_pressed(egui::Key::E) {
                    self.inspector_open = !self.inspector_open;
                } else if i.key_pressed(egui::Key::D) {
                    self.cmd_duplicate_selected_shot();
                } else if i.key_pressed(egui::Key::R) {
                    self.open_rename_selected_shot();
                } else if i.key_pressed(egui::Key::Z) {
                    self.cmd_undo();
                } else if i.key_pressed(egui::Key::S) {
                    self.cmd_save_document();
                } else if i.key_pressed(egui::Key::O) {
                    self.cmd_open_document_dialog();
                } else if i.key_pressed(egui::Key::N) {
                    self.cmd_new_document();
                } else if i.key_pressed(egui::Key::Comma) {
                    self.open_dialog(DialogKind::Preferences);
                } else if i.key_pressed(egui::Key::X) {
                    self.cmd_cut_selected_shot();
                } else if i.key_pressed(egui::Key::W) || i.key_pressed(egui::Key::Q) {
                    self.request_close_app(ctx);
                } else if i.key_pressed(egui::Key::Equals) {
                    self.cmd_zoom_shot_bin(true);
                } else if i.key_pressed(egui::Key::Minus) {
                    self.cmd_zoom_shot_bin(false);
                }
            } else if ctrl && shift && !alt {
                if i.key_pressed(egui::Key::Z) {
                    self.cmd_redo();
                } else if i.key_pressed(egui::Key::S) {
                    self.cmd_save_document_as();
                } else if i.key_pressed(egui::Key::E) {
                    self.open_dialog(DialogKind::EncoderPresets);
                } else if i.key_pressed(egui::Key::I) {
                    self.cmd_import_media_dialog(2);
                } else if i.key_pressed(egui::Key::P) {
                    self.media.set_all_media_playing(false);
                } else if i.key_pressed(egui::Key::R) {
                    self.cmd_open_recordings_folder();
                } else if i.key_pressed(egui::Key::T) {
                    self.cmd_go_to_layer(0);
                } else if i.key_pressed(egui::Key::F) {
                    self.cmd_go_to_layer(1);
                } else if i.key_pressed(egui::Key::N) {
                    self.cmd_go_to_layer(2);
                } else if i.key_pressed(egui::Key::B) {
                    self.cmd_go_to_layer(3);
                } else if i.key_pressed(egui::Key::A) {
                    self.cmd_go_to_layer(4);
                }
            } else if ctrl && alt && !shift {
                if i.key_pressed(egui::Key::W) {
                    self.doc.flip_flop = !self.doc.flip_flop;
                } else if i.key_pressed(egui::Key::M) {
                    self.show_multiviewer = !self.show_multiviewer;
                } else if i.key_pressed(egui::Key::V) {
                    self.cmd_special_paste_shot();
                } else if i.key_pressed(egui::Key::S) {
                    self.cmd_shuffle_active_playlist();
                } else if i.key_pressed(egui::Key::L) {
                    self.doc.lock_msd = true;
                    self.doc.lock_preview = true;
                    self.doc.lock_shot_edit = true;
                } else if i.key_pressed(egui::Key::U) {
                    self.doc.lock_msd = false;
                    self.doc.lock_preview = false;
                    self.doc.lock_shot_edit = false;
                }
            } else if alt && !ctrl && !shift {
                if i.key_pressed(egui::Key::C) {
                    self.cmd_take_live_snapshot();
                }
                for (idx, k) in [
                    egui::Key::Num1,
                    egui::Key::Num2,
                    egui::Key::Num3,
                    egui::Key::Num4,
                    egui::Key::Num5,
                ]
                .into_iter()
                .enumerate()
                {
                    if i.key_pressed(k) {
                        self.doc.master_layers[idx].visible = !self.doc.master_layers[idx].visible;
                    }
                }
            } else if !ctrl && !alt {
                if i.key_pressed(egui::Key::R) {
                    self.cmd_create_replay_shot();
                }
                // Live Scoreboard Wirecast Hotkeys: +, -, ], [
                let mut sb_delta: Option<(i32, i32)> = None;
                if i.key_pressed(egui::Key::Equals) {
                    sb_delta = Some((1, 0));
                } else if i.key_pressed(egui::Key::Minus) {
                    sb_delta = Some((-1, 0));
                } else if i.key_pressed(egui::Key::CloseBracket) {
                    sb_delta = Some((0, 1));
                } else if i.key_pressed(egui::Key::OpenBracket) {
                    sb_delta = Some((0, -1));
                }
                if let Some((dh, dv)) = sb_delta {
                    for ml in &mut self.doc.master_layers {
                        for shot in &mut ml.shots {
                            for layer in &mut shot.layers {
                                if let SourceSpec::ScoreboardWidget(sb) = &mut layer.source {
                                    sb.home_score += dh;
                                    sb.visitor_score += dv;
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    /// Returns true if any active Preview/Program shot, output, transition, or animation needs
    /// continuous real-time FPS compositing (when false, Lelo Stream drops into ultra-light idle mode).
    pub fn has_active_motion_or_media(&self) -> bool {
        if self.output.is_streaming()
            || self.output.is_recording()
            || self.output.is_virtual_camera_running()
            || self.replay.is_active()
            || self.protocol_mgr.active_count() > 0
            || self.compositor.transition.is_some()
            || self.doc.timeline.playing
            || self.show_multiviewer
            || self.show_audio_mixer
            || self.captions.is_running()
            || self.capture_dir.is_some()
        {
            return true;
        }
        // Check if any currently visible Preview or Program shot has live video or animated graphics
        for ml in &self.doc.master_layers {
            if !ml.visible {
                continue;
            }
            for sid in [ml.preview_shot_id, ml.live_shot_id].into_iter().flatten() {
                if let Some(shot) = ml.shots.iter().find(|s| s.id == sid) {
                    if shot.playlist.is_some() {
                        return true;
                    }
                    for layer in &shot.layers {
                        if !layer.visible {
                            continue;
                        }
                        if source_is_dynamic(&layer.source) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn tick_production_engines(&mut self, ctx: &egui::Context) {
        let active_motion = self.has_active_motion_or_media();
        let user_interacted = ctx.input(|i| !i.events.is_empty());
        let has_missing_thumb = self
            .doc
            .master_layers
            .iter()
            .any(|ml| ml.shots.iter().any(|s| !self.shot_thumbnails.contains_key(&s.id)));
        let elapsed_dt = self.last_render_tick.elapsed().as_secs_f64();
        let target_dt = if active_motion || user_interacted {
            1.0 / self.doc.fps.clamp(15, 60) as f64
        } else {
            0.12 // ~8 Hz gentle tick when completely idle (saves >80% CPU)
        };
        if elapsed_dt < target_dt * 0.85 && self.preview_texture.is_some() && !has_missing_thumb {
            return;
        }
        self.last_render_tick = Instant::now();
        let dt = elapsed_dt.min(0.1);

        // Advance running Clocks, Sports Match Clocks, Event Banners & Playlists,
        // and lazily spawn media decoders ONLY for active Preview/Live/Multiviewer layers!
        for ml in &mut self.doc.master_layers {
            let live_id = ml.live_shot_id;
            let prev_id = ml.preview_shot_id;
            for shot in &mut ml.shots {
                let is_live = ml.visible && live_id == Some(shot.id);
                let is_prev = ml.visible && prev_id == Some(shot.id);
                let need_decode = is_live || is_prev || self.show_multiviewer;
                for layer in &mut shot.layers {
                    if let SourceSpec::ClockWidget(clk) = &mut layer.source {
                        if clk.running {
                            clk.elapsed_secs += dt;
                        }
                    }
                    if let SourceSpec::ScoreboardWidget(sb) = &mut layer.source {
                        if sb.clock_running {
                            if sb.clock_countdown {
                                sb.clock_secs = (sb.clock_secs - dt).max(0.0);
                                if sb.clock_secs <= 0.0 {
                                    sb.clock_running = false;
                                }
                            } else {
                                sb.clock_secs += dt;
                            }
                        }
                        if sb.event_banner_remaining_secs > 0.0 {
                            sb.event_banner_remaining_secs =
                                (sb.event_banner_remaining_secs - dt as f32).max(0.0);
                        }
                    }
                    // Only run background FFmpeg decoders for active Preview/Live/Multiviewer sources;
                    // stop idle background video/screen/network decoders to save CPU & RAM!
                    if matches!(
                        layer.source,
                        SourceSpec::Camera { .. }
                            | SourceSpec::ScreenCapture { .. }
                            | SourceSpec::NetworkStream { .. }
                            | SourceSpec::WebPage { .. }
                            | SourceSpec::MediaFile { kind: MediaKind::Video, .. }
                    ) {
                        if need_decode && layer.visible {
                            self.media.ensure_source(layer.id, &layer.source);
                        } else {
                            self.media.stop_source(layer.id);
                        }
                    } else if matches!(
                        layer.source,
                        SourceSpec::MediaFile { kind: MediaKind::Image, .. }
                    ) {
                        if need_decode && layer.visible {
                            self.media.ensure_source(layer.id, &layer.source);
                        }
                    }
                }
                if is_live {
                    if let Some(pl) = &mut shot.playlist {
                        if !pl.items.is_empty() {
                            pl.elapsed_in_item_secs += dt;
                            let cur_dur = pl.items[pl.active_index].duration_secs.max(1.0);
                            if pl.elapsed_in_item_secs >= cur_dur {
                                pl.elapsed_in_item_secs = 0.0;
                                pl.active_index = (pl.active_index + 1) % pl.items.len();
                            }
                            if let Some(item) = pl.items.get(pl.active_index) {
                                self.media.ensure_source(item.id, &item.source);
                            }
                        }
                    }
                }
            }
        }

        // Sync audio mixer routing for ALL audio-bearing sources:
        // Microphones/System Audio, Video/Audio Media Files (in Preview/Live/Monitor), Network Streams, and Live Playlists!
        let mut audio_reqs = Vec::new();
        for ml in &self.doc.master_layers {
            for shot in &ml.shots {
                let is_live = ml.visible && ml.live_shot_id == Some(shot.id);
                let is_prev = ml.visible && ml.preview_shot_id == Some(shot.id);
                for layer in &shot.layers {
                    if !layer.visible {
                        continue;
                    }
                    match &layer.source {
                        SourceSpec::AudioInput { device_id, .. } => {
                            audio_reqs.push(ChannelMixRequest {
                                layer_id: layer.id,
                                channel_name: layer.name.clone(),
                                source: AudioSourceSpec::Device(device_id.clone()),
                                is_live,
                                is_preview: is_prev,
                                props: layer.audio.clone(),
                            });
                        }
                        SourceSpec::TestTone { freq_hz, level_dbfs } => {
                            if is_live || is_prev || layer.audio.monitor {
                                audio_reqs.push(ChannelMixRequest {
                                    layer_id: layer.id,
                                    channel_name: layer.name.clone(),
                                    source: AudioSourceSpec::TestTone {
                                        freq_hz: *freq_hz,
                                        level_dbfs: *level_dbfs,
                                    },
                                    is_live,
                                    is_preview: is_prev,
                                    props: layer.audio.clone(),
                                });
                            }
                        }
                        SourceSpec::MediaFile {
                            path,
                            kind: MediaKind::Video | MediaKind::Audio,
                        } => {
                            if is_live || is_prev || layer.audio.monitor {
                                let (pos, _dur, playing) = self
                                    .media
                                    .playback_position_and_duration(layer.id)
                                    .unwrap_or((0.0, 0.0, true));
                                audio_reqs.push(ChannelMixRequest {
                                    layer_id: layer.id,
                                    channel_name: layer.name.clone(),
                                    source: AudioSourceSpec::MediaFile {
                                        path: path.clone(),
                                        playing,
                                        position_secs: pos,
                                        speed: self.preview_speed,
                                    },
                                    is_live,
                                    is_preview: is_prev,
                                    props: layer.audio.clone(),
                                });
                            }
                        }
                        SourceSpec::NetworkStream { url, .. } => {
                            if is_live || is_prev || layer.audio.monitor {
                                audio_reqs.push(ChannelMixRequest {
                                    layer_id: layer.id,
                                    channel_name: layer.name.clone(),
                                    source: AudioSourceSpec::NetworkStream { url: url.clone() },
                                    is_live,
                                    is_preview: is_prev,
                                    props: layer.audio.clone(),
                                });
                            }
                        }
                        _ => {}
                    }
                }
                // Active Playlist item audio when Playlist shot is Live or Preview
                if is_live || is_prev {
                    if let Some(pl) = &shot.playlist {
                        if let Some(item) = pl.items.get(pl.active_index) {
                            if let SourceSpec::MediaFile {
                                path,
                                kind: MediaKind::Video | MediaKind::Audio,
                            } = &item.source
                            {
                                let (pos, _dur, playing) = self
                                    .media
                                    .playback_position_and_duration(item.id)
                                    .unwrap_or((0.0, 0.0, true));
                                audio_reqs.push(ChannelMixRequest {
                                    layer_id: item.id,
                                    channel_name: item.name.clone(),
                                    source: AudioSourceSpec::MediaFile {
                                        path: path.clone(),
                                        playing,
                                        position_secs: pos,
                                        speed: 1.0,
                                    },
                                    is_live,
                                    is_preview: is_prev,
                                    props: wc_core::AudioLayerProperties::default(),
                                });
                            }
                        }
                    }
                }
            }
        }
        self.audio
            .update_routing(audio_reqs, self.doc.master_audio.clone());
        self.audio.update_ducking(self.doc.audio_ducking.clone());

        // Feedback detection safety auto-mute on local monitoring
        if self.audio.meters_snapshot().feedback_triggered && self.doc.master_audio.master_monitor_on {
            self.doc.master_audio.master_monitor_on = false;
            self.log_event(
                LogLevel::Warning,
                "Audio",
                "Audio feedback detected! Local speaker monitoring muted (live broadcast unaffected).",
            );
        }

        // Tick Church Presentation & Worship Engine + drain any verses/songs sent to Wirecast Master Layers
        let mut state_mutated = false;
        self.church.tick();
        if !self.church.pending_layer_shots.is_empty() {
            state_mutated = true;
            let queued: Vec<(usize, Shot)> = self.church.pending_layer_shots.drain(..).collect();
            let count = queued.len();
            let mut first_added: Option<(usize, Uuid)> = None;
            self.push_undo("Send Church Slides to Master Layer");
            for (li, shot) in queued {
                let layer_idx = li.min(self.doc.master_layers.len().saturating_sub(1));
                let sid = shot.id;
                if first_added.is_none() {
                    first_added = Some((layer_idx, sid));
                }
                self.doc.master_layers[layer_idx].shots.push(shot);
            }
            if let Some((layer_idx, sid)) = first_added {
                self.doc.master_layers[layer_idx].preview_shot_id = Some(sid);
                self.selected_shot_id = Some(sid);
                self.selected_layer_index = 0;
                self.inspector_open = true;
                self.inspector_tab = wc_core::InspectorTab::SourceProperties;
                self.set_status(
                    format!(
                        "Added {count} interactive Church shot to Main Layer {} — edit verses/songs/themes in Left Panel",
                        layer_idx + 1
                    ),
                    false,
                );
            }
        }
        // Drain any custom graphics created in the Mini Lower Third & Scoreboard Designer
        if !self.mini_designer.pending_shots.is_empty() {
            state_mutated = true;
            let queued: Vec<(usize, Shot)> = self.mini_designer.pending_shots.drain(..).collect();
            self.push_undo("Add Custom Graphic from Mini Designer");
            for (li, shot) in queued {
                let layer_idx = li.min(self.doc.master_layers.len().saturating_sub(1));
                let sid = shot.id;
                let sname = shot.name.clone();
                self.doc.master_layers[layer_idx].shots.push(shot);
                self.doc.master_layers[layer_idx].preview_shot_id = Some(sid);
                self.selected_shot_id = Some(sid);
                self.selected_layer_index = 0;
                self.set_status(
                    format!("Added custom graphic '{sname}' to {}", self.doc.master_layers[layer_idx].name),
                    false,
                );
            }
        }

        // Only run CPU compositing + multi-MB GPU texture uploads when motion/media is active,
        // user interacted, state mutated, textures aren't initialized, or 1 Hz idle heartbeat is due!
        let should_render_canvas = active_motion
            || user_interacted
            || state_mutated
            || self.preview_texture.is_none()
            || self.program_texture.is_none()
            || self.last_idle_canvas_refresh.elapsed().as_millis() >= 1000;

        if should_render_canvas {
            self.last_idle_canvas_refresh = Instant::now();
            // Render independent Preview & Program canvases
            self.compositor.render_tick(&self.doc, &self.media);
            self.active_transition_fraction = self.compositor.transition_fraction();

            let (cw, ch) = self.compositor.dimensions();
            let church_t = self.church_start.elapsed().as_secs_f64();
            // If a Master Layer already has a live ChurchWidget shot, let that shot own Program
            // (matching Preview 100% with transparent lower-third & transitions) instead of double-stamping!
            let has_live_church_shot = self.doc.master_layers.iter().any(|ml| {
                ml.visible
                    && ml
                        .live_shot_id
                        .and_then(|id| ml.shots.iter().find(|s| s.id == id))
                        .map(|s| {
                            s.layers
                                .iter()
                                .any(|l| l.visible && matches!(l.source, SourceSpec::ChurchWidget(_)))
                        })
                        .unwrap_or(false)
            });
            let mut church_overlay_drawn = false;
            if !has_live_church_shot {
                if let Some(overlay) = self.church.render_livestream_overlay_rgba(cw, ch, church_t) {
                    self.compositor.composite_alpha_overlay_onto_program(&overlay);
                    church_overlay_drawn = true;
                }
            }

            // Push Program frame to active Recording, Streaming, Protocol Manager, Virtual Camera & Instant Replay pipelines
            if self.output.is_streaming()
                || self.output.is_recording()
                || self.output.is_virtual_camera_running()
                || self.replay.is_active()
                || self.protocol_mgr.active_count() > 0
            {
                let arc_frame = Arc::new(self.compositor.program_rgba.clone());
                self.output.push_program_frame(arc_frame.clone());
                self.protocol_mgr.push_program_frame(arc_frame.clone());
                self.replay.push_frame(arc_frame);
            }

            // Upload Preview RGBA buffer to GPU texture
            let prev_img = ColorImage::from_rgba_unmultiplied(
                [cw as usize, ch as usize],
                &self.compositor.preview_rgba,
            );
            match &mut self.preview_texture {
                Some(tex) => tex.set(prev_img, TextureOptions::LINEAR),
                None => {
                    self.preview_texture =
                        Some(ctx.load_texture("preview_bus", prev_img, TextureOptions::LINEAR));
                }
            }

            // Upload Program RGBA buffer to GPU texture (skip redundant black-screen uploads when Program is empty!)
            let program_has_content = self.doc.master_layers.iter().any(|ml| ml.visible && ml.live_shot_id.is_some())
                || self.compositor.transition.is_some()
                || church_overlay_drawn
                || self.doc.emergency_slate.active;
            if program_has_content || self.program_was_non_empty || self.program_texture.is_none() {
                self.program_was_non_empty = program_has_content;
                let prog_img = ColorImage::from_rgba_unmultiplied(
                    [cw as usize, ch as usize],
                    &self.compositor.program_rgba,
                );
                match &mut self.program_texture {
                    Some(tex) => tex.set(prog_img, TextureOptions::LINEAR),
                    None => {
                        self.program_texture =
                            Some(ctx.load_texture("program_bus", prog_img, TextureOptions::LINEAR));
                    }
                }
            }
        }

        // Smart Shot Bin thumbnails:
        // - Render any missing shot thumbnail immediately
        // - Refresh dynamic/active/selected shots every 1200ms (instead of re-rendering every static shot every 500ms)
        // - Prune deleted shots from GPU texture map to prevent RAM/VRAM leaks
        // Defer periodic Shot Bin thumbnail redraws during active Preview -> Live transitions so GO never stutters
        let in_transition = self.compositor.transition.is_some();
        let periodic_thumb_due = !in_transition && self.last_thumb_refresh.elapsed().as_millis() >= 1200;
        if periodic_thumb_due {
            self.last_thumb_refresh = Instant::now();
        }
        let mut valid_shot_ids: std::collections::HashSet<Uuid> = std::collections::HashSet::new();
        for ml in &self.doc.master_layers {
            for shot in &ml.shots {
                valid_shot_ids.insert(shot.id);
                let missing = !self.shot_thumbnails.contains_key(&shot.id);
                let is_selected = self.selected_shot_id == Some(shot.id);
                let is_active_or_dynamic = ml.live_shot_id == Some(shot.id)
                    || ml.preview_shot_id == Some(shot.id)
                    || shot.layers.iter().any(|l| l.visible && source_is_dynamic(&l.source));
                let should_update = missing || (periodic_thumb_due && (is_selected || is_active_or_dynamic));
                if should_update {
                    let rgba = self.compositor.render_shot_thumbnail(shot, &self.media, 160, 90);
                    let img = ColorImage::from_rgba_unmultiplied([160, 90], &rgba);
                    match self.shot_thumbnails.get_mut(&shot.id) {
                        Some(tex) => tex.set(img, TextureOptions::LINEAR),
                        None => {
                            let h = ctx.load_texture(
                                format!("thumb_{}", shot.id),
                                img,
                                TextureOptions::LINEAR,
                            );
                            self.shot_thumbnails.insert(shot.id, h);
                        }
                    }
                }
            }
        }
        if periodic_thumb_due && self.shot_thumbnails.len() > valid_shot_ids.len() {
            self.shot_thumbnails.retain(|id, _| valid_shot_ids.contains(id));
        }

        // Update measured render FPS
        self.fps_counter_frames += 1;
        let elapsed = self.fps_counter_start.elapsed().as_secs_f32();
        if elapsed >= 1.0 {
            self.measured_render_fps = self.fps_counter_frames as f32 / elapsed;
            self.fps_counter_frames = 0;
            self.fps_counter_start = Instant::now();
        }

        // Advance NLE timeline playhead smoothly when playing (completely decoupled from Live Broadcast)
        if self.doc.timeline.playing {
            let spd = if self.doc.timeline.playback_speed.abs() < 0.05 {
                1.0
            } else {
                self.doc.timeline.playback_speed
            };
            self.doc.timeline.playhead_secs =
                (self.doc.timeline.playhead_secs + dt * spd as f64).max(0.0);
            let total = self.doc.timeline.total_duration_secs();
            if total > 0.1 && self.doc.timeline.playhead_secs >= total {
                self.doc.timeline.playhead_secs = total;
                self.doc.timeline.playing = false;
            }
        }

        // Poll any completed local loopback OAuth2 sign-in
        self.poll_oauth_result();

        // Protect active live broadcast priority over offline background exports
        self.render_queue
            .set_live_broadcast_active(self.output.is_streaming());

        // Non-blocking atomic project autosave every 60 seconds for crash recovery
        if self.last_autosave_at.elapsed().as_secs() >= 60 {
            self.last_autosave_at = Instant::now();
            let doc_clone = self.doc.clone();
            std::thread::spawn(move || {
                let _ = wc_core::write_autosave_snapshot(&doc_clone);
            });
            self.has_crash_recovery = true;
        }

        // Sample real OS CPU/RAM/Disk & SharedEncoderHub queue pressure (1 Hz non-blocking)
        let hub_stats = self.output.hub_stats();
        self.system_monitor.sample_if_due(
            &self.preferences.recording_folder,
            hub_stats.max_queue_depth,
            hub_stats.total_dropped_packets,
            self.output.is_streaming(),
        );
    }

    pub fn start_remote_controller_listener(&mut self) {
        if self.osc_rx.is_some() {
            return;
        }
        let port = self.osc_udp_port;
        let (tx, rx) = crossbeam_channel::bounded::<String>(64);
        std::thread::spawn(move || {
            if let Ok(sock) = std::net::UdpSocket::bind(("127.0.0.1", port)) {
                let mut buf = [0u8; 512];
                while let Ok((n, _)) = sock.recv_from(&mut buf) {
                    let raw = String::from_utf8_lossy(&buf[..n]);
                    let cmd = raw.split('\0').next().unwrap_or("").trim().to_string();
                    if !cmd.is_empty() {
                        let _ = tx.try_send(cmd);
                    }
                }
            }
        });
        self.osc_rx = Some(rx);
        self.set_status(
            format!("Remote UDP/OSC controller listening on 127.0.0.1:{port}"),
            false,
        );
    }

    fn poll_remote_controller(&mut self) {
        let cmds: Vec<String> = if let Some(rx) = &self.osc_rx {
            rx.try_iter().collect()
        } else {
            return;
        };
        for cmd in cmds {
            match cmd.as_str() {
                "/wirecast/go" | "go" => self.cmd_go_live(),
                "/wirecast/stream" | "stream" => self.cmd_toggle_streaming(),
                "/wirecast/record" | "record" => self.cmd_toggle_recording(),
                "/wirecast/replay" | "replay" => self.cmd_create_replay_shot(),
                other => {
                    let parts: Vec<&str> = other.trim_start_matches('/').split('/').collect();
                    if parts.len() == 5
                        && parts[0] == "wirecast"
                        && parts[1] == "layer"
                        && parts[3] == "shot"
                    {
                        if let (Ok(li), Ok(si)) =
                            (parts[2].parse::<usize>(), parts[4].parse::<usize>())
                        {
                            if (1..=self.doc.master_layers.len()).contains(&li) {
                                let target_id = if si == 0 {
                                    None
                                } else {
                                    self.doc.master_layers[li - 1]
                                        .shots
                                        .get(si - 1)
                                        .map(|s| s.id)
                                };
                                self.doc.master_layers[li - 1].preview_shot_id = target_id;
                                if self.doc.auto_live {
                                    self.cmd_go_live();
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn handle_os_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "lelo" | "wcst") {
                self.cmd_load_document_path(&path.to_string_lossy());
                continue;
            }
            let (kind, target_layer) = match ext.as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "bmp" => (MediaKind::Image, 2usize),
                "wav" | "mp3" | "flac" | "ogg" | "aac" | "m4a" => (MediaKind::Audio, 4usize),
                "mp4" | "mkv" | "mov" | "webm" | "avi" | "ts" => (MediaKind::Video, 2usize),
                _ => continue,
            };
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Dropped Media")
                .to_string();
            let spec = SourceSpec::MediaFile {
                path: path.to_string_lossy().to_string(),
                kind,
            };
            self.add_source_target_layer = target_layer;
            self.add_source_target_shot = None;
            self.cmd_add_source(name.clone(), spec);
            self.set_status(
                format!(
                    "Imported dropped media '{name}' to Main Layer {}",
                    target_layer + 1
                ),
                false,
            );
        }
    }

    pub fn ensure_brand_logo(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.brand_logo_texture.is_none() {
            let bytes = include_bytes!("../assets/lelo_logo.png");
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let color_img = ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    &rgba.into_raw(),
                );
                self.brand_logo_texture = Some(ctx.load_texture(
                    "lelo_brand_logo",
                    color_img,
                    TextureOptions::LINEAR,
                ));
            }
        }
        self.brand_logo_texture.as_ref().map(|t| t.id())
    }

    pub fn render_ui(&mut self, ctx: &egui::Context) {
        let _ = self.ensure_brand_logo(ctx);

        // Intercept OS close requests when the user has unsaved work or active stream/recording
        if !self.allow_close && ctx.input(|i| i.viewport().close_requested()) {
            if self.has_unsaved_changes() || self.output.is_streaming() || self.output.is_recording() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_close_confirm = true;
            }
        }

        // Update OS window title when project name or dirty status changes
        let title_name = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.file_name().and_then(|s| s.to_str()))
            .unwrap_or(self.doc.name.as_str());
        let dirty_mark = if self.has_unsaved_changes() { " *" } else { "" };
        let desired_title = format!("{title_name}{dirty_mark} - Lelo Stream");
        if desired_title != self.last_window_title {
            self.last_window_title = desired_title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(desired_title));
        }

        self.handle_keyboard_shortcuts(ctx);
        self.handle_os_dropped_files(ctx);
        self.poll_remote_controller();
        self.tick_production_engines(ctx);

        // 1. Top 10-Menu Menubar
        ui::menubar::draw_menubar(self, ctx);

        // 2. Bottom 24px Status Bar
        ui::toolbar::draw_status_bar(self, ctx);

        // 3. Lower Wirecast 5-Master-Layer Shot Bin + Compact Destination Health Strip
        let total_h = ctx.screen_rect().height();
        let default_bin_h = (total_h * (1.0 - self.top_bottom_split)).clamp(290.0, 420.0);
        egui::TopBottomPanel::bottom("wirecast_shot_bin")
            .resizable(true)
            .default_height(default_bin_h)
            .min_height(180.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::shot_bin_bg())
                    .stroke(egui::Stroke::new(1.0_f32, theme::shot_bin_divider())),
            )
            .show(ctx, |ui| {
                ui::workspaces::draw_live_workspace(self, ui);
            });

        // 4. Collapsible Left Shot Editor Inspector (`vam_preview_edit_panel`, sleek 318px Wirecast width)
        if self.inspector_open {
            egui::SidePanel::left("wirecast_inspector_panel")
                .resizable(true)
                .default_width(318.0)
                .min_width(300.0)
                .max_width(440.0)
                .frame(
                    egui::Frame::NONE
                        .fill(theme::inspector_bg())
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(24, 26, 32)))
                        .inner_margin(egui::Margin::same(0)),
                )
                .show(ctx, |ui| {
                    ui::inspector::draw_inspector_panel(self, ui);
                });
        }

        // 5. Central Production Stage (Top Toolbar + Preview/Program Monitors + Audio Meters + Transition Bar)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::main_bg()))
            .show(ctx, |ui| {
                ui::toolbar::draw_top_toolbar(self, ui);
                ui::stage::draw_monitor_stage(self, ui);
            });

        // 6. All Secondary Windows & Dialogs
        ui::dialogs::draw_all_dialogs_and_windows(self, ctx);

        // Optional automated screenshot capture (only active when WIRECAST_CAPTURE_DIR is set)
        self.tick_visual_capture(ctx);

        // Adaptive repaint pacing:
        // - Full smooth FPS when live media, transitions, streaming, recording, or animations are active
        // - Ultra-light ~6.5 Hz idle heartbeat when static (UI still responds instantaneously to any mouse/keyboard input!)
        let repaint_ms = if self.has_active_motion_or_media() {
            (1000 / self.doc.fps.clamp(15, 60)) as u64
        } else {
            150
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));
    }

    // === Live Studio Commands: 3-Stage Connection Testing, Independent Per-Dest Streaming, Templates & Audience ===

    pub fn cmd_test_destination(&mut self, dest_id: Uuid) {
        if let Some(dest) = self.doc.destinations.iter().find(|d| d.id == dest_id).cloned() {
            let preset = self
                .doc
                .encoder_presets
                .iter()
                .find(|p| p.id == dest.encoder_preset_id)
                .cloned();
            spawn_destination_test(
                dest,
                preset,
                self.available_hw_encoders.clone(),
                self.dest_test_reports.clone(),
            );
        }
    }

    pub fn cmd_test_all_destinations(&mut self) {
        let internet_arc = self.internet_probe_result.clone();
        std::thread::spawn(move || {
            let res = probe_internet_connection();
            *internet_arc.write() = res;
        });
        let ids: Vec<Uuid> = self.doc.destinations.iter().map(|d| d.id).collect();
        for id in ids {
            self.cmd_test_destination(id);
        }
        self.set_status("Running 3-stage connection tests on all destinations...", false);
    }

    pub fn cmd_run_pre_broadcast_check(&mut self) {
        self.cmd_test_all_destinations();
    }

    pub fn cmd_start_single_destination(&mut self, dest_id: Uuid) {
        let Some(dest) = self.doc.destinations.iter().find(|d| d.id == dest_id).cloned() else {
            return;
        };
        let (cw, ch) = self.compositor.dimensions();
        let fps = self.doc.fps;
        match self.output.start_single_destination(
            &dest,
            &self.doc.encoder_presets,
            cw,
            ch,
            fps,
            self.audio.subscribe_master_pcm(),
        ) {
            Ok(target) => self.log_event(
                LogLevel::Info,
                "Output",
                format!("Started destination '{}' -> {target}", dest.name),
            ),
            Err(e) => self.log_event(LogLevel::Error, "Output", format!("{}: {e}", dest.name)),
        }
    }

    pub fn cmd_stop_single_destination(&mut self, dest_id: Uuid) {
        self.output.stop_single_destination(dest_id);
        self.log_event(LogLevel::Info, "Output", "Stopped individual destination");
    }

    pub fn cmd_toggle_stem_recording(&mut self) {
        if self.audio.is_stem_recording() {
            if let Some(dir) = self.audio.stop_stem_recording() {
                self.set_status(format!("Saved multitrack audio stems to {}", dir.display()), false);
            }
        } else {
            let folder = self.preferences.recording_folder.clone();
            let fmt = self.doc.master_audio.stem_format;
            match self.audio.start_stem_recording(&folder, fmt) {
                Ok(dir) => self.set_status(
                    format!("Recording multitrack {} stems -> {}", fmt.label(), dir.display()),
                    false,
                ),
                Err(e) => self.set_status(format!("Stem recording failed: {e}"), true),
            }
        }
    }

    // === Non-Linear Video Editor (NLE) Commands ===

    pub fn cmd_import_media_to_bin(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Media Files",
                &[
                    "mp4", "mov", "mkv", "webm", "avi", "ts", "wav", "flac", "mp3", "aac", "m4a",
                    "ogg", "png", "jpg", "jpeg", "webp",
                ],
            )
            .pick_files()
        {
            for path in files {
                self.cmd_import_path_to_bin(&path, "Imported");
            }
        }
    }

    pub fn cmd_import_path_to_bin(&mut self, path: &Path, origin: &str) {
        match wc_media::build_media_bin_item(path, origin, origin) {
            Ok(item) => {
                let name = item.name.clone();
                self.doc.media_bin.push(item);
                self.set_status(format!("Imported '{name}' into NLE Media Bin ({origin})"), false);
            }
            Err(e) => {
                self.set_status(format!("Media import failed: {e}"), true);
            }
        }
    }

    pub fn cmd_send_bin_item_to_timeline(&mut self, item_id: Uuid) {
        let Some(item) = self.doc.media_bin.iter().find(|b| b.id == item_id).cloned() else {
            return;
        };
        let target_kind = match item.kind {
            MediaKind::Audio => wc_core::TimelineTrackKind::Audio,
            MediaKind::Video | MediaKind::Image => wc_core::TimelineTrackKind::Video,
        };
        let track_idx = self
            .doc
            .timeline
            .tracks
            .iter()
            .rposition(|t| t.kind == target_kind && !t.locked)
            .unwrap_or(0);
        let start = self.doc.timeline.playhead_secs;
        let col = target_kind.default_color();
        let clip = wc_core::TimelineClip::from_bin_item(&item, start, col);
        let cid = clip.id;
        if let Some(tr) = self.doc.timeline.tracks.get_mut(track_idx) {
            let tr_name = tr.name.clone();
            tr.clips.push(clip);
            self.nle_selected_clip = Some((track_idx, cid));
            self.set_status(format!("Added '{}' to {tr_name}", item.name), false);
        }
    }

    pub fn cmd_generate_proxy_for_bin_item(&mut self, item_id: Uuid) {
        let Some(idx) = self.doc.media_bin.iter().position(|b| b.id == item_id) else {
            return;
        };
        let src = PathBuf::from(&self.doc.media_bin[idx].path);
        let proxy_dir = PathBuf::from(&self.preferences.recording_folder).join("proxies");
        match wc_media::generate_proxy_media(&src, &proxy_dir) {
            Ok(proxy_path) => {
                self.doc.media_bin[idx].proxy_path = Some(proxy_path.to_string_lossy().to_string());
                self.set_status(
                    format!("Generated 640x360 proxy for '{}'", self.doc.media_bin[idx].name),
                    false,
                );
            }
            Err(e) => self.set_status(format!("Proxy generation failed: {e}"), true),
        }
    }

    pub fn cmd_relink_missing_bin_item(&mut self, item_id: Uuid) {
        let Some(idx) = self.doc.media_bin.iter().position(|b| b.id == item_id) else {
            return;
        };
        if let Some(new_path) = rfd::FileDialog::new().pick_file() {
            let new_str = new_path.to_string_lossy().to_string();
            let old_path = self.doc.media_bin[idx].path.clone();
            self.doc.media_bin[idx].path = new_str.clone();
            self.doc.media_bin[idx].missing = false;
            for tr in &mut self.doc.timeline.tracks {
                for c in &mut tr.clips {
                    if c.media_id == Some(item_id) || c.source_path == old_path {
                        c.source_path = new_str.clone();
                    }
                }
            }
            self.set_status(format!("Relinked '{}' -> {new_str}", self.doc.media_bin[idx].name), false);
        }
    }

    pub fn cmd_nle_split_selected_at_playhead(&mut self) {
        if let Some((ti, cid)) = self.nle_selected_clip {
            let t = self.doc.timeline.playhead_secs;
            if let Some(right_id) = self.doc.timeline.split_clip_at(ti, cid, t) {
                self.nle_selected_clip = Some((ti, right_id));
                self.set_status("Split timeline clip at playhead", false);
            }
        }
    }

    pub fn cmd_nle_delete_selected_clip(&mut self, ripple: bool) {
        if let Some((ti, cid)) = self.nle_selected_clip.take() {
            if self.doc.timeline.delete_clip(ti, cid, ripple) {
                self.set_status(
                    if ripple { "Ripple-deleted clip" } else { "Deleted clip" },
                    false,
                );
            }
        }
    }

    pub fn cmd_export_grade_cube_lut(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("wirecast_grade.cube")
            .add_filter("Adobe 3D LUT", &["cube"])
            .save_file()
        {
            match wc_render::export_grade_to_cube_lut(&self.doc.color_grade, 17, &path) {
                Ok(()) => self.set_status(format!("Exported 3D .cube LUT -> {}", path.display()), false),
                Err(e) => self.set_status(format!("LUT export failed: {e}"), true),
            }
        }
    }

    pub fn cmd_enqueue_timeline_export(&mut self) {
        let mut clips: Vec<wc_output::RenderClipSpec> = Vec::new();
        let mut timeline_clips: Vec<wc_core::TimelineClip> = self
            .doc
            .timeline
            .tracks
            .iter()
            .filter(|t| !t.hidden && !t.muted)
            .flat_map(|t| t.clips.iter().filter(|c| !c.disabled).cloned())
            .collect();
        timeline_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));

        for c in timeline_clips {
            if !c.source_path.is_empty() {
                clips.push(wc_output::RenderClipSpec {
                    source_path: PathBuf::from(&c.source_path),
                    source_in_secs: c.source_in_secs,
                    duration_secs: c.duration_secs,
                    speed: c.speed,
                    volume: c.volume,
                });
            }
        }
        if clips.is_empty() {
            self.set_status("Add at least one clip to the Edit timeline before exporting.", true);
            return;
        }

        let (w, h) = self.export_aspect.dimensions();
        let ext = self.export_container.ext();
        let stem = if self.export_filename_buf.trim().is_empty() {
            "wirecast_export"
        } else {
            self.export_filename_buf.trim()
        };
        let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let out_path = PathBuf::from(&self.preferences.recording_folder)
            .join(format!("{stem}_{ts}.{ext}"));

        let grade_lut = if self.export_include_grade && self.doc.color_grade.is_active_non_identity() {
            let p = std::env::temp_dir().join(format!("wc_export_grade_{}.cube", Uuid::new_v4()));
            wc_render::export_grade_to_cube_lut(&self.doc.color_grade, 17, &p).ok().map(|_| p)
        } else {
            None
        };

        let spec = wc_output::RenderJobSpec {
            id: Uuid::new_v4(),
            name: format!("{stem}.{ext}"),
            output_path: out_path.clone(),
            container: self.export_container,
            video_codec: self.export_codec,
            width: w,
            height: h,
            fps: self.doc.timeline.fps.clamp(15, 60),
            video_bitrate_kbps: self.export_bitrate_kbps,
            audio_bitrate_kbps: 192,
            clips,
            color_grade_lut_path: grade_lut,
        };
        self.render_queue.enqueue(spec);
        self.set_status(format!("Queued background export -> {}", out_path.display()), false);
    }

    pub fn cmd_recover_autosave(&mut self) {
        if let Some(p) = wc_core::check_autosave_recovery() {
            let p_str = p.to_string_lossy().to_string();
            self.cmd_load_document_path(&p_str);
            self.set_status("Recovered project from latest atomic autosave snapshot", false);
        } else {
            self.set_status("No autosave recovery snapshot found", true);
        }
    }

    pub fn compute_pre_broadcast_checklist(&self) -> PreBroadcastChecklist {
        let internet = self.internet_probe_result.read().clone();
        let reports = self.dest_test_reports.read().clone();
        let has_video = self
            .doc
            .master_layers
            .iter()
            .any(|ml| ml.preview_shot_id.is_some() || ml.live_shot_id.is_some() || !ml.shots.is_empty());
        let has_audio = self.doc.master_layers.iter().any(|ml| {
            ml.shots
                .iter()
                .any(|s| s.layers.iter().any(|l| l.source.has_audio()))
        });
        let snap = self.audio.meters_snapshot();
        let peak_db = snap
            .master_meter
            .left_db
            .max(snap.master_meter.right_db)
            .max(snap.preview_meter.left_db)
            .max(snap.preview_meter.right_db);
        let crit_errs = self
            .output
            .telemetry_list()
            .iter()
            .filter(|t| matches!(t.state, wc_output::OutputStateKind::Error(_)))
            .count();

        evaluate_pre_broadcast_checklist(
            internet,
            &self.doc.destinations,
            &self.doc.encoder_presets,
            &reports,
            has_video,
            has_audio,
            peak_db,
            &self.available_hw_encoders,
            self.doc.canvas.width,
            self.doc.canvas.height,
            self.doc.fps,
            crit_errs,
        )
    }

    pub fn cmd_load_production_template(&mut self, kind: ProductionTemplateKind) {
        self.push_undo("Load Production Template");
        self.output.stop_all();
        self.media.stop_all();
        self.doc = build_production_template(kind);
        self.shot_thumbnails.clear();
        self.selected_shot_id = self
            .doc
            .master_layers
            .first()
            .and_then(|l| l.shots.first())
            .map(|s| s.id);
        self.last_thumb_refresh = Instant::now() - std::time::Duration::from_secs(5);
        self.log_event(
            LogLevel::Info,
            "Template",
            format!("Loaded '{}' broadcast template", kind.label()),
        );
    }

    pub fn cmd_fire_news_lower_third(&mut self, take_live: bool) {
        let mut cfg = TextWidgetConfig::default();
        cfg.text = self.news_headline_buf.clone();
        cfg.subtitle = self.news_presenter_buf.clone();
        cfg.font_size = 34.0;
        cfg.lower_third_style = true;
        cfg.bg_color = [18, 21, 28, 232];
        cfg.accent_bar_color = [214, 34, 24, 255];
        let layer = ShotLayer::new("News Lower Third", SourceSpec::TextWidget(cfg));
        let shot = Shot::new("News Lower Third", vec![layer]);
        let sid = shot.id;
        // Replace existing "News Lower Third" if present so bin stays clean
        if let Some(pos) = self.doc.master_layers[0]
            .shots
            .iter()
            .position(|s| s.name == "News Lower Third")
        {
            self.doc.master_layers[0].shots[pos] = shot;
        } else {
            self.doc.master_layers[0].shots.push(shot);
        }
        self.doc.master_layers[0].preview_shot_id = Some(sid);
        self.selected_shot_id = Some(sid);
        if take_live {
            self.cmd_go_live();
        }
    }

    pub fn cmd_add_ticker_item(&mut self, text: String) {
        let mut found = false;
        for ml in &mut self.doc.master_layers {
            for s in &mut ml.shots {
                for l in &mut s.layers {
                    if let SourceSpec::TickerWidget(t) = &mut l.source {
                        t.badge_label = self.news_ticker_badge.clone();
                        t.items.push(text.clone());
                        found = true;
                    }
                }
            }
        }
        if !found {
            let cfg = NewsTickerConfig {
                badge_label: self.news_ticker_badge.clone(),
                items: vec![text],
                ..Default::default()
            };
            let mut layer = ShotLayer::new("News Ticker", SourceSpec::TickerWidget(cfg));
            layer.video.pos_y = 0.88;
            layer.video.scale_x = 1.0;
            layer.video.scale_y = 0.11;
            let shot = Shot::new("News Ticker", vec![layer]);
            let sid = shot.id;
            self.doc.master_layers[0].shots.push(shot);
            self.doc.master_layers[0].preview_shot_id = Some(sid);
        }
    }

    pub fn cmd_ensure_ticker_shot(&mut self, take_live: bool) {
        let existing = self.doc.master_layers[0]
            .shots
            .iter()
            .find(|s| s.layers.iter().any(|l| matches!(l.source, SourceSpec::TickerWidget(_))))
            .map(|s| s.id);
        let sid = if let Some(id) = existing {
            id
        } else {
            let mut cfg = NewsTickerConfig::default();
            cfg.badge_label = self.news_ticker_badge.clone();
            let mut layer = ShotLayer::new("News Ticker", SourceSpec::TickerWidget(cfg));
            layer.video.pos_y = 0.88;
            layer.video.scale_x = 1.0;
            layer.video.scale_y = 0.11;
            let shot = Shot::new("News Ticker", vec![layer]);
            let id = shot.id;
            self.doc.master_layers[0].shots.push(shot);
            id
        };
        self.doc.master_layers[0].preview_shot_id = Some(sid);
        if take_live {
            self.cmd_go_live();
        }
    }

    /// Add an individual modular multi-layer broadcast template (broken into editable ShotLayers)
    /// and immediately open Tab 1 (`Shot Layers`) of the Left Shot Editor so every layer can be customized.
    pub fn cmd_add_modular_template(&mut self, template_id: &str) {
        let shot = wc_core::build_modular_template_shot(template_id);
        let shot_name = shot.name.clone();
        let layer_count = shot.layers.len();
        self.push_undo(&format!("Add Template: {shot_name}"));

        if let Some(target_shot_id) = self.add_source_target_shot {
            if let Some((_, existing)) = self.doc.find_shot_mut(target_shot_id) {
                let first_new_idx = existing.layers.len();
                existing.layers.extend(shot.layers);
                self.selected_shot_id = Some(target_shot_id);
                self.selected_layer_index = first_new_idx;
                self.inspector_open = true;
                self.inspector_tab = InspectorTab::ShotLayers;
                self.set_status(
                    format!("Added '{shot_name}' ({layer_count} editable layers) into current shot"),
                    false,
                );
                return;
            }
        }

        let max_l = self.doc.master_layers.len().saturating_sub(1);
        let li = self.add_source_target_layer.min(max_l);
        let sid = shot.id;
        self.doc.master_layers[li].shots.push(shot);
        self.doc.master_layers[li].preview_shot_id = Some(sid);
        self.selected_shot_id = Some(sid);
        self.selected_layer_index = 0;
        self.inspector_open = true;
        self.inspector_tab = InspectorTab::ShotLayers;
        if self.doc.auto_live {
            self.cmd_go_live();
        }
        self.set_status(
            format!(
                "Added '{shot_name}' ({layer_count} editable layers) to Main Layer {} — edit layers in Left Inspector",
                li + 1
            ),
            false,
        );
    }

    pub fn cmd_send_comment_overlay(&mut self, comment: &SocialComment, take_live: bool) {
        if !self.doc.audience_config.comments_enabled_on_output {
            self.set_status("Audience comments on output are disabled — enable in Audience workspace", true);
            return;
        }
        let accent = if comment.platform.to_lowercase().contains("youtube") {
            [230, 33, 23, 255]
        } else {
            [24, 119, 242, 255]
        };
        let cfg = CommentOverlayConfig {
            platform: comment.platform.clone(),
            author: comment.author.clone(),
            message: comment.message.clone(),
            pinned: comment.pinned,
            is_question: comment.is_question,
            accent_color: accent,
            bg_color: [16, 19, 26, 240],
        };
        let mut layer = ShotLayer::new("Viewer Comment", SourceSpec::CommentOverlayWidget(cfg));
        layer.video.pos_y = 0.66;
        layer.video.scale_x = 0.72;
        layer.video.scale_y = 0.25;
        let shot = Shot::new("Viewer Comment", vec![layer]);
        let sid = shot.id;
        if let Some(pos) = self.doc.master_layers[0]
            .shots
            .iter()
            .position(|s| s.name == "Viewer Comment")
        {
            self.doc.master_layers[0].shots[pos] = shot;
        } else {
            self.doc.master_layers[0].shots.push(shot);
        }
        self.doc.master_layers[0].preview_shot_id = Some(sid);
        self.selected_shot_id = Some(sid);
        if take_live {
            self.cmd_go_live();
        }
    }

    /// Real YouTube Live Chat API v3 poll — NEVER fakes connection if API key / Live Chat ID missing or rejected!
    pub fn cmd_poll_youtube_comments(&mut self) {
        let key = self.doc.audience_config.youtube_api_key.trim().to_string();
        let chat_id = self.doc.audience_config.youtube_live_chat_id.trim().to_string();
        if key.is_empty() || chat_id.is_empty() {
            self.doc.audience_config.youtube_connected = false;
            self.doc.audience_config.youtube_status =
                "Not connected — enter both YouTube Data API Key and Live Chat ID".into();
            return;
        }
        let url = format!(
            "https://www.googleapis.com/youtube/v3/liveChat/messages?liveChatId={chat_id}&part=snippet,authorDetails&key={key}"
        );
        match std::process::Command::new("curl")
            .args(["-sS", "--max-time", "5", &url])
            .output()
        {
            Ok(out) if out.status.success() => {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    if let Some(err) = json.get("error") {
                        let msg = err.get("message").and_then(|m| m.as_str()).unwrap_or("API error");
                        self.doc.audience_config.youtube_connected = false;
                        self.doc.audience_config.youtube_status = format!("YouTube API rejected: {msg}");
                    } else if let Some(items) = json.get("items").and_then(|v| v.as_array()) {
                        self.doc.audience_config.youtube_connected = true;
                        let mut added = 0usize;
                        for it in items {
                            let author = it
                                .pointer("/authorDetails/displayName")
                                .and_then(|v| v.as_str())
                                .unwrap_or("YouTube Viewer")
                                .to_string();
                            let msg = it
                                .pointer("/snippet/displayMessage")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            if !msg.is_empty()
                                && !self.doc.social_comments.iter().any(|c| c.author == author && c.message == msg)
                            {
                                let is_q = msg.contains('?');
                                self.doc.social_comments.insert(
                                    0,
                                    SocialComment {
                                        id: Uuid::new_v4(),
                                        platform: "YouTube Live".into(),
                                        author,
                                        message: msg,
                                        timestamp: Utc::now(),
                                        queued_for_overlay: false,
                                        pinned: false,
                                        is_question: is_q,
                                        hidden: false,
                                        blocked_author: false,
                                    },
                                );
                                added += 1;
                            }
                        }
                        self.doc.audience_config.youtube_status =
                            format!("Connected · Polled YouTube Live Chat (+{added} new)");
                    } else {
                        self.doc.audience_config.youtube_connected = false;
                        self.doc.audience_config.youtube_status = "Unexpected YouTube API response".into();
                    }
                } else {
                    self.doc.audience_config.youtube_connected = false;
                    self.doc.audience_config.youtube_status = "Invalid JSON from YouTube API".into();
                }
            }
            Ok(out) => {
                self.doc.audience_config.youtube_connected = false;
                self.doc.audience_config.youtube_status = format!(
                    "Network error: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            Err(e) => {
                self.doc.audience_config.youtube_connected = false;
                self.doc.audience_config.youtube_status = format!("Failed to invoke curl: {e}");
            }
        }
    }

    /// Real Facebook Graph API Live Comments poll — NEVER fakes connection if token / Live Video ID missing or rejected!
    pub fn cmd_poll_facebook_comments(&mut self) {
        let token = self.doc.audience_config.facebook_access_token.trim().to_string();
        let vid = self.doc.audience_config.facebook_live_video_id.trim().to_string();
        if token.is_empty() || vid.is_empty() {
            self.doc.audience_config.facebook_connected = false;
            self.doc.audience_config.facebook_status =
                "Not connected — enter both Facebook Graph Token and Live Video ID".into();
            return;
        }
        let url = format!(
            "https://graph.facebook.com/v19.0/{vid}/comments?fields=from,message,created_time&access_token={token}"
        );
        match std::process::Command::new("curl")
            .args(["-sS", "--max-time", "5", &url])
            .output()
        {
            Ok(out) if out.status.success() => {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    if let Some(err) = json.get("error") {
                        let msg = err.get("message").and_then(|m| m.as_str()).unwrap_or("Graph API error");
                        self.doc.audience_config.facebook_connected = false;
                        self.doc.audience_config.facebook_status = format!("Facebook API rejected: {msg}");
                    } else if let Some(data) = json.get("data").and_then(|v| v.as_array()) {
                        self.doc.audience_config.facebook_connected = true;
                        let mut added = 0usize;
                        for it in data {
                            let author = it
                                .pointer("/from/name")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Facebook Viewer")
                                .to_string();
                            let msg = it
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            if !msg.is_empty()
                                && !self.doc.social_comments.iter().any(|c| c.author == author && c.message == msg)
                            {
                                let is_q = msg.contains('?');
                                self.doc.social_comments.insert(
                                    0,
                                    SocialComment {
                                        id: Uuid::new_v4(),
                                        platform: "Facebook Live".into(),
                                        author,
                                        message: msg,
                                        timestamp: Utc::now(),
                                        queued_for_overlay: false,
                                        pinned: false,
                                        is_question: is_q,
                                        hidden: false,
                                        blocked_author: false,
                                    },
                                );
                                added += 1;
                            }
                        }
                        self.doc.audience_config.facebook_status =
                            format!("Connected · Polled Facebook Live (+{added} new)");
                    } else {
                        self.doc.audience_config.facebook_connected = false;
                        self.doc.audience_config.facebook_status = "Unexpected Facebook Graph response".into();
                    }
                } else {
                    self.doc.audience_config.facebook_connected = false;
                    self.doc.audience_config.facebook_status = "Invalid JSON from Facebook Graph API".into();
                }
            }
            Ok(out) => {
                self.doc.audience_config.facebook_connected = false;
                self.doc.audience_config.facebook_status = format!(
                    "Network error: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            Err(e) => {
                self.doc.audience_config.facebook_connected = false;
                self.doc.audience_config.facebook_status = format!("Failed to invoke curl: {e}");
            }
        }
    }

    pub fn cmd_start_oauth_login(&mut self, provider: wc_output::OAuthProvider) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let cid = self.oauth_client_id.clone();
        let csec = self.oauth_client_secret.clone();
        match wc_output::run_loopback_oauth_flow(provider, cid, csec, move |res| {
            let _ = tx.send(res);
        }) {
            Ok(_) => {
                self.oauth_rx = Some(rx);
                self.oauth_status = format!("Browser opened for {provider:?} sign-in — waiting for localhost callback...");
                self.set_status(self.oauth_status.clone(), false);
            }
            Err(e) => {
                self.oauth_status = e.clone();
                self.set_status(e, true);
            }
        }
    }

    pub fn poll_oauth_result(&mut self) {
        let result = self.oauth_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(res) = result {
            self.oauth_rx = None;
            match res {
                Ok(ok) => {
                    self.oauth_status = ok.summary.clone();
                    match ok.provider {
                        wc_output::OAuthProvider::YouTube => {
                            if let Some(cid) = &ok.live_chat_or_video_id {
                                self.doc.audience_config.youtube_live_chat_id = cid.clone();
                            }
                            if let Some(dest) = self.doc.destinations.iter_mut().find(|d| d.kind.label().to_lowercase().contains("youtube")) {
                                if let Some(addr) = &ok.rtmp_address {
                                    dest.address = addr.clone();
                                }
                                if let Some(key) = &ok.stream_key {
                                    dest.stream_key = key.clone();
                                }
                            }
                        }
                        wc_output::OAuthProvider::Facebook => {
                            self.doc.audience_config.facebook_access_token = ok.access_token.clone();
                            if let Some(dest) = self.doc.destinations.iter_mut().find(|d| d.kind.label().to_lowercase().contains("facebook")) {
                                if let Some(addr) = &ok.rtmp_address {
                                    dest.address = addr.clone();
                                }
                            }
                        }
                    }
                    self.set_status(ok.summary, false);
                }
                Err(err) => {
                    self.oauth_status = format!("OAuth error: {err}");
                    self.set_status(self.oauth_status.clone(), true);
                }
            }
        }
    }

    pub fn cmd_toggle_live_captions(&mut self) {
        if self.captions.is_running() {
            self.captions.stop();
            self.set_status("Live AI Captions stopped", false);
        } else {
            let srt_path = dirs::video_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
                .join("WirecastRecordings")
                .join("live_captions.srt");
            let _ = std::fs::create_dir_all(srt_path.parent().unwrap_or(std::path::Path::new("/tmp")));
            match self.captions.start(&self.caption_model_path, &self.caption_language, Some(srt_path)) {
                Ok(()) => self.set_status("Live AI Captions started (local Whisper)", false),
                Err(e) => self.set_status(e, true),
            }
        }
    }

    pub fn cmd_toggle_rendezvous_server(&mut self) {
        if let Some(mut srv) = self.rendezvous_server.take() {
            srv.stop();
            self.rendezvous_active = false;
            self.set_status("Rendezvous browser guest server stopped", false);
        } else {
            match wc_media::RendezvousServer::start(&self.rendezvous_session_id) {
                Ok(srv) => {
                    let url = srv.invite_url.clone();
                    self.rendezvous_server = Some(srv);
                    self.rendezvous_active = true;
                    self.set_status(format!("Rendezvous server live at {url}"), false);
                }
                Err(e) => {
                    self.rendezvous_active = false;
                    self.set_status(e, true);
                }
            }
        }
    }

    fn tick_visual_capture(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.capture_dir.clone() else {
            return;
        };
        let _ = std::fs::create_dir_all(&dir);

        // Save any returned GPU screenshot from previous frame
        let mut saved_now = false;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    let name = match self.capture_step {
                        0 => "01_startup.png",
                        1 => "02_inspector.png",
                        2 => "03_add_shot.png",
                        3 => "04_output_settings.png",
                        _ => "extra.png",
                    };
                    let out_path = dir.join(name);
                    let _ = image::save_buffer(
                        &out_path,
                        image.as_raw(),
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    );
                    saved_now = true;
                }
            }
        });

        if saved_now {
            self.capture_step += 1;
            self.capture_frames = 0;
            match self.capture_step {
                1 => {
                    self.cmd_load_tutorial_document();
                    self.inspector_open = true;
                    self.inspector_tab = InspectorTab::VideoProperties;
                    self.last_thumb_refresh = Instant::now() - std::time::Duration::from_secs(5);
                }
                2 => {
                    self.inspector_open = false;
                    self.add_source_target_layer = 0;
                    self.add_source_category = "Network".into();
                    self.open_dialog(DialogKind::AddSource);
                }
                3 => {
                    self.open_dialog(DialogKind::OutputSettings);
                }
                _ => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
        }

        self.capture_frames += 1;
        if self.capture_frames == 5 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
    }
}

impl eframe::App for WirecastApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.output.stop_all();
        self.media.stop_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_startup_and_all_panels_render_without_panicking() {
        let ctx = egui::Context::default();
        theme::apply_wirecast_theme(&ctx);
        let mut app = WirecastApp::new_instance();

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };

        // Render clean Wirecast startup frame first (empty Live Broadcast Area + collapsed inspector)
        let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        assert!(app.preview_texture.is_some());
        assert!(app.program_texture.is_some());

        // Now load the tutorial demo document & open Inspector to verify thumbnails + all 6 tabs
        app.cmd_load_tutorial_document();
        app.inspector_open = true;
        app.last_thumb_refresh = Instant::now() - std::time::Duration::from_secs(5);
        let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        assert!(!app.shot_thumbnails.is_empty());

        // Exercise all 6 Shot Editor Inspector tabs
        for tab in [
            InspectorTab::ShotLayers,
            InspectorTab::VideoProperties,
            InspectorTab::AudioProperties,
            InspectorTab::VideoFilters,
            InspectorTab::Motion,
            InspectorTab::SourceProperties,
        ] {
            app.inspector_tab = tab;
            let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        }

        // Exercise all 5 Studio Workspaces + Football & Netball Production Templates
        app.cmd_load_production_template(ProductionTemplateKind::FootballLive);
        for &ws in StudioWorkspace::all() {
            app.active_workspace = ws;
            let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        }
        app.cmd_load_production_template(ProductionTemplateKind::NetballLive);
        app.active_workspace = StudioWorkspace::Sports;
        let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        app.active_workspace = StudioWorkspace::Live;

        // Exercise all 5 Onboarding slides + Save-before-close confirmation modal
        app.active_dialog = Some(DialogKind::Welcome);
        for s in 0..5 {
            app.onboarding.step = s;
            let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        }
        app.show_close_confirm = true;
        let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        app.show_close_confirm = false;

        // Exercise all 3 floating windows and all 27 modal dialogs (including PreBroadcastChecklist)
        app.show_audio_mixer = true;
        app.show_multiviewer = true;
        app.show_ptz_controller = true;
        for dlg in [
            DialogKind::Welcome,
            DialogKind::AddSource,
            DialogKind::OutputSettings,
            DialogKind::PreBroadcastChecklist,
            DialogKind::EncoderPresets,
            DialogKind::Preferences,
            DialogKind::ReplayIsoSettings,
            DialogKind::MultiViewerConfig,
            DialogKind::TransitionEditor,
            DialogKind::StingerManager,
            DialogKind::AssetManager,
            DialogKind::Statistics,
            DialogKind::EventLog,
            DialogKind::SocialComments,
            DialogKind::CustomCanvasSize,
            DialogKind::RenameShot,
            DialogKind::DuplicateShotOptions,
            DialogKind::AudioPluginExplorer,
            DialogKind::UsbDevices,
            DialogKind::RendezvousDashboard,
            DialogKind::RendezvousAudioMixer,
            DialogKind::DownloadManager,
            DialogKind::SyncTest,
            DialogKind::JoinZoomMeeting,
            DialogKind::FacebookCreatePoll,
            DialogKind::SendSupportInfo,
            DialogKind::About,
        ] {
            app.active_dialog = Some(dlg);
            let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
        }
        app.output.stop_all();
        app.media.stop_all();
    }
}

fn source_is_dynamic(src: &SourceSpec) -> bool {
    match src {
        SourceSpec::Camera { .. }
        | SourceSpec::ScreenCapture { .. }
        | SourceSpec::NetworkStream { .. }
        | SourceSpec::WebPage { .. }
        | SourceSpec::MediaFile { kind: MediaKind::Video, .. }
        | SourceSpec::TestSignalPattern { .. }
        | SourceSpec::TickerWidget(_)
        | SourceSpec::BroadcastGraphic(_)
        | SourceSpec::ImageCarouselWidget(_) => true,
        SourceSpec::ClockWidget(c) => c.running || matches!(c.mode, wc_core::ClockMode::WallClock),
        SourceSpec::ScoreboardWidget(sb) => sb.clock_running || sb.event_banner_remaining_secs > 0.0,
        SourceSpec::SolidColorWidget(sc) => {
            sc.motion_speed > 0.01
                && !matches!(
                    sc.kind,
                    wc_core::SolidFillKind::Solid
                        | wc_core::SolidFillKind::LinearGradient
                        | wc_core::SolidFillKind::RadialGradient
                        | wc_core::SolidFillKind::BroadcastSafeGrid
                )
        }
        _ => false,
    }
}

fn internal_compositor_size(canvas_w: u32, canvas_h: u32) -> (u32, u32) {
    // Keep internal interactive compositor crisp (max 854x480) to stay ultra-light on CPU/RAM/GPU
    // while preserving exact aspect ratio (wc-output scales to full 720p/1080p/4K on stream/record!)
    if canvas_w <= 854 && canvas_h <= 480 {
        return (canvas_w.max(320), canvas_h.max(180));
    }
    let scale = (854.0 / canvas_w as f32).min(480.0 / canvas_h as f32);
    let w = ((canvas_w as f32 * scale) as u32 & !1).max(320);
    let h = ((canvas_h as f32 * scale) as u32 & !1).max(180);
    (w, h)
}
