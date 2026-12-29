use crate::app::WirecastApp;
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use uuid::Uuid;
use wc_core::{
    AnimatableProperty, ClipTransition, EditTool, KeyframeInterpolation, MediaKind,
    TimelineTrackKind, TransitionKind, format_smpte_timecode,
};

/// Complete Non-Linear Video Editor (`Edit` Workspace)
/// Runs independently of any active live broadcast so editing never interrupts ON AIR output.
pub fn draw_nle_edit_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    let avail_h = (ui.available_height() - 2.0).max(180.0);

    // Top NLE Editing Toolbar & Frame-Accurate Transport
    draw_nle_toolbar(app, ui);

    let body_h = (avail_h - 36.0).max(140.0);
    let bin_w = 236.0;
    let insp_w = 248.0;
    let timeline_w = (ui.available_width() - bin_w - insp_w - 22.0).max(260.0);

    ui.horizontal_top(|ui| {
        // 1. LEFT: Media Bin (Folders, Search, ffprobe Metadata, Missing Relink, 1-Click Proxies)
        ui.vertical(|ui| {
            ui.set_width(bin_w);
            ui.set_min_height(body_h);
            draw_media_bin_panel(app, ui, body_h);
        });

        ui.separator();

        // 2. CENTER: Interactive Multi-Track Timeline Canvas (Ruler + V/A/G/ADJ Tracks + Waveforms + Blade/Trim)
        ui.vertical(|ui| {
            ui.set_width(timeline_w);
            ui.set_min_height(body_h);
            draw_timeline_canvas(app, ui, body_h);
        });

        ui.separator();

        // 3. RIGHT: Selected Clip Inspector, Transitions & Keyframe Bezier Curve Editor
        ui.vertical(|ui| {
            ui.set_width(insp_w);
            ui.set_min_height(body_h);
            draw_clip_inspector_panel(app, ui, body_h);
        });
    });
}

fn draw_nle_toolbar(app: &mut WirecastApp, ui: &mut Ui) {
    egui::Frame::NONE
        .fill(Color32::from_rgb(35, 38, 46))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 26, 32)))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                ui.label(
                    RichText::new("NLE EDITOR")
                        .font(theme::bold_font(11.0))
                        .color(theme::gold()),
                );
                ui.separator();

                // Editing Tools
                for &tool in &[
                    EditTool::Select,
                    EditTool::Blade,
                    EditTool::Trim,
                    EditTool::Ripple,
                    EditTool::Roll,
                    EditTool::Slip,
                    EditTool::Slide,
                ] {
                    let active = app.nle_active_tool == tool;
                    let btn = egui::Button::new(
                        RichText::new(tool.label()).size(10.0).color(if active {
                            Color32::from_rgb(20, 22, 28)
                        } else {
                            theme::text_primary()
                        }),
                    )
                    .fill(if active {
                        theme::gold()
                    } else {
                        Color32::from_rgb(48, 52, 62)
                    });
                    if ui.add(btn).clicked() {
                        app.nle_active_tool = tool;
                    }
                }

                ui.separator();

                // Frame-Accurate Transport & Timecode
                let fps = app.doc.timeline.fps;
                if ui.small_button("|◀").on_hover_text("Jump to Start").clicked() {
                    app.doc.timeline.playhead_secs = 0.0;
                }
                if ui.small_button("◀").on_hover_text("Step Back 1 Frame").clicked() {
                    app.doc.timeline.playing = false;
                    app.doc.timeline.step_frames(-1);
                }
                let play_lbl = if app.doc.timeline.playing { "❚❚" } else { "▶" };
                if ui
                    .add(
                        egui::Button::new(RichText::new(play_lbl).size(10.5))
                            .fill(if app.doc.timeline.playing {
                                theme::live_green()
                            } else {
                                Color32::from_rgb(56, 60, 72)
                            }),
                    )
                    .on_hover_text("Play / Pause Timeline (never interrupts Live Broadcast)")
                    .clicked()
                {
                    app.doc.timeline.playing = !app.doc.timeline.playing;
                }
                if ui.small_button("▶").on_hover_text("Step Forward 1 Frame").clicked() {
                    app.doc.timeline.playing = false;
                    app.doc.timeline.step_frames(1);
                }

                let tc = format_smpte_timecode(app.doc.timeline.playhead_secs, fps);
                egui::Frame::NONE
                    .fill(Color32::from_rgb(20, 22, 28))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(66, 70, 82)))
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{tc}  ({fps}fps)"))
                                .monospace()
                                .size(10.5)
                                .color(theme::gold()),
                        );
                    });

                ui.separator();

                // Mark In / Out, Split, Ripple Delete, Snap, Proxy, Zoom
                if ui.small_button("In").on_hover_text("Set Range In Point at Playhead").clicked() {
                    app.doc.timeline.in_point_secs = Some(app.doc.timeline.playhead_secs);
                }
                if ui.small_button("Out").on_hover_text("Set Range Out Point at Playhead").clicked() {
                    app.doc.timeline.out_point_secs = Some(app.doc.timeline.playhead_secs);
                }
                if ui.small_button("Split").on_hover_text("Split selected clip at Playhead").clicked() {
                    app.cmd_nle_split_selected_at_playhead();
                }
                if ui
                    .small_button("Ripple Del")
                    .on_hover_text("Delete selected clip and close gap")
                    .clicked()
                {
                    app.cmd_nle_delete_selected_clip(true);
                }

                ui.checkbox(&mut app.doc.timeline.snapping, RichText::new("Snap").size(10.0));
                ui.checkbox(&mut app.doc.timeline.use_proxies, RichText::new("Proxies").size(10.0));

                if ui.small_button("−").on_hover_text("Zoom Out Timeline").clicked() {
                    app.doc.timeline.zoom_px_per_sec =
                        (app.doc.timeline.zoom_px_per_sec * 0.75).clamp(12.0, 240.0);
                }
                if ui.small_button("+").on_hover_text("Zoom In Timeline").clicked() {
                    app.doc.timeline.zoom_px_per_sec =
                        (app.doc.timeline.zoom_px_per_sec * 1.33).clamp(12.0, 240.0);
                }

                // Add Track shortcuts
                if ui.small_button("+V").on_hover_text("Add Video Track").clicked() {
                    app.doc.timeline.add_track(TimelineTrackKind::Video);
                }
                if ui.small_button("+A").on_hover_text("Add Audio Track").clicked() {
                    app.doc.timeline.add_track(TimelineTrackKind::Audio);
                }
                if ui.small_button("+G").on_hover_text("Add Graphics Track").clicked() {
                    app.doc.timeline.add_track(TimelineTrackKind::Graphics);
                }

                ui.separator();
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Export...")
                                .size(10.5)
                                .strong()
                                .color(Color32::from_rgb(20, 22, 28)),
                        )
                        .fill(theme::gold()),
                    )
                    .on_hover_text("Open Background Export & Render Queue (MP4/MOV/MKV/WebM/WAV/FLAC)")
                    .clicked()
                {
                    app.open_dialog(crate::app::DialogKind::RenderQueue);
                }
            });
        });
}

fn draw_media_bin_panel(app: &mut WirecastApp, ui: &mut Ui, body_h: f32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("MEDIA BIN ({})", app.doc.media_bin.len()))
                .font(theme::bold_font(10.5))
                .color(theme::gold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("+ Import...").clicked() {
                app.cmd_import_media_to_bin();
            }
        });
    });

    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.nle_bin_search)
                .hint_text("Search bin...")
                .desired_width(120.0),
        );
        egui::ComboBox::from_id_salt("nle_bin_folder")
            .width(96.0)
            .selected_text(&app.nle_bin_folder)
            .show_ui(ui, |ui| {
                for f in ["All", "Imported", "Live Recording", "Instant Replay"] {
                    ui.selectable_value(&mut app.nle_bin_folder, f.into(), f);
                }
            });
    });

    ui.separator();

    let search_q = app.nle_bin_search.trim().to_lowercase();
    let folder_filter = app.nle_bin_folder.clone();
    let mut add_to_tl: Option<Uuid> = None;
    let mut make_proxy: Option<Uuid> = None;
    let mut relink_id: Option<Uuid> = None;
    let mut remove_id: Option<Uuid> = None;

    egui::ScrollArea::vertical()
        .id_salt("nle_media_bin_scroll")
        .max_height((body_h - 62.0).max(80.0))
        .show(ui, |ui| {
            if app.doc.media_bin.is_empty() {
                ui.add_space(16.0);
                ui.label(
                    RichText::new("Media Bin is empty.\nClick '+ Import...' to add videos, audio, or images.\n\nLive Recordings & Instant Replay clips are also auto-imported here!")
                        .size(10.5)
                        .color(theme::text_muted()),
                );
            }
            for item in &app.doc.media_bin {
                if folder_filter != "All" && item.origin != folder_filter && item.folder != folder_filter {
                    continue;
                }
                if !search_q.is_empty() && !item.name.to_lowercase().contains(&search_q) {
                    continue;
                }
                let exists = std::path::Path::new(&item.path).exists();
                let kind_tag = match item.kind {
                    MediaKind::Video => ("VID", Color32::from_rgb(66, 134, 212)),
                    MediaKind::Audio => ("AUD", Color32::from_rgb(58, 168, 118)),
                    MediaKind::Image => ("IMG", Color32::from_rgb(216, 148, 42)),
                };
                egui::Frame::NONE
                    .fill(Color32::from_rgb(40, 43, 52))
                    .stroke(Stroke::new(
                        1.0_f32,
                        if !exists {
                            theme::live_red()
                        } else {
                            Color32::from_rgb(58, 62, 74)
                        },
                    ))
                    .corner_radius(3.0)
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(kind_tag.0).strong().size(9.0).color(kind_tag.1));
                            ui.add(
                                egui::Label::new(RichText::new(&item.name).size(10.5).strong())
                                    .truncate(),
                            );
                        });
                        let meta = if item.kind == MediaKind::Audio {
                            format!(
                                "{}ch · {} · {}",
                                item.audio_channels,
                                format_smpte_timecode(item.duration_secs, app.doc.timeline.fps),
                                item.origin
                            )
                        } else {
                            format!(
                                "{}x{} · {:.0}fps · {}",
                                item.width,
                                item.height,
                                item.fps,
                                format_smpte_timecode(item.duration_secs, app.doc.timeline.fps)
                            )
                        };
                        ui.label(RichText::new(meta).size(9.5).color(theme::text_muted()));

                        ui.horizontal(|ui| {
                            if ui.small_button("+ Timeline").clicked() {
                                add_to_tl = Some(item.id);
                            }
                            if !exists {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Relink").size(9.5).color(Color32::WHITE),
                                        )
                                        .fill(theme::live_red()),
                                    )
                                    .clicked()
                                {
                                    relink_id = Some(item.id);
                                }
                            } else if item.kind == MediaKind::Video {
                                if item.proxy_path.is_some() {
                                    ui.label(
                                        RichText::new("PROXY")
                                            .size(9.0)
                                            .strong()
                                            .color(theme::live_green()),
                                    );
                                } else if ui.small_button("Proxy").clicked() {
                                    make_proxy = Some(item.id);
                                }
                            }
                            if ui.small_button("✕").clicked() {
                                remove_id = Some(item.id);
                            }
                        });
                    });
                ui.add_space(3.0);
            }
        });

    if let Some(id) = add_to_tl {
        app.cmd_send_bin_item_to_timeline(id);
    }
    if let Some(id) = make_proxy {
        app.cmd_generate_proxy_for_bin_item(id);
    }
    if let Some(id) = relink_id {
        app.cmd_relink_missing_bin_item(id);
    }
    if let Some(id) = remove_id {
        app.doc.media_bin.retain(|b| b.id != id);
    }
}

fn draw_timeline_canvas(app: &mut WirecastApp, ui: &mut Ui, body_h: f32) {
    let header_w = 136.0;
    let ruler_h = 22.0;
    let pps = app.doc.timeline.zoom_px_per_sec.max(10.0);
    let total_secs = app.doc.timeline.total_duration_secs().max(30.0) + 15.0;
    let lane_w = (total_secs as f32 * pps).max(ui.available_width() - header_w - 16.0);
    let fps = app.doc.timeline.fps;
    let active_tool = app.nle_active_tool;

    let mut split_req: Option<(usize, Uuid, f64)> = None;
    let mut drag_move_req: Option<(usize, Uuid, f64)> = None;
    let mut slip_req: Option<(usize, Uuid, f64)> = None;
    let mut slide_req: Option<(usize, Uuid, f64)> = None;
    let mut trim_left_req: Option<(usize, Uuid, f64)> = None;
    let mut trim_right_req: Option<(usize, Uuid, f64)> = None;

    egui::ScrollArea::both()
        .id_salt("nle_timeline_scroll")
        .max_height((body_h - 4.0).max(100.0))
        .show(ui, |ui| {
            // 1. Timecode Ruler Row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(header_w, ruler_h), Sense::hover());
                let hp = ui.painter_at(hdr_r);
                hp.rect_filled(hdr_r, 0.0, Color32::from_rgb(30, 33, 40));
                hp.text(
                    hdr_r.center(),
                    egui::Align2::CENTER_CENTER,
                    &app.doc.timeline.name,
                    egui::FontId::proportional(10.0),
                    theme::text_muted(),
                );

                let (ruler_rect, ruler_resp) =
                    ui.allocate_exact_size(Vec2::new(lane_w, ruler_h), Sense::click_and_drag());
                let rp = ui.painter_at(ruler_rect);
                rp.rect_filled(ruler_rect, 0.0, Color32::from_rgb(24, 26, 32));
                rp.line_segment(
                    [ruler_rect.left_bottom(), ruler_rect.right_bottom()],
                    Stroke::new(1.0_f32, Color32::from_rgb(66, 70, 82)),
                );

                // In/Out Range Highlight
                if let (Some(in_s), Some(out_s)) = (
                    app.doc.timeline.in_point_secs,
                    app.doc.timeline.out_point_secs,
                ) {
                    if out_s > in_s {
                        let x0 = ruler_rect.left() + in_s as f32 * pps;
                        let x1 = ruler_rect.left() + out_s as f32 * pps;
                        rp.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(x0, ruler_rect.top()),
                                Pos2::new(x1, ruler_rect.bottom()),
                            ),
                            0.0,
                            Color32::from_rgba_unmultiplied(223, 155, 8, 55),
                        );
                    }
                }

                // Tick marks every 1s / 5s depending on zoom
                let step_secs = if pps >= 60.0 {
                    1
                } else if pps >= 25.0 {
                    2
                } else {
                    5
                };
                let mut sec = 0usize;
                while (sec as f32) * pps < lane_w {
                    let x = ruler_rect.left() + sec as f32 * pps;
                    rp.line_segment(
                        [
                            Pos2::new(x, ruler_rect.bottom() - 8.0),
                            Pos2::new(x, ruler_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgb(96, 100, 114)),
                    );
                    rp.text(
                        Pos2::new(x + 3.0, ruler_rect.top() + 3.0),
                        egui::Align2::LEFT_TOP,
                        format_smpte_timecode(sec as f64, fps),
                        egui::FontId::monospace(8.5),
                        Color32::from_rgb(138, 142, 156),
                    );
                    sec += step_secs;
                }

                // Scrub playhead on click/drag
                if ruler_resp.clicked() || ruler_resp.dragged() {
                    if let Some(pos) = ruler_resp.interact_pointer_pos() {
                        let t = ((pos.x - ruler_rect.left()) / pps).max(0.0) as f64;
                        app.doc.timeline.playhead_secs = t;
                    }
                }

                // Red Playhead Triangle on Ruler
                let px = ruler_rect.left() + app.doc.timeline.playhead_secs as f32 * pps;
                rp.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(px - 5.0, ruler_rect.top()),
                        Pos2::new(px + 5.0, ruler_rect.top()),
                        Pos2::new(px, ruler_rect.bottom()),
                    ],
                    theme::live_red(),
                    Stroke::NONE,
                ));
            });

            // 2. Track Rows
            let playhead_secs = app.doc.timeline.playhead_secs;
            for ti in 0..app.doc.timeline.tracks.len() {
                let row_h = app.doc.timeline.tracks[ti].height_px.clamp(32.0, 90.0);
                let track_kind = app.doc.timeline.tracks[ti].kind;
                let track_col = track_kind.default_color();
                let track_accent = Color32::from_rgb(track_col[0], track_col[1], track_col[2]);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // Track Header
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(36, 39, 47))
                        .stroke(Stroke::new(0.8_f32, Color32::from_rgb(24, 26, 32)))
                        .inner_margin(egui::Margin::symmetric(5, 3))
                        .show(ui, |ui| {
                            ui.set_width(header_w - 10.0);
                            ui.set_min_height(row_h - 6.0);
                            let tr = &mut app.doc.timeline.tracks[ti];
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(tr.kind.prefix())
                                        .strong()
                                        .size(9.5)
                                        .color(track_accent),
                                );
                                ui.add(
                                    egui::Label::new(RichText::new(&tr.name).size(9.8))
                                        .truncate(),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                let l_btn = egui::Button::new(RichText::new("L").size(8.5))
                                    .fill(if tr.locked {
                                        theme::gold()
                                    } else {
                                        Color32::from_rgb(50, 54, 64)
                                    })
                                    .min_size(Vec2::new(18.0, 15.0));
                                if ui.add(l_btn).on_hover_text("Lock Track").clicked() {
                                    tr.locked = !tr.locked;
                                }
                                if tr.kind == TimelineTrackKind::Audio {
                                    let m_btn = egui::Button::new(RichText::new("M").size(8.5))
                                        .fill(if tr.muted {
                                            theme::live_red()
                                        } else {
                                            Color32::from_rgb(50, 54, 64)
                                        })
                                        .min_size(Vec2::new(18.0, 15.0));
                                    if ui.add(m_btn).on_hover_text("Mute Track").clicked() {
                                        tr.muted = !tr.muted;
                                    }
                                } else {
                                    let h_btn = egui::Button::new(RichText::new("👁").size(8.5))
                                        .fill(if tr.hidden {
                                            Color32::from_rgb(76, 40, 40)
                                        } else {
                                            Color32::from_rgb(50, 54, 64)
                                        })
                                        .min_size(Vec2::new(20.0, 15.0));
                                    if ui.add(h_btn).on_hover_text("Hide Track").clicked() {
                                        tr.hidden = !tr.hidden;
                                    }
                                }
                                let s_btn = egui::Button::new(RichText::new("S").size(8.5))
                                    .fill(if tr.solo {
                                        theme::gold()
                                    } else {
                                        Color32::from_rgb(50, 54, 64)
                                    })
                                    .min_size(Vec2::new(18.0, 15.0));
                                if ui.add(s_btn).on_hover_text("Solo Track").clicked() {
                                    tr.solo = !tr.solo;
                                }
                            });
                        });

                    // Track Timeline Lane
                    let (lane_rect, _) =
                        ui.allocate_exact_size(Vec2::new(lane_w, row_h), Sense::hover());
                    let lp = ui.painter_at(lane_rect);
                    let lane_bg = if ti % 2 == 0 {
                        Color32::from_rgb(26, 28, 34)
                    } else {
                        Color32::from_rgb(29, 32, 39)
                    };
                    lp.rect_filled(lane_rect, 0.0, lane_bg);
                    lp.line_segment(
                        [lane_rect.left_bottom(), lane_rect.right_bottom()],
                        Stroke::new(0.8_f32, Color32::from_rgb(44, 48, 58)),
                    );

                    // Draw each clip in this track
                    let clips_snapshot = app.doc.timeline.tracks[ti].clips.clone();
                    for clip in &clips_snapshot {
                        let x0 = lane_rect.left() + clip.start_secs as f32 * pps;
                        let w = (clip.duration_secs as f32 * pps).max(14.0);
                        let crect = Rect::from_min_size(
                            Pos2::new(x0, lane_rect.top() + 3.0),
                            Vec2::new(w, row_h - 6.0),
                        );
                        let selected = app.nle_selected_clip == Some((ti, clip.id));
                        let base = Color32::from_rgb(clip.color[0], clip.color[1], clip.color[2]);
                        let fill = if clip.disabled {
                            Color32::from_rgb(54, 56, 62)
                        } else {
                            Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 195)
                        };
                        lp.rect_filled(crect, 3.0, fill);
                        lp.rect_stroke(
                            crect,
                            3.0,
                            Stroke::new(
                                if selected { 2.0_f32 } else { 1.0_f32 },
                                if selected {
                                    theme::gold()
                                } else {
                                    Color32::from_rgb(20, 22, 28)
                                },
                            ),
                            StrokeKind::Inside,
                        );

                        // Real decoded audio waveform overlay inside clip
                        if !clip.waveform_peaks.is_empty() && w > 24.0 {
                            let n = clip.waveform_peaks.len();
                            let bar_step = w / n as f32;
                            let mid_y = crect.bottom() - 8.0;
                            let max_amp = (crect.height() * 0.42).max(4.0);
                            for (bi, &pk) in clip.waveform_peaks.iter().enumerate() {
                                let bx = crect.left() + bi as f32 * bar_step;
                                let bh = pk * max_amp;
                                lp.line_segment(
                                    [Pos2::new(bx, mid_y), Pos2::new(bx, mid_y - bh)],
                                    Stroke::new(
                                        1.2_f32,
                                        Color32::from_rgba_unmultiplied(240, 248, 255, 115),
                                    ),
                                );
                            }
                        }

                        // Keyframe diamond indicators along clip bottom
                        for kt in &clip.keyframe_tracks {
                            for kf in &kt.keyframes {
                                let kx = crect.left() + kf.time_secs as f32 * pps;
                                if kx >= crect.left() && kx <= crect.right() {
                                    lp.circle_filled(
                                        Pos2::new(kx, crect.bottom() - 4.0),
                                        2.6,
                                        theme::gold(),
                                    );
                                }
                            }
                        }

                        // Clip title & speed badge
                        let speed_tag = if clip.reversed {
                            format!(" [REV {:.1}x]", clip.speed)
                        } else if (clip.speed - 1.0).abs() > 0.05 {
                            format!(" [{:.2}x]", clip.speed)
                        } else {
                            String::new()
                        };
                        lp.text(
                            Pos2::new(crect.left() + 5.0, crect.top() + 3.0),
                            egui::Align2::LEFT_TOP,
                            format!("{}{speed_tag}", clip.name),
                            egui::FontId::proportional(9.8),
                            Color32::WHITE,
                        );

                        // Interactive clip body (Select / Blade / Move / Trim / Slip / Slide)
                        let c_resp = ui.interact(
                            crect,
                            ui.id().with(("nle_clip", ti, clip.id)),
                            Sense::click_and_drag(),
                        );
                        if c_resp.clicked() {
                            app.nle_selected_clip = Some((ti, clip.id));
                            if active_tool == EditTool::Blade {
                                if let Some(pos) = c_resp.interact_pointer_pos() {
                                    let t = ((pos.x - lane_rect.left()) / pps).max(0.0) as f64;
                                    split_req = Some((ti, clip.id, t));
                                }
                            }
                        }
                        if c_resp.dragged() {
                            app.nle_selected_clip = Some((ti, clip.id));
                            let dx = c_resp.drag_delta().x;
                            if dx.abs() > 0.1 {
                                let dt = dx as f64 / pps as f64;
                                let ptr_x = c_resp
                                    .interact_pointer_pos()
                                    .map(|p| p.x)
                                    .unwrap_or(crect.center().x);
                                match active_tool {
                                    EditTool::Slip => slip_req = Some((ti, clip.id, dt)),
                                    EditTool::Slide => slide_req = Some((ti, clip.id, dt)),
                                    EditTool::Trim | EditTool::Ripple | EditTool::Roll => {
                                        if ptr_x < crect.center().x {
                                            trim_left_req = Some((ti, clip.id, dt));
                                        } else {
                                            trim_right_req = Some((ti, clip.id, dt));
                                        }
                                    }
                                    _ => {
                                        if (ptr_x - crect.left()).abs() < 9.0 {
                                            trim_left_req = Some((ti, clip.id, dt));
                                        } else if (ptr_x - crect.right()).abs() < 9.0 {
                                            trim_right_req = Some((ti, clip.id, dt));
                                        } else {
                                            drag_move_req = Some((ti, clip.id, dt));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Vertical Red Playhead Needle across every track
                    let px = lane_rect.left() + playhead_secs as f32 * pps;
                    lp.line_segment(
                        [Pos2::new(px, lane_rect.top()), Pos2::new(px, lane_rect.bottom())],
                        Stroke::new(1.5_f32, theme::live_red()),
                    );
                });
            }
        });

    // Apply timeline edits cleanly after rendering pass
    if let Some((ti, cid, t)) = split_req {
        let snapped = app.doc.timeline.snap_time(t, Some(cid), 0.12);
        if app.doc.timeline.split_clip_at(ti, cid, snapped).is_some() {
            app.set_status(
                format!("Split clip at {}", format_smpte_timecode(snapped, fps)),
                false,
            );
        }
    }
    if let Some((ti, cid, dt)) = drag_move_req {
        if let Some(tr) = app.doc.timeline.tracks.get_mut(ti) {
            if !tr.locked {
                if let Some(c) = tr.clips.iter_mut().find(|x| x.id == cid) {
                    c.start_secs = (c.start_secs + dt).max(0.0);
                }
            }
        }
    }
    if let Some((ti, cid, dt)) = slip_req {
        app.doc.timeline.slip_clip(ti, cid, dt);
    }
    if let Some((ti, cid, dt)) = slide_req {
        app.doc.timeline.slide_clip(ti, cid, dt);
    }
    if let Some((ti, cid, dt)) = trim_left_req {
        if let Some(tr) = app.doc.timeline.tracks.get_mut(ti) {
            if !tr.locked {
                if let Some(c) = tr.clips.iter_mut().find(|x| x.id == cid) {
                    let new_dur = (c.duration_secs - dt).max(0.1);
                    let applied = c.duration_secs - new_dur;
                    c.start_secs = (c.start_secs + applied).max(0.0);
                    c.duration_secs = new_dur;
                    c.source_in_secs = (c.source_in_secs + applied * c.speed as f64).max(0.0);
                }
            }
        }
    }
    if let Some((ti, cid, dt)) = trim_right_req {
        if let Some(tr) = app.doc.timeline.tracks.get_mut(ti) {
            if !tr.locked {
                if let Some(c) = tr.clips.iter_mut().find(|x| x.id == cid) {
                    c.duration_secs = (c.duration_secs + dt).max(0.1);
                    c.source_out_secs = (c.source_in_secs + c.duration_secs * c.speed as f64).max(0.1);
                }
            }
        }
    }
}

fn draw_clip_inspector_panel(app: &mut WirecastApp, ui: &mut Ui, body_h: f32) {
    ui.label(
        RichText::new("CLIP & KEYFRAME INSPECTOR")
            .font(theme::bold_font(10.5))
            .color(theme::gold()),
    );
    ui.separator();

    let Some((ti, cid)) = app.nle_selected_clip else {
        ui.add_space(20.0);
        ui.label(
            RichText::new("Select any clip on the timeline to edit speed, fades, transitions & keyframes.")
                .size(10.5)
                .color(theme::text_muted()),
        );
        return;
    };

    let playhead = app.doc.timeline.playhead_secs;
    let fps = app.doc.timeline.fps;
    let mut dup_req = false;
    let mut del_req = false;

    egui::ScrollArea::vertical()
        .id_salt("nle_clip_insp_scroll")
        .max_height((body_h - 32.0).max(80.0))
        .show(ui, |ui| {
            let Some(clip) = app
                .doc
                .timeline
                .tracks
                .get_mut(ti)
                .and_then(|t| t.clips.iter_mut().find(|c| c.id == cid))
            else {
                return;
            };

            ui.text_edit_singleline(&mut clip.name);
            ui.label(
                RichText::new(format!(
                    "Start: {} · Dur: {}",
                    format_smpte_timecode(clip.start_secs, fps),
                    format_smpte_timecode(clip.duration_secs, fps)
                ))
                .monospace()
                .size(9.5)
                .color(theme::text_muted()),
            );

            ui.horizontal(|ui| {
                ui.checkbox(&mut clip.disabled, "Disable");
                if ui.small_button("Duplicate").clicked() {
                    dup_req = true;
                }
                if ui.small_button("Delete").clicked() {
                    del_req = true;
                }
            });

            ui.separator();
            ui.spacing_mut().slider_width = 110.0;

            // Speed, Reverse & Freeze Frame
            ui.add(egui::Slider::new(&mut clip.speed, 0.25..=4.0).suffix("x").text("Speed"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut clip.reversed, "Reverse");
                let mut frozen = clip.freeze_frame_secs.is_some();
                if ui.checkbox(&mut frozen, "Freeze Frame").changed() {
                    clip.freeze_frame_secs = if frozen {
                        Some((playhead - clip.start_secs).clamp(0.0, clip.duration_secs))
                    } else {
                        None
                    };
                }
            });

            // Transform, Opacity, Volume & Fades
            ui.add(egui::Slider::new(&mut clip.opacity, 0.0..=1.0).text("Opacity"));
            ui.add(egui::Slider::new(&mut clip.scale, 0.1..=3.0).text("Scale"));
            ui.add(egui::Slider::new(&mut clip.rotation_deg, -180.0..=180.0).suffix("°").text("Rotate"));
            ui.add(egui::Slider::new(&mut clip.volume, 0.0..=2.0).text("Volume"));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Fade In/Out:").size(9.5));
                ui.add(egui::DragValue::new(&mut clip.fade_in_secs).range(0.0..=5.0).speed(0.05).suffix("s"));
                ui.add(egui::DragValue::new(&mut clip.fade_out_secs).range(0.0..=5.0).speed(0.05).suffix("s"));
            });

            // Clip In/Out Transitions
            ui.horizontal(|ui| {
                let has_in = clip.transition_in.is_some();
                if ui.small_button(if has_in { "✓ Cross Dissolve In" } else { "+ Dissolve In" }).clicked() {
                    clip.transition_in = if has_in {
                        None
                    } else {
                        Some(ClipTransition {
                            kind: TransitionKind::Smooth,
                            duration_secs: 0.5,
                        })
                    };
                }
                let has_out = clip.transition_out.is_some();
                if ui.small_button(if has_out { "✓ Dissolve Out" } else { "+ Dissolve Out" }).clicked() {
                    clip.transition_out = if has_out {
                        None
                    } else {
                        Some(ClipTransition {
                            kind: TransitionKind::Smooth,
                            duration_secs: 0.5,
                        })
                    };
                }
            });

            ui.separator();

            // Keyframe Animation & Bezier Curve Section
            ui.label(RichText::new("KEYFRAME ANIMATION").strong().size(10.0).color(theme::gold()));
            egui::ComboBox::from_id_salt("nle_kf_prop")
                .width(110.0)
                .selected_text(app.nle_kf_property.label())
                .show_ui(ui, |ui| {
                    for &p in AnimatableProperty::all() {
                        ui.selectable_value(&mut app.nle_kf_property, p, p.label());
                    }
                });
            egui::ComboBox::from_id_salt("nle_kf_interp")
                .width(110.0)
                .selected_text(app.nle_kf_interp.label())
                .show_ui(ui, |ui| {
                    for interp in [
                        KeyframeInterpolation::Linear,
                        KeyframeInterpolation::EaseIn,
                        KeyframeInterpolation::EaseOut,
                        KeyframeInterpolation::EaseInOut,
                        KeyframeInterpolation::Bezier {
                            cp1: [0.42, 0.0],
                            cp2: [0.58, 1.0],
                        },
                    ] {
                        ui.selectable_value(&mut app.nle_kf_interp, interp, interp.label());
                    }
                });

            let cur_val = clip.eval_property(app.nle_kf_property, playhead);
            if ui
                .button(format!("◆ Keyframe {} ({:.2})", app.nle_kf_property.label(), cur_val))
                .clicked()
            {
                clip.upsert_keyframe(app.nle_kf_property, playhead, cur_val, app.nle_kf_interp);
            }

            // Visual Easing Curve Preview
            let (c_rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 44.0), Sense::hover());
            let cp = ui.painter_at(c_rect);
            cp.rect_filled(c_rect, 2.0, Color32::from_rgb(20, 22, 28));
            let pts: Vec<Pos2> = (0..=32)
                .map(|i| {
                    let t = i as f32 / 32.0;
                    let y = app.nle_kf_interp.eval_t(t);
                    Pos2::new(
                        c_rect.left() + 4.0 + t * (c_rect.width() - 8.0),
                        c_rect.bottom() - 4.0 - y * (c_rect.height() - 8.0),
                    )
                })
                .collect();
            cp.add(egui::Shape::line(pts, Stroke::new(1.6_f32, theme::gold())));

            // Existing keyframes count
            if let Some(tr) = clip
                .keyframe_tracks
                .iter()
                .find(|k| k.property == app.nle_kf_property)
            {
                ui.label(
                    RichText::new(format!("{} keyframe(s) on {}", tr.keyframes.len(), app.nle_kf_property.label()))
                        .size(9.5)
                        .color(theme::text_muted()),
                );
            }
        });

    if dup_req {
        if let Some(new_id) = app.doc.timeline.duplicate_clip(ti, cid) {
            app.nle_selected_clip = Some((ti, new_id));
        }
    }
    if del_req {
        app.cmd_nle_delete_selected_clip(false);
    }
}
