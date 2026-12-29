use crate::app::WirecastApp;
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use wc_core::{ColorGradeConfig, ColorSpaceTransfer, ColorWheelParams, PowerWindowShape};
use wc_render::{PARADE_W, ScopeData, VEC_SIZE, WAVE_H, WAVE_W};

/// Compact Colour Grading & Live Real-Pixel Scopes embedded directly inside Shot Editor Inspector Tab 4
/// (fits cleanly inside the 318px-420px left Inspector panel when double-clicking any shot/layer).
pub fn draw_inspector_color_grading(app: &mut WirecastApp, ui: &mut Ui) {
    let on = app.doc.color_grade.enabled;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Colour Grading").size(13.0).strong().color(theme::gold()));
        if ui
            .add(
                egui::Button::new(
                    RichText::new(if on { "ON" } else { "Bypass" })
                        .size(10.0)
                        .color(if on { Color32::from_rgb(20, 22, 28) } else { theme::text_muted() }),
                )
                .fill(if on { theme::gold() } else { Color32::from_rgb(50, 54, 64) }),
            )
            .clicked()
        {
            app.doc.color_grade.enabled = !on;
        }
        if ui.small_button("Copy").clicked() {
            app.clipboard_grade = Some(app.doc.color_grade.clone());
            app.set_status("Copied Colour Grade", false);
        }
        if ui
            .add_enabled(app.clipboard_grade.is_some(), egui::Button::new("Paste").small())
            .clicked()
        {
            if let Some(g) = app.clipboard_grade.clone() {
                app.doc.color_grade = g;
            }
        }
        if ui.small_button("Export .cube").clicked() {
            app.cmd_export_grade_cube_lut();
        }
        if ui.small_button("Reset").clicked() {
            app.doc.color_grade = ColorGradeConfig::default();
        }
    });

    ui.horizontal(|ui| {
        ui.checkbox(&mut app.doc.color_grade.split_screen_enabled, "Before/After Wipe");
        if app.doc.color_grade.split_screen_enabled {
            ui.spacing_mut().slider_width = 90.0;
            ui.add(egui::Slider::new(&mut app.doc.color_grade.split_screen_pos, 0.05..=0.95).show_value(false));
        }
    });

    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("insp_color_space")
            .width(126.0)
            .selected_text(app.doc.color_grade.input_space.label())
            .show_ui(ui, |ui| {
                for &sp in ColorSpaceTransfer::all() {
                    if ui.selectable_value(&mut app.doc.color_grade.input_space, sp, sp.label()).clicked() {
                        app.doc.color_grade.enabled = true;
                    }
                }
            });
        egui::ComboBox::from_id_salt("insp_look_presets")
            .width(126.0)
            .selected_text("Look Presets...")
            .show_ui(ui, |ui| {
                if ui.button("Broadcast Neutral").clicked() {
                    app.doc.color_grade = ColorGradeConfig {
                        enabled: true,
                        contrast: 1.06,
                        saturation: 1.05,
                        ..Default::default()
                    };
                }
                if ui.button("Cinematic Teal & Orange").clicked() {
                    let mut g = ColorGradeConfig::default();
                    g.enabled = true;
                    g.contrast = 1.18;
                    g.saturation = 1.12;
                    g.lift = ColorWheelParams { tint_x: -0.22, tint_y: -0.05, luma: -0.04 };
                    g.gain = ColorWheelParams { tint_x: 0.24, tint_y: 0.08, luma: 0.04 };
                    app.doc.color_grade = g;
                }
                if ui.button("High-Contrast Sports").clicked() {
                    let mut g = ColorGradeConfig::default();
                    g.enabled = true;
                    g.contrast = 1.22;
                    g.vibrance = 0.35;
                    g.highlights = 0.12;
                    g.shadows = -0.08;
                    app.doc.color_grade = g;
                }
                if ui.button("Warm Documentary").clicked() {
                    let mut g = ColorGradeConfig::default();
                    g.enabled = true;
                    g.temperature = 0.24;
                    g.contrast = 1.10;
                    g.shadows = 0.10;
                    app.doc.color_grade = g;
                }
            });
    });

    // 4-Way Colour Wheels arranged cleanly in a 2x2 grid for Inspector width
    egui::CollapsingHeader::new("4-Way Colour Wheels (Lift · Gamma · Gain · Offset)")
        .default_open(true)
        .show(ui, |ui| {
            let mut touched = false;
            ui.horizontal(|ui| {
                if draw_color_wheel(ui, "Lift (Shadows)", &mut app.doc.color_grade.lift, "iw_lift") {
                    touched = true;
                }
                ui.add_space(12.0);
                if draw_color_wheel(ui, "Gamma (Mid)", &mut app.doc.color_grade.gamma, "iw_gamma") {
                    touched = true;
                }
            });
            ui.horizontal(|ui| {
                if draw_color_wheel(ui, "Gain (High)", &mut app.doc.color_grade.gain, "iw_gain") {
                    touched = true;
                }
                ui.add_space(12.0);
                if draw_color_wheel(ui, "Offset (All)", &mut app.doc.color_grade.offset, "iw_offset") {
                    touched = true;
                }
            });
            if touched {
                app.doc.color_grade.enabled = true;
            }
        });

    egui::CollapsingHeader::new("Primary Tone & Balance")
        .default_open(true)
        .show(ui, |ui| {
            let g = &mut app.doc.color_grade;
            let mut touched = false;
            ui.spacing_mut().slider_width = 148.0;
            for (lbl, val, range) in [
                ("Exposure (EV)", &mut g.exposure_ev, -3.0..=3.0),
                ("Contrast", &mut g.contrast, 0.25..=2.2),
                ("Highlights", &mut g.highlights, -1.0..=1.0),
                ("Shadows", &mut g.shadows, -1.0..=1.0),
                ("Whites", &mut g.whites, -1.0..=1.0),
                ("Blacks", &mut g.blacks, -1.0..=1.0),
                ("Temperature", &mut g.temperature, -1.0..=1.0),
                ("Tint", &mut g.tint, -1.0..=1.0),
                ("Saturation", &mut g.saturation, 0.0..=2.2),
                ("Vibrance", &mut g.vibrance, -1.0..=1.0),
            ] {
                if ui.add(egui::Slider::new(val, range).text(lbl)).changed() {
                    touched = true;
                }
            }
            if touched {
                g.enabled = true;
            }
        });

    egui::CollapsingHeader::new("Curves, LUTs (.cube) & Secondary (HSL / Mask)")
        .default_open(false)
        .show(ui, |ui| {
            draw_curves_luts_secondary(app, ui);
        });

    egui::CollapsingHeader::new("Live Scopes (Waveform · Parade · Vectorscope · Hist)")
        .default_open(true)
        .show(ui, |ui| {
            draw_live_scopes_panel(app, ui, 195.0);
        });
}

/// Complete Professional Colour Grading & Live Video Scopes Workspace (`Color`)
#[allow(dead_code)]
pub fn draw_color_grading_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    let avail_h = (ui.available_height() - 2.0).max(180.0);

    // Top Grading Bar: Bypass, Split-Screen Before/After, Input Space, Copy/Paste, Presets, Export .cube
    draw_grading_toolbar(app, ui);

    let body_h = (avail_h - 36.0).max(140.0);
    let scopes_w = 290.0;
    let wheels_w = 340.0;
    let center_w = (ui.available_width() - scopes_w - wheels_w - 22.0).max(240.0);

    ui.horizontal_top(|ui| {
        // 1. LEFT: 4 Interactive Colour Wheels + Basic Primary Sliders
        ui.vertical(|ui| {
            ui.set_width(wheels_w);
            egui::ScrollArea::vertical()
                .id_salt("color_wheels_scroll")
                .max_height(body_h)
                .show(ui, |ui| {
                    draw_wheels_and_primary(app, ui);
                });
        });

        ui.separator();

        // 2. CENTER: Curves / LUTs / Secondary (HSL Qualifier + Power Window)
        ui.vertical(|ui| {
            ui.set_width(center_w);
            egui::ScrollArea::vertical()
                .id_salt("color_center_scroll")
                .max_height(body_h)
                .show(ui, |ui| {
                    draw_curves_luts_secondary(app, ui);
                });
        });

        ui.separator();

        // 3. RIGHT: Live Real-Pixel Scopes (Waveform / RGB Parade / Vectorscope / Histogram)
        ui.vertical(|ui| {
            ui.set_width(scopes_w);
            draw_live_scopes_panel(app, ui, body_h);
        });
    });
}

#[allow(dead_code)]
fn draw_grading_toolbar(app: &mut WirecastApp, ui: &mut Ui) {
    egui::Frame::NONE
        .fill(Color32::from_rgb(35, 38, 46))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 26, 32)))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                ui.label(
                    RichText::new("COLOUR GRADING")
                        .font(theme::bold_font(11.0))
                        .color(theme::gold()),
                );

                let on = app.doc.color_grade.enabled;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if on { "Grade: ON" } else { "Grade: Bypass" })
                                .size(10.5)
                                .color(if on {
                                    Color32::from_rgb(20, 22, 28)
                                } else {
                                    theme::text_muted()
                                }),
                        )
                        .fill(if on {
                            theme::gold()
                        } else {
                            Color32::from_rgb(50, 54, 64)
                        }),
                    )
                    .clicked()
                {
                    app.doc.color_grade.enabled = !on;
                }

                ui.separator();

                // Before / After Split-Screen Wipe
                ui.checkbox(
                    &mut app.doc.color_grade.split_screen_enabled,
                    RichText::new("Before/After Wipe").size(10.5),
                );
                if app.doc.color_grade.split_screen_enabled {
                    ui.spacing_mut().slider_width = 76.0;
                    ui.add(
                        egui::Slider::new(&mut app.doc.color_grade.split_screen_pos, 0.05..=0.95)
                            .show_value(false),
                    );
                }

                ui.separator();

                // Input Colour Space
                egui::ComboBox::from_id_salt("color_input_space")
                    .width(122.0)
                    .selected_text(app.doc.color_grade.input_space.label())
                    .show_ui(ui, |ui| {
                        for &sp in ColorSpaceTransfer::all() {
                            if ui
                                .selectable_value(&mut app.doc.color_grade.input_space, sp, sp.label())
                                .clicked()
                            {
                                app.doc.color_grade.enabled = true;
                            }
                        }
                    });

                // Quick Broadcast Look Presets
                egui::ComboBox::from_id_salt("color_look_presets")
                    .width(116.0)
                    .selected_text("Look Presets...")
                    .show_ui(ui, |ui| {
                        if ui.button("Broadcast Neutral").clicked() {
                            app.doc.color_grade = ColorGradeConfig {
                                enabled: true,
                                contrast: 1.06,
                                saturation: 1.05,
                                ..Default::default()
                            };
                        }
                        if ui.button("Cinematic Teal & Orange").clicked() {
                            let mut g = ColorGradeConfig::default();
                            g.enabled = true;
                            g.contrast = 1.18;
                            g.saturation = 1.12;
                            g.lift = ColorWheelParams { tint_x: -0.22, tint_y: -0.05, luma: -0.04 };
                            g.gain = ColorWheelParams { tint_x: 0.24, tint_y: 0.08, luma: 0.04 };
                            app.doc.color_grade = g;
                        }
                        if ui.button("High-Contrast Sports").clicked() {
                            let mut g = ColorGradeConfig::default();
                            g.enabled = true;
                            g.contrast = 1.22;
                            g.vibrance = 0.35;
                            g.highlights = 0.12;
                            g.shadows = -0.08;
                            app.doc.color_grade = g;
                        }
                        if ui.button("Warm Documentary").clicked() {
                            let mut g = ColorGradeConfig::default();
                            g.enabled = true;
                            g.temperature = 0.24;
                            g.contrast = 1.10;
                            g.shadows = 0.10;
                            app.doc.color_grade = g;
                        }
                    });

                if ui.small_button("Copy").clicked() {
                    app.clipboard_grade = Some(app.doc.color_grade.clone());
                    app.set_status("Copied Colour Grade to clipboard", false);
                }
                if ui
                    .add_enabled(app.clipboard_grade.is_some(), egui::Button::new("Paste").small())
                    .clicked()
                {
                    if let Some(g) = app.clipboard_grade.clone() {
                        app.doc.color_grade = g;
                        app.set_status("Pasted Colour Grade", false);
                    }
                }
                if ui
                    .small_button("Export .cube...")
                    .on_hover_text("Bake current grade to a 3D Adobe .cube LUT file")
                    .clicked()
                {
                    app.cmd_export_grade_cube_lut();
                }
                if ui.small_button("Reset").clicked() {
                    app.doc.color_grade = ColorGradeConfig::default();
                }
            });
        });
}

#[allow(dead_code)]
fn draw_wheels_and_primary(app: &mut WirecastApp, ui: &mut Ui) {
    let g = &mut app.doc.color_grade;
    let mut touched = false;

    ui.label(
        RichText::new("4-WAY COLOUR WHEELS (LIFT · GAMMA · GAIN · OFFSET)")
            .size(10.0)
            .strong()
            .color(theme::gold()),
    );

    ui.horizontal(|ui| {
        if draw_color_wheel(ui, "Lift (Shadows)", &mut g.lift, "w_lift") {
            touched = true;
        }
        if draw_color_wheel(ui, "Gamma (Mid)", &mut g.gamma, "w_gamma") {
            touched = true;
        }
        if draw_color_wheel(ui, "Gain (High)", &mut g.gain, "w_gain") {
            touched = true;
        }
        if draw_color_wheel(ui, "Offset (All)", &mut g.offset, "w_offset") {
            touched = true;
        }
    });

    ui.separator();
    ui.label(
        RichText::new("BASIC PRIMARY CORRECTION")
            .size(10.0)
            .strong()
            .color(theme::gold()),
    );
    ui.spacing_mut().slider_width = 160.0;

    for (lbl, val, range) in [
        ("Exposure (EV)", &mut g.exposure_ev, -3.0..=3.0),
        ("Contrast", &mut g.contrast, 0.25..=2.2),
        ("Brightness", &mut g.brightness, -0.5..=0.5),
        ("Highlights", &mut g.highlights, -1.0..=1.0),
        ("Shadows", &mut g.shadows, -1.0..=1.0),
        ("Whites", &mut g.whites, -1.0..=1.0),
        ("Blacks", &mut g.blacks, -1.0..=1.0),
        ("Temperature", &mut g.temperature, -1.0..=1.0),
        ("Tint", &mut g.tint, -1.0..=1.0),
        ("Saturation", &mut g.saturation, 0.0..=2.2),
        ("Vibrance", &mut g.vibrance, -1.0..=1.0),
    ] {
        if ui.add(egui::Slider::new(val, range).text(lbl)).changed() {
            touched = true;
        }
    }

    if touched {
        g.enabled = true;
    }
}

fn draw_color_wheel(ui: &mut Ui, label: &str, wheel: &mut ColorWheelParams, id: &str) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.set_width(76.0);
        ui.label(RichText::new(label).size(9.0).color(theme::text_muted()));
        let size = 66.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        let c = rect.center();
        let rad = size * 0.45;

        // Dark wheel well + subtle 6-sector hue ring
        p.circle_filled(c, rad, Color32::from_rgb(24, 26, 33));
        let ring_cols = [
            Color32::from_rgb(210, 62, 62),
            Color32::from_rgb(210, 195, 58),
            Color32::from_rgb(62, 195, 86),
            Color32::from_rgb(58, 195, 205),
            Color32::from_rgb(72, 108, 224),
            Color32::from_rgb(196, 68, 205),
        ];
        for (i, &col) in ring_cols.iter().enumerate() {
            let a0 = (i as f32) * std::f32::consts::TAU / 6.0;
            let a1 = ((i + 1) as f32) * std::f32::consts::TAU / 6.0;
            let p0 = c + Vec2::new(a0.cos() * rad, -a0.sin() * rad);
            let p1 = c + Vec2::new(a1.cos() * rad, -a1.sin() * rad);
            p.line_segment([p0, p1], Stroke::new(2.2_f32, col));
        }

        // Crosshair axes
        p.line_segment(
            [Pos2::new(c.x - rad + 4.0, c.y), Pos2::new(c.x + rad - 4.0, c.y)],
            Stroke::new(0.6_f32, Color32::from_rgb(58, 62, 74)),
        );
        p.line_segment(
            [Pos2::new(c.x, c.y - rad + 4.0), Pos2::new(c.x, c.y + rad - 4.0)],
            Stroke::new(0.6_f32, Color32::from_rgb(58, 62, 74)),
        );

        if resp.double_clicked() {
            *wheel = ColorWheelParams::default();
            changed = true;
        } else if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let mut dx = (pos.x - c.x) / rad;
                let mut dy = -(pos.y - c.y) / rad;
                let len = (dx * dx + dy * dy).sqrt();
                if len > 1.0 {
                    dx /= len;
                    dy /= len;
                }
                wheel.tint_x = dx;
                wheel.tint_y = dy;
                changed = true;
            }
        }

        // Draggable puck
        let puck = Pos2::new(c.x + wheel.tint_x * rad, c.y - wheel.tint_y * rad);
        p.circle_filled(puck, 4.2, theme::gold());
        p.circle_stroke(puck, 4.2, Stroke::new(1.0_f32, Color32::WHITE));

        // Luma wheel slider below circle
        ui.push_id(id, |ui| {
            ui.spacing_mut().slider_width = 62.0;
            if ui
                .add(egui::Slider::new(&mut wheel.luma, -1.0..=1.0).show_value(false))
                .on_hover_text(format!("Luma: {:+.2} (double-click wheel to reset)", wheel.luma))
                .changed()
            {
                changed = true;
            }
        });
    });
    changed
}

fn draw_curves_luts_secondary(app: &mut WirecastApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        for (idx, lbl) in [(0usize, "Curves"), (1, "LUTs (.cube)"), (2, "Secondary (HSL & Mask)")] {
            let active = app.color_sub_tab == idx;
            if ui.selectable_label(active, RichText::new(lbl).strong()).clicked() {
                app.color_sub_tab = idx;
            }
        }
    });
    ui.separator();

    let mut touched = false;
    match app.color_sub_tab {
        0 => {
            // Curves Tab: Master / R / G / B draggable spline + Hue-vs-Sat / Hue-vs-Hue
            ui.horizontal(|ui| {
                for (i, lbl) in [(0usize, "Master"), (1, "Red"), (2, "Green"), (3, "Blue")] {
                    if ui.selectable_label(app.color_curve_channel == i, lbl).clicked() {
                        app.color_curve_channel = i;
                    }
                }
                if ui.small_button("Reset Curves").clicked() {
                    app.doc.color_grade.curves = wc_core::ColorCurves::default();
                }
            });

            let (pts, col) = match app.color_curve_channel {
                1 => (&mut app.doc.color_grade.curves.red, Color32::from_rgb(235, 76, 76)),
                2 => (&mut app.doc.color_grade.curves.green, Color32::from_rgb(82, 212, 96)),
                3 => (&mut app.doc.color_grade.curves.blue, Color32::from_rgb(86, 152, 244)),
                _ => (&mut app.doc.color_grade.curves.master, Color32::WHITE),
            };
            let w = ui.available_width().clamp(180.0, 300.0);
            let h = 112.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 3.0, Color32::from_rgb(20, 22, 28));
            p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, Color32::from_rgb(60, 64, 76)), StrokeKind::Inside);
            // Reference diagonal
            p.line_segment(
                [rect.left_bottom(), rect.right_top()],
                Stroke::new(0.8_f32, Color32::from_rgb(56, 60, 72)),
            );

            let screen_pts: Vec<Pos2> = pts
                .iter()
                .map(|pt| {
                    Pos2::new(
                        rect.left() + pt.x * rect.width(),
                        rect.bottom() - pt.y * rect.height(),
                    )
                })
                .collect();
            p.add(egui::Shape::line(screen_pts, Stroke::new(1.8_f32, col)));

            for (pi, pt) in pts.iter_mut().enumerate() {
                let cx = rect.left() + pt.x * rect.width();
                let cy = rect.bottom() - pt.y * rect.height();
                let hr = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(14.0));
                let r = ui.interact(hr, ui.id().with(("curve_pt", app.color_curve_channel, pi)), Sense::drag());
                if r.dragged() {
                    if let Some(pos) = r.interact_pointer_pos() {
                        pt.y = ((rect.bottom() - pos.y) / rect.height()).clamp(0.0, 1.0);
                        touched = true;
                    }
                }
                p.circle_filled(Pos2::new(cx, cy), 4.5, col);
                p.circle_stroke(Pos2::new(cx, cy), 4.5, Stroke::new(1.0_f32, Color32::BLACK));
            }

            ui.add_space(4.0);
            ui.label(RichText::new("Hue vs Saturation (R / Y / G / C / B / M)").size(10.0).color(theme::text_muted()));
            ui.spacing_mut().slider_width = 72.0;
            ui.horizontal_wrapped(|ui| {
                for (i, lbl) in ["R", "Y", "G", "C", "B", "M"].iter().enumerate() {
                    if ui
                        .add(egui::Slider::new(&mut app.doc.color_grade.curves.hue_vs_sat[i], 0.0..=2.0).text(*lbl))
                        .changed()
                    {
                        touched = true;
                    }
                }
            });
        }
        1 => {
            // Technical Conversion LUT vs Creative Look LUT
            ui.label(RichText::new("Technical Conversion LUT (Input Transform)").strong().size(10.5).color(theme::gold()));
            ui.horizontal(|ui| {
                let lbl = if app.doc.color_grade.tech_lut_path.is_empty() {
                    "(None)".to_string()
                } else {
                    std::path::Path::new(&app.doc.color_grade.tech_lut_path)
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| app.doc.color_grade.tech_lut_path.clone())
                };
                ui.label(RichText::new(lbl).monospace().size(10.0));
                if ui.small_button("Load .cube...").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("3D LUT", &["cube"]).pick_file() {
                        app.doc.color_grade.tech_lut_path = f.to_string_lossy().to_string();
                        touched = true;
                    }
                }
                if !app.doc.color_grade.tech_lut_path.is_empty() && ui.small_button("Clear").clicked() {
                    app.doc.color_grade.tech_lut_path.clear();
                }
            });
            if ui
                .add(egui::Slider::new(&mut app.doc.color_grade.tech_lut_intensity, 0.0..=1.0).text("Intensity"))
                .changed()
            {
                touched = true;
            }

            ui.separator();
            ui.label(RichText::new("Creative Look LUT (Artistic Grade)").strong().size(10.5).color(theme::gold()));
            ui.horizontal(|ui| {
                let lbl = if app.doc.color_grade.creative_lut_path.is_empty() {
                    "(None)".to_string()
                } else {
                    std::path::Path::new(&app.doc.color_grade.creative_lut_path)
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| app.doc.color_grade.creative_lut_path.clone())
                };
                ui.label(RichText::new(lbl).monospace().size(10.0));
                if ui.small_button("Load .cube...").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("3D LUT", &["cube"]).pick_file() {
                        app.doc.color_grade.creative_lut_path = f.to_string_lossy().to_string();
                        touched = true;
                    }
                }
                if !app.doc.color_grade.creative_lut_path.is_empty() && ui.small_button("Clear").clicked() {
                    app.doc.color_grade.creative_lut_path.clear();
                }
            });
            if ui
                .add(egui::Slider::new(&mut app.doc.color_grade.creative_lut_intensity, 0.0..=1.0).text("Intensity"))
                .changed()
            {
                touched = true;
            }
        }
        _ => {
            // Secondary Grading: HSL Qualifier & Power Window
            let q = &mut app.doc.color_grade.qualifier;
            ui.horizontal(|ui| {
                if ui.checkbox(&mut q.enabled, RichText::new("HSL Qualifier").strong()).changed() {
                    touched = true;
                }
                ui.checkbox(&mut q.highlight_matte, "Show Matte");
                ui.checkbox(&mut q.invert, "Invert");
                if ui.small_button("Skin Tone").clicked() {
                    q.enabled = true;
                    q.hue_center_deg = 24.0;
                    q.hue_width_deg = 36.0;
                    q.sat_min = 0.12;
                    q.sat_max = 0.80;
                    touched = true;
                }
            });
            ui.spacing_mut().slider_width = 130.0;
            if q.enabled {
                ui.add(egui::Slider::new(&mut q.hue_center_deg, 0.0..=360.0).suffix("°").text("Hue Center"));
                ui.add(egui::Slider::new(&mut q.hue_width_deg, 5.0..=180.0).suffix("°").text("Hue Width"));
                ui.add(egui::Slider::new(&mut q.sec_exposure_ev, -2.5..=2.5).text("Sec Exposure"));
                ui.add(egui::Slider::new(&mut q.sec_saturation, 0.0..=2.0).text("Sec Sat"));
                ui.add(egui::Slider::new(&mut q.sec_hue_shift_deg, -90.0..=90.0).suffix("°").text("Sec Hue"));
                ui.add(egui::Slider::new(&mut q.sec_temperature, -1.0..=1.0).text("Sec Temp"));
            }

            ui.separator();
            let pw = &mut app.doc.color_grade.power_window;
            ui.horizontal(|ui| {
                if ui.checkbox(&mut pw.enabled, RichText::new("Power Window Mask").strong()).changed() {
                    touched = true;
                }
                ui.selectable_value(&mut pw.shape, PowerWindowShape::Circle, "Circle");
                ui.selectable_value(&mut pw.shape, PowerWindowShape::Rectangle, "Rect");
                ui.checkbox(&mut pw.invert, "Invert");
            });
            if pw.enabled {
                ui.add(egui::Slider::new(&mut pw.center_x, 0.0..=1.0).text("Center X"));
                ui.add(egui::Slider::new(&mut pw.center_y, 0.0..=1.0).text("Center Y"));
                ui.add(egui::Slider::new(&mut pw.radius_x, 0.05..=0.95).text("Radius X"));
                ui.add(egui::Slider::new(&mut pw.radius_y, 0.05..=0.95).text("Radius Y"));
                ui.add(egui::Slider::new(&mut pw.feather, 0.01..=0.5).text("Feather"));
            }
        }
    }

    if touched {
        app.doc.color_grade.enabled = true;
    }
}

/// Real-Pixel Broadcast Scopes Panel (Waveform, RGB Parade, Vectorscope, Histogram)
fn draw_live_scopes_panel(app: &mut WirecastApp, ui: &mut Ui, body_h: f32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("LIVE SCOPES")
                .font(theme::bold_font(10.5))
                .color(theme::gold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let src_lbl = if app.color_scope_source_preview {
                "Preview"
            } else {
                "Program"
            };
            if ui.small_button(src_lbl).on_hover_text("Toggle Program vs Preview scope source").clicked() {
                app.color_scope_source_preview = !app.color_scope_source_preview;
            }
        });
    });

    ui.horizontal(|ui| {
        for (i, lbl) in [(0usize, "Waveform"), (1, "Parade"), (2, "Vector"), (3, "Hist")] {
            if ui.selectable_label(app.color_scope_mode == i, RichText::new(lbl).size(10.0)).clicked() {
                app.color_scope_mode = i;
            }
        }
    });

    let (cw, ch) = app.compositor.dimensions();
    let rgba = if app.color_scope_source_preview {
        &app.compositor.preview_rgba
    } else {
        &app.compositor.program_rgba
    };
    let scopes = ScopeData::compute_from_rgba(rgba, cw, ch);
    let scope_h = (body_h - 54.0).clamp(110.0, 210.0);

    match app.color_scope_mode {
        0 => paint_waveform(ui, &scopes, 282.0, scope_h),
        1 => paint_rgb_parade(ui, &scopes, 282.0, scope_h),
        2 => paint_vectorscope(ui, &scopes, 282.0, scope_h),
        _ => paint_histogram(ui, &scopes, 282.0, scope_h),
    }
}

fn paint_waveform(ui: &mut Ui, scopes: &ScopeData, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(14, 16, 20));
    p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)), StrokeKind::Inside);

    for &(ire, frac) in &[("100", 0.0), ("50", 0.5), ("0", 1.0)] {
        let y = rect.top() + frac * rect.height();
        p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(0.6_f32, Color32::from_rgb(44, 48, 58)));
        p.text(Pos2::new(rect.left() + 3.0, y), egui::Align2::LEFT_CENTER, ire, egui::FontId::monospace(8.0), Color32::from_rgb(110, 114, 128));
    }

    let cw = rect.width() / WAVE_W as f32;
    let ch = rect.height() / WAVE_H as f32;
    let max_v = (scopes.waveform_max as f32).max(1.0);
    for y in 0..WAVE_H {
        for x in 0..WAVE_W {
            let v = scopes.waveform[y * WAVE_W + x];
            if v == 0 {
                continue;
            }
            let intensity = ((v as f32 / max_v).sqrt() * 255.0).clamp(45.0, 255.0) as u8;
            let cell = Rect::from_min_size(
                Pos2::new(rect.left() + x as f32 * cw, rect.top() + y as f32 * ch),
                Vec2::new(cw.max(1.5), ch.max(1.5)),
            );
            p.rect_filled(cell, 0.0, Color32::from_rgba_unmultiplied(110, 235, 165, intensity));
        }
    }
}

fn paint_rgb_parade(ui: &mut Ui, scopes: &ScopeData, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(14, 16, 20));
    p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)), StrokeKind::Inside);

    let third = rect.width() / 3.0;
    let cw = third / PARADE_W as f32;
    let ch = rect.height() / WAVE_H as f32;
    let max_v = (scopes.parade_max as f32).max(1.0);

    for (ci, (grid, col)) in [
        (&scopes.parade_r, (245u8, 68u8, 68u8)),
        (&scopes.parade_g, (76, 230, 96)),
        (&scopes.parade_b, (76, 148, 255)),
    ]
    .iter()
    .enumerate()
    {
        let ox = rect.left() + ci as f32 * third;
        for y in 0..WAVE_H {
            for x in 0..PARADE_W {
                let v = grid[y * PARADE_W + x];
                if v == 0 {
                    continue;
                }
                let alpha = ((v as f32 / max_v).sqrt() * 255.0).clamp(50.0, 255.0) as u8;
                let cell = Rect::from_min_size(
                    Pos2::new(ox + x as f32 * cw, rect.top() + y as f32 * ch),
                    Vec2::new(cw.max(1.5), ch.max(1.5)),
                );
                p.rect_filled(cell, 0.0, Color32::from_rgba_unmultiplied(col.0, col.1, col.2, alpha));
            }
        }
    }
}

fn paint_vectorscope(ui: &mut Ui, scopes: &ScopeData, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(14, 16, 20));
    p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)), StrokeKind::Inside);

    let side = w.min(h) - 10.0;
    let sq = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let c = sq.center();
    let rad = side * 0.48;

    // Circular graticule + broadcast Skin-Tone I-Line (~123° in Cb/Cr plane)
    p.circle_stroke(c, rad, Stroke::new(0.8_f32, Color32::from_rgb(54, 58, 70)));
    p.circle_stroke(c, rad * 0.5, Stroke::new(0.6_f32, Color32::from_rgb(38, 42, 52)));
    let i_ang = 123.0_f32.to_radians();
    p.line_segment(
        [c, c + Vec2::new(i_ang.cos() * rad, -i_ang.sin() * rad)],
        Stroke::new(1.0_f32, Color32::from_rgb(220, 152, 92)),
    );

    let cw = sq.width() / VEC_SIZE as f32;
    let ch = sq.height() / VEC_SIZE as f32;
    let max_v = (scopes.vectorscope_max as f32).max(1.0);
    for y in 0..VEC_SIZE {
        for x in 0..VEC_SIZE {
            let v = scopes.vectorscope[y * VEC_SIZE + x];
            if v == 0 {
                continue;
            }
            let a = ((v as f32 / max_v).sqrt() * 255.0).clamp(55.0, 255.0) as u8;
            let cell = Rect::from_min_size(
                Pos2::new(sq.left() + x as f32 * cw, sq.top() + y as f32 * ch),
                Vec2::new(cw.max(1.6), ch.max(1.6)),
            );
            p.rect_filled(cell, 0.0, Color32::from_rgba_unmultiplied(110, 232, 212, a));
        }
    }
}

fn paint_histogram(ui: &mut Ui, scopes: &ScopeData, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, Color32::from_rgb(14, 16, 20));
    p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)), StrokeKind::Inside);

    let max_v = (scopes.hist_max as f32).max(1.0);
    for (bins, col) in [
        (&scopes.hist_y, Color32::from_rgba_unmultiplied(210, 214, 224, 120)),
        (&scopes.hist_r, Color32::from_rgba_unmultiplied(238, 72, 72, 180)),
        (&scopes.hist_g, Color32::from_rgba_unmultiplied(78, 220, 98, 180)),
        (&scopes.hist_b, Color32::from_rgba_unmultiplied(82, 152, 248, 180)),
    ] {
        let pts: Vec<Pos2> = (0..256)
            .step_by(2)
            .map(|i| {
                let x = rect.left() + (i as f32 / 255.0) * rect.width();
                let frac = (bins[i] as f32 / max_v).sqrt().clamp(0.0, 1.0);
                let y = rect.bottom() - frac * (rect.height() - 6.0);
                Pos2::new(x, y)
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.3_f32, col)));
    }
}
