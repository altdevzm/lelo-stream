use crate::app::{DialogKind, WirecastApp};
use crate::theme;
use crate::ui::shot_bin;
use egui::{Color32, RichText, Sense, Stroke, Ui, Vec2};
use uuid::Uuid;
use wc_core::{
    CommentOverlayConfig, MatchEvent, NewsTickerConfig, ProductionTemplateKind, ScoreboardConfig,
    Shot, ShotLayer, SocialComment, SourceSpec, SponsorItem, SportKind, StudioWorkspace,
    TextWidgetConfig,
};
use wc_output::{ChecklistStatus, DestinationHealthStatus, OutputStateKind, StageOutcome};

/// Persistent Bottom Workspace Navigation Bar (`Live | Sports | News | Design | Audience`)
/// Sits cleanly right above the 24px Status Bar while keeping Top Toolbar, Preview/Program & Transition controls accessible.
#[allow(dead_code)]
pub fn draw_bottom_workspace_nav(app: &mut WirecastApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("wirecast_workspace_nav")
        .exact_height(32.0)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(33, 36, 44))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(20, 22, 28)))
                .inner_margin(egui::Margin::symmetric(8, 3)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);

                for &ws in StudioWorkspace::all() {
                    let active = app.active_workspace == ws;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(66.0, 24.0), Sense::click());
                    let p = ui.painter_at(rect);
                    theme::paint_wirecast_bevel_box(&p, rect, active, resp.hovered(), None);
                    let col = if active {
                        Color32::from_rgb(24, 27, 34)
                    } else {
                        theme::text_primary()
                    };
                    p.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        ws.label(),
                        if active {
                            theme::bold_font(11.5)
                        } else {
                            egui::FontId::proportional(11.5)
                        },
                        col,
                    );
                    if resp.clicked() {
                        app.active_workspace = ws;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                    // Emergency Fallback Slate 1-click toggle
                    let slate_on = app.doc.emergency_slate.active;
                    let slate_btn = egui::Button::new(
                        RichText::new(if slate_on { "SLATE ON AIR" } else { "Emergency Slate" })
                            .size(11.0)
                            .color(if slate_on { Color32::WHITE } else { theme::text_primary() }),
                    )
                    .fill(if slate_on {
                        theme::live_red()
                    } else {
                        Color32::from_rgb(48, 51, 60)
                    })
                    .min_size(Vec2::new(108.0, 23.0));
                    if ui
                        .add(slate_btn)
                        .on_hover_text("Instantly switch Program to the Emergency Standby Slate")
                        .clicked()
                    {
                        app.doc.emergency_slate.active = !slate_on;
                        app.set_status(
                            if app.doc.emergency_slate.active {
                                "Emergency Fallback Slate ON AIR"
                            } else {
                                "Emergency Fallback Slate cleared"
                            },
                            app.doc.emergency_slate.active,
                        );
                    }

                    // Pre-Broadcast Checklist & Go Live button
                    let check_btn = egui::Button::new(
                        RichText::new("Pre-Broadcast Check")
                            .size(11.0)
                            .color(Color32::from_rgb(24, 27, 34)),
                    )
                    .fill(theme::gold())
                    .min_size(Vec2::new(124.0, 23.0));
                    if ui
                        .add(check_btn)
                        .on_hover_text("Test destinations, verify audio/video/encoder & run 10-point Pre-Broadcast Checklist")
                        .clicked()
                    {
                        app.cmd_run_pre_broadcast_check();
                        app.open_dialog(DialogKind::PreBroadcastChecklist);
                    }

                    // Audio Ducking quick pill
                    let duck_on = app.doc.audio_ducking.enabled;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if duck_on { "Ducking: ON" } else { "Ducking: Off" })
                                    .size(10.8)
                                    .color(if duck_on { theme::live_green() } else { theme::text_muted() }),
                            )
                            .fill(Color32::from_rgb(42, 45, 54))
                            .min_size(Vec2::new(82.0, 23.0)),
                        )
                        .on_hover_text("Toggle Automatic Audio Ducking (lowers music when microphone speaks)")
                        .clicked()
                    {
                        app.doc.audio_ducking.enabled = !duck_on;
                    }
                });
            });
        });
}

/// Dispatch the lower workspace body (`Live`, `Audio`, `Edit`, `Color`, `Sports`, `News`, `Design`, `Audience`)
#[allow(dead_code)]
pub fn draw_active_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    match app.active_workspace {
        StudioWorkspace::Live => draw_live_workspace(app, ui),
        StudioWorkspace::Audio => crate::ui::audio_console::draw_pro_audio_console(app, ui),
        StudioWorkspace::Edit => crate::ui::nle_editor::draw_nle_edit_workspace(app, ui),
        StudioWorkspace::Color => crate::ui::color_grading::draw_color_grading_workspace(app, ui),
        StudioWorkspace::Sports => draw_sports_workspace(app, ui),
        StudioWorkspace::News => draw_news_workspace(app, ui),
        StudioWorkspace::Design => draw_design_workspace(app, ui),
        StudioWorkspace::Audience => draw_audience_workspace(app, ui),
    }
}

/// 1. LIVE WORKSPACE: Per-Destination Connection Health Strip + Wirecast 5-Master-Layer Shot Bin
pub fn draw_live_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    draw_destination_health_strip(app, ui);
    shot_bin::draw_shot_bin(app, ui);
}

fn draw_destination_health_strip(app: &mut WirecastApp, ui: &mut Ui) {
    let dests = app.doc.destinations.clone();
    let reports = app.dest_test_reports.read().clone();

    egui::Frame::NONE
        .fill(Color32::from_rgb(35, 38, 46))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 26, 32)))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                ui.label(
                    RichText::new("DESTINATIONS")
                        .font(theme::bold_font(10.0))
                        .color(theme::text_muted()),
                );

                let mut test_one: Option<Uuid> = None;
                let mut start_one: Option<Uuid> = None;
                let mut stop_one: Option<Uuid> = None;

                egui::ScrollArea::horizontal()
                    .id_salt("dest_health_hscroll")
                    .max_width((ui.available_width() - 220.0).max(200.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for d in &dests {
                                let live_tel = app.output.destination_telemetry(d.id);
                                let report = reports.get(&d.id);

                                // Derive exact Green / Yellow / Red health dot + concise status
                                let (dot_col, state_lbl, detail, is_running) = if let Some(tel) = &live_tel {
                                    match &tel.state {
                                        OutputStateKind::Live => {
                                            if tel.dropped_frames > 10 || tel.queue_depth > 80 {
                                                (
                                                    Color32::from_rgb(240, 178, 28),
                                                    "Unstable",
                                                    format!(
                                                        "{:.0} kbps · Q:{}/{} · {} dropped",
                                                        tel.bitrate_kbps,
                                                        tel.queue_depth,
                                                        wc_output::DIST_QUEUE_CAPACITY,
                                                        tel.dropped_frames
                                                    ),
                                                    true,
                                                )
                                            } else {
                                                (
                                                    theme::live_green(),
                                                    "Live",
                                                    format!(
                                                        "{:.0} kbps · {:.0} fps · Q:{}/{}",
                                                        tel.bitrate_kbps,
                                                        tel.fps,
                                                        tel.queue_depth,
                                                        wc_output::DIST_QUEUE_CAPACITY
                                                    ),
                                                    true,
                                                )
                                            }
                                        }
                                        OutputStateKind::Starting | OutputStateKind::Reconnecting => (
                                            Color32::from_rgb(240, 178, 28),
                                            "Connecting",
                                            "Establishing stream...".into(),
                                            true,
                                        ),
                                        OutputStateKind::Error(err) => (
                                            theme::live_red(),
                                            "Disconnected",
                                            format!("Reconnect required · {err}"),
                                            false,
                                        ),
                                        OutputStateKind::Stopped => (
                                            theme::text_muted(),
                                            "Stopped",
                                            "Idle".into(),
                                            false,
                                        ),
                                    }
                                } else if let Some(rep) = report {
                                    match rep.overall {
                                        DestinationHealthStatus::ConnectedReady => (
                                            Color32::from_rgb(76, 196, 130),
                                            "Ready",
                                            format!("Pre-check OK (not live yet) · {}", rep.summary_line),
                                            false,
                                        ),
                                        DestinationHealthStatus::Testing => (
                                            Color32::from_rgb(240, 178, 28),
                                            "Testing",
                                            rep.summary_line.clone(),
                                            false,
                                        ),
                                        DestinationHealthStatus::UnstableOrWarning => (
                                            Color32::from_rgb(240, 178, 28),
                                            "Warning",
                                            rep.summary_line.clone(),
                                            false,
                                        ),
                                        DestinationHealthStatus::DisconnectedOrFailed => (
                                            theme::live_red(),
                                            "Disconnected",
                                            rep.summary_line.clone(),
                                            false,
                                        ),
                                        DestinationHealthStatus::Untested => (
                                            theme::text_muted(),
                                            "Untested",
                                            "Click Test".into(),
                                            false,
                                        ),
                                    }
                                } else {
                                    (
                                        Color32::from_rgb(112, 116, 128),
                                        if d.enabled { "Not Tested" } else { "Disabled" },
                                        "Click Test to verify".into(),
                                        false,
                                    )
                                };

                                egui::Frame::NONE
                                    .fill(Color32::from_rgb(44, 47, 56))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(66, 70, 82)))
                                    .corner_radius(3.0)
                                    .inner_margin(egui::Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 12.0), Sense::hover());
                                            ui.painter_at(dr).circle_filled(dr.center(), 3.6, dot_col);
                                            ui.label(RichText::new(&d.name).size(11.0).strong())
                                                .on_hover_text(&detail);
                                            ui.label(RichText::new(state_lbl).size(10.5).color(dot_col))
                                                .on_hover_text(&detail);

                                            if ui
                                                .small_button("Test")
                                                .on_hover_text("Run 3-stage reachability, stream-key & encoder test")
                                                .clicked()
                                            {
                                                test_one = Some(d.id);
                                            }
                                            if is_running {
                                                if ui
                                                    .small_button("Stop")
                                                    .on_hover_text("Stop only this destination without interrupting others")
                                                    .clicked()
                                                {
                                                    stop_one = Some(d.id);
                                                }
                                            } else if ui
                                                .small_button(if live_tel.is_some() { "Reconnect" } else { "Start" })
                                                .on_hover_text("Start or reconnect this destination independently")
                                                .clicked()
                                            {
                                                start_one = Some(d.id);
                                            }
                                        });
                                    });
                            }
                        });
                    });

                if let Some(id) = test_one {
                    app.cmd_test_destination(id);
                }
                if let Some(id) = start_one {
                    app.cmd_start_single_destination(id);
                }
                if let Some(id) = stop_one {
                    app.cmd_stop_single_destination(id);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Output Settings...").clicked() {
                        app.open_dialog(DialogKind::OutputSettings);
                    }
                    if ui
                        .small_button("Test All")
                        .on_hover_text("Test all configured streaming & recording destinations")
                        .clicked()
                    {
                        app.cmd_test_all_destinations();
                    }
                });
            });
        });
}

/// 2. SPORTS WORKSPACE: Live Football, Netball, Basketball, Volleyball, Rugby & Esports Scoreboard Desk
pub fn draw_sports_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    let mut sb_shot_loc: Option<(usize, usize)> = None;
    for (li, ml) in app.doc.master_layers.iter().enumerate() {
        for (si, s) in ml.shots.iter().enumerate() {
            if s.layers.iter().any(|l| matches!(l.source, SourceSpec::ScoreboardWidget(_))) {
                sb_shot_loc = Some((li, si));
                break;
            }
        }
        if sb_shot_loc.is_some() {
            break;
        }
    }

    egui::ScrollArea::vertical().id_salt("sports_ws_scroll").show(ui, |ui| {
        egui::Frame::NONE
            .fill(theme::shot_bin_bg())
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("MODULAR SPORTS GRAPHICS:")
                            .font(theme::bold_font(10.5))
                            .color(theme::gold()),
                    );
                    for (lbl, kind) in [
                        ("+ Matchup Banner", wc_core::BroadcastGraphicKind::MatchupBanner),
                        ("+ Player Stat Card", wc_core::BroadcastGraphicKind::PlayerStatCard),
                        ("+ Sub / Goal Alert", wc_core::BroadcastGraphicKind::EventAlert),
                    ] {
                        if ui.small_button(lbl).clicked() {
                            app.add_source_target_layer = 0;
                            app.add_source_target_shot = None;
                            app.cmd_add_source(
                                kind.label().to_string(),
                                SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(kind)),
                            );
                            app.inspector_open = true;
                            app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("LIVE SPORTS SCOREBOARD STUDIO")
                            .font(theme::bold_font(13.0))
                            .color(theme::gold()),
                    );
                    ui.add_space(12.0);
                    if ui.button("Load Football Live Template").clicked() {
                        app.cmd_load_production_template(ProductionTemplateKind::FootballLive);
                        return;
                    }
                    if ui.button("Load Netball Live Template").clicked() {
                        app.cmd_load_production_template(ProductionTemplateKind::NetballLive);
                        return;
                    }
                    if sb_shot_loc.is_none() {
                        if ui.button("+ Create Scoreboard Shot").clicked() {
                            let mut layer = ShotLayer::new(
                                "Live Scoreboard",
                                SourceSpec::ScoreboardWidget(ScoreboardConfig::default()),
                            );
                            layer.video.pos_x = -0.34;
                            layer.video.pos_y = -0.76;
                            layer.video.scale_x = 0.58;
                            layer.video.scale_y = 0.22;
                            let shot = Shot::new("Live Scoreboard", vec![layer]);
                            let sid = shot.id;
                            app.doc.master_layers[0].shots.push(shot);
                            app.doc.master_layers[0].preview_shot_id = Some(sid);
                            app.selected_shot_id = Some(sid);
                            return;
                        }
                    }
                });

                ui.separator();

                let Some((li, si)) = sb_shot_loc else {
                    ui.add_space(20.0);
                    ui.label("No active Scoreboard shot yet. Click 'Load Football Live Template', 'Load Netball Live Template', or '+ Create Scoreboard Shot' above.");
                    return;
                };

                let sb_shot_id = app.doc.master_layers[li].shots[si].id;
                let mut send_preview = false;
                let mut send_live = false;
                let mut save_preset_snap: Option<(String, ScoreboardConfig)> = None;
                let mut load_preset_cfg: Option<ScoreboardConfig> = None;

                // Extract mutable scoreboard reference cleanly
                let mut sb_opt: Option<&mut ScoreboardConfig> = None;
                for l in &mut app.doc.master_layers[li].shots[si].layers {
                    if let SourceSpec::ScoreboardWidget(cfg) = &mut l.source {
                        sb_opt = Some(cfg);
                        break;
                    }
                }
                let Some(sb) = sb_opt else {
                    return;
                };

                ui.columns(3, |cols| {
                    // COLUMN 1: Sport, Teams, Colors, Quick Scores, Cards & Netball Centre Pass
                    cols[0].group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Sport:");
                            egui::ComboBox::from_id_salt("sport_kind_cb")
                                .selected_text(sb.sport.label())
                                .show_ui(ui, |ui| {
                                    for &sk in SportKind::all() {
                                        if ui.selectable_value(&mut sb.sport, sk, sk.label()).clicked() {
                                            sb.league_title = sk.label().to_uppercase();
                                            sb.period_label = sk.default_periods()[0].to_string();
                                            if sk == SportKind::Netball {
                                                sb.clock_countdown = true;
                                                sb.clock_secs = 15.0 * 60.0;
                                            } else if sk == SportKind::Football {
                                                sb.clock_countdown = false;
                                            }
                                        }
                                    }
                                });
                            ui.label("League:");
                            ui.add(egui::TextEdit::singleline(&mut sb.league_title).desired_width(130.0));
                        });
                        ui.separator();

                        // HOME TEAM
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("HOME:").strong().color(theme::gold()));
                            ui.add(egui::TextEdit::singleline(&mut sb.home_name).desired_width(110.0));
                            ui.add(egui::TextEdit::singleline(&mut sb.home_abbr).desired_width(42.0));
                            let mut c = Color32::from_rgba_unmultiplied(sb.home_color[0], sb.home_color[1], sb.home_color[2], 255);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                sb.home_color = [c.r(), c.g(), c.b(), 255];
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Score: {}", sb.home_score)).size(15.0).strong());
                            if ui.button("-1").clicked() {
                                sb.home_score = (sb.home_score - 1).max(0);
                            }
                            if ui.button("+1").clicked() {
                                sb.home_score += 1;
                                let word = if sb.sport == SportKind::Football { "GOAL!" } else { "SCORE!" };
                                sb.event_banner_text = format!("{word} {} ({} - {})", sb.home_name, sb.home_score, sb.visitor_score);
                                sb.event_banner_color = [223, 155, 8, 255];
                                sb.event_banner_remaining_secs = 5.0;
                                if sb.sport == SportKind::Netball {
                                    sb.centre_pass_home = !sb.centre_pass_home;
                                }
                            }
                            if sb.sport == SportKind::Basketball || sb.sport == SportKind::Rugby {
                                if ui.button("+2").clicked() {
                                    sb.home_score += 2;
                                }
                                if ui.button("+3").clicked() {
                                    sb.home_score += 3;
                                }
                            }
                            if sb.sport == SportKind::Football || sb.sport == SportKind::Rugby {
                                if ui.small_button(format!("🟨 {}", sb.home_yellow_cards)).on_hover_text("Add Home Yellow Card").clicked() {
                                    sb.home_yellow_cards += 1;
                                    sb.event_banner_text = format!("YELLOW CARD — {}", sb.home_name);
                                    sb.event_banner_color = [245, 206, 24, 255];
                                    sb.event_banner_remaining_secs = 4.0;
                                }
                                if ui.small_button(format!("🟥 {}", sb.home_red_cards)).on_hover_text("Add Home Red Card").clicked() {
                                    sb.home_red_cards += 1;
                                    sb.event_banner_text = format!("RED CARD — {}", sb.home_name);
                                    sb.event_banner_color = [228, 53, 6, 255];
                                    sb.event_banner_remaining_secs = 5.0;
                                }
                            }
                        });

                        ui.add_space(4.0);

                        // AWAY TEAM
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("AWAY:").strong().color(theme::gold()));
                            ui.add(egui::TextEdit::singleline(&mut sb.visitor_name).desired_width(110.0));
                            ui.add(egui::TextEdit::singleline(&mut sb.visitor_abbr).desired_width(42.0));
                            let mut c = Color32::from_rgba_unmultiplied(sb.visitor_color[0], sb.visitor_color[1], sb.visitor_color[2], 255);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                sb.visitor_color = [c.r(), c.g(), c.b(), 255];
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Score: {}", sb.visitor_score)).size(15.0).strong());
                            if ui.button("-1").clicked() {
                                sb.visitor_score = (sb.visitor_score - 1).max(0);
                            }
                            if ui.button("+1").clicked() {
                                sb.visitor_score += 1;
                                let word = if sb.sport == SportKind::Football { "GOAL!" } else { "SCORE!" };
                                sb.event_banner_text = format!("{word} {} ({} - {})", sb.visitor_name, sb.home_score, sb.visitor_score);
                                sb.event_banner_color = [223, 155, 8, 255];
                                sb.event_banner_remaining_secs = 5.0;
                                if sb.sport == SportKind::Netball {
                                    sb.centre_pass_home = !sb.centre_pass_home;
                                }
                            }
                            if sb.sport == SportKind::Basketball || sb.sport == SportKind::Rugby {
                                if ui.button("+2").clicked() {
                                    sb.visitor_score += 2;
                                }
                                if ui.button("+3").clicked() {
                                    sb.visitor_score += 3;
                                }
                            }
                            if sb.sport == SportKind::Football || sb.sport == SportKind::Rugby {
                                if ui.small_button(format!("🟨 {}", sb.visitor_yellow_cards)).on_hover_text("Add Away Yellow Card").clicked() {
                                    sb.visitor_yellow_cards += 1;
                                    sb.event_banner_text = format!("YELLOW CARD — {}", sb.visitor_name);
                                    sb.event_banner_color = [245, 206, 24, 255];
                                    sb.event_banner_remaining_secs = 4.0;
                                }
                                if ui.small_button(format!("🟥 {}", sb.visitor_red_cards)).on_hover_text("Add Away Red Card").clicked() {
                                    sb.visitor_red_cards += 1;
                                    sb.event_banner_text = format!("RED CARD — {}", sb.visitor_name);
                                    sb.event_banner_color = [228, 53, 6, 255];
                                    sb.event_banner_remaining_secs = 5.0;
                                }
                            }
                        });

                        if sb.sport == SportKind::Netball {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("Centre Pass:");
                                if ui.selectable_label(sb.centre_pass_home, format!("C: {}", sb.home_name)).clicked() {
                                    sb.centre_pass_home = true;
                                }
                                if ui.selectable_label(!sb.centre_pass_home, format!("C: {}", sb.visitor_name)).clicked() {
                                    sb.centre_pass_home = false;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(format!("Penalties: {} - {}", sb.home_penalties, sb.visitor_penalties));
                                if ui.small_button("+Home Pen").clicked() {
                                    sb.home_penalties += 1;
                                }
                                if ui.small_button("+Away Pen").clicked() {
                                    sb.visitor_penalties += 1;
                                }
                            });
                        }
                    });

                    // COLUMN 2: Match Clock, Periods & Preview/Program Routing
                    cols[1].group(|ui| {
                        let mins = (sb.clock_secs.max(0.0) as u64) / 60;
                        let secs = (sb.clock_secs.max(0.0) as u64) % 60;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{mins:02}:{secs:02}"))
                                    .font(theme::bold_font(22.0))
                                    .color(if sb.clock_running { theme::live_green() } else { Color32::WHITE }),
                            );
                            if ui.button(if sb.clock_running { "Pause Clock" } else { "Start Clock" }).clicked() {
                                sb.clock_running = !sb.clock_running;
                            }
                            if ui.button("Reset").clicked() {
                                sb.clock_running = false;
                                sb.clock_secs = if sb.clock_countdown { 15.0 * 60.0 } else { 0.0 };
                                sb.stoppage_mins = 0;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut sb.clock_countdown, "Countdown");
                            ui.label("Stoppage +");
                            ui.add(egui::DragValue::new(&mut sb.stoppage_mins).range(0..=15).suffix("'"));
                        });
                        ui.separator();
                        ui.label(RichText::new("Period / Half / Quarter").size(11.0).color(theme::text_muted()));
                        ui.horizontal_wrapped(|ui| {
                            for &per in sb.sport.default_periods() {
                                if ui.selectable_label(sb.period_label == per, per).clicked() {
                                    sb.period_label = per.to_string();
                                }
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("Sponsor:");
                            ui.add(egui::TextEdit::singleline(&mut sb.sponsor_text).hint_text("Sponsor name on bug...").desired_width(170.0));
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Send to Preview").clicked() {
                                send_preview = true;
                            }
                            if ui
                                .add(egui::Button::new(RichText::new("Take to Program").color(Color32::WHITE)).fill(theme::live_red()))
                                .clicked()
                            {
                                send_live = true;
                            }
                            if ui.button("Save Preset").clicked() {
                                save_preset_snap = Some((
                                    format!("{} vs {}", sb.home_abbr, sb.visitor_abbr),
                                    sb.clone(),
                                ));
                            }
                        });
                    });

                    // COLUMN 3: Live Match Events (Goals / Cards / Substitutions) & Presets
                    cols[2].group(|ui| {
                        ui.label(RichText::new("Record Match Event & Live Banner").strong().color(theme::gold()));
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut app.sports_event_home, true, &sb.home_abbr);
                            ui.selectable_value(&mut app.sports_event_home, false, &sb.visitor_abbr);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.sports_player_in)
                                    .hint_text("Player name...")
                                    .desired_width(120.0),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.sports_player_out)
                                    .hint_text("Sub Off (optional)...")
                                    .desired_width(120.0),
                            );
                            let min_lbl = format!("{}'", (sb.clock_secs as u64) / 60);
                            if ui.small_button("Goal").clicked() {
                                if app.sports_event_home { sb.home_score += 1; } else { sb.visitor_score += 1; }
                                let p = if app.sports_player_in.is_empty() { "Player".into() } else { app.sports_player_in.clone() };
                                sb.event_banner_text = format!("GOAL! {p} ({min_lbl})");
                                sb.event_banner_color = [223, 155, 8, 255];
                                sb.event_banner_remaining_secs = 6.0;
                                sb.events.insert(0, MatchEvent { id: Uuid::new_v4(), minute_label: min_lbl.clone(), team_is_home: app.sports_event_home, kind: "GOAL".into(), player_name: p, secondary_player: String::new() });
                            }
                            if ui.small_button("Sub").clicked() {
                                let p_in = if app.sports_player_in.is_empty() { "Player In".into() } else { app.sports_player_in.clone() };
                                let p_out = if app.sports_player_out.is_empty() { "Player Out".into() } else { app.sports_player_out.clone() };
                                sb.event_banner_text = format!("SUB: IN {p_in} / OUT {p_out} ({min_lbl})");
                                sb.event_banner_color = [59, 210, 139, 255];
                                sb.event_banner_remaining_secs = 6.0;
                                sb.events.insert(0, MatchEvent { id: Uuid::new_v4(), minute_label: min_lbl, team_is_home: app.sports_event_home, kind: "SUB".into(), player_name: p_in, secondary_player: p_out });
                            }
                            if ui.small_button("Clear Banner").clicked() {
                                sb.event_banner_remaining_secs = 0.0;
                            }
                        });
                        ui.separator();
                        egui::ScrollArea::vertical().id_salt("match_ev_log").max_height(88.0).show(ui, |ui| {
                            for ev in sb.events.iter().take(12) {
                                ui.label(
                                    RichText::new(format!(
                                        "{} [{}] {} {}",
                                        ev.minute_label, ev.kind, ev.player_name, ev.secondary_player
                                    ))
                                    .size(10.8),
                                );
                            }
                        });
                        if !app.doc.saved_scoreboard_presets.is_empty() {
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Presets:").size(10.5).color(theme::text_muted()));
                                for (pname, pcfg) in &app.doc.saved_scoreboard_presets {
                                    if ui.small_button(pname).clicked() {
                                        load_preset_cfg = Some(pcfg.clone());
                                    }
                                }
                            });
                        }
                    });
                });

                if let Some(cfg) = load_preset_cfg {
                    for l in &mut app.doc.master_layers[li].shots[si].layers {
                        if let SourceSpec::ScoreboardWidget(dst) = &mut l.source {
                            *dst = cfg.clone();
                        }
                    }
                }
                if let Some((n, cfg)) = save_preset_snap {
                    app.doc.saved_scoreboard_presets.push((n, cfg));
                    app.set_status("Saved scoreboard preset", false);
                }
                if send_preview {
                    app.doc.master_layers[li].preview_shot_id = Some(sb_shot_id);
                    app.selected_shot_id = Some(sb_shot_id);
                }
                if send_live {
                    app.doc.master_layers[li].preview_shot_id = Some(sb_shot_id);
                    app.cmd_go_live();
                }
            });
    });
}

/// 3. NEWS WORKSPACE: Breaking News Headlines, Presenter Lower Thirds, Scrolling Ticker & Emergency Slate
pub fn draw_news_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    egui::ScrollArea::vertical().id_salt("news_ws_scroll").show(ui, |ui| {
        egui::Frame::NONE
            .fill(theme::shot_bin_bg())
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("NEWSROOM BROADCAST DESK").font(theme::bold_font(13.0)).color(theme::gold()));
                    ui.add_space(12.0);
                    if ui.button("Load News Broadcast Template").clicked() {
                        app.cmd_load_production_template(ProductionTemplateKind::NewsBroadcast);
                    }
                    if ui.button("Load Elections Template").clicked() {
                        app.cmd_load_production_template(ProductionTemplateKind::Elections);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("MODULAR NEWS GRAPHICS:")
                            .font(theme::bold_font(10.5))
                            .color(theme::gold()),
                    );
                    for (lbl, kind) in [
                        ("+ Breaking News L3", wc_core::BroadcastGraphicKind::BreakingNewsLowerThird),
                        ("+ Live Location Bug", wc_core::BroadcastGraphicKind::LiveLocationBug),
                        ("+ Over-the-Shoulder (OTS)", wc_core::BroadcastGraphicKind::OtsBox),
                    ] {
                        if ui.small_button(lbl).clicked() {
                            app.add_source_target_layer = 0;
                            app.add_source_target_shot = None;
                            app.cmd_add_source(
                                kind.label().to_string(),
                                SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(kind)),
                            );
                            app.inspector_open = true;
                            app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                        }
                    }
                    if ui.small_button("+ Scrolling Ticker").clicked() {
                        app.add_source_target_layer = 0;
                        app.add_source_target_shot = None;
                        app.cmd_add_source(
                            "News Ticker".into(),
                            SourceSpec::TickerWidget(NewsTickerConfig::default()),
                        );
                        app.inspector_open = true;
                        app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                    }
                });
                ui.separator();

                ui.columns(3, |cols| {
                    // Column 1: Presenter & Breaking Lower Third Quick-Fire
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Headline & Presenter Lower Third").strong().color(theme::gold()));
                        ui.horizontal(|ui| {
                            ui.label("Headline:");
                            ui.text_edit_singleline(&mut app.news_headline_buf);
                        });
                        ui.horizontal(|ui| {
                            ui.label("Presenter:");
                            ui.text_edit_singleline(&mut app.news_presenter_buf);
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Preview Lower Third").clicked() {
                                app.cmd_fire_news_lower_third(false);
                            }
                            if ui
                                .add(egui::Button::new(RichText::new("Take Live").color(Color32::WHITE)).fill(theme::live_red()))
                                .clicked()
                            {
                                app.cmd_fire_news_lower_third(true);
                            }
                        });
                    });

                    // Column 2: Scrolling News Ticker Editor
                    cols[1].group(|ui| {
                        ui.label(RichText::new("Live Scrolling News Ticker").strong().color(theme::gold()));
                        ui.horizontal(|ui| {
                            ui.label("Badge:");
                            ui.add(egui::TextEdit::singleline(&mut app.news_ticker_badge).desired_width(90.0));
                            ui.add(egui::TextEdit::singleline(&mut app.news_ticker_draft).hint_text("Add ticker headline...").desired_width(150.0));
                            if ui.button("+ Add").clicked() && !app.news_ticker_draft.trim().is_empty() {
                                let txt = app.news_ticker_draft.trim().to_string();
                                app.news_ticker_draft.clear();
                                app.cmd_add_ticker_item(txt);
                            }
                        });
                        if ui.button("Send / Update Live Ticker on Layer 1").clicked() {
                            app.cmd_ensure_ticker_shot(true);
                        }
                    });

                    // Column 3: Emergency Standby Slate
                    cols[2].group(|ui| {
                        ui.label(RichText::new("Emergency Fallback Slate").strong().color(theme::live_red()));
                        ui.text_edit_singleline(&mut app.doc.emergency_slate.headline);
                        ui.text_edit_singleline(&mut app.doc.emergency_slate.subtext);
                        ui.checkbox(&mut app.doc.emergency_slate.auto_on_source_loss, "Auto-show if live source fails");
                        let active = app.doc.emergency_slate.active;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if active { "CLEAR EMERGENCY SLATE" } else { "ENGAGE EMERGENCY SLATE" })
                                        .color(Color32::WHITE),
                                )
                                .fill(if active { theme::live_green() } else { theme::live_red() }),
                            )
                            .clicked()
                        {
                            app.doc.emergency_slate.active = !active;
                        }
                    });
                });
            });
    });
}

/// Modular Podcasts & Talk Shows Production Studio (`Source → Podcasts & Talk Shows`)
pub fn draw_podcast_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    egui::ScrollArea::vertical().id_salt("podcast_ws_scroll").show(ui, |ui| {
        egui::Frame::NONE
            .fill(theme::shot_bin_bg())
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("PODCASTS & TALK SHOWS STUDIO")
                            .font(theme::bold_font(13.0))
                            .color(theme::gold()),
                    );
                    ui.add_space(10.0);
                    if ui.button("Load Podcast / Interview Template").clicked() {
                        app.cmd_load_production_template(ProductionTemplateKind::InterviewsPodcast);
                    }
                    if ui.button("Load Talk Show Template").clicked() {
                        app.cmd_load_production_template(ProductionTemplateKind::TalkShows);
                    }
                    if ui.button("Open Social Comments & Q&A Hub...").clicked() {
                        app.open_dialog(DialogKind::SocialComments);
                    }
                });
                ui.separator();

                ui.label(
                    RichText::new("Click any modular graphic below to add it to Main Layer 1 & open it immediately in the Shot Editor Inspector:")
                        .size(11.0)
                        .color(theme::text_muted()),
                );
                ui.add_space(8.0);

                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Guest & Host Nameplates").strong().color(theme::gold()));
                        ui.label(
                            RichText::new("Clean, minimal lower thirds featuring speaker name, title & @social handle.")
                                .size(10.5)
                                .color(theme::text_muted()),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("+ Add Host Nameplate").clicked() {
                                let mut cfg = wc_core::BroadcastGraphicConfig::default_of(
                                    wc_core::BroadcastGraphicKind::Nameplate,
                                );
                                cfg.badge_text = "HOST".into();
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Host Nameplate".into(), SourceSpec::BroadcastGraphic(cfg));
                                app.inspector_open = true;
                                app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                            }
                            if ui.button("+ Add Guest Nameplate").clicked() {
                                let mut cfg = wc_core::BroadcastGraphicConfig::default_of(
                                    wc_core::BroadcastGraphicKind::Nameplate,
                                );
                                cfg.badge_text = "GUEST".into();
                                cfg.title = "SPECIAL GUEST".into();
                                cfg.subtitle = "Industry Analyst".into();
                                cfg.secondary_text = "@guestname".into();
                                cfg.align_right = true;
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Guest Nameplate".into(), SourceSpec::BroadcastGraphic(cfg));
                                app.inspector_open = true;
                                app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                            }
                        });
                    });

                    cols[0].add_space(6.0);
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Topic / Chapter Tracker").strong().color(theme::gold()));
                        ui.label(
                            RichText::new("Persistent corner sidebar showing the current discussion segment & upcoming chapters.")
                                .size(10.5)
                                .color(theme::text_muted()),
                        );
                        if ui.button("+ Add Topic / Chapter Tracker").clicked() {
                            app.add_source_target_layer = 0;
                            app.add_source_target_shot = None;
                            app.cmd_add_source(
                                "Topic Tracker".into(),
                                SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                                    wc_core::BroadcastGraphicKind::TopicTracker,
                                )),
                            );
                            app.inspector_open = true;
                            app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                        }
                    });

                    cols[1].group(|ui| {
                        ui.label(RichText::new("Audience Comment / Q&A Overlay").strong().color(theme::gold()));
                        ui.label(
                            RichText::new("Highlighted chat bubbles pulling live viewer questions or superchats on screen.")
                                .size(10.5)
                                .color(theme::text_muted()),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("+ Add Viewer Q&A Overlay").clicked() {
                                let mut co = CommentOverlayConfig::default();
                                co.is_question = true;
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Audience Q&A".into(), SourceSpec::CommentOverlayWidget(co));
                                app.inspector_open = true;
                                app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                            }
                            if ui.button("Manage Live Comments...").clicked() {
                                app.open_dialog(DialogKind::SocialComments);
                            }
                        });
                    });

                    cols[1].add_space(6.0);
                    cols[1].group(|ui| {
                        ui.label(RichText::new("Multi-Cam Split Frames (2-Up / 4-Up)").strong().color(theme::gold()));
                        ui.label(
                            RichText::new("Custom framed split-screen overlays with transparent camera cutouts & labels.")
                                .size(10.5)
                                .color(theme::text_muted()),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("+ Add 2-Up Split Frame").clicked() {
                                app.add_source_target_layer = 1;
                                app.add_source_target_shot = None;
                                app.cmd_add_source(
                                    "Multi-Cam 2-Up".into(),
                                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                                        wc_core::BroadcastGraphicKind::MultiCamFrame,
                                    )),
                                );
                                app.inspector_open = true;
                                app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                            }
                            if ui.button("+ Add 4-Up Quad Frame").clicked() {
                                let mut quad = wc_core::BroadcastGraphicConfig::default_of(
                                    wc_core::BroadcastGraphicKind::MultiCamFrame,
                                );
                                quad.four_up_grid = true;
                                app.add_source_target_layer = 1;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Multi-Cam 4-Up".into(), SourceSpec::BroadcastGraphic(quad));
                                app.inspector_open = true;
                                app.inspector_tab = wc_core::InspectorTab::SourceProperties;
                            }
                        });
                    });
                });
            });
    });
}

/// 4. DESIGN WORKSPACE: All 19 Production Templates, Broadcast Graphics Creator, Sponsor Manager & Audio Ducking
pub fn draw_design_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    egui::ScrollArea::vertical().id_salt("design_ws_scroll").show(ui, |ui| {
        egui::Frame::NONE
            .fill(theme::shot_bin_bg())
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.columns(2, |cols| {
                    // LEFT: All 19 Production Templates Gallery
                    cols[0].group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("BROADCAST PRODUCTION TEMPLATES (19)").font(theme::bold_font(12.5)).color(theme::gold()));
                            for cat in ["All", "Sports", "News", "Studio & Media", "Events"] {
                                if ui.selectable_label(app.template_filter_cat == cat, cat).clicked() {
                                    app.template_filter_cat = cat.to_string();
                                }
                            }
                        });
                        ui.separator();
                        egui::ScrollArea::vertical().id_salt("tpl_gallery_scroll").max_height(210.0).show(ui, |ui| {
                            let mut load_tpl: Option<ProductionTemplateKind> = None;
                            for &tpl in ProductionTemplateKind::all() {
                                if app.template_filter_cat != "All" && tpl.category() != app.template_filter_cat {
                                    continue;
                                }
                                egui::Frame::NONE
                                    .fill(Color32::from_rgb(36, 39, 46))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 60, 72)))
                                    .corner_radius(3.0)
                                    .inner_margin(egui::Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new(format!("{}  [{}]", tpl.label(), tpl.category())).strong().size(11.5));
                                                ui.label(RichText::new(tpl.description()).size(10.5).color(theme::text_muted()));
                                            });
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if ui.button("Load Template").clicked() {
                                                    load_tpl = Some(tpl);
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(3.0);
                            }
                            if let Some(t) = load_tpl {
                                app.cmd_load_production_template(t);
                            }
                        });
                    });

                    // RIGHT: Quick Graphics Builder + Sponsor Manager + Audio Ducking
                    cols[1].group(|ui| {
                        ui.label(RichText::new("Quick Graphics, Sponsor Manager & Audio Ducking").font(theme::bold_font(12.5)).color(theme::gold()));
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("+ Lower Third").clicked() {
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Lower Third".into(), SourceSpec::TextWidget(TextWidgetConfig::default()));
                            }
                            if ui.button("+ Scoreboard").clicked() {
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Scoreboard".into(), SourceSpec::ScoreboardWidget(ScoreboardConfig::default()));
                            }
                            if ui.button("+ Scrolling Ticker").clicked() {
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("News Ticker".into(), SourceSpec::TickerWidget(NewsTickerConfig::default()));
                            }
                            if ui.button("+ Comment Overlay").clicked() {
                                app.add_source_target_layer = 0;
                                app.add_source_target_shot = None;
                                app.cmd_add_source("Viewer Comment".into(), SourceSpec::CommentOverlayWidget(CommentOverlayConfig::default()));
                            }
                        });

                        ui.separator();
                        ui.label(RichText::new("Sponsor Manager").strong());
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut app.sponsor_name_buf).hint_text("Sponsor name...").desired_width(130.0));
                            ui.add(egui::TextEdit::singleline(&mut app.sponsor_tagline_buf).hint_text("Tagline...").desired_width(140.0));
                            if ui.button("+ Add").clicked() && !app.sponsor_name_buf.trim().is_empty() {
                                app.doc.sponsors.push(SponsorItem {
                                    id: Uuid::new_v4(),
                                    name: app.sponsor_name_buf.trim().to_string(),
                                    tagline: app.sponsor_tagline_buf.trim().to_string(),
                                    logo_path: String::new(),
                                    duration_secs: 15.0,
                                    enabled: true,
                                });
                                app.sponsor_name_buf.clear();
                                app.sponsor_tagline_buf.clear();
                            }
                        });
                        let mut show_sponsor: Option<(String, String)> = None;
                        let mut rm_sp: Option<usize> = None;
                        for (i, sp) in app.doc.sponsors.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut sp.enabled, &sp.name);
                                ui.label(RichText::new(&sp.tagline).size(10.5).color(theme::text_muted()));
                                if ui.small_button("Show Overlay").clicked() {
                                    show_sponsor = Some((sp.name.clone(), sp.tagline.clone()));
                                }
                                if ui.small_button("×").clicked() {
                                    rm_sp = Some(i);
                                }
                            });
                        }
                        if let Some(i) = rm_sp {
                            app.doc.sponsors.remove(i);
                        }
                        if let Some((sn, st)) = show_sponsor {
                            app.news_headline_buf = sn;
                            app.news_presenter_buf = st;
                            app.cmd_fire_news_lower_third(false);
                        }

                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut app.doc.audio_ducking.enabled, RichText::new("Auto Audio Ducking").strong());
                            ui.add(egui::Slider::new(&mut app.doc.audio_ducking.threshold_db, -45.0..=-6.0).text("Thresh dB"));
                            ui.add(egui::Slider::new(&mut app.doc.audio_ducking.reduction_db, 3.0..=24.0).text("Duck dB"));
                        });
                    });
                });
            });
    });
}

/// 5. AUDIENCE WORKSPACE: Unified YouTube Live Chat + Facebook Live Comments with Honest Platform Connectors
pub fn draw_audience_workspace(app: &mut WirecastApp, ui: &mut Ui) {
    egui::ScrollArea::vertical().id_salt("audience_ws_scroll").show(ui, |ui| {
        egui::Frame::NONE
            .fill(theme::shot_bin_bg())
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.columns(2, |cols| {
                    // LEFT: Separate YouTube & Facebook API Connectors (honest connection state!)
                    cols[0].group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("PLATFORM CONNECTORS").font(theme::bold_font(12.0)).color(theme::gold()));
                            ui.checkbox(&mut app.doc.audience_config.comments_enabled_on_output, "Enable Comments on Output");
                        });
                        ui.separator();

                        // YouTube Live Chat Connector
                        let yt_ok = app.doc.audience_config.youtube_connected;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("YouTube Live Chat").strong());
                            ui.label(
                                RichText::new(if yt_ok { "● Connected" } else { "● Not Connected" })
                                    .color(if yt_ok { theme::live_green() } else { theme::live_red() }),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut app.doc.audience_config.youtube_api_key).password(true).hint_text("YouTube Data API Key").desired_width(150.0));
                            ui.add(egui::TextEdit::singleline(&mut app.doc.audience_config.youtube_live_chat_id).hint_text("Live Chat ID").desired_width(130.0));
                            if ui.small_button("Poll YouTube").clicked() {
                                app.cmd_poll_youtube_comments();
                            }
                        });
                        ui.label(RichText::new(&app.doc.audience_config.youtube_status).size(10.2).color(theme::text_muted()));

                        ui.add_space(4.0);

                        // Facebook Live Comments Connector
                        let fb_ok = app.doc.audience_config.facebook_connected;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Facebook Live Comments").strong());
                            ui.label(
                                RichText::new(if fb_ok { "● Connected" } else { "● Not Connected" })
                                    .color(if fb_ok { theme::live_green() } else { theme::live_red() }),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut app.doc.audience_config.facebook_access_token).password(true).hint_text("Facebook Graph Token").desired_width(150.0));
                            ui.add(egui::TextEdit::singleline(&mut app.doc.audience_config.facebook_live_video_id).hint_text("Live Video ID").desired_width(130.0));
                            if ui.small_button("Poll Facebook").clicked() {
                                app.cmd_poll_facebook_comments();
                            }
                        });
                        ui.label(RichText::new(&app.doc.audience_config.facebook_status).size(10.2).color(theme::text_muted()));

                        ui.separator();
                        let total = app.doc.social_comments.len();
                        let pinned = app.doc.social_comments.iter().filter(|c| c.pinned).count();
                        let questions = app.doc.social_comments.iter().filter(|c| c.is_question).count();
                        ui.label(
                            RichText::new(format!("Engagement: {total} comments · {pinned} pinned · {questions} highlighted questions"))
                                .size(10.8)
                                .color(theme::text_primary()),
                        );
                    });

                    // RIGHT: Unified Live Comments Feed, Moderation & On-Screen Overlay Controls
                    cols[1].group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("UNIFIED AUDIENCE FEED").font(theme::bold_font(12.0)).color(theme::gold()));
                            ui.add(egui::TextEdit::singleline(&mut app.audience_search).hint_text("Search comments...").desired_width(130.0));
                            for f in ["All", "YouTube", "Facebook", "Pinned", "Questions"] {
                                if ui.selectable_label(app.audience_filter == f, f).clicked() {
                                    app.audience_filter = f.to_string();
                                }
                            }
                        });

                        // Operator / Studio Comment Composer
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("aud_plat_cb")
                                .width(102.0)
                                .selected_text(&app.audience_draft_platform)
                                .show_ui(ui, |ui| {
                                    for p in ["Facebook Live", "YouTube Live", "Studio Q&A"] {
                                        ui.selectable_value(&mut app.audience_draft_platform, p.to_string(), p);
                                    }
                                });
                            ui.add(egui::TextEdit::singleline(&mut app.social_draft_author).hint_text("Viewer name").desired_width(96.0));
                            ui.add(egui::TextEdit::singleline(&mut app.social_draft_msg).hint_text("Message / viewer question...").desired_width(180.0));
                            if ui.button("Add").clicked() && !app.social_draft_msg.trim().is_empty() {
                                let author = if app.social_draft_author.trim().is_empty() {
                                    "Live Viewer".to_string()
                                } else {
                                    app.social_draft_author.trim().to_string()
                                };
                                let msg = app.social_draft_msg.trim().to_string();
                                let is_q = msg.contains('?');
                                app.doc.social_comments.insert(
                                    0,
                                    SocialComment {
                                        id: Uuid::new_v4(),
                                        platform: app.audience_draft_platform.clone(),
                                        author,
                                        message: msg,
                                        timestamp: chrono::Utc::now(),
                                        queued_for_overlay: false,
                                        pinned: false,
                                        is_question: is_q,
                                        hidden: false,
                                        blocked_author: false,
                                    },
                                );
                                app.social_draft_msg.clear();
                            }
                        });
                        ui.separator();

                        let mut preview_comment: Option<SocialComment> = None;
                        let mut live_comment: Option<SocialComment> = None;
                        let mut delete_idx: Option<usize> = None;
                        let q = app.audience_search.to_lowercase();
                        let filt = app.audience_filter.clone();

                        egui::ScrollArea::vertical().id_salt("aud_feed_list").max_height(150.0).show(ui, |ui| {
                            for (i, c) in app.doc.social_comments.iter_mut().enumerate() {
                                if c.blocked_author {
                                    continue;
                                }
                                let filt_ok = match filt.as_str() {
                                    "YouTube" => c.platform.to_lowercase().contains("youtube"),
                                    "Facebook" => c.platform.to_lowercase().contains("facebook"),
                                    "Pinned" => c.pinned,
                                    "Questions" => c.is_question,
                                    _ => true,
                                };
                                if !filt_ok {
                                    continue;
                                }
                                if !q.is_empty()
                                    && !c.author.to_lowercase().contains(&q)
                                    && !c.message.to_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                egui::Frame::NONE
                                    .fill(if c.hidden { Color32::from_rgb(32, 34, 40) } else { Color32::from_rgb(38, 41, 49) })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if c.pinned { theme::gold() } else { Color32::from_rgb(56, 60, 72) },
                                    ))
                                    .corner_radius(3.0)
                                    .inner_margin(egui::Margin::symmetric(8, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(format!("[{}]", c.platform)).size(10.0).color(theme::gold()));
                                            ui.label(RichText::new(&c.author).strong().size(11.0));
                                            if c.pinned {
                                                ui.label(RichText::new("PINNED").size(9.5).color(theme::live_green()));
                                            }
                                            if c.is_question {
                                                ui.label(RichText::new("Q&A").size(9.5).color(theme::gold()));
                                            }
                                        });
                                        ui.label(RichText::new(format!("\"{}\"", c.message)).size(11.5).color(if c.hidden { theme::text_muted() } else { Color32::WHITE }));
                                        ui.horizontal(|ui| {
                                            if ui.small_button("Preview Overlay").clicked() {
                                                preview_comment = Some(c.clone());
                                            }
                                            if ui.small_button("Send to Program").clicked() {
                                                live_comment = Some(c.clone());
                                            }
                                            if ui.small_button(if c.pinned { "Unpin" } else { "Pin" }).clicked() {
                                                c.pinned = !c.pinned;
                                            }
                                            if ui.small_button(if c.is_question { "Unmark Q" } else { "Question" }).clicked() {
                                                c.is_question = !c.is_question;
                                            }
                                            if ui.small_button(if c.hidden { "Show" } else { "Hide" }).clicked() {
                                                c.hidden = !c.hidden;
                                            }
                                            if ui.small_button("Block").clicked() {
                                                c.blocked_author = true;
                                            }
                                            if ui.small_button("Delete").clicked() {
                                                delete_idx = Some(i);
                                            }
                                        });
                                    });
                                ui.add_space(3.0);
                            }
                        });

                        if let Some(i) = delete_idx {
                            app.doc.social_comments.remove(i);
                        }
                        if let Some(c) = preview_comment {
                            app.cmd_send_comment_overlay(&c, false);
                        }
                        if let Some(c) = live_comment {
                            app.cmd_send_comment_overlay(&c, true);
                        }
                    });
                });
            });
    });
}

/// 10-Point Pre-Broadcast Checklist & 3-Stage Connection Verification Modal
pub fn draw_pre_broadcast_checklist_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    let mut go_live_now = false;
    let mut retest_all = false;
    let mut open_out_settings = false;

    // Re-evaluate live checklist each frame so async destination tests immediately update status!
    let checklist = app.compute_pre_broadcast_checklist();
    let reports = app.dest_test_reports.read().clone();

    egui::Window::new("Pre-Broadcast Checklist & Connection Test")
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([780.0, 560.0])
        .collapsible(false)
        .resizable(false)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(Color32::from_rgb(43, 46, 53))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(16, 18, 24)))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, |ui| {
            if theme::draw_modal_titlebar(ui, "Pre-Broadcast Checklist & Streaming Connection Test", true) {
                open = false;
            }
            egui::Frame::NONE.inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                // Top action strip
                ui.horizontal(|ui| {
                    if ui.button("Test All Destinations (3-Stage Check)").clicked() {
                        retest_all = true;
                    }
                    if ui.button("Configure Destinations...").clicked() {
                        open_out_settings = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Checked at {}", checklist.checked_at_label))
                                .size(10.5)
                                .color(theme::text_muted()),
                        );
                    });
                });
                ui.add_space(6.0);

                // Section A: Per-Destination 3-Stage Cards (Reachability / Auth+Key / Encoder+Publish)
                ui.label(RichText::new("1. Destination Connection & Publish-Readiness Tests").strong().color(theme::gold()));
                egui::ScrollArea::vertical().id_salt("pb_dest_cards").max_height(155.0).show(ui, |ui| {
                    for d in &app.doc.destinations {
                        let rep = reports.get(&d.id);
                        let (col, badge_txt, summary) = match rep {
                            Some(r) => {
                                let c = match r.overall {
                                    DestinationHealthStatus::ConnectedReady => theme::live_green(),
                                    DestinationHealthStatus::Testing | DestinationHealthStatus::UnstableOrWarning => Color32::from_rgb(240, 178, 28),
                                    DestinationHealthStatus::DisconnectedOrFailed => theme::live_red(),
                                    DestinationHealthStatus::Untested => theme::text_muted(),
                                };
                                (c, r.overall.label(), r.summary_line.as_str())
                            }
                            None => (theme::text_muted(), "Not Tested", "Click 'Test All Destinations' to run 3-stage check"),
                        };
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(33, 36, 44))
                            .stroke(Stroke::new(1.0_f32, col))
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&d.name).strong());
                                    ui.label(RichText::new(format!("● {badge_txt}")).color(col).strong());
                                    ui.label(RichText::new(summary).size(11.0).color(theme::text_primary()));
                                });
                                if let Some(r) = rep {
                                    ui.horizontal(|ui| {
                                        stage_pill(ui, "1. Server", &r.reachability);
                                        stage_pill(ui, "2. Auth/Key", &r.auth_and_key);
                                        stage_pill(ui, "3. Publish", &r.publish_readiness);
                                    });
                                }
                            });
                        ui.add_space(4.0);
                    }
                });

                ui.separator();

                // Section B: 10-Point Pre-Broadcast Checklist
                ui.label(RichText::new("2. Pre-Broadcast Production Checklist (10 Checks)").strong().color(theme::gold()));
                egui::ScrollArea::vertical().id_salt("pb_check_list").max_height(220.0).show(ui, |ui| {
                    for item in &checklist.items {
                        let (icon, col) = match item.status {
                            ChecklistStatus::Pass => ("✓ PASS", theme::live_green()),
                            ChecklistStatus::Warn => ("! WARN", Color32::from_rgb(240, 178, 28)),
                            ChecklistStatus::Fail => ("✕ FAIL", theme::live_red()),
                        };
                        ui.horizontal(|ui| {
                            ui.add_sized([54.0, 18.0], egui::Label::new(RichText::new(icon).strong().size(11.0).color(col)));
                            let req_tag = if item.mandatory { "[Required]" } else { "[Optional]" };
                            ui.label(RichText::new(format!("{} {}", item.label, req_tag)).size(11.5).strong());
                            ui.label(RichText::new(&item.detail).size(11.0).color(theme::text_muted()));
                        });
                    }
                });

                ui.separator();

                // Footer: Go Live button enabled ONLY when all mandatory checks pass!
                ui.horizontal(|ui| {
                    if checklist.all_mandatory_passed {
                        let msg = if checklist.warnings_count > 0 {
                            format!("Mandatory checks passed ({} optional warning(s) above) — ready to Go Live.", checklist.warnings_count)
                        } else {
                            "All mandatory & optional checks passed — ready to Go Live!".into()
                        };
                        ui.label(RichText::new(msg).color(theme::live_green()).size(11.5));
                    } else {
                        ui.label(
                            RichText::new("Fix the failed [Required] check(s) above before going live.")
                                .color(theme::live_red())
                                .size(11.5),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new("Close").min_size(Vec2::new(76.0, 26.0))).clicked() {
                            open = false;
                        }
                        let go_btn = egui::Button::new(
                            RichText::new("GO LIVE NOW").strong().color(Color32::WHITE),
                        )
                        .fill(if checklist.all_mandatory_passed {
                            theme::live_green()
                        } else {
                            Color32::from_rgb(64, 68, 76)
                        })
                        .min_size(Vec2::new(118.0, 26.0));
                        if ui.add_enabled(checklist.all_mandatory_passed, go_btn).clicked() {
                            go_live_now = true;
                        }
                    });
                });
            });
        });

    if retest_all {
        app.cmd_run_pre_broadcast_check();
    }
    if open_out_settings {
        app.open_dialog(DialogKind::OutputSettings);
    } else if go_live_now {
        app.active_dialog = None;
        if !app.output.is_streaming() {
            app.cmd_toggle_streaming();
        }
    } else if !open {
        app.active_dialog = None;
    }
}

fn stage_pill(ui: &mut Ui, label: &str, outcome: &StageOutcome) {
    let col = match outcome {
        StageOutcome::Pass(_) => theme::live_green(),
        StageOutcome::Warning(_) | StageOutcome::Pending => Color32::from_rgb(240, 178, 28),
        StageOutcome::Fail(_) => theme::live_red(),
    };
    egui::Frame::NONE
        .fill(Color32::from_rgb(26, 28, 34))
        .stroke(Stroke::new(0.8_f32, col))
        .corner_radius(2.0)
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("{label}: {}", outcome.text())).size(10.0).color(col));
        });
}
