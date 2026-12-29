use crate::theme;
use egui::{Color32, ColorImage, RichText, TextureHandle, TextureOptions, Ui, Vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;
use wc_core::{
    BroadcastGraphicConfig, BroadcastGraphicKind, ScoreboardConfig, Shot, ShotLayer, SourceSpec,
    SportKind, TextJustify, TextVAlign, TextWidgetConfig,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DesignerMode {
    LowerThird,
    Scoreboard,
    BroadcastCard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGraphicPreset {
    pub id: Uuid,
    pub name: String,
    pub mode: DesignerMode,
    pub source: SourceSpec,
}

pub struct MiniGraphicsDesignerState {
    pub show_window: bool,
    pub mode: DesignerMode,
    pub preset_name: String,
    pub target_layer: usize,
    pub lower_third: TextWidgetConfig,
    pub scoreboard: ScoreboardConfig,
    pub broadcast_card: BroadcastGraphicConfig,
    pub saved_presets: Vec<SavedGraphicPreset>,
    pub pending_shots: Vec<(usize, Shot)>,
    pub preview_tex: Option<TextureHandle>,
    pub last_status: String,
}

impl Default for MiniGraphicsDesignerState {
    fn default() -> Self {
        Self::new()
    }
}

impl MiniGraphicsDesignerState {
    pub fn new() -> Self {
        Self {
            show_window: false,
            mode: DesignerMode::LowerThird,
            preset_name: "My Custom Lower Third".into(),
            target_layer: 0,
            lower_third: TextWidgetConfig::default(),
            scoreboard: ScoreboardConfig::default(),
            broadcast_card: BroadcastGraphicConfig::default_of(
                BroadcastGraphicKind::BreakingNewsLowerThird,
            ),
            saved_presets: Self::load_presets(),
            pending_shots: Vec::new(),
            preview_tex: None,
            last_status: "Design your own Lower Third, Scoreboard, or Broadcast Card".into(),
        }
    }

    fn presets_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        let dir = base.join("wirecast-rs");
        let _ = std::fs::create_dir_all(&dir);
        dir.join("custom_graphics_presets.json")
    }

    fn load_presets() -> Vec<SavedGraphicPreset> {
        std::fs::read_to_string(Self::presets_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_presets(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.saved_presets) {
            let _ = std::fs::write(Self::presets_path(), json);
        }
    }

    fn current_source(&self) -> SourceSpec {
        match self.mode {
            DesignerMode::LowerThird => SourceSpec::TextWidget(self.lower_third.clone()),
            DesignerMode::Scoreboard => SourceSpec::ScoreboardWidget(self.scoreboard.clone()),
            DesignerMode::BroadcastCard => {
                SourceSpec::BroadcastGraphic(self.broadcast_card.clone())
            }
        }
    }

    fn build_shot(&self) -> Shot {
        let name = if self.preset_name.trim().is_empty() {
            match self.mode {
                DesignerMode::LowerThird => self.lower_third.text.clone(),
                DesignerMode::Scoreboard => format!(
                    "{} vs {}",
                    self.scoreboard.home_name, self.scoreboard.visitor_name
                ),
                DesignerMode::BroadcastCard => self.broadcast_card.kind.label().to_string(),
            }
        } else {
            self.preset_name.trim().to_string()
        };
        let layer = ShotLayer::new(&name, self.current_source());
        Shot::new(name, vec![layer])
    }
}

pub fn draw_mini_graphics_designer_window(
    state: &mut MiniGraphicsDesignerState,
    ctx: &egui::Context,
    layer_names: &[String],
    time_secs: f64,
) {
    if !state.show_window {
        return;
    }
    let mut open = state.show_window;
    egui::Window::new("Mini Lower Third & Scoreboard Designer")
        .open(&mut open)
        .default_size([1020.0, 620.0])
        .resizable(true)
        .show(ctx, |ui| {
            // Top Mode Tabs & Name Bar
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(state.mode == DesignerMode::LowerThird, "Lower Third / Title")
                    .clicked()
                {
                    state.mode = DesignerMode::LowerThird;
                }
                if ui
                    .selectable_label(state.mode == DesignerMode::Scoreboard, "Sports Scoreboard")
                    .clicked()
                {
                    state.mode = DesignerMode::Scoreboard;
                }
                if ui
                    .selectable_label(
                        state.mode == DesignerMode::BroadcastCard,
                        "News / Sub / Nameplate / Matchup",
                    )
                    .clicked()
                {
                    state.mode = DesignerMode::BroadcastCard;
                }
                ui.separator();
                ui.label("Name:");
                ui.add(egui::TextEdit::singleline(&mut state.preset_name).desired_width(180.0));
            });
            ui.separator();

            ui.columns(2, |cols| {
                // LEFT COLUMN: Live 16:9 Transparent Checkerboard Preview + Send to Layer + Saved Presets
                draw_preview_and_presets(state, ctx, &mut cols[0], layer_names, time_secs);

                // RIGHT COLUMN: Live Visual Property Editor
                egui::ScrollArea::vertical()
                    .id_salt("mini_gfx_props_scroll")
                    .max_height(520.0)
                    .show(&mut cols[1], |ui| match state.mode {
                        DesignerMode::LowerThird => draw_lower_third_editor(&mut state.lower_third, ui),
                        DesignerMode::Scoreboard => draw_scoreboard_editor(&mut state.scoreboard, ui),
                        DesignerMode::BroadcastCard => {
                            draw_broadcast_card_editor(&mut state.broadcast_card, ui)
                        }
                    });
            });
        });
    state.show_window = open;
}

fn draw_preview_and_presets(
    state: &mut MiniGraphicsDesignerState,
    ctx: &egui::Context,
    ui: &mut Ui,
    layer_names: &[String],
    time_secs: f64,
) {
    ui.label(RichText::new("LIVE TRANSPARENT PREVIEW (16:9)").strong().color(theme::gold()));

    let pw = 480u32;
    let ph = 270u32;
    let fg_rgba = match state.mode {
        DesignerMode::LowerThird => {
            wc_render::widgets::render_text_widget(pw, ph, &state.lower_third, time_secs)
        }
        DesignerMode::Scoreboard => {
            wc_render::widgets::render_scoreboard_widget(pw, ph, &state.scoreboard)
        }
        DesignerMode::BroadcastCard => wc_render::widgets::render_broadcast_graphic_widget(
            pw,
            ph,
            &state.broadcast_card,
            time_secs,
        ),
    };

    // Composite over subtle broadcast transparency checkerboard so user sees alpha clearly
    let mut comp = vec![0u8; (pw * ph * 4) as usize];
    for y in 0..ph {
        for x in 0..pw {
            let chk = if ((x / 12) + (y / 12)) % 2 == 0 { 38u8 } else { 52u8 };
            let i = ((y * pw + x) * 4) as usize;
            let sa = fg_rgba[i + 3] as u32;
            let inv = 255 - sa;
            comp[i] = ((fg_rgba[i] as u32 * sa + chk as u32 * inv) / 255) as u8;
            comp[i + 1] = ((fg_rgba[i + 1] as u32 * sa + chk as u32 * inv) / 255) as u8;
            comp[i + 2] = ((fg_rgba[i + 2] as u32 * sa + chk as u32 * inv) / 255) as u8;
            comp[i + 3] = 255;
        }
    }
    let tex = state.preview_tex.get_or_insert_with(|| {
        ctx.load_texture(
            "mini_gfx_prev",
            ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &comp),
            TextureOptions::LINEAR,
        )
    });
    tex.set(
        ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &comp),
        TextureOptions::LINEAR,
    );
    ui.image((tex.id(), Vec2::new(480.0, 270.0)));

    ui.add_space(8.0);
    // Target Layer + Send to Layer + Save Preset
    ui.horizontal_wrapped(|ui| {
        let cur_l = state.target_layer.min(layer_names.len().saturating_sub(1));
        let cur_lbl = layer_names
            .get(cur_l)
            .cloned()
            .unwrap_or_else(|| format!("Main Layer {}", cur_l + 1));
        egui::ComboBox::from_id_salt("mini_gfx_target_l")
            .selected_text(format!("Layer: {cur_lbl}"))
            .width(145.0)
            .show_ui(ui, |ui| {
                for (i, name) in layer_names.iter().enumerate() {
                    ui.selectable_value(&mut state.target_layer, i, format!("L{} · {name}", i + 1));
                }
            });

        if ui
            .add(
                egui::Button::new(
                    RichText::new("+ Add to Layer")
                        .strong()
                        .color(Color32::from_rgb(18, 20, 26)),
                )
                .fill(theme::gold())
                .min_size(Vec2::new(118.0, 28.0)),
            )
            .clicked()
        {
            let shot = state.build_shot();
            let sname = shot.name.clone();
            state.pending_shots.push((cur_l, shot));
            state.last_status = format!("Sent '{sname}' to {cur_lbl}");
        }

        if ui
            .add(egui::Button::new("Save Preset").min_size(Vec2::new(92.0, 28.0)))
            .clicked()
        {
            let name = if state.preset_name.trim().is_empty() {
                "Custom Graphic".into()
            } else {
                state.preset_name.trim().to_string()
            };
            state.saved_presets.push(SavedGraphicPreset {
                id: Uuid::new_v4(),
                name: name.clone(),
                mode: state.mode,
                source: state.current_source(),
            });
            state.save_presets();
            state.last_status = format!("Saved preset '{name}'");
        }
    });
    ui.label(RichText::new(&state.last_status).size(10.5).color(theme::text_muted()));

    ui.separator();
    ui.label(RichText::new("Saved Custom Presets").strong().color(theme::gold()));
    let mut load_idx = None;
    let mut del_idx = None;
    egui::ScrollArea::vertical()
        .id_salt("mini_gfx_presets_list")
        .max_height(155.0)
        .show(ui, |ui| {
            if state.saved_presets.is_empty() {
                ui.label(
                    RichText::new("No custom presets saved yet. Design a lower third or scoreboard and click 'Save Preset'.")
                        .size(10.5)
                        .color(theme::text_muted()),
                );
            }
            for (i, p) in state.saved_presets.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(&p.name).clicked() {
                        load_idx = Some(i);
                    }
                    if ui.small_button("✕").clicked() {
                        del_idx = Some(i);
                    }
                });
            }
        });
    if let Some(i) = load_idx {
        let p = state.saved_presets[i].clone();
        state.mode = p.mode;
        state.preset_name = p.name;
        match p.source {
            SourceSpec::TextWidget(c) => state.lower_third = c,
            SourceSpec::ScoreboardWidget(c) => state.scoreboard = c,
            SourceSpec::BroadcastGraphic(c) => state.broadcast_card = c,
            _ => {}
        }
    }
    if let Some(i) = del_idx {
        state.saved_presets.remove(i);
        state.save_presets();
    }
}

fn draw_lower_third_editor(cfg: &mut TextWidgetConfig, ui: &mut Ui) {
    ui.label(RichText::new("Lower Third / Title Designer").strong().color(theme::gold()));
    ui.label("Headline:");
    ui.text_edit_singleline(&mut cfg.text);
    ui.label("Subtitle / Role:");
    ui.text_edit_singleline(&mut cfg.subtitle);
    ui.checkbox(&mut cfg.lower_third_style, "Broadcast Lower Third Bar");
    ui.add(egui::Slider::new(&mut cfg.font_size, 14.0..=110.0).text("Font Size"));
    ui.horizontal(|ui| {
        ui.label("Align:");
        ui.selectable_value(&mut cfg.justify, TextJustify::Left, "Left");
        ui.selectable_value(&mut cfg.justify, TextJustify::Center, "Center");
        ui.selectable_value(&mut cfg.justify, TextJustify::Right, "Right");
    });
    ui.horizontal(|ui| {
        ui.label("Position:");
        ui.selectable_value(&mut cfg.valign, TextVAlign::Top, "Top");
        ui.selectable_value(&mut cfg.valign, TextVAlign::Center, "Middle");
        ui.selectable_value(&mut cfg.valign, TextVAlign::Bottom, "Bottom");
    });
    ui.horizontal(|ui| {
        ui.label("Text:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.text_color);
        ui.label("BG:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.bg_color);
        ui.label("Accent:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.accent_bar_color);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut cfg.bg_enabled, "Show Box");
        ui.checkbox(&mut cfg.shadow_enabled, "Shadow");
    });
    ui.horizontal(|ui| {
        if ui.button("+ Upload Logo...").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Logo Image", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                cfg.logo_path = p.to_string_lossy().to_string();
            }
        }
        if !cfg.logo_path.is_empty() && ui.small_button("✕ Clear Logo").clicked() {
            cfg.logo_path.clear();
        }
    });
    ui.add(egui::Slider::new(&mut cfg.crawl_speed_px_per_sec, 0.0..=220.0).text("Scroll Crawl px/s"));
}

fn draw_scoreboard_editor(cfg: &mut ScoreboardConfig, ui: &mut Ui) {
    ui.label(RichText::new("Custom Scoreboard Designer").strong().color(theme::gold()));
    egui::ComboBox::from_id_salt("mini_sb_sport")
        .selected_text(cfg.sport.label())
        .width(180.0)
        .show_ui(ui, |ui| {
            for &sp in SportKind::all() {
                ui.selectable_value(&mut cfg.sport, sp, sp.label());
            }
        });
    ui.horizontal(|ui| {
        ui.label("League / Event:");
        ui.text_edit_singleline(&mut cfg.league_title);
    });
    ui.horizontal(|ui| {
        ui.label("Sponsor Text:");
        ui.text_edit_singleline(&mut cfg.sponsor_text);
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Home Team:");
        ui.text_edit_singleline(&mut cfg.home_name);
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.home_color);
    });
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut cfg.home_score).prefix("Score: "));
        if ui.small_button("+ Home Logo...").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Team Logo", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                cfg.home_logo_path = p.to_string_lossy().to_string();
            }
        }
        if !cfg.home_logo_path.is_empty() && ui.small_button("✕").clicked() {
            cfg.home_logo_path.clear();
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Away Team:");
        ui.text_edit_singleline(&mut cfg.visitor_name);
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.visitor_color);
    });
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut cfg.visitor_score).prefix("Score: "));
        if ui.small_button("+ Away Logo...").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Team Logo", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                cfg.visitor_logo_path = p.to_string_lossy().to_string();
            }
        }
        if !cfg.visitor_logo_path.is_empty() && ui.small_button("✕").clicked() {
            cfg.visitor_logo_path.clear();
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Period:");
        ui.text_edit_singleline(&mut cfg.period_label);
        ui.label("BG:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.bg_color);
        ui.label("Text:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.text_color);
    });
}

fn draw_broadcast_card_editor(bg: &mut BroadcastGraphicConfig, ui: &mut Ui) {
    ui.label(RichText::new("Broadcast Graphic & Alert Designer").strong().color(theme::gold()));
    egui::ComboBox::from_id_salt("mini_bg_kind")
        .selected_text(bg.kind.label())
        .width(240.0)
        .show_ui(ui, |ui| {
            for k in [
                BroadcastGraphicKind::BreakingNewsLowerThird,
                BroadcastGraphicKind::EventAlert,
                BroadcastGraphicKind::Nameplate,
                BroadcastGraphicKind::MatchupBanner,
                BroadcastGraphicKind::PlayerStatCard,
                BroadcastGraphicKind::LiveLocationBug,
                BroadcastGraphicKind::OtsBox,
                BroadcastGraphicKind::TopicTracker,
            ] {
                if ui.selectable_label(bg.kind == k, k.label()).clicked() {
                    *bg = BroadcastGraphicConfig::default_of(k);
                }
            }
        });
    ui.horizontal(|ui| {
        ui.label("Badge:");
        ui.text_edit_singleline(&mut bg.badge_text);
    });
    ui.horizontal(|ui| {
        ui.label("Title:");
        ui.text_edit_singleline(&mut bg.title);
    });
    ui.horizontal(|ui| {
        ui.label("Subtitle:");
        ui.text_edit_singleline(&mut bg.subtitle);
    });
    ui.horizontal(|ui| {
        ui.label("Extra / @:");
        ui.text_edit_singleline(&mut bg.secondary_text);
    });
    ui.horizontal(|ui| {
        ui.label("Accent:");
        ui.color_edit_button_srgba_unmultiplied(&mut bg.accent_color);
        ui.label("2nd:");
        ui.color_edit_button_srgba_unmultiplied(&mut bg.secondary_color);
        ui.label("BG:");
        ui.color_edit_button_srgba_unmultiplied(&mut bg.bg_color);
        ui.label("Text:");
        ui.color_edit_button_srgba_unmultiplied(&mut bg.text_color);
    });
    let (p1, p2) = match bg.kind {
        BroadcastGraphicKind::EventAlert => ("+ Player IN Photo...", Some("+ Player OUT Photo...")),
        BroadcastGraphicKind::MatchupBanner => ("+ Home Logo...", Some("+ Away Logo...")),
        BroadcastGraphicKind::PlayerStatCard => ("+ Player Photo...", None),
        _ => ("+ Upload Logo / Photo...", None),
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button(p1).clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Image / Logo", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                bg.primary_image_path = p.to_string_lossy().to_string();
            }
        }
        if !bg.primary_image_path.is_empty() && ui.small_button("✕").clicked() {
            bg.primary_image_path.clear();
        }
        if let Some(l2) = p2 {
            if ui.button(l2).clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Image / Logo", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                {
                    bg.secondary_image_path = p.to_string_lossy().to_string();
                }
            }
            if !bg.secondary_image_path.is_empty() && ui.small_button("✕").clicked() {
                bg.secondary_image_path.clear();
            }
        }
    });
}
