use crate::app::{DialogKind, WirecastApp};
use crate::icons;
use crate::theme;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use uuid::Uuid;
use wc_core::{PlaylistCompletion, TransitionKind};

/// Wirecast 16.5.6 Bottom Shot Bin (`gui_vam_layer_area`, bg: #2D3039)
/// Exact `wirecast.xml` layout:
/// - `main_shot_bin_tab_area`: [Main Shot List] + open Playlist tabs + right-aligned zoom controls (50% / 100% / 200%)
/// - 5 Master Layers with thin 16px left `=` visibility handle
/// - Pure black `Clear Layer` card with stacked-diamonds + red X
/// - Rounded shot cards with Gold (Selected) / Red (Live) / Green (Preview) borders & overlay title strip
/// - Inline circular `(+)` Add Shot button right after the shots in every row
pub fn draw_shot_bin(app: &mut WirecastApp, ui: &mut Ui) {
    // Exact `main_shot_bin_tab_area` bar (always visible when playlists open OR sleek compact tab strip)
    if !app.open_playlist_tabs.is_empty() {
        egui::Frame::NONE
            .fill(Color32::from_rgb(36, 39, 46))
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let main_active = app.active_playlist_tab.is_none();
                    if ui
                        .selectable_label(main_active, RichText::new("  Main Shot List  ").strong())
                        .clicked()
                    {
                        app.active_playlist_tab = None;
                    }
                    let tabs = app.open_playlist_tabs.clone();
                    for pid in tabs {
                        let name = app
                            .doc
                            .find_shot(pid)
                            .map(|(_, s)| s.name.clone())
                            .unwrap_or_else(|| "Playlist".into());
                        let active = app.active_playlist_tab == Some(pid);
                        ui.horizontal(|ui| {
                            if ui.selectable_label(active, format!("Playlist: {name}")).clicked() {
                                app.active_playlist_tab = Some(pid);
                            }
                            if ui.small_button("×").clicked() {
                                app.open_playlist_tabs.retain(|&x| x != pid);
                                if app.active_playlist_tab == Some(pid) {
                                    app.active_playlist_tab = None;
                                }
                            }
                        });
                    }
                });
            });
    }

    // Inline Playlist Editor when a playlist tab is active
    if let Some(pid) = app.active_playlist_tab {
        draw_inline_playlist_editor(app, ui, pid);
        return;
    }

    let (base_w, base_h) = app.doc.shot_bin_zoom.card_size();
    let card_w = (base_w * 0.78).clamp(80.0, 168.0);
    let card_h = (base_h * 0.68).clamp(56.0, 110.0);
    let locked = app.doc.lock_msd;

    let mut select_shot_action: Option<(usize, Option<Uuid>, bool)> = None;
    let mut add_shot_layer: Option<usize> = None;
    let mut context_action: Option<ShotContextAction> = None;
    let mut drop_move_action: Option<(usize, Uuid, usize, Option<usize>)> = None; // (from_layer, shot_id, to_layer, insert_idx)
    let pointer_released = ui.input(|i| i.pointer.any_released());
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());

    egui::ScrollArea::vertical()
        .id_salt("shot_bin_vscroll")
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

            for layer_idx in 0..app.doc.master_layers.len() {
                let ml = &app.doc.master_layers[layer_idx];
                let ml_name = ml.name.clone();
                let ml_visible = ml.visible;
                let ml_locked = ml.locked;
                let ml_preview = ml.preview_shot_id;
                let ml_live = ml.live_shot_id;
                let ml_index = ml.index;
                let ml_role = ml.role_label.clone();
                let shots_snapshot: Vec<(Uuid, String, bool, bool, bool)> = ml
                    .shots
                    .iter()
                    .map(|s| {
                        let has_audio = s.layers.iter().any(|l| l.source.has_audio());
                        (s.id, s.name.clone(), s.is_playlist(), s.is_replay, has_audio)
                    })
                    .collect();

                let row_bg = if ml_visible {
                    theme::shot_bin_bg()
                } else {
                    Color32::from_rgb(33, 34, 40)
                };

                egui::Frame::NONE
                    .fill(row_bg)
                    .inner_margin(egui::Margin::symmetric(4, 6))
                    .show(ui, |ui| {
                        ui.set_min_height(card_h + 4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                            // Far-left layer strip: `=` visibility toggle, custom name, double-click or right-click to Rename / Lock / Remove
                            let is_renaming = app.renaming_master_layer == Some(layer_idx);
                            let mut remove_this_layer = false;
                            if is_renaming {
                                ui.vertical(|ui| {
                                    ui.set_width(116.0);
                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut app.rename_layer_buf)
                                            .desired_width(110.0),
                                    );
                                    let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                    ui.horizontal(|ui| {
                                        if ui.small_button("Save").clicked() || enter {
                                            let trimmed = app.rename_layer_buf.trim().to_string();
                                            if !trimmed.is_empty() {
                                                app.push_undo("Rename Master Layer");
                                                app.doc.master_layers[layer_idx].name = trimmed;
                                            }
                                            app.renaming_master_layer = None;
                                        }
                                        if ui.small_button("✕").clicked() || esc {
                                            app.renaming_master_layer = None;
                                        }
                                    });
                                });
                            } else {
                                let (h_rect, h_resp) =
                                    ui.allocate_exact_size(Vec2::new(66.0, card_h), Sense::click());
                                let hp = ui.painter_at(h_rect);
                                let hc = if !ml_visible {
                                    theme::live_red()
                                } else if h_resp.hovered() {
                                    theme::gold()
                                } else {
                                    Color32::from_rgb(132, 136, 148)
                                };
                                let top_y = h_rect.top() + 8.0;
                                hp.line_segment(
                                    [Pos2::new(h_rect.left() + 6.0, top_y), Pos2::new(h_rect.left() + 18.0, top_y)],
                                    Stroke::new(1.2_f32, hc),
                                );
                                hp.line_segment(
                                    [Pos2::new(h_rect.left() + 6.0, top_y + 3.4), Pos2::new(h_rect.left() + 18.0, top_y + 3.4)],
                                    Stroke::new(1.2_f32, hc),
                                );
                                hp.text(
                                    Pos2::new(h_rect.left() + 22.0, top_y + 1.5),
                                    Align2::LEFT_CENTER,
                                    format!("L{ml_index}"),
                                    FontId::proportional(9.5),
                                    hc,
                                );
                                let short_lbl: String = ml_name.chars().take(11).collect();
                                hp.text(
                                    Pos2::new(h_rect.left() + 5.0, h_rect.center().y + 4.0),
                                    Align2::LEFT_CENTER,
                                    short_lbl,
                                    FontId::proportional(10.0),
                                    if h_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(176, 180, 192) },
                                );
                                let h_resp = h_resp.on_hover_text(format!(
                                    "{ml_name} ({ml_role}) — {}\nClick: Toggle Visibility | Double-Click or Right-Click: Rename Layer",
                                    if ml_visible { "Visible" } else { "Hidden" }
                                ));
                                if h_resp.double_clicked() {
                                    app.renaming_master_layer = Some(layer_idx);
                                    app.rename_layer_buf = ml_name.clone();
                                } else if h_resp.clicked() {
                                    app.doc.master_layers[layer_idx].visible = !ml_visible;
                                }
                                h_resp.context_menu(|ui| {
                                    if ui.button("Rename Layer...").clicked() {
                                        app.renaming_master_layer = Some(layer_idx);
                                        app.rename_layer_buf = ml_name.clone();
                                        ui.close_menu();
                                    }
                                    if ui.button(if ml_visible { "Hide Layer" } else { "Show Layer" }).clicked() {
                                        app.doc.master_layers[layer_idx].visible = !ml_visible;
                                        ui.close_menu();
                                    }
                                    if ui.button(if ml_locked { "Unlock Layer" } else { "Lock Layer" }).clicked() {
                                        app.doc.master_layers[layer_idx].locked = !ml_locked;
                                        ui.close_menu();
                                    }
                                    if app.doc.master_layers.len() > 1 {
                                        ui.separator();
                                        if ui.button("Remove Layer").clicked() {
                                            remove_this_layer = true;
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                            if remove_this_layer {
                                app.cmd_remove_master_layer(layer_idx);
                                return;
                            }

                            // Horizontal Scrollable Shot Cards Row — fixed-height container prevents any card bottom clipping!
                            let row_avail_w = ui.available_width().max(120.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(row_avail_w, card_h + 6.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    egui::ScrollArea::horizontal()
                                        .id_salt(("layer_hscroll", layer_idx))
                                        .auto_shrink([false, true])
                                        .scroll_bar_visibility(
                                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                                        )
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.set_min_height(card_h);
                                                ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);

                                        // 1. Always-present pure black Clear Layer card
                                        let clear_is_prev = ml_preview.is_none();
                                        let clear_is_live = ml_live.is_none();
                                        let clear_resp = draw_shot_card(
                                            ui,
                                            card_w,
                                            card_h,
                                            "Clear Layer",
                                            None,
                                            clear_is_prev,
                                            clear_is_live,
                                            false,
                                            false,
                                            false,
                                            false,
                                            true,
                                        );
                                        if clear_resp.clicked() && !locked {
                                            select_shot_action = Some((layer_idx, None, false));
                                        }

                                        // 2. User Shots in this Master Layer (with true Drag-and-Drop reordering & cross-layer move!)
                                        for (shot_idx, (sid, sname, is_pl, is_replay, has_audio)) in shots_snapshot.into_iter().enumerate() {
                                            let is_prev = ml_preview == Some(sid);
                                            let is_live = ml_live == Some(sid);
                                            let is_selected = app.selected_shot_id == Some(sid);
                                            let thumb = app.shot_thumbnails.get(&sid);

                                            let resp = draw_shot_card(
                                                ui,
                                                card_w,
                                                card_h,
                                                &sname,
                                                thumb,
                                                is_prev,
                                                is_live,
                                                is_selected,
                                                is_pl,
                                                is_replay,
                                                has_audio,
                                                false,
                                            );

                                            if resp.drag_started() && !locked {
                                                app.dragging_shot = Some((layer_idx, sid));
                                            }
                                            if let Some((from_l, drag_sid)) = app.dragging_shot {
                                                if drag_sid != sid && pointer_pos.map(|pp| resp.rect.contains(pp)).unwrap_or(false) {
                                                    ui.painter().line_segment(
                                                        [resp.rect.left_top(), resp.rect.left_bottom()],
                                                        Stroke::new(3.0_f32, theme::gold()),
                                                    );
                                                    if pointer_released {
                                                        drop_move_action = Some((from_l, drag_sid, layer_idx, Some(shot_idx)));
                                                    }
                                                }
                                            }

                                            if resp.clicked() {
                                                select_shot_action = Some((layer_idx, Some(sid), false));
                                            }
                                            if resp.double_clicked() {
                                                select_shot_action = Some((layer_idx, Some(sid), true));
                                            }

                                            resp.context_menu(|ui| {
                                                if ui.button("Edit Shot (Ctrl+E)").clicked() {
                                                    context_action = Some(ShotContextAction::Edit(sid));
                                                    ui.close_menu();
                                                }
                                                if is_pl && ui.button("Open Playlist Editor").clicked() {
                                                    context_action = Some(ShotContextAction::OpenPlaylist(sid));
                                                    ui.close_menu();
                                                }
                                                if ui.button("Rename Shot... (Ctrl+R)").clicked() {
                                                    context_action = Some(ShotContextAction::Rename(sid));
                                                    ui.close_menu();
                                                }
                                                if ui.button("Duplicate Shot (Ctrl+D)").clicked() {
                                                    context_action = Some(ShotContextAction::Duplicate(layer_idx, sid));
                                                    ui.close_menu();
                                                }
                                                ui.menu_button("Merge with Shot...", |ui| {
                                                    let mut any_other = false;
                                                    for (ol_idx, oml) in app.doc.master_layers.iter().enumerate() {
                                                        for oshot in &oml.shots {
                                                            if oshot.id == sid {
                                                                continue;
                                                            }
                                                            any_other = true;
                                                            ui.menu_button(
                                                                format!("[L{}] {}", oml.index, oshot.name),
                                                                |ui| {
                                                                    if ui.button("Merge & Keep Original").clicked() {
                                                                        context_action = Some(ShotContextAction::MergeWith(
                                                                            layer_idx, sid, ol_idx, oshot.id, false,
                                                                        ));
                                                                        ui.close_menu();
                                                                    }
                                                                    if ui.button("Merge & Remove Original").clicked() {
                                                                        context_action = Some(ShotContextAction::MergeWith(
                                                                            layer_idx, sid, ol_idx, oshot.id, true,
                                                                        ));
                                                                        ui.close_menu();
                                                                    }
                                                                },
                                                            );
                                                        }
                                                    }
                                                    if !any_other {
                                                        ui.label(RichText::new("Add another shot (e.g. Audio or Overlay) to merge").color(theme::text_muted()));
                                                    }
                                                });
                                                ui.menu_button("Move to Layer", |ui| {
                                                    for target_l in 0..app.doc.master_layers.len() {
                                                        if target_l != layer_idx {
                                                            let tname = app.doc.master_layers[target_l].name.clone();
                                                            if ui.button(&tname).clicked() {
                                                                context_action = Some(ShotContextAction::MoveTo(
                                                                    layer_idx, sid, target_l,
                                                                ));
                                                                ui.close_menu();
                                                            }
                                                        }
                                                    }
                                                });
                                                ui.separator();
                                                if ui
                                                    .button(RichText::new("Delete Shot").color(theme::live_red()))
                                                    .clicked()
                                                {
                                                    context_action = Some(ShotContextAction::Delete(layer_idx, sid));
                                                    ui.close_menu();
                                                }
                                            });
                                        }

                                        // 3. Inline Circular `(+)` Add Shot Button (exact match to Screenshots 4 & 6!)
                                        if !locked {
                                            ui.add_space(6.0);
                                            let (add_rect, add_resp) =
                                                ui.allocate_exact_size(Vec2::new(34.0, card_h), Sense::click());
                                            icons::paint_add_shot_circle(
                                                &ui.painter_at(add_rect),
                                                add_rect.center(),
                                                add_resp.hovered(),
                                            );
                                            if add_resp
                                                .on_hover_text(format!("Add Shot to Main Layer {ml_index} ({ml_role})"))
                                                .clicked()
                                            {
                                                add_shot_layer = Some(layer_idx);
                                            }
                                            // Allow dropping a dragged shot at the end of any Master Layer row!
                                            if let Some((from_l, drag_sid)) = app.dragging_shot {
                                                if pointer_pos.map(|pp| add_rect.expand(24.0).contains(pp)).unwrap_or(false) {
                                                    ui.painter().line_segment(
                                                        [add_rect.left_top(), add_rect.left_bottom()],
                                                        Stroke::new(3.0_f32, theme::gold()),
                                                    );
                                                    if pointer_released {
                                                        drop_move_action = Some((from_l, drag_sid, layer_idx, None));
                                                    }
                                                }
                                            }
                                        }
                                    });
                                });
                                },
                            );
                        });
                    });

                // Crisp 1px horizontal divider between Master Layers
                let (drect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(drect, 0.0, theme::shot_bin_divider());
            }

            // Dynamic "+ Add Layer" bar at bottom of Master Layers (unlimited layers!)
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+ Add Layer")
                                .size(11.5)
                                .strong()
                                .color(theme::gold()),
                        )
                        .fill(Color32::from_rgb(38, 41, 49))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(76, 80, 92)))
                        .min_size(Vec2::new(104.0, 24.0)),
                    )
                    .on_hover_text("Add a new Master Layer row")
                    .clicked()
                {
                    app.cmd_add_master_layer();
                }
                if app.doc.master_layers.len() > 5 {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("- Remove Last Layer").size(11.0))
                                .fill(Color32::from_rgb(38, 41, 49))
                                .min_size(Vec2::new(130.0, 24.0)),
                        )
                        .clicked()
                    {
                        let last = app.doc.master_layers.len() - 1;
                        app.cmd_remove_master_layer(last);
                    }
                }
                ui.label(
                    RichText::new(format!("{} Master Layers", app.doc.master_layers.len()))
                        .size(10.5)
                        .color(theme::text_muted()),
                );
            });
            ui.add_space(4.0);
        });

    // Execute Shot Bin drag-and-drop move/reorder cleanly
    if let Some((from_l, drag_sid, to_l, insert_at)) = drop_move_action {
        app.push_undo("Reorder / Move Shot");
        if let Some(pos) = app.doc.master_layers[from_l]
            .shots
            .iter()
            .position(|s| s.id == drag_sid)
        {
            let shot = app.doc.master_layers[from_l].shots.remove(pos);
            if from_l != to_l {
                if app.doc.master_layers[from_l].preview_shot_id == Some(drag_sid) {
                    app.doc.master_layers[from_l].preview_shot_id = None;
                }
                if app.doc.master_layers[from_l].live_shot_id == Some(drag_sid) {
                    app.doc.master_layers[from_l].live_shot_id = None;
                }
            }
            let target_shots = &mut app.doc.master_layers[to_l].shots;
            match insert_at {
                Some(idx) => target_shots.insert(idx.min(target_shots.len()), shot),
                None => target_shots.push(shot),
            }
            app.set_status(format!("Moved shot to Main Layer {}", to_l + 1), false);
        }
        app.dragging_shot = None;
    } else if pointer_released && app.dragging_shot.is_some() {
        app.dragging_shot = None;
    }

    // Execute deferred shot actions cleanly
    if let Some((layer_idx, shot_opt, dbl)) = select_shot_action {
        let shift_ctrl = ui.input(|i| i.modifiers.shift && i.modifiers.ctrl);
        let immediate_live = app.doc.auto_live ^ shift_ctrl;

        app.doc.master_layers[layer_idx].preview_shot_id = shot_opt;
        if let Some(sid) = shot_opt {
            app.selected_shot_id = Some(sid);
            app.selected_layer_index = 0;
            if dbl {
                if app.doc.find_shot(sid).map(|(_, s)| s.is_playlist()).unwrap_or(false) {
                    if !app.open_playlist_tabs.contains(&sid) {
                        app.open_playlist_tabs.push(sid);
                    }
                    app.active_playlist_tab = Some(sid);
                } else {
                    app.inspector_open = true;
                    // If double-clicking a Church Bible / Song / Presentation / Announcement shot,
                    // open directly to the Left Side Panel's inline Source Properties controller!
                    let is_church_shot = app
                        .doc
                        .find_shot(sid)
                        .map(|(_, s)| {
                            s.layers
                                .iter()
                                .any(|l| matches!(l.source, wc_core::SourceSpec::ChurchWidget(_)))
                        })
                        .unwrap_or(false);
                    if is_church_shot {
                        app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                    }
                }
            }
        }
        if immediate_live {
            app.cmd_go_live();
        }
    }

    if let Some(li) = add_shot_layer {
        app.add_source_target_layer = li;
        app.add_source_target_shot = None;
        app.open_dialog(DialogKind::AddSource);
    }

    if let Some(act) = context_action {
        match act {
            ShotContextAction::Edit(sid) => {
                app.selected_shot_id = Some(sid);
                app.selected_layer_index = 0;
                app.inspector_open = true;
            }
            ShotContextAction::OpenPlaylist(sid) => {
                if !app.open_playlist_tabs.contains(&sid) {
                    app.open_playlist_tabs.push(sid);
                }
                app.active_playlist_tab = Some(sid);
            }
            ShotContextAction::Rename(sid) => {
                app.selected_shot_id = Some(sid);
                app.open_rename_selected_shot();
            }
            ShotContextAction::Duplicate(_li, sid) => {
                app.selected_shot_id = Some(sid);
                app.cmd_duplicate_selected_shot();
            }
            ShotContextAction::MoveTo(_from, sid, to) => {
                app.selected_shot_id = Some(sid);
                app.cmd_move_selected_shot_to_layer(to);
            }
            ShotContextAction::MergeWith(pl, pid, sl, sid2, rm) => {
                app.cmd_merge_shots(pl, pid, sl, sid2, rm);
            }
            ShotContextAction::Delete(_li, sid) => {
                app.selected_shot_id = Some(sid);
                app.cmd_delete_selected_shot();
            }
        }
    }
}

enum ShotContextAction {
    Edit(Uuid),
    OpenPlaylist(Uuid),
    Rename(Uuid),
    Duplicate(usize, Uuid),
    MoveTo(usize, Uuid, usize),
    MergeWith(usize, Uuid, usize, Uuid, bool),
    Delete(usize, Uuid),
}

#[allow(clippy::too_many_arguments)]
fn draw_shot_card(
    ui: &mut Ui,
    w: f32,
    h: f32,
    title: &str,
    thumb: Option<&egui::TextureHandle>,
    is_preview: bool,
    is_live: bool,
    is_selected: bool,
    is_playlist: bool,
    is_replay: bool,
    has_audio: bool,
    is_clear_layer: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    let cr = 4.0;

    // Pure black card canvas (Screenshots 1, 2, 4, 5, 6, 7)
    p.rect_filled(rect, cr, Color32::BLACK);

    let inner = rect.shrink(1.5);
    let label_h = 17.0;
    let label_rect = Rect::from_min_max(
        Pos2::new(inner.left(), inner.bottom() - label_h),
        inner.max,
    );

    if is_clear_layer {
        let icon_center = Pos2::new(inner.center().x, inner.top() + (inner.height() - label_h) * 0.52);
        icons::paint_clear_layer_icon(&p, icon_center, (h / 76.0).clamp(0.75, 1.35));
    } else if let Some(tex) = thumb {
        p.image(
            tex.id(),
            inner,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    // Wirecast semi-transparent bottom overlay title bar (Screenshots 1, 2, 4, 6):
    // Clear Layer stays clean subtle dark charcoal unless a real live/preview difference exists;
    // Live shots show deep crimson strip, Preview shots show dark emerald strip.
    let bar_fill = if is_clear_layer {
        if is_preview && !is_live {
            Color32::from_rgba_unmultiplied(28, 62, 50, 200)
        } else if is_live && !is_preview {
            Color32::from_rgba_unmultiplied(128, 34, 18, 200)
        } else {
            Color32::from_rgba_unmultiplied(12, 14, 18, 185)
        }
    } else if is_live {
        Color32::from_rgba_unmultiplied(166, 38, 18, 215)
    } else if is_preview {
        Color32::from_rgba_unmultiplied(32, 92, 54, 210)
    } else {
        Color32::from_rgba_unmultiplied(12, 14, 18, 195)
    };
    p.rect_filled(label_rect, 0.0, bar_fill);

    // Optional small tally dot inside bottom bar + crisp white title text
    let mut text_x = label_rect.left() + 5.0;
    if is_live && !is_clear_layer {
        p.circle_filled(Pos2::new(text_x + 2.5, label_rect.center().y), 2.3, Color32::from_rgb(255, 110, 90));
        text_x += 8.0;
    } else if is_preview && !is_clear_layer {
        p.circle_filled(Pos2::new(text_x + 2.5, label_rect.center().y), 2.3, theme::live_green());
        text_x += 8.0;
    }

    let mut short_title = title.to_string();
    let max_chars = ((w - 22.0) / 5.6).max(8.0) as usize;
    if short_title.chars().count() > max_chars {
        short_title = short_title.chars().take(max_chars.saturating_sub(1)).collect();
        short_title.push('…');
    }
    p.text(
        Pos2::new(text_x, label_rect.center().y),
        Align2::LEFT_CENTER,
        short_title,
        FontId::proportional(10.0),
        Color32::from_rgb(235, 237, 242),
    );

    // Hover gear badge on bottom-right (Screenshot 6)
    if resp.hovered() && !is_clear_layer {
        icons::paint_gear_icon(
            &p,
            Pos2::new(label_rect.right() - 8.0, label_rect.center().y),
            4.2,
            Color32::from_rgb(220, 224, 232),
        );
    }

    // Subtle top-right badge for Playlist / Replay / Audio
    if is_playlist {
        p.text(
            inner.right_top() + Vec2::new(-4.0, 3.0),
            Align2::RIGHT_TOP,
            "PL",
            FontId::proportional(9.0),
            Color32::from_rgb(185, 148, 255),
        );
    } else if is_replay {
        p.text(
            inner.right_top() + Vec2::new(-4.0, 3.0),
            Align2::RIGHT_TOP,
            "REPLAY",
            FontId::proportional(8.5),
            theme::gold(),
        );
    } else if has_audio && !is_clear_layer {
        icons::paint_speaker_icon(
            &p,
            inner.right_top() + Vec2::new(-10.0, 9.0),
            theme::live_green(),
            false,
        );
    }

    // Outer tally border matching Wirecast screenshots:
    // Clear Layer stays crisp subtle dark border when both preview & live are clear (Screenshots 1, 3, 4),
    // emerald when preview-only clear, crimson when live-only clear.
    let stroke = if is_clear_layer {
        if is_preview && !is_live {
            Stroke::new(1.5_f32, Color32::from_rgb(52, 138, 96))
        } else if is_live && !is_preview {
            Stroke::new(1.8_f32, Color32::from_rgb(186, 52, 22))
        } else if resp.hovered() {
            Stroke::new(1.2_f32, Color32::from_rgb(104, 108, 120))
        } else {
            Stroke::new(1.0_f32, Color32::from_rgb(38, 41, 48))
        }
    } else if is_selected {
        Stroke::new(2.0_f32, Color32::from_rgb(238, 194, 24))
    } else if is_live {
        Stroke::new(2.0_f32, theme::live_red())
    } else if is_preview {
        Stroke::new(1.8_f32, theme::live_green())
    } else if resp.hovered() {
        Stroke::new(1.3_f32, Color32::from_rgb(128, 132, 146))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(56, 59, 68))
    };
    p.rect_stroke(rect, cr, stroke, StrokeKind::Inside);

    resp
}

fn draw_inline_playlist_editor(app: &mut WirecastApp, ui: &mut Ui, playlist_shot_id: Uuid) {
    let Some((_, shot)) = app.doc.find_shot_mut(playlist_shot_id) else {
        app.active_playlist_tab = None;
        return;
    };
    let Some(pl) = &mut shot.playlist else {
        return;
    };

    egui::ScrollArea::horizontal()
        .id_salt("playlist_items_scroll")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("+ Add Media\nto Playlist").min_size(Vec2::new(94.0, 74.0)))
                    .clicked()
                {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("Media", &["mp4", "mkv", "mov", "webm", "png", "jpg", "jpeg"])
                        .pick_files()
                    {
                        for f in files {
                            let path_str = f.to_string_lossy().to_string();
                            let name = f
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Clip")
                                .to_string();
                            let is_img = matches!(
                                f.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()).as_deref(),
                                Some("png" | "jpg" | "jpeg" | "webp" | "bmp")
                            );
                            let dur = if is_img {
                                6.0
                            } else {
                                wc_media::probe_media_duration(&f).unwrap_or(15.0)
                            };
                            pl.items.push(wc_core::PlaylistItem {
                                id: Uuid::new_v4(),
                                name,
                                source: wc_core::SourceSpec::MediaFile {
                                    path: path_str,
                                    kind: if is_img {
                                        wc_core::MediaKind::Image
                                    } else {
                                        wc_core::MediaKind::Video
                                    },
                                },
                                duration_secs: dur,
                            });
                        }
                    }
                }

                let mut del_idx = None;
                for (i, item) in pl.items.iter().enumerate() {
                    let active = i == pl.active_index;
                    egui::Frame::NONE
                        .fill(if active {
                            Color32::from_rgb(64, 42, 108)
                        } else {
                            theme::textfield_bg()
                        })
                        .stroke(Stroke::new(
                            if active { 2.0_f32 } else { 1.0_f32 },
                            if active { theme::gold() } else { theme::border_color() },
                        ))
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(118.0, 68.0));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(format!("#{} {}", i + 1, item.name)).strong().size(11.0));
                                ui.label(
                                    RichText::new(theme::format_timecode(item.duration_secs))
                                        .monospace()
                                        .size(10.5)
                                        .color(theme::text_muted()),
                                );
                                ui.horizontal(|ui| {
                                    if ui.small_button("Play").clicked() {
                                        pl.active_index = i;
                                        pl.elapsed_in_item_secs = 0.0;
                                    }
                                    if ui.small_button("✕").clicked() {
                                        del_idx = Some(i);
                                    }
                                });
                            });
                        });
                }
                if let Some(di) = del_idx {
                    pl.items.remove(di);
                    if pl.active_index >= pl.items.len() {
                        pl.active_index = 0;
                    }
                }
            });
        });

    ui.separator();

    let total_dur: f64 = pl.items.iter().map(|i| i.duration_secs).sum();
    ui.horizontal(|ui| {
        ui.label(format!("Total Shots: {}", pl.items.len()));
        ui.separator();
        ui.label(format!("Duration: {}", theme::format_timecode(total_dur)));
        ui.separator();
        ui.checkbox(&mut pl.remember_position, "Resume");
        ui.checkbox(&mut pl.shuffle, "Shuffle");
        ui.separator();
        if ui.button("Prev").clicked() && !pl.items.is_empty() {
            pl.active_index = (pl.active_index + pl.items.len() - 1) % pl.items.len();
            pl.elapsed_in_item_secs = 0.0;
        }
        if ui.button("Next").clicked() && !pl.items.is_empty() {
            pl.active_index = (pl.active_index + 1) % pl.items.len();
            pl.elapsed_in_item_secs = 0.0;
        }
        egui::ComboBox::from_id_salt("pl_complete_cb")
            .selected_text(format!("End: {:?}", pl.completion))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pl.completion, PlaylistCompletion::Loop, "Loop");
                ui.selectable_value(&mut pl.completion, PlaylistCompletion::Hold, "Hold");
                ui.selectable_value(&mut pl.completion, PlaylistCompletion::Remove, "Remove");
            });
        egui::ComboBox::from_id_salt("pl_trans_cb")
            .selected_text(pl.transition.label())
            .show_ui(ui, |ui| {
                for &t in TransitionKind::builtin_all() {
                    ui.selectable_value(&mut pl.transition, t, t.label());
                }
            });
    });
}
