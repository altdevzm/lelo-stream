use crate::app::{DialogKind, WirecastApp};
use crate::theme;
use egui::{Align2, Color32, ColorImage, CornerRadius, RichText, Stroke, TextureHandle, TextureOptions, Ui, Vec2};

const SLIDE_LAYERS_BYTES: &[u8] = include_bytes!("../../assets/onboarding/slide_layers.jpg");
const SLIDE_LIVE_AUDIO_BYTES: &[u8] = include_bytes!("../../assets/onboarding/slide_live_audio.jpg");
const SLIDE_CHURCH_BYTES: &[u8] = include_bytes!("../../assets/onboarding/slide_church.jpg");
const SLIDE_STREAMING_BYTES: &[u8] = include_bytes!("../../assets/onboarding/slide_streaming.jpg");

pub struct OnboardingState {
    pub step: usize,
    textures: [Option<TextureHandle>; 4],
    loaded: bool,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            step: 0,
            textures: [None, None, None, None],
            loaded: false,
        }
    }
}

impl OnboardingState {
    fn ensure_textures(&mut self, ctx: &egui::Context) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let sources: [(&str, &[u8]); 4] = [
            ("onb_layers", SLIDE_LAYERS_BYTES),
            ("onb_live_audio", SLIDE_LIVE_AUDIO_BYTES),
            ("onb_church", SLIDE_CHURCH_BYTES),
            ("onb_streaming", SLIDE_STREAMING_BYTES),
        ];
        for (idx, (name, bytes)) in sources.iter().enumerate() {
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba.into_raw());
                self.textures[idx] = Some(ctx.load_texture(*name, ci, TextureOptions::LINEAR));
            }
        }
    }
}

struct SlideMeta {
    tag: &'static str,
    title: &'static str,
    subtitle: &'static str,
    highlights: &'static [(&'static str, &'static str)],
    tex_index: usize,
}

const SLIDES: &[SlideMeta] = &[
    SlideMeta {
        tag: "STEP 1 OF 5 · LIVE PRODUCTION",
        title: "Professional Live Switching & Dynamic Layers",
        subtitle: "Preview and Program stay independent so you can queue shots, adjust overlays, and switch seamlessly on air.",
        highlights: &[
            ("Unlimited Master Layers", "Add, remove, and double-click to rename layers for cameras, overlays, church slides, and backgrounds."),
            ("22 Built-In Transitions", "One-click dropdown with Cut, Smooth, Wheel, Cube, Wipe, Flash, and Stingers with custom duration."),
            ("Merge Shots & NLE", "Combine video + audio or camera + lower thirds into one switchable shot, plus full multitrack editing."),
        ],
        tex_index: 0,
    },
    SlideMeta {
        tag: "STEP 2 OF 5 · PRO AUDIO STUDIO",
        title: "Broadcast Audio Mixing & Clock-Locked Sync",
        subtitle: "Mix microphones, video files, and background music with real DSP processing and zero Bluetooth/stream crackling.",
        highlights: &[
            ("6-Band EQ & Dynamics", "HPF/LPF, parametric EQ, compressor, noise gate, de-esser, brickwall limiter, and EBU R128 LUFS metering."),
            ("OBS-Style A/V Sync", "Monotonic master clock keeps audio & video locked during live streaming, recording, and transitions."),
            ("Isolated Stems", "Record multitrack WAV stems alongside your main broadcast mix for effortless post-production."),
        ],
        tex_index: 1,
    },
    SlideMeta {
        tag: "STEP 3 OF 5 · CHURCH & GRAPHICS",
        title: "Church Worship, Bible & Modular Templates",
        subtitle: "Run full Sunday services, sports scoreboards, news tickers, and custom lower thirds from one unified studio.",
        highlights: &[
            ("Offline-First Bible & Songs", "66-book Bible (WEB/KJV/BSB + AO Lab API), structured hymns, and PPTX/PDF presentation importer."),
            ("15 Camera-Friendly Themes", "10 transparent lower-third & overlay themes keep your preacher and worship team clearly visible."),
            ("Mini Designer & 19 Templates", "Build custom scoreboards and lower thirds with team logos & player photos in seconds."),
        ],
        tex_index: 2,
    },
    SlideMeta {
        tag: "STEP 4 OF 5 · STREAMING & PROJECTS",
        title: "Multi-Platform Streaming & .lelo Project Files",
        subtitle: "Encode once and distribute independently across platforms with real health diagnostics and saveable projects.",
        highlights: &[
            ("23 Streaming Protocols", "RTMP, RTMPS (Facebook/YouTube), SRT, RIST, WebRTC/WHIP, HLS, MPEG-DASH, RTSP, Icecast & more."),
            ("Honest Connection Status", "Pre-check tests show Ready; live status turns green only when packets flow, with exact FFmpeg errors."),
            ("Save & Reopen (.lelo)", "Save your entire studio setup as a .lelo project (also opens .wcst) with unsaved-changes prompts on exit."),
        ],
        tex_index: 3,
    },
];

/// Full-featured branded Lelo Stream Onboarding Tour (screenshots + feature walkthrough + hardware auto-config + project launcher).
pub fn draw_onboarding_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    app.onboarding.ensure_textures(ctx);

    let mut open = true;
    let total_steps = 5usize; // 0..3 = visual feature tours with real screenshots, 4 = Hardware & Start
    let step = app.onboarding.step.min(total_steps - 1);

    // Subtle dark backdrop behind the centered onboarding modal
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("lelo_onboarding_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter_at(r).rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, 175));
        });

    egui::Window::new("Welcome to Lelo Stream")
        .id(egui::Id::new("lelo_onboarding_modal"))
        .open(&mut open)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(890.0, 560.0))
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(30, 33, 40))
                .stroke(Stroke::new(1.2_f32, Color32::from_rgb(78, 82, 96)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            // === Branded Header ===
            ui.horizontal(|ui| {
                if let Some(logo_tex) = &app.brand_logo_texture {
                    ui.image((logo_tex.id(), Vec2::splat(36.0)));
                    ui.add_space(6.0);
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Welcome to Lelo Stream")
                            .font(theme::bold_font(17.5))
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        RichText::new("Live Video Production · Pro Audio Mixing · Church Worship · Multi-Platform Broadcasting")
                            .size(10.5)
                            .color(theme::text_muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Skip Tour").size(11.0).color(theme::text_muted()))
                                .frame(false),
                        )
                        .clicked()
                    {
                        app.active_dialog = None;
                    }
                    ui.add_space(10.0);
                    // Interactive step pills (1..5)
                    for i in (0..total_steps).rev() {
                        let active = i == step;
                        let dot_col = if active {
                            theme::gold()
                        } else if i < step {
                            theme::live_green()
                        } else {
                            Color32::from_rgb(78, 82, 94)
                        };
                        let w = if active { 22.0 } else { 8.0 };
                        let (dr, dresp) = ui.allocate_exact_size(Vec2::new(w, 8.0), egui::Sense::click());
                        ui.painter_at(dr).rect_filled(dr, 4.0, dot_col);
                        if dresp.clicked() {
                            app.onboarding.step = i;
                        }
                        ui.add_space(4.0);
                    }
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(12.0);

            // === Body (height ~415px) ===
            let body_h = 415.0;
            ui.allocate_ui(Vec2::new(ui.available_width(), body_h), |ui| {
                if step < SLIDES.len() {
                    draw_feature_slide(app, ui, &SLIDES[step]);
                } else {
                    draw_hardware_and_start_step(app, ui);
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            // === Footer Navigation ===
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut app.preferences.show_landing_page,
                    RichText::new("Show onboarding on startup").size(11.0).color(theme::text_muted()),
                );
                if ui.small_button("Save Prefs").clicked() {
                    app.save_preferences();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if step + 1 < total_steps {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Next ▶")
                                        .strong()
                                        .color(Color32::from_rgb(18, 20, 26)),
                                )
                                .fill(theme::gold())
                                .min_size(Vec2::new(108.0, 30.0)),
                            )
                            .clicked()
                        {
                            app.onboarding.step = step + 1;
                        }
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Start Broadcasting ▶")
                                    .strong()
                                    .color(Color32::from_rgb(18, 20, 26)),
                            )
                            .fill(theme::live_green())
                            .min_size(Vec2::new(156.0, 30.0)),
                        )
                        .clicked()
                    {
                        app.save_preferences();
                        app.active_dialog = None;
                    }

                    ui.add_space(8.0);
                    if ui
                        .add_enabled(step > 0, egui::Button::new("◀ Back").min_size(Vec2::new(84.0, 30.0)))
                        .clicked()
                    {
                        app.onboarding.step = step.saturating_sub(1);
                    }
                });
            });
        });

    if !open {
        app.active_dialog = None;
    }
}

fn draw_feature_slide(app: &WirecastApp, ui: &mut Ui, slide: &SlideMeta) {
    ui.horizontal(|ui| {
        // Left: Crisp real app screenshot frame
        let img_w = 515.0;
        let img_h = 390.0;
        egui::Frame::NONE
            .fill(Color32::from_rgb(16, 18, 23))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(66, 70, 82)))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(img_w, img_h));
                ui.set_max_size(Vec2::new(img_w, img_h));
                if let Some(tex) = app.onboarding.textures[slide.tex_index].as_ref() {
                    let ts = tex.size_vec2();
                    let scale = (img_w / ts.x.max(1.0)).min(img_h / ts.y.max(1.0));
                    let disp = ts * scale;
                    ui.centered_and_justified(|ui| {
                        ui.image((tex.id(), disp));
                    });
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Preview Screenshot").color(theme::text_muted()));
                    });
                }
            });

        ui.add_space(16.0);

        // Right: Feature title, subtitle, and crisp highlighted capabilities
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.add_space(6.0);
            ui.label(
                RichText::new(slide.tag)
                    .size(10.0)
                    .strong()
                    .color(theme::gold()),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(slide.title)
                    .font(theme::bold_font(18.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(slide.subtitle)
                    .size(11.5)
                    .color(Color32::from_rgb(184, 188, 200)),
            );
            ui.add_space(16.0);

            for (head, desc) in slide.highlights {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(38, 42, 52))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(format!("✓  {head}"))
                                .strong()
                                .size(11.5)
                                .color(theme::live_green()),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(*desc)
                                .size(10.5)
                                .color(Color32::from_rgb(190, 194, 206)),
                        );
                    });
                ui.add_space(8.0);
            }
        });
    });
}

fn draw_hardware_and_start_step(app: &mut WirecastApp, ui: &mut Ui) {
    let hw = app.system_monitor.hardware.clone();
    let rec = app.hardware_recommendation.clone();
    let tiers = wc_core::quality_tiers_for_hardware(&hw, &app.available_hw_encoders);
    let ram_label = if hw.total_ram_mib > 0 {
        format!("{:.1} GiB RAM", hw.total_ram_mib as f32 / 1024.0)
    } else {
        "System RAM".into()
    };
    let enc_label = if rec.encoder == "libx264" {
        "Software CPU (libx264)".to_string()
    } else {
        format!("Hardware GPU ({})", rec.encoder)
    };

    ui.label(
        RichText::new("STEP 5 OF 5 · HARDWARE AUTO-CONFIG & PROJECT LAUNCHER")
            .size(10.0)
            .strong()
            .color(theme::gold()),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new("Your Computer's Recommended Broadcast Quality")
            .font(theme::bold_font(17.5))
            .color(Color32::WHITE),
    );
    ui.add_space(10.0);

    // Hardware Recommendation Card
    egui::Frame::NONE
        .fill(Color32::from_rgb(34, 38, 48))
        .stroke(Stroke::new(1.1_f32, theme::gold()))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!(
                    "{}  ·  {} CPU threads  ·  {}  ·  {}",
                    hw.cpu_model, hw.logical_cores, ram_label, enc_label
                ))
                .size(11.5)
                .color(Color32::WHITE),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("Recommended: {}   ({})", rec.tier_label, rec.summary()))
                            .strong()
                            .size(12.5)
                            .color(theme::live_green()),
                    );
                    ui.label(RichText::new(&rec.reason).size(10.5).color(theme::text_muted()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Apply Recommended")
                                    .strong()
                                    .color(Color32::from_rgb(18, 20, 26)),
                            )
                            .fill(theme::gold())
                            .min_size(Vec2::new(138.0, 28.0)),
                        )
                        .clicked()
                    {
                        app.cmd_apply_quality_recommendation(&rec);
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Or choose tier:").size(10.5).color(theme::text_muted()));
                for tier in &tiers {
                    let active = app.doc.canvas.width == tier.width
                        && app.doc.canvas.height == tier.height
                        && app.doc.fps == tier.fps;
                    if ui
                        .selectable_label(active, format!("{} ({}k)", tier.tier_label, tier.video_bitrate_kbps))
                        .on_hover_text(&tier.reason)
                        .clicked()
                    {
                        app.cmd_apply_quality_recommendation(tier);
                    }
                }
            });
        });

    ui.add_space(16.0);

    ui.horizontal(|ui| {
        // Quick Start Actions
        ui.vertical(|ui| {
            ui.set_width(410.0);
            ui.label(RichText::new("Quick Start").strong().size(12.5).color(theme::gold()));
            ui.add_space(6.0);
            if ui
                .add(egui::Button::new("  +  New Blank Production (.lelo)").min_size(Vec2::new(390.0, 34.0)))
                .clicked()
            {
                app.cmd_new_document();
                app.active_dialog = None;
            }
            ui.add_space(6.0);
            if ui
                .add(egui::Button::new("  Open Saved Project (.lelo / .wcst)...").min_size(Vec2::new(390.0, 34.0)))
                .clicked()
            {
                app.cmd_open_document_dialog();
                app.active_dialog = None;
            }
            ui.add_space(6.0);
            if ui
                .add(egui::Button::new("  Load Interactive Demo Production").min_size(Vec2::new(390.0, 34.0)))
                .clicked()
            {
                app.cmd_load_tutorial_document();
                app.active_dialog = None;
            }
            ui.add_space(6.0);
            if ui
                .add(egui::Button::new("  Configure Destinations (YouTube / Facebook / SRT)...").min_size(Vec2::new(390.0, 34.0)))
                .clicked()
            {
                app.open_dialog(DialogKind::OutputSettings);
            }
        });

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(14.0);

        // Recent Projects
        ui.vertical(|ui| {
            ui.set_width(390.0);
            ui.label(RichText::new("Recent Projects (.lelo / .wcst)").strong().size(12.5).color(theme::gold()));
            ui.add_space(6.0);
            let recents = app.recent_documents();
            if recents.is_empty() {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(36, 40, 48))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("No saved projects yet.\nUse File → Save (Ctrl+S) anytime to save your production as a .lelo file you can reopen later.")
                                .size(11.0)
                                .color(theme::text_muted()),
                        );
                    });
            } else {
                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                    for (path, name) in recents {
                        if ui
                            .add(
                                egui::Button::new(format!("📄  {name}"))
                                    .min_size(Vec2::new(365.0, 28.0)),
                            )
                            .on_hover_text(&path)
                            .clicked()
                        {
                            app.cmd_load_document_path(&path);
                            app.active_dialog = None;
                        }
                    }
                });
            }
        });
    });
}
