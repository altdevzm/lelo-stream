use crate::app::{DialogKind, WirecastApp};
use crate::icons;
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use wc_core::{DestinationKind, DisplayMode};

/// Wirecast 16.5.6 Top Command Bar (`live_prev_container` Top Row from `rsrc/wirecast.xml` lines 1538-1595)
/// Exact control sequence & decompiled `Wirecast.exe` behaviors (`sub_1403cf460`, `sub_1403cfd80`, `sub_1403d3700`, `sub_1404a60f0`):
/// [Stream 40x27 (Stream-Off / Stream-On-0..5)] Stream: 00:00:00  [Record 40x27] Record: 00:00:00  [ISO 40x27 (Off/On/Warn)] ISO: 00:00:00  [Monitor 40x27]  ...  [ •• | • | • ]
pub fn draw_top_toolbar(app: &mut WirecastApp, ui: &mut egui::Ui) {
    egui::Frame::NONE
        .fill(theme::main_bg())
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.set_min_height(34.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                // Official Lelo Stream Brand Logo Icon (click to open About Lelo Stream)
                if let Some(logo_tex) = &app.brand_logo_texture {
                    let (l_rect, l_resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::click());
                    ui.painter().image(
                        logo_tex.id(),
                        l_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    if l_resp.on_hover_text("Lelo Stream Studio").clicked() {
                        app.open_dialog(DialogKind::About);
                    }
                    ui.add_space(4.0);
                }

                // 1. Stream Button (`wb_broadcast`, 40x27) — exact 6-level signal strength (`Stream-On-0..5`) + right-click quick menu
                let streaming = app.output.is_streaming();
                let sig_level = app.stream_signal_level();
                let stream_col = match sig_level {
                    None => Color32::from_rgb(206, 209, 218),
                    Some(0) => theme::live_red(),
                    Some(1..=2) => Color32::from_rgb(240, 168, 24),
                    Some(_) => theme::live_green(),
                };
                let (s_rect, s_resp) = ui.allocate_exact_size(Vec2::new(40.0, 27.0), Sense::click());
                paint_toolbar_icon_box(
                    ui,
                    s_rect,
                    s_resp.hovered(),
                    if streaming { Some(stream_col) } else { None },
                );
                icons::paint_stream_icon_level(&ui.painter_at(s_rect), s_rect.center(), stream_col, sig_level);
                let s_tip = if streaming {
                    format!(
                        "Stop Network Broadcast (Ctrl+B) — Signal {}/5. Right-click for destinations.",
                        sig_level.unwrap_or(0)
                    )
                } else {
                    "Start Network Broadcast (Ctrl+B). Right-click to configure or toggle destinations.".into()
                };
                let s_resp = s_resp.on_hover_text(s_tip);
                if s_resp.clicked() {
                    app.cmd_toggle_streaming();
                }
                s_resp.context_menu(|ui| {
                    let lbl = if streaming {
                        "Stop Network Broadcast (Ctrl+B)"
                    } else {
                        "Start Network Broadcast (Ctrl+B)"
                    };
                    if ui.button(lbl).clicked() {
                        app.cmd_toggle_streaming();
                        ui.close_menu();
                    }
                    ui.separator();
                    let mut any_net = false;
                    for d in &mut app.doc.destinations {
                        if !matches!(d.kind, DestinationKind::RecordToDisk | DestinationKind::VirtualCamera) {
                            any_net = true;
                            ui.checkbox(&mut d.enabled, format!("{} ({})", d.name, d.kind.label()));
                        }
                    }
                    if !any_net {
                        ui.label(RichText::new("No streaming destinations configured").color(theme::text_muted()));
                    }
                    ui.separator();
                    if ui.button("Output Settings... (Ctrl+Y)").clicked() {
                        app.open_dialog(DialogKind::OutputSettings);
                        ui.close_menu();
                    }
                    if ui.button("Show Output Statistics...").clicked() {
                        app.open_dialog(DialogKind::Statistics);
                        ui.close_menu();
                    }
                });

                ui.label(
                    RichText::new("Stream:")
                        .size(11.5)
                        .color(if streaming { stream_col } else { Color32::from_rgb(212, 215, 222) }),
                );
                ui.add_sized(
                    [56.0, 18.0],
                    egui::Label::new(
                        RichText::new(theme::format_timecode(app.output.stream_elapsed_secs()))
                            .monospace()
                            .size(11.2)
                            .color(if streaming { stream_col } else { Color32::from_rgb(228, 230, 236) }),
                    ),
                );

                ui.add_space(6.0);

                // 2. Record Button (`wb_save_to_disk`, 40x27) — exact `#3BD28B` mint-green active glow + right-click menu
                let recording = app.output.is_recording();
                let (r_rect, r_resp) = ui.allocate_exact_size(Vec2::new(40.0, 27.0), Sense::click());
                paint_toolbar_icon_box(
                    ui,
                    r_rect,
                    r_resp.hovered(),
                    if recording { Some(theme::live_green()) } else { None },
                );
                icons::paint_record_icon(
                    &ui.painter_at(r_rect),
                    r_rect.center(),
                    if recording {
                        theme::live_green()
                    } else {
                        Color32::from_rgb(206, 209, 218)
                    },
                    recording,
                );
                let r_resp = r_resp.on_hover_text(
                    "Start / Stop Record to Disk (Ctrl+K). Right-click for Output Settings & Recordings Folder.",
                );
                if r_resp.clicked() {
                    app.cmd_toggle_recording();
                }
                r_resp.context_menu(|ui| {
                    let lbl = if recording {
                        "Stop Record to Disk (Ctrl+K)"
                    } else {
                        "Start Record to Disk (Ctrl+K)"
                    };
                    if ui.button(lbl).clicked() {
                        app.cmd_toggle_recording();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Output Settings... (Ctrl+Y)").clicked() {
                        app.open_dialog(DialogKind::OutputSettings);
                        ui.close_menu();
                    }
                    if ui.button("Show Recordings Folder (Ctrl+Shift+R)").clicked() {
                        app.cmd_open_recordings_folder();
                        ui.close_menu();
                    }
                });

                ui.label(
                    RichText::new("Record:")
                        .size(11.5)
                        .color(if recording {
                            theme::live_green()
                        } else {
                            Color32::from_rgb(212, 215, 222)
                        }),
                );
                ui.add_sized(
                    [56.0, 18.0],
                    egui::Label::new(
                        RichText::new(theme::format_timecode(app.output.record_elapsed_secs()))
                            .monospace()
                            .size(11.2)
                            .color(if recording {
                                theme::live_green()
                            } else {
                                Color32::from_rgb(228, 230, 236)
                            }),
                    ),
                );

                ui.add_space(6.0);

                // 3. ISO / Replay Button (`wb_iso`, 40x27) — exact `ISO-Off`, `ISO-On`, and decompiled `ISO-On-Warn` (`sub_1404a60f0`)
                let iso_on = app.replay.is_active();
                let iso_elapsed = app.replay.elapsed_secs();
                let iso_warn = iso_on && iso_elapsed < 1.0;
                let iso_col = if !iso_on {
                    Color32::from_rgb(206, 209, 218)
                } else if iso_warn {
                    Color32::from_rgb(240, 168, 24) // ISO-On-Warn amber state
                } else {
                    theme::live_green() // ISO-On mint-green
                };
                let (i_rect, i_resp) = ui.allocate_exact_size(Vec2::new(40.0, 27.0), Sense::click());
                paint_toolbar_icon_box(
                    ui,
                    i_rect,
                    i_resp.hovered(),
                    if iso_on { Some(iso_col) } else { None },
                );
                icons::paint_iso_icon(&ui.painter_at(i_rect), i_rect.center(), iso_col);
                let i_resp = i_resp.on_hover_text(
                    "Start / Stop Instant Replay & ISO Buffer. Right-click for Mark In, Create Replay & Settings.",
                );
                if i_resp.clicked() {
                    app.cmd_toggle_replay_iso();
                }
                i_resp.context_menu(|ui| {
                    let lbl = if iso_on {
                        "Stop Replay + ISO Buffer"
                    } else {
                        "Start Replay + ISO Buffer"
                    };
                    if ui.button(lbl).clicked() {
                        app.cmd_toggle_replay_iso();
                        ui.close_menu();
                    }
                    if ui.button("Replay Mark In").clicked() {
                        app.replay.mark_in();
                        ui.close_menu();
                    }
                    if ui.button("Create Replay Shot (R)").clicked() {
                        app.cmd_create_replay_shot();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Configure Replay+ISO...").clicked() {
                        app.open_dialog(DialogKind::ReplayIsoSettings);
                        ui.close_menu();
                    }
                });

                ui.label(
                    RichText::new("ISO:")
                        .size(11.5)
                        .color(if iso_on { iso_col } else { Color32::from_rgb(212, 215, 222) }),
                );
                ui.add_sized(
                    [56.0, 18.0],
                    egui::Label::new(
                        RichText::new(theme::format_timecode(iso_elapsed))
                            .monospace()
                            .size(11.2)
                            .color(if iso_on { iso_col } else { Color32::from_rgb(228, 230, 236) }),
                    ),
                );

                ui.add_space(6.0);

                // 4. External Monitor / Multi-Viewer Button (`wb_monitor`, `cmd_monitor_toggle`, 40x27)
                let mon_on = app.show_multiviewer || app.secondary_live_out;
                let (m_rect, m_resp) = ui.allocate_exact_size(Vec2::new(40.0, 27.0), Sense::click());
                paint_toolbar_icon_box(
                    ui,
                    m_rect,
                    m_resp.hovered(),
                    if mon_on { Some(theme::live_green()) } else { None },
                );
                icons::paint_monitor_icon(
                    &ui.painter_at(m_rect),
                    m_rect.center(),
                    14.5,
                    if mon_on {
                        theme::live_green()
                    } else {
                        Color32::from_rgb(206, 209, 218)
                    },
                );
                let m_resp = m_resp.on_hover_text(
                    "Toggle Multi-Viewer / External Monitor Output (Ctrl+Alt+M). Right-click to configure.",
                );
                if m_resp.clicked() {
                    app.show_multiviewer = !app.show_multiviewer;
                    if !app.show_multiviewer {
                        app.secondary_live_out = false;
                    }
                }
                m_resp.context_menu(|ui| {
                    if ui.button("Toggle Multi-Viewer Output (Ctrl+Alt+M)").clicked() {
                        app.show_multiviewer = !app.show_multiviewer;
                        ui.close_menu();
                    }
                    if ui.button("Configure Multi-Viewer...").clicked() {
                        app.open_dialog(DialogKind::MultiViewerConfig);
                        ui.close_menu();
                    }
                    ui.separator();
                    let sec_lbl = if app.secondary_live_out {
                        "Disable Secondary Display Live Output"
                    } else {
                        "Enable Secondary Display Live Output"
                    };
                    if ui.button(sec_lbl).clicked() {
                        app.cmd_toggle_secondary_live_output();
                        ui.close_menu();
                    }
                });

                // 5. Live Social Viewership & Comments Counters (`vam_viewership`, `vam_comments` from wirecast.xml)
                if streaming && app.preferences.show_viewership {
                    ui.add_space(10.0);
                    let social_resp = ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Viewers: 0   Comments: {}",
                                app.doc.social_comments.len()
                            ))
                            .size(11.0)
                            .color(theme::text_muted()),
                        )
                        .sense(Sense::click()),
                    );
                    if social_resp
                        .on_hover_text("Open Social Media Comments Feed")
                        .clicked()
                    {
                        app.open_dialog(DialogKind::SocialComments);
                    }
                }

                // 6. Far-right Wirecast 3-Way Display Mode Switcher (`40x27` each, joined flush)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);

                    let segments = [
                        (DisplayMode::LiveOnly, false, true, "Show Live Only"),
                        (DisplayMode::PreviewOnly, true, false, "Show Preview Only"),
                        (
                            DisplayMode::PreviewAndLive,
                            true,
                            true,
                            "Show Preview and Live Side-by-Side",
                        ),
                    ];
                    for (mode, show_green, show_red, tip) in segments {
                        let active = app.doc.display_mode == mode;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 27.0), Sense::click());
                        let p = ui.painter_at(rect);
                        theme::paint_wirecast_bevel_box(
                            &p,
                            rect,
                            false,
                            resp.hovered(),
                            if active { Some(theme::gold()) } else { None },
                        );

                        let c = rect.center();
                        if show_green && show_red {
                            p.circle_filled(Pos2::new(c.x - 5.5, c.y), 2.8, theme::live_green());
                            p.circle_filled(Pos2::new(c.x + 5.5, c.y), 2.8, theme::live_red());
                        } else if show_green {
                            p.circle_filled(c, 2.8, theme::live_green());
                        } else if show_red {
                            p.circle_filled(c, 2.8, theme::live_red());
                        }

                        if resp.on_hover_text(tip).clicked() {
                            app.doc.display_mode = mode;
                        }
                    }
                });
            });
        });
}

fn paint_toolbar_icon_box(
    ui: &egui::Ui,
    rect: Rect,
    hovered: bool,
    active_col: Option<Color32>,
) {
    let p = ui.painter_at(rect);
    theme::paint_wirecast_bevel_box(&p, rect, false, hovered, active_col);
}

/// Wirecast 16.5.6 Bottom 24px Status Bar (`window_status_bar`, bg: #1F2128)
pub fn draw_status_bar(app: &mut WirecastApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("wirecast_status_bar")
        .exact_height(24.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::status_bg())
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(16, 18, 22)))
                .inner_margin(egui::Margin::symmetric(8, 2)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);

                // Left subtle Wirecast quick-access icons (Audio Mixer, Output Settings, Rendezvous)
                let (m_rect, m_resp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                icons::paint_speaker_icon(
                    &ui.painter_at(m_rect),
                    m_rect.center(),
                    if app.show_audio_mixer || m_resp.hovered() {
                        theme::gold()
                    } else {
                        Color32::from_rgb(112, 116, 128)
                    },
                    false,
                );
                if m_resp.on_hover_text("Audio Mixer (Ctrl+U)").clicked() {
                    app.show_audio_mixer = !app.show_audio_mixer;
                }

                let (g_rect, g_resp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                icons::paint_gear_icon(
                    &ui.painter_at(g_rect),
                    g_rect.center(),
                    5.2,
                    if g_resp.hovered() {
                        theme::gold()
                    } else {
                        Color32::from_rgb(112, 116, 128)
                    },
                );
                if g_resp.on_hover_text("Output Settings (Ctrl+Y)").clicked() {
                    app.open_dialog(DialogKind::OutputSettings);
                }

                let (p_rect, p_resp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                icons::paint_people_icon(
                    &ui.painter_at(p_rect),
                    p_rect.center(),
                    if p_resp.hovered() {
                        theme::gold()
                    } else {
                        Color32::from_rgb(112, 116, 128)
                    },
                );
                if p_resp.on_hover_text("Rendezvous Dashboard").clicked() {
                    app.open_dialog(DialogKind::RendezvousDashboard);
                }

                if let Some((job_name, prog)) = app.render_queue.active_progress() {
                    ui.add_space(4.0);
                    if ui
                        .small_button(
                            RichText::new(format!("Render {job_name}: {:.0}%", prog * 100.0))
                                .size(10.0)
                                .color(theme::gold()),
                        )
                        .clicked()
                    {
                        app.open_dialog(DialogKind::RenderQueue);
                    }
                }

                if let Some((msg, is_err)) = &app.status_banner {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(msg).size(10.5).color(if *is_err {
                            theme::live_red()
                        } else {
                            Color32::from_rgb(142, 146, 158)
                        }),
                    );
                }

                // Right-aligned Wirecast telemetry: `Dropped 0   |   0.00 Mbps   |   CPU 12%   |   RAM 240 MB   |   FPS: 30 / 30`
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mbps = (app.output.total_bitrate_kbps() / 1000.0).max(0.0);
                    let hub = app.output.hub_stats();
                    let dropped: u64 = app
                        .output
                        .telemetry_list()
                        .iter()
                        .map(|t| t.dropped_frames)
                        .sum();
                    let sys = app.system_monitor.latest();
                    let enc_str = if hub.active_destinations > 0 {
                        format!("   Enc {}→{}   ", hub.active_encoders, hub.active_destinations)
                    } else {
                        "   ".to_string()
                    };
                    let stat_color = if !sys.recommendations.is_empty() {
                        Color32::from_rgb(240, 178, 28)
                    } else {
                        theme::text_muted()
                    };
                    let stat_resp = ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Dropped {dropped}   {:.2} Mbps{enc_str}CPU: {:.0}% (Sys {:.0}%)   RAM: {} MB   FPS: {:.0} / {}",
                                mbps,
                                sys.process_cpu_pct,
                                sys.total_cpu_pct,
                                sys.process_rss_mib,
                                app.measured_render_fps,
                                app.doc.fps
                            ))
                            .size(10.5)
                            .color(stat_color),
                        )
                        .sense(Sense::click()),
                    );
                    if stat_resp
                        .on_hover_text("Click to open Output & Hardware Performance Statistics")
                        .clicked()
                    {
                        app.open_dialog(DialogKind::Statistics);
                    }
                });
            });
        });
}
