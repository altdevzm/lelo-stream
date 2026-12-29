use crate::app::{DialogKind, WirecastApp};
use crate::icons;
use crate::theme;
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, Ui, Vec2};
use wc_core::{
    AudioChannelSelection, BorderAlign, ChromaDisplayMode, ChromaKeyConfig,
    ClockMode, ColorSpaceMode, DeinterlaceMode, FillMode, InspectorTab, LumaKeyConfig, MatteShape,
    MotionDirection, SolidFillKind, SourceSpec, TextJustify, TextSourceMode, TextVAlign,
    VideoFilter,
};

/// Wirecast 16.5.6 Left Shot Editor Inspector (`vam_preview_edit_panel`, bg: #373A43, width: 350px)
/// Exact 6 vector icon tabs (`54x43` each, `#26282B` off / `#DF9B08`+`#FCDB7A` gold bevel on) + inline `«` chevron
pub fn draw_inspector_panel(app: &mut WirecastApp, ui: &mut Ui) {
    let bar_w = ui.available_width();
    let chevron_w = 22.0;
    let tab_w = ((bar_w - chevron_w) / 6.0).max(40.0);
    egui::Frame::NONE
        .fill(Color32::from_rgb(38, 40, 43)) // Exact #26282B from InspectorShot.svg
        .inner_margin(egui::Margin::same(0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let tabs = [
                    (InspectorTab::ShotLayers, "Shot Layers"),
                    (InspectorTab::VideoProperties, "Shot Layer Properties"),
                    (InspectorTab::AudioProperties, "Audio Properties"),
                    (InspectorTab::VideoFilters, "Video Filters & Chroma Key"),
                    (InspectorTab::Motion, "Smooth Transition Properties"),
                    (InspectorTab::SourceProperties, "Source Properties"),
                ];
                for (tab, tip) in tabs {
                    let active = app.inspector_tab == tab;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_w, 40.0), Sense::click());
                    let p = ui.painter_at(rect);
                    if active {
                        theme::paint_vertical_gradient_rect(&p, rect, theme::gold_top(), theme::gold_bottom());
                        p.line_segment(
                            [rect.left_top() + Vec2::new(0.0, 0.8), rect.right_top() + Vec2::new(0.0, 0.8)],
                            Stroke::new(1.2_f32, theme::gold_highlight()),
                        );
                    } else if resp.hovered() {
                        p.rect_filled(rect, 0.0, Color32::from_rgb(54, 57, 65));
                    }
                    // Subtle vertical hairline separator between tabs
                    p.line_segment(
                        [rect.right_top(), rect.right_bottom()],
                        Stroke::new(0.8_f32, Color32::from_rgb(28, 30, 35)),
                    );
                    let icon_col = if active {
                        Color32::from_rgb(28, 30, 36)
                    } else if resp.hovered() {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(164, 168, 180)
                    };
                    let c = rect.center();
                    match tab {
                        InspectorTab::ShotLayers => icons::paint_tab_layers(&p, c, icon_col),
                        InspectorTab::VideoProperties => icons::paint_tab_sliders(&p, c, icon_col),
                        InspectorTab::AudioProperties => icons::paint_tab_audio(&p, c, icon_col),
                        InspectorTab::VideoFilters => icons::paint_tab_chroma(&p, c, icon_col),
                        InspectorTab::Motion => icons::paint_tab_motion(&p, c, icon_col),
                        InspectorTab::SourceProperties => icons::paint_tab_source(&p, c, icon_col),
                    }
                    if resp.on_hover_text(tip).clicked() {
                        app.inspector_tab = tab;
                    }
                }

                // Inline `«` collapse chevron (`preview_edit_panel_splitter.svg`)
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(chevron_w, 40.0), Sense::click());
                let p = ui.painter_at(cr);
                if cresp.hovered() {
                    p.rect_filled(cr, 0.0, Color32::from_rgb(54, 57, 65));
                }
                p.text(
                    cr.center(),
                    Align2::CENTER_CENTER,
                    "«",
                    FontId::proportional(15.0),
                    if cresp.hovered() {
                        theme::gold()
                    } else {
                        Color32::from_rgb(223, 224, 230)
                    },
                );
                if cresp.on_hover_text("Collapse Shot Editor (Ctrl+E)").clicked() {
                    app.inspector_open = false;
                }
            });
        });

    egui::Frame::NONE
        .fill(theme::inspector_bg())
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let Some(shot_id) = app.selected_shot_id else {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(
                        RichText::new("No Shot Selected")
                            .size(13.5)
                            .color(theme::text_muted()),
                    );
                    ui.label(
                        RichText::new("Click any shot in Main Layers 1–5 to edit.")
                            .size(11.0)
                            .color(theme::text_muted()),
                    );
                });
                return;
            };

            let locked = app.doc.lock_shot_edit;

            egui::ScrollArea::vertical()
                .id_salt("inspector_scroll")
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    ui.add_enabled_ui(!locked, |ui| {
                        match app.inspector_tab {
                            InspectorTab::ShotLayers => draw_shot_layers_tab(app, ui, shot_id),
                            InspectorTab::VideoProperties => draw_video_properties_tab(app, ui, shot_id),
                            InspectorTab::AudioProperties => draw_audio_properties_tab(app, ui, shot_id),
                            InspectorTab::VideoFilters => draw_video_filters_tab(app, ui, shot_id),
                            InspectorTab::Motion => draw_motion_tab(app, ui, shot_id),
                            InspectorTab::SourceProperties => draw_source_properties_tab(app, ui, shot_id),
                        }
                    });
                });
        });
}

fn draw_shot_layers_tab(app: &mut WirecastApp, ui: &mut Ui, shot_id: uuid::Uuid) {
    ui.label(RichText::new("Shot Layers").size(14.0).strong());
    ui.add_space(4.0);

    let mut add_layer_requested = false;
    let mut remove_idx: Option<usize> = None;
    let mut move_up_idx: Option<usize> = None;
    let mut move_down_idx: Option<usize> = None;
    let mut selected_idx = app.selected_layer_index;

    if let Some((_, shot)) = app.doc.find_shot_mut(shot_id) {
        ui.horizontal(|ui| {
            ui.label("Shot Name:");
            ui.text_edit_singleline(&mut shot.name);
        });
        ui.add_space(4.0);

        // Action bar: + | - | Up | Down (matching wirecast.xml footer_btn_layer_*)
        ui.horizontal(|ui| {
            if ui
                .button(" + Add Layer ")
                .on_hover_text("Add a source layer to this shot")
                .clicked()
            {
                add_layer_requested = true;
            }
            if ui
                .add_enabled(shot.layers.len() > 1, egui::Button::new(" - "))
                .on_hover_text("Remove selected layer")
                .clicked()
            {
                remove_idx = Some(selected_idx.min(shot.layers.len().saturating_sub(1)));
            }
            if ui
                .add_enabled(selected_idx > 0, egui::Button::new(" Up "))
                .on_hover_text("Move layer up (towards front)")
                .clicked()
            {
                move_up_idx = Some(selected_idx);
            }
            if ui
                .add_enabled(
                    selected_idx + 1 < shot.layers.len(),
                    egui::Button::new(" Dn "),
                )
                .on_hover_text("Move layer down (towards back)")
                .clicked()
            {
                move_down_idx = Some(selected_idx);
            }
        });

        ui.add_space(6.0);

        // Apply Shot Template dropdown
        ui.horizontal(|ui| {
            ui.label("Template:");
            egui::ComboBox::from_id_salt("shot_tpl_apply")
                .selected_text("Apply Layout Template...")
                .show_ui(ui, |ui| {
                    for tpl in wc_core::default_shot_templates() {
                        if ui.button(&tpl.name).clicked() {
                            for (i, slot) in tpl.slots.iter().enumerate() {
                                if let Some(layer) = shot.layers.get_mut(i) {
                                    layer.video.pos_x = slot.pos_x;
                                    layer.video.pos_y = slot.pos_y;
                                    layer.video.scale_x = slot.scale_x;
                                    layer.video.scale_y = slot.scale_y;
                                    layer.video.uniform_scale = 1.0;
                                    layer.video.rot_y = slot.rot_y;
                                }
                            }
                        }
                    }
                });
        });

        ui.separator();

        // Layer stack list
        for (idx, layer) in shot.layers.iter_mut().enumerate() {
            let is_sel = idx == selected_idx;
            let fill = if is_sel {
                theme::selection_blue()
            } else {
                theme::textfield_bg()
            };
            egui::Frame::NONE
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, theme::border_color()))
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(6, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let eye = if layer.visible { "👁" } else { "⊘" };
                        if ui
                            .small_button(eye)
                            .on_hover_text("Toggle layer visibility")
                            .clicked()
                        {
                            layer.visible = !layer.visible;
                        }
                        if ui
                            .selectable_label(
                                is_sel,
                                RichText::new(format!(
                                    "{}  [{}]",
                                    layer.name,
                                    layer.source.category_name()
                                ))
                                .color(Color32::WHITE),
                            )
                            .clicked()
                        {
                            selected_idx = idx;
                        }
                    });
                });
            ui.add_space(2.0);
        }

        if let Some(ri) = remove_idx {
            if ri < shot.layers.len() && shot.layers.len() > 1 {
                let removed = shot.layers.remove(ri);
                app.media.stop_source(removed.id);
                selected_idx = ri.saturating_sub(1);
            }
        }
        if let Some(ui_idx) = move_up_idx {
            if ui_idx > 0 && ui_idx < shot.layers.len() {
                shot.layers.swap(ui_idx, ui_idx - 1);
                selected_idx = ui_idx - 1;
            }
        }
        if let Some(di) = move_down_idx {
            if di + 1 < shot.layers.len() {
                shot.layers.swap(di, di + 1);
                selected_idx = di + 1;
            }
        }
    }

    app.selected_layer_index = selected_idx;
    if add_layer_requested {
        app.add_source_target_shot = Some(shot_id);
        app.open_dialog(DialogKind::AddSource);
    }
}

fn draw_video_properties_tab(app: &mut WirecastApp, ui: &mut Ui, shot_id: uuid::Uuid) {
    ui.horizontal(|ui| {
        let (lr, lresp) = ui.allocate_exact_size(Vec2::new(16.0, 18.0), Sense::click());
        icons::paint_padlock_icon(
            &ui.painter_at(lr),
            lr.center(),
            app.doc.lock_shot_edit,
            if app.doc.lock_shot_edit {
                theme::gold()
            } else {
                theme::text_muted()
            },
        );
        if lresp.on_hover_text("Lock Shot Editing").clicked() {
            app.doc.lock_shot_edit = !app.doc.lock_shot_edit;
        }
        ui.label(RichText::new("Shot Layer Properties").size(13.5).strong());
    });
    ui.add_space(6.0);

    let layer_idx = app.selected_layer_index;
    let canvas_w = app.doc.canvas.width as f32;
    let canvas_h = app.doc.canvas.height as f32;
    let size_in_px = app.size_in_pixels;
    let mut toggle_size_mode: Option<bool> = None;
    let Some((_, shot)) = app.doc.find_shot_mut(shot_id) else {
        return;
    };
    let Some(layer) = shot.layers.get_mut(layer_idx) else {
        ui.label("Select a layer first.");
        return;
    };
    let vp = &mut layer.video;

    // Exact Wirecast 16.5.6 right-aligned form rows (`wirecast.xml` vam_preview_edit_video_properties)
    theme::inspector_row(ui, "Position:", |ui| {
        let mut px_x = vp.pos_x * (canvas_w * 0.5);
        let mut px_y = vp.pos_y * (canvas_h * 0.5);
        if ui.add(egui::DragValue::new(&mut px_x).speed(1.0).range(-canvas_w..=canvas_w).fixed_decimals(0)).changed() {
            vp.pos_x = px_x / (canvas_w * 0.5);
        }
        if ui.add(egui::DragValue::new(&mut px_y).speed(1.0).range(-canvas_h..=canvas_h).fixed_decimals(0)).changed() {
            vp.pos_y = px_y / (canvas_h * 0.5);
        }
    });

    theme::inspector_row(ui, "Size:", |ui| {
        if size_in_px {
            let mut w_px = vp.scale_x * canvas_w;
            let mut h_px = vp.scale_y * canvas_h;
            let prev_w = w_px;
            let prev_h = h_px;
            let cw = ui.add(egui::DragValue::new(&mut w_px).speed(2.0).range(16.0..=canvas_w * 4.0).fixed_decimals(0)).changed();
            let ch = ui.add(egui::DragValue::new(&mut h_px).speed(2.0).range(16.0..=canvas_h * 4.0).fixed_decimals(0)).changed();
            if cw {
                vp.scale_x = (w_px / canvas_w).clamp(0.05, 4.0);
                if vp.aspect_locked && prev_w > 1.0 {
                    vp.scale_y = vp.scale_x;
                }
            } else if ch {
                vp.scale_y = (h_px / canvas_h).clamp(0.05, 4.0);
                if vp.aspect_locked && prev_h > 1.0 {
                    vp.scale_x = vp.scale_y;
                }
            }
        } else {
            let mut sx_pct = vp.scale_x * 100.0;
            let mut sy_pct = vp.scale_y * 100.0;
            if ui.add(egui::DragValue::new(&mut sx_pct).speed(1.0).range(5.0..=400.0).suffix("%").fixed_decimals(0)).changed() {
                vp.scale_x = sx_pct / 100.0;
                if vp.aspect_locked {
                    vp.scale_y = vp.scale_x;
                }
            }
            if ui.add(egui::DragValue::new(&mut sy_pct).speed(1.0).range(5.0..=400.0).suffix("%").fixed_decimals(0)).changed() {
                vp.scale_y = sy_pct / 100.0;
                if vp.aspect_locked {
                    vp.scale_x = vp.scale_y;
                }
            }
        }
        // Padlock aspect lock button (`size_aspectlock_button`)
        let (pr, presp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
        icons::paint_padlock_icon(
            &ui.painter_at(pr),
            pr.center(),
            vp.aspect_locked,
            if vp.aspect_locked {
                theme::gold()
            } else {
                theme::text_muted()
            },
        );
        if presp.on_hover_text("Lock Aspect Ratio").clicked() {
            vp.aspect_locked = !vp.aspect_locked;
        }
        // Gear popup (`adjust_by_size_popup`: Pixels vs Percentage)
        ui.menu_button("⚙", |ui| {
            if ui.selectable_label(size_in_px, "Adjust by Pixels").clicked() {
                toggle_size_mode = Some(true);
                ui.close_menu();
            }
            if ui.selectable_label(!size_in_px, "Adjust by Percentage").clicked() {
                toggle_size_mode = Some(false);
                ui.close_menu();
            }
        });
    });

    // Wirecast signature `eJogWheel` (`video_scale_wheel`, width=178, height=19)
    theme::inspector_row(ui, "Scale:", |ui| {
        theme::draw_jog_wheel(ui, &mut vp.uniform_scale, 0.1, 3.0);
    });

    theme::inspector_row(ui, "", |ui| {
        if ui.button("Scale to Fit").clicked() {
            vp.pos_x = 0.0;
            vp.pos_y = 0.0;
            vp.scale_x = 1.0;
            vp.scale_y = 1.0;
            vp.uniform_scale = 1.0;
        }
        if ui.button("Reset Position").clicked() {
            vp.pos_x = 0.0;
            vp.pos_y = 0.0;
            vp.rot_x = 0.0;
            vp.rot_y = 0.0;
            vp.rot_z = 0.0;
        }
    });

    theme::inspector_row(ui, "Fill:", |ui| {
        egui::ComboBox::from_id_salt("fill_mode_cb")
            .width(172.0)
            .selected_text(vp.fill_mode.label())
            .show_ui(ui, |ui| {
                for mode in [
                    FillMode::LockAspectRatio,
                    FillMode::FillWidth,
                    FillMode::FillHeight,
                    FillMode::StretchToFill,
                ] {
                    ui.selectable_value(&mut vp.fill_mode, mode, mode.label());
                }
            });
    });

    theme::inspector_row(ui, "X Rotation:", |ui| {
        ui.add(egui::Slider::new(&mut vp.rot_x, -85.0..=85.0).suffix("°"));
    });
    theme::inspector_row(ui, "Y Rotation:", |ui| {
        ui.add(egui::Slider::new(&mut vp.rot_y, -85.0..=85.0).suffix("°"));
    });
    theme::inspector_row(ui, "Z Rotation:", |ui| {
        ui.add(egui::Slider::new(&mut vp.rot_z, -180.0..=180.0).suffix("°"));
    });
    theme::inspector_row(ui, "Opacity:", |ui| {
        let mut op_pct = vp.opacity * 100.0;
        if ui.add(egui::Slider::new(&mut op_pct, 0.0..=100.0).fixed_decimals(1)).changed() {
            vp.opacity = op_pct / 100.0;
        }
    });
    theme::inspector_row(ui, "Reflection:", |ui| {
        let mut ref_pct = vp.reflection * 100.0;
        if ui.add(egui::Slider::new(&mut ref_pct, 0.0..=100.0).fixed_decimals(1).suffix("%")).changed() {
            vp.reflection = ref_pct / 100.0;
        }
    });

    if let Some(m) = toggle_size_mode {
        app.size_in_pixels = m;
    }

    // Re-borrow layer after updating app.size_in_pixels
    let Some((_, shot)) = app.doc.find_shot_mut(shot_id) else {
        return;
    };
    let Some(layer) = shot.layers.get_mut(layer_idx) else {
        return;
    };
    let vp = &mut layer.video;

    ui.add_space(4.0);

    // Collapsible Disclosure: Border & Matte (matching wirecast.xml video_border_group)
    egui::CollapsingHeader::new("Border & Matte")
        .default_open(false)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(&mut vp.border.width, 0.0..=40.0).text("Width (px)"));
            ui.horizontal(|ui| {
                ui.label("Align:");
                ui.selectable_value(&mut vp.border.align, BorderAlign::Inner, "Inner");
                ui.selectable_value(&mut vp.border.align, BorderAlign::Center, "Center");
                ui.selectable_value(&mut vp.border.align, BorderAlign::Outer, "Outer");
            });
            ui.horizontal(|ui| {
                ui.label("Color:");
                ui.color_edit_button_srgba_unmultiplied(&mut vp.border.color);
            });
            ui.add(egui::Slider::new(&mut vp.border.corner_radius, 0.0..=0.5).text("Corner Radius"));
            ui.add(egui::Slider::new(&mut vp.border.feather, 0.0..=0.4).text("Feather"));
            egui::ComboBox::from_label("Matte")
                .selected_text(vp.border.matte.label())
                .show_ui(ui, |ui| {
                    for &m in MatteShape::all() {
                        ui.selectable_value(&mut vp.border.matte, m, m.label());
                    }
                });
        });

    // Collapsible Disclosure: Crop
    egui::CollapsingHeader::new("Crop")
        .default_open(false)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(&mut vp.crop.left, 0.0..=0.48).text("Left"));
            ui.add(egui::Slider::new(&mut vp.crop.right, 0.0..=0.48).text("Right"));
            ui.add(egui::Slider::new(&mut vp.crop.top, 0.0..=0.48).text("Top"));
            ui.add(egui::Slider::new(&mut vp.crop.bottom, 0.0..=0.48).text("Bottom"));
            if ui.button("Reset Crop").clicked() {
                vp.crop = Default::default();
            }
        });

    // Collapsible Disclosure: Color
    egui::CollapsingHeader::new("Color Correction")
        .default_open(false)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(&mut vp.color.brightness, -0.8..=0.8).text("Brightness"));
            ui.add(egui::Slider::new(&mut vp.color.contrast, 0.2..=2.0).text("Contrast"));
            ui.add(egui::Slider::new(&mut vp.color.gamma, 0.2..=3.0).text("Gamma"));
            ui.add(egui::Slider::new(&mut vp.color.hue_shift, -180.0..=180.0).text("Hue Shift°"));
            ui.add(egui::Slider::new(&mut vp.color.saturation, 0.0..=2.0).text("Saturation"));
            if ui.button("Reset Color").clicked() {
                vp.color = Default::default();
            }
        });

    // Collapsible Disclosure: Drop Shadow
    egui::CollapsingHeader::new("Drop Shadow")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut vp.drop_shadow.enabled, "Enable Shadow");
                ui.color_edit_button_srgba_unmultiplied(&mut vp.drop_shadow.color);
            });
            ui.add(egui::Slider::new(&mut vp.drop_shadow.angle, 0.0..=360.0).text("Angle°"));
            ui.add(egui::Slider::new(&mut vp.drop_shadow.offset, 0.0..=60.0).text("Offset"));
            ui.add(egui::Slider::new(&mut vp.drop_shadow.opacity, 0.0..=1.0).text("Opacity"));
            ui.add(egui::Slider::new(&mut vp.drop_shadow.blur_size, 0.0..=40.0).text("Blur"));
            if ui.button("Reset Shadow").clicked() {
                vp.drop_shadow = Default::default();
            }
        });

    // Collapsible Disclosure: PTZ Preset
    egui::CollapsingHeader::new("PTZ Preset")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut vp.ptz_preset_enabled, "Recall Preset:");
                ui.add(egui::DragValue::new(&mut vp.ptz_preset_index).range(0..=64));
            });
            if ui.button("Show PTZ Controller").clicked() {
                app.show_ptz_controller = true;
            }
        });

    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button("Colour Grading & Scopes →")
            .on_hover_text("Open 4-Way Colour Wheels, Curves, LUTs & Live Scopes in Tab 4")
            .clicked()
        {
            app.inspector_tab = InspectorTab::VideoFilters;
        }
        if ui
            .small_button("Video Editor (Timeline)...")
            .on_hover_text("Open Multi-Track Non-Linear Video Editor")
            .clicked()
        {
            app.show_nle_editor = true;
        }
    });
}

fn draw_audio_properties_tab(app: &mut WirecastApp, ui: &mut Ui, shot_id: uuid::Uuid) {
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(Vec2::new(16.0, 18.0), Sense::hover());
        icons::paint_padlock_icon(&ui.painter_at(lr), lr.center(), app.doc.lock_shot_edit, theme::text_muted());
        ui.label(RichText::new("Audio Properties").size(13.5).strong());
    });
    ui.add_space(6.0);

    let layer_idx = app.selected_layer_index;
    let meters = app.audio.meters_snapshot();
    let subgroups_meta: Vec<String> = app
        .doc
        .master_audio
        .subgroups
        .iter()
        .map(|s| s.name.clone())
        .collect();
    let aux_meta: Vec<String> = app
        .doc
        .master_audio
        .aux_buses
        .iter()
        .map(|a| a.name.clone())
        .collect();
    let Some((_, shot)) = app.doc.find_shot_mut(shot_id) else {
        return;
    };
    let Some(layer) = shot.layers.get_mut(layer_idx) else {
        return;
    };
    let layer_name = layer.name.clone();
    let ap = &mut layer.audio;
    let ch_meter = meters.channels.get(&layer.id).copied().unwrap_or_default();

    theme::inspector_row(ui, "Volume:", |ui| {
        ui.add(egui::Slider::new(&mut ap.volume, 0.0..=2.0));
    });
    theme::inspector_row(ui, "Pan:", |ui| {
        ui.add(egui::Slider::new(&mut ap.pan, -1.0..=1.0));
    });
    theme::inspector_row(ui, "Delay:", |ui| {
        ui.add(egui::Slider::new(&mut ap.delay_secs, 0.0..=1.9).suffix(" s"));
    });

    // Exact Wirecast dual horizontal LED audio meters (`vam_preview_edit_panel_audio_left/right`) + Mute button
    theme::inspector_row(ui, "Meter:", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
            theme::draw_horizontal_audio_meter(ui, 152.0, 7.0, ch_meter.left_db);
            theme::draw_horizontal_audio_meter(ui, 152.0, 7.0, ch_meter.right_db);
        });
        let (mr, mresp) = ui.allocate_exact_size(Vec2::new(24.0, 18.0), Sense::click());
        icons::paint_speaker_icon(
            &ui.painter_at(mr),
            mr.center(),
            if ap.muted { theme::live_red() } else { theme::gold() },
            ap.muted,
        );
        if mresp.on_hover_text("Mute Layer Audio").clicked() {
            ap.muted = !ap.muted;
        }
    });

    theme::inspector_row(ui, "Channel:", |ui| {
        egui::ComboBox::from_id_salt("audio_ch_sel")
            .width(152.0)
            .selected_text(format!("{:?}", ap.channel_selection))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut ap.channel_selection, AudioChannelSelection::Inherit, "Inherit Source");
                ui.selectable_value(&mut ap.channel_selection, AudioChannelSelection::Stereo, "Stereo");
                ui.selectable_value(&mut ap.channel_selection, AudioChannelSelection::LeftOnly, "Left");
                ui.selectable_value(&mut ap.channel_selection, AudioChannelSelection::RightOnly, "Right");
            });
    });

    ui.horizontal(|ui| {
        ui.add_space(88.0);
        ui.checkbox(&mut ap.solo, "Solo");
        ui.checkbox(&mut ap.monitor, "Monitor");
    });

    ui.separator();
    ui.label(RichText::new("Channels (8-Bus Audio Routing)").size(11.5).strong());
    ui.horizontal_wrapped(|ui| {
        for track in 0..8 {
            ui.checkbox(&mut ap.bus_routing[track], format!("T{}", track + 1));
        }
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new("Changes to these settings only affect this layer. For global audio and additional settings, use the Source Properties tab.")
            .size(10.0)
            .color(theme::text_muted()),
    );

    ui.separator();

    // Embedded Pro DAW Channel Strip: Draggable 6-Band Parametric EQ Graph, HPF/LPF,
    // Noise Gate/Expander, Soft-Knee Compressor + GR, De-Esser, Limiter, Bus/Aux Routing & 16 Native FX
    crate::ui::audio_console::draw_selected_channel_dsp(
        ui,
        &layer_name,
        ap,
        ch_meter,
        &subgroups_meta,
        &aux_meta,
    );

    ui.separator();
    let l = meters.loudness;
    ui.label(
        RichText::new(format!(
            "Master EBU R128: M {:.1} | S {:.1} | I {:.1} LUFS · TP {:.1} dBTP",
            l.momentary_lufs, l.short_term_lufs, l.integrated_lufs, l.true_peak_db
        ))
        .monospace()
        .size(9.5)
        .color(theme::text_muted()),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Full Audio Mixer (Ctrl+U)").clicked() {
            app.show_audio_mixer = true;
        }
        let rec_on = app.audio.is_stem_recording();
        if ui
            .add(
                egui::Button::new(if rec_on { "■ Stop Stems" } else { "● Record Stems" })
                    .fill(if rec_on { theme::live_red() } else { Color32::from_rgb(52, 56, 66) }),
            )
            .clicked()
        {
            app.cmd_toggle_stem_recording();
        }
    });
}

fn draw_video_filters_tab(app: &mut WirecastApp, ui: &mut Ui, shot_id: uuid::Uuid) {
    let layer_idx = app.selected_layer_index;
    let Some((_, shot)) = app.doc.find_shot_mut(shot_id) else {
        return;
    };
    let Some(layer) = shot.layers.get_mut(layer_idx) else {
        return;
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new("Video Filters & Colour Grading").size(13.5).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt("add_video_filter_cb")
                .selected_text("+ Add Filter")
                .show_ui(ui, |ui| {
                    if ui.button("Chroma Key (Green/Blue Screen)").clicked() {
                        layer.filters.push(VideoFilter::ChromaKey(ChromaKeyConfig::default()));
                    }
                    if ui.button("Luma Key").clicked() {
                        layer.filters.push(VideoFilter::LumaKey(LumaKeyConfig::default()));
                    }
                    if ui.button("Gaussian Blur").clicked() {
                        layer.filters.push(VideoFilter::Blur { enabled: true, radius: 3.0 });
                    }
                    if ui.button("Sharpen").clicked() {
                        layer.filters.push(VideoFilter::Sharpen { enabled: true, amount: 0.5 });
                    }
                    if ui.button("Background Blur").clicked() {
                        layer.filters.push(VideoFilter::BackgroundBlur { enabled: true, strength: 0.6 });
                    }
                    if ui.button("Vignette").clicked() {
                        layer.filters.push(VideoFilter::Vignette { enabled: true, strength: 0.5 });
                    }
                    if ui.button("Grayscale").clicked() {
                        layer.filters.push(VideoFilter::Grayscale { enabled: true, amount: 1.0 });
                    }
                    if ui.button("Sepia").clicked() {
                        layer.filters.push(VideoFilter::Sepia { enabled: true, amount: 1.0 });
                    }
                    if ui.button("Invert Colors").clicked() {
                        layer.filters.push(VideoFilter::Invert { enabled: true });
                    }
                    if ui.button("3D LUT (.cube)").clicked() {
                        layer.filters.push(VideoFilter::Lut3D {
                            enabled: true,
                            path: String::new(),
                            intensity: 1.0,
                        });
                    }
                });
        });
    });

    ui.separator();

    if layer.filters.is_empty() {
        ui.label(
            RichText::new("No layer filters added yet. Use '+ Add Filter' for Chroma Key, Blur, Sharpen, Vignette or 3D LUT.")
                .size(10.5)
                .color(theme::text_muted()),
        );
    }

    let mut remove_idx = None;
    let mut toggle_eyedropper = false;
    let eyedropper_on = app.chroma_eyedropper_active;
    for (idx, filter) in layer.filters.iter_mut().enumerate() {
        egui::Frame::NONE
            .fill(theme::textfield_bg())
            .stroke(Stroke::new(1.0_f32, theme::border_color()))
            .corner_radius(3.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(filter.name()).strong().color(theme::gold()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Remove").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                });
                ui.separator();

                match filter {
                    VideoFilter::ChromaKey(ck) => {
                        // Exact controls from rsrc/chroma_key_gui.xml + Live Preview Eyedropper & Dual-Thumb Alpha Clip!
                        ui.checkbox(&mut ck.enabled, "Use Chroma Key");
                        ui.horizontal(|ui| {
                            ui.label("Color:");
                            ui.color_edit_button_srgb(&mut ck.key_color);
                            let pick_btn = egui::Button::new(if eyedropper_on { "Sampling..." } else { "Eyedropper" })
                                .fill(if eyedropper_on { theme::gold() } else { Color32::from_rgb(56, 59, 68) });
                            if ui
                                .add(pick_btn)
                                .on_hover_text("Click then click anywhere on the Preview video to sample key color")
                                .clicked()
                            {
                                toggle_eyedropper = true;
                            }
                            if ui.small_button("Green").clicked() {
                                ck.key_color = [0, 177, 64];
                            }
                            if ui.small_button("Blue").clicked() {
                                ck.key_color = [0, 71, 187];
                            }
                        });
                        ui.add(egui::Slider::new(&mut ck.threshold, 0.02..=1.0).text("Key Threshold"));
                        ui.add(egui::Slider::new(&mut ck.spill_suppression, 0.0..=1.0).text("Spill Suppression"));
                        ui.add(egui::Slider::new(&mut ck.solidify, 0.0..=1.0).text("Solidify"));
                        ui.horizontal(|ui| {
                            ui.label("Alpha Clip:");
                            theme::draw_dual_range_slider(ui, &mut ck.alpha_clip_min, &mut ck.alpha_clip_max);
                            ui.label(RichText::new(format!("{}-{}", ck.alpha_clip_min, ck.alpha_clip_max)).monospace().size(10.0));
                        });
                        ui.add(egui::Slider::new(&mut ck.edge_coloring, 0.0..=1.0).text("Edge Coloring"));
                        egui::ComboBox::from_id_salt(("ck_disp", idx))
                            .selected_text(format!("Display: {:?}", ck.display_mode))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut ck.display_mode, ChromaDisplayMode::Result, "Result");
                                ui.selectable_value(&mut ck.display_mode, ChromaDisplayMode::AlphaWhite, "Alpha Channel : White");
                                ui.selectable_value(&mut ck.display_mode, ChromaDisplayMode::AlphaBlack, "Alpha Channel : Black");
                            });
                    }
                    VideoFilter::LumaKey(lk) => {
                        ui.checkbox(&mut lk.enabled, "Enable Luma Key");
                        ui.add(egui::Slider::new(&mut lk.min_luma, 0.0..=1.0).text("Min Luma"));
                        ui.add(egui::Slider::new(&mut lk.max_luma, 0.0..=1.0).text("Max Luma"));
                        ui.add(egui::Slider::new(&mut lk.softness, 0.01..=0.5).text("Softness"));
                        ui.checkbox(&mut lk.invert, "Invert Key");
                    }
                    VideoFilter::Blur { enabled, radius } => {
                        ui.checkbox(enabled, "Enabled");
                        ui.add(egui::Slider::new(radius, 0.0..=8.0).text("Radius"));
                    }
                    VideoFilter::Sharpen { enabled, amount } => {
                        ui.checkbox(enabled, "Enabled");
                        ui.add(egui::Slider::new(amount, 0.0..=2.0).text("Amount"));
                    }
                    VideoFilter::Vignette { enabled, strength } => {
                        ui.checkbox(enabled, "Enabled");
                        ui.add(egui::Slider::new(strength, 0.0..=1.5).text("Strength"));
                    }
                    VideoFilter::Grayscale { enabled, amount }
                    | VideoFilter::Sepia { enabled, amount } => {
                        ui.checkbox(enabled, "Enabled");
                        ui.add(egui::Slider::new(amount, 0.0..=1.0).text("Amount"));
                    }
                    VideoFilter::BackgroundBlur { enabled, strength } => {
                        ui.checkbox(enabled, "Enabled");
                        ui.add(egui::Slider::new(strength, 0.0..=1.5).text("Blur Strength"));
                    }
                    VideoFilter::Invert { enabled } => {
                        ui.checkbox(enabled, "Enabled");
                    }
                    VideoFilter::Lut3D { enabled, path, intensity } => {
                        ui.checkbox(enabled, "Enabled");
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(path);
                            if ui.small_button("Browse .cube...").clicked() {
                                if let Some(f) = rfd::FileDialog::new()
                                    .add_filter("3D LUT", &["cube"])
                                    .pick_file()
                                {
                                    *path = f.to_string_lossy().to_string();
                                }
                            }
                        });
                        ui.add(egui::Slider::new(intensity, 0.0..=1.0).text("Intensity"));
                    }
                }
            });
        ui.add_space(6.0);
    }

    if let Some(ri) = remove_idx {
        layer.filters.remove(ri);
    }
    if toggle_eyedropper {
        app.chroma_eyedropper_active = !eyedropper_on;
    }

    // Embedded Full Colour Grading Suite (4-Way Wheels, Primary Tone, Curves, LUTs, HSL/Mask, Live Scopes)
    ui.separator();
    crate::ui::color_grading::draw_inspector_color_grading(app, ui);
}

fn draw_motion_tab(app: &mut WirecastApp, ui: &mut Ui, shot_id: uuid::Uuid) {
    ui.label(RichText::new("Motion (Build In / Out)").size(14.0).strong());
    ui.add_space(6.0);

    let layer_idx = app.selected_layer_index;

    let Some((_, shot)) = app.doc.find_shot_mut(shot_id) else {
        return;
    };
    let Some(layer) = shot.layers.get_mut(layer_idx) else {
        return;
    };
    let m = &mut layer.motion;

    ui.label(RichText::new("Build In").strong());
    egui::ComboBox::from_id_salt("motion_in_cb")
        .selected_text(m.in_direction.label_in())
        .show_ui(ui, |ui| {
            for &d in MotionDirection::all() {
                ui.selectable_value(&mut m.in_direction, d, d.label_in());
            }
        });
    ui.checkbox(&mut m.fade_in, "Fade In");
    ui.checkbox(&mut m.spin_in, "Spin In");
    ui.checkbox(&mut m.scale_in, "Scale In");

    ui.separator();

    ui.label(RichText::new("Build Out").strong());
    egui::ComboBox::from_id_salt("motion_out_cb")
        .selected_text(m.out_direction.label_out())
        .show_ui(ui, |ui| {
            for &d in MotionDirection::all() {
                ui.selectable_value(&mut m.out_direction, d, d.label_out());
            }
        });
    ui.checkbox(&mut m.fade_out, "Fade Out");
    ui.checkbox(&mut m.spin_out, "Spin Out");
    ui.checkbox(&mut m.scale_out, "Scale Out");
}

fn draw_source_properties_tab(app: &mut WirecastApp, ui: &mut Ui, shot_id: uuid::Uuid) {
    ui.label(RichText::new("Source Properties").size(14.0).strong());
    ui.add_space(4.0);

    let layer_idx = app.selected_layer_index;

    // If the selected layer is an interactive Church Widget (Bible / Songs / PPTX-PDF / Announcement),
    // render the full inline Left Side Panel controller with mutable access to `app.church`!
    let church_cfg_opt = app
        .doc
        .find_shot(shot_id)
        .and_then(|(_, s)| s.layers.get(layer_idx))
        .and_then(|l| match &l.source {
            SourceSpec::ChurchWidget(cfg) => Some(cfg.clone()),
            _ => None,
        });
    if let Some(mut cfg) = church_cfg_opt {
        crate::ui::church_workspace::draw_inline_church_inspector(&mut app.church, &mut cfg, ui);
        let updated_name = if cfg.role == wc_core::ChurchWidgetRole::Bible && !cfg.reference.is_empty() {
            cfg.reference.clone()
        } else if !cfg.title.is_empty() {
            cfg.title.clone()
        } else {
            cfg.role.label().to_string()
        };
        if let Some((_, shot)) = app.doc.find_shot_mut(shot_id) {
            shot.name = updated_name;
            if let Some(layer) = shot.layers.get_mut(layer_idx) {
                layer.source = SourceSpec::ChurchWidget(cfg);
            }
        }
        return;
    }

    let Some((_, shot)) = app.doc.find_shot_mut(shot_id) else {
        return;
    };
    let Some(layer) = shot.layers.get_mut(layer_idx) else {
        return;
    };

    ui.horizontal(|ui| {
        ui.label("Source Name:");
        ui.text_edit_singleline(&mut layer.name);
    });
    ui.add(egui::Slider::new(&mut layer.video.video_delay_secs, 0.0..=2.0).suffix(" s").text("Video Delay"));

    ui.separator();

    match &mut layer.source {
        SourceSpec::WebPage {
            url,
            width,
            height,
            transparent_bg,
            custom_css,
            refresh_secs,
        } => {
            ui.label(RichText::new("Web Page Properties").strong().color(theme::gold()));
            theme::inspector_row(ui, "URL:", |ui| {
                ui.add(egui::TextEdit::singleline(url).desired_width(185.0));
            });
            theme::inspector_row(ui, "Width:", |ui| {
                ui.add(egui::DragValue::new(width).range(320..=1920));
            });
            theme::inspector_row(ui, "Height:", |ui| {
                ui.add(egui::DragValue::new(height).range(180..=1080));
            });
            theme::inspector_row(ui, "Refresh (s):", |ui| {
                ui.add(egui::DragValue::new(refresh_secs).range(2..=300));
            });
            ui.checkbox(transparent_bg, "Transparent Background");
            ui.label("Override CSS:");
            ui.add(egui::TextEdit::multiline(custom_css).desired_rows(3).desired_width(f32::INFINITY));
        }
        SourceSpec::TextWidget(cfg) => {
            ui.label(RichText::new("Text / Lower Third Settings").strong().color(theme::gold()));
            ui.horizontal(|ui| {
                ui.label("Mode:");
                ui.selectable_value(&mut cfg.mode, TextSourceMode::Text, "Text");
                ui.selectable_value(&mut cfg.mode, TextSourceMode::File, "File");
                ui.selectable_value(&mut cfg.mode, TextSourceMode::Rss, "RSS");
            });
            match cfg.mode {
                TextSourceMode::Text => {
                    ui.label("Headline:");
                    ui.text_edit_singleline(&mut cfg.text);
                    ui.label("Subtitle:");
                    ui.text_edit_singleline(&mut cfg.subtitle);
                }
                TextSourceMode::File => {
                    ui.label("Text File Path:");
                    ui.text_edit_singleline(&mut cfg.file_path);
                }
                TextSourceMode::Rss => {
                    ui.label("RSS URL:");
                    ui.text_edit_singleline(&mut cfg.rss_url);
                    ui.add(egui::DragValue::new(&mut cfg.rss_refresh_secs).prefix("Refresh (s): "));
                }
            }
            ui.checkbox(&mut cfg.lower_third_style, "Broadcast Lower Third Bar");
            ui.add(egui::Slider::new(&mut cfg.font_size, 14.0..=140.0).text("Font Size"));
            ui.horizontal(|ui| {
                ui.label("Justify:");
                ui.selectable_value(&mut cfg.justify, TextJustify::Left, "Left");
                ui.selectable_value(&mut cfg.justify, TextJustify::Center, "Center");
                ui.selectable_value(&mut cfg.justify, TextJustify::Right, "Right");
            });
            ui.horizontal(|ui| {
                ui.label("Align:");
                ui.selectable_value(&mut cfg.valign, TextVAlign::Top, "Top");
                ui.selectable_value(&mut cfg.valign, TextVAlign::Center, "Mid");
                ui.selectable_value(&mut cfg.valign, TextVAlign::Bottom, "Bot");
            });
            ui.horizontal(|ui| {
                ui.label("Text Color:");
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.text_color);
                ui.label("Bg:");
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.bg_color);
                ui.label("Accent:");
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.accent_bar_color);
            });
            ui.checkbox(&mut cfg.bg_enabled, "Show Background Box");
            ui.checkbox(&mut cfg.shadow_enabled, "Drop Shadow");
            ui.horizontal(|ui| {
                if ui.small_button("+ Add Logo...").clicked() {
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
            ui.add(egui::Slider::new(&mut cfg.crawl_speed_px_per_sec, 0.0..=250.0).text("Ticker Crawl px/s"));
        }
        SourceSpec::ClockWidget(cfg) => {
            ui.label(RichText::new("Clock / Countdown / Stopwatch").strong().color(theme::gold()));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut cfg.mode, ClockMode::WallClock, "Wall Clock");
                ui.selectable_value(&mut cfg.mode, ClockMode::Countdown, "Countdown");
                ui.selectable_value(&mut cfg.mode, ClockMode::Stopwatch, "Stopwatch");
            });
            match cfg.mode {
                ClockMode::WallClock => {
                    ui.checkbox(&mut cfg.show_date, "Show Date");
                }
                ClockMode::Countdown => {
                    ui.add(egui::DragValue::new(&mut cfg.countdown_start_secs).range(1.0..=86400.0).prefix("Start (s): "));
                    ui.horizontal(|ui| {
                        if ui.button(if cfg.running { "Stop" } else { "Start" }).clicked() {
                            cfg.running = !cfg.running;
                        }
                        if ui.button("Reset").clicked() {
                            cfg.elapsed_secs = 0.0;
                        }
                    });
                    ui.checkbox(&mut cfg.stop_at_zero, "Stop at 00:00");
                    ui.checkbox(&mut cfg.autostart_on_live, "Auto-start on Live");
                }
                ClockMode::Stopwatch => {
                    ui.horizontal(|ui| {
                        if ui.button(if cfg.running { "Stop" } else { "Start" }).clicked() {
                            cfg.running = !cfg.running;
                        }
                        if ui.button("Reset").clicked() {
                            cfg.elapsed_secs = 0.0;
                        }
                    });
                }
            }
            ui.add(egui::Slider::new(&mut cfg.font_size, 18.0..=120.0).text("Font Size"));
            ui.horizontal(|ui| {
                ui.label("Text:");
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.text_color);
                ui.label("Bg:");
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.bg_color);
            });
        }
        SourceSpec::SolidColorWidget(cfg) => {
            ui.label(RichText::new("Background / Motion Backdrop").strong().color(theme::gold()));
            egui::ComboBox::from_id_salt("bg_style_combo")
                .selected_text(cfg.kind.label())
                .width(200.0)
                .show_ui(ui, |ui| {
                    for &k in SolidFillKind::all() {
                        ui.selectable_value(&mut cfg.kind, k, k.label());
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Primary:");
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.color1);
                if !matches!(cfg.kind, SolidFillKind::Solid) {
                    ui.label("Secondary:");
                    ui.color_edit_button_srgba_unmultiplied(&mut cfg.color2);
                }
            });
            if !matches!(
                cfg.kind,
                SolidFillKind::Solid | SolidFillKind::LinearGradient | SolidFillKind::RadialGradient
            ) {
                ui.horizontal(|ui| {
                    ui.label("Accent / Light:");
                    ui.color_edit_button_srgba_unmultiplied(&mut cfg.accent_color);
                });
                ui.add(egui::Slider::new(&mut cfg.motion_speed, 0.0..=3.5).text("Motion Speed"));
            }
            if matches!(cfg.kind, SolidFillKind::LinearGradient) {
                ui.add(egui::Slider::new(&mut cfg.angle_deg, 0.0..=360.0).text("Angle°"));
            }
        }
        SourceSpec::ScoreboardWidget(cfg) => {
            ui.label(RichText::new("Live Sports Scoreboard").strong().color(theme::gold()));
            ui.horizontal(|ui| {
                ui.label("Home:");
                ui.text_edit_singleline(&mut cfg.home_name);
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.home_color);
            });
            ui.horizontal(|ui| {
                ui.label(format!("Score: {}", cfg.home_score));
                if ui.small_button("-1").clicked() { cfg.home_score -= 1; }
                if ui.small_button("+1").clicked() { cfg.home_score += 1; }
                if ui.small_button("+2").clicked() { cfg.home_score += 2; }
                if ui.small_button("+3").clicked() { cfg.home_score += 3; }
            });
            ui.horizontal(|ui| {
                ui.label("Visitor:");
                ui.text_edit_singleline(&mut cfg.visitor_name);
                ui.color_edit_button_srgba_unmultiplied(&mut cfg.visitor_color);
            });
            ui.horizontal(|ui| {
                ui.label(format!("Score: {}", cfg.visitor_score));
                if ui.small_button("-1").clicked() { cfg.visitor_score -= 1; }
                if ui.small_button("+1").clicked() { cfg.visitor_score += 1; }
                if ui.small_button("+2").clicked() { cfg.visitor_score += 2; }
                if ui.small_button("+3").clicked() { cfg.visitor_score += 3; }
            });
            ui.horizontal(|ui| {
                ui.label("Period:");
                ui.text_edit_singleline(&mut cfg.period_label);
            });
            ui.horizontal(|ui| {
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
            ui.label(RichText::new("Hotkeys: +/- Home, ]/[ Visitors").size(10.5).color(theme::text_muted()));
        }
        SourceSpec::ImageCarouselWidget(cfg) => {
            ui.label(RichText::new("Image Carousel").strong().color(theme::gold()));
            ui.add(egui::Slider::new(&mut cfg.interval_secs, 1.0..=60.0).text("Change Every (s)"));
            ui.checkbox(&mut cfg.shuffle, "Shuffle Images");
            if ui.button("+ Add Images...").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_files()
                {
                    for f in files {
                        cfg.image_paths.push(f.to_string_lossy().to_string());
                    }
                }
            }
            for (i, p) in cfg.image_paths.clone().iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", i + 1, std::path::Path::new(p).file_name().and_then(|s| s.to_str()).unwrap_or(p)));
                    if ui.small_button("✕").clicked() {
                        cfg.image_paths.remove(i);
                    }
                });
            }
        }
        SourceSpec::Camera { device_path, device_name, width, height, fps } => {
            ui.label(RichText::new(format!("Camera: {device_name}")).strong().color(theme::gold()));
            ui.label(format!("Device: {device_path}"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(width).prefix("W: "));
                ui.add(egui::DragValue::new(height).prefix("H: "));
                ui.add(egui::DragValue::new(fps).prefix("FPS: "));
            });
        }
        SourceSpec::ScreenCapture { display, width, height, fps, .. } => {
            ui.label(RichText::new(format!("Screen Capture ({display})")).strong().color(theme::gold()));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(width).prefix("W: "));
                ui.add(egui::DragValue::new(height).prefix("H: "));
                ui.add(egui::DragValue::new(fps).prefix("FPS: "));
            });
        }
        SourceSpec::NetworkStream { url, protocol, latency_ms } => {
            ui.label(RichText::new(format!("Network Stream ({protocol})")).strong().color(theme::gold()));
            ui.label("Stream URL (RTSP / RTMP / SRT / HLS):");
            ui.text_edit_singleline(url);
            ui.add(egui::DragValue::new(latency_ms).prefix("Latency (ms): "));
        }
        SourceSpec::MediaFile { path, kind } => {
            ui.label(RichText::new(format!("Media File ({kind:?})")).strong().color(theme::gold()));
            ui.label(RichText::new(path.as_str()).size(10.5).color(theme::text_muted()));
        }
        SourceSpec::AudioInput { device_id, device_name, .. } => {
            ui.label(RichText::new(format!("Audio Input: {device_name}")).strong().color(theme::gold()));
            ui.label(format!("Device ID: {device_id}"));
        }
        SourceSpec::TickerWidget(tk) => {
            ui.label(RichText::new("Scrolling News Ticker Properties").strong().color(theme::gold()));
            ui.horizontal(|ui| {
                ui.label("Badge:");
                ui.text_edit_singleline(&mut tk.badge_label);
            });
            ui.checkbox(&mut tk.running, "Scrolling Active");
            ui.add(egui::Slider::new(&mut tk.scroll_speed_px, 20.0..=240.0).text("Speed px/s"));
            ui.add(egui::Slider::new(&mut tk.font_size, 14.0..=40.0).text("Font Size"));
        }
        SourceSpec::CommentOverlayWidget(co) => {
            ui.label(RichText::new("Audience Comment Overlay Properties").strong().color(theme::gold()));
            ui.horizontal(|ui| {
                ui.label("Platform:");
                ui.text_edit_singleline(&mut co.platform);
            });
            ui.horizontal(|ui| {
                ui.label("Author:");
                ui.text_edit_singleline(&mut co.author);
            });
            ui.text_edit_multiline(&mut co.message);
            ui.horizontal(|ui| {
                ui.checkbox(&mut co.pinned, "Pinned");
                ui.checkbox(&mut co.is_question, "Question");
            });
        }
        SourceSpec::TestSignalPattern { label } => {
            ui.label(RichText::new("Broadcast Test Signal (Demo)").strong().color(theme::gold()));
            ui.text_edit_singleline(label);
        }
        SourceSpec::BroadcastGraphic(bg) => {
            ui.label(RichText::new(bg.kind.label()).strong().color(theme::gold()));
            ui.label(RichText::new(bg.kind.category()).size(10.0).color(theme::text_muted()));
            ui.separator();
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
            if matches!(
                bg.kind,
                wc_core::BroadcastGraphicKind::PlayerStatCard
                    | wc_core::BroadcastGraphicKind::EventAlert
            ) {
                ui.horizontal(|ui| {
                    ui.label("Jersey #:");
                    ui.add(egui::TextEdit::singleline(&mut bg.jersey_number).desired_width(60.0));
                });
            }
            ui.horizontal(|ui| {
                ui.checkbox(&mut bg.align_right, "Right Side");
                if bg.kind == wc_core::BroadcastGraphicKind::MultiCamFrame {
                    ui.checkbox(&mut bg.four_up_grid, "4-Up Quad (unchecked = 2-Up)");
                }
            });
            ui.horizontal(|ui| {
                ui.label("Accent:");
                ui.color_edit_button_srgba_unmultiplied(&mut bg.accent_color);
                ui.label("BG:");
                ui.color_edit_button_srgba_unmultiplied(&mut bg.bg_color);
            });
            // Context-aware Logo / Player Photo Upload Pickers (News Logo, Team Logos, Player IN / OUT Photos!)
            let (p1_lbl, p2_lbl) = match bg.kind {
                wc_core::BroadcastGraphicKind::EventAlert => ("+ Player IN Photo...", Some("+ Player OUT Photo...")),
                wc_core::BroadcastGraphicKind::MatchupBanner => ("+ Home Team Logo...", Some("+ Away Team Logo...")),
                wc_core::BroadcastGraphicKind::PlayerStatCard => ("+ Player Photo...", None),
                _ => ("+ Add Logo / Photo...", None),
            };
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(p1_lbl).clicked() {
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
                if let Some(lbl2) = p2_lbl {
                    if ui.small_button(lbl2).clicked() {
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
            if !bg.stats.is_empty()
                || matches!(
                    bg.kind,
                    wc_core::BroadcastGraphicKind::MatchupBanner
                        | wc_core::BroadcastGraphicKind::PlayerStatCard
                        | wc_core::BroadcastGraphicKind::OtsBox
                        | wc_core::BroadcastGraphicKind::TopicTracker
                )
            {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Stats / Bullet Points / Chapters").strong().size(10.5));
                    if ui.small_button("+ Row").clicked() {
                        let n = bg.stats.len() + 1;
                        bg.stats.push((format!("{n:02}"), "New item".into()));
                    }
                });
                let mut rm = None;
                for (i, (k, v)) in bg.stats.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if bg.kind == wc_core::BroadcastGraphicKind::TopicTracker {
                            if ui.radio(bg.active_index == i, "").clicked() {
                                bg.active_index = i;
                            }
                        }
                        ui.add(egui::TextEdit::singleline(k).desired_width(68.0));
                        ui.add(egui::TextEdit::singleline(v).desired_width(136.0));
                        if ui.small_button("✕").clicked() {
                            rm = Some(i);
                        }
                    });
                }
                if let Some(i) = rm {
                    bg.stats.remove(i);
                }
            }
        }
        SourceSpec::ChurchWidget(_) => {}
        SourceSpec::TestTone { freq_hz, level_dbfs } => {
            ui.label(RichText::new("Audio Calibration Tone Generator").strong().color(theme::gold()));
            ui.add(egui::Slider::new(freq_hz, 40.0..=16000.0).logarithmic(true).suffix(" Hz").text("Freq"));
            ui.add(egui::Slider::new(level_dbfs, -48.0..=-3.0).suffix(" dBFS").text("Level"));
            ui.horizontal(|ui| {
                if ui.small_button("1 kHz -20 dBFS").clicked() {
                    *freq_hz = 1000.0;
                    *level_dbfs = -20.0;
                }
                if ui.small_button("440 Hz -18 dBFS").clicked() {
                    *freq_hz = 440.0;
                    *level_dbfs = -18.0;
                }
            });
        }
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Deinterlace:");
        ui.selectable_value(&mut layer.video.deinterlace, DeinterlaceMode::None, "None");
        ui.selectable_value(&mut layer.video.deinterlace, DeinterlaceMode::Blend, "Blend");
    });
    ui.horizontal(|ui| {
        ui.label("Color Space:");
        ui.selectable_value(&mut layer.video.color_space, ColorSpaceMode::Default, "Default");
        ui.selectable_value(&mut layer.video.color_space, ColorSpaceMode::Rec601, "601");
        ui.selectable_value(&mut layer.video.color_space, ColorSpaceMode::Rec709, "709");
    });
}
