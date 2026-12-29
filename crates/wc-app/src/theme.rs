use egui::{
    epaint::{Mesh, Vertex},
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextStyle, Ui, Vec2, Visuals,
};
use std::sync::Arc;
use wc_core::colors;

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Exact RGB values matched directly against Wirecast 16.5.6 `rsrc/colors.xml`, `rsrc/*.svg` & screenshots
pub fn main_bg() -> Color32 {
    Color32::from_rgb(38, 41, 48) // #262930 Wirecast stage slate charcoal
}
pub fn status_bg() -> Color32 {
    Color32::from_rgb(31, 33, 40) // #1F2128 sleek bottom status bar
}
pub fn shot_bin_bg() -> Color32 {
    Color32::from_rgb(44, 47, 56) // #2C2F38 Shot Bin row fill
}
pub fn shot_bin_divider() -> Color32 {
    Color32::from_rgb(28, 30, 36) // #1C1E24 crisp 1px horizontal divider between Main Layers
}
pub fn inspector_bg() -> Color32 {
    Color32::from_rgb(56, 59, 68) // #383B44 Left Shot Editor Panel
}
pub fn textfield_bg() -> Color32 {
    Color32::from_rgb(28, 30, 36) // #1C1E24 recessed input wells
}
pub fn border_color() -> Color32 {
    Color32::from_rgb(80, 84, 96) // #505460 crisp hairline stroke
}
pub fn text_primary() -> Color32 {
    Color32::from_rgb(228, 230, 236) // #E4E6EC crisp readable white-gray
}
pub fn text_muted() -> Color32 {
    Color32::from_rgb(138, 142, 154) // #8A8E9A muted labels & telemetry
}
pub fn gold() -> Color32 {
    rgb(colors::WIRECAST_GOLD) // #DF9B08
}
pub fn gold_top() -> Color32 {
    Color32::from_rgb(242, 192, 54) // #F2C036 active bevel gradient top
}
pub fn gold_bottom() -> Color32 {
    Color32::from_rgb(198, 130, 4) // #C68204 active bevel gradient bottom
}
pub fn gold_highlight() -> Color32 {
    Color32::from_rgb(250, 217, 114) // #FAD972 1px top specular highlight
}
pub fn live_red() -> Color32 {
    Color32::from_rgb(228, 53, 6) // #E43506 Wirecast tally red
}
pub fn live_green() -> Color32 {
    Color32::from_rgb(59, 210, 139) // #3BD28B Wirecast active mint green
}
pub fn mixer_channel_bg() -> Color32 {
    rgb(colors::MIXER_CHANNEL_BG)
}
pub fn menu_bg() -> Color32 {
    Color32::from_rgb(31, 33, 39) // #1F2127 flush dark menubar
}
pub fn selection_blue() -> Color32 {
    rgb(colors::SELECTION_BLUE)
}

/// Load crisp native sans-serif UI fonts (Open Sans / Carlito / Liberation Sans / Segoe UI / SFNS)
/// so Wirecast-RS renders sharp broadcast typography instead of egui's thin Ubuntu-Light fallback.
fn install_wirecast_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let regular_candidates = [
        "/usr/share/fonts/open-sans/OpenSans-Regular.ttf",
        "/usr/share/fonts/google-carlito-fonts/Carlito-Regular.ttf",
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\tahoma.ttf",
    ];
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("wirecast_ui".into(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "wirecast_ui".into());
            }
            break;
        }
    }

    let bold_candidates = [
        "/usr/share/fonts/open-sans/OpenSans-Bold.ttf",
        "/usr/share/fonts/google-carlito-fonts/Carlito-Bold.ttf",
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/System/Library/Fonts/SFNSDisplay-Bold.otf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "C:\\Windows\\Fonts\\tahomabd.ttf",
    ];
    let mut bold_chain: Vec<String> = Vec::new();
    for path in bold_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("wirecast_bold".into(), Arc::new(FontData::from_owned(bytes)));
            bold_chain.push("wirecast_bold".to_string());
            break;
        }
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        bold_chain.extend(prop.iter().cloned());
    }
    // Always bind FontFamily::Name("Bold") so headless/minimal Linux & macOS systems never panic
    fonts
        .families
        .insert(FontFamily::Name("Bold".into()), bold_chain);

    let mono_candidates = [
        "/usr/share/fonts/adwaita-mono-fonts/AdwaitaMono-Regular.ttf",
        "/usr/share/fonts/google-noto-vf/NotoSansMono[wght].ttf",
        "/usr/share/fonts/liberation-mono-fonts/LiberationMono-Regular.ttf",
        "/System/Library/Fonts/SFNSMono.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("wirecast_mono".into(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "wirecast_mono".into());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Bold".into()))
}

/// Apply Wirecast 16.5.6's exact dark broadcast palette, crisp native sans-serif typography,
/// and sleek circular-thumb filled sliders (`rsrc/colors.xml`, `rsrc/fonts.xml`).
pub fn apply_wirecast_theme(ctx: &egui::Context) {
    install_wirecast_fonts(ctx);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = main_bg();
    visuals.window_fill = Color32::from_rgb(43, 46, 53);
    visuals.extreme_bg_color = textfield_bg();
    visuals.faint_bg_color = shot_bin_bg();
    visuals.override_text_color = Some(text_primary());
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(16, 18, 22));
    visuals.window_corner_radius = CornerRadius::same(4);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 145),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
    };
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;

    visuals.widgets.noninteractive.bg_fill = main_bg();
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text_primary());
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(58, 62, 72));
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(2);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(54, 57, 66);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(46, 49, 57);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_primary());
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border_color());
    visuals.widgets.inactive.corner_radius = CornerRadius::same(2);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(66, 70, 82);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(58, 62, 74);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, gold());
    visuals.widgets.hovered.corner_radius = CornerRadius::same(2);

    visuals.widgets.active.bg_fill = Color32::from_rgb(76, 80, 94);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, gold());
    visuals.widgets.active.corner_radius = CornerRadius::same(2);

    visuals.selection.bg_fill = Color32::from_rgb(138, 142, 154); // Sleek Wirecast slider fill
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(24, 26, 32));

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.0);
    style.spacing.window_margin = egui::Margin::same(10);
    style.spacing.slider_width = 136.0;
    style.spacing.slider_rail_height = 3.5;
    style.spacing.interact_size = Vec2::new(36.0, 20.0);
    style.text_styles.insert(TextStyle::Small, FontId::proportional(10.5));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(11.8));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(11.8));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(11.2));
    ctx.set_style(style);
}

/// Paint a smooth vertical linear gradient rectangle (used for Wirecast's signature gold bevel
/// transition buttons, active tabs, and subtle metallic dark buttons).
pub fn paint_vertical_gradient_rect(
    painter: &egui::Painter,
    rect: Rect,
    top_col: Color32,
    bot_col: Color32,
) {
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: rect.left_top(),
        uv: Pos2::ZERO,
        color: top_col,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_top(),
        uv: Pos2::ZERO,
        color: top_col,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_bottom(),
        uv: Pos2::ZERO,
        color: bot_col,
    });
    mesh.vertices.push(Vertex {
        pos: rect.left_bottom(),
        uv: Pos2::ZERO,
        color: bot_col,
    });
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Paint Wirecast-authentic beveled button background (Gold gradient when active, subtle dark gradient when idle)
pub fn paint_wirecast_bevel_box(
    painter: &egui::Painter,
    rect: Rect,
    active_gold: bool,
    hovered: bool,
    accent_border: Option<Color32>,
) {
    let inner = rect.shrink(1.0);
    if active_gold {
        paint_vertical_gradient_rect(painter, inner, gold_top(), gold_bottom());
        painter.line_segment(
            [
                Pos2::new(inner.left() + 1.0, inner.top() + 0.5),
                Pos2::new(inner.right() - 1.0, inner.top() + 0.5),
            ],
            Stroke::new(1.0_f32, gold_highlight()),
        );
        painter.rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0_f32, Color32::from_rgb(20, 22, 28)),
            StrokeKind::Inside,
        );
    } else {
        let (t, b) = if hovered {
            (Color32::from_rgb(64, 68, 79), Color32::from_rgb(48, 51, 60))
        } else {
            (Color32::from_rgb(51, 54, 63), Color32::from_rgb(40, 43, 51))
        };
        paint_vertical_gradient_rect(painter, inner, t, b);
        let stroke_col = if let Some(c) = accent_border {
            c
        } else if hovered {
            gold()
        } else {
            border_color()
        };
        painter.rect_stroke(
            rect,
            3.0,
            Stroke::new(if accent_border.is_some() { 1.3_f32 } else { 1.0_f32 }, stroke_col),
            StrokeKind::Inside,
        );
    }
}

/// Custom frameless dark Wirecast modal title bar (`#2E313A`, crisp title + right-side close `×`)
/// Returns `true` if the user clicked the close button.
pub fn draw_modal_titlebar(ui: &mut Ui, title: &str, gold_accent: bool) -> bool {
    let mut close_clicked = false;
    egui::Frame::NONE
        .fill(Color32::from_rgb(46, 49, 57))
        .inner_margin(egui::Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .font(bold_font(12.5))
                        .color(if gold_accent { gold() } else { text_primary() }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
                    let p = ui.painter_at(cr);
                    if cresp.hovered() {
                        p.rect_filled(cr, 2.0, Color32::from_rgb(185, 48, 36));
                    }
                    let c = cr.center();
                    let col = if cresp.hovered() {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(175, 178, 188)
                    };
                    p.line_segment([c + Vec2::new(-4.0, -4.0), c + Vec2::new(4.0, 4.0)], Stroke::new(1.4_f32, col));
                    p.line_segment([c + Vec2::new(4.0, -4.0), c + Vec2::new(-4.0, 4.0)], Stroke::new(1.4_f32, col));
                    if cresp.clicked() {
                        close_clicked = true;
                    }
                });
            });
        });
    let (div, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(100.0), 1.0), Sense::hover());
    ui.painter().rect_filled(div, 0.0, Color32::from_rgb(24, 26, 32));
    close_clicked
}

/// Wirecast 16.5.6 Inspector Form Row helper (`inspector_label` width=84px right-aligned)
pub fn inspector_row<R>(ui: &mut Ui, label: &str, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(84.0, 20.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.label(egui::RichText::new(label).size(11.2).color(Color32::from_rgb(212, 215, 222)));
            },
        );
        add_contents(ui)
    })
    .inner
}

/// Exact Wirecast 16.5.6 `eJogWheel` (`video_scale_wheel`, width=178, height=19)
/// Drag horizontally to scrub scale smoothly with animated vertical knurled tick marks
pub fn draw_jog_wheel(ui: &mut Ui, value: &mut f32, min: f32, max: f32) -> bool {
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(172.0, 19.0), Sense::click_and_drag());
    if resp.dragged() {
        let delta = resp.drag_delta().x * 0.005;
        *value = (*value + delta).clamp(min, max);
        changed = true;
    }
    if resp.double_clicked() {
        *value = 1.0;
        changed = true;
    }
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(26, 28, 34));
    p.rect_stroke(
        rect,
        3.0,
        Stroke::new(
            1.0_f32,
            if resp.hovered() || resp.dragged() {
                gold()
            } else {
                border_color()
            },
        ),
        StrokeKind::Inside,
    );

    let phase = (*value * 90.0).rem_euclid(10.0);
    let mut x = rect.left() + 4.0 + phase;
    while x < rect.right() - 4.0 {
        let dist_center = ((x - rect.center().x).abs() / (rect.width() * 0.5)).clamp(0.0, 1.0);
        let alpha = ((1.0 - dist_center * 0.72) * 210.0) as u8;
        let col = Color32::from_rgba_unmultiplied(180, 184, 196, alpha);
        p.line_segment(
            [Pos2::new(x, rect.top() + 3.0), Pos2::new(x, rect.bottom() - 3.0)],
            Stroke::new(1.2_f32, col),
        );
        x += 10.0;
    }
    p.line_segment(
        [Pos2::new(rect.center().x, rect.top() + 1.0), Pos2::new(rect.center().x, rect.bottom() - 1.0)],
        Stroke::new(1.5_f32, gold()),
    );
    changed
}

/// Horizontal LED audio meter for Inspector Audio Properties (`vam_preview_edit_panel_audio_left/right`)
pub fn draw_horizontal_audio_meter(ui: &mut Ui, width: f32, height: f32, db: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 1.0, Color32::from_rgb(20, 22, 26));
    p.rect_stroke(rect, 1.0, Stroke::new(0.6_f32, Color32::from_rgb(56, 59, 68)), StrokeKind::Inside);

    let frac = ((db + 60.0) / 66.0).clamp(0.0, 1.0);
    let segs = 28;
    let seg_w = (rect.width() - 2.0) / segs as f32;
    for i in 0..segs {
        let f = (i as f32 + 0.5) / segs as f32;
        if f > frac {
            break;
        }
        let seg_db = -60.0 + f * 66.0;
        let col = if seg_db >= -3.0 {
            live_red()
        } else if seg_db >= -12.0 {
            gold()
        } else {
            live_green()
        };
        let x0 = rect.left() + 1.0 + i as f32 * seg_w;
        let x1 = (x0 + seg_w - 0.8).min(rect.right() - 1.0);
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x0, rect.top() + 1.0), Pos2::new(x1, rect.bottom() - 1.0)),
            0.0,
            col,
        );
    }
}

/// Sleek Wirecast 16.5.6 vertical stereo audio meter (+6 dB down to -60 dB) with ultra-clean dark track
/// and crisp white left-pointing triangular fader handle (matching Screenshots 2, 4, 5, 7).
pub fn draw_vertical_audio_meter_strip(
    ui: &mut Ui,
    height: f32,
    left_db: f32,
    right_db: f32,
    volume: &mut f32,
    min_db: f32,
) -> bool {
    let mut changed = false;
    let total_w = 46.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let painter = ui.painter_at(rect);

    let ticks: &[f32] = if min_db <= -55.0 {
        &[6.0, 0.0, -6.0, -12.0, -18.0, -24.0, -30.0, -36.0, -42.0, -48.0, -54.0, -60.0]
    } else {
        &[6.0, 0.0, -6.0, -12.0, -18.0, -24.0, -30.0, -36.0, -42.0, -48.0]
    };

    let meter_top = rect.top() + 5.0;
    let meter_bot = rect.bottom() - 5.0;
    let meter_h = (meter_bot - meter_top).max(20.0);

    for &db in ticks {
        let frac = ((db - min_db) / (6.0 - min_db)).clamp(0.0, 1.0);
        let y = meter_bot - frac * meter_h;
        let label = if db > 0.0 {
            format!("+{}", db as i32)
        } else {
            format!("{}", db as i32)
        };
        painter.text(
            Pos2::new(rect.left() + 16.0, y),
            egui::Align2::RIGHT_CENTER,
            label,
            FontId::proportional(8.2),
            Color32::from_rgb(106, 110, 122),
        );
        // Subtle 2px tick hairline right next to meter well
        painter.line_segment(
            [Pos2::new(rect.left() + 17.5, y), Pos2::new(rect.left() + 19.5, y)],
            Stroke::new(0.7_f32, Color32::from_rgb(68, 72, 82)),
        );
    }

    let bar_w = 3.5;
    let l_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 21.0, meter_top),
        Pos2::new(rect.left() + 21.0 + bar_w, meter_bot),
    );
    let r_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 26.0, meter_top),
        Pos2::new(rect.left() + 26.0 + bar_w, meter_bot),
    );

    paint_segmented_db_bar(&painter, l_rect, left_db, min_db);
    paint_segmented_db_bar(&painter, r_rect, right_db, min_db);

    let slider_x = rect.left() + 37.0;
    let slider_rect = Rect::from_min_max(
        Pos2::new(slider_x - 6.0, meter_top),
        Pos2::new(slider_x + 7.0, meter_bot),
    );
    let resp = ui.interact(slider_rect, ui.id().with("vol_fader"), Sense::click_and_drag());
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let norm = ((meter_bot - pos.y) / meter_h).clamp(0.0, 1.0);
            let db_val = min_db + norm * (6.0 - min_db);
            *volume = if db_val <= min_db + 0.5 {
                0.0
            } else {
                10.0_f32.powf(db_val / 20.0).clamp(0.0, 2.0)
            };
            changed = true;
        }
    }

    // Align unity gain (volume = 1.0 => 0.0 dB) accurately with the `0` dB tick mark!
    let vol_db = if *volume <= 0.0005 {
        min_db
    } else {
        (20.0 * volume.log10()).clamp(min_db, 6.0)
    };
    let norm_vol = ((vol_db - min_db) / (6.0 - min_db)).clamp(0.0, 1.0);
    let knob_y = meter_bot - norm_vol * meter_h;

    // Recessed thin vertical fader rail
    painter.line_segment(
        [Pos2::new(slider_x, meter_top), Pos2::new(slider_x, meter_bot)],
        Stroke::new(2.0_f32, Color32::from_rgb(20, 22, 28)),
    );
    // Crisp Wirecast white triangle pointer knob (`◀`)
    let tri = vec![
        Pos2::new(slider_x - 5.0, knob_y),
        Pos2::new(slider_x + 4.0, knob_y - 4.8),
        Pos2::new(slider_x + 4.0, knob_y + 4.8),
    ];
    painter.add(egui::Shape::convex_polygon(
        tri,
        if resp.hovered() || resp.dragged() {
            Color32::WHITE
        } else {
            Color32::from_rgb(228, 230, 236)
        },
        Stroke::new(0.8_f32, Color32::from_rgb(16, 18, 22)),
    ));

    changed
}

/// Dual-thumb range slider matching Wirecast `eRangeSlider` (`chroma_key_gui.xml` Alpha / Black / White Clip)
pub fn draw_dual_range_slider(ui: &mut Ui, low: &mut u8, high: &mut u8) -> bool {
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(150.0, 18.0), Sense::click_and_drag());
    let track_l = rect.left() + 6.0;
    let track_r = rect.right() - 6.0;
    let track_w = (track_r - track_l).max(10.0);
    let cy = rect.center().y;

    let mut lf = *low as f32 / 255.0;
    let mut hf = *high as f32 / 255.0;

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_l) / track_w).clamp(0.0, 1.0);
            if (t - lf).abs() <= (t - hf).abs() {
                lf = t.min(hf - 0.02);
                *low = (lf * 255.0).round().clamp(0.0, 253.0) as u8;
            } else {
                hf = t.max(lf + 0.02);
                *high = (hf * 255.0).round().clamp(2.0, 255.0) as u8;
            }
            changed = true;
        }
    }

    let p = ui.painter_at(rect);
    let lx = track_l + lf * track_w;
    let hx = track_l + hf * track_w;
    p.line_segment(
        [Pos2::new(track_l, cy), Pos2::new(track_r, cy)],
        Stroke::new(3.0_f32, Color32::from_rgb(24, 26, 32)),
    );
    p.line_segment(
        [Pos2::new(lx, cy), Pos2::new(hx, cy)],
        Stroke::new(3.0_f32, gold()),
    );
    p.circle_filled(Pos2::new(lx, cy), 4.8, Color32::from_rgb(232, 234, 240));
    p.circle_filled(Pos2::new(hx, cy), 4.8, Color32::from_rgb(232, 234, 240));
    changed
}

fn paint_segmented_db_bar(painter: &egui::Painter, rect: Rect, db: f32, min_db: f32) {
    painter.rect_filled(rect, 0.5, Color32::from_rgb(16, 18, 23));
    painter.rect_stroke(
        rect,
        0.5,
        Stroke::new(0.5_f32, Color32::from_rgb(44, 47, 56)),
        StrokeKind::Inside,
    );

    let level_frac = ((db - min_db) / (6.0 - min_db)).clamp(0.0, 1.0);
    let segments = 34;
    let seg_h = rect.height() / segments as f32;

    for i in 0..segments {
        let seg_frac = (i as f32 + 0.5) / segments as f32;
        if seg_frac > level_frac {
            break;
        }
        let seg_db = min_db + seg_frac * (6.0 - min_db);
        let col = if seg_db >= -3.0 {
            live_red()
        } else if seg_db >= -12.0 {
            gold()
        } else {
            live_green()
        };
        let y_bot = rect.bottom() - i as f32 * seg_h;
        let y_top = (y_bot - seg_h + 0.7).max(rect.top());
        let sr = Rect::from_min_max(
            Pos2::new(rect.left() + 0.4, y_top),
            Pos2::new(rect.right() - 0.4, y_bot - 0.25),
        );
        painter.rect_filled(sr, 0.0, col);
    }
}

pub fn format_timecode(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}
