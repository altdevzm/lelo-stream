use crate::app::{DialogKind, WirecastApp};
use crate::icons;
use crate::theme;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use wc_core::{DisplayMode, TransitionKind, TransitionSpeed};
use wc_media::PlaybackCommand;

/// Wirecast 16.5.6 Dual Preview & Program Stage + Left/Right Audio Meters + Transition & Replay Bar
/// Exact structure from `rsrc/wirecast.xml` (`live_prev_container`)
pub fn draw_monitor_stage(app: &mut WirecastApp, ui: &mut Ui) {
    let meters = app.audio.meters_snapshot();
    let avail = ui.available_size();
    let stage_h = (avail.y - 44.0).max(180.0);

    ui.allocate_ui_with_layout(
        Vec2::new(avail.x, stage_h),
        egui::Layout::left_to_right(egui::Align::TOP),
        |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

            // Far-left subtle `»` reopen chevron when Inspector is collapsed (`preview_edit_panel_splitter_closed.svg`)
            if !app.inspector_open {
                let (c_rect, c_resp) = ui.allocate_exact_size(Vec2::new(16.0, stage_h), Sense::click());
                let col = if c_resp.hovered() {
                    theme::gold()
                } else {
                    Color32::from_rgb(168, 172, 184)
                };
                ui.painter_at(c_rect).text(
                    c_rect.center(),
                    Align2::CENTER_CENTER,
                    "»",
                    FontId::proportional(15.0),
                    col,
                );
                if c_resp
                    .on_hover_text("Open Shot Editor Inspector (Ctrl+E)")
                    .clicked()
                {
                    app.inspector_open = true;
                }
            }

            // 1. Left Preview Audio Meter (`vam_preview_audio_spacer`)
            if app.doc.show_master_audio {
                ui.vertical(|ui| {
                    ui.set_width(50.0);
                    let meter_h = (stage_h - 34.0).max(110.0);
                    theme::draw_vertical_audio_meter_strip(
                        ui,
                        meter_h,
                        meters.preview_meter.left_db,
                        meters.preview_meter.right_db,
                        &mut app.doc.master_audio.preview_volume,
                        -60.0,
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        let hp = app.doc.master_audio.preview_monitor_on;
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), Sense::click());
                        paint_audio_toggle_box(ui, r, resp.hovered(), hp, false);
                        icons::paint_headphones_icon(
                            &ui.painter_at(r),
                            r.center(),
                            if hp {
                                theme::gold()
                            } else {
                                Color32::from_rgb(154, 158, 170)
                            },
                        );
                        if resp
                            .on_hover_text("Toggle Preview Audio Monitoring")
                            .clicked()
                        {
                            app.doc.master_audio.preview_monitor_on = !hp;
                        }
                    });
                });
            }

            // 2. Center Dual Preview & Program Monitor Area
            let right_meter_w = if app.doc.show_master_audio { 68.0 } else { 4.0 };
            let center_w = (ui.available_width() - right_meter_w).max(200.0);
            ui.allocate_ui_with_layout(
                Vec2::new(center_w, stage_h),
                egui::Layout::left_to_right(egui::Align::TOP),
                |ui| {
                    let canvas_h = (stage_h - 28.0).max(130.0);
                    match app.doc.display_mode {
                        DisplayMode::PreviewAndLive => {
                            let split = app.preview_live_split.clamp(0.25, 0.75);
                            let splitter_w = 16.0;
                            let prev_w = ((center_w - splitter_w) * split).max(120.0);
                            let live_w = (center_w - splitter_w - prev_w).max(120.0);

                            draw_preview_monitor(app, ui, prev_w, canvas_h);

                            // Subtle Wirecast 3-line vertical splitter grip (`vam_preview_live_splitter_bar`, snaps 0.33/0.50/0.66)
                            let (srect, sresp) = ui.allocate_exact_size(
                                Vec2::new(splitter_w, canvas_h),
                                Sense::click_and_drag(),
                            );
                            if sresp.dragged() {
                                let delta = sresp.drag_delta().x / center_w.max(1.0);
                                let mut next = (app.preview_live_split + delta).clamp(0.25, 0.75);
                                for snap in [0.33, 0.50, 0.66] {
                                    if (next - snap).abs() < 0.015 {
                                        next = snap;
                                    }
                                }
                                app.preview_live_split = next;
                            }
                            let p = ui.painter_at(srect);
                            let cx = srect.center().x;
                            let cy = srect.center().y;
                            let grip_col = if sresp.hovered() || sresp.dragged() {
                                theme::gold()
                            } else {
                                Color32::from_rgb(96, 100, 112)
                            };
                            for dx in [-3.0_f32, 0.0, 3.0] {
                                p.line_segment(
                                    [Pos2::new(cx + dx, cy - 9.0), Pos2::new(cx + dx, cy + 9.0)],
                                    Stroke::new(1.0_f32, grip_col),
                                );
                            }

                            draw_program_monitor(app, ui, live_w, canvas_h);
                        }
                        DisplayMode::PreviewOnly => {
                            draw_preview_monitor(app, ui, center_w, canvas_h);
                        }
                        DisplayMode::LiveOnly => {
                            draw_program_monitor(app, ui, center_w, canvas_h);
                        }
                    }
                },
            );

            // 3. Right Master Audio Meter (`vam_master_audio_spacer`) + Wirecast 30x22 gold-outlined [🔊][🎧] buttons
            if app.doc.show_master_audio {
                ui.vertical(|ui| {
                    ui.set_width(64.0);
                    let meter_h = (stage_h - 34.0).max(110.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        theme::draw_vertical_audio_meter_strip(
                            ui,
                            meter_h,
                            meters.master_meter.left_db,
                            meters.master_meter.right_db,
                            &mut app.doc.master_audio.master_volume,
                            -60.0,
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        let muted = app.doc.master_audio.master_muted;
                        let (sr, sresp) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
                        paint_audio_toggle_box(ui, sr, sresp.hovered(), !muted, muted);
                        icons::paint_speaker_icon(
                            &ui.painter_at(sr),
                            sr.center(),
                            if muted {
                                theme::live_red()
                            } else {
                                theme::gold()
                            },
                            muted,
                        );
                        if sresp.on_hover_text("Mute / Unmute Master Live Output").clicked() {
                            app.doc.master_audio.master_muted = !muted;
                        }

                        let mon = app.doc.master_audio.master_monitor_on;
                        let (hr, hresp) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
                        paint_audio_toggle_box(ui, hr, hresp.hovered(), mon, false);
                        icons::paint_headphones_icon(
                            &ui.painter_at(hr),
                            hr.center(),
                            if mon {
                                theme::gold()
                            } else {
                                Color32::from_rgb(154, 158, 170)
                            },
                        );
                        if hresp
                            .on_hover_text("Toggle Master Live Headphone Monitor")
                            .clicked()
                        {
                            app.doc.master_audio.master_monitor_on = !mon;
                        }
                    });
                });
            }
        },
    );

    // 4. Center Transition, GO, Rendezvous & Instant Replay Bar (`wirecast.xml`)
    draw_transition_and_replay_bar(app, ui);
}

fn paint_audio_toggle_box(ui: &Ui, rect: Rect, hovered: bool, gold_active: bool, red_active: bool) {
    let p = ui.painter_at(rect);
    let fill = if hovered {
        Color32::from_rgb(54, 58, 68)
    } else {
        Color32::from_rgb(36, 39, 46)
    };
    p.rect_filled(rect, 2.5, fill);
    let border_col = if red_active {
        theme::live_red()
    } else if gold_active {
        theme::gold()
    } else {
        theme::border_color()
    };
    p.rect_stroke(rect, 2.5, Stroke::new(1.1_f32, border_col), StrokeKind::Inside);
}

fn draw_preview_monitor(app: &mut WirecastApp, ui: &mut Ui, width: f32, height: f32) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);

        let aspect = app.doc.canvas.width as f32 / app.doc.canvas.height.max(1) as f32;
        let (vw, vh) = fit_aspect(width - 4.0, height - 4.0, aspect);

        let (box_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let vp_rect = Rect::from_center_size(box_rect.center(), Vec2::new(vw, vh));

        let painter = ui.painter_at(box_rect);
        painter.rect_filled(vp_rect, 0.0, Color32::BLACK);

        if let Some(tex) = &app.preview_texture {
            painter.image(
                tex.id(),
                vp_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        // Compute selected layer screen rectangle inside Preview viewport for interactive 8-handle resize & rotate gizmo
        let sel_layer_rect = app.selected_shot_id.and_then(|sid| {
            app.doc.find_shot(sid).and_then(|(_, shot)| {
                shot.layers.get(app.selected_layer_index).map(|l| {
                    let cx = vp_rect.center().x + l.video.pos_x * (vw * 0.5);
                    let cy = vp_rect.center().y + l.video.pos_y * (vh * 0.5);
                    let lw = (vw * l.video.scale_x * l.video.uniform_scale).clamp(24.0, vw * 2.0);
                    let lh = (vh * l.video.scale_y * l.video.uniform_scale).clamp(24.0, vh * 2.0);
                    Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(lw, lh))
                })
            })
        });

        let gizmo_rect = sel_layer_rect.unwrap_or(vp_rect).intersect(vp_rect.expand(4.0));

        // Wirecast 8-handle transform gizmo + rotation dial when unlocked and a shot is selected
        if app.selected_shot_id.is_some() && !app.doc.lock_preview {
            icons::paint_preview_transform_gizmo(&painter, gizmo_rect);
        } else if app.preferences.show_preview_border {
            painter.rect_stroke(
                vp_rect,
                0.0,
                Stroke::new(1.0_f32, theme::live_green()),
                StrokeKind::Outside,
            );
        }

        // Live Chroma Key Eyedropper mode on Preview monitor!
        if app.chroma_eyedropper_active {
            let banner = Rect::from_min_size(vp_rect.left_top() + Vec2::new(6.0, 6.0), Vec2::new(235.0, 20.0));
            painter.rect_filled(banner, 2.0, Color32::from_rgba_unmultiplied(223, 155, 8, 230));
            painter.text(
                banner.center(),
                Align2::CENTER_CENTER,
                "EYEDROPPER: Click video to sample key color",
                FontId::proportional(10.5),
                Color32::BLACK,
            );
            let pick = ui.interact(vp_rect, ui.id().with("preview_eyedropper"), Sense::click());
            if pick.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if pick.clicked() {
                if let Some(pos) = pick.interact_pointer_pos() {
                    let u = ((pos.x - vp_rect.left()) / vw.max(1.0)).clamp(0.0, 1.0);
                    let v = ((pos.y - vp_rect.top()) / vh.max(1.0)).clamp(0.0, 1.0);
                    let sampled = app.compositor.sample_preview_rgb(u, v);
                    if let Some(sid) = app.selected_shot_id {
                        let li = app.selected_layer_index;
                        if let Some((_, shot)) = app.doc.find_shot_mut(sid) {
                            if let Some(layer) = shot.layers.get_mut(li) {
                                for f in &mut layer.filters {
                                    if let wc_core::VideoFilter::ChromaKey(ck) = f {
                                        ck.key_color = sampled;
                                        ck.enabled = true;
                                    }
                                }
                            }
                        }
                    }
                    app.chroma_eyedropper_active = false;
                    app.set_status(
                        format!("Sampled Chroma Key RGB({}, {}, {})", sampled[0], sampled[1], sampled[2]),
                        false,
                    );
                }
            }
        } else if !app.doc.lock_preview {
            // Interactive Preview Canvas: 8-Handle Resize + Center Rotation Dial `(×)──○` + Body Drag!
            let interact = ui.interact(
                vp_rect.expand(8.0),
                ui.id().with("preview_canvas_drag"),
                Sense::click_and_drag(),
            );
            let rot_handle_pos = Pos2::new(gizmo_rect.center().x + 27.5, gizmo_rect.center().y);
            let handles: [(Pos2, i8, i8); 8] = [
                (gizmo_rect.left_top(), -1, -1),
                (Pos2::new(gizmo_rect.center().x, gizmo_rect.top()), 0, -1),
                (gizmo_rect.right_top(), 1, -1),
                (Pos2::new(gizmo_rect.right(), gizmo_rect.center().y), 1, 0),
                (gizmo_rect.right_bottom(), 1, 1),
                (Pos2::new(gizmo_rect.center().x, gizmo_rect.bottom()), 0, 1),
                (gizmo_rect.left_bottom(), -1, 1),
                (Pos2::new(gizmo_rect.left(), gizmo_rect.center().y), -1, 0),
            ];

            if interact.drag_started() {
                if let Some(pos) = interact.interact_pointer_pos() {
                    let mut mode = crate::app::PreviewDragMode::Move;
                    if pos.distance(rot_handle_pos) <= 10.0 {
                        mode = crate::app::PreviewDragMode::Rotate;
                    } else {
                        for (hp, sx, sy) in handles {
                            if pos.distance(hp) <= 10.0 {
                                mode = crate::app::PreviewDragMode::ResizeCorner(sx, sy);
                                break;
                            }
                        }
                    }
                    app.preview_drag_mode = Some(mode);
                }
            }
            if interact.drag_stopped() {
                app.preview_drag_mode = None;
            }
            if interact.dragged() {
                if let Some(shot_id) = app.selected_shot_id {
                    let li = app.selected_layer_index;
                    let delta = interact.drag_delta();
                    let ptr_pos = interact.interact_pointer_pos();
                    let mode = app.preview_drag_mode.unwrap_or(crate::app::PreviewDragMode::Move);
                    if let Some((_, shot)) = app.doc.find_shot_mut(shot_id) {
                        if let Some(layer) = shot.layers.get_mut(li) {
                            if !layer.locked {
                                match mode {
                                    crate::app::PreviewDragMode::Move => {
                                        layer.video.pos_x += (delta.x / (vw * 0.5)).clamp(-0.5, 0.5);
                                        layer.video.pos_y += (delta.y / (vh * 0.5)).clamp(-0.5, 0.5);
                                        if app.preferences.snap_to_canvas {
                                            if layer.video.pos_x.abs() < 0.025 {
                                                layer.video.pos_x = 0.0;
                                            }
                                            if layer.video.pos_y.abs() < 0.025 {
                                                layer.video.pos_y = 0.0;
                                            }
                                        }
                                    }
                                    crate::app::PreviewDragMode::ResizeCorner(sx, sy) => {
                                        let dx_norm = (delta.x / vw.max(1.0)) * (sx as f32) * 2.0;
                                        let dy_norm = (delta.y / vh.max(1.0)) * (sy as f32) * 2.0;
                                        if layer.video.aspect_locked {
                                            let d = if sx != 0 { dx_norm } else { dy_norm };
                                            layer.video.scale_x = (layer.video.scale_x + d).clamp(0.05, 4.0);
                                            layer.video.scale_y = layer.video.scale_x;
                                        } else {
                                            if sx != 0 {
                                                layer.video.scale_x = (layer.video.scale_x + dx_norm).clamp(0.05, 4.0);
                                            }
                                            if sy != 0 {
                                                layer.video.scale_y = (layer.video.scale_y + dy_norm).clamp(0.05, 4.0);
                                            }
                                        }
                                    }
                                    crate::app::PreviewDragMode::Rotate => {
                                        if let Some(p) = ptr_pos {
                                            let c = gizmo_rect.center();
                                            let ang_deg = (p.y - c.y).atan2(p.x - c.x).to_degrees();
                                            layer.video.rot_z = (-ang_deg).clamp(-180.0, 180.0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // `vam_preview_media_region` (height: 24px) — Lock icon + Media playback scrub bar OR `• Preview` + monitor icon
        let left_margin = (vp_rect.left() - box_rect.left()).max(0.0);
        ui.horizontal(|ui| {
            ui.set_min_height(24.0);
            ui.add_space(left_margin);
            ui.allocate_ui(Vec2::new(vw, 24.0), |ui| {
                ui.horizontal(|ui| {
                    // `vam_preview_lock` padlock toggle
                    let (lr, lresp) = ui.allocate_exact_size(Vec2::new(16.0, 18.0), Sense::click());
                    icons::paint_padlock_icon(
                        &ui.painter_at(lr),
                        lr.center(),
                        app.doc.lock_preview,
                        if app.doc.lock_preview {
                            theme::gold()
                        } else if lresp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(122, 126, 138)
                        },
                    );
                    if lresp.on_hover_text("Lock / Unlock Preview Canvas Editing").clicked() {
                        app.doc.lock_preview = !app.doc.lock_preview;
                    }

                    let active_media_layer = app.selected_media_layer_id();
                    if let Some(lid) = active_media_layer {
                        let (pos, dur, playing) = app
                            .media
                            .playback_position_and_duration(lid)
                            .unwrap_or((0.0, 0.0, false));
                        if ui
                            .small_button(if playing { "⏸" } else { "▶" })
                            .on_hover_text("Play / Pause Preview Media")
                            .clicked()
                        {
                            app.media.send_playback(
                                lid,
                                if playing {
                                    PlaybackCommand::Pause
                                } else {
                                    PlaybackCommand::Play
                                },
                            );
                        }
                        let mut seek_val = pos as f32;
                        let max_d = (dur as f32).max(1.0);
                        ui.spacing_mut().slider_width = (vw - 180.0).max(40.0);
                        if ui
                            .add(egui::Slider::new(&mut seek_val, 0.0..=max_d).show_value(false))
                            .changed()
                        {
                            app.media
                                .send_playback(lid, PlaybackCommand::Seek(seek_val as f64));
                        }
                        // Slow motion speed selector (`vam_preview_slow_motion_btn` from wirecast.xml)
                        egui::ComboBox::from_id_salt("prev_spd_cb")
                            .width(44.0)
                            .selected_text(format!("{}x", app.preview_speed))
                            .show_ui(ui, |ui| {
                                for spd in [0.25_f32, 0.5, 1.0, 2.0] {
                                    if ui
                                        .selectable_label((app.preview_speed - spd).abs() < 0.01, format!("{spd}x"))
                                        .clicked()
                                    {
                                        app.preview_speed = spd;
                                        app.media.send_playback(lid, PlaybackCommand::SetSpeed(spd));
                                    }
                                }
                            });
                        ui.label(
                            RichText::new(theme::format_timecode(pos))
                                .monospace()
                                .size(10.5)
                                .color(Color32::WHITE),
                        );
                    } else {
                        let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                        ui.painter_at(dr).circle_filled(dr.center(), 2.5, theme::live_green());
                        ui.label(RichText::new("Preview").size(10.5).color(theme::text_muted()));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (mr, mresp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                        icons::paint_monitor_icon(
                            &ui.painter_at(mr),
                            mr.center(),
                            12.0,
                            if mresp.hovered() {
                                theme::gold()
                            } else {
                                Color32::from_rgb(168, 172, 182)
                            },
                        );
                        if mresp.on_hover_text("Toggle Multi-Viewer Output").clicked() {
                            app.show_multiviewer = !app.show_multiviewer;
                        }
                    });
                });
            });
        });
    });
}

fn draw_program_monitor(app: &mut WirecastApp, ui: &mut Ui, width: f32, height: f32) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);

        let aspect = app.doc.canvas.width as f32 / app.doc.canvas.height.max(1) as f32;
        let (vw, vh) = fit_aspect(width - 4.0, height - 4.0, aspect);

        let (box_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let vp_rect = Rect::from_center_size(box_rect.center(), Vec2::new(vw, vh));

        let painter = ui.painter_at(box_rect);
        let has_any_live = app
            .doc
            .master_layers
            .iter()
            .any(|ml| ml.visible && ml.live_shot_id.is_some());

        if !has_any_live {
            // Exact Wirecast 16.5.6 empty Program monitor canvas (#5C5F66 + bold white heading + translucent W emblem)
            painter.rect_filled(vp_rect, 0.0, Color32::from_rgb(92, 95, 102));
            painter.text(
                Pos2::new(vp_rect.center().x, vp_rect.top() + vp_rect.height() * 0.14),
                Align2::CENTER_CENTER,
                "Live Broadcast Area",
                theme::bold_font((vh * 0.078).clamp(14.0, 24.0)),
                Color32::from_rgb(242, 244, 248),
            );
            painter.text(
                Pos2::new(vp_rect.center().x, vp_rect.top() + vp_rect.height() * 0.255),
                Align2::CENTER_CENTER,
                "This area represents application output",
                FontId::proportional((vh * 0.052).clamp(10.5, 15.5)),
                Color32::from_rgb(224, 226, 232),
            );
            let logo_sz = (vh * 0.42).clamp(48.0, 128.0);
            let logo_rect = Rect::from_center_size(
                Pos2::new(vp_rect.center().x, vp_rect.top() + vp_rect.height() * 0.61),
                Vec2::splat(logo_sz),
            );
            if let Some(logo_tex) = &app.brand_logo_texture {
                painter.image(
                    logo_tex.id(),
                    logo_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 165),
                );
            } else {
                icons::paint_w_logo(
                    &painter,
                    logo_rect.center(),
                    (vh * 0.23).clamp(26.0, 66.0),
                    110,
                );
            }
        } else {
            painter.rect_filled(vp_rect, 0.0, Color32::BLACK);
            if let Some(tex) = &app.program_texture {
                painter.image(
                    tex.id(),
                    vp_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }

        if app.preferences.show_live_border {
            let live_outline = if has_any_live {
                theme::live_red()
            } else {
                Color32::from_rgb(104, 44, 34)
            };
            painter.rect_stroke(
                vp_rect,
                0.0,
                Stroke::new(1.0_f32, live_outline),
                StrokeKind::Outside,
            );
        }

        if let Some(frac) = app.active_transition_fraction {
            let bar_r = Rect::from_min_max(
                Pos2::new(vp_rect.left(), vp_rect.bottom() - 3.0),
                Pos2::new(vp_rect.left() + vp_rect.width() * frac, vp_rect.bottom()),
            );
            painter.rect_filled(bar_r, 0.0, theme::gold());
        }

        // `vam_live_indicator` (height: 24px): Snapshot camera + `• Live` on left; Countdown Clock + Gear on right
        let left_margin = (vp_rect.left() - box_rect.left()).max(0.0);
        ui.horizontal(|ui| {
            ui.set_min_height(24.0);
            ui.add_space(left_margin);
            ui.allocate_ui(Vec2::new(vw, 24.0), |ui| {
                ui.horizontal(|ui| {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::click());
                    icons::paint_camera_icon(
                        &ui.painter_at(cr),
                        cr.center(),
                        if cresp.hovered() {
                            theme::gold()
                        } else {
                            Color32::WHITE
                        },
                    );
                    if cresp
                        .on_hover_text("Create Live Program PNG Snapshot (Alt+C)")
                        .clicked()
                    {
                        app.cmd_take_live_snapshot();
                    }
                    // If a standalone Church overlay is active on top of Program, show a 1-click Clear pill
                    if app.church.live_slide.is_some() && !app.church.clear_livestream {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("✕ Clear Church Overlay")
                                        .size(9.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(165, 58, 28))
                                .min_size(Vec2::new(112.0, 17.0)),
                            )
                            .on_hover_text("Remove standalone Church presentation overlay from Program")
                            .clicked()
                        {
                            app.church.clear_live_output();
                        }
                    }

                    let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                    ui.painter_at(dr).circle_filled(dr.center(), 2.5, theme::live_red());
                    ui.label(RichText::new("Live").size(10.5).color(theme::text_muted()));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (gr, gresp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                        icons::paint_gear_icon(
                            &ui.painter_at(gr),
                            gr.center(),
                            5.5,
                            if gresp.hovered() {
                                theme::gold()
                            } else {
                                Color32::from_rgb(220, 224, 232)
                            },
                        );
                        let gresp = gresp.on_hover_text("Clock & Output Settings");
                        if gresp.clicked() {
                            app.open_dialog(DialogKind::OutputSettings);
                        }
                        gresp.context_menu(|ui| {
                            if ui.button("Output Settings... (Ctrl+Y)").clicked() {
                                app.open_dialog(DialogKind::OutputSettings);
                                ui.close_menu();
                            }
                            if ui.button("Output Statistics...").clicked() {
                                app.open_dialog(DialogKind::Statistics);
                                ui.close_menu();
                            }
                        });

                        let clock = chrono::Local::now().format("%H:%M:%S").to_string();
                        ui.label(
                            RichText::new(clock)
                                .monospace()
                                .size(11.5)
                                .color(Color32::WHITE),
                        );
                    });
                });
            });
        });
    });
}

/// Wirecast 16.5.6 Centered Transition, GO/Flip-Flop, Rendezvous & Replay Bar (`rsrc/wirecast.xml`)
fn draw_transition_and_replay_bar(app: &mut WirecastApp, ui: &mut Ui) {
    egui::Frame::NONE
        .fill(theme::main_bg())
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_min_height(34.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);

                let show_replay = app.replay.is_active() || app.replay.has_mark_in();
                let cluster_w = 160.0 + 96.0 + 64.0 + if show_replay { 226.0 } else { 0.0 };
                let left_pad = ((ui.available_width() - cluster_w) * 0.5).max(0.0);
                ui.add_space(left_pad);

                // Single Unified Transition Dropdown (Left-Click opens all 22 built-in transitions + Stingers!)
                let active_slot = app.doc.active_transition_slot.min(2);
                let current_tr = app.doc.transition_slots[active_slot];
                let current_lbl = match current_tr {
                    TransitionKind::Stinger(sid) => app
                        .doc
                        .stingers
                        .iter()
                        .find(|s| s.id == sid)
                        .map(|s| format!("Stinger: {}", s.name))
                        .unwrap_or_else(|| "Stinger".into()),
                    other => other.label().to_string(),
                };
                egui::ComboBox::from_id_salt("unified_transition_picker")
                    .selected_text(RichText::new(&current_lbl).strong().color(theme::gold()))
                    .width(152.0)
                    .show_ui(ui, |ui| {
                        ui.label(RichText::new("22 Built-in Transitions").strong().size(11.0).color(theme::gold()));
                        ui.separator();
                        for &tk in TransitionKind::builtin_all() {
                            if ui
                                .selectable_label(app.doc.transition_slots[active_slot] == tk, tk.label())
                                .clicked()
                            {
                                app.doc.transition_slots[active_slot] = tk;
                            }
                        }
                        if !app.doc.stingers.is_empty() {
                            ui.separator();
                            ui.label(RichText::new("Stinger Transitions").strong().size(11.0).color(theme::gold()));
                            for st in &app.doc.stingers {
                                let tk = TransitionKind::Stinger(st.id);
                                if ui
                                    .selectable_label(
                                        app.doc.transition_slots[active_slot] == tk,
                                        format!("Stinger: {}", st.name),
                                    )
                                    .clicked()
                                {
                                    app.doc.transition_slots[active_slot] = tk;
                                }
                            }
                        }
                    });

                // Transition Duration Control (0.1s .. 10.0s + quick 0.5s / 1s / 2s / 3s / 4s presets)
                let dur_resp = ui
                    .add(
                        egui::DragValue::new(&mut app.doc.transition_duration_secs)
                            .range(0.1..=10.0)
                            .speed(0.05)
                            .fixed_decimals(2)
                            .suffix(" s"),
                    )
                    .on_hover_text("Transition Duration in seconds (drag or right-click for presets: 0.5s, 1s, 2s, 3s, 4s)");
                dur_resp.context_menu(|ui| {
                    ui.label(RichText::new("Duration Presets").strong());
                    for &(lbl, secs) in &[
                        ("0.30 s (Fast)", 0.30_f32),
                        ("0.50 s", 0.50),
                        ("0.75 s (Normal)", 0.75),
                        ("1.00 s", 1.00),
                        ("2.00 s", 2.00),
                        ("3.00 s", 3.00),
                        ("4.00 s", 4.00),
                        ("5.00 s", 5.00),
                    ] {
                        if ui.button(lbl).clicked() {
                            app.doc.transition_duration_secs = secs;
                            ui.close_menu();
                        }
                    }
                });

                // Iconic Wirecast GO Button (`w4_go_up.svg` / `w4_go_up_flipflop.svg`, 60x27)
                let (go_rect, go_resp) = ui.allocate_exact_size(Vec2::new(60.0, 27.0), Sense::click());
                let p = ui.painter_at(go_rect);
                theme::paint_wirecast_bevel_box(&p, go_rect, false, go_resp.hovered(), None);
                if app.doc.flip_flop {
                    icons::paint_go_flipflop_arrow(&p, go_rect.center(), theme::text_primary(), app.doc.auto_live);
                } else {
                    icons::paint_go_arrow(&p, go_rect.center(), theme::text_primary(), app.doc.auto_live);
                }
                let go_resp = go_resp.on_hover_text(
                    "Go — Transition Preview to Live (Ctrl+G). Right-click for AutoLive, Swap & Speed.",
                );
                if go_resp.clicked() {
                    app.cmd_go_live();
                }
                go_resp.context_menu(|ui| {
                    ui.checkbox(&mut app.doc.auto_live, "AutoLive (Ctrl+L)");
                    ui.checkbox(&mut app.doc.flip_flop, "Live/Preview Swap (Ctrl+Alt+W)");
                    ui.separator();
                    ui.label(RichText::new("Transition Speed").strong());
                    for &spd in TransitionSpeed::all() {
                        if ui
                            .selectable_label(app.doc.transition_speed == spd, spd.label())
                            .clicked()
                        {
                            app.doc.transition_speed = spd;
                            ui.close_menu();
                        }
                    }
                });

                // Exact `replay_mark_group` from `wirecast.xml` when ISO/Replay is active
                if show_replay {
                    ui.add_space(6.0);
                    let mark_on = app.replay.has_mark_in();
                    let (mr, mresp) = ui.allocate_exact_size(Vec2::new(40.0, 28.0), Sense::click());
                    let mp = ui.painter_at(mr);
                    mp.rect_filled(mr, 3.0, Color32::from_rgb(42, 45, 54));
                    mp.rect_stroke(
                        mr,
                        3.0,
                        Stroke::new(1.0_f32, if mark_on { theme::gold() } else { theme::border_color() }),
                        StrokeKind::Inside,
                    );
                    icons::paint_mark_in_icon(&mp, mr.center(), if mark_on { theme::gold() } else { theme::text_primary() });
                    if mresp.on_hover_text("Replay Mark In").clicked() {
                        app.replay.mark_in();
                    }

                    // Timer pill (`Timer-button.svg`, 80x28)
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(36, 39, 46))
                        .stroke(Stroke::new(1.0_f32, theme::border_color()))
                        .corner_radius(3.0)
                        .inner_margin(egui::Margin::symmetric(6, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(theme::format_timecode(app.replay.mark_in_elapsed_secs()))
                                        .monospace()
                                        .size(11.0)
                                        .color(theme::text_primary()),
                                );
                                if ui.small_button("×").on_hover_text("Clear Replay Mark").clicked() {
                                    app.replay.clear_mark_in();
                                }
                            });
                        });

                    // Replay Gear (`replay_src_selection_btn`)
                    let (gr, gresp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
                    let gp = ui.painter_at(gr);
                    gp.rect_filled(gr, 3.0, Color32::from_rgb(42, 45, 54));
                    gp.rect_stroke(gr, 3.0, Stroke::new(1.0_f32, theme::border_color()), StrokeKind::Inside);
                    icons::paint_gear_icon(&gp, gr.center(), 6.0, theme::text_primary());
                    if gresp.on_hover_text("Configure Replay+ISO Settings").clicked() {
                        app.open_dialog(DialogKind::ReplayIsoSettings);
                    }

                    // Create Replay Shot (`create_replay_shot`, 42x28)
                    let (rr, rresp) = ui.allocate_exact_size(Vec2::new(42.0, 28.0), Sense::click());
                    let rp = ui.painter_at(rr);
                    rp.rect_filled(rr, 3.0, Color32::from_rgb(42, 45, 54));
                    rp.rect_stroke(
                        rr,
                        3.0,
                        Stroke::new(1.0_f32, if rresp.hovered() { theme::gold() } else { theme::border_color() }),
                        StrokeKind::Inside,
                    );
                    icons::paint_replay_icon(&rp, rr.center(), theme::text_primary());
                    if rresp.on_hover_text("Create Replay Shot (R)").clicked() {
                        app.cmd_create_replay_shot();
                    }
                }
            });
        });
}

fn fit_aspect(max_w: f32, max_h: f32, aspect: f32) -> (f32, f32) {
    if max_w / max_h.max(1.0) > aspect {
        (max_h * aspect, max_h)
    } else {
        (max_w, max_w / aspect.max(0.1))
    }
}
